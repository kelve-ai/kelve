//! kelve's own model, on the person's key, against a stand-in for both
//! providers over HTTP (`KELVE_MODEL_URL`), never a real one: the key
//! sealed and never sent back, checked with a call that costs nothing, and
//! a busy provider tried again.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{Request, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use http_body_util::BodyExt;
use kelve_core::model::{ModelIn, ModelProvider};
use kelve_server::model;
use kelve_server::state::Shared;
use serde_json::{Value, json};
use tower::ServiceExt;

const ANTHROPIC_KEY: &str = "sk-ant-api03-StandInKeyAbcdefghijklmnop0123";

#[derive(Clone, Default)]
struct Model {
    /// The paths it was asked for, in order.
    calls: Arc<Mutex<Vec<String>>>,
    /// The statuses it answers with next, before it answers as it should.
    next: Arc<Mutex<VecDeque<u16>>>,
}

impl Model {
    fn say(&self, status: u16) {
        self.next.lock().unwrap().push_back(status);
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

/// Both providers' endpoints for a model, as the stand-in answers them.
async fn answer(State(m): State<Model>, uri: Uri) -> Response {
    let path = uri.path().to_string();
    m.calls.lock().unwrap().push(path.clone());
    if let Some(s) = m.next.lock().unwrap().pop_front() {
        return (
            StatusCode::from_u16(s).unwrap(),
            [("retry-after", "0")],
            axum::Json(
                json!({ "type": "error", "error": { "type": "busy", "message": "stand-in" } }),
            ),
        )
            .into_response();
    }
    match path.strip_prefix("/v1/models/") {
        Some(id) => axum::Json(json!({ "id": id, "type": "model" })).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn stand_in() -> (Model, String) {
    let model = Model::default();
    let router = Router::new().fallback(answer).with_state(model.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (model, url)
}

/// A kelve whose model is the stand-in, with no key yet.
async fn kelve() -> (Shared, Model) {
    let (model, url) = stand_in().await;
    let app = common::kelve_with(|c| c.endpoints.model = Some(url)).await;
    (app, model)
}

async fn with_key(app: &Shared, provider: ModelProvider, key: &str) {
    model::change(
        app,
        ModelIn {
            provider: Some(provider),
            key: Some(key.into()),
            ..ModelIn::default()
        },
    )
    .await
    .expect("kept");
}

#[tokio::test]
async fn a_busy_provider_is_tried_again_and_a_bad_key_says_what_to_do() {
    let (app, stand) = kelve().await;
    with_key(&app, ModelProvider::Anthropic, ANTHROPIC_KEY).await;
    stand.say(429);
    stand.say(529);
    let checked = model::check(&app).await.unwrap();
    assert!(checked.ok, "answered on the third try: {}", checked.said);
    assert_eq!(stand.calls().len(), 3);
    for s in [429, 503, 529] {
        stand.say(s);
    }
    let checked = model::check(&app).await.unwrap();
    assert!(
        !checked.ok && checked.said.contains("busy"),
        "{}",
        checked.said
    );
    stand.say(401);
    let checked = model::check(&app).await.unwrap();
    assert_eq!(
        checked.said,
        "Anthropic turned the key away. Check it, or paste a new one, in Settings."
    );
}

#[tokio::test]
async fn the_key_is_sealed_never_sent_back_and_checked_with_a_call_that_costs_nothing() {
    let (app, stand) = kelve().await;
    // Not a key at all, or one for the other provider, is turned away.
    for bad in [
        "sk-ant-api03 with spaces in it",
        "sk-proj-StandInKeyAbcdefghijklmnop0123",
    ] {
        let refused = model::change(
            &app,
            ModelIn {
                key: Some(bad.into()),
                ..ModelIn::default()
            },
        )
        .await;
        assert!(refused.is_err(), "{bad}");
    }
    let checked = model::check(&app).await.expect("checked");
    assert!(!checked.ok);
    with_key(&app, ModelProvider::Anthropic, ANTHROPIC_KEY).await;
    let view = model::view(&app).await.expect("view");
    assert_eq!(view.key.as_deref(), Some("sk-ant-api03-••••••••"));
    assert!(!serde_json::to_string(&view).unwrap().contains("StandInKey"));
    // Sealed in the store: the key's bytes are nowhere in it.
    let mut conn = app.db.acquire().await.unwrap();
    let sealed: Vec<u8> =
        sqlx::query_scalar("select value from secrets where name = 'keys.model.anthropic'")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
    drop(conn);
    assert!(!sealed.windows(10).any(|w| w == &b"StandInKey"[..]));

    let checked = model::check(&app).await.expect("checked");
    assert!(checked.ok, "{}", checked.said);
    assert_eq!(
        checked.said,
        "It works: Anthropic answered, and Opus 5.5 is yours to use."
    );
    let call = stand.calls().pop().unwrap();
    assert_eq!(call, "/v1/models/claude-opus-5-5");

    // Another model, then another provider: its own default, and no key yet.
    model::change(
        &app,
        ModelIn {
            model: Some("claude-haiku-5-5".into()),
            ..ModelIn::default()
        },
    )
    .await
    .expect("chosen");
    assert_eq!(model::view(&app).await.unwrap().model, "claude-haiku-5-5");
    assert!(
        model::change(
            &app,
            ModelIn {
                model: Some("gpt-6-astra".into()),
                ..ModelIn::default()
            }
        )
        .await
        .is_err()
    );
    let openai = model::change(
        &app,
        ModelIn {
            provider: Some(ModelProvider::OpenAi),
            ..ModelIn::default()
        },
    )
    .await
    .expect("chosen");
    assert_eq!(
        (openai.model.as_str(), openai.key.is_none()),
        ("gpt-6-astra", true)
    );
    model::change(
        &app,
        ModelIn {
            provider: Some(ModelProvider::Anthropic),
            ..ModelIn::default()
        },
    )
    .await
    .expect("back");
    // Removed, it's gone.
    let gone = model::change(
        &app,
        ModelIn {
            key: Some(String::new()),
            ..ModelIn::default()
        },
    )
    .await
    .expect("removed");
    assert!(gone.key.is_none());
}

/// Signs a browser in, as `kelve open` does, and says its cookie.
async fn signed_in(app: &Shared) -> (Router, String) {
    let links: Arc<Mutex<Vec<String>>> = Arc::default();
    let keep = links.clone();
    app.set_hand_off(Arc::new(move |link: &str| {
        keep.lock().unwrap().push(link.to_string());
        false
    }));
    let router = kelve_server::router(app.clone());
    let (status, _, _) = call(
        &router,
        "POST",
        "/api/signin-link",
        None,
        Some(&format!("Bearer {}", app.secret)),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let link = links.lock().unwrap().last().cloned().unwrap();
    let path = link.trim_start_matches("http://localhost:4600").to_string();
    let (_, _, cookie) = call(&router, "GET", &path, None, None, None).await;
    (router, cookie.expect("a session cookie"))
}

async fn call(
    router: &Router,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    auth: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, String, Option<String>) {
    let mut r = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "localhost:4600")
        .header("sec-fetch-site", "same-origin");
    if let Some(c) = cookie {
        r = r.header(header::COOKIE, c);
    }
    if let Some(a) = auth {
        r = r.header(header::AUTHORIZATION, a);
    }
    let r = match body {
        Some(b) => r
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string())),
        None => r.body(Body::empty()),
    }
    .unwrap();
    let res = router.clone().oneshot(r).await.unwrap();
    let status = res.status();
    let cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(str::to_string);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned(), cookie)
}

#[tokio::test]
async fn only_the_person_reaches_the_model_settings_and_the_key_never_comes_back() {
    let (app, _stand) = kelve().await;
    let (router, cookie) = signed_in(&app).await;
    let agent = format!("Bearer {}", app.secret);
    for (method, path) in [
        ("GET", "/api/settings/model"),
        ("POST", "/api/settings/model"),
        ("POST", "/api/settings/model/check"),
    ] {
        let (status, _, _) = call(&router, method, path, None, Some(&agent), Some(json!({}))).await;
        assert!(
            status.is_client_error(),
            "the command line can't: {method} {path} {status}"
        );
        let (status, _, _) = call(&router, method, path, None, None, Some(json!({}))).await;
        assert!(
            status.is_client_error(),
            "no one signed out can: {method} {path}"
        );
    }
    let (status, body, _) = call(
        &router,
        "POST",
        "/api/settings/model",
        Some(&cookie),
        None,
        Some(json!({ "key": ANTHROPIC_KEY })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(!body.contains("StandInKey"), "{body}");
    let (_, body, _) = call(
        &router,
        "GET",
        "/api/settings/model",
        Some(&cookie),
        None,
        None,
    )
    .await;
    let view: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(view["key"], "sk-ant-api03-••••••••");
    let (_, body, _) = call(
        &router,
        "POST",
        "/api/settings/model/check",
        Some(&cookie),
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["ok"],
        true,
        "{body}"
    );
    let (_, body, _) = call(
        &router,
        "POST",
        "/api/settings/model",
        Some(&cookie),
        None,
        Some(json!({ "key": "nonsense" })),
    )
    .await;
    assert!(body.contains("doesn’t look like an API key"), "{body}");
}
