//! kelve's local service, end to end through its router, on a store of its
//! own: signing a browser in the way `kelve open` does, work handed over
//! landing a browser on it, what the command line's secret may and mayn't
//! do, settings, kelve's hook, the stream, and the weekly counts.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::Path;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use kelve_server::config::test_config;
use kelve_server::state::{App, Shared};
use serde_json::{Value, json};
use tower::ServiceExt;

struct Kelve {
    app: Shared,
    router: Router,
    cookie: Option<String>,
    /// The sign-in links kelve gave its person.
    links: Arc<Mutex<Vec<String>>>,
}

impl Kelve {
    async fn new() -> Kelve {
        Kelve::with(test_config()).await
    }

    async fn with(config: kelve_server::config::Config) -> Kelve {
        let pool = kelve_store::open(&config.store).await.expect("a store");
        kelve_store::migrate(&pool).await.expect("migrated");
        let app = App::new(config, pool).await.expect("kelve");
        let links: Arc<Mutex<Vec<String>>> = Arc::default();
        let keep = links.clone();
        app.set_hand_off(Arc::new(move |link: &str| {
            keep.lock().expect("links").push(link.to_string());
            false
        }));
        let router = kelve_server::router(app.clone());
        Kelve {
            app,
            router,
            cookie: None,
            links,
        }
    }

    async fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        as_agent: bool,
    ) -> (StatusCode, Vec<u8>, Option<String>) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, "localhost:4600")
            .header("sec-fetch-site", "same-origin");
        if as_agent {
            request = request.header(header::AUTHORIZATION, format!("Bearer {}", self.app.secret));
        }
        if let Some(cookie) = &self.cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let request = match body {
            Some(b) => request
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(b.to_string())),
            None => request.body(Body::empty()),
        }
        .expect("a request");
        let response = self
            .router
            .clone()
            .oneshot(request)
            .await
            .expect("a response");
        let status = response.status();
        let cookie = response
            .headers()
            .get(header::SET_COOKIE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .map(str::to_string);
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("a body")
            .to_bytes()
            .to_vec();
        (status, bytes, cookie)
    }

    async fn json(&self, method: &str, path: &str, body: Option<Value>) -> Value {
        let (status, bytes, _) = self.call(method, path, body, false).await;
        assert!(
            status.is_success(),
            "{method} {path}: {status} {}",
            String::from_utf8_lossy(&bytes)
        );
        if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).expect("JSON")
        }
    }

    /// Signs in, as `kelve open` does: kelve gives the link to the person,
    /// here the test, and only says whether a browser opened.
    async fn sign_in(&mut self) {
        let (status, bytes, _) = self.call("POST", "/api/signin-link", None, true).await;
        assert_eq!(status, StatusCode::OK);
        let said: Value = serde_json::from_slice(&bytes).expect("JSON");
        assert_eq!(
            said,
            json!({ "opened": false }),
            "the link never comes back"
        );
        let link = self
            .links
            .lock()
            .expect("links")
            .last()
            .cloned()
            .expect("a link");
        let path = link.trim_start_matches("http://localhost:4600").to_string();
        let (status, _, cookie) = self.call("GET", &path, None, false).await;
        assert!(status.is_redirection(), "signing in redirects: {status}");
        self.cookie = Some(cookie.expect("a session cookie"));
        // A link works once.
        let (status, _, _) = self.call("GET", &path, None, false).await;
        assert!(!status.is_success() || status.is_redirection());
    }
}

#[tokio::test]
async fn a_browser_signs_in_once_and_the_secret_only_asks_for_links() {
    let mut k = Kelve::new().await;
    // Nobody signed in reads nothing.
    let (status, _, _) = k.call("GET", "/api/settings", None, false).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // The command line's secret can't read settings either.
    let (status, _, _) = k.call("GET", "/api/settings", None, true).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    k.sign_in().await;
    let me = k.json("GET", "/api/me", None).await;
    assert_eq!(me["agent"], json!(null));
    assert_eq!(me["agents"], json!([]));
    assert!(me["found"].is_array(), "the agents installed here");
    k.app.stop();
}

#[tokio::test]
async fn answers_are_gzipped_for_a_browser_that_takes_them() {
    let mut k = Kelve::new().await;
    k.sign_in().await;
    let request = Request::builder()
        .uri("/api/settings")
        .header(header::HOST, "localhost:4600")
        .header("sec-fetch-site", "same-origin")
        .header(header::ACCEPT_ENCODING, "gzip")
        .header(header::COOKIE, k.cookie.clone().unwrap())
        .body(Body::empty())
        .unwrap();
    let response = k.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get(header::CONTENT_ENCODING)
            .and_then(|v| v.to_str().ok()),
        Some("gzip")
    );
    // The same answer, plain, for one that doesn't.
    let (status, bytes, _) = k.call("GET", "/api/settings", None, false).await;
    assert_eq!(status, StatusCode::OK);
    let settings: Value = serde_json::from_slice(&bytes).expect("JSON");
    assert!(settings.is_object());
}

#[tokio::test]
async fn settings_change_and_deleting_everything_puts_them_back() {
    let mut k = Kelve::new().await;
    k.sign_in().await;
    let settings = k.json("GET", "/api/settings", None).await;
    assert_eq!(
        settings,
        json!({ "shareCounts": false, "countsOff": null, "agent": "claudeCode", "codeSize": "medium", "textSize": "medium", "highlighting": "full", "hints": [], "hook": false, "hooksElsewhere": [] })
    );
    let changed = k
        .json(
            "POST",
            "/api/settings",
            Some(json!({ "codeSize": "large" })),
        )
        .await;
    assert_eq!(
        changed,
        json!({ "shareCounts": false, "countsOff": null, "agent": "claudeCode", "codeSize": "large", "textSize": "medium", "highlighting": "full", "hints": [], "hook": false, "hooksElsewhere": [] })
    );
    // Deleting everything puts the settings back, and keeps the browser in.
    let (status, _, _) = k.call("DELETE", "/api/everything", None, false).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let settings = k.json("GET", "/api/settings", None).await;
    assert_eq!(settings["codeSize"], "medium");
    k.app.stop();
}

#[tokio::test]
async fn the_weekly_count_goes_only_when_shared_and_only_once() {
    use kelve_graph_api::stand_in::StandIn;

    let graph = StandIn::start().await.unwrap();
    let mut config = test_config();
    config.endpoints.graph = graph.url.clone();
    let mut k = Kelve::with(config).await;
    k.sign_in().await;
    let week = kelve_server::counts::monday(k.app.config.today()) - chrono::Duration::days(7);
    let tuesday = (week + chrono::Duration::days(1)).to_string();
    {
        let mut conn = k.app.db.acquire().await.unwrap();
        for what in ["opened.change", "opened.change", "jobs.done"] {
            kelve_store::counts::add(&mut conn, &tuesday, what)
                .await
                .unwrap();
        }
        // What only the shared graph counted isn't sent.
        kelve_store::counts::add(&mut conn, &tuesday, "links.followed")
            .await
            .unwrap();
    }

    assert_eq!(kelve_server::counts::send_due(&k.app).await.unwrap(), None);
    assert!(
        graph.counts().is_empty(),
        "nothing goes until the person says"
    );

    k.json(
        "POST",
        "/api/settings",
        Some(json!({ "shareCounts": true })),
    )
    .await;
    let sent = kelve_server::counts::send_due(&k.app).await.unwrap();
    assert_eq!(sent, Some(week.to_string()));
    let got = graph.counts();
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].days, got[0].deep_days), (1, 0));
    assert_eq!(got[0].counts["opened.change"], 2);
    assert_eq!(got[0].counts["jobs.done"], 1);
    assert!(!got[0].counts.contains_key("links.followed"));
    assert_eq!(
        got[0].by_day[&tuesday]["opened.change"], 2,
        "a day at a time too"
    );
    assert_eq!(got[0].by_day.len(), 1, "only days with use");
    assert!(got[0].agent.starts_with("kelve/"));
    assert!(!got[0].version.is_empty());
    let install = got[0].install.clone();
    assert_eq!(install.len(), 32, "the install's random ID, made on yes");
    let settings = k.json("GET", "/api/settings", None).await;
    assert!(
        !settings.to_string().contains(&install),
        "never shown beside anything else"
    );

    assert_eq!(
        kelve_server::counts::send_due(&k.app).await.unwrap(),
        None,
        "a week goes once"
    );
    assert_eq!(graph.counts().len(), 1);
    let shown = k.json("GET", "/api/counts", None).await;
    assert_eq!(shown["sent"][0]["week"], week.to_string());
    let as_sent: kelve_graph_api::Counts =
        serde_json::from_str(shown["sent"][0]["report"].as_str().unwrap()).unwrap();
    assert_eq!(as_sent, got[0], "exactly what went");

    // Stopping deletes the ID; saying yes again makes a new one.
    k.json(
        "POST",
        "/api/settings",
        Some(json!({ "shareCounts": false })),
    )
    .await;
    assert_eq!(k.app.settings().install, None);
    k.json(
        "POST",
        "/api/settings",
        Some(json!({ "shareCounts": true })),
    )
    .await;
    assert!(
        k.app
            .settings()
            .install
            .as_deref()
            .is_some_and(|i| i != install)
    );
    k.app.stop();
}

#[tokio::test]
async fn do_not_track_keeps_counts_from_going_whatever_was_chosen() {
    use kelve_graph_api::stand_in::StandIn;

    let graph = StandIn::start().await.unwrap();
    let mut config = test_config();
    config.endpoints.graph = graph.url.clone();
    config.counts_off = Some("DO_NOT_TRACK".into());
    let mut k = Kelve::with(config).await;
    k.sign_in().await;
    let week = kelve_server::counts::monday(k.app.config.today()) - chrono::Duration::days(7);
    {
        let mut conn = k.app.db.acquire().await.unwrap();
        kelve_store::counts::add(&mut conn, &week.to_string(), "opened.change")
            .await
            .unwrap();
    }
    let settings = k
        .json(
            "POST",
            "/api/settings",
            Some(json!({ "shareCounts": true })),
        )
        .await;
    assert_eq!(settings["countsOff"], "DO_NOT_TRACK", "the line says so");
    assert_eq!(kelve_server::counts::send_due(&k.app).await.unwrap(), None);
    assert!(graph.counts().is_empty());
    k.app.stop();
}

fn folder(files: &[(&str, &str)]) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("kelve-local-{}", uuid::Uuid::now_v7().simple()));
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    std::fs::create_dir_all(&root).unwrap();
    std::fs::canonicalize(root).unwrap()
}

fn git(root: &Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .output()
        .expect("git runs");
    assert!(
        ok.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
}

#[tokio::test]
async fn work_with_a_debrief_lands_the_browser_on_it_and_work_without_opens_nothing() {
    let mut k = Kelve::new().await;
    let root = folder(&[("src/ledger.rs", "pub fn reserve() {}\n")]);
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "first"]);
    git(&root, &["checkout", "-q", "-b", "settle"]);
    std::fs::write(
        root.join("src/ledger.rs"),
        "pub fn reserve() {}\npub fn settle() {}\n",
    )
    .unwrap();
    // With nothing to teach, it's kept on home, and nothing opens.
    let quiet = json!({ "what": "worktree", "base": "main", "path": root.display().to_string(), "title": "Settle after reserving", "agent": "stand-in-agent" });
    let (status, bytes, _) = k.call("POST", "/api/agent/open", Some(quiet), true).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    let said: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(said["debrief"]["due"], false);
    assert_eq!(said["shown"], false);
    assert!(k.links.lock().unwrap().is_empty(), "no browser opened");
    // With a debrief to go through, the browser lands on it.
    let hand_over = json!({ "what": "worktree", "base": "main", "path": root.display().to_string(), "title": "Settle after reserving", "agent": "stand-in-agent", "debrief": true });
    let (status, bytes, _) = k
        .call("POST", "/api/agent/open", Some(hand_over), true)
        .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    let said: Value = serde_json::from_slice(&bytes).unwrap();
    let id = said["id"].as_i64().unwrap();
    assert_eq!(said["shown"], false, "no browser here, and no tab open");
    assert!(said.get("url").is_none(), "the link never comes back");
    let link = k.links.lock().unwrap().last().cloned().expect("a link");
    let path = link.trim_start_matches("http://localhost:4600").to_string();
    let (status, _, cookie) = k.call("GET", &path, None, false).await;
    assert!(status.is_redirection());
    k.cookie = Some(cookie.expect("a session cookie"));
    // The command line can't read what was handed over.
    let agent = Kelve {
        cookie: None,
        app: k.app.clone(),
        router: k.router.clone(),
        links: k.links.clone(),
    };
    let (status, _, _) = agent
        .call("GET", &format!("/api/opened/{id}"), None, true)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // The person reads where it is: its handover, for the web app to go to.
    let opened = k.json("GET", &format!("/api/opened/{id}"), None).await;
    assert_eq!(opened["title"], "Settle after reserving");
    assert!(opened["handover"].is_i64(), "{opened}");
    // Counted, as a number only.
    let shown = k.json("GET", "/api/counts", None).await;
    let text = shown["thisWeek"].as_str().unwrap();
    let week: Value = serde_json::from_str(text).unwrap();
    assert_eq!(week["counts"]["opened.change"], 2, "{text}");
    for private in ["ledger", "Settle", root.to_str().unwrap()] {
        assert!(!text.contains(private), "{private} never goes in a count");
    }
    std::fs::remove_dir_all(&root).unwrap();
    k.app.stop();
}

#[tokio::test]
async fn kelve_opens_no_folder_or_file_and_says_what_to_do_instead() {
    let k = Kelve::new().await;
    let root = folder(&[("notes/plan.md", "# Plan\n")]);
    for what in [
        json!({ "what": "folder", "path": root.display().to_string(), "agent": "stand-in-agent" }),
        json!({ "what": "file", "path": root.join("notes/plan.md").display().to_string(), "agent": "stand-in-agent" }),
        json!({ "what": "files", "paths": [root.join("notes/plan.md").display().to_string()], "agent": "stand-in-agent" }),
    ] {
        let (status, bytes, _) = k.call("POST", "/api/agent/open", Some(what), true).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let said = String::from_utf8_lossy(&bytes);
        assert!(said.contains("It doesn't open folders or files."), "{said}");
        assert!(said.contains("hand_over with the branch"), "{said}");
    }
    // Work outside a git repository: nothing to hand over.
    let (status, bytes, _) = k
        .call(
            "POST",
            "/api/agent/open",
            Some(json!({ "what": "worktree", "path": root.display().to_string(), "agent": "stand-in-agent" })),
            true,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        String::from_utf8_lossy(&bytes).contains("no work to hand over"),
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    // Nor does the person's command line open them: there's no way to.
    let (status, _, _) = k
        .call(
            "POST",
            "/api/open",
            Some(json!({ "path": root.display().to_string() })),
            true,
        )
        .await;
    assert!(!status.is_success());
    std::fs::remove_dir_all(&root).unwrap();
    k.app.stop();
}

#[tokio::test]
async fn the_hook_goes_into_claude_codes_settings_only_when_asked_and_comes_out_alone() {
    let mut k = Kelve::new().await;
    k.sign_in().await;
    let file = k.app.config.claude_dir.join("settings.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"{ "model": "opus" }"#).unwrap();
    let before = k.json("GET", "/api/settings", None).await;
    assert_eq!(before["hook"], false);
    let after = k
        .json("POST", "/api/settings", Some(json!({ "hook": true })))
        .await;
    assert_eq!(after["hook"], true);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("kelve moment")
            && text.contains("PostToolUseFailure")
            && text.contains("opus")
    );
    assert_eq!(after["hooksElsewhere"], json!([]));
    // Switched to another agent: its own hook, and Claude Code's said.
    let codex = k
        .json("POST", "/api/settings", Some(json!({ "agent": "codex" })))
        .await;
    assert_eq!(codex["hook"], false, "{codex}");
    assert_eq!(codex["hooksElsewhere"], json!(["Claude Code"]));
    k.json(
        "POST",
        "/api/settings",
        Some(json!({ "agent": "claudeCode" })),
    )
    .await;
    let after = k
        .json("POST", "/api/settings", Some(json!({ "hook": false })))
        .await;
    assert_eq!(after["hook"], false);
    let left: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(left, json!({ "model": "opus" }));
    k.app.stop();
}

#[tokio::test]
async fn the_stream_says_the_page_first_so_a_tab_on_another_build_reloads() {
    let mut k = Kelve::new().await;
    k.sign_in().await;
    let request = Request::builder()
        .uri("/api/stream")
        .header(header::HOST, "localhost:4600")
        .header("sec-fetch-site", "same-origin")
        .header(header::ACCEPT_ENCODING, "gzip, br")
        .header(header::COOKIE, k.cookie.clone().unwrap())
        .body(Body::empty())
        .unwrap();
    let response = k.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    // Never compressed, whatever the browser takes: each event goes as it's sent.
    assert!(
        response.headers().get(header::CONTENT_ENCODING).is_none(),
        "the stream isn't compressed"
    );
    let mut body = response.into_body();
    let frame = body.frame().await.unwrap().unwrap();
    let text = String::from_utf8(frame.into_data().unwrap().to_vec()).unwrap();
    let said: Value = serde_json::from_str(text.trim().trim_start_matches("data:").trim()).unwrap();
    // The page's build, which a tab on another one reloads for.
    assert_eq!(said["type"], "page", "{said}");
    assert_eq!(said["build"], kelve_server::web::build(), "{said}");
    k.app.stop();
}
