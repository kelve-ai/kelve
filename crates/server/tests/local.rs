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
    let (status, _, _) = k
        .call(
            "POST",
            "/api/agent/hello",
            Some(json!({ "agent": "codex", "model": "gpt-6" })),
            true,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        k.json("GET", "/api/me", None).await["agent"]["name"],
        "codex"
    );
    let (status, _, _) = k.call("DELETE", "/api/everything", None, false).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(k.json("GET", "/api/me", None).await["agent"], json!(null));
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
    assert_eq!(none, json!({ "connected": [] }));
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
        json!({ "connected": [{ "agent": "claude", "name": "Claude Code" }] })
    );
    // Disconnected: kelve's hook comes out, and nothing else.
    let after = k
        .json(
            "POST",
            "/api/settings/agent",
            Some(json!({ "disconnect": "claude" })),
        )
        .await;
    assert_eq!(after, json!({ "connected": [] }));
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
