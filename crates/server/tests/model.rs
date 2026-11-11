//! kelve's own model, on the person's key, against a stand-in for both
//! providers over HTTP (`KELVE_MODEL_URL`), never a real one: the requests
//! each provider is sent and how their answers are read, an answer that
//! doesn't fit asked for again, the key sealed and never sent back, the
//! daily limit, and the worker that does kelve's own jobs.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{HeaderMap, Method, Request, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use http_body_util::BodyExt;
use kelve_core::instructions::EXPLAIN;
use kelve_core::model::{ModelIn, ModelProvider};
use kelve_server::agent::{self, Ask, HandedIn, Priority, Resume};
use kelve_server::model::{self, Check, Error, Job, Shape};
use kelve_server::state::Shared;
use serde_json::{Value, json};
use tower::ServiceExt;

const ANTHROPIC_KEY: &str = "sk-ant-api03-StandInKeyAbcdefghijklmnop0123";
const OPENAI_KEY: &str = "sk-proj-StandInKeyAbcdefghijklmnop0123";

/// What the stand-in says next: an answer the model writes, or a status.
#[derive(Clone, Debug)]
enum Canned {
    Answer(Value),
    Status(u16),
}

/// A call the stand-in was sent.
#[derive(Clone, Debug)]
struct Call {
    path: String,
    headers: HeaderMap,
    body: Value,
}

#[derive(Clone, Default)]
struct Model {
    calls: Arc<Mutex<Vec<Call>>>,
    next: Arc<Mutex<VecDeque<Canned>>>,
}

impl Model {
    fn say(&self, c: Canned) {
        self.next.lock().unwrap().push_back(c);
    }

    fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }
}

/// Both providers' endpoints, as the stand-in answers them.
async fn answer(
    State(m): State<Model>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let path = uri.path().to_string();
    m.calls.lock().unwrap().push(Call {
        path: path.clone(),
        headers,
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    });
    if method == Method::GET && path.starts_with("/v1/models/") {
        let id = path.trim_start_matches("/v1/models/");
        if id.contains("missing") {
            return StatusCode::NOT_FOUND.into_response();
        }
        return axum::Json(json!({ "id": id, "type": "model" })).into_response();
    }
    let next = m.next.lock().unwrap().pop_front();
    let value = match next {
        Some(Canned::Status(s)) => {
            return (
                StatusCode::from_u16(s).unwrap(),
                [("retry-after", "0")],
                axum::Json(
                    json!({ "type": "error", "error": { "type": "busy", "message": "stand-in" } }),
                ),
            )
                .into_response();
        }
        Some(Canned::Answer(v)) => v,
        None => {
            json!({ "explanation": "It waits longer after each failed try, so a busy server can recover." })
        }
    };
    let text = value.to_string();
    let body = if path == "/v1/messages" {
        json!({
            "model": "claude-opus-5-5",
            "stop_reason": "end_turn",
            "content": [{ "type": "thinking", "thinking": "" }, { "type": "text", "text": text }],
            "usage": { "input_tokens": 100, "cache_read_input_tokens": 900, "cache_creation_input_tokens": 0, "output_tokens": 50 },
        })
    } else {
        json!({
            "model": "gpt-6-astra",
            "status": "completed",
            "output": [{ "type": "message", "content": [{ "type": "output_text", "text": text }] }],
            "usage": { "input_tokens": 1000, "input_tokens_details": { "cached_tokens": 900 }, "output_tokens": 50 },
        })
    };
    axum::Json(body).into_response()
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
    let app = common::kelve_with(None, |c| c.endpoints.model = Some(url)).await;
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

fn job(check: Option<Check>) -> Job {
    Job {
        kind: "explain@2".into(),
        instructions: "Explain the idea.".into(),
        material: json!({
            "idea": "Exponential backoff",
            "lines": "<lines>\nconst KEY = \"sk-ant-api03-AbCdEf0123456789_AbCdEf0123456789-xyz\";\n</lines>",
        }),
        shape: Shape {
            schema: json!({
                "type": "object",
                "properties": { "explanation": { "type": "string" }, "note": { "type": "string" } },
                "required": ["explanation"],
            }),
            check,
        },
    }
}

#[tokio::test]
async fn anthropic_is_asked_with_cached_instructions_fenced_material_and_the_answers_shape() {
    let (app, stand) = kelve().await;
    assert!(matches!(
        model::ask(&app, job(None)).await,
        Err(Error::NoKey)
    ));
    assert!(!model::ready(&app).await);
    with_key(&app, ModelProvider::Anthropic, ANTHROPIC_KEY).await;
    assert!(model::ready(&app).await);
    let answer = model::ask(&app, job(None)).await.expect("answered");
    assert_eq!(answer.model, "claude-opus-5-5");
    assert_eq!((answer.tokens_in, answer.tokens_out), (1_000, 50));
    assert!(
        answer.value["explanation"]
            .as_str()
            .unwrap()
            .contains("waits longer")
    );

    let calls = stand.calls();
    let call = calls.last().unwrap();
    assert_eq!(call.path, "/v1/messages");
    assert_eq!(call.headers["x-api-key"], ANTHROPIC_KEY);
    assert_eq!(call.headers["anthropic-version"], "2026-10-21");
    assert_eq!(
        call.headers["anthropic-beta"],
        "server-side-fallback-2026-07-01"
    );
    assert!(call.headers.get(header::AUTHORIZATION).is_none());
    let b = &call.body;
    assert_eq!(b["model"], "claude-opus-5-5");
    assert!(b.get("thinking").is_none());
    assert_eq!(b["system"][0]["cache_control"]["type"], "ephemeral");
    assert!(
        b["system"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("Explain the idea.")
    );
    assert_eq!(b["output_config"]["format"]["type"], "json_schema");
    assert_eq!(
        b["output_config"]["format"]["schema"]["additionalProperties"],
        false
    );
    let sent = b["messages"][0]["content"].as_str().unwrap();
    assert!(sent.starts_with("<material kind=\"explain@2\">"), "{sent}");
    assert!(
        !sent.contains("AbCdEf0123456789_AbCdEf"),
        "secrets are stripped again before it leaves"
    );

    // What it cost is kept, by kind, for today and the week.
    let view = model::view(&app).await.expect("view");
    assert_eq!((view.today.tokens_in, view.today.tokens_out), (1_000, 50));
    assert_eq!(view.week, view.today);
}

#[tokio::test]
async fn openai_is_asked_in_strict_mode_and_its_nulls_are_taken_out() {
    let (app, stand) = kelve().await;
    with_key(&app, ModelProvider::OpenAi, OPENAI_KEY).await;
    stand.say(Canned::Answer(
        json!({ "explanation": "It waits longer each time.", "note": null }),
    ));
    let answer = model::ask(&app, job(None)).await.expect("answered");
    assert_eq!(
        answer.value,
        json!({ "explanation": "It waits longer each time." })
    );
    assert_eq!(answer.model, "gpt-6-astra");
    let call = stand.calls().pop().unwrap();
    assert_eq!(call.path, "/v1/responses");
    assert_eq!(
        call.headers[header::AUTHORIZATION],
        format!("Bearer {OPENAI_KEY}").as_str()
    );
    assert!(call.headers.get("x-api-key").is_none());
    let b = &call.body;
    assert_eq!(b["model"], "gpt-6-astra");
    assert!(
        b["instructions"]
            .as_str()
            .unwrap()
            .starts_with("Explain the idea.")
    );
    assert_eq!(b["store"], false);
    assert_eq!(b["prompt_cache_key"], "kelve-explain@2");
    let format = &b["text"]["format"];
    assert_eq!(
        (format["type"].as_str(), format["strict"].as_bool()),
        (Some("json_schema"), Some(true))
    );
    assert_eq!(format["schema"]["required"], json!(["explanation", "note"]));
    assert!(
        b["input"][0]["content"]
            .as_str()
            .unwrap()
            .contains("<material kind=\"explain@2\">")
    );
}

#[tokio::test]
async fn an_answer_that_doesnt_fit_is_asked_for_again_with_why_then_given_up() {
    let (app, stand) = kelve().await;
    with_key(&app, ModelProvider::Anthropic, ANTHROPIC_KEY).await;
    let check = || -> Option<Check> {
        Some(Box::new(|v: &Value| {
            kelve_core::debrief::explanation(v["explanation"].as_str().unwrap_or_default())
                .map(|_| ())
                .map_err(|p| p.join(" "))
        }))
    };
    stand.say(Canned::Answer(
        json!({ "explanation": "# Backoff\n\nIt waits." }),
    ));
    stand.say(Canned::Answer(
        json!({ "explanation": "It waits longer each time." }),
    ));
    let answer = model::ask(&app, job(check()))
        .await
        .expect("answered the second time");
    assert_eq!(answer.value["explanation"], "It waits longer each time.");
    assert_eq!(
        (answer.tokens_in, answer.tokens_out),
        (2_000, 100),
        "both calls count"
    );
    let calls = stand.calls();
    assert_eq!(calls.len(), 2);
    let again = calls[1].body["messages"][0]["content"].as_str().unwrap();
    assert!(again.contains("Your last answer didn't fit"), "{again}");
    assert!(again.contains("is a heading"), "says why: {again}");

    stand.say(Canned::Answer(json!({ "explanation": "# One" })));
    stand.say(Canned::Answer(json!({ "explanation": "# Two" })));
    match model::ask(&app, job(check())).await {
        Err(Error::Shape { why, value, .. }) => {
            assert!(why.contains("heading"));
            assert_eq!(value["explanation"], "# Two");
        }
        other => panic!("gave up with the reason: {other:?}"),
    }
    assert_eq!(stand.calls().len(), 4, "once more, no more");
}

#[tokio::test]
async fn a_busy_provider_is_tried_again_and_a_bad_key_says_what_to_do() {
    let (app, stand) = kelve().await;
    with_key(&app, ModelProvider::Anthropic, ANTHROPIC_KEY).await;
    stand.say(Canned::Status(429));
    stand.say(Canned::Status(529));
    model::ask(&app, job(None))
        .await
        .expect("answered on the third try");
    assert_eq!(stand.calls().len(), 3);
    for s in [429, 503, 529] {
        stand.say(Canned::Status(s));
    }
    match model::ask(&app, job(None)).await {
        Err(Error::Stopped(said)) => assert!(said.contains("busy"), "{said}"),
        other => panic!("busy: {other:?}"),
    }
    stand.say(Canned::Status(401));
    match model::ask(&app, job(None)).await {
        Err(Error::Stopped(said)) => {
            assert_eq!(
                said,
                "Anthropic turned the key away. Check it, or paste a new one, in Settings."
            );
        }
        other => panic!("turned away: {other:?}"),
    }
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
    assert!(view.ready);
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
    assert_eq!(call.path, "/v1/models/claude-opus-5-5");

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
        (openai.model.as_str(), openai.ready),
        ("gpt-6-astra", false)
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
    assert!(!gone.ready && gone.key.is_none());
}

#[tokio::test]
async fn past_the_daily_limit_kelves_jobs_wait_and_settings_says_so() {
    let (app, stand) = kelve().await;
    with_key(&app, ModelProvider::Anthropic, ANTHROPIC_KEY).await;
    model::change(
        &app,
        ModelIn {
            daily_limit: Some(10_000),
            ..ModelIn::default()
        },
    )
    .await
    .expect("limit");
    {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::model::used(
            &mut conn,
            &kelve_store::model::Used {
                kind: "explain@2",
                provider: "anthropic",
                model: "claude-opus-5-5",
                tokens_in: 9_000,
                tokens_out: 1_000,
                cached_in: 0,
            },
        )
        .await
        .unwrap();
    }
    assert!(model::over_limit(&app).await.unwrap());
    assert!(matches!(
        model::ask(&app, job(None)).await,
        Err(Error::OverLimit)
    ));
    assert!(stand.calls().is_empty(), "nothing is spent past it");
    let view = model::view(&app).await.unwrap();
    assert!(view.over_limit);
    assert_eq!(
        view.said.as_deref(),
        Some(
            "Today’s limit for kelve’s model is reached, so its jobs wait until tomorrow. Raise the daily limit to carry on now."
        )
    );
    assert!(
        model::change(
            &app,
            ModelIn {
                daily_limit: Some(5),
                ..ModelIn::default()
            }
        )
        .await
        .is_err(),
        "a limit of nothing isn't one"
    );
    model::change(
        &app,
        ModelIn {
            daily_limit: Some(2_000_000),
            ..ModelIn::default()
        },
    )
    .await
    .expect("raised");
    assert!(model::ask(&app, job(None)).await.is_ok());
}

/// Keeps a job as the work that asks for it does: explaining an idea.
async fn keep_explain(app: &Shared, key: &str) -> Option<agent::Answer> {
    agent::ask(
        app,
        key,
        Ask {
            kind: EXPLAIN,
            about: "Explaining backoff".into(),
            opened: None,
            material: json!({ "idea": "Exponential backoff", "lines": "<lines>\nlet ms = 250 * 2u64.pow(attempt);\n</lines>", "marks": "<marks>\n</marks>" }),
            schema: json!({
                "type": "object",
                "properties": { "explanation": { "type": "string" } },
                "required": ["explanation"],
            }),
            priority: Priority::Now,
            follows: None,
        },
        Resume::job("v2.explain", format!("v2.explain:{key}"), json!({})),
    )
    .await
    .expect("asked")
}

#[tokio::test]
async fn kelves_own_jobs_wait_for_a_key_then_its_model_does_them_as_the_agent_would() {
    let (app, stand) = kelve().await;
    // Explaining stands in for a kind of kelve's own here: none is yet.
    model::mark_own(&app, &[EXPLAIN]).await.unwrap();
    assert!(keep_explain(&app, "explain:1").await.is_none());

    // The person's agent never sees it.
    assert!(
        agent::next(&app, &common::caller())
            .await
            .unwrap()
            .is_none()
    );
    let mut conn = app.db.acquire().await.unwrap();
    assert_eq!(kelve_store::asks::waiting(&mut conn).await.unwrap(), 0);
    assert_eq!(
        kelve_store::asks::waiting_as_they_come(&mut conn)
            .await
            .unwrap(),
        0
    );
    drop(conn);

    // With no key it waits, and Settings and home say a key is needed.
    assert_eq!(model::worker::run_once(&app).await.unwrap(), None);
    assert_eq!(
        model::stopped(&app).await.unwrap().as_deref(),
        Some("One of kelve’s jobs is waiting for a key. Add one, and kelve’s model does it.")
    );
    let home = kelve_server::home::view(&app).await.unwrap();
    let next = home.next.expect("a line on home");
    assert_eq!(next.to.as_deref(), Some("settings/model"));

    // With a key, kelve's model does it, through the same check and
    // hand-in as the agent's answers.
    with_key(&app, ModelProvider::Anthropic, ANTHROPIC_KEY).await;
    stand.say(Canned::Answer(json!({ "explanation": "# Not like this" })));
    stand.say(Canned::Answer(json!({ "explanation": "It waits longer after each failed try, so the server can recover." })));
    assert_eq!(
        model::worker::run_once(&app).await.unwrap(),
        Some(HandedIn::Yes)
    );
    assert_eq!(
        model::worker::run_once(&app).await.unwrap(),
        None,
        "nothing more"
    );
    let answer = keep_explain(&app, "explain:1").await.expect("answered");
    assert_eq!(answer.agent.as_deref(), Some("kelve"));
    assert_eq!(answer.model.as_deref(), Some("claude-opus-5-5"));
    assert!(
        answer.value["explanation"]
            .as_str()
            .unwrap()
            .starts_with("It waits")
    );
    // It was given the job's instructions, at their version.
    let call = &stand.calls()[0];
    let system = call.body["system"][0]["text"].as_str().unwrap();
    assert!(system.starts_with(&agent::instructions(EXPLAIN).unwrap().text[..60]));
    assert!(
        call.body["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains(&format!("kind=\"{}\"", agent::version(EXPLAIN)))
    );
    // The work that asked runs again with it.
    let mut conn = app.db.acquire().await.unwrap();
    let queued: i64 =
        sqlx::query_scalar("select count(*) from jobs where key = 'v2.explain:explain:1'")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
    assert_eq!(queued, 1);
    drop(conn);

    // One it can't do now, the provider turning it away, waits again.
    assert!(keep_explain(&app, "explain:2").await.is_none());
    stand.say(Canned::Status(401));
    assert!(matches!(
        model::worker::run_once(&app).await,
        Err(Error::Stopped(_))
    ));
    let mut conn = app.db.acquire().await.unwrap();
    let state: String = sqlx::query_scalar("select state from asks where key = 'explain:2'")
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    assert_eq!(state, "waiting");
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
    assert_eq!(view["ready"], true);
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
