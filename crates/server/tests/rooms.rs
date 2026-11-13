//! The quarters, the log and Outside, through their routes, as the signed
//! in page asks for them, against the stand-in model (`common::model`):
//! the agent's name, its character, putting a look back and taking a line
//! out; a session from the session log, filled out from Claude Code's own
//! file, with each reminder in its place, and instead under one of its
//! lines; and an episode, flat and then in its own voice. Only the person:
//! none of it answers without a signed-in browser.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use axum::Router;
use axum::http::StatusCode;
use kelve_core::line::{Line, Origin, Parts};
use kelve_core::model::{ModelIn, ModelProvider};
use kelve_server::state::Shared;
use kelve_store::session_log::{self, NewEvent};
use serde_json::{Value, json};

const KEY: &str = "sk-ant-api03-StandInKeyAbcdefghijklmnop0123";

async fn kelve() -> (Shared, common::model::Model, Router, String) {
    let (model, url) = common::model::start().await;
    let app = common::kelve_with(|c| c.endpoints.model = Some(url)).await;
    let (router, cookie) = common::signed_in(&app).await;
    (app, model, router, cookie)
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

/// A call from the signed-in page: its status, and what it said.
async fn ask(
    router: &Router,
    cookie: &str,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let (status, text, _) = common::call(router, method, path, Some(cookie), None, body).await;
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

fn line(when: &str, act: &str) -> Line {
    let mut l = Line::new(&Parts {
        when: when.into(),
        act: act.into(),
        rather: "guessing what they meant".into(),
        ..Parts::default()
    });
    l.trait_ = "Asks when the ask is unclear".into();
    l.area = "coding".into();
    l.said = vec!["ask Sam: how much, and from when?".into()];
    l.origin = Origin::Task {
        task: "a-late-fee".into(),
        lines: vec![4],
    };
    l
}

#[tokio::test]
async fn none_of_it_answers_without_a_signed_in_browser() {
    let (app, _model, _router, _cookie) = kelve().await;
    let router = kelve_server::router(app.clone());
    for (method, path, body) in [
        ("GET", "/api/sessions", None),
        ("GET", "/api/sessions/s", None),
        (
            "POST",
            "/api/sessions/s/instead",
            Some(json!({ "line": 1, "wrote": "x" })),
        ),
        (
            "POST",
            "/api/sessions/s/offer",
            Some(json!({ "before": "re" })),
        ),
        ("PUT", "/api/persona/name", Some(json!({ "name": "Pip" }))),
        (
            "PUT",
            "/api/persona/agents",
            Some(json!({ "agent": "claude", "on": false })),
        ),
        (
            "PUT",
            "/api/persona/look",
            Some(json!({ "look": null, "described": "" })),
        ),
        ("POST", "/api/persona/lines/1/remove", None),
        ("GET", "/api/episodes", None),
        ("GET", "/api/episodes/the-same-table", None),
    ] {
        let (status, _, _) = common::call(&router, method, path, None, None, body.clone()).await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "{method} {path} without a browser"
        );
        // The command line's secret is the agent's, and reads none of it.
        let (status, _, _) = common::call(
            &router,
            method,
            path,
            None,
            Some(&format!("Bearer {}", app.secret)),
            body,
        )
        .await;
        assert!(status.is_client_error(), "{method} {path} for the agent");
    }
}

#[tokio::test]
async fn its_name_character_look_and_lines_are_the_persons_to_change() {
    let (app, _model, router, cookie) = kelve().await;
    let (status, view) = ask(
        &router,
        &cookie,
        "PUT",
        "/api/persona/name",
        Some(json!({ "name": "  Pip  the   second " })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["name"], "Pip the second");
    for bad in ["", "   ", "a name far too long for a small agent to wear"] {
        let (status, said) = ask(
            &router,
            &cookie,
            "PUT",
            "/api/persona/name",
            Some(json!({ "name": bad })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(
            said["error"]
                .as_str()
                .unwrap()
                .starts_with("Give it a name")
        );
    }

    let file = "# Who is Dot? Answer any, skip any.\nvoice: dry, few words\na thing it always says: Right then.";
    // Its character is the sandbox's "Who is Dot?", kept as it's written.
    let (status, _) = ask(
        &router,
        &cookie,
        "PUT",
        "/api/tasks/who-is-dot/flow",
        Some(json!({ "flow": file })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, view) = ask(&router, &cookie, "GET", "/api/persona", None).await;
    assert_eq!(view["character"], file);
    let (_, task) = ask(&router, &cookie, "GET", "/api/tasks/who-is-dot", None).await;
    assert_eq!(task["flow"], file);
    let (_, areas) = ask(&router, &cookie, "GET", "/api/areas", None).await;
    assert!(
        areas
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|a| a["themes"].as_array().unwrap())
            .flat_map(|t| t["tasks"].as_array().unwrap())
            .any(|t| t["id"] == "who-is-dot" && t["done"] == true),
        "Who is Dot? is done once it has a character"
    );
    assert!(
        view["start"]
            .as_str()
            .unwrap()
            .contains("voice: dry, few words"),
        "a session starts with who it is: {}",
        view["start"]
    );

    // A look tried on, and put back as it was: none.
    key(&app).await;
    let (status, _) = ask(
        &router,
        &cookie,
        "POST",
        "/api/persona/look",
        Some(json!({ "description": "a small blue robot" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, view) = ask(
        &router,
        &cookie,
        "PUT",
        "/api/persona/look",
        Some(json!({ "look": null, "described": "" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["look"], Value::Null);
    let (status, _) = ask(
        &router,
        &cookie,
        "PUT",
        "/api/persona/look",
        Some(json!({ "look": { "rows": ["x"], "colours": [], "eyeRow": 0, "eyeColumns": [] }, "described": "" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a look that can't be drawn"
    );

    // A line, where it came from, and taken out.
    let id = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::lines::keep(
            &mut conn,
            &line(
                "the ask leaves out what they mean",
                "ask them what they mean",
            ),
        )
        .await
        .unwrap()
    };
    let (_, view) = ask(&router, &cookie, "GET", "/api/persona", None).await;
    let shown = &view["areas"][0]["lines"][0];
    assert_eq!(shown["trait"], "Asks when the ask is unclear");
    assert_eq!(shown["place"], "A late fee, line 4");
    assert!(
        view["start"]
            .as_str()
            .unwrap()
            .contains("When the ask leaves out what they mean")
    );
    let (status, view) = ask(
        &router,
        &cookie,
        "POST",
        &format!("/api/persona/lines/{id}/remove"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["areas"], json!([]));
    assert!(
        !view["start"].as_str().unwrap().contains("When the ask"),
        "never given again"
    );
    let (status, said) = ask(
        &router,
        &cookie,
        "POST",
        &format!("/api/persona/lines/{id}/remove"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(said["error"], "That line isn't there any more.");
}

/// Claude Code's own file for session `s`: the person's message, its
/// reasoning and words, a read, a test run that fails, and its last words.
fn transcript(at: impl Fn(i64) -> String) -> String {
    [
        json!({ "type": "user", "timestamp": at(10), "cwd": "/w/ledger", "message": { "content": "Fix the export: totals are off." } }),
        json!({ "type": "assistant", "timestamp": at(20), "message": { "content": [
            { "type": "thinking", "thinking": "The totals come from csv.rs.\nI should read it first." },
            { "type": "text", "text": "Reading the export." },
            { "type": "tool_use", "id": "toolu_1", "name": "Read", "input": { "file_path": "/w/ledger/src/csv.rs" } }
        ] } }),
        json!({ "type": "user", "timestamp": at(25), "message": { "content": [
            { "type": "tool_result", "tool_use_id": "toolu_1", "content": "fn total() {}" }
        ] } }),
        json!({ "type": "assistant", "timestamp": at(30), "message": { "content": [
            { "type": "tool_use", "id": "toolu_2", "name": "Bash", "input": { "command": "cargo test" } }
        ] } }),
        json!({ "type": "user", "timestamp": at(40), "message": { "content": [
            { "type": "tool_result", "tool_use_id": "toolu_2", "is_error": true, "content": "test totals ... FAILED\n1 failed" }
        ] } }),
        json!({ "type": "assistant", "timestamp": at(50), "message": { "content": [
            { "type": "text", "text": "Done: the totals are fixed." }
        ] } }),
    ]
    .iter()
    .map(Value::to_string)
    .collect::<Vec<_>>()
    .join("\n")
}

#[tokio::test]
async fn a_session_is_read_as_a_flow_with_each_reminder_in_its_place_and_instead_under_a_line() {
    let (app, model, router, cookie) = kelve().await;
    let t0 = kelve_store::now() - 60 * 60 * 1000;
    let ms = |s: i64| t0 + s * 1000;
    let iso = |s: i64| {
        chrono::DateTime::from_timestamp_millis(ms(s))
            .unwrap()
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
    };
    let id = {
        let mut conn = app.db.acquire().await.unwrap();
        let id = kelve_store::lines::keep(
            &mut conn,
            &line("a test you didn't write fails", "read the test first"),
        )
        .await
        .unwrap();
        // What the hook saw: the person's message, two tool calls, the end.
        for (at, e) in [
            (
                10,
                NewEvent {
                    kind: "prompt",
                    text: Some("Fix the export: totals are off."),
                    cwd: Some("/w/ledger"),
                    ..NewEvent::default()
                },
            ),
            (
                20,
                NewEvent {
                    kind: "tool",
                    call: Some("toolu_1"),
                    tool: Some("Read"),
                    input: Some(r#"{"file_path":"/w/ledger/src/csv.rs"}"#),
                    ended: Some("ok"),
                    cwd: Some("/w/ledger"),
                    ..NewEvent::default()
                },
            ),
            (
                30,
                NewEvent {
                    kind: "tool",
                    call: Some("toolu_2"),
                    tool: Some("Bash"),
                    input: Some(r#"{"command":"cargo test"}"#),
                    ended: Some("failed"),
                    error: Some("1 failed"),
                    cwd: Some("/w/ledger"),
                    ..NewEvent::default()
                },
            ),
            (
                50,
                NewEvent {
                    kind: "turn_end",
                    text: Some("Done: the totals are fixed."),
                    ..NewEvent::default()
                },
            ),
        ] {
            session_log::log_at(&mut conn, "s", "claude", &e, ms(at))
                .await
                .unwrap();
        }
        // What kelve gave: who it is as it started, and the line before the run.
        for (line, moment, at, call) in [
            (None, "character", 1, None),
            (Some(id), "tool", 29, Some("toolu_2")),
        ] {
            sqlx::query("insert into given (session, line, moment, at, calls, call) values ('s', ?, ?, ?, 0, ?)")
                .bind(line)
                .bind(moment)
                .bind(ms(at))
                .bind(call)
                .execute(&mut *conn)
                .await
                .unwrap();
        }
        id
    };

    let (status, list) = ask(&router, &cookie, "GET", "/api/sessions", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list[0]["id"], "s");
    assert_eq!(list[0]["title"], "Fix the export: totals are off.");
    assert_eq!(list[0]["agent"], "Claude Code");
    assert_eq!(list[0]["reminders"], 2);

    // Only what the hook saw.
    let (status, s) = ask(&router, &cookie, "GET", "/api/sessions/s", None).await;
    assert_eq!(status, StatusCode::OK, "{s}");
    assert_eq!(s["whole"], false);
    let lines = |s: &Value| -> Vec<(String, String)> {
        s["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| {
                (
                    l["kind"].as_str().unwrap().to_string(),
                    l["text"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    };
    assert_eq!(
        lines(&s),
        [
            ("kelve".to_string(), "who Dot is, in your words.".to_string()),
            ("you".into(), "Fix the export: totals are off.".into()),
            ("read".into(), "read src/csv.rs".into()),
            (
                "kelve".into(),
                "When a test you didn't write fails, read the test first, rather than guessing what they meant.".into()
            ),
            ("run".into(), "run cargo test".into()),
            ("say".into(), "say: Done: the totals are fixed.".into()),
        ]
    );
    assert_eq!(s["lines"][0]["reminder"]["when"], "As the session started");
    assert_eq!(s["lines"][0]["reminder"]["character"], true);
    assert_eq!(
        s["lines"][3]["reminder"]["lines"][0]["place"],
        "A late fee, line 4"
    );
    assert_eq!(s["lines"][4]["failed"], true);
    assert_eq!(s["lines"][4]["back"], "$ cargo test\n1 failed");

    // Filled out from the agent's own file: its reasoning and its words.
    let dir = common::folder(&[("s.jsonl", &transcript(iso))]);
    {
        let mut conn = app.db.acquire().await.unwrap();
        session_log::keep_transcript(
            &mut conn,
            "s",
            "claude",
            dir.join("s.jsonl").to_str().unwrap(),
        )
        .await
        .unwrap();
    }
    let (_, s) = ask(&router, &cookie, "GET", "/api/sessions/s", None).await;
    assert_eq!(s["whole"], true);
    assert_eq!(
        lines(&s)
            .iter()
            .map(|(k, _)| k.as_str())
            .collect::<Vec<_>>(),
        [
            "kelve", "you", "think", "say", "read", "kelve", "run", "say"
        ]
    );
    assert_eq!(s["lines"][2]["text"], "think: The totals come from csv.rs.");
    assert_eq!(
        s["lines"][2]["back"],
        "The totals come from csv.rs.\nI should read it first."
    );

    // As instead is written, what's offered: a verb, then a file it read.
    for (before, offer) in [("re", "ad "), ("read src/c", "sv.rs"), ("ask y", "ou: ")] {
        let (status, o) = ask(
            &router,
            &cookie,
            "POST",
            "/api/sessions/s/offer",
            Some(json!({ "before": before })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{o}");
        assert_eq!(o["offer"], offer, "after {before}");
    }

    // Instead, under the run: with no key, kelve says so.
    let wrote = json!({ "line": 7, "wrote": "read the failing test before anything else" });
    let (status, said) = ask(
        &router,
        &cookie,
        "POST",
        "/api/sessions/s/instead",
        Some(wrote.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::PRECONDITION_REQUIRED);
    assert_eq!(said["needsKey"], true);
    key(&app).await;
    let (status, kept) = ask(
        &router,
        &cookie,
        "POST",
        "/api/sessions/s/instead",
        Some(wrote),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{kept}");
    assert_eq!(kept["trait"], "Reads a failing test first");
    assert_eq!(kept["place"], "The log");
    let sent = model
        .sent()
        .into_iter()
        .find(|m| m.get("wrote").is_some())
        .unwrap();
    assert!(
        sent["moment"]
            .as_str()
            .unwrap()
            .starts_with("[7] run cargo test (Bash"),
        "{sent}"
    );
    let (_, s) = ask(&router, &cookie, "GET", "/api/sessions/s", None).await;
    assert_eq!(
        s["lines"][6]["instead"][0]["said"][0],
        "read the failing test before anything else"
    );

    // Not under the person's own words, nor kelve's.
    for n in [1, 2] {
        let (status, _) = ask(
            &router,
            &cookie,
            "POST",
            "/api/sessions/s/instead",
            Some(json!({ "line": n, "wrote": "x" })),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "line {n}");
    }
    let (status, said) = ask(&router, &cookie, "GET", "/api/sessions/nothing", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(said["error"], "That session isn't in the log any more.");
    assert!(id > 0);
}

#[tokio::test]
async fn the_log_says_when_each_reminder_was_given_and_to_whom() {
    let (app, _model, router, cookie) = kelve().await;
    let t0 = kelve_store::now() - 60 * 60 * 1000;
    let ms = |s: i64| t0 + s * 1000;
    {
        let mut conn = app.db.acquire().await.unwrap();
        let id = kelve_store::lines::keep(
            &mut conn,
            &line("a test you didn't write fails", "read the test first"),
        )
        .await
        .unwrap();
        for (at, e) in [
            (
                10,
                NewEvent {
                    kind: "prompt",
                    text: Some("Fix the export."),
                    ..NewEvent::default()
                },
            ),
            (
                20,
                NewEvent {
                    kind: "tool",
                    call: Some("toolu_1"),
                    tool: Some("Bash"),
                    input: Some(r#"{"command":"cargo test"}"#),
                    ended: Some("failed"),
                    ..NewEvent::default()
                },
            ),
            (
                30,
                NewEvent {
                    kind: "tool",
                    call: Some("toolu_2"),
                    tool: Some("Bash"),
                    input: Some(r#"{"command":"cargo test"}"#),
                    ended: Some("failed"),
                    ..NewEvent::default()
                },
            ),
            (
                50,
                NewEvent {
                    kind: "turn_end",
                    text: Some("Done."),
                    ..NewEvent::default()
                },
            ),
        ] {
            session_log::log_at(&mut conn, "t", "claude", &e, ms(at))
                .await
                .unwrap();
        }
        // What kelve's hook gave: a helper as it started, whole; the agent
        // when it was stuck; a helper at its own tool call; the agent as it
        // was about to say it was done.
        for (moment, subagent, at, call) in [
            ("brief", "h1", 15, None),
            ("stuck", "", 31, None),
            ("tool", "h1", 40, Some("toolu_h")),
            ("end", "", 51, None),
        ] {
            sqlx::query("insert into given (session, subagent, line, moment, at, calls, call) values ('t', ?, ?, ?, ?, 0, ?)")
                .bind(subagent)
                .bind(id)
                .bind(moment)
                .bind(ms(at))
                .bind(call)
                .execute(&mut *conn)
                .await
                .unwrap();
        }
    }
    let (_, list) = ask(&router, &cookie, "GET", "/api/sessions", None).await;
    assert_eq!(list[0]["reminders"], 4);
    let (status, s) = ask(&router, &cookie, "GET", "/api/sessions/t", None).await;
    assert_eq!(status, StatusCode::OK, "{s}");
    let shown: Vec<(String, String)> = s["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["kind"].as_str().unwrap().to_string(),
                l["reminder"]["when"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            )
        })
        .collect();
    let at = |kind: &str, when: &str| (kind.to_string(), when.to_string());
    assert_eq!(
        shown,
        [
            at("you", ""),
            at("kelve", "As a helper started"),
            at("run", ""),
            at("run", ""),
            at("kelve", "When the same command failed again"),
            at("kelve", "To a helper, as it used a tool"),
            at("say", ""),
            at("kelve", "Before it said it was done"),
        ]
    );
    // Each as it was said: whole, without the words of the made-up task it
    // came from.
    let whole = s["lines"][1]["text"].as_str().unwrap();
    assert!(
        whole.starts_with("When a test you didn't write fails"),
        "{whole}"
    );
    assert!(!whole.contains("Their words"), "{whole}");
}

#[tokio::test]
async fn an_episode_is_flat_with_no_character_and_in_its_own_voice_with_one() {
    let (app, model, router, cookie) = kelve().await;
    let (status, list) = ask(&router, &cookie, "GET", "/api/episodes", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["character"], false);
    assert_eq!(
        list["episodes"][0],
        json!({ "id": "the-same-table", "title": "The same table", "coming": false, "voiced": false })
    );
    assert_eq!(list["episodes"][1]["coming"], true);
    let (status, _) = ask(
        &router,
        &cookie,
        "GET",
        "/api/episodes/three-bullet-points",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Flat: as a standard agent goes, and the last line says so.
    let (status, e) = ask(
        &router,
        &cookie,
        "GET",
        "/api/episodes/the-same-table",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{e}");
    assert_eq!(e["voiced"], false);
    assert_eq!(e["set"], "bistro");
    assert_eq!(e["cast"]["q1"]["standard"], true);
    let last = e["lines"].as_array().unwrap().last().unwrap();
    assert!(
        last["say"]
            .as_str()
            .unwrap()
            .contains("how a standard agent books")
    );
    assert_eq!(
        last["echo"],
        json!({ "kind": "flat", "said": "Flat, isn’t it." })
    );

    // With a character, it needs a key to find its voice.
    {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::persona::set_character(
            &mut conn,
            "voice: dry\nwhen it's wrong: says so, once",
        )
        .await
        .unwrap();
        kelve_store::lines::keep(
            &mut conn,
            &line(
                "the ask is unclear and leaves out what they mean",
                "ask them what they mean",
            ),
        )
        .await
        .unwrap();
    }
    let (_, list) = ask(&router, &cookie, "GET", "/api/episodes", None).await;
    assert_eq!(list["episodes"][0]["voiced"], false);
    let (status, said) = ask(
        &router,
        &cookie,
        "GET",
        "/api/episodes/the-same-table",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::PRECONDITION_REQUIRED);
    assert_eq!(said["needsKey"], true);
    key(&app).await;
    let (status, e) = ask(
        &router,
        &cookie,
        "GET",
        "/api/episodes/the-same-table",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{e}");
    assert_eq!(e["voiced"], true);
    let film = e["lines"].as_array().unwrap();
    assert!(
        film.iter()
            .any(|l| l["say"] == "“Right then. Dinner, Friday, somewhere nice,” says Dot.")
    );
    let wrong = film
        .iter()
        .find(|l| l["say"].as_str().unwrap().contains("Saturday"))
        .unwrap();
    assert_eq!(
        wrong["echo"],
        json!({ "kind": "character", "prompt": "when it's wrong", "answer": "says so, once" })
    );
    let asked = film.iter().find(|l| l["echo"]["kind"] == "line").unwrap();
    assert!(asked["say"].as_str().unwrap().starts_with("Dot asks you"));
    assert_eq!(asked["echo"]["place"], "A late fee, line 4");
    // Kept for this character: asked once.
    let (status, _) = ask(
        &router,
        &cookie,
        "GET",
        "/api/episodes/the-same-table",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        model
            .jobs()
            .iter()
            .filter(|j| j.as_str() == "voice")
            .count(),
        1
    );
    // Outside says it's voiced, so the app needs no key to play it.
    let (_, list) = ask(&router, &cookie, "GET", "/api/episodes", None).await;
    assert_eq!(list["episodes"][0]["voiced"], true);
}
