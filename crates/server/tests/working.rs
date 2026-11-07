//! Whether your agent is working, as home says it: from what its hook saw,
//! session by session. A prompt or a tool it used means it's working; its
//! turn ending, or work handed over, means it handed back; an agent whose
//! hook can't say when a turn ends is working for two minutes after it was
//! last heard from. The words home uses for the rest are tested with a
//! debrief, in `debriefs.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::Json;
use axum::extract::State;
use kelve_core::views::{HomeState, HomeView};
use kelve_server::api::debriefs::home;
use kelve_server::auth::{Agent, Me};
use kelve_server::moment::{MomentIn, moment};
use kelve_server::state::Shared;

async fn at(app: &Shared, what: &str, session: &str, agent: &str) {
    let m = MomentIn {
        what: what.into(),
        session: session.into(),
        cwd: std::env::temp_dir().display().to_string(),
        agent: Some(agent.into()),
        prompt: (what == "prompt").then(|| "Add a retry.".to_string()),
        ..MomentIn::default()
    };
    let _ = moment(State(app.clone()), Agent, Json(m)).await.unwrap();
}

async fn view(app: &Shared) -> HomeView {
    // The test's kelve has no hook in any agent's settings, which home would
    // ask about first: the person said "Not now" to that today.
    kelve_server::home::hook_later(app);
    home(State(app.clone()), Me).await.unwrap().0
}

async fn working(app: &Shared) -> bool {
    let h = view(app).await;
    let working = h.state == HomeState::Working;
    assert_eq!(h.status == "Working", working, "{h:?}");
    working
}

/// Moves a session's last moment back in time, as if `minutes` had passed.
async fn minutes_ago(app: &Shared, session: &str, minutes: i64) {
    let mut conn = app.db.acquire().await.unwrap();
    sqlx::query("update moments set at = at - ? where session = ?")
        .bind(minutes * 60 * 1000)
        .bind(session)
        .execute(&mut *conn)
        .await
        .unwrap();
}

#[tokio::test]
async fn working_from_a_prompt_until_its_turn_ends_then_again_from_a_tool() {
    let app = common::kelve(None).await;
    // Nothing heard from: new here, and not working.
    let h = view(&app).await;
    assert_eq!((h.state, h.status.as_str()), (HomeState::Empty, "New here"));
    assert!(h.working_since.is_none());

    // The person writes: working, with the clock from their message.
    at(&app, "prompt", "s1", "claude").await;
    assert!(working(&app).await);
    let since = view(&app).await.working_since;
    assert!(since.is_some(), "the clock runs from the prompt");

    // Its turn ends: it handed back, however lately it was heard from.
    at(&app, "end", "s1", "claude").await;
    assert!(!working(&app).await);
    assert!(view(&app).await.working_since.is_none());

    // It uses a tool again, as when the person answers a question: working.
    at(&app, "edit", "s1", "claude").await;
    assert!(working(&app).await);
    assert_eq!(
        view(&app).await.working_since,
        since,
        "the clock is still the prompt's"
    );

    // Opening work in kelve is handing it over.
    at(&app, "opened", "s1", "claude").await;
    assert!(!working(&app).await);
    at(&app, "ran", "s1", "claude").await;
    assert!(working(&app).await);
    at(&app, "end", "s1", "claude").await;
    assert!(!working(&app).await);
}

#[tokio::test]
async fn several_sessions_work_if_any_does() {
    let app = common::kelve(None).await;
    at(&app, "prompt", "a", "claude").await;
    at(&app, "prompt", "b", "claude").await;
    at(&app, "end", "a", "claude").await;
    assert!(working(&app).await, "b still works");
    at(&app, "end", "b", "claude").await;
    assert!(!working(&app).await);
}

#[tokio::test]
async fn an_agent_whose_hook_cant_say_a_turn_ended_stops_working_after_two_minutes() {
    let app = common::kelve(None).await;
    // Codex's hook has no turn-end event: kelve falls back to how lately it
    // was heard from.
    at(&app, "prompt", "c", "codex").await;
    at(&app, "edit", "c", "codex").await;
    assert!(working(&app).await);
    minutes_ago(&app, "c", 3).await;
    assert!(!working(&app).await);

    // Claude's says when a turn ends: three quiet minutes mid-turn are a
    // long tool call, not a turn that ended.
    at(&app, "prompt", "d", "claude").await;
    at(&app, "ran", "d", "claude").await;
    minutes_ago(&app, "d", 3).await;
    assert!(working(&app).await);
    // But an agent gone for an hour without a word has stopped.
    minutes_ago(&app, "d", 60).await;
    assert!(!working(&app).await);
}
