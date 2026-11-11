//! From the person's answer to the rules their agent is given, with kelve's
//! own model a stand-in over HTTP (`KELVE_MODEL_URL`), never a real one: one
//! answer becoming two rules, an answer that says the same as a rule
//! strengthening it, the guard sending what it refuses back once and then
//! keeping the person's own words, editing and adding a rule taking effect
//! at once and keeping their words through the model's pass, trying a
//! moment counting nothing, personas, bringing existing answers over once,
//! and the routes being the person's alone.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{Request, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use http_body_util::BodyExt;
use kelve_core::model::{ModelIn, ModelProvider};
use kelve_core::persona::{Expansion, Scope, State as RecordState, Whose};
use kelve_core::views::PersonaTryIn;
use kelve_server::expand::{AnswerIn, DecisionIn};
use kelve_server::model;
use kelve_server::state::Shared;
use serde_json::{Value, json};
use tower::ServiceExt;

const KEY: &str = "sk-ant-api03-StandInKeyAbcdefghijklmnop0123";

/// The stand-in for kelve's model: answers each call with the next canned
/// answer, and keeps what each call was sent.
#[derive(Clone, Default)]
struct Stand {
    next: Arc<Mutex<VecDeque<Value>>>,
    sent: Arc<Mutex<Vec<String>>>,
}

impl Stand {
    fn say(&self, v: Value) {
        self.next.lock().unwrap().push_back(v);
    }

    fn sent(&self) -> Vec<String> {
        self.sent.lock().unwrap().clone()
    }
}

async fn answer(State(s): State<Stand>, uri: Uri, body: Bytes) -> Response {
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    if uri.path() != "/v1/messages" {
        return StatusCode::NOT_FOUND.into_response();
    }
    s.sent.lock().unwrap().push(
        body["messages"][0]["content"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
    );
    let value = s
        .next
        .lock()
        .unwrap()
        .pop_front()
        .expect("a canned answer for every call");
    axum::Json(json!({
        "model": "claude-opus-5-5",
        "stop_reason": "end_turn",
        "content": [{ "type": "text", "text": value.to_string() }],
        "usage": { "input_tokens": 100, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0, "output_tokens": 50 },
    }))
    .into_response()
}

/// A kelve whose model is the stand-in, with a key, doing its own jobs; a
/// router and a signed-in browser's cookie for the API.
struct K {
    app: Shared,
    stand: Stand,
    router: Router,
    cookie: String,
}

async fn kelve() -> K {
    let stand = Stand::default();
    let r = Router::new().fallback(answer).with_state(stand.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, r).await });
    let app = common::kelve_with(None, |c| c.endpoints.model = Some(url)).await;
    model::change(
        &app,
        ModelIn {
            provider: Some(ModelProvider::Anthropic),
            key: Some(KEY.into()),
            ..ModelIn::default()
        },
    )
    .await
    .unwrap();
    model::mark_own(&app, model::OWN).await.unwrap();
    let links: Arc<Mutex<Vec<String>>> = Arc::default();
    let keep = links.clone();
    app.set_hand_off(Arc::new(move |link: &str| {
        keep.lock().unwrap().push(link.to_string());
        false
    }));
    let router = kelve_server::router(app.clone());
    let mut k = K {
        app,
        stand,
        router,
        cookie: String::new(),
    };
    let (status, _) = k.call("POST", "/api/signin-link", None, Who::Agent).await;
    assert_eq!(status, StatusCode::OK);
    let link = links.lock().unwrap().last().cloned().unwrap();
    let path = link.trim_start_matches("http://localhost:4600").to_string();
    let request = Request::builder()
        .uri(path)
        .header(header::HOST, "localhost:4600")
        .header("sec-fetch-site", "same-origin")
        .body(Body::empty())
        .unwrap();
    let response = k.router.clone().oneshot(request).await.unwrap();
    k.cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(str::to_string)
        .expect("a session cookie");
    k
}

#[derive(Clone, Copy, PartialEq)]
enum Who {
    Me,
    Agent,
    Nobody,
}

impl K {
    async fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        who: Who,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, "localhost:4600")
            .header("sec-fetch-site", "same-origin");
        match who {
            Who::Agent => {
                request =
                    request.header(header::AUTHORIZATION, format!("Bearer {}", self.app.secret));
            }
            Who::Me => request = request.header(header::COOKIE, &self.cookie),
            Who::Nobody => {}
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
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn json(&self, method: &str, path: &str, body: Option<Value>) -> Value {
        let (status, value) = self.call(method, path, body, Who::Me).await;
        assert!(status.is_success(), "{method} {path}: {status} {value}");
        value
    }

    /// Runs kelve's background work and its model's jobs until both are
    /// done.
    async fn settle(&self) {
        for _ in 0..10 {
            let mut ran = false;
            while kelve_server::pipeline::run_once(&self.app)
                .await
                .unwrap()
                .is_some()
            {
                ran = true;
            }
            while model::worker::run_once(&self.app).await.unwrap().is_some() {
                ran = true;
            }
            if !ran {
                return;
            }
        }
    }

    async fn page(&self) -> Value {
        self.json("GET", "/api/persona", None).await
    }
}

fn answer_about_dependencies() -> AnswerIn {
    AnswerIn {
        said: "No: always cargo add, never edit Cargo.toml by hand, because the lockfile drifted. And ask me before adding a dependency at all.".into(),
        question: Some("How should a dependency be added?".into()),
        decision: Some(DecisionIn {
            id: Some(41),
            did: "Added walkdir by editing Cargo.toml".into(),
            not_taken: vec!["Running cargo add walkdir".into()],
        }),
        handover: Some(7),
        root: "/w/ledger".into(),
        files: vec!["crates/engine/Cargo.toml".into()],
        change: "+walkdir = \"2\"".into(),
        ..AnswerIn::default()
    }
}

fn line(rule: &str, why: &str, when: &str, group: &str, triggers: Value) -> Value {
    json!({
        "rule": rule, "why": why, "example": "", "when": when, "group": group,
        "triggers": triggers,
        "situations": ["Add a crate for walking folders", "Bump a dependency", "Start a new crate"],
    })
}

fn two_lines() -> Value {
    json!({ "lines": [
        line(
            "Add a Rust dependency with `cargo add`; don't edit Cargo.toml by hand.",
            "The lockfile drifted.",
            "When your agent adds or updates a Rust dependency.",
            "Adding things",
            json!({ "files": ["Cargo.toml"], "command": "^cargo\\s+add\\b" }),
        ),
        line(
            "Ask before adding a dependency at all.",
            "",
            "When your agent is about to add a dependency.",
            "When to ask",
            json!({ "files": [] }),
        ),
    ]})
}

async fn record(app: &Shared, id: i64) -> kelve_core::persona::Record {
    let mut conn = app.db.acquire().await.unwrap();
    kelve_store::persona::one(&mut conn, id)
        .await
        .unwrap()
        .unwrap()
        .1
}

#[tokio::test]
async fn a_check_the_model_proposes_is_kept_only_when_its_proven_on_the_work() {
    let k = kelve().await;
    kelve_server::expand::take(&k.app, answer_about_dependencies())
        .await
        .unwrap();
    let mut v = two_lines();
    // Fires on what the agent wrote, and not on what they wanted instead.
    v["lines"][0]["check"] = json!({ "pattern": r"^\s*walkdir\s*=", "looks": "edit", "files": ["Cargo.toml"], "instead": "cargo add walkdir" });
    // Fires on nothing in the work: the rule is kept without it.
    v["lines"][1]["check"] =
        json!({ "pattern": r"\.unwrap\(\)", "looks": "edit", "files": [], "instead": "" });
    k.stand.say(v);
    k.settle().await;
    let page = k.page().await;
    let rules = page["records"].as_array().unwrap();
    assert_eq!(rules.len(), 2, "both rules kept");
    for r in rules {
        let kept = record(&k.app, r["id"].as_i64().unwrap()).await;
        if r["group"] == "Adding things" {
            let c = kept.check.unwrap();
            assert_eq!(
                (c.pattern.as_str(), c.files),
                (r"^\s*walkdir\s*=", vec!["Cargo.toml".to_string()])
            );
        } else {
            assert_eq!(kept.check, None);
        }
        // Its health, from the start.
        assert_eq!(
            (r["held"].as_i64(), r["broken"].as_i64()),
            (Some(0), Some(0))
        );
        assert!(r.get("notWorking").is_none());
    }
}

#[tokio::test]
async fn one_answer_becomes_two_rules_with_the_answer_kept_beside_each() {
    let k = kelve().await;
    kelve_server::expand::take(&k.app, answer_about_dependencies())
        .await
        .unwrap();
    // Kept as given, before kelve's model has written it down.
    k.settle_without_model().await;
    let page = k.page().await;
    assert_eq!(page["records"], json!([]));
    assert_eq!(page["waiting"][0]["said"], answer_about_dependencies().said);

    k.stand.say(two_lines());
    k.settle().await;
    let page = k.page().await;
    assert_eq!(page["waiting"], json!([]));
    let rules = page["records"].as_array().unwrap();
    assert_eq!(rules.len(), 2);
    for r in rules {
        assert_eq!(
            r["said"],
            answer_about_dependencies().said,
            "their words beside each"
        );
        assert_eq!(r["whose"], "kelve");
        assert_eq!(r["expansion"], "done");
        assert_eq!(r["handover"], 7);
        assert_eq!(r["decision"], 41);
        assert_eq!(
            r["scope"],
            json!({ "kind": "repository", "root": "/w/ledger" })
        );
        assert_eq!(r["inputs"].as_array().unwrap().len(), 1);
        assert_eq!(
            r["inputs"][0]["question"],
            "How should a dependency be added?"
        );
        assert_eq!(r["inputs"][0]["did"], "Added walkdir by editing Cargo.toml");
    }
    let add = rules
        .iter()
        .find(|r| r["group"] == "Adding things")
        .unwrap();
    assert_eq!(
        add["when"],
        "When your agent adds or updates a Rust dependency."
    );
    assert_eq!(add["why"], "The lockfile drifted.");
    assert!(rules.iter().any(|r| r["group"] == "When to ask"));

    // What the model was sent: the answer and its work fenced, the guard's
    // own copy left out.
    let sent = &k.stand.sent()[0];
    assert!(sent.starts_with("<material kind=\"expand@2\">"), "{sent}");
    assert!(sent.contains("<said>"), "{sent}");
    assert!(!sent.contains("\"guard\""), "{sent}");

    // A second answer that says the same as a rule strengthens it: no new
    // rule, and the answer is one of the rule's inputs.
    let ask = rules.iter().find(|r| r["group"] == "When to ask").unwrap();
    let ask_id = ask["id"].as_i64().unwrap();
    kelve_server::expand::take(
        &k.app,
        AnswerIn {
            said: "Check with me before you add a dependency.".into(),
            root: "/w/ledger".into(),
            ..AnswerIn::default()
        },
    )
    .await
    .unwrap();
    k.stand.say(json!({ "lines": [{ "same": ask_id }] }));
    k.settle().await;
    let page = k.page().await;
    assert_eq!(page["records"].as_array().unwrap().len(), 2);
    let ask = page["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == ask_id)
        .unwrap();
    assert_eq!(ask["inputs"].as_array().unwrap().len(), 2);
    assert_eq!(
        ask["inputs"][1]["said"],
        "Check with me before you add a dependency."
    );
    // The model was shown the rules and groups there are.
    let sent = k.stand.sent().last().cloned().unwrap();
    assert!(
        sent.contains(&format!(
            "[{ask_id}] Ask before adding a dependency at all. (When to ask)"
        )),
        "{sent}"
    );
}

impl K {
    /// Runs kelve's background work only: the model's jobs wait.
    async fn settle_without_model(&self) {
        while kelve_server::pipeline::run_once(&self.app)
            .await
            .unwrap()
            .is_some()
        {}
    }
}

#[tokio::test]
async fn what_the_guard_refuses_goes_back_once_then_their_own_words_are_kept() {
    let k = kelve().await;
    kelve_server::expand::take(&k.app, answer_about_dependencies())
        .await
        .unwrap();
    // A command they never named, then a trigger that matches nothing in
    // their work.
    k.stand.say(json!({ "lines": [line(
        "Run `cargo update` after adding a dependency.",
        "", "When your agent adds a dependency.", "Adding things", json!({ "files": [] }),
    )]}));
    k.stand.say(json!({ "lines": [line(
        "Add a Rust dependency with `cargo add`.",
        "", "When your agent adds a dependency.", "Adding things", json!({ "files": ["package.json"] }),
    )]}));
    k.settle().await;
    let sent = k.stand.sent();
    assert_eq!(sent.len(), 2, "sent back once, not again");
    assert!(sent[1].contains("`update`"), "{}", sent[1]);
    assert!(
        sent[1].contains("neither the answer nor its work"),
        "{}",
        sent[1]
    );

    let page = k.page().await;
    let rules = page["records"].as_array().unwrap();
    assert_eq!(rules.len(), 1);
    let r = &rules[0];
    assert_eq!(
        r["rule"],
        answer_about_dependencies().said,
        "only their words"
    );
    assert_eq!(r["whose"], "person");
    assert_eq!(r["expansion"], "plain");
    assert_eq!(
        r["when"],
        "At the start of each session in ledger, and when what you ask matches it."
    );
    assert_eq!(page["waiting"], json!([]));
    // It's given: in its repository, at the start.
    let tried = kelve_server::persona::try_it(
        &k.app,
        PersonaTryIn {
            situation: Some("add a crate".into()),
            root: Some("/w/ledger".into()),
            ..PersonaTryIn::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(tried.lines.len(), 1);
}

#[tokio::test]
async fn an_edit_takes_effect_at_once_and_the_rule_stays_as_they_wrote_it() {
    let k = kelve().await;
    kelve_server::expand::take(&k.app, answer_about_dependencies())
        .await
        .unwrap();
    k.stand
        .say(json!({ "lines": [two_lines()["lines"][0].clone()] }));
    k.settle().await;
    let id = k.page().await["records"][0]["id"].as_i64().unwrap();

    let words = "Add crates with cargo add, and say which version it chose.";
    let edited = k
        .json(
            "POST",
            &format!("/api/persona/records/{id}/reword"),
            Some(json!({ "rule": words })),
        )
        .await;
    // At once: what their agent is told, and when, as it's found now.
    assert_eq!(
        edited["told"],
        "Updated. Your agent is told this when your agent adds or updates a Rust dependency, from its next session."
    );
    let new = edited["record"]["id"].as_i64().unwrap();
    assert_eq!(edited["record"]["rule"], words);
    assert_eq!(edited["record"]["whose"], "person");
    assert_eq!(edited["record"]["expansion"], "waiting");
    let live = kelve_server::persona::active(&k.app, "/w/ledger")
        .await
        .unwrap();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].rule, words, "given at once, before the model");
    assert_eq!(record(&k.app, id).await.state.name(), "superseded");

    // kelve's model writes how it's found from the new words; its own
    // wording of the rule is never kept.
    k.stand.say(json!({ "lines": [line(
        "Use cargo add for every crate.",
        "", "When your agent adds a crate, or changes its version.", "Adding things",
        json!({ "files": ["Cargo.toml"], "command": "cargo add" }),
    )]}));
    k.settle().await;
    let r = record(&k.app, new).await;
    assert_eq!(r.rule, words);
    assert_eq!(r.whose, Whose::Person);
    assert_eq!(r.expansion, Expansion::Done);
    assert_eq!(
        r.when,
        "When your agent adds a crate, or changes its version."
    );
    assert_eq!(r.triggers.command.as_deref(), Some("cargo add"));
    assert_eq!(r.situations.len(), 3);
    let sent = k.stand.sent().last().cloned().unwrap();
    assert!(sent.contains("\"theirs\": true"), "{sent}");
    // It rests on the answer and on their change.
    let page = k.page().await;
    let shown = page["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == new)
        .unwrap()
        .clone();
    let said: Vec<&str> = shown["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["said"].as_str().unwrap())
        .collect();
    assert_eq!(said, [answer_about_dependencies().said.as_str(), words]);
}

#[tokio::test]
async fn a_rule_added_by_hand_is_theirs_given_at_once_and_found_by_the_model() {
    let k = kelve().await;
    let words = "Don't mock what the browser already has. Use the real URLSearchParams in TypeScript tests.";
    let added = k
        .json(
            "POST",
            "/api/persona/rules",
            Some(json!({ "rule": format!("  {words}\n") })),
        )
        .await;
    assert_eq!(
        added["told"],
        "Added. Your agent is told this at the start of each session, and when what you ask matches it, from its next session. kelve is working out when else to give it."
    );
    let id = added["record"]["id"].as_i64().unwrap();
    assert_eq!(added["record"]["rule"], words);
    assert_eq!(added["record"]["said"], words);
    assert_eq!(added["record"]["whose"], "person");
    assert_eq!(added["record"]["group"], "");
    assert!(
        kelve_server::persona::is_on(&k.app).await.unwrap(),
        "given at once"
    );

    k.stand.say(json!({ "lines": [line(
        words, "", "When your agent writes a test in TypeScript.", "Checking the work",
        json!({ "files": ["*.ts", "*.tsx"] }),
    )]}));
    k.settle().await;
    let r = record(&k.app, id).await;
    assert_eq!(r.rule, words);
    assert_eq!(r.group, "Checking the work");
    assert_eq!(r.when, "When your agent writes a test in TypeScript.");
    assert_eq!(r.triggers.files, ["*.ts", "*.tsx"]);
    assert_eq!(r.scope, Scope::Everywhere);

    // Empty or too long, refused in a sentence.
    let (status, said) = k
        .call(
            "POST",
            "/api/persona/rules",
            Some(json!({ "rule": "  " })),
            Who::Me,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
}

#[tokio::test]
async fn trying_a_moment_shows_when_each_rule_is_given_and_counts_nothing() {
    let k = kelve().await;
    kelve_server::expand::take(&k.app, answer_about_dependencies())
        .await
        .unwrap();
    k.stand.say(two_lines());
    k.settle().await;
    let tried = k
        .json(
            "POST",
            "/api/persona/try",
            Some(json!({ "command": "cargo add serde", "root": "/w/ledger" })),
        )
        .await;
    let lines = tried["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 2, "{tried}");
    let at: Vec<&str> = lines.iter().map(|l| l["at"].as_str().unwrap()).collect();
    assert_eq!(at, ["start", "tool"], "{tried}");
    assert!(lines[1]["rule"].as_str().unwrap().contains("cargo add"));
    assert!(tried["roomUsed"].as_u64().unwrap() > 0);
    assert_eq!(tried["room"], 1500);
    // Elsewhere, nothing of this repository's.
    let tried = k
        .json(
            "POST",
            "/api/persona/try",
            Some(json!({ "situation": "add a dependency", "root": "/w/other" })),
        )
        .await;
    assert_eq!(tried["lines"], json!([]));
    assert_eq!(tried["roomUsed"], 0);
    // Nothing was counted as sent.
    for r in kelve_server::persona::active(&k.app, "/w/ledger")
        .await
        .unwrap()
    {
        assert_eq!(r.used.sent, 0);
    }
    let (status, _) = k
        .call("POST", "/api/persona/try", Some(json!({})), Who::Me)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn personas_are_listed_made_renamed_and_one_is_on() {
    let k = kelve().await;
    let made = k
        .json(
            "POST",
            "/api/persona/personas",
            Some(json!({ "name": "Side projects" })),
        )
        .await;
    let list = made["personas"].as_array().unwrap();
    assert_eq!(list.len(), 2, "the work persona first");
    assert_eq!(list[0]["name"], "Work");
    assert_eq!(list[0]["on"], true);
    assert_eq!(list[1]["name"], "Side projects");
    assert_eq!(list[1]["on"], false);
    let side = list[1]["id"].as_i64().unwrap();
    let work = list[0]["id"].as_i64().unwrap();

    let on = k
        .json("POST", &format!("/api/persona/personas/{side}/on"), None)
        .await;
    assert_eq!(on["personas"][0]["on"], false);
    assert_eq!(on["personas"][1]["on"], true);
    // A rule added now goes to the one that's on, and it's where it's given.
    let added = k
        .json(
            "POST",
            "/api/persona/rules",
            Some(json!({ "rule": "One question at a time." })),
        )
        .await;
    let id = added["record"]["id"].as_i64().unwrap();
    {
        let mut conn = k.app.db.acquire().await.unwrap();
        kelve_store::persona::give(&mut conn, "s", id, "start", Some("/w/ledger"), 0, None)
            .await
            .unwrap();
    }
    let renamed = k
        .json(
            "POST",
            &format!("/api/persona/personas/{side}/rename"),
            Some(json!({ "name": " Weekends " })),
        )
        .await;
    let side_view = &renamed["personas"][1];
    assert_eq!(side_view["name"], "Weekends");
    assert_eq!(side_view["rules"], 1);
    assert_eq!(side_view["givenIn"], json!(["/w/ledger"]));
    assert_eq!(renamed["personas"][0]["rules"], 0);
    let page = k.page().await;
    assert_eq!(page["id"], side);
    let work_page = k
        .json("GET", &format!("/api/persona?persona={work}"), None)
        .await;
    assert_eq!(work_page["records"], json!([]));
    let (status, _) = k
        .call("POST", "/api/persona/personas/999/on", None, Who::Me)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = k
        .call(
            "POST",
            "/api/persona/personas",
            Some(json!({ "name": "" })),
            Who::Me,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn existing_answers_are_brought_over_once() {
    let k = kelve().await;
    let dir = k.app.config.skills_dir.join("rust");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("SKILL.md"),
        "---\nname: rust\ndescription: How they like Rust. Use when writing Rust.\n---\n\n# Rust\n\nHow they like Rust.\n\n## How you like it\n\n### Errors with thiserror\n\nOne error enum a crate, with `thiserror`; `anyhow` only in binaries.\n\n### Money in pence\n\nMoney stays in pence until it's shown.\n",
    )
    .unwrap();
    let brought = k.json("POST", "/api/persona/bring", None).await;
    assert_eq!(brought, json!({ "took": 2, "already": 0 }));
    k.stand.say(json!({ "lines": [line(
        "One error enum a crate, with `thiserror`; `anyhow` only in binaries.",
        "", "When your agent writes errors in a Rust crate.", "Handling errors", json!({ "files": [] }),
    )]}));
    k.stand.say(json!({ "lines": [line(
        "Money stays in pence until it's shown.",
        "", "When your agent works with money.", "Handling numbers", json!({ "files": [] }),
    )]}));
    k.settle().await;
    let page = k.page().await;
    assert_eq!(page["records"].as_array().unwrap().len(), 2);
    assert!(
        page["records"][1]["said"]
            .as_str()
            .unwrap()
            .starts_with("Errors with thiserror\n\nOne error enum"),
        "{page}"
    );
    assert_eq!(page["records"][1]["scope"], json!({ "kind": "everywhere" }));

    let again = k.json("POST", "/api/persona/bring", None).await;
    assert_eq!(again, json!({ "took": 0, "already": 2 }));
    assert_eq!(k.stand.sent().len(), 2, "nothing new for the model");
}

#[tokio::test]
async fn the_routes_are_the_persons_alone() {
    let k = kelve().await;
    let routes: [(&str, &str, Option<Value>); 9] = [
        ("GET", "/api/persona", None),
        ("POST", "/api/persona/rules", Some(json!({ "rule": "x" }))),
        (
            "POST",
            "/api/persona/records/1/reword",
            Some(json!({ "rule": "x" })),
        ),
        ("POST", "/api/persona/records/1/retire", None),
        (
            "POST",
            "/api/persona/try",
            Some(json!({ "situation": "x" })),
        ),
        ("POST", "/api/persona/bring", None),
        ("GET", "/api/persona/personas", None),
        (
            "POST",
            "/api/persona/personas",
            Some(json!({ "name": "x" })),
        ),
        ("POST", "/api/persona/personas/1/on", None),
    ];
    for (method, path, body) in routes {
        let (status, _) = k.call(method, path, body.clone(), Who::Agent).await;
        assert!(
            status.is_client_error(),
            "the agent: {method} {path} {status}"
        );
        let (status, _) = k.call(method, path, body, Who::Nobody).await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "signed out: {method} {path}"
        );
    }
    let mut conn = k.app.db.acquire().await.unwrap();
    assert!(
        kelve_store::persona::personas(&mut conn)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(RecordState::Active.name(), "active");
}

#[test]
fn every_kind_of_job_is_the_agents_or_kelves_own_model_never_both() {
    use kelve_core::instructions::{FOR_AGENTS, NAMES, OWN_NAMES};
    for name in NAMES.into_iter().chain(OWN_NAMES) {
        let agents = FOR_AGENTS.contains(&name);
        let own = model::OWN.contains(&name);
        assert!(agents != own, "{name}");
    }
    assert!(model::OWN.contains(&kelve_core::instructions::EXPAND));
    assert!(model::OWN.contains(&kelve_core::instructions::DECISIONS));
    assert!(model::OWN.contains(&kelve_core::instructions::QUESTIONS_FROM_LOG));
}
