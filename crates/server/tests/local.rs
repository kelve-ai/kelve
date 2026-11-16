//! kelve's local service, end to end through its router, on a store of its
//! own: signing a browser in the way `kelve open` does, what the command
//! line's secret may and mayn't do, settings, the agents connected and the
//! stream.

#![allow(clippy::expect_used, clippy::unwrap_used)]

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
    let (status, _, _) = k.call("GET", "/api/settings/agent", None, false).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // The command line's secret can't read settings either.
    let (status, _, _) = k.call("GET", "/api/settings/agent", None, true).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    k.sign_in().await;
    let me = k.json("GET", "/api/me", None).await;
    assert_eq!(me["toured"], json!(false));
    k.app.stop();
}

#[tokio::test]
async fn answers_are_gzipped_for_a_browser_that_takes_them() {
    let mut k = Kelve::new().await;
    k.sign_in().await;
    let request = Request::builder()
        .uri("/api/settings/model")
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
    let (status, bytes, _) = k.call("GET", "/api/settings/model", None, false).await;
    assert_eq!(status, StatusCode::OK);
    let settings: Value = serde_json::from_slice(&bytes).expect("JSON");
    assert!(settings.is_object());
}

#[tokio::test]
async fn deleting_everything_empties_the_store_and_keeps_the_browser_in() {
    let mut k = Kelve::new().await;
    k.sign_in().await;
    let (status, _, _) = k.call("POST", "/api/toured", None, false).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(k.json("GET", "/api/me", None).await["toured"], json!(true));
    let (status, _, _) = k.call("DELETE", "/api/everything", None, false).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    // Still signed in on this browser, with nothing kept: the tour again.
    assert_eq!(k.json("GET", "/api/me", None).await["toured"], json!(false));
    k.app.stop();
}

#[tokio::test]
async fn the_agents_connected_are_listed_and_one_disconnected_keeps_the_rest_of_its_settings() {
    let mut k = Kelve::new().await;
    k.sign_in().await;
    let file = k.app.config.claude_dir.join("settings.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"{ "model": "opus" }"#).unwrap();
    let none = k.json("GET", "/api/settings/agent", None).await;
    assert_eq!(none, json!({ "connected": [], "startAgent": false }));
    kelve_server::hooks::connect(
        kelve_core::agents::Agent::Claude,
        &kelve_server::hooks::Places::of(&k.app.config),
        std::path::Path::new("/opt/kelve"),
    )
    .unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("kelve moment")
            && text.contains("PostToolUseFailure")
            && text.contains("opus")
    );
    let one = k.json("GET", "/api/settings/agent", None).await;
    assert_eq!(
        one,
        json!({ "connected": [{ "agent": "claude", "name": "Claude Code", "on": true, "works": "works best" }], "startAgent": false })
    );
    // Disconnected: kelve's hook comes out, and nothing else.
    let after = k
        .json(
            "POST",
            "/api/settings/agent",
            Some(json!({ "disconnect": "claude" })),
        )
        .await;
    assert_eq!(after, json!({ "connected": [], "startAgent": false }));
    let left: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(left, json!({ "model": "opus" }));
    // Never the agent's to change.
    let agent = Kelve {
        cookie: None,
        app: k.app.clone(),
        router: k.router.clone(),
        links: k.links.clone(),
    };
    let (status, _, _) = agent
        .call(
            "POST",
            "/api/settings/agent",
            Some(json!({ "disconnect": "claude" })),
            true,
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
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

/// The stream, opened as a tab opens it.
async fn open_stream(k: &Kelve) -> Body {
    let request = Request::builder()
        .uri("/api/stream")
        .header(header::HOST, "localhost:4600")
        .header("sec-fetch-site", "same-origin")
        .header(header::COOKIE, k.cookie.clone().unwrap())
        .body(Body::empty())
        .unwrap();
    let response = k.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let mut body = response.into_body();
    // Its first event: it's open.
    body.frame().await.unwrap().unwrap();
    body
}

#[tokio::test]
async fn kelve_stops_once_no_tab_has_been_open_for_a_while_and_not_before() {
    let mut k = Kelve::new().await;
    k.sign_in().await;
    let idle = std::time::Duration::from_millis(400);
    kelve_server::stop_when_idle(&k.app, idle);
    // A tab open holds it up, however long.
    let tab = open_stream(&k).await;
    assert_eq!(k.app.idle_for(), None, "a tab is open");
    tokio::time::sleep(idle * 3).await;
    assert!(!k.app.is_stopping(), "a tab is open, so it keeps running");
    // Closed, kelve waits, then stops.
    drop(tab);
    tokio::time::sleep(idle / 2).await;
    assert!(!k.app.is_stopping(), "not yet");
    // A tab out of sight says it's there, which counts as one.
    let (status, _, _) = k.call("GET", "/api/here", None, false).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    tokio::time::sleep(idle * 3 / 4).await;
    assert!(!k.app.is_stopping(), "a tab out of sight said it's there");
    tokio::time::sleep(idle * 2).await;
    assert!(k.app.is_stopping(), "no tab for a while: it stopped");
}

#[tokio::test]
async fn while_a_tab_is_open_what_the_hook_keeps_reaches_the_page() {
    let mut k = Kelve::new().await;
    k.sign_in().await;
    kelve_server::sessions::watch(&k.app);
    let _tab = open_stream(&k).await;
    let mut heard = k.app.events.subscribe();
    // It sees where the log is first.
    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    // kelve's hook keeps an event on a connection of its own, as `kelve
    // moment` does, with no server.
    let hook = kelve_store::open_for_agent(&k.app.config.store)
        .await
        .unwrap();
    let mut conn = hook.acquire().await.unwrap();
    let event = kelve_store::session_log::NewEvent {
        kind: "prompt",
        ..Default::default()
    };
    kelve_store::session_log::log(&mut conn, "s1", "claude", &event)
        .await
        .unwrap();
    let told = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            if heard.recv().await.unwrap() == kelve_core::views::ServerEvent::Log {
                return;
            }
        }
    })
    .await;
    assert!(told.is_ok(), "the page heard the log changed");
    k.app.stop();
}

#[tokio::test]
async fn the_tour_is_kept_as_seen_and_arriving_is_shown_until_then() {
    let mut k = Kelve::new().await;
    k.sign_in().await;
    assert_eq!(k.json("GET", "/api/me", None).await["toured"], json!(false));
    k.json("POST", "/api/toured", None).await;
    assert_eq!(k.json("GET", "/api/me", None).await["toured"], json!(true));
    // Only the person, in their browser.
    k.cookie = None;
    let (status, _, _) = k.call("POST", "/api/toured", None, true).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    k.app.stop();
}

#[tokio::test]
async fn signing_in_continues_in_the_browser_and_is_done_after_a_moment() {
    let mut k = Kelve::new().await;
    k.sign_in().await;
    let me = k.json("GET", "/api/me", None).await;
    assert_eq!(
        me["account"],
        json!({ "signedIn": false, "opening": false })
    );
    let account = k.json("POST", "/api/account/sign-in", None).await;
    assert_eq!(account, json!({ "signedIn": false, "opening": true }));
    // Asked again meanwhile, it's the same sign-in.
    let again = k.json("POST", "/api/account/sign-in", None).await;
    assert_eq!(again, json!({ "signedIn": false, "opening": true }));
    tokio::time::sleep(std::time::Duration::from_millis(2600)).await;
    let me = k.json("GET", "/api/me", None).await;
    assert_eq!(me["account"], json!({ "signedIn": true, "opening": false }));
    let out = k.json("POST", "/api/account/sign-out", None).await;
    assert_eq!(out, json!({ "signedIn": false, "opening": false }));
    // The command line's secret can't sign anyone in.
    k.cookie = None;
    let (status, _, _) = k.call("POST", "/api/account/sign-in", None, true).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    k.app.stop();
}

/// Where a sign-in link `kelve` asks for, to `to`, opens kelve.
async fn signed_in_at(k: &Kelve, to: Value) -> String {
    let (status, _, _) = k.call("POST", "/api/signin-link", Some(to), true).await;
    assert_eq!(status, StatusCode::OK);
    let link = k.links.lock().unwrap().last().cloned().unwrap();
    let path = link.trim_start_matches("http://localhost:4600").to_string();
    let request = Request::builder()
        .uri(&path)
        .header(header::HOST, "localhost:4600")
        .body(Body::empty())
        .unwrap();
    let response = k.router.clone().oneshot(request).await.unwrap();
    assert!(response.status().is_redirection());
    response.headers()[header::LOCATION]
        .to_str()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn a_link_for_the_log_opens_its_newest_session() {
    let mut k = Kelve::new().await;
    assert_eq!(signed_in_at(&k, json!({ "to": "home" })).await, "/");
    assert_eq!(signed_in_at(&k, json!({ "to": "log" })).await, "/#/log");
    {
        let mut conn = k.app.db.acquire().await.unwrap();
        let event = kelve_store::session_log::NewEvent {
            kind: "prompt",
            ..Default::default()
        };
        kelve_store::session_log::log_at(&mut conn, "older one", "claude", &event, 1_000)
            .await
            .unwrap();
        kelve_store::session_log::log_at(&mut conn, "newest/one", "codex", &event, 2_000)
            .await
            .unwrap();
    }
    assert_eq!(
        signed_in_at(&k, json!({ "to": "log" })).await,
        "/#/log/newest%2Fone"
    );
    // Anywhere else isn't a place kelve opens.
    let (status, _, _) = k
        .call(
            "POST",
            "/api/signin-link",
            Some(json!({ "to": "/etc" })),
            true,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    k.sign_in().await;
    k.app.stop();
}
