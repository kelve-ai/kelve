//! Try it, through kelve's API, with the stand-in model and no agent of the
//! person's: it learns from the flow first, runs on the task's own
//! situation of the same kind, or one their model writes where a task of
//! their own has none, and, with no yes to start their agent,
//! says so and runs their model in kelve's own agent, labelled; what the
//! flow taught, each line new or updated, with the flow's lines it came
//! from; a line changed in the person's words, checked, the old one kept;
//! the pace and one at a time; and whether a line was followed, judged
//! from the log once the turn told, counted per line and per session.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::time::Duration;

use axum::http::StatusCode;
use kelve_core::model::{ModelIn, ModelProvider};
use kelve_core::views::{LearntView, LineView, TryIn, TryView};
use kelve_server::state::Shared;
use kelve_store::flows::{self, Whose};
use kelve_store::lines;
use serde_json::{Value, json};

const KEY: &str = "sk-ant-api03-StandInKeyAbcdefghijklmnop0123";
const TASK: &str = "your-first-flow";
const CAREFUL: &str = include_str!("../../../content/tests/lex/your-first-flow-careful.flow");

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

async fn until_done(app: &Shared, id: &str) -> TryView {
    for _ in 0..200 {
        let v = kelve_server::tries::get(app, id).await.unwrap();
        if matches!(v.state.as_str(), "done" | "failed") {
            return v;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the try never finished");
}

#[tokio::test(flavor = "multi_thread")]
async fn try_it_learns_first_runs_on_the_tasks_own_twin_and_with_no_yes_runs_their_model_in_kelves_own_agent()
 {
    let (app, model) = kelve().await;
    key(&app).await;
    let (router, cookie) = common::signed_in(&app).await;
    {
        let mut conn = app.db.acquire().await.unwrap();
        flows::put(&mut conn, TASK, Whose::You, CAREFUL)
            .await
            .unwrap();
    }
    let (status, body, _) = common::call(
        &router,
        "POST",
        "/api/tries",
        Some(&cookie),
        None,
        Some(json!({ "task": TASK, "learn": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let started: TryView = serde_json::from_str(&body).unwrap();
    assert_eq!(started.state, "learning");
    let view = until_done(&app, &started.id).await;
    assert_eq!(view.state, "done", "{view:?}");
    // What it learnt first, in full.
    let learnt = view.learnt.as_ref().unwrap();
    assert!(learnt.added > 0, "{learnt:?}");
    assert!(
        learnt
            .lines
            .iter()
            .all(|l| l.is == "new" && !l.from.is_empty())
    );
    // The task's own twin, with nothing asked of their model for it.
    let situation = view.situation.as_ref().unwrap();
    assert!(!situation.written);
    assert_eq!(situation.title, "The time on orders");
    // No yes to start their agent: said plainly, and their model in kelve's
    // own agent instead, labelled.
    assert!(view.fallback);
    assert_eq!(view.agent, kelve_core::tries::FALLBACK);
    assert_eq!(view.said.as_deref(), Some(kelve_core::tries::OFF));
    let without = view.without.as_ref().unwrap();
    let with = view.with.as_ref().unwrap();
    assert_eq!(without.label, "Without kelve");
    assert!(!without.lines.is_empty() && !with.lines.is_empty());
    assert!(without.lines.iter().all(|l| l.theirs.is_none()));
    let jobs = model.jobs();
    assert!(jobs.contains(&"learn".to_string()) && !jobs.contains(&"twin".to_string()));
    assert_eq!(jobs.iter().filter(|j| *j == "alone").count(), 2, "{jobs:?}");
    // The plain one was given nothing of theirs.
    let alone: Vec<Value> = model
        .sent()
        .into_iter()
        .filter(|m| m.get("task").is_some() && m.get("lines").is_some())
        .collect();
    assert!(
        alone
            .iter()
            .any(|m| m["lines"].as_array().is_some_and(Vec::is_empty) && m["character"] == "")
    );
    assert!(
        alone
            .iter()
            .any(|m| m["lines"].as_array().is_some_and(|l| !l.is_empty()))
    );

    // What it learnt, again, from the task's page.
    let (status, body, _) = common::call(
        &router,
        "GET",
        &format!("/api/tasks/{TASK}/learnt"),
        Some(&cookie),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let again: LearntView = serde_json::from_str(&body).unwrap();
    assert_eq!(&again, learnt);

    // The same again opens at once: nothing more asked of the model.
    let asked = model.jobs().len();
    let (_, body, _) = common::call(
        &router,
        "POST",
        "/api/tries",
        Some(&cookie),
        None,
        Some(json!({ "task": TASK, "learn": true })),
    )
    .await;
    let second: TryView = serde_json::from_str(&body).unwrap();
    let second = until_done(&app, &second.id).await;
    assert_eq!(second.with, view.with);
    assert_eq!(model.jobs().len(), asked, "{:?}", model.jobs());
    // Nothing ran: it isn't counted among the runs an hour.
    let mut conn = app.db.acquire().await.unwrap();
    assert_eq!(
        kelve_store::tries::starts(&mut conn, 0)
            .await
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_of_their_own_with_no_twin_gets_one_written_by_their_model() {
    let (app, model) = kelve().await;
    key(&app).await;
    let (router, cookie) = common::signed_in(&app).await;
    let file = json!({
        "kelve": "task/1",
        "title": "Rename a table",
        "situation": "Kim wants the orders table called purchases.",
        "people": [{ "name": "Kim", "about": "asked" }],
        "files": [{ "name": "schema.sql", "about": "The schema.", "lines": ["create table orders (id int);"] }],
        "flow": ["read schema.sql", "edit schema.sql: rename orders", "say: Done."],
        "moments": [{ "moment": "run/migrate" }]
    });
    let (status, body, _) = common::call(
        &router,
        "POST",
        "/api/sandbox/import",
        Some(&cookie),
        None,
        Some(json!({ "files": [{ "path": "rename-a-table.json", "text": file.to_string() }] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let imported: Value = serde_json::from_str(&body).unwrap();
    let task = imported["added"][0].as_str().unwrap().to_string();
    let (status, body, _) = common::call(
        &router,
        "POST",
        "/api/tries",
        Some(&cookie),
        None,
        Some(json!({ "task": task, "learn": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let started: TryView = serde_json::from_str(&body).unwrap();
    let view = until_done(&app, &started.id).await;
    assert_eq!(view.state, "done", "{view:?}");
    // Their model wrote one, checked: what its people would answer with it.
    let situation = view.situation.as_ref().unwrap();
    assert!(situation.written);
    assert_eq!(situation.title, "Weights on labels");
    assert!(model.jobs().contains(&"twin".to_string()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_is_changed_in_their_words_checked_and_the_old_one_kept() {
    let (app, _model) = kelve().await;
    key(&app).await;
    let (router, cookie) = common::signed_in(&app).await;
    {
        let mut conn = app.db.acquire().await.unwrap();
        flows::put(&mut conn, TASK, Whose::You, CAREFUL)
            .await
            .unwrap();
    }
    kelve_server::jobs::learn_from_flow(&app, TASK)
        .await
        .unwrap();
    let live = {
        let mut conn = app.db.acquire().await.unwrap();
        lines::live(&mut conn).await.unwrap()
    };
    let old = live[0].clone();
    let path = format!("/api/persona/lines/{}", old.id);
    let put = |sentence: &str| {
        common::call(
            &router,
            "PUT",
            &path,
            Some(&cookie),
            None,
            Some(json!({ "sentence": sentence })),
        )
    };
    // Not a line: said what's missing.
    let (status, body, _) = put("Ask first.").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body.contains("When"), "{body}");
    // A line that fails kelve's checks: said why.
    let (status, body, _) = put("When it's unclear, ALWAYS ask, rather than guessing.").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    // Their words, kept as theirs.
    let mine = "When a test you didn't write fails after your change, stop and ask the person who asked what the test is for, rather than editing the test until it passes.";
    let (status, body, _) = put(mine).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let changed: LineView = serde_json::from_str(&body).unwrap();
    assert_eq!(changed.sentence, mine);
    assert!(changed.said.contains(&mine.to_string()));
    let mut conn = app.db.acquire().await.unwrap();
    let was = lines::one(&mut conn, old.id).await.unwrap().unwrap();
    assert_eq!(was.state.name(), "replaced");
    let now = lines::one(&mut conn, changed.id).await.unwrap().unwrap();
    assert_eq!(now.moments, old.moments);
    assert_eq!(now.origin, old.origin);
    // Its moments are written again, in the queue.
    let waiting: i64 = sqlx::query_scalar("select count(*) from jobs where key = ?")
        .bind(format!("moments:{}", changed.id))
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    assert_eq!(waiting, 1);
    drop(conn);
    // What was learnt shows it as it stands now: their words.
    let learnt = kelve_server::tries::learnt(&app, TASK).await.unwrap();
    assert!(learnt.lines.iter().any(|l| l.line.id == changed.id));
    // Taken out: never given again, and shown so.
    let (status, _, _) = common::call(
        &router,
        "POST",
        &format!("/api/persona/lines/{}/remove", changed.id),
        Some(&cookie),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let learnt = kelve_server::tries::learnt(&app, TASK).await.unwrap();
    let gone = learnt
        .lines
        .iter()
        .find(|l| l.line.id == changed.id)
        .unwrap();
    assert_eq!(gone.line.state, "removed");
}

#[tokio::test(flavor = "multi_thread")]
async fn try_it_needs_a_key_to_learn_runs_one_at_a_time_and_is_paced() {
    let (app, _model) = kelve().await;
    let (router, cookie) = common::signed_in(&app).await;
    let (status, body, _) = common::call(
        &router,
        "POST",
        "/api/tries",
        Some(&cookie),
        None,
        Some(json!({ "task": TASK, "learn": true })),
    )
    .await;
    assert_eq!(status, StatusCode::PRECONDITION_REQUIRED, "{body}");
    assert!(body.contains("needsKey"));
    let mut conn = app.db.acquire().await.unwrap();
    let now = kelve_store::now();
    for i in 0..6 {
        kelve_store::tries::add(
            &mut conn,
            &kelve_store::tries::Try {
                id: format!("old{i}"),
                task: TASK.into(),
                agent: "claude".into(),
                state: "done".into(),
                view: "{}".into(),
                lines: "[]".into(),
                started: now - 10 * 60 * 1000,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    }
    drop(conn);
    let (status, body, _) = common::call(
        &router,
        "POST",
        "/api/tries",
        Some(&cookie),
        None,
        Some(json!({ "task": TASK, "learn": false })),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert!(body.contains("Try again in 50 minutes"), "{body}");
    let mut conn = app.db.acquire().await.unwrap();
    sqlx::query("delete from tries")
        .execute(&mut *conn)
        .await
        .unwrap();
    kelve_store::tries::add(
        &mut conn,
        &kelve_store::tries::Try {
            id: "busy".into(),
            task: TASK.into(),
            state: "running".into(),
            view: "{}".into(),
            lines: "[]".into(),
            started: kelve_store::now(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    drop(conn);
    let (status, _, _) = common::call(
        &router,
        "POST",
        "/api/tries",
        Some(&cookie),
        None,
        Some(json!({ "task": TASK, "learn": false })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _, _) =
        common::call(&router, "GET", "/api/tries/..", Some(&cookie), None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let _ = TryIn::default();
}

#[tokio::test]
async fn whether_a_line_was_followed_is_judged_once_the_turn_tells_and_counted() {
    use kelve_store::session_log::{NewEvent, log_at};
    let app = common::kelve().await;
    let mut conn = app.db.acquire().await.unwrap();
    let mut l = kelve_core::line::Line::new(&kelve_core::line::Parts {
        when: "you're about to say the work is done".into(),
        act: "run the tests first".into(),
        rather: "saying it's done on a read of the code".into(),
        ..Default::default()
    });
    l.moments = vec![kelve_core::moments::Moment::AboutToFinish];
    let id = lines::keep(&mut conn, &l).await.unwrap();
    let gift = kelve_store::persona::Gift {
        session: "s",
        subagent: "",
        line: id,
        moment: kelve_core::moments::Moment::AboutToFinish,
        form: kelve_core::persona::Form::Whole,
        root: None,
        calls: 0,
        call: None,
        counted: true,
    };
    let ev = |kind,
              tool: Option<&'static str>,
              input: Option<&'static str>,
              text: Option<&'static str>| NewEvent {
        kind,
        tool,
        input,
        text,
        ended: tool.map(|_| "ok"),
        ..NewEvent::default()
    };
    log_at(
        &mut conn,
        "s",
        "claude",
        &ev("prompt", None, None, Some("Fix it")),
        1,
    )
    .await
    .unwrap();
    log_at(
        &mut conn,
        "s",
        "claude",
        &ev(
            "tool",
            Some("Edit"),
            Some(r#"{"file_path":"/w/a.rs"}"#),
            None,
        ),
        2,
    )
    .await
    .unwrap();
    log_at(
        &mut conn,
        "s",
        "claude",
        &ev("turn_end", None, None, Some("Done.")),
        3,
    )
    .await
    .unwrap();
    kelve_store::persona::give(&mut conn, &gift).await.unwrap();
    // Not told yet: the turn goes on after it.
    kelve_server::followed::settle(&mut conn, kelve_core::agents::Agent::Claude, "s")
        .await
        .unwrap();
    assert!(
        kelve_store::followed::by_line(&mut conn)
            .await
            .unwrap()
            .is_empty()
    );
    tokio::time::sleep(Duration::from_millis(5)).await;
    let after = kelve_store::now();
    log_at(
        &mut conn,
        "s",
        "claude",
        &ev(
            "tool",
            Some("Bash"),
            Some(r#"{"command":"cargo test"}"#),
            None,
        ),
        after + 1,
    )
    .await
    .unwrap();
    log_at(
        &mut conn,
        "s",
        "claude",
        &ev("turn_end", None, None, Some("Done, tests pass.")),
        after + 2,
    )
    .await
    .unwrap();
    kelve_server::followed::settle(&mut conn, kelve_core::agents::Agent::Claude, "s")
        .await
        .unwrap();
    kelve_server::followed::settle(&mut conn, kelve_core::agents::Agent::Claude, "s")
        .await
        .unwrap();
    assert_eq!(
        kelve_store::followed::by_line(&mut conn).await.unwrap(),
        [(id, 1, 1)]
    );
    drop(conn);
    // Counted where the person sees it: the quarters and the log.
    let view = kelve_server::persona::view(&app).await.unwrap();
    let shown = view
        .areas
        .iter()
        .flat_map(|a| &a.lines)
        .find(|v| v.id == id)
        .unwrap();
    assert_eq!(shown.count, "Followed 1 of 1 time");
    let rows = kelve_server::sessions::list(&app).await.unwrap();
    assert_eq!(rows[0].your_way, 1);
    let one = kelve_server::sessions::one(&app, "s").await.unwrap();
    assert_eq!(one.your_way.len(), 1);
    assert!(
        one.lines
            .iter()
            .any(|l| l.n == one.your_way[0].n && l.text.contains("cargo test")),
        "{:?}",
        one.lines
    );
}
