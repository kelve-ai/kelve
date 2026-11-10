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
//! again at its next moment. It's said as `core::skills::give` says it,
//! as a verified run's hook says it too (`core::hook::bench`).

use std::collections::HashMap;
use std::path::Path;

use kelve_core::hook::Agent;
use kelve_core::skills::WorkKind;
use kelve_core::skills::fit::Worth;
use kelve_core::skills::give::{self, Due, NAMED, Whole};
use kelve_core::skills::work::kind_of;
use kelve_store::agent_loop as store;

use super::files::{self, OnDisk};
use crate::error::ApiResult;
use crate::state::Shared;

/// A skill due at a moment, as `core::skills::give` says it.
fn due(
    s: &OnDisk,
    text: String,
    worth: HashMap<String, Worth>,
    had: Vec<String>,
    named: bool,
) -> Due {
    Due {
        name: s.name.clone(),
        key: s.key(),
        file: crate::reader::shown(&s.path),
        project: !s.root.is_empty(),
        text,
        worth,
        had,
        named,
    }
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
        for s in skills {
            let key = s.key();
            if store::given(&mut conn, session, &key).await? {
                continue;
            }
            let (text, worth) = sending(&mut conn, &s).await?;
            let mut had = store::given_under(&mut conn, session, &key).await?;
            let named = had.iter().any(|k| k == NAMED);
            had.retain(|k| k != NAMED);
            due.push(self::due(&s, text, worth, had, named));
        }
    }
    let (text, keys) = give::render(&due, give::room(agent), Whole::SkillsTool);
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
    format!(
        "{}\n\n{}",
        give::lead(!s.root.is_empty()),
        give::fenced(&s.name, &crate::reader::shown(&s.path), &s.text)
    )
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
