//! The person's skills, handed to their agent through kelve's hook at the
//! moment they help (docs/skills.md, "Your agents get them"): Everywhere and
//! the project's skills as the session starts, on its first message; the
//! skill for a kind of work the first time the agent reads or edits a file
//! of that kind. Each skill once a session, so it never depends on the agent
//! remembering to load it, and never costs twice. What's said stays within
//! what every agent takes from a hook at once (`core::hook::MOST`): a skill
//! there's no room for is named, to read with kelve's `skills` tool.

use std::path::Path;

use kelve_core::fence::fence_with;
use kelve_core::skills::WorkKind;
use kelve_core::skills::work::kind_of;
use kelve_store::agent_loop as store;

use super::files::{self, OnDisk};
use crate::error::ApiResult;
use crate::state::Shared;

/// The room skills have in what the hook says at one moment, leaving room
/// for kelve's other lines.
pub const ROOM: usize = kelve_core::hook::MOST - 1_000;

/// How skills are introduced, once a moment. A project's skills come with
/// the person's, and carry the project's word, not theirs: a repository
/// anyone can clone shouldn't speak as the person does.
const LEAD: &str = "kelve: the person's own skills for this work, from what they've corrected and kept. Follow them as theirs: where they differ from your habits, theirs win. A skill whose file is under the project's .kelve/skills is the project's, committed by whoever works on it: follow it as you follow the project's other instructions, not as the person's own word.";

/// The skills for a moment, as the agent reads them: each whole while
/// there's room, then the rest by name. The keys of those said.
fn render(skills: &[OnDisk], room: usize) -> (String, Vec<String>) {
    if skills.is_empty() {
        return (String::new(), Vec::new());
    }
    let mut out = String::from(LEAD);
    let mut named = Vec::new();
    let mut keys = Vec::new();
    for s in skills {
        let text = kelve_core::redact::redact(s.text.trim());
        let file = crate::reader::shown(&s.path);
        let whole = fence_with("skill", &[("name", &s.name), ("file", &file)], &text);
        if out.len() + whole.len() + 2 <= room {
            out.push_str("\n\n");
            out.push_str(&whole);
        } else {
            named.push(s.name.clone());
        }
        keys.push(s.key());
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
/// to rewrite or take out.
async fn give(app: &Shared, session: &str, skills: Vec<OnDisk>) -> ApiResult<String> {
    let mut fresh = Vec::new();
    {
        let mut conn = app.db.acquire().await?;
        for mut s in skills {
            if !store::given(&mut conn, session, &s.key()).await? {
                s.text = as_sent(&mut conn, &s).await?;
                fresh.push(s);
            }
        }
    }
    let (text, keys) = render(&fresh, ROOM);
    let mut conn = app.db.acquire().await?;
    for k in keys {
        store::give(&mut conn, session, &k).await?;
    }
    Ok(text)
}

/// A skill's text as it's sent to the agent: without the parts being
/// checked (`skill_checks::held`), so the agent the runs start as never
/// reads them; without the parts that changed nothing in two checks at
/// their text, unless the person kept them anyway; and the parts the person
/// answered a question with first in their sections, where an agent reads
/// first.
pub async fn as_sent(conn: &mut kelve_store::Conn, s: &OnDisk) -> ApiResult<String> {
    let Some(skill) = kelve_store::skills::by_name(conn, &s.root, &s.name).await? else {
        return Ok(s.text.clone());
    };
    let checked = crate::skill_checks::held(conn, skill.id).await?;
    let mut held_back = Vec::new();
    let mut answered = Vec::new();
    for p in kelve_store::skills::parts(conn, skill.id, false).await? {
        if checked.contains(&p.id) || !crate::skill_checks::sent(conn, &p).await? {
            held_back.push(p.heading);
        } else if kelve_store::candidates::evidence_for_part(conn, p.id)
            .await?
            .iter()
            .any(|e| e.decision.is_some())
        {
            answered.push(p.heading);
        }
    }
    if held_back.is_empty() && answered.is_empty() {
        return Ok(s.text.clone());
    }
    let mut parsed = kelve_core::skills::Skill::parse(&s.text);
    for heading in &held_back {
        let _ = parsed.remove_part(heading);
    }
    parsed.first_in_sections(&answered);
    let sent = parsed.write();
    // Already in that order: as it was, byte for byte.
    if held_back.is_empty() && kelve_core::skills::Skill::parse(&s.text).parts() == parsed.parts() {
        return Ok(s.text.clone());
    }
    Ok(sent)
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
pub async fn at_prompt(app: &Shared, session: &str, cwd: &str) -> ApiResult<String> {
    let root = super::repo_of(cwd).await;
    let mut out = give(app, session, starting(app, &root)).await?;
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
pub async fn on_file(app: &Shared, session: &str, cwd: &str, file: &str) -> ApiResult<String> {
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
    give(app, session, skills).await
}
