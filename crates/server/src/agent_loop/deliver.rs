//! The person's skills, handed to their agent through kelve's hook at the
//! moment they help (docs/skills.md, "Your agents get them"): Everywhere and
//! the project's skills as the session starts, on its first message; the
//! skill for a kind of work the first time the agent reads or edits a file
//! of that kind. Each skill once a session, so it never depends on the agent
//! remembering to load it, and never costs twice. What's said stays within
//! what every agent takes from a hook at once (`core::hook::MOST`): a skill
//! there's no room for is named, to read with kelve's `skills` tool.
//!
//! And, as the agent's turn ends, a line when kelve's jobs wait for it, so
//! it does them before it goes quiet.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex};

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
/// A part the checks found failed, or making no difference and not kept
/// anyway, is left out: it would teach the agent what didn't work.
async fn give(app: &Shared, session: &str, skills: Vec<OnDisk>) -> ApiResult<String> {
    let mut fresh = Vec::new();
    {
        let mut conn = app.db.acquire().await?;
        for mut s in skills {
            if !store::given(&mut conn, session, &s.key()).await? {
                s.text = without_dead_parts(&mut conn, &s).await?;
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

/// A skill's text without the parts that failed their checks, or made no
/// difference and weren't kept anyway.
async fn without_dead_parts(conn: &mut kelve_store::Conn, s: &OnDisk) -> ApiResult<String> {
    let Some(skill) = kelve_store::skills::by_name(conn, &s.root, &s.name).await? else {
        return Ok(s.text.clone());
    };
    let dead: Vec<String> = kelve_store::skills::parts(conn, skill.id, false)
        .await?
        .into_iter()
        .filter(|p| p.state == "failed" || (p.state == "no_difference" && !p.kept))
        .map(|p| p.heading)
        .collect();
    if dead.is_empty() {
        return Ok(s.text.clone());
    }
    let mut parsed = kelve_core::skills::Skill::parse(&s.text);
    for heading in &dead {
        let _ = parsed.remove_part(heading);
    }
    Ok(parsed.write())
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

/// What sessions were last told is waiting for them, by how many.
static TOLD: LazyLock<Mutex<HashMap<String, i64>>> = LazyLock::new(Default::default);

/// As the agent's turn ends: a line when kelve's jobs of the loop wait for
/// it that it hasn't been told of, so it does them before going quiet. Only
/// the jobs for its own work, or its repositories: never another project's.
pub async fn waiting(app: &Shared, session: &str) -> ApiResult<String> {
    let n = {
        let mut conn = app.db.acquire().await?;
        store::waiting_jobs_for(&mut conn, session).await?
    };
    let Ok(mut told) = TOLD.lock() else {
        return Ok(String::new());
    };
    if n == 0 {
        told.remove(session);
        return Ok(String::new());
    }
    if told.get(session).is_some_and(|t| *t >= n) {
        return Ok(String::new());
    }
    told.insert(session.to_string(), n);
    if told.len() > 512 {
        told.clear();
    }
    Ok(format!(
        "kelve: {n} {} waiting for you: the person's debrief, research, an explanation or learning from what they changed. Before you hand back, take {} with kelve's next_job, do each as it says, and hand each in with hand_in, until there are none; then tell them, in a sentence, what you did.",
        if n == 1 { "job is" } else { "jobs are" },
        if n == 1 { "it" } else { "them" },
    ))
}
