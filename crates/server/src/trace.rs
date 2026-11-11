//! A hand-over's trace: what the agent did in the work it handed over, in
//! order, for finding what it decided (`core::trace`). The session log
//! kelve's hook keeps (`store::session_log`), and, where kelve can read
//! it, the agent's own transcript and its subagents'
//! (`engine::transcript`), merged. With no transcript, or one that can't
//! be read, the log alone. Nothing here leaves: a trace goes only into a
//! job's material, to the person's own model.
//!
//! Nothing the agent did goes into two logs. kelve keeps, for each session
//! and each folder handed over, how far its events have been taken into a
//! log (`session_taken`). As a hand-over's log is first found, it takes
//! what hasn't been taken (`take`): from the session that handed over, up
//! to the end of the turn it handed over in; and from any other session
//! that worked in the same folder, up to the hand-over. Each session's
//! stretch is kept (`log_windows`) and marked taken, so handing over again
//! takes only what's new since. Work handed over again joins its log, which
//! is then every stretch its hand-overs took, in order. A session's events
//! from work in another folder are never taken. A session with nothing
//! taken yet, from before kelve kept this, starts where it last handed
//! anything over, or at its start.

use std::path::{Path, PathBuf};

use kelve_core::hook::Agent;
use kelve_core::trace::{Ended, Event, Kind, Subagent, Trace, merge};
use kelve_store::session_log::{self, Logged, NewEvent};
use serde_json::Value;

use crate::error::ApiResult;
use crate::moment::MomentIn;
use crate::state::Shared;

/// Keeps what the session log keeps of a moment, and where its session's
/// transcript is. Secrets are stripped again before anything is kept. What
/// can't be kept is logged and let go: the hook's work goes on.
pub async fn keep(app: &Shared, session: &str, agent: &str, m: &MomentIn) {
    if let Err(e) = keep_or_fail(app, session, agent, m).await {
        tracing::warn!(error = %e.message, "couldn't keep a moment in the session log");
    }
}

async fn keep_or_fail(app: &Shared, session: &str, agent: &str, m: &MomentIn) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    if let Some(path) = m.transcript.as_deref().filter(|p| readable(p)) {
        session_log::keep_transcript(&mut conn, session, agent, path).await?;
    }
    let Some(step) = &m.step else {
        return Ok(());
    };
    if Kind::parse(&step.kind).is_none() {
        return Ok(());
    }
    let clean = |t: &Option<String>| t.as_deref().map(kelve_core::redact::redact);
    let (input, error, text) = (clean(&step.input), clean(&step.error), clean(&step.text));
    let ended = step
        .ended
        .as_deref()
        .and_then(Ended::parse)
        .map(Ended::name);
    session_log::log(
        &mut conn,
        session,
        agent,
        &NewEvent {
            kind: &step.kind,
            call: step.call.as_deref(),
            tool: step.tool.as_deref(),
            input: input.as_deref(),
            ended,
            size: step.size,
            error: error.as_deref(),
            text: text.as_deref(),
            cwd: Some(m.cwd.as_str()).filter(|c| !c.is_empty()),
            subagent: step.subagent.as_deref(),
        },
    )
    .await?;
    Ok(())
}

/// Whether a transcript's path is one kelve would read: absolute, a JSONL
/// file.
fn readable(path: &str) -> bool {
    let p = Path::new(path);
    p.is_absolute() && p.extension().is_some_and(|e| e == "jsonl")
}

/// An event as the log kept it.
fn event_of(l: Logged) -> Event {
    Event {
        kind: Kind::parse(&l.kind),
        at: Some(l.at),
        call: l.call,
        tool: l.tool,
        input: l.input,
        ended: l.ended.as_deref().and_then(Ended::parse),
        size: l.size,
        error: l.error,
        text: l.text,
        cwd: l.cwd,
        by: l.subagent,
    }
}

/// What one hand-over took into its log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Taken {
    pub handover: i64,
    pub trace: Trace,
}

/// Takes what a hand-over's log takes, once: for each session, its window
/// from where it was last taken to, and each session marked taken to its
/// window's end. The handing session's window runs to the end of the turn
/// it handed over in (the person's next message, the session's next
/// hand-over, or now); another session's, to the hand-over. Done in one
/// step, so two hand-overs never take the same events.
pub async fn take(app: &Shared, handover: i64, debrief: i64) -> ApiResult<()> {
    use sqlx::Connection;
    let mut conn = app.db.acquire().await?;
    let mut tx = conn.begin_with("begin immediate").await?;
    if session_log::has_windows(&mut tx, handover).await? {
        return Ok(());
    }
    let Some(h) = kelve_store::handovers::get(&mut tx, handover).await? else {
        return Ok(());
    };
    let root = h.root.trim_end_matches('/').to_string();
    let now = kelve_store::now();
    let mut sessions: Vec<String> = Vec::new();
    if !h.session.is_empty() {
        sessions.push(h.session.clone());
    }
    sessions.extend(session_log::sessions_in(&mut tx, &root, h.at, &h.session).await?);
    let mut windows: Vec<(String, i64, i64)> = Vec::new();
    for session in sessions {
        let own = session == h.session;
        let from = match session_log::taken(&mut tx, &session, &root).await? {
            Some(to) => to,
            // Before kelve kept this: from where it last handed anything
            // over (the person's next message after it, when that came
            // first), or from its start.
            None => match session_log::handed_over_before(&mut tx, &session, h.at).await? {
                Some(at) => match session_log::next_prompt(&mut tx, &session, at).await? {
                    Some(p) if p <= h.at => p,
                    _ => at + 1,
                },
                None => 0,
            },
        };
        let mut to = h.at + 1;
        if own {
            let mut end = now + 1;
            if let Some(p) = session_log::next_prompt(&mut tx, &session, h.at).await? {
                end = end.min(p);
            }
            if let Some(next) = session_log::handed_over_after(&mut tx, &session, h.at).await? {
                end = end.min(next + 1);
            }
            to = to.max(end);
        }
        if to > from {
            windows.push((session, from, to));
        }
    }
    session_log::keep_windows(&mut tx, handover, debrief, &root, &windows).await?;
    tx.commit().await?;
    Ok(())
}

/// What each hand-over of a hand-over's log took, in the order they were
/// handed over, taking this hand-over's first if it hasn't yet.
pub async fn for_log(app: &Shared, handover: i64, debrief: i64) -> ApiResult<Vec<Taken>> {
    take(app, handover, debrief).await?;
    taken(app, debrief).await
}

/// What each hand-over of a log took, as it's been taken: nothing is
/// taken here.
async fn taken(app: &Shared, debrief: i64) -> ApiResult<Vec<Taken>> {
    let windows = {
        let mut conn = app.db.acquire().await?;
        session_log::windows(&mut conn, debrief).await?
    };
    let mut out: Vec<Taken> = Vec::new();
    for w in windows {
        let part = window(app, &w).await?;
        if out.last().is_none_or(|t| t.handover != w.handover) {
            out.push(Taken {
                handover: w.handover,
                trace: Trace::default(),
            });
        }
        if let Some(last) = out.last_mut() {
            last.trace.events.extend(part.events);
            last.trace.subagents.extend(part.subagents);
        }
    }
    out.retain(|t| !t.trace.events.is_empty());
    Ok(out)
}

/// A hand-over's log's whole trace, as taken so far: every hand-over's in
/// order. Nothing is taken here; with nothing taken, nothing.
pub async fn for_handover(app: &Shared, handover: i64) -> ApiResult<Trace> {
    let debrief = {
        let mut conn = app.db.acquire().await?;
        kelve_store::home::debrief_of(&mut conn, handover).await?
    };
    let Some(debrief) = debrief else {
        return Ok(Trace::default());
    };
    let mut trace = Trace::default();
    for t in taken(app, debrief).await? {
        trace.events.extend(t.trace.events);
        trace.subagents.extend(t.trace.subagents);
    }
    Ok(trace)
}

/// One session's window: its log and its transcript, with its subagents',
/// merged; only what it did in the folder handed over.
async fn window(app: &Shared, w: &session_log::Window) -> ApiResult<Trace> {
    let (log, transcript) = {
        let mut conn = app.db.acquire().await?;
        let log: Vec<Event> = session_log::events(&mut conn, &w.session, w.from_at, Some(w.to_at))
            .await?
            .into_iter()
            .map(event_of)
            .collect();
        (log, session_log::transcript(&mut conn, &w.session).await?)
    };
    let read = match &transcript {
        Some(t) => {
            read(
                Agent::parse(&t.agent),
                PathBuf::from(&t.path),
                w.from_at,
                Some(w.to_at),
            )
            .await
        }
        None => kelve_engine::transcript::Read::default(),
    };
    if let Some(last) = read
        .events
        .iter()
        .filter(|e| e.by.is_none())
        .filter_map(|e| e.at)
        .max()
    {
        let mut conn = app.db.acquire().await?;
        session_log::read_to(&mut conn, &w.session, last).await?;
    }
    let own_log: Vec<Event> = log.iter().filter(|e| e.by.is_none()).cloned().collect();
    let own_read: Vec<Event> = read
        .events
        .iter()
        .filter(|e| e.by.is_none())
        .cloned()
        .collect();
    let own = merge(&own_log, &own_read);
    let mut subagents: Vec<Subagent> = read.subagents.clone();
    // Subagents only the hook saw, with no transcript of their own.
    for e in &log {
        if let Some(id) = &e.by
            && !subagents.iter().any(|s| &s.id == id)
        {
            subagents.push(Subagent {
                id: id.clone(),
                ..Subagent::default()
            });
        }
    }
    let mut events: Vec<Event> = Vec::new();
    let own_session = {
        let mut conn = app.db.acquire().await?;
        kelve_store::handovers::get(&mut conn, w.handover)
            .await?
            .is_some_and(|h| h.session == w.session)
    };
    for e in own {
        if in_folder(&e, &w.root, own_session) {
            events.push(e);
        }
    }
    // A subagent is taken with the call that started it; one the hook saw
    // with no transcript, by the folder it worked in.
    let calls: std::collections::HashSet<String> =
        events.iter().filter_map(|e| e.call.clone()).collect();
    let mut kept: Vec<Subagent> = Vec::new();
    for sub in subagents {
        let theirs_log: Vec<Event> = log
            .iter()
            .filter(|e| e.by.as_deref() == Some(sub.id.as_str()))
            .cloned()
            .collect();
        let theirs_read: Vec<Event> = read
            .events
            .iter()
            .filter(|e| e.by.as_deref() == Some(sub.id.as_str()))
            .cloned()
            .collect();
        let started_here = sub.call.as_deref().is_some_and(|c| calls.contains(c))
            || read.subagents.iter().any(|s| s.id == sub.id);
        let mut theirs = merge(&theirs_log, &theirs_read);
        if !started_here {
            theirs.retain(|e| in_folder(e, &w.root, false));
        }
        if theirs.is_empty() {
            continue;
        }
        for e in &mut theirs {
            e.by = Some(sub.id.clone());
        }
        events.extend(theirs);
        kept.push(sub);
    }
    Ok(Trace {
        events,
        subagents: kept,
    })
}

/// Whether a path is the folder, or inside it.
fn under(path: &str, root: &str) -> bool {
    let path = path.trim_end_matches('/');
    !root.is_empty() && (path == root || path.starts_with(&format!("{root}/")))
}

/// The files a tool call's input names in its own fields for one.
fn files_named(input: &str) -> Vec<String> {
    let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(input) else {
        return Vec::new();
    };
    ["file_path", "path", "notebook_path"]
        .iter()
        .filter_map(|k| fields.get(*k).and_then(Value::as_str))
        .filter(|p| p.starts_with('/'))
        .map(str::to_string)
        .collect()
}

/// Tools that change a file, by the agent's name for them, lowercase.
const CHANGES: [&str; 8] = [
    "edit",
    "multiedit",
    "write",
    "notebookedit",
    "str_replace",
    "replace",
    "write_file",
    "create",
];

/// Whether an event is of the work in a folder: a tool call that names a
/// file in it; one that changes a file elsewhere never is; any other by
/// where the agent was, or, where that wasn't said, for the session that
/// handed over. The person's messages and the agent's words in the session
/// that handed over, wherever it was; another session's, when it was in
/// the folder.
pub(crate) fn in_folder(e: &Event, root: &str, own: bool) -> bool {
    let root = root.trim_end_matches('/');
    let cwd_in = e.cwd.as_deref().map(|c| under(c, root));
    if e.kind != Some(Kind::Tool) {
        return own || cwd_in == Some(true);
    }
    let input = e.input.as_deref().unwrap_or_default();
    let names = files_named(input);
    if names.iter().any(|p| under(p, root)) || input.contains(&format!("{root}/")) {
        return true;
    }
    let tool = e
        .tool
        .as_deref()
        .unwrap_or_default()
        .rsplit("__")
        .next()
        .unwrap_or_default()
        .to_lowercase();
    if !names.is_empty() && CHANGES.contains(&tool.as_str()) {
        return false;
    }
    cwd_in.unwrap_or(own)
}

/// A transcript's events in a window, with its subagents', read off the
/// async threads; nothing when the agent has no reader or the file can't
/// be read. A subagent's events are all of its own, wherever they fall.
async fn read(
    agent: Option<Agent>,
    path: PathBuf,
    from: i64,
    to: Option<i64>,
) -> kelve_engine::transcript::Read {
    let Some(agent) = agent else {
        return kelve_engine::transcript::Read::default();
    };
    if !readable(&path.display().to_string()) {
        return kelve_engine::transcript::Read::default();
    }
    let mut read = tokio::task::spawn_blocking(move || {
        kelve_engine::transcript::read_with_subagents(agent, &path, from)
    })
    .await
    .unwrap_or_default();
    // The session's own, to the window's end; a subagent's, all of its own.
    read.events.retain(|e| match (&e.by, e.at, to) {
        (None, Some(at), Some(to)) => at < to,
        _ => true,
    });
    read
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(input: &str, cwd: Option<&str>) -> Event {
        Event {
            kind: Some(Kind::Tool),
            tool: Some("Read".into()),
            input: Some(input.into()),
            cwd: cwd.map(str::to_string),
            ..Event::default()
        }
    }

    #[test]
    fn only_work_in_the_folder_handed_over_is_taken() {
        let root = "/w/app";
        // A file in it, wherever the agent was.
        assert!(in_folder(
            &tool(r#"{"file_path":"/w/app/src/a.rs"}"#, Some("/elsewhere")),
            root,
            false
        ));
        // A file changed in another repository, wherever the agent was.
        let mut edit = tool(r#"{"file_path":"/w/other/a.rs"}"#, Some("/w/app"));
        edit.tool = Some("Edit".into());
        assert!(!in_folder(&edit, root, true));
        // One read there, by where the agent was.
        assert!(in_folder(
            &tool(r#"{"file_path":"/w/other/a.rs"}"#, Some("/w/app")),
            root,
            false
        ));
        assert!(!in_folder(
            &tool(r#"{"file_path":"/w/other/a.rs"}"#, Some("/w/other")),
            root,
            true
        ));
        // A command, by where the agent was.
        assert!(in_folder(
            &tool(r#"{"command":"cargo test"}"#, Some("/w/app/crates")),
            root,
            false
        ));
        assert!(!in_folder(
            &tool(r#"{"command":"cargo test"}"#, Some("/w/other")),
            root,
            true
        ));
        // `/w/application` isn't inside `/w/app`.
        assert!(!in_folder(
            &tool(r#"{"command":"ls"}"#, Some("/w/application")),
            root,
            true
        ));
        // Where it was isn't known, from before kelve kept it: the handing
        // session's own, not another's.
        assert!(in_folder(&tool(r#"{"command":"ls"}"#, None), root, true));
        assert!(!in_folder(&tool(r#"{"command":"ls"}"#, None), root, false));
        // The person's words: the handing session's wherever; another's in
        // the folder only.
        let said = |cwd: Option<&str>| Event {
            kind: Some(Kind::Prompt),
            text: Some("Fix it".into()),
            cwd: cwd.map(str::to_string),
            ..Event::default()
        };
        assert!(in_folder(&said(Some("/w/other")), root, true));
        assert!(!in_folder(&said(Some("/w/other")), root, false));
        assert!(in_folder(&said(Some("/w/app")), root, false));
    }
}
