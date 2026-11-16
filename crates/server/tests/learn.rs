//! kelve's model's jobs, against the stand-in model (`common::model`),
//! never a real one: the first flow, written carefully, learns lines from
//! its text, run or not, each with its moments, and then the moments it's
//! matched on; a second flow that says otherwise replaces them, keeping the
//! old; with no key, kelve says so, and learns once one is given; instead,
//! at the moment it was written under; the character compiled; and the
//! look.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use axum::http::StatusCode;
use kelve_core::line::{Origin, State};
use kelve_core::matching::{Kind, Owner};
use kelve_core::model::{ModelIn, ModelProvider};
use kelve_core::moments::Moment;
use kelve_core::world::Course;
use kelve_server::jobs::{self, JobError};
use kelve_server::state::Shared;
use kelve_store::flows::{self, Whose};
use kelve_store::lines;
use serde_json::{Value, json};

const KEY: &str = "sk-ant-api03-StandInKeyAbcdefghijklmnop0123";

/// The task every flow here is written for.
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

/// Keeps a flow for the task as the person typed it.
async fn write(app: &Shared, flow: &str) {
    let mut conn = app.db.acquire().await.unwrap();
    flows::put(&mut conn, TASK, Whose::You, flow).await.unwrap();
}

async fn live(app: &Shared) -> Vec<kelve_core::line::Line> {
    let mut conn = app.db.acquire().await.unwrap();
    lines::live(&mut conn).await.unwrap()
}

#[tokio::test]
async fn the_first_flow_learns_lines_from_its_text_then_their_moments() {
    let (app, model) = kelve().await;
    key(&app).await;
    // Nothing written, or only the file the task opened with: nothing to
    // learn, and the model isn't asked.
    let none = jobs::learn_from_flow(&app, TASK).await.unwrap();
    assert!(none.lines.is_empty() && none.kept.is_empty());
    let content = kelve_server::content::get();
    let start = kelve_core::sandbox::task(content.task(TASK).unwrap(), "", &[]).start;
    write(&app, &start).await;
    assert!(
        jobs::learn_from_flow(&app, TASK)
            .await
            .unwrap()
            .kept
            .is_empty()
    );
    assert!(model.jobs().is_empty());

    // A flow that stops on the red test is still theirs: it's read, and
    // here its steps are only procedure.
    let stopped = jobs::run_flow(
        &app,
        TASK,
        "read receipt.rs\nedit receipt.rs: day first\nrun the tests\nsay: Done.",
        &Course::main(),
    )
    .await
    .unwrap();
    assert!(stopped.stop.is_some());
    let only = jobs::learn_from_flow(&app, TASK).await.unwrap();
    assert!(only.kept.is_empty() && only.lines.is_empty());
    let left: Vec<&str> = only.left.iter().map(|l| l.what.as_str()).collect();
    assert_eq!(
        left,
        [
            "read receipt.rs",
            "edit receipt.rs: day first",
            "run the tests"
        ]
    );
    assert_eq!(model.jobs(), ["learn"]);

    write(&app, CAREFUL).await;
    let learnt = jobs::learn_from_flow(&app, TASK).await.unwrap();
    assert_eq!(model.jobs(), ["learn", "learn"]);
    let traits: Vec<&str> = learnt.lines.iter().map(|l| l.trait_.as_str()).collect();
    assert_eq!(
        traits,
        [
            "Finds the cause before touching a test",
            "Asks when the ask is unclear",
        ]
    );
    let kept: Vec<Vec<u32>> = learnt.kept.iter().map(|k| k.lines.clone()).collect();
    assert_eq!(kept, [vec![10, 11, 12, 13], vec![5]]);
    assert_eq!(learnt.left.len(), 4, "{:?}", learnt.left);
    assert_eq!(learnt.dropped, 0);
    // What was sent: the made-up task and its temptations, their flow
    // numbered, where each line falls, and no lines yet.
    let sent = &model.sent()[1];
    assert_eq!(sent["task"]["title"], "Your first flow");
    assert_eq!(sent["task"]["moments"].as_array().unwrap().len(), 3);
    assert!(
        sent["flow"]
            .as_str()
            .unwrap()
            .contains(" 11      read tests/receipt.rs")
    );
    assert_eq!(sent["at"].as_array().unwrap().len(), 13);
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
            lines: vec![10, 11, 12, 13],
            title: String::new(),
        }
    );
    assert!(
        red.said
            .iter()
            .any(|s| s.starts_with("read tests/receipt.rs and work out why"))
    );
    // Given at the moment it was written for.
    assert_eq!(red.moments, [Moment::TestFails { not_mine: false }]);
    let asks = lines
        .iter()
        .find(|l| l.trait_ == "Asks when the ask is unclear")
        .unwrap();
    assert!(asks.moments.is_empty(), "found by words");
    // Then the moments each is matched on, one job a line, in the queue.
    assert!(red.situations.is_empty());
    common::jobs(&app).await;
    assert_eq!(model.jobs(), ["learn", "learn", "moments", "moments"]);
    let mut conn = app.db.acquire().await.unwrap();
    let red = lines::one(&mut conn, red.id).await.unwrap().unwrap();
    assert_eq!(red.situations.len(), 4);
    let examples = kelve_store::examples::of(&mut conn, &Owner::Line(red.id))
        .await
        .unwrap();
    assert_eq!(
        examples.iter().filter(|e| e.kind == Kind::Fires).count(),
        20
    );
    assert_eq!(examples.iter().filter(|e| e.kind == Kind::Not).count(), 5);
    assert!(
        kelve_store::examples::floor(&mut conn, &Owner::Line(red.id))
            .await
            .unwrap()
            .is_some()
    );
    let moments_sent = &model.sent()[2];
    assert!(
        moments_sent["lines"][0]["avoid"]
            .as_array()
            .unwrap()
            .contains(&json!("Sam"))
    );
    drop(conn);
    // The same flow again teaches what it did: nothing more is sent.
    let again = jobs::learn_from_flow(&app, TASK).await.unwrap();
    assert_eq!(again, learnt);
    assert_eq!(model.jobs().len(), 4);
    // The persona shows them by the moment each is about, the one with no
    // moment of its own under Anywhere. A session starts with the one found
    // by words; the other comes at its moment.
    let view = kelve_server::persona::view(&app).await.unwrap();
    assert_eq!(view.areas.iter().map(|a| a.lines.len()).sum::<usize>(), 2);
    let asks = live(&app)
        .await
        .into_iter()
        .find(|l| l.moments.is_empty())
        .unwrap();
    let anywhere = view.areas.last().unwrap();
    assert_eq!(anywhere.title, "Anywhere");
    assert!(anywhere.lines.iter().any(|l| l.id == asks.id));
    assert!(
        view.start.contains(&format!("- {}", asks.sentence)),
        "{}",
        view.start
    );
    assert!(!view.start.contains(&red.sentence), "{}", view.start);
    assert!(
        !view.start.contains("Their reason"),
        "no reason as a session starts"
    );
}

#[tokio::test]
async fn a_second_flow_that_says_otherwise_replaces_and_keeps_the_old() {
    let (app, model) = kelve().await;
    key(&app).await;
    write(&app, CAREFUL).await;
    jobs::learn_from_flow(&app, TASK).await.unwrap();
    let before: Vec<i64> = live(&app).await.iter().map(|l| l.id).collect();
    write(&app, QUICK).await;
    let learnt = jobs::learn_from_flow(&app, TASK).await.unwrap();
    // The model was shown the lines they have, with their moments.
    let sent = model
        .sent()
        .into_iter()
        .rev()
        .find(|m| m.get("at").is_some())
        .unwrap();
    assert_eq!(sent["lines"].as_array().unwrap().len(), 2);
    assert!(
        sent["lines"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["moments"] == json!(["test_fails"]))
    );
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
    write(&app, CAREFUL).await;
    let r = jobs::learn_from_flow(&app, TASK).await;
    assert!(matches!(r, Err(JobError::NeedsKey)), "{r:?}");
    let api: kelve_server::error::ApiError = JobError::NeedsKey.into();
    assert_eq!(api.status, StatusCode::PRECONDITION_REQUIRED);
    assert_eq!(api.extra, Some(json!({ "needsKey": true })));
    assert!(api.message.contains("needs a key"), "{}", api.message);
    // Asked again, still one waiting.
    let _ = jobs::learn_from_flow(&app, TASK).await;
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
    assert_eq!(model.jobs(), ["learn", "moments", "moments"]);
    let mut conn = app.db.acquire().await.unwrap();
    assert_eq!(
        kelve_store::jobs::waiting_for_key(&mut conn).await.unwrap(),
        0
    );
    drop(conn);
    // The page asking as well, once the key's given, asks the model nothing more.
    let learnt = jobs::learn_from_flow(&app, TASK).await.unwrap();
    assert_eq!(learnt.lines.len(), 2);
    assert_eq!(model.jobs().len(), 3);
    // A line it made taken out since: the same flow is learnt afresh.
    let mut conn = app.db.acquire().await.unwrap();
    lines::remove(&mut conn, learnt.kept[0].line).await.unwrap();
    drop(conn);
    jobs::learn_from_flow(&app, TASK).await.unwrap();
    assert_eq!(model.jobs()[3], "learn");
    assert_eq!(live(&app).await.len(), 2);
}

#[tokio::test]
async fn a_provider_that_fails_is_tried_again_from_the_queue() {
    let (app, model) = kelve().await;
    key(&app).await;
    write(&app, CAREFUL).await;
    // Busy three times over: the call gives up, and the job waits.
    for _ in 0..3 {
        model.say(529);
    }
    let r = jobs::learn_from_flow(&app, TASK).await;
    assert!(
        matches!(&r, Err(JobError::Failed(said)) if said.contains("busy")),
        "{r:?}"
    );
    assert!(live(&app).await.is_empty());
    common::jobs(&app).await;
    assert_eq!(live(&app).await.len(), 2);
}

#[tokio::test]
async fn lines_kept_before_kelve_wrote_moments_get_theirs() {
    let (app, model) = kelve().await;
    key(&app).await;
    let id = {
        let mut conn = app.db.acquire().await.unwrap();
        lines::keep(
            &mut conn,
            &kelve_core::line::Line::new(&kelve_core::line::Parts {
                when: "the tests fail after your change".into(),
                act: "find out why before you change a test".into(),
                rather: "editing the test until it passes".into(),
                ..Default::default()
            }),
        )
        .await
        .unwrap()
    };
    assert_eq!(jobs::moments_for_older_lines(&app).await.unwrap(), 1);
    common::jobs(&app).await;
    assert_eq!(model.jobs(), ["moments"]);
    assert_eq!(jobs::moments_for_older_lines(&app).await.unwrap(), 0);
    let mut conn = app.db.acquire().await.unwrap();
    let found = kelve_server::matching::find(&mut conn, "CI went red on a test I didn't touch")
        .await
        .unwrap();
    assert_eq!(found.first().map(|f| &f.owner), Some(&Owner::Line(id)));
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
    write(&app, CAREFUL).await;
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
    assert_eq!(learnt["kept"][1]["lines"], json!([5]));
    let (status, body, _) =
        common::call(&router, "GET", "/api/persona", Some(&cookie), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let view: Value = serde_json::from_str(&body).unwrap();
    let shown: usize = view["areas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["lines"].as_array().unwrap().len())
        .sum();
    assert_eq!(shown, 2);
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
async fn instead_at_its_moment_and_the_look() {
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
    // The first change of the turn, as the hook would have seen it.
    assert_eq!(sent["at"], json!(["before_first_change"]));
    assert!(
        !sent
            .to_string()
            .contains("ghp_abcdefghijklmnopqrstuvwxyz0123456789"),
        "secrets stripped"
    );
    let kept = live(&app).await;
    assert_eq!(kept[0].moments, [Moment::BeforeFirstChange]);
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
    // Its moments are written once, for the new line.
    common::jobs(&app).await;
    assert_eq!(model.jobs().iter().filter(|j| *j == "moments").count(), 1);

    let look = jobs::look(&app, "a small blue robot with round eyes")
        .await
        .unwrap();
    assert_eq!(look.rows.len(), 11);
    let view = kelve_server::persona::view(&app).await.unwrap();
    assert_eq!(view.look, Some(look));
}

#[tokio::test]
async fn the_character_is_compiled_once_its_file_settles() {
    let (app, model) = kelve().await;
    key(&app).await;
    let (router, cookie) = common::signed_in(&app).await;
    let file = "# Who is Pip? Answer any, skip any.\nvoice: dry, few words\nwhen praised: changes the subject\na thing it always says: Right then.";
    let (status, body, _) = common::call(
        &router,
        "PUT",
        "/api/persona/character",
        Some(&cookie),
        None,
        Some(json!({ "character": file })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // Waiting a moment after it changes; then compiled.
    assert!(model.jobs().is_empty());
    common::jobs(&app).await;
    assert_eq!(model.jobs(), ["character"]);
    let sent = &model.sent()[0];
    assert_eq!(sent["byWords"], json!(["when praised"]));
    let mut conn = app.db.acquire().await.unwrap();
    let p = kelve_store::persona::get(&mut conn).await.unwrap();
    assert_eq!(p.character, file, "their words stay as they wrote them");
    let compiled = p.compiled.unwrap();
    assert!(compiled.core.starts_with("You talk like this"));
    let keys: Vec<&str> = compiled.keys.iter().map(|k| k.key.as_str()).collect();
    assert_eq!(keys, ["voice", "when praised", "a thing it always says"]);
    assert!(compiled.keys.iter().all(|k| k.phrases.len() == 3));
    // Praise is found by what the person's message means.
    let found = kelve_server::matching::find(&mut conn, "Lovely work, thanks so much")
        .await
        .unwrap();
    assert_eq!(
        found.first().map(|f| &f.owner),
        Some(&Owner::Character("when_praised".into())),
        "{found:?}"
    );
    drop(conn);
    // The same file again asks nothing.
    jobs::run_queued(&app, jobs::CHARACTER, &json!({}))
        .await
        .unwrap();
    assert_eq!(model.jobs().len(), 1);
    // Emptied: what was compiled goes, and nothing is found.
    let (status, _, _) = common::call(
        &router,
        "PUT",
        "/api/persona/character",
        Some(&cookie),
        None,
        Some(json!({ "character": "voice: " })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    common::jobs(&app).await;
    let mut conn = app.db.acquire().await.unwrap();
    assert!(
        kelve_store::persona::get(&mut conn)
            .await
            .unwrap()
            .compiled
            .is_none()
    );
    assert!(
        kelve_server::matching::find(&mut conn, "Lovely work, thanks so much")
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(model.jobs().len(), 1);
}
