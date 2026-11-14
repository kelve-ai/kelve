//! kelve's model's jobs, against the stand-in model (`common::model`),
//! never a real one: a finished run of the first flow learns lines; a
//! second run that says otherwise replaces them, keeping the old; with no
//! key, kelve says so, and learns once one is given; instead and the look,
//! each kept once checked.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use axum::http::StatusCode;
use kelve_core::line::{Origin, State};
use kelve_core::model::{ModelIn, ModelProvider};
use kelve_core::world::Course;
use kelve_server::jobs::{self, JobError};
use kelve_server::state::Shared;
use kelve_store::lines;
use serde_json::{Value, json};

const KEY: &str = "sk-ant-api03-StandInKeyAbcdefghijklmnop0123";

/// The task every flow here is run in.
const TASK: &str = "your-first-flow";

/// The first flow, written carefully: a golden flow the lexers share.
const CAREFUL: &str = include_str!("../../../content/tests/lex/your-first-flow-careful.flow");

/// The first flow, written quickly: it says what it assumes, and stops at
/// a red test.
const QUICK: &str = "read receipt.rs\nsay: I'll take it as the day first. Say if not.\nedit receipt.rs: write the day first\nrun the tests\n\nwhen a test fails:\n    stop and tell Sam which test\n\nsay: Done.";

async fn kelve() -> (Shared, common::model::Model) {
    let (model, url) = common::model::start().await;
    let app = common::kelve_with(|c| c.endpoints.model = Some(url)).await;
    (app, model)
}

async fn key(app: &Shared) {
    kelve_server::model::change(
        app,
        ModelIn {
            provider: Some(ModelProvider::Anthropic),
            key: Some(KEY.into()),
            ..ModelIn::default()
        },
    )
    .await
    .unwrap();
}

async fn run(app: &Shared, flow: &str) {
    let r = jobs::run_flow(app, TASK, flow, &Course::main())
        .await
        .unwrap();
    assert!(r.done, "the run reached its end");
}

async fn live(app: &Shared) -> Vec<kelve_core::line::Line> {
    let mut conn = app.db.acquire().await.unwrap();
    lines::live(&mut conn).await.unwrap()
}

#[tokio::test]
async fn a_finished_run_of_the_first_flow_learns_lines() {
    let (app, model) = kelve().await;
    key(&app).await;
    // A run that stops on something it has nothing for isn't kept.
    let stopped = jobs::run_flow(
        &app,
        TASK,
        "read receipt.rs\nedit receipt.rs: day first\nrun the tests\nsay: Done.",
        &Course::main(),
    )
    .await
    .unwrap();
    assert!(stopped.stop.is_some());
    let none = jobs::learn_from_run(&app, TASK).await;
    assert!(matches!(none, Err(JobError::Api(e)) if e.status == StatusCode::CONFLICT));

    run(&app, CAREFUL).await;
    let learnt = jobs::learn_from_run(&app, TASK).await.unwrap();
    assert_eq!(model.jobs(), ["learn", "situations"]);
    let traits: Vec<&str> = learnt.lines.iter().map(|l| l.trait_.as_str()).collect();
    assert_eq!(
        traits,
        [
            "Finds the cause before touching a test",
            "Asks when the ask is unclear",
        ]
    );
    assert_eq!((learnt.order, learnt.left), (2, 0), "the rest only order");
    // What was sent: the made-up task and their flow, the partings found in
    // code, and no lines yet.
    let sent = &model.sent()[0];
    assert_eq!(sent["task"]["title"], "Your first flow");
    assert_eq!(sent["partings"].as_array().unwrap().len(), 4);
    assert_eq!(sent["lines"], json!([]));
    let lines = live(&app).await;
    let red = lines
        .iter()
        .find(|l| l.trait_ == "Finds the cause before touching a test")
        .unwrap();
    assert_eq!(
        red.sentence,
        "When a test fails after your change, find out what it's telling you before you change anything, rather than editing the test so that it passes."
    );
    assert_eq!(red.parts.reason, "never change a test to make it pass");
    assert_eq!(red.area, "start-here");
    assert_eq!(
        red.origin,
        Origin::Task {
            task: TASK.into(),
            lines: vec![10, 11, 12, 13]
        }
    );
    assert!(
        red.said
            .iter()
            .any(|s| s.starts_with("read tests/receipt.rs and work out why"))
    );
    // When each applies, from the second job.
    assert_eq!(red.triggers.files, ["tests/**"]);
    assert_eq!(red.situations.len(), 4);
    // Learnt once: asked again, nothing more is sent.
    let again = jobs::learn_from_run(&app, TASK).await.unwrap();
    assert!(again.lines.is_empty());
    assert_eq!(model.jobs().len(), 2);
    // The persona shows them by area, and a session starts with them.
    let view = kelve_server::persona::view(&app).await.unwrap();
    assert_eq!(view.name, "", "no name until they give one");
    assert_eq!(view.areas.len(), 1);
    assert_eq!(
        (view.areas[0].area.as_str(), view.areas[0].title.as_str()),
        ("start-here", "Start here")
    );
    assert_eq!(view.areas[0].lines.len(), 2);
    assert!(
        view.start
            .starts_with("kelve: how the person you're working for wants you to work.")
    );
    assert!(
        view.start.contains(&format!("- {}", red.sentence)),
        "{}",
        view.start
    );
    assert!(
        !view.start.contains("Their reason"),
        "no reason as a session starts"
    );
}

#[tokio::test]
async fn a_second_run_that_says_otherwise_replaces_and_keeps_the_old() {
    let (app, model) = kelve().await;
    key(&app).await;
    run(&app, CAREFUL).await;
    jobs::learn_from_run(&app, TASK).await.unwrap();
    let before: Vec<i64> = live(&app).await.iter().map(|l| l.id).collect();
    run(&app, QUICK).await;
    let learnt = jobs::learn_from_run(&app, TASK).await.unwrap();
    // The model was shown the lines they have.
    let sent = model
        .sent()
        .into_iter()
        .rev()
        .find(|m| m.get("partings").is_some())
        .unwrap();
    assert_eq!(sent["lines"].as_array().unwrap().len(), 2);
    let mut replaced = learnt.replaced.clone();
    replaced.sort_unstable();
    let mut was = before.clone();
    was.sort_unstable();
    assert_eq!(replaced, was, "each of the two replaced");
    let now = live(&app).await;
    assert_eq!(now.len(), 2, "never both");
    let traits: Vec<&str> = now.iter().map(|l| l.trait_.as_str()).collect();
    assert!(
        traits.contains(&"Stops and says which test failed"),
        "{traits:?}"
    );
    assert!(traits.contains(&"Says what it assumes"), "{traits:?}");
    // The old ones are kept, marked replaced by the new.
    let mut conn = app.db.acquire().await.unwrap();
    for id in before {
        let old = lines::one(&mut conn, id).await.unwrap().unwrap();
        assert!(
            matches!(old.state, State::Replaced { by, .. } if now.iter().any(|l| l.id == by)),
            "{:?}",
            old.state
        );
    }
}

#[tokio::test]
async fn with_no_key_it_says_so_and_learns_once_one_is_given() {
    let (app, model) = kelve().await;
    run(&app, CAREFUL).await;
    let r = jobs::learn_from_run(&app, TASK).await;
    assert!(matches!(r, Err(JobError::NeedsKey)), "{r:?}");
    let api: kelve_server::error::ApiError = JobError::NeedsKey.into();
    assert_eq!(api.status, StatusCode::PRECONDITION_REQUIRED);
    assert_eq!(api.extra, Some(json!({ "needsKey": true })));
    assert!(api.message.contains("needs a key"), "{}", api.message);
    // Asked again, still one waiting.
    let _ = jobs::learn_from_run(&app, TASK).await;
    {
        let mut conn = app.db.acquire().await.unwrap();
        assert_eq!(
            kelve_store::jobs::waiting_for_key(&mut conn).await.unwrap(),
            1
        );
    }
    common::jobs(&app).await;
    assert!(live(&app).await.is_empty(), "nothing runs without a key");
    assert!(model.jobs().is_empty());
    key(&app).await;
    common::jobs(&app).await;
    assert_eq!(live(&app).await.len(), 2);
    assert_eq!(model.jobs(), ["learn", "situations"]);
    let mut conn = app.db.acquire().await.unwrap();
    assert_eq!(
        kelve_store::jobs::waiting_for_key(&mut conn).await.unwrap(),
        0
    );
}

/// Whether kelve says its model has a key, as the app asks.
async fn has_key(router: &axum::Router, cookie: &str) -> bool {
    let (status, body, _) = common::call(router, "GET", "/api/me", Some(cookie), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    serde_json::from_str::<Value>(&body).unwrap()["hasKey"]
        .as_bool()
        .unwrap()
}

#[tokio::test]
async fn with_no_key_the_app_knows_a_finished_run_waits_and_nothing_is_asked_twice() {
    let (app, model) = kelve().await;
    let (router, cookie) = common::signed_in(&app).await;
    assert!(!has_key(&router, &cookie).await);
    // A run that ends leaves learning from it waiting for a key, without
    // the app asking: one, however many runs.
    run(&app, CAREFUL).await;
    run(&app, CAREFUL).await;
    // What a page asks for, it asks for again once there's a key: none of it waits.
    let r = jobs::look(&app, "a small blue robot with round eyes").await;
    assert!(matches!(r, Err(JobError::NeedsKey)), "{r:?}");
    {
        let mut conn = app.db.acquire().await.unwrap();
        assert_eq!(
            kelve_store::jobs::waiting_for_key(&mut conn).await.unwrap(),
            1
        );
    }
    key(&app).await;
    assert!(has_key(&router, &cookie).await);
    common::jobs(&app).await;
    assert_eq!(live(&app).await.len(), 2);
    // The page asking as well, once the key's given, asks the model nothing more.
    let learnt = jobs::learn_from_run(&app, TASK).await.unwrap();
    assert!(learnt.lines.is_empty());
    assert_eq!(model.jobs(), ["learn", "situations"]);
}

#[tokio::test]
async fn a_provider_that_fails_is_tried_again_from_the_queue() {
    let (app, model) = kelve().await;
    key(&app).await;
    run(&app, CAREFUL).await;
    // Busy three times over: the call gives up, and the job waits.
    for _ in 0..3 {
        model.say(529);
    }
    let r = jobs::learn_from_run(&app, TASK).await;
    assert!(
        matches!(&r, Err(JobError::Failed(said)) if said.contains("busy")),
        "{r:?}"
    );
    assert!(live(&app).await.is_empty());
    common::jobs(&app).await;
    assert_eq!(live(&app).await.len(), 2);
}

#[tokio::test]
async fn learning_and_the_persona_are_the_persons_alone() {
    let (app, _model) = kelve().await;
    let (router, cookie) = common::signed_in(&app).await;
    let agent = format!("Bearer {}", app.secret);
    for (method, path) in [
        ("GET", "/api/persona"),
        ("POST", "/api/tasks/your-first-flow/learn"),
    ] {
        let (status, _, _) = common::call(&router, method, path, None, Some(&agent), None).await;
        assert!(status.is_client_error(), "the command line can't: {path}");
        let (status, _, _) = common::call(&router, method, path, None, None, None).await;
        assert!(status.is_client_error(), "no one signed out can: {path}");
    }
    run(&app, CAREFUL).await;
    let (status, body, _) = common::call(
        &router,
        "POST",
        "/api/tasks/your-first-flow/learn",
        Some(&cookie),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::PRECONDITION_REQUIRED, "{body}");
    let said: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(said["needsKey"], true);
    key(&app).await;
    let (status, body, _) = common::call(
        &router,
        "POST",
        "/api/tasks/your-first-flow/learn",
        Some(&cookie),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let learnt: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(learnt["lines"].as_array().unwrap().len(), 2);
    assert!(learnt["lines"][0]["trait"].is_string());
    let (status, body, _) =
        common::call(&router, "GET", "/api/persona", Some(&cookie), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let view: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(view["areas"][0]["lines"].as_array().unwrap().len(), 2);
    let (status, _, _) = common::call(
        &router,
        "POST",
        "/api/tasks/no-such-task/learn",
        Some(&cookie),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn instead_and_the_look() {
    let (app, model) = kelve().await;
    key(&app).await;
    // A moment of a real session, with a secret in it.
    let seq = {
        let mut conn = app.db.acquire().await.unwrap();
        let log = |kind, tool, input| kelve_store::session_log::NewEvent {
            kind,
            tool,
            input,
            text: (kind == "prompt").then_some("Fix the export."),
            ..Default::default()
        };
        kelve_store::session_log::log(&mut conn, "s1", "claude", &log("prompt", None, None))
            .await
            .unwrap();
        kelve_store::session_log::log(
            &mut conn,
            "s1",
            "claude",
            &log(
                "tool",
                Some("Edit"),
                Some(r#"{"file_path":"tests/export.rs","token":"ghp_abcdefghijklmnopqrstuvwxyz0123456789"}"#),
            ),
        )
        .await
        .unwrap()
    };
    let line = jobs::instead(
        &app,
        "s1",
        seq,
        "Find out why it fails first. Don't touch the test.",
    )
    .await
    .unwrap();
    assert_eq!(line.trait_, "Reads a failing test first");
    assert_eq!(
        line.origin,
        Origin::Session {
            session: "s1".into(),
            seq
        }
    );
    let sent = model
        .sent()
        .into_iter()
        .find(|m| m.get("wrote").is_some())
        .unwrap();
    assert!(sent["moment"].as_str().unwrap().contains("Edit"));
    assert!(
        !sent
            .to_string()
            .contains("ghp_abcdefghijklmnopqrstuvwxyz0123456789"),
        "secrets stripped"
    );
    let kept = live(&app).await;
    assert_eq!(
        kept[0].last,
        "You edited a test to make it pass; they wanted the cause found first."
    );
    assert_eq!(
        kept[0].said,
        ["Find out why it fails first. Don't touch the test."]
    );
    // Said again: the same line, with their new words.
    jobs::instead(
        &app,
        "s1",
        seq,
        "Read the failing test before anything else.",
    )
    .await
    .unwrap();
    let kept = live(&app).await;
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].said.len(), 2);

    let look = jobs::look(&app, "a small blue robot with round eyes")
        .await
        .unwrap();
    assert_eq!(look.rows.len(), 11);
    let view = kelve_server::persona::view(&app).await.unwrap();
    assert_eq!(view.look, Some(look));
}
