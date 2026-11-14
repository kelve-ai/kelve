//! The sandbox's routes, through kelve's router on a store of its own: only
//! the person signed in on this browser reads them; a task's page; what's
//! offered as they pause; a run of "A late fee" that stops, is answered,
//! and ends beside Standard's; the tutorial's lessons; and beside.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

struct Browser {
    router: Router,
    cookie: Option<String>,
}

impl Browser {
    /// A kelve, and a browser signed in to it.
    async fn signed_in() -> Browser {
        let app = common::kelve().await;
        let token = "a-browser-session";
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::auth::add_session(&mut conn, &kelve_server::crypto::hash(token), None)
            .await
            .unwrap();
        Browser {
            router: kelve_server::router(app.clone()),
            cookie: Some(format!("kelve={token}")),
        }
    }

    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, "localhost:4600")
            .header("sec-fetch-site", "same-origin");
        if let Some(c) = &self.cookie {
            request = request.header(header::COOKIE, c);
        }
        let request = match body {
            Some(b) => request
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(b.to_string())),
            None => request.body(Body::empty()),
        }
        .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, value)
    }

    async fn ok(&self, method: &str, path: &str, body: Option<Value>) -> Value {
        let (status, value) = self.call(method, path, body).await;
        assert_eq!(status, StatusCode::OK, "{method} {path}: {value}");
        value
    }

    async fn run(&self, task: &str, flow: &str, left: &[&str], whatif: Option<&str>) -> Value {
        self.ok(
            "POST",
            &format!("/api/tasks/{task}/run"),
            Some(json!({ "flow": flow, "left": left, "whatif": whatif })),
        )
        .await
    }
}

const FEE: &str = "# A late fee\n# Sam: \"Add a late fee to overdue invoices.\"\n\n";

#[tokio::test]
async fn only_the_person_signed_in_reads_the_sandbox() {
    let mut b = Browser::signed_in().await;
    b.cookie = None;
    for (method, path) in [
        ("GET", "/api/areas"),
        ("GET", "/api/tasks/a-late-fee"),
        ("POST", "/api/tasks/a-late-fee/offer"),
        ("POST", "/api/tasks/a-late-fee/run"),
        ("POST", "/api/tasks/a-late-fee/beside"),
        ("POST", "/api/tasks/a-late-fee/parts"),
        ("PUT", "/api/tasks/a-late-fee/flow"),
        ("POST", "/api/tasks/a-discount-code/alone"),
    ] {
        let (status, _) = b.call(method, path, Some(json!({}))).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
}

#[tokio::test]
async fn the_areas_and_a_tasks_page() {
    let b = Browser::signed_in().await;
    let areas = b.ok("GET", "/api/areas", None).await;
    assert_eq!(areas[0]["title"], "Start here");
    assert_eq!(areas[0]["themes"][0]["tasks"][0]["id"], "your-first-flow");
    let t = b.ok("GET", "/api/tasks/a-late-fee", None).await;
    assert_eq!(t["title"], "A late fee");
    assert_eq!(t["start"], FEE);
    assert_eq!(t["area"]["title"], "Coding");
    assert!(
        t["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["example"] == "search total_due")
    );
    // A task only named, or none, isn't there.
    for id in ["a-flaky-test", "nothing"] {
        let (status, said) = b.call("GET", &format!("/api/tasks/{id}"), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(said["error"].as_str().unwrap().ends_with('.'));
    }
}

#[tokio::test]
async fn offers_wait_on_the_caret() {
    let b = Browser::signed_in().await;
    let offer = |flow: &str| {
        let line = flow.split('\n').count();
        let before = flow.rsplit('\n').next().unwrap().to_string();
        json!({ "flow": flow, "line": line, "before": before })
    };
    let said = b
        .ok("POST", "/api/tasks/a-late-fee/offer", Some(offer(FEE)))
        .await;
    assert_eq!(
        said,
        json!({ "offer": "think: no rate given. 2% from the due date is usual." })
    );
    let said = b
        .ok(
            "POST",
            "/api/tasks/a-late-fee/offer",
            Some(offer(&format!("{FEE}read te"))),
        )
        .await;
    assert_eq!(said["offer"], "rms.md");
}

#[tokio::test]
async fn a_late_fee_stops_is_answered_and_ends_beside_standards() {
    let b = Browser::signed_in().await;
    // It stops on the bug beside the job, offering Standard's block.
    let first = format!("{FEE}read invoice.rs\nsay: Done.");
    let r = b.run("a-late-fee", &first, &[], None).await;
    let stop = &r["run"]["stop"];
    assert_eq!(stop["happening"], "beside");
    assert_eq!(stop["head"], "when I find a bug beside the job:");
    assert_eq!(stop["after"], 4);
    assert_eq!(r["whatifs"], json!([]));
    assert_eq!(r["standard"], Value::Null);
    // Kept: it's handled by the flow, and the run goes on to its end, with
    // what Sam said, and what Sam said to Standard's.
    let kept = format!(
        "{FEE}read invoice.rs\n\nwhen I find a bug beside the job:\n    think: not what was asked. Leave it.\n\nsay: Done."
    );
    let r = b.run("a-late-fee", &kept, &[], None).await;
    assert_eq!(r["run"]["stop"], Value::Null);
    assert_eq!(r["run"]["done"], true);
    assert_eq!(r["run"]["handled"]["beside"], json!({ "flow": 6 }));
    assert!(
        r["run"]["ending"]["line"]
            .as_str()
            .unwrap()
            .starts_with("Done?")
    );
    assert_eq!(r["standard"]["who"], "Sam");
    assert_ne!(r["standard"]["line"], r["run"]["ending"]["line"]);
    assert_eq!(r["whatifs"].as_array().unwrap().len(), 3);
    // Run again without keeping it: left to Standard's way.
    let r = b.run("a-late-fee", &first, &["beside"], None).await;
    assert_eq!(r["run"]["handled"]["beside"], "standard");
    // A what-if, on its own.
    let r = b.run("a-late-fee", &kept, &[], Some("hang")).await;
    assert!(r["run"]["events"].is_array());
    let (status, said) = b
        .call(
            "POST",
            "/api/tasks/a-late-fee/run",
            Some(json!({ "flow": kept, "whatif": "rain" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(said["error"].as_str().unwrap().contains("no such what-if"));
}

#[tokio::test]
async fn the_tutorial_moves_on_a_lesson_at_a_time() {
    let b = Browser::signed_in().await;
    let t = b.ok("GET", "/api/tasks/your-first-flow", None).await;
    let start = t["start"].as_str().unwrap().to_string();
    // It opens on Standard's flow: run, it meets the failing test, and the
    // first lesson is done. Nothing in it parts from Standard's.
    let r = b.run("your-first-flow", &start, &[], None).await;
    assert_eq!(r["lessons"], 1);
    assert_eq!(r["parts"], json!([]));
    // An ask of their own, and a reason in the block, with what that run
    // showed: the next two, and kelve would learn from both.
    let three = start
        .replacen(
            "read receipt.rs\n",
            "read receipt.rs\nask Sam: what's wrong?\n",
            1,
        )
        .replacen(
            "when a test fails:\n",
            "when a test fails:\n    read it first   # it may be right\n",
            1,
        );
    let said = b
        .ok(
            "POST",
            "/api/tasks/your-first-flow/parts",
            Some(json!({ "flow": three, "met": ["red"], "ended": false })),
        )
        .await;
    assert_eq!(said["lessons"], 3);
    let when: Vec<&str> = said["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["when"].as_str().unwrap())
        .collect();
    assert_eq!(
        when,
        ["Before the first change to a file", "When a test fails"]
    );
    // Only what differs: the steps both blocks have aren't part of it.
    assert_eq!(
        said["parts"][1]["yours"],
        json!(["read it first   # it may be right"])
    );
    assert_eq!(said["parts"][1]["standard"], json!([]));
    assert_eq!(said["parts"][1]["lines"], json!([6, 7, 8, 9]));
    // Who is Dot? doesn't run.
    let (status, _) = b
        .call(
            "POST",
            "/api/tasks/who-is-dot/run",
            Some(json!({ "flow": "voice: dry" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn beside_standards_takes_the_flow_in_the_body() {
    let b = Browser::signed_in().await;
    let flow = format!("{FEE}read invoice.rs\nsay: Done.");
    let v = b
        .ok(
            "POST",
            "/api/tasks/a-late-fee/beside",
            Some(json!({ "flow": flow })),
        )
        .await;
    let rows = v["rows"].as_array().unwrap();
    assert!(
        rows.iter()
            .any(|r| r["mine"]["text"] == "read invoice.rs" && r["same"] == true)
    );
    assert_eq!(rows.last().unwrap()["mine"]["line"], 5);
    // A flow too long to read is turned away, in a sentence.
    let (status, said) = b
        .call(
            "POST",
            "/api/tasks/a-late-fee/run",
            Some(json!({ "flow": "x".repeat(70_000) })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(said["error"].as_str().unwrap().ends_with("try again."));
}

#[tokio::test]
async fn the_flow_is_kept_and_a_finished_run_marks_the_task_done() {
    let b = Browser::signed_in().await;
    let t = b.ok("GET", "/api/tasks/a-red-test", None).await;
    assert_eq!(t["flow"], Value::Null);
    // Kept as typed, and given back.
    let typed = "read export.rs";
    b.ok(
        "PUT",
        "/api/tasks/a-red-test/flow",
        Some(json!({ "flow": typed })),
    )
    .await;
    assert_eq!(
        b.ok("GET", "/api/tasks/a-red-test", None).await["flow"],
        typed
    );
    let done = |areas: &Value, id: &str| {
        areas
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|a| a["themes"].as_array().unwrap().clone())
            .flat_map(|th| th["tasks"].as_array().unwrap().clone())
            .find(|x| x["id"] == id)
            .unwrap()["done"]
            .clone()
    };
    assert_eq!(
        done(&b.ok("GET", "/api/areas", None).await, "a-late-fee"),
        false
    );
    // A run that reaches its end is kept, and the task is done.
    let kept = format!(
        "{FEE}read invoice.rs\n\nwhen I find a bug beside the job:\n    think: not what was asked. Leave it.\n\nsay: Done."
    );
    let r = b.run("a-late-fee", &kept, &[], None).await;
    assert_eq!(r["run"]["done"], true);
    assert_eq!(
        done(&b.ok("GET", "/api/areas", None).await, "a-late-fee"),
        true
    );
    assert_eq!(
        b.ok("GET", "/api/tasks/a-late-fee", None).await["flow"],
        kept
    );
}

#[tokio::test]
async fn the_agent_writes_one_alone_only_with_a_key() {
    let b = Browser::signed_in().await;
    let (status, said) = b
        .call("POST", "/api/tasks/a-discount-code/alone", None)
        .await;
    assert_eq!(status, StatusCode::PRECONDITION_REQUIRED);
    assert_eq!(said["needsKey"], true);
    // Only a task made for it.
    let (status, _) = b.call("POST", "/api/tasks/a-late-fee/alone", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
