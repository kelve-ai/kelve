//! A hand-over's trace: what the agent did in the work it handed over, in
//! order, for finding what it decided (`core::trace`). The session log
//! kelve's hook keeps (`store::session_log`), and, where kelve can read
//! it, the agent's own transcript since the session last handed over other
//! work (`engine::transcript`), merged. With no transcript, or one that
//! can't be read, the log alone. Nothing here leaves: a trace goes only
//! into a job's material, to the person's own model.

use std::path::{Path, PathBuf};

use kelve_core::hook::Agent;
use kelve_core::trace::{Ended, Event, Kind, Trace, merge};
use kelve_store::session_log::{self, Logged, NewEvent};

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
    }
}

/// One session's part in a piece of work: from when, to when.
struct Window {
    session: String,
    from: i64,
    to: Option<i64>,
}

/// A hand-over's trace: for each session that handed this work over, the
/// log and its transcript from the turn after the session last handed over
/// other work, to the person's next message after it handed this over, or
/// to now; the sessions in the order they began. The same hand-over gives
/// the same trace each time it's asked, but for what's happened since in a
/// turn still going.
pub async fn for_handover(app: &Shared, handover: i64) -> ApiResult<Trace> {
    let windows = windows(app, handover).await?;
    let mut parts: Vec<Vec<Event>> = Vec::new();
    for w in windows {
        let (log, transcript) = {
            let mut conn = app.db.acquire().await?;
            let log: Vec<Event> = session_log::events(&mut conn, &w.session, w.from, w.to)
                .await?
                .into_iter()
                .map(event_of)
                .collect();
            (log, session_log::transcript(&mut conn, &w.session).await?)
        };
        let read = match transcript {
            Some(t) => read(Agent::parse(&t.agent), PathBuf::from(&t.path), w.from, w.to).await,
            None => Vec::new(),
        };
        if let Some(last) = read.iter().filter_map(|e| e.at).max() {
            let mut conn = app.db.acquire().await?;
            session_log::read_to(&mut conn, &w.session, last).await?;
        }
        let events = merge(&log, &read);
        if !events.is_empty() {
            parts.push(events);
        }
    }
    parts.sort_by_key(|p| p.iter().find_map(|e| e.at).unwrap_or(i64::MAX));
    Ok(Trace {
        events: parts.into_iter().flatten().collect(),
    })
}

/// A transcript's events in a window, read off the async threads; nothing
/// when the agent has no reader or the file can't be read.
async fn read(agent: Option<Agent>, path: PathBuf, from: i64, to: Option<i64>) -> Vec<Event> {
    let Some(agent) = agent else {
        return Vec::new();
    };
    if !readable(&path.display().to_string()) {
        return Vec::new();
    }
    let read =
        tokio::task::spawn_blocking(move || kelve_engine::transcript::read(agent, &path, from))
            .await
            .unwrap_or_default();
    read.into_iter()
        .filter(|e| match (e.at, to) {
            (Some(at), Some(to)) => at < to,
            _ => true,
        })
        .collect()
}

/// Each session's window on a hand-over's work.
async fn windows(app: &Shared, handover: i64) -> ApiResult<Vec<Window>> {
    let mut conn = app.db.acquire().await?;
    let work = session_log::work_handovers(&mut conn, handover).await?;
    let ids: Vec<i64> = work.iter().map(|h| h.id).collect();
    let mut sessions: Vec<(String, i64, i64)> = Vec::new();
    for h in &work {
        match sessions.iter_mut().find(|(s, _, _)| *s == h.session) {
            Some((_, first, last)) => {
                *first = (*first).min(h.at);
                *last = (*last).max(h.at);
            }
            None => sessions.push((h.session.clone(), h.at, h.at)),
        }
    }
    let mut out = Vec::new();
    for (session, first, last) in sessions {
        let before = session_log::handed_over_before(&mut conn, &session, first, &ids).await?;
        // The person's first message after that hand-over, when it came
        // before this work's; else just after the hand-over itself.
        let from = match before {
            Some(at) => match session_log::next_prompt(&mut conn, &session, at).await? {
                Some(p) if p <= first => p,
                _ => at + 1,
            },
            None => 0,
        };
        let to = session_log::next_prompt(&mut conn, &session, last).await?;
        out.push(Window { session, from, to });
    }
    Ok(out)
}
