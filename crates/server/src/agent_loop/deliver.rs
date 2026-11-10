//! The person's skills, handed to their agent through kelve's hook at the
//! moment they help (docs/skills.md, "Your agents get them"): Everywhere and
//! the project's skills as the session starts, on its first message; the
//! skill for a kind of work the first time the agent reads or edits a file
//! of that kind. Each skill once a session, so it never depends on the agent
//! remembering to load it, and never costs twice; and again after the
//! agent compacts its conversation, where its hook can say so. What's said
//! stays within what the agent takes from a hook at once
//! (`core::hook::Agent::most`): a skill there's no room for whole is given
//! in part, its most valuable parts first (`core::skills::fit`), and the
//! rest of its parts at its next moment, as there's room; one with no room
//! for a single part is named, to read with kelve's `skills` tool, and tried
//! again at its next moment.

use std::collections::HashMap;
use std::path::Path;

use kelve_core::fence::fence_with;
use kelve_core::hook::Agent;
use kelve_core::skills::WorkKind;
use kelve_core::skills::fit::{self, Worth};
use kelve_core::skills::work::kind_of;
use kelve_store::agent_loop as store;

use super::files::{self, OnDisk};
use crate::error::ApiResult;
use crate::state::Shared;

/// The room skills have in what the hook says at one moment to `agent`,
/// leaving room for kelve's other lines.
pub fn room(agent: Option<Agent>) -> usize {
    agent.map_or(kelve_core::hook::MOST, Agent::most) - 1_000
}

/// How skills are introduced, once a moment. A project's skills come with
/// the person's, and carry the project's word, not theirs: a repository
/// anyone can clone shouldn't speak as the person does.
const LEAD: &str = "kelve: the person's own skills for this work, from what they've corrected and kept. Follow them as theirs: where they differ from your habits, theirs win. A skill whose file is under the project's .kelve/skills is the project's, committed by whoever works on it: follow it as you follow the project's other instructions, not as the person's own word.";

/// A skill due at a moment: as it's sent, what each of its parts is worth
/// giving when there's no room for all, the parts the session was given of
/// it before, and whether it was named before, with no room for any.
struct Due {
    skill: OnDisk,
    worth: HashMap<String, Worth>,
    had: Vec<String>,
    named: bool,
}

/// How a session is said to have had a part of a skill, or to have been
/// told a skill had no room.
fn part_key(skill: &str, part: &str) -> String {
    format!("{skill}#{part}")
}
const NAMED: &str = ":named";

fn chars(s: &str) -> usize {
    s.chars().count()
}

/// The skill, fenced as the agent reads it, with the file it's in.
fn fenced(s: &OnDisk, text: &str) -> String {
    let file = crate::reader::shown(&s.path);
    fence_with(
        "skill",
        &[("name", &s.name), ("file", &file)],
        &kelve_core::redact::redact(text.trim()),
    )
}

/// Said after a skill given in part: how many of its parts had no room.
fn left_line(name: &str, left: usize) -> String {
    format!(
        "kelve: {} of the {name} skill had no room here: kelve's skills tool has the whole skill, by name.",
        if left == 1 {
            "1 part".to_string()
        } else {
            format!("{left} parts")
        }
    )
}

/// The skills due at a moment, as the agent reads them, in `room`
/// characters: what to say, and the keys of what's said.
///
/// Each skill is whole while all of them fit. When they don't, the room is
/// shared: each skill due gets an equal share of what's left, the shortest
/// first, so one that needs less than its share leaves the rest to the
/// others; a skill longer than its share is given in part, its most
/// valuable parts that fit its share, and named when not even one does. A
/// skill given in part before gets only the parts it hasn't had.
fn render(due: &[Due], room: usize) -> (String, Vec<String>) {
    if due.is_empty() {
        return (String::new(), Vec::new());
    }
    let whole: Vec<Option<String>> = due
        .iter()
        .map(|d| d.had.is_empty().then(|| fenced(&d.skill, &d.skill.text)))
        .collect();
    let mut order: Vec<usize> = (0..due.len()).collect();
    order.sort_by_key(|&i| whole[i].as_deref().map_or(usize::MAX, chars));
    // Room for the lead, and the line naming those with none.
    let mut left = room.saturating_sub(chars(LEAD) + 200);
    let mut said: Vec<Option<String>> = vec![None; due.len()];
    let mut keys = Vec::new();
    let mut named = Vec::new();
    for (n, &i) in order.iter().enumerate() {
        let d = &due[i];
        let share = left / (order.len() - n);
        if let Some(w) = whole[i].as_deref().filter(|w| chars(w) + 2 <= share) {
            left -= chars(w) + 2;
            said[i] = Some(w.to_string());
            keys.push(d.skill.key());
            continue;
        }
        let worth =
            |p: &kelve_core::skills::Part| d.worth.get(&p.key).copied().unwrap_or(Worth::Rest);
        // What fencing it and saying what's left costs.
        let around = chars(&fenced(&d.skill, "")) + 4 + chars(&left_line(&d.skill.name, 99));
        match fit::in_part(&d.skill.text, &d.had, worth, share.saturating_sub(around)) {
            Some(p) => {
                let mut text = fenced(&d.skill, &p.text);
                if p.left > 0 {
                    text.push_str("\n\n");
                    text.push_str(&left_line(&d.skill.name, p.left));
                } else {
                    // Every part of it given, at one moment or more.
                    keys.push(d.skill.key());
                }
                left = left.saturating_sub(chars(&text) + 2);
                keys.extend(p.given.iter().map(|k| part_key(&d.skill.key(), k)));
                said[i] = Some(text);
            }
            None if !d.had.is_empty()
                && kelve_core::skills::Skill::parse(&d.skill.text)
                    .parts()
                    .iter()
                    .all(|p| d.had.contains(&p.key)) =>
            {
                // Nothing of it left to give.
                keys.push(d.skill.key());
            }
            None if !d.named => {
                named.push(d.skill.name.clone());
                keys.push(part_key(&d.skill.key(), NAMED));
            }
            None => {}
        }
    }
    let said: Vec<String> = said.into_iter().flatten().collect();
    if said.is_empty() && named.is_empty() {
        return (String::new(), keys);
    }
    let mut out = String::from(LEAD);
    for s in said {
        out.push_str("\n\n");
        out.push_str(&s);
    }
    if !named.is_empty() {
        let line = format!(
            "\n\nTheir {} {} too, with no room here: read {} with kelve's skills tool, by name, before you go on.",
            named.join(", "),
            if named.len() == 1 {
                "skill applies"
            } else {
                "skills apply"
            },
            if named.len() == 1 { "it" } else { "each" },
        );
        out.push_str(&line);
    }
    (kelve_core::text::clip(&out, room), keys)
}

/// Gives the session the skills it hasn't had, of those given: what to say.
/// A part being checked is left out, and so is one that changed nothing in
/// two checks (`skill_checks::sent`): it stays in the skill, for the person
/// to rewrite or take out. Only what's said is kept as given: a skill only
/// named is tried again at its next moment.
async fn give(
    app: &Shared,
    session: &str,
    skills: Vec<OnDisk>,
    agent: Option<Agent>,
) -> ApiResult<String> {
    let mut due = Vec::new();
    {
        let mut conn = app.db.acquire().await?;
        for mut s in skills {
            let key = s.key();
            if store::given(&mut conn, session, &key).await? {
                continue;
            }
            let (text, worth) = sending(&mut conn, &s).await?;
            s.text = text;
            let mut had = store::given_under(&mut conn, session, &key).await?;
            let named = had.iter().any(|k| k == NAMED);
            had.retain(|k| k != NAMED);
            due.push(Due {
                skill: s,
                worth,
                had,
                named,
            });
        }
    }
    let (text, keys) = render(&due, room(agent));
    let mut conn = app.db.acquire().await?;
    for k in keys {
        store::give(&mut conn, session, &k).await?;
    }
    Ok(text)
}

/// What a check's run with a part is given by kelve's hook, as a session
/// is given the person's skills: the lead, and the skill, fenced, holding
/// only the part (`core::skills::runs::pushed`).
pub fn for_run(s: &OnDisk) -> String {
    format!("{LEAD}\n\n{}", fenced(s, &s.text))
}

/// A skill's text as it's sent to the agent: without the parts being
/// checked (`skill_checks::held`), so the agent the runs start as never
/// reads them; without the parts that changed nothing in two checks at
/// their text, unless the person kept them anyway; and the parts the person
/// answered a question with first in their sections, where an agent reads
/// first.
pub async fn as_sent(conn: &mut kelve_store::Conn, s: &OnDisk) -> ApiResult<String> {
    Ok(sending(conn, s).await?.0)
}

/// A skill as it's sent (`as_sent`), with what each part sent is worth
/// giving when there's no room for all of them, by its key: a part whose
/// latest check found it changes what the agent does first; then one the
/// person answered that isn't checked yet; then the rest.
async fn sending(
    conn: &mut kelve_store::Conn,
    s: &OnDisk,
) -> ApiResult<(String, HashMap<String, Worth>)> {
    let mut worth = HashMap::new();
    let Some(skill) = kelve_store::skills::by_name(conn, &s.root, &s.name).await? else {
        return Ok((s.text.clone(), worth));
    };
    let checked = crate::skill_checks::held(conn, skill.id).await?;
    let mut held_back = Vec::new();
    let mut answered = Vec::new();
    for p in kelve_store::skills::parts(conn, skill.id, false).await? {
        if checked.contains(&p.id) || !crate::skill_checks::sent(conn, &p).await? {
            held_back.push(p.heading);
            continue;
        }
        let was_answered = kelve_store::candidates::evidence_for_part(conn, p.id)
            .await?
            .iter()
            .any(|e| e.decision.is_some());
        let w = if p.state == kelve_core::views::CheckVerdict::Changes.state() {
            Worth::Changes
        } else if was_answered && p.state == "unchecked" {
            Worth::Answered
        } else {
            Worth::Rest
        };
        worth.insert(p.key.clone(), w);
        if was_answered {
            answered.push(p.heading);
        }
    }
    if held_back.is_empty() && answered.is_empty() {
        return Ok((s.text.clone(), worth));
    }
    let mut parsed = kelve_core::skills::Skill::parse(&s.text);
    for heading in &held_back {
        let _ = parsed.remove_part(heading);
    }
    parsed.first_in_sections(&answered);
    let sent = parsed.write();
    // Already in that order: as it was, byte for byte.
    if held_back.is_empty() && kelve_core::skills::Skill::parse(&s.text).parts() == parsed.parts() {
        return Ok((s.text.clone(), worth));
    }
    Ok((sent, worth))
}

/// The skills a session starts with: the person's Everywhere, and the
/// project's.
fn starting(app: &Shared, root: &str) -> Vec<OnDisk> {
    files::all(app, Some(root))
        .into_iter()
        .filter(|s| !s.root.is_empty() || s.name == WorkKind::Everywhere.name())
        .collect()
}

/// The person sends a message: the skills the session starts with, the
/// first time, and, once, what the agent followed of them last time.
pub async fn at_prompt(
    app: &Shared,
    session: &str,
    cwd: &str,
    agent: Option<Agent>,
) -> ApiResult<String> {
    let root = super::repo_of(cwd).await;
    let mut out = give(app, session, starting(app, &root), agent).await?;
    if let Some(line) = held_last_time(app, session).await? {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(&line);
    }
    Ok(out)
}

/// What the agent followed of the person's skills in the latest piece of
/// work a debrief said so of, said once a session: the loop's reward, at
/// the front of the next piece of work.
async fn held_last_time(app: &Shared, session: &str) -> ApiResult<Option<String>> {
    let mut conn = app.db.acquire().await?;
    let Some(latest) = kelve_store::home::held_events(&mut conn, 0, 1).await?.pop() else {
        return Ok(None);
    };
    let key = format!("held:{}", latest.debrief);
    if store::given(&mut conn, session, &key).await? {
        return Ok(None);
    }
    store::give(&mut conn, session, &key).await?;
    Ok(Some(format!(
        "kelve: last time, in {}, you followed {} the person taught you. Say so in a line as you start, and keep to them.",
        latest.title,
        if latest.held == 1 {
            "1 thing".to_string()
        } else {
            format!("{} things", latest.held)
        }
    )))
}

/// The agent reads or edits a file: the skill for its kind of work, the
/// first time; and, for an agent whose hook doesn't see messages, the
/// skills the session starts with.
pub async fn on_file(
    app: &Shared,
    session: &str,
    cwd: &str,
    file: &str,
    agent: Option<Agent>,
) -> ApiResult<String> {
    let root = super::repo_of(cwd).await;
    let mut skills = starting(app, &root);
    let rel = Path::new(file)
        .strip_prefix(&root)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| file.to_string());
    if let Some(kind) = kind_of(&rel).filter(|k| *k != WorkKind::Everywhere)
        && let Some(s) = files::one(app, "", kind.name())
    {
        skills.push(s);
    }
    give(app, session, skills, agent).await
}

/// The agent compacted its conversation: what the session was given is
/// summarised away, so it's forgotten, and the skills the session starts
/// with are given again now; a kind's skill comes again with its next file.
/// What it followed last time was said once, and isn't again.
pub async fn after_compacting(
    app: &Shared,
    session: &str,
    cwd: &str,
    agent: Option<Agent>,
) -> ApiResult<String> {
    {
        let mut conn = app.db.acquire().await?;
        store::forget_given(&mut conn, session).await?;
    }
    let root = super::repo_of(cwd).await;
    give(app, session, starting(app, &root), agent).await
}
