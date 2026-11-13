//! The person's persona: records kept, given by kelve's hook at the moments
//! they apply in Claude Code's and Codex's terms, and nothing else
//! changed; counted as sent.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::Path;

use axum::Json;
use axum::extract::State;
use kelve_core::hook::{Agent, moment};
use kelve_core::persona::{Record, Scope, Triggers};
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
        ("README.md", "# Ledger\n"),
    ]);
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    dir
}

/// The agent's event, as `kelve moment` passes it on, at kelve: what kelve
/// says back.
async fn hook(app: &Shared, agent: Agent, on: &str, event: Value) -> String {
    let Some(m) = moment(agent, on, &event) else {
        return String::new();
    };
    let m: MomentIn = serde_json::from_value(serde_json::to_value(&m).unwrap()).unwrap();
    let out = kelve_server::moment::moment(State(app.clone()), AgentCaller, Json(m))
        .await
        .unwrap()
        .0
        .text;
    tokio::time::sleep(std::time::Duration::from_millis(3)).await;
    out
}

fn cargo_add(root: &Path) -> Record {
    Record {
        said: "always cargo add".into(),
        rule: "When adding a dependency to a Rust crate, they run `cargo add` and don't edit Cargo.toml by hand.".into(),
        why: "The lockfile drifted when it was edited by hand".into(),
        example: "You added `walkdir = \"2\"` to Cargo.toml; they had you run `cargo add walkdir`.".into(),
        scope: Scope::Repository {
            root: root.display().to_string(),
        },
        triggers: Triggers {
            files: vec!["Cargo.toml".into()],
            tool: None,
            command: Some(r"^cargo\s+add\b".into()),
        },
        situations: vec!["Adding a dependency to a Rust crate".into()],
        ..Record::default()
    }
}

fn small_commits() -> Record {
    Record {
        said: "one change a commit".into(),
        rule: "Each commit holds one change, said in its message.".into(),
        situations: vec!["Committing work to git".into()],
        ..Record::default()
    }
}

async fn sent(app: &Shared, id: i64) -> i64 {
    let mut conn = app.db.acquire().await.unwrap();
    let r = kelve_store::persona::one(&mut conn, id)
        .await
        .unwrap()
        .unwrap();
    r.used.sent
}

/// Keeps records in the persona: their ids.
async fn keep(app: &Shared, records: &[Record]) -> Vec<i64> {
    let mut conn = app.db.acquire().await.unwrap();
    let mut ids = Vec::new();
    for r in records {
        ids.push(kelve_store::persona::keep(&mut conn, r).await.unwrap());
    }
    ids
}

/// How many of a session's events the log kept, of a kind.
async fn logged(app: &Shared, session: &str, kind: &str) -> i64 {
    let mut conn = app.db.acquire().await.unwrap();
    sqlx::query_scalar("select count(*) from session_events where session = ? and kind = ?")
        .bind(session)
        .bind(kind)
        .fetch_one(&mut *conn)
        .await
        .unwrap()
}

#[tokio::test]
async fn the_stage_gives_records_at_each_moment_in_claude_codes_and_codexs_terms() {
    let dir = repo();
    let w = dir.display().to_string();
    let app = common::kelve().await;
    let ids = keep(&app, &[cargo_add(&dir), small_commits()]).await;
    let (add, commits) = (ids[0], ids[1]);

    for (agent, session) in [(Agent::Claude, "c"), (Agent::Codex, "x")] {
        let at = |more: Value| {
            let mut e = json!({ "session_id": session, "cwd": w });
            for (k, v) in more.as_object().unwrap() {
                e[k] = v.clone();
            }
            e
        };
        // The session starts: each record in scope as one line.
        let start = hook(
            &app,
            agent,
            "SessionStart",
            at(json!({ "source": "startup" })),
        )
        .await;
        assert!(start.starts_with("kelve: decisions the person"), "{start}");
        assert!(start.contains("- Each commit holds one change"), "{start}");
        assert!(start.contains("they run `cargo add`"), "{start}");
        assert!(!start.contains("Their words"), "the rule only: {start}");
        // The person's message: the record it matches, whole.
        let asked = hook(
            &app,
            agent,
            "UserPromptSubmit",
            at(json!({ "prompt": "Add walkdir as a dependency to the crate" })),
        )
        .await;
        assert!(
            asked.contains("Their reason: the lockfile drifted"),
            "{asked}"
        );
        assert!(
            asked.contains("Their words: \"always cargo add\"."),
            "{asked}"
        );
        assert!(!asked.contains("Each commit"), "{asked}");
        // Nothing matches: nothing.
        let other = hook(
            &app,
            agent,
            "UserPromptSubmit",
            at(json!({ "prompt": "Why is the README so short?" })),
        )
        .await;
        assert!(!other.contains("kelve: what the person"), "{other}");
        // Before its tool: given whole already, so not again.
        let edit = json!({ "tool_name": if agent == Agent::Codex { "Bash" } else { "Edit" },
            "tool_input": if agent == Agent::Codex { json!({ "command": "cargo add walkdir" }) }
                else { json!({ "file_path": dir.join("Cargo.toml").display().to_string() }) } });
        assert_eq!(hook(&app, agent, "PreToolUse", at(edit.clone())).await, "");
        // After compaction: the lines again, and the example at its tool.
        let compact = hook(
            &app,
            agent,
            "SessionStart",
            at(json!({ "source": "compact" })),
        )
        .await;
        assert!(compact.contains("they run `cargo add`"), "{compact}");
        let before = hook(&app, agent, "PreToolUse", at(edit)).await;
        assert!(
            before.contains("Last time: you added `walkdir = \"2\"` to Cargo.toml"),
            "{before}"
        );
        // Placed as each agent takes it before a tool.
        let shown = kelve_core::hook::reply(agent, "PreToolUse", &before).unwrap();
        let v: Value = serde_json::from_str(&shown).unwrap();
        assert_eq!(v["hookSpecificOutput"]["hookEventName"], "PreToolUse");
    }
    // Counted each time it was sent: a line and whole, twice, in each.
    assert_eq!(sent(&app, add).await, 8);
    assert_eq!(sent(&app, commits).await, 4);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn with_no_rules_the_hook_gives_nothing_and_with_some_its_records() {
    let dir = repo();
    let w = dir.display().to_string();
    let app = common::kelve().await;
    let prompt =
        |session: &str, text: &str| json!({ "session_id": session, "cwd": w, "prompt": text });
    // No rules: nothing at all, at any moment.
    assert_eq!(
        hook(
            &app,
            Agent::Claude,
            "SessionStart",
            json!({ "session_id": "a", "cwd": w, "source": "startup" })
        )
        .await,
        ""
    );
    let a = hook(
        &app,
        Agent::Claude,
        "UserPromptSubmit",
        prompt("a", "Add walkdir as a dependency to the crate"),
    )
    .await;
    assert_eq!(a, "", "no rule, nothing");
    let read = json!({ "session_id": "a", "cwd": w, "tool_name": "Read",
        "tool_input": { "file_path": dir.join("src/lib.rs").display().to_string() } });
    assert_eq!(hook(&app, Agent::Claude, "PostToolUse", read).await, "");
    // A record kept: it's given.
    let ids = keep(&app, &[cargo_add(&dir)]).await;
    assert!(kelve_server::persona::is_on(&app).await.unwrap());
    let b = hook(
        &app,
        Agent::Claude,
        "UserPromptSubmit",
        prompt("b", "Add walkdir as a dependency to the crate"),
    )
    .await;
    assert!(b.contains("they run `cargo add`"), "{b}");
    let read = json!({ "session_id": "b", "cwd": w, "tool_name": "Read",
        "tool_input": { "file_path": dir.join("src/lib.rs").display().to_string() } });
    assert_eq!(
        hook(&app, Agent::Claude, "PostToolUse", read).await,
        "",
        "no rule for Rust either"
    );
    // Everything else carries on: the session log.
    let edit = json!({ "session_id": "b", "cwd": w, "tool_name": "Edit",
        "tool_input": { "file_path": dir.join("Cargo.toml").display().to_string() } });
    hook(&app, Agent::Claude, "PostToolUse", edit).await;
    assert_eq!(logged(&app, "b", "prompt").await, 1);
    assert_eq!(logged(&app, "b", "tool").await, 2);
    // Retired: nothing again.
    {
        let mut conn = app.db.acquire().await.unwrap();
        sqlx::query("update persona_records set state = 'retired', state_at = 1 where id = ?")
            .bind(ids[0])
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    let c = hook(
        &app,
        Agent::Claude,
        "UserPromptSubmit",
        prompt("c", "Add walkdir as a dependency to the crate"),
    )
    .await;
    assert_eq!(c, "");
    let _ = std::fs::remove_dir_all(&dir);
}
