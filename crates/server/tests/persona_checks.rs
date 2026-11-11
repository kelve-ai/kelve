//! The persona's checks and what comes of them, through kelve's hook as the
//! agents call it: a check firing before a tool call in Claude Code's and
//! Codex's terms, and after it in Gemini CLI's, which has no moment before
//! one; twice a session at most; never stopping a call; what came of each
//! call counted as held or broken, and shown as the rule's health; a rule
//! kept while a session is open reaching it at its next message; and what a
//! call writes never kept, nor logged.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::extract::State;
use kelve_core::hook::{Agent, moment, reply};
use kelve_core::persona::{Check, Looks, Record, Scope, Triggers};
use kelve_server::auth::Agent as AgentCaller;
use kelve_server::moment::MomentIn;
use kelve_server::state::Shared;
use serde_json::{Value, json};

fn git(dir: &Path, args: &[&str]) {
    let ran = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "T")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "T")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}");
}

fn repo() -> std::path::PathBuf {
    let dir = common::folder(&[
        ("Cargo.toml", "[package]\nname = \"ledger\"\n"),
        ("src/lib.rs", "pub fn add() {}\n"),
    ]);
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    dir
}

/// The agent's event, as `kelve moment` passes it on, at kelve: what the
/// hook prints back to the agent, as `kelve moment` would.
async fn hook(app: &Shared, agent: Agent, on: &str, event: Value) -> Option<String> {
    let m = moment(agent, on, &event)?;
    let m: MomentIn = serde_json::from_value(serde_json::to_value(&m).unwrap()).unwrap();
    let text = kelve_server::moment::moment(State(app.clone()), AgentCaller, Json(m))
        .await
        .unwrap()
        .0
        .text;
    tokio::time::sleep(std::time::Duration::from_millis(3)).await;
    reply(agent, on, &text)
}

fn no_unwrap(root: &Path) -> Record {
    Record {
        said: "No unwrap in the library: return the error.".into(),
        rule: "In library code, don't call `.unwrap()`; return the error with `?`.".into(),
        example: "You wrote `parse().unwrap()` in src/lib.rs; they wanted `parse()?`.".into(),
        scope: Scope::Repository {
            root: root.display().to_string(),
        },
        triggers: Triggers {
            files: vec!["src/**/*.rs".into()],
            ..Triggers::default()
        },
        check: Some(Check {
            pattern: r"\.unwrap\(\)".into(),
            looks: Looks::Edit,
            files: vec!["src/**/*.rs".into()],
        }),
        situations: vec!["Writing library code".into()],
        ..Record::default()
    }
}

async fn record(app: &Shared, id: i64) -> Record {
    let mut conn = app.db.acquire().await.unwrap();
    kelve_store::persona::one(&mut conn, id)
        .await
        .unwrap()
        .unwrap()
        .1
}

fn event(session: &str, cwd: &str, more: Value) -> Value {
    let mut e = json!({ "session_id": session, "cwd": cwd });
    for (k, v) in more.as_object().unwrap() {
        e[k] = v.clone();
    }
    e
}

#[tokio::test]
async fn a_check_fires_before_a_tool_in_claude_code_and_codex_and_after_it_in_gemini_cli() {
    let dir = repo();
    let w = dir.display().to_string();
    let lib = dir.join("src/lib.rs").display().to_string();
    let app = common::kelve(None).await;
    let id = kelve_server::persona::keep(&app, None, &[no_unwrap(&dir)])
        .await
        .unwrap()[0];

    // Claude Code: one line as the session starts; then an edit about to
    // write `.unwrap()`: the rule, as what the person decided and what's
    // about to go against it, beside the call, never stopping it.
    let at = |more: Value| event("c", &w, more);
    let start = hook(
        &app,
        Agent::Claude,
        "SessionStart",
        at(json!({ "source": "startup" })),
    )
    .await
    .unwrap();
    assert!(start.contains("don't call `.unwrap()`"), "{start}");
    let edit = |id: &str, text: &str| {
        at(json!({ "tool_name": "Edit", "tool_use_id": id,
            "tool_input": { "file_path": lib, "old_string": "x?", "new_string": text } }))
    };
    let before = hook(
        &app,
        Agent::Claude,
        "PreToolUse",
        edit("t1", "let n = x.unwrap();"),
    )
    .await
    .unwrap();
    let said: Value = serde_json::from_str(&before).unwrap();
    let context = said["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(
        context.starts_with(
            "kelve: what the person you're working for decided, and what's about to go against it."
        ),
        "{context}"
    );
    assert!(context.ends_with("The edit about to be made to `src/lib.rs` goes against it."));
    assert!(
        !context.contains("x.unwrap()"),
        "what it writes isn't said back"
    );
    // Advice only: nothing denies, asks about or stops the call.
    for stop in [
        "permissionDecision",
        "deny",
        "block",
        "\"decision\"",
        "continue",
    ] {
        assert!(!before.contains(stop), "{before}");
    }
    // After it: broken, counted. A call it isn't about, nothing.
    assert!(
        hook(
            &app,
            Agent::Claude,
            "PostToolUse",
            edit("t1", "let n = x.unwrap();")
        )
        .await
        .is_none()
    );
    let r = record(&app, id).await;
    assert_eq!((r.used.held, r.used.broken, r.used.ignored), (0, 1, 0));
    // A second time: given again, even as it was given; never a third.
    assert!(
        hook(&app, Agent::Claude, "PreToolUse", edit("t2", "y.unwrap()"))
            .await
            .is_some()
    );
    hook(&app, Agent::Claude, "PostToolUse", edit("t2", "y.unwrap()")).await;
    let r = record(&app, id).await;
    assert_eq!(
        (r.used.broken, r.used.ignored),
        (2, 1),
        "broken after it was given twice"
    );
    assert!(
        hook(&app, Agent::Claude, "PreToolUse", edit("t3", "z.unwrap()"))
            .await
            .is_none()
    );
    // Put right: held.
    hook(&app, Agent::Claude, "PreToolUse", edit("t4", "let n = x?;")).await;
    hook(
        &app,
        Agent::Claude,
        "PostToolUse",
        edit("t4", "let n = x?;"),
    )
    .await;
    let r = record(&app, id).await;
    assert_eq!((r.used.held, r.used.broken), (1, 2));
    {
        let mut conn = app.db.acquire().await.unwrap();
        assert_eq!(
            kelve_store::persona::held_calls(&mut conn, &["c".into()])
                .await
                .unwrap(),
            [("t4".to_string(), id)]
        );
    }
    // Its health, for the page.
    let page = kelve_server::persona::page(&app, None).await.unwrap();
    let v = &page.records[0];
    assert_eq!((v.held, v.broken), (Some(1), Some(2)));
    let sent = r.used.sent;
    assert_eq!(
        v.not_working.as_deref(),
        Some(format!("Given {sent} times. Your agent still went against it twice.").as_str())
    );

    // Codex: its patch, before it's applied.
    let x = |more: Value| event("x", &w, more);
    hook(
        &app,
        Agent::Codex,
        "SessionStart",
        x(json!({ "source": "startup" })),
    )
    .await;
    let patch = "*** Begin Patch\n*** Update File: src/lib.rs\n@@\n-let n = x?;\n+let n = x.unwrap();\n*** End Patch";
    let before = hook(
        &app,
        Agent::Codex,
        "PreToolUse",
        x(json!({ "tool_name": "apply_patch", "tool_use_id": "p1", "tool_input": { "command": patch } })),
    )
    .await
    .unwrap();
    assert!(before.contains("what's about to go against it"), "{before}");
    assert!(!before.contains("permissionDecision"), "{before}");

    // Gemini CLI takes nothing before a tool: after it, what just went
    // against the rule.
    let g = |more: Value| event("g", &w, more);
    let after = hook(
        &app,
        Agent::Gemini,
        "AfterTool",
        g(json!({ "tool_name": "write_file", "tool_input": { "file_path": lib, "content": "fn a() { b().unwrap() }" } })),
    )
    .await
    .unwrap();
    assert!(after.contains("and what just went against it"), "{after}");
    assert!(
        after.contains("The edit just made to `src/lib.rs` went against it."),
        "{after}"
    );
}

#[tokio::test]
async fn a_rule_kept_while_a_session_is_open_reaches_it_at_its_next_message() {
    let dir = repo();
    let w = dir.display().to_string();
    let app = common::kelve(None).await;
    let first = Record {
        said: "one change a commit".into(),
        rule: "Each commit holds one change, said in its message.".into(),
        ..Record::default()
    };
    kelve_server::persona::keep(&app, None, &[first])
        .await
        .unwrap();
    let at = |more: Value| event("open", &w, more);
    let start = hook(
        &app,
        Agent::Claude,
        "SessionStart",
        at(json!({ "source": "startup" })),
    )
    .await
    .unwrap();
    assert!(start.contains("Each commit holds one change"), "{start}");
    // The person answers a question while the session is open: a new rule.
    let new = Record {
        said: "Ask me before adding a dependency.".into(),
        rule: "Ask before adding a dependency, and say what it saves.".into(),
        ..Record::default()
    };
    kelve_server::persona::keep(&app, None, &[new])
        .await
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(3)).await;
    // Its next message, about something else: the new rule, one line, and
    // not the old one again.
    let said = hook(
        &app,
        Agent::Claude,
        "UserPromptSubmit",
        at(json!({ "prompt": "Fix the failing test in the parser" })),
    )
    .await
    .unwrap();
    assert!(
        said.contains(
            "decisions the person you're working for has made since this session started"
        ),
        "{said}"
    );
    assert!(
        said.contains("- Ask before adding a dependency, and say what it saves."),
        "{said}"
    );
    assert!(!said.contains("Each commit holds one change"), "{said}");
    // Once.
    let again = hook(
        &app,
        Agent::Claude,
        "UserPromptSubmit",
        at(json!({ "prompt": "Now rename the parser" })),
    )
    .await;
    assert!(again.is_none_or(|t| !t.contains("Ask before adding")));
    // A session started after it has it as a line at its start, as ever.
    let later = hook(
        &app,
        Agent::Claude,
        "SessionStart",
        event("later", &w, json!({ "source": "startup" })),
    )
    .await
    .unwrap();
    assert!(later.contains("Ask before adding a dependency"), "{later}");
    assert!(!later.contains("since this session started"), "{later}");
}

/// What kelve logs while a test runs.
#[derive(Clone, Default)]
struct Logged(Arc<Mutex<Vec<u8>>>);

impl Write for Logged {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Logged {
    type Writer = Logged;

    fn make_writer(&'a self) -> Logged {
        self.clone()
    }
}

#[tokio::test]
async fn what_a_call_writes_is_tested_and_never_kept_or_logged() {
    let logged = Logged::default();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(logged.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let dir = repo();
    let w = dir.display().to_string();
    let lib = dir.join("src/lib.rs").display().to_string();
    let app = common::kelve(None).await;
    kelve_server::persona::keep(&app, None, &[no_unwrap(&dir)])
        .await
        .unwrap();
    let at = |more: Value| event("s", &w, more);
    hook(
        &app,
        Agent::Claude,
        "SessionStart",
        at(json!({ "source": "startup" })),
    )
    .await;
    // Before a call: tested, and the check fires; its text kept nowhere.
    let secret_ish = "fn kept_nowhere_marker() { v.unwrap() }";
    let before = hook(
        &app,
        Agent::Claude,
        "PreToolUse",
        at(json!({ "tool_name": "Edit", "tool_use_id": "b1",
            "tool_input": { "file_path": lib, "old_string": "a", "new_string": secret_ish } })),
    )
    .await
    .unwrap();
    assert!(before.contains("goes against it"), "{before}");
    // After a call: the session log keeps its own clip of the input, and
    // nothing past it.
    let long = format!(
        "{}\nfn past_the_clip_marker() {{ w.unwrap() }}",
        "// line\n".repeat(400)
    );
    hook(
        &app,
        Agent::Claude,
        "PostToolUse",
        at(json!({ "tool_name": "Write", "tool_use_id": "b2",
            "tool_input": { "file_path": lib, "content": long } })),
    )
    .await;
    // A command, before it runs.
    let ran = "echo command_marker && cargo test";
    hook(
        &app,
        Agent::Claude,
        "PreToolUse",
        at(json!({ "tool_name": "Bash", "tool_use_id": "b3", "tool_input": { "command": ran } })),
    )
    .await;
    // Every text in the store, and everything logged.
    let mut conn = app.db.acquire().await.unwrap();
    let tables: Vec<String> = sqlx::query_scalar(
        "select name from sqlite_master where type = 'table' and name not like 'sqlite_%'
           and name not like '%_data' and name not like '%_idx' and name not like '%_docsize'
           and name not like '%_config' and name not like '%_content'",
    )
    .fetch_all(&mut *conn)
    .await
    .unwrap();
    let mut everything = String::new();
    for t in tables {
        let cols: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "select name from pragma_table_info('{t}')"
        )))
        .fetch_all(&mut *conn)
        .await
        .unwrap();
        if cols.is_empty() {
            continue;
        }
        let joined = cols
            .iter()
            .map(|c| format!("coalesce(cast(\"{c}\" as text), '')"))
            .collect::<Vec<_>>()
            .join(" || ' ' || ");
        let rows: Vec<String> =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("select {joined} from \"{t}\"")))
                .fetch_all(&mut *conn)
                .await
                .unwrap_or_default();
        everything.push_str(&rows.join("\n"));
    }
    let logs = String::from_utf8(logged.0.lock().unwrap().clone()).unwrap();
    for marker in [
        "kept_nowhere_marker",
        "past_the_clip_marker",
        "command_marker",
    ] {
        assert!(!everything.contains(marker), "{marker} kept");
        assert!(!logs.contains(marker), "{marker} logged");
    }
    // What the session log already kept, it still keeps: the edit's start.
    assert!(everything.contains("// line"));
}
