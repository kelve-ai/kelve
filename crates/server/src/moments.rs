//! Each event of the person's agent's work as kelve's vocabulary of
//! moments names it (`core::moments`): the session's state, read from the
//! session log kelve's hook keeps, for the agent and each of its helpers
//! apart; the scripts of the project a command runs in, read from its own
//! files (`engine::scripts`), never run; and what that makes the event.
//! Read by `kelve moment` and kelve's service alike, from the store.

use std::path::Path;

use kelve_core::agents::Agent;
use kelve_core::command::{self, Scripts};
use kelve_core::hook::Moment as Event;
use kelve_core::moments::{self, Moment, State};
use kelve_store::{Conn, Result, session_log};

/// What the agent (`by` None) or one of its helpers has done so far in a
/// session, as the session log has it, with a command's intents read
/// through `scripts`.
pub async fn state(
    conn: &mut Conn,
    agent: Agent,
    session: &str,
    by: Option<&str>,
    scripts: &Scripts,
) -> Result<State> {
    let events = session_log::from(conn, session, None, 0).await?;
    Ok(State::read(agent, &events, by, scripts))
}

/// The moments an event is, most specific first, from the session's state
/// before it: read before the event is kept in the session log. A command
/// is read through the scripts of the project it runs in.
pub async fn now(conn: &mut Conn, agent: Agent, m: &Event) -> Result<Vec<Moment>> {
    let session = m.session.trim();
    if session.is_empty() {
        return Ok(Vec::new());
    }
    let scripts = match m.ran {
        Some(_) if !m.cwd.is_empty() => kelve_engine::scripts::near(Path::new(&m.cwd)),
        _ => Scripts::default(),
    };
    let intents = m
        .ran
        .as_deref()
        .map(|r| command::intents(r, &scripts))
        .unwrap_or_default();
    let by = m.by.as_deref().filter(|b| !b.is_empty());
    let state = state(conn, agent, session, by, &scripts).await?;
    Ok(moments::at(agent, m, &state, &intents))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use serde_json::{Value, json};

    /// Claude Code's event, as its hook gives it, in session `s`.
    fn event(on: &str, extra: Value) -> Event {
        let mut e = json!({ "session_id": "s", "cwd": "/w" });
        e.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        kelve_core::hook::moment(Agent::Claude, on, &e).unwrap()
    }

    /// The moments of an event, by name, then the event kept as the hook
    /// keeps it.
    async fn at(conn: &mut Conn, on: &str, extra: Value) -> Vec<String> {
        let m = event(on, extra);
        let found = now(conn, Agent::Claude, &m).await.unwrap();
        crate::persona::at_moment(conn, Agent::Claude, &m)
            .await
            .unwrap();
        found.into_iter().map(|m| m.name()).collect()
    }

    #[tokio::test]
    async fn a_sessions_moments_follow_from_what_its_log_shows() {
        let pool = kelve_store::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let c = &mut conn;
        let bash =
            |command: &str| json!({ "tool_name": "Bash", "tool_input": { "command": command } });
        let edit = |file: &str| json!({ "tool_name": "Edit", "tool_input": { "file_path": file } });
        let failed = |command: &str, error: &str| json!({ "tool_name": "Bash", "tool_input": { "command": command }, "error": error });
        assert_eq!(
            at(c, "SessionStart", json!({ "source": "startup" })).await,
            ["session_start"]
        );
        assert_eq!(
            at(c, "UserPromptSubmit", json!({ "prompt": "Fix it." })).await,
            ["message"]
        );
        assert_eq!(
            at(c, "PreToolUse", edit("/w/src/a.rs")).await,
            ["before_first_change"]
        );
        at(c, "PostToolUse", edit("/w/src/a.rs")).await;
        assert!(at(c, "PreToolUse", edit("/w/src/b.rs")).await.is_empty());
        assert_eq!(
            at(c, "PreToolUse", bash("cargo test")).await,
            ["run/tests", "before_first_run"]
        );
        let red = "test totals ... FAILED / 1 failed";
        assert_eq!(
            at(c, "PostToolUseFailure", failed("cargo test", red)).await,
            ["test_fails/not_mine"]
        );
        assert_eq!(at(c, "PreToolUse", bash("cargo test")).await, ["run/tests"]);
        assert_eq!(
            at(
                c,
                "PostToolUseFailure",
                failed("cargo test 2>&1 | tail", red)
            )
            .await,
            ["test_fails/not_mine", "same_error"]
        );
        // Changing the test makes the next failure likely the agent's own.
        at(c, "PostToolUse", edit("/w/tests/totals.rs")).await;
        assert_eq!(
            at(
                c,
                "PostToolUseFailure",
                failed("cargo test", "other / 1 failed")
            )
            .await,
            ["test_fails"]
        );
        assert_eq!(
            at(c, "Stop", json!({ "last_assistant_message": "Done." })).await,
            ["about_to_finish"]
        );
        // A new turn: nothing changed yet, so nothing to finish, and its
        // first change is a first again.
        at(c, "UserPromptSubmit", json!({ "prompt": "Thanks." })).await;
        assert!(
            at(c, "Stop", json!({ "last_assistant_message": "Glad to." }))
                .await
                .is_empty()
        );
        assert_eq!(
            at(c, "PreToolUse", edit("/w/src/a.rs")).await,
            ["before_first_change"]
        );
        // A helper's work is its own.
        at(
            c,
            "SubagentStart",
            json!({ "agent_id": "h1", "agent_type": "general-purpose" }),
        )
        .await;
        let theirs = json!({ "agent_id": "h1", "tool_name": "Bash", "tool_input": { "command": "npm install left-pad" } });
        assert_eq!(
            at(c, "PreToolUse", theirs).await,
            ["run/install", "before_first_run"]
        );
    }

    #[tokio::test]
    async fn a_projects_scripts_are_read_where_the_command_runs() {
        let dir =
            std::env::temp_dir().join(format!("kelve-moments-{}", uuid::Uuid::now_v7().simple()));
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::write(
            dir.join("package.json"),
            r#"{ "scripts": { "verify": "vitest run && tsc --noEmit" } }"#,
        )
        .unwrap();
        let pool = kelve_store::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let m = event(
            "PreToolUse",
            json!({ "cwd": dir.display().to_string(), "tool_name": "Bash", "tool_input": { "command": "npm run verify" } }),
        );
        let found: Vec<String> = now(&mut conn, Agent::Claude, &m)
            .await
            .unwrap()
            .into_iter()
            .map(|m| m.name())
            .collect();
        assert_eq!(found, ["run/tests", "run/lint", "before_first_run"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
