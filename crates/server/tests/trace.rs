//! A hand-over's trace: kelve's hook logs each session in order, keeps
//! where its transcript is, and at hand-over the log and the transcript
//! since the session last handed anything over, before kelve kept what
//! each log took, become one trace, or the log alone when the transcript
//! can't be read; what it took stays its own.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::Path;

use axum::Json;
use axum::extract::State;
use kelve_core::hook::{Agent, moment};
use kelve_core::trace::{Ended, Kind, reduce};
use kelve_server::auth::Agent as AgentCaller;
use kelve_server::moment::MomentIn;
use kelve_server::state::Shared;
use kelve_store::handovers::NewHandover;
use serde_json::{Value, json};

/// The hook's event, as `kelve moment` passes it on, at kelve.
async fn hook(app: &Shared, on: &str, event: Value) {
    let m = moment(Agent::Claude, on, &event).expect("a moment");
    let m: MomentIn = serde_json::from_value(serde_json::to_value(&m).unwrap()).unwrap();
    let _ = kelve_server::moment::moment(State(app.clone()), AgentCaller, Json(m))
        .await
        .unwrap();
    // Each event its own millisecond.
    tokio::time::sleep(std::time::Duration::from_millis(3)).await;
}

async fn handed_over(app: &Shared, root: &Path, session: &str) -> i64 {
    let root = root.display().to_string();
    let mut conn = app.db.acquire().await.unwrap();
    let id = kelve_store::handovers::add(
        &mut conn,
        &NewHandover {
            root: &root,
            change: "since main",
            agent: "claude",
            session,
            title: "Add --json",
            ..NewHandover::default()
        },
        &[],
    )
    .await
    .unwrap();
    drop(conn);
    tokio::time::sleep(std::time::Duration::from_millis(3)).await;
    id
}

fn event(session: &str, cwd: &Path, transcript: &Path, more: Value) -> Value {
    let mut e = json!({ "session_id": session, "cwd": cwd.display().to_string(),
        "transcript_path": transcript.display().to_string() });
    for (k, v) in more.as_object().unwrap() {
        e[k] = v.clone();
    }
    e
}

/// What a hand-over took into its log, as one trace: taken the first time.
async fn taken(app: &Shared, handover: i64) -> kelve_core::trace::Trace {
    let mut trace = kelve_core::trace::Trace::default();
    for t in kelve_server::trace::for_log(app, handover, 1)
        .await
        .unwrap()
    {
        trace.events.extend(t.trace.events);
        trace.subagents.extend(t.trace.subagents);
    }
    trace
}

fn iso(ms: i64) -> String {
    kelve_core::Timestamp(chrono::DateTime::from_timestamp_millis(ms).unwrap()).to_string()
}

#[tokio::test]
async fn a_handovers_trace_is_its_log_and_its_transcript_merged() {
    let app = common::kelve().await;
    let dir = common::folder(&[("src/cli.rs", "fn main() {}\n")]);
    let transcript = dir.join("s.jsonl");
    let at = |more| event("s", &dir, &transcript, more);
    // Work handed over before: none of it is this hand-over's.
    hook(
        &app,
        "UserPromptSubmit",
        at(json!({ "prompt": "Earlier work" })),
    )
    .await;
    hook(
        &app,
        "PostToolUse",
        at(json!({ "tool_name": "Bash", "tool_use_id": "t0",
        "tool_input": { "command": "ls" }, "tool_response": { "stdout": "a" } })),
    )
    .await;
    handed_over(&app, &dir, "s").await;
    hook(
        &app,
        "Stop",
        at(json!({ "last_assistant_message": "Handed over." })),
    )
    .await;
    // This work.
    hook(
        &app,
        "UserPromptSubmit",
        at(json!({ "prompt": "Add a --json flag" })),
    )
    .await;
    hook(
        &app,
        "PostToolUse",
        at(json!({ "tool_name": "Grep", "tool_use_id": "t1",
        "tool_input": { "pattern": "fn main" }, "tool_response": { "content": "src/cli.rs" } })),
    )
    .await;
    // Grep is only logged: the session's last moment is still the message.
    {
        let mut conn = app.db.acquire().await.unwrap();
        let s = kelve_store::moments::sessions(&mut conn).await.unwrap();
        assert_eq!(s[0].what, "prompt");
    }
    hook(
        &app,
        "PostToolUseFailure",
        at(json!({ "tool_name": "Bash", "tool_use_id": "t2",
        "tool_input": { "command": "cargo test" }, "error": "error[E0308]: mismatched types" })),
    )
    .await;
    let id = handed_over(&app, &dir, "s").await;
    hook(
        &app,
        "Stop",
        at(json!({ "last_assistant_message": "Added --json." })),
    )
    .await;
    // The log alone, before there's a transcript to read.
    let trace = taken(&app, id).await;
    let kinds: Vec<Kind> = trace.events.iter().filter_map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        vec![Kind::Prompt, Kind::Tool, Kind::Tool, Kind::TurnEnd],
        "{trace:?}"
    );
    assert_eq!(trace.events[2].ended, Some(Ended::Failed));
    let text = reduce(&trace).text(0);
    assert!(text.starts_with("[1] Person: Add a --json flag"), "{text}");
    assert!(
        text.contains("[3] Tool Bash: cargo test → failed: error[E0308]"),
        "{text}"
    );
    assert!(!text.contains("Earlier work"));
    // The person writes again: that's after this work.
    hook(
        &app,
        "UserPromptSubmit",
        at(json!({ "prompt": "Thanks, next thing" })),
    )
    .await;
    // Now the transcript, as Claude Code writes it: the agent's words and
    // reasoning between the calls the log has.
    let logged = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::session_log::events(&mut conn, "s", 0, None)
            .await
            .unwrap()
    };
    let when = |seq: usize| logged[seq - 1].at;
    let lines = [
        json!({ "type": "user", "timestamp": iso(when(1)), "message": { "role": "user", "content": "Earlier work" } }),
        json!({ "type": "user", "timestamp": iso(when(4) + 1), "message": { "role": "user", "content": "Add a --json flag" } }),
        json!({ "type": "assistant", "timestamp": iso(when(4) + 2), "message": { "role": "assistant", "content": [
            { "type": "thinking", "thinking": "The flag goes in cli.rs.", "signature": "x" } ] } }),
        json!({ "type": "assistant", "timestamp": iso(when(5) - 1), "message": { "role": "assistant", "content": [
            { "type": "text", "text": "Finding main first." },
            { "type": "tool_use", "id": "t1", "name": "Grep", "input": { "pattern": "fn main" } } ] } }),
        json!({ "type": "user", "timestamp": iso(when(5)), "message": { "role": "user", "content": [
            { "type": "tool_result", "tool_use_id": "t1", "content": "src/cli.rs" } ] } }),
        json!({ "type": "assistant", "timestamp": iso(when(6) - 1), "message": { "role": "assistant", "content": [
            { "type": "tool_use", "id": "t2", "name": "Bash", "input": { "command": "cargo test" } } ] } }),
        json!({ "type": "assistant", "timestamp": iso(when(7)), "message": { "role": "assistant", "content": [
            { "type": "text", "text": "Added --json." } ] } }),
        json!({ "type": "user", "timestamp": iso(when(8) + 1), "message": { "role": "user", "content": "Thanks, next thing" } }),
    ];
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(&transcript, text).unwrap();
    let trace = taken(&app, id).await;
    let kinds: Vec<Kind> = trace.events.iter().filter_map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        vec![
            Kind::Prompt,
            Kind::Reasoning,
            Kind::Words,
            Kind::Tool,
            Kind::Tool,
            Kind::Words,
        ],
        "{trace:#?}"
    );
    // The transcript lags: the failure is the log's.
    assert_eq!(trace.events[4].ended, Some(Ended::Failed));
    let r = reduce(&trace);
    assert_eq!(r.segments.len(), 1);
    let text = r.text(0);
    assert!(
        text.contains("[2] Agent's reasoning (summary): The flag goes in cli.rs."),
        "{text}"
    );
    assert!(
        !text.contains("next thing") && !text.contains("Earlier"),
        "{text}"
    );
    // Kept how far it was read.
    let mut conn = app.db.acquire().await.unwrap();
    let t = kelve_store::session_log::transcript(&mut conn, "s")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(t.read_to, Some(when(7)));
    // A transcript that's gone: the log again.
    std::fs::remove_file(&transcript).unwrap();
    drop(conn);
    let trace = taken(&app, id).await;
    assert_eq!(trace.events.len(), 4);
}

#[tokio::test]
async fn a_moment_without_a_session_is_never_logged() {
    let app = common::kelve().await;
    let dir = common::folder(&[("a.txt", "a")]);
    let m = moment(
        Agent::Claude,
        "UserPromptSubmit",
        &json!({ "session_id": "", "cwd": dir.display().to_string(), "prompt": "x" }),
    )
    .unwrap();
    let m: MomentIn = serde_json::from_value(serde_json::to_value(&m).unwrap()).unwrap();
    let _ = kelve_server::moment::moment(State(app.clone()), AgentCaller, Json(m))
        .await
        .unwrap();
    let mut conn = app.db.acquire().await.unwrap();
    assert!(
        kelve_store::session_log::events(&mut conn, "", 0, None)
            .await
            .unwrap()
            .is_empty()
    );
}
