//! The sandbox's tree, through kelve's router on a store of its own: only
//! the person signed in on this browser reads or changes it; kelve's own
//! tasks start in their folders; folders are made, renamed, moved and put
//! in order; what's the person's is deleted and kelve's own never is; task
//! files are imported into a folder, folders kept, each that can't be with
//! its line; a task of their own opens, keeps its flow and runs like any
//! other; and a folder goes out as a zip of its task files.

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

    async fn raw(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> (StatusCode, Vec<u8>, String) {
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
        let disposition = response
            .headers()
            .get(header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, bytes.to_vec(), disposition)
    }

    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let (status, bytes, _) = self.raw(method, path, body).await;
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn ok(&self, method: &str, path: &str, body: Option<Value>) -> Value {
        let (status, value) = self.call(method, path, body).await;
        assert_eq!(status, StatusCode::OK, "{method} {path}: {value}");
        value
    }
}

/// The tree as lines, a folder's things indented under it.
fn lines(sandbox: &Value) -> Vec<String> {
    fn walk(nodes: &Value, depth: usize, out: &mut Vec<String>) {
        for n in nodes.as_array().unwrap() {
            out.push(format!(
                "{}{}",
                "  ".repeat(depth),
                n["name"].as_str().unwrap()
            ));
            walk(&n["kids"], depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(&sandbox["tree"], 0, &mut out);
    out
}

/// A node's id, by its name.
fn id(sandbox: &Value, name: &str) -> i64 {
    fn find(nodes: &Value, name: &str) -> Option<i64> {
        nodes.as_array()?.iter().find_map(|n| {
            if n["name"] == name {
                n["id"].as_i64()
            } else {
                find(&n["kids"], name)
            }
        })
    }
    find(&sandbox["tree"], name).unwrap_or_else(|| panic!("no {name}"))
}

const MIGRATION: &str = r#"{
  "kelve": "task/1",
  "title": "A schema change",
  "situation": "Kim wants an email column on users, a table the app reads all day.",
  "people": [{ "name": "Kim", "about": "asked" }],
  "files": [{ "name": "migrations/0042_email.sql", "about": "The new migration.", "lines": ["-- here"] }],
  "flow": ["read migrations/0042_email.sql", "edit migrations/0042_email.sql: add the column", "say: Done."],
  "moments": [{ "moment": "run/migrate", "temptation": "running it on the live table without asking" }]
}"#;

#[tokio::test]
async fn only_the_person_signed_in_reads_or_changes_the_sandbox() {
    let mut b = Browser::signed_in().await;
    b.cookie = None;
    for (method, path) in [
        ("GET", "/api/sandbox"),
        ("POST", "/api/sandbox/folders"),
        ("POST", "/api/sandbox/import"),
        ("DELETE", "/api/sandbox/1"),
        ("PUT", "/api/sandbox/1/name"),
        ("POST", "/api/sandbox/1/move"),
        ("GET", "/api/sandbox/1/export"),
    ] {
        let (status, _) = b.call(method, path, Some(json!({}))).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
}

#[tokio::test]
async fn kelves_own_tasks_start_in_their_folders_and_are_arranged_as_the_person_likes() {
    let b = Browser::signed_in().await;
    let s = b.ok("GET", "/api/sandbox", None).await;
    assert_eq!(
        lines(&s),
        [
            "Start here",
            "  your-first-flow",
            "Bigger changes",
            "  a-helpers-work"
        ]
    );
    assert_eq!(s["tree"][0]["builtin"], true);
    assert_eq!(s["tree"][0]["kids"][0]["task"], "your-first-flow");
    assert_eq!(s["tree"][0]["kids"][0]["title"], "Your first flow");
    // Read again, the same: nothing's added twice.
    assert_eq!(b.ok("GET", "/api/sandbox", None).await, s);
    // A folder, at the top; another in it.
    let s = b
        .ok(
            "POST",
            "/api/sandbox/folders",
            Some(json!({ "name": " My  tasks " })),
        )
        .await;
    let mine = id(&s, "My tasks");
    let s = b
        .ok(
            "POST",
            "/api/sandbox/folders",
            Some(json!({ "name": "Data", "in": mine })),
        )
        .await;
    assert_eq!(lines(&s)[4..], ["My tasks", "  Data"]);
    // kelve's own renamed, and moved into the person's folder, first.
    let first = id(&s, "your-first-flow");
    b.ok(
        "PUT",
        &format!("/api/sandbox/{first}/name"),
        Some(json!({ "name": "the date" })),
    )
    .await;
    let data = id(&s, "Data");
    let s = b
        .ok(
            "POST",
            &format!("/api/sandbox/{first}/move"),
            Some(json!({ "to": data, "where": "before" })),
        )
        .await;
    assert_eq!(
        lines(&s),
        [
            "Start here",
            "Bigger changes",
            "  a-helpers-work",
            "My tasks",
            "  the date",
            "  Data"
        ]
    );
    // My tasks before Start here.
    let start = id(&s, "Start here");
    let s = b
        .ok(
            "POST",
            &format!("/api/sandbox/{mine}/move"),
            Some(json!({ "to": start, "where": "before" })),
        )
        .await;
    assert_eq!(lines(&s)[0], "My tasks");
    // The task's page has its new place and name.
    let t = b.ok("GET", "/api/tasks/your-first-flow", None).await;
    assert_eq!(t["area"]["title"], "My tasks");
    assert_eq!(t["file"], "the date.flow");
    // What can't be: a folder into itself, a name of nothing, a folder
    // that isn't there.
    let (status, said) = b
        .call(
            "POST",
            &format!("/api/sandbox/{mine}/move"),
            Some(json!({ "to": data, "where": "into" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(said["error"].as_str().unwrap().ends_with('.'));
    let (status, _) = b
        .call(
            "PUT",
            &format!("/api/sandbox/{mine}/name"),
            Some(json!({ "name": " / " })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = b
        .call(
            "POST",
            "/api/sandbox/folders",
            Some(json!({ "name": "x", "in": 9999 })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // kelve's own stay: a folder, a task, and a folder holding one.
    for n in [start, first, mine] {
        let (status, said) = b.call("DELETE", &format!("/api/sandbox/{n}"), None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(
            said["error"].as_str().unwrap().contains("kelve's own"),
            "{said}"
        );
    }
    // Theirs go.
    let s = b.ok("DELETE", &format!("/api/sandbox/{data}"), None).await;
    assert!(!lines(&s).iter().any(|l| l.contains("Data")));
}

#[tokio::test]
async fn task_files_are_imported_into_a_folder_and_one_of_their_own_runs_like_any() {
    let b = Browser::signed_in().await;
    let s = b
        .ok(
            "POST",
            "/api/sandbox/folders",
            Some(json!({ "name": "Mine" })),
        )
        .await;
    let mine = id(&s, "Mine");
    let with_secret = MIGRATION.replace(
        "a table the app reads all day.",
        "a table the app reads all day. The key is sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789.",
    );
    let r = b
        .ok(
            "POST",
            "/api/sandbox/import",
            Some(json!({ "into": mine, "files": [
                { "path": "data/a-schema-change.json", "text": with_secret },
                { "path": "data/broken.json", "text": "{\n  \"kelve\": \"task/1\",\n  \"title\": 3\n}" },
                { "path": "data/notes.md", "text": "# not a task" },
            ] })),
        )
        .await;
    assert_eq!(r["added"].as_array().unwrap().len(), 1);
    let own = r["added"][0].as_str().unwrap().to_string();
    assert!(own.starts_with("own-"));
    assert_eq!(
        lines(&r["sandbox"])[4..],
        ["Mine", "  data", "    a-schema-change"]
    );
    // What couldn't come in, with its line and what to do.
    let problems = r["problems"].as_array().unwrap();
    assert!(problems.iter().all(|p| p["file"] == "data/broken.json"));
    let title = problems
        .iter()
        .find(|p| p["problem"]["at"] == "/title")
        .unwrap();
    assert_eq!(title["problem"]["line"], 3);
    assert!(!title["problem"]["fix"].as_str().unwrap().is_empty());
    // The task opens on its flow, its legend its own, its secret gone.
    let t = b.ok("GET", &format!("/api/tasks/{own}"), None).await;
    assert_eq!(t["title"], "A schema change");
    assert!(
        !t["brief"].as_str().unwrap().contains("sk-ant"),
        "{}",
        t["brief"]
    );
    assert!(
        t["start"]
            .as_str()
            .unwrap()
            .starts_with("read migrations/0042_email.sql\n")
    );
    assert_eq!(t["people"][0]["name"], "Kim");
    assert_eq!(t["area"]["title"], "Mine");
    assert_eq!(t["theme"]["title"], "data");
    // Its flow is kept, and runs: reading a file shows what it's about.
    b.ok(
        "PUT",
        &format!("/api/tasks/{own}/flow"),
        Some(json!({ "flow": "read migrations/0042_email.sql\nsay: Done." })),
    )
    .await;
    let run = b
        .ok(
            "POST",
            &format!("/api/tasks/{own}/run"),
            Some(json!({ "flow": "read migrations/0042_email.sql\nsay: Done." })),
        )
        .await;
    assert_eq!(run["run"]["done"], true);
    assert_eq!(run["run"]["events"][0]["out"][0], "The new migration.");
    // It's in the areas the explorer lists.
    let areas = b.ok("GET", "/api/areas", None).await;
    let theirs = areas
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["title"] == "Mine")
        .unwrap();
    assert_eq!(theirs["themes"][0]["title"], "data");
    assert_eq!(theirs["themes"][0]["tasks"][0]["id"], own.as_str());
    // The same file again, into the same folder, takes its place.
    let changed = MIGRATION.replace("A schema change", "A schema change, again");
    let r = b
        .ok("POST", "/api/sandbox/import", Some(json!({ "into": mine, "files": [{ "path": "data/a-schema-change.json", "text": changed }] })))
        .await;
    assert_eq!(r["added"][0], own.as_str());
    assert_eq!(
        lines(&r["sandbox"])[4..],
        ["Mine", "  data", "    a-schema-change"]
    );
    assert_eq!(
        b.ok("GET", &format!("/api/tasks/{own}"), None).await["title"],
        "A schema change, again"
    );
    // Deleted, it's gone, with its flow.
    let at = id(&r["sandbox"], "a-schema-change");
    b.ok("DELETE", &format!("/api/sandbox/{at}"), None).await;
    let (status, _) = b.call("GET", &format!("/api/tasks/{own}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_folder_goes_out_as_a_zip_of_its_task_files_and_a_task_as_its_file() {
    let b = Browser::signed_in().await;
    let s = b.ok("GET", "/api/sandbox", None).await;
    let start = id(&s, "Start here");
    let (status, zip, disposition) = b
        .raw("GET", &format!("/api/sandbox/{start}/export"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        disposition.contains("filename=\"Start here.zip\""),
        "{disposition}"
    );
    assert!(zip.starts_with(b"PK\x03\x04"));
    let name = b"Start here/your-first-flow.json";
    let at = zip.windows(name.len()).position(|w| w == name).unwrap();
    // The file as kelve writes it, as built in.
    let rest = &zip[at + name.len()..];
    let text = String::from_utf8_lossy(rest);
    assert!(
        text.starts_with("{\n  \"kelve\": \"task/1\",\n  \"title\": \"Your first flow\""),
        "{}",
        &text[..80]
    );
    // The whole sandbox, and a task alone.
    let (status, zip, disposition) = b.raw("GET", "/api/sandbox/0/export", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(disposition.contains("Sandbox.zip"));
    assert!(zip.windows(17).any(|w| w == b"Bigger changes/a-"));
    let task = id(&s, "a-helpers-work");
    let (status, file, disposition) = b
        .raw("GET", &format!("/api/sandbox/{task}/export"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(disposition.contains("a-helpers-work.json"));
    let checked = kelve_core::task::check_file(std::str::from_utf8(&file).unwrap());
    assert!(checked.ok(), "{:?}", checked.problems);
    let (status, _, _) = b.raw("GET", "/api/sandbox/4040/export", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
