//! The decision log, as the person's agent and kelve's own model make it:
//! with kelve's model ready, work handed over asks the agent for its
//! account, not a debrief; kelve's model, a stand-in for both providers over
//! HTTP, never a real one, finds the decisions from the trace and the
//! account, and its answer is checked in code, going back once when it
//! cites an event that isn't there; the log keeps where the account and the
//! trace disagree; questions are written from it, never about a decision the
//! person corrected; and the person's corrections and answers wait as
//! answers, and each becomes a rule in their persona, once, or waits while
//! there's no key. With no trace, the log is the account alone. With no
//! key, the debrief runs as it always did.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path as UrlPath, State};
use axum::response::{IntoResponse, Response};
use kelve_core::decisions::{Checked, StageKind, WhySource};
use kelve_core::instructions::{ACCOUNT, DECISIONS, QUESTIONS_FROM_LOG};

/// The kind of job an older kelve kept for a debrief, never kept now.
const DEBRIEF: &str = "debrief";
use kelve_core::model::{ModelIn, ModelProvider};
use kelve_core::views::{LogAnswerIn, LogCorrectIn, LogState, LogStep};
use kelve_server::agent::{self, Caller, HandedIn};
use kelve_server::api::agent::{OpenIn, Opened, open};
use kelve_server::auth::{Agent, Me};
use kelve_server::moment::{MomentIn, moment};
use kelve_server::state::Shared;
use kelve_server::{answers, model};
use kelve_store::session_log::{self, NewEvent};
use serde_json::{Value, json};

const KEY: &str = "sk-ant-api03-StandInKeyAbcdefghijklmnop0123";

// ---------------------------------------------------------------- the stand-in model

/// The stand-in for kelve's model: answers each kind of job from its
/// material, unless a test says what to answer first. Keeps every message
/// it was sent.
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

/// The job's kind and its material, from the message kelve sent.
fn job_of(message: &str) -> (String, Value) {
    let kind = message
        .split_once("<material kind=\"")
        .map(|(_, rest)| {
            rest.split(['@', '"'])
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .unwrap_or_default();
    let (from, to) = (message.find('{'), message.rfind('}'));
    let material = match (from, to) {
        (Some(a), Some(b)) => serde_json::from_str(&message[a..=b]).unwrap_or(Value::Null),
        _ => Value::Null,
    };
    (kind, material)
}

/// What a model that does as it's told would answer, from the material.
fn answer_for(kind: &str, material: &Value) -> Value {
    match kind {
        "decisions" => {
            let requests: Vec<Value> = material["requests"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| {
                    let events: Vec<u64> = r["events"]
                        .as_str()
                        .unwrap()
                        .lines()
                        .filter_map(|l| l.strip_prefix('[')?.split_once(']')?.0.parse().ok())
                        .collect();
                    let (first, last) = (events[0], *events.last().unwrap());
                    let has_account = material["account"].is_string();
                    json!({
                        "request": r["request"],
                        "stages": [
                            { "kind": "looked", "summary": "Read the invoice routes", "from": first, "to": first + 1 },
                            { "kind": "tried", "summary": "Wrote `export.rs`; `cargo build` failed once, then passed", "from": first + 2, "to": last },
                        ],
                        "decisions": [{
                            "chose": "Built the CSV on the server, in Rust",
                            "over": ["Built it in the browser, from the invoices already loaded"],
                            "why": if has_account { "The list is paged by 50." } else { "" },
                            "whySource": if has_account { "account" } else { "none" },
                            "whyEvents": [],
                            "kind": "approach",
                            "whose": "own",
                            "events": [first + 1],
                            "seen": [{ "text": "The routes, where the list is paged by 50", "events": [first + 1] }],
                            "followed": { "events": [first + 2], "lines": [{ "path": "src/export.rs", "from": 1, "to": 3 }] },
                            "account": if has_account { json!(1) } else { Value::Null },
                            "claims": [],
                        }],
                    })
                })
                .collect();
            json!({ "requests": requests })
        }
        "questions_from_log" => {
            // Never about a decision the person corrected, as told.
            let log = material["log"].as_str().unwrap();
            let mut found: Vec<(u64, bool)> = Vec::new();
            for line in log.lines() {
                let number = line
                    .trim_start()
                    .strip_prefix("Decision ")
                    .and_then(|r| r.split_once(':'))
                    .and_then(|(n, _)| n.parse().ok());
                if let Some(n) = number {
                    found.push((n, false));
                } else if line.contains("The person corrected it")
                    && let Some(last) = found.last_mut()
                {
                    last.1 = true;
                }
            }
            let questions: Vec<Value> = found
                .into_iter()
                .filter(|(_, corrected)| !corrected)
                .take(3)
                .map(|(n, _)| {
                    json!({ "decision": n, "question": format!("Would you have decided {n} the other way?"), "worth": "either_way" })
                })
                .collect();
            json!({ "questions": questions })
        }
        // One rule with nothing specific in it, no triggers and no check,
        // which kelve's guard passes whatever the answer was.
        "expand" => json!({ "lines": [{
            "rule": "Ask before adding a dependency, and say what it saves.",
            "why": "",
            "example": "",
            "when": "When your agent is about to add a dependency.",
            "group": "When to ask",
            "triggers": { "files": [] },
            "situations": ["Add a library for this", "Pull in a package to do it", "Use a crate for that"],
            "check": null,
        }]}),
        _ => json!({}),
    }
}

async fn answer(State(s): State<Stand>, body: Bytes) -> Response {
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let message = body["messages"][0]["content"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    s.sent.lock().unwrap().push(message.clone());
    let (kind, material) = job_of(&message);
    let value = s
        .next
        .lock()
        .unwrap()
        .pop_front()
        .unwrap_or_else(|| answer_for(&kind, &material));
    Json(json!({
        "model": "claude-opus-5-5",
        "stop_reason": "end_turn",
        "content": [{ "type": "text", "text": value.to_string() }],
        "usage": { "input_tokens": 100, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0, "output_tokens": 50 },
    }))
    .into_response()
}

async fn stand_in() -> (Stand, String) {
    let stand = Stand::default();
    let router = Router::new().fallback(answer).with_state(stand.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (stand, url)
}

/// A kelve whose model is the stand-in: with its key, when `ready`.
async fn kelve(ready: bool) -> (Shared, Stand) {
    let (stand, url) = stand_in().await;
    let app = common::kelve_with(|c| c.endpoints.model = Some(url)).await;
    model::mark_own(&app, model::OWN).await.unwrap();
    if ready {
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
    }
    (app, stand)
}

// ---------------------------------------------------------------- work handed over

fn git(dir: &Path, args: &[&str]) {
    let ran = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "maintenance.auto=false",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}");
}

/// A repository with work on a branch: a CSV export.
fn repo() -> PathBuf {
    let dir = common::folder(&[
        ("src/lib.rs", "pub mod invoices;\n"),
        ("src/invoices.rs", "pub fn list() {}\n"),
    ]);
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    git(&dir, &["checkout", "-q", "-b", "export-csv"]);
    let code: String = (0..30)
        .map(|n| format!("pub fn column_{n}() -> u32 {{ {n} }}\n"))
        .collect();
    std::fs::write(dir.join("src/export.rs"), code).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "CSV export"]);
    dir
}

/// What kelve's hook logged of session `s`: a request, two reads, a build
/// that failed then passed, and the agent saying the tests pass.
async fn logged(app: &Shared, session: &str) {
    let mut conn = app.db.acquire().await.unwrap();
    let at = kelve_store::now() - 60_000;
    let events: [NewEvent<'_>; 5] = [
        NewEvent {
            kind: "prompt",
            text: Some("Add a CSV export to the invoices page."),
            ..blank()
        },
        NewEvent {
            kind: "tool",
            call: Some("c1"),
            tool: Some("Read"),
            input: Some(r#"{"file_path":"/w/src/invoices.rs"}"#),
            ended: Some("ok"),
            size: Some(1_200),
            ..blank()
        },
        NewEvent {
            kind: "tool",
            call: Some("c2"),
            tool: Some("Bash"),
            input: Some(r#"{"command":"cargo build"}"#),
            ended: Some("failed"),
            size: Some(2_000),
            error: Some("error[E0308]: mismatched types"),
            ..blank()
        },
        NewEvent {
            kind: "tool",
            call: Some("c3"),
            tool: Some("Bash"),
            input: Some(r#"{"command":"cargo build"}"#),
            ended: Some("ok"),
            size: Some(10),
            ..blank()
        },
        NewEvent {
            kind: "turn_end",
            text: Some("Added the export. The tests pass."),
            ..blank()
        },
    ];
    for (i, e) in events.iter().enumerate() {
        session_log::log_at(&mut conn, session, "claude", e, at + i as i64 * 1_000)
            .await
            .unwrap();
    }
}

fn blank() -> NewEvent<'static> {
    NewEvent {
        kind: "",
        call: None,
        tool: None,
        input: None,
        ended: None,
        size: None,
        error: None,
        text: None,
    }
}

/// The agent hands the work over, and its hook says it was session
/// `session`'s.
async fn hand_over(app: &Shared, dir: &Path, session: &str) -> Opened {
    hand_over_as(
        app,
        dir,
        session,
        json!({ "what": "worktree", "base": "main" }),
    )
    .await
}

/// The agent hands over what `what` says: a worktree, or one commit.
async fn hand_over_as(app: &Shared, dir: &Path, session: &str, what: Value) -> Opened {
    let mut asked = json!({
        "path": dir.display().to_string(),
        "title": "CSV export for invoices",
        "said": "Added a CSV export.",
        "agent": "stand-in-agent",
    });
    for (k, v) in what.as_object().unwrap() {
        asked[k] = v.clone();
    }
    let asked: OpenIn = serde_json::from_value(asked).unwrap();
    let opened = open(State(app.clone()), Agent, Json(asked))
        .await
        .unwrap()
        .0;
    let _ = moment(
        State(app.clone()),
        Agent,
        Json(MomentIn {
            what: "opened".into(),
            session: session.into(),
            cwd: dir.display().to_string(),
            opened: Some(opened.id),
            ..MomentIn::default()
        }),
    )
    .await
    .unwrap();
    opened
}

/// The agent that handed the work over, asking for what waits for it.
fn its_own(opened: i64) -> Caller {
    Caller {
        only: Some(opened),
        ..common::caller()
    }
}

fn account() -> Value {
    json!({
        "decisions": [
            { "chose": "Built the CSV on the server, in Rust", "over": ["In the browser"], "why": "The list is paged by 50.", "kind": "approach" },
            { "chose": "Tested the export in Rust, and not the button", "over": ["A browser test"], "why": "The button is only a link.", "kind": "check" },
        ],
        "checks": "I wrote two tests and ran the tests.",
    })
}

/// The hand-over's debrief, as kept.
async fn debrief_of(app: &Shared, handover: i64) -> kelve_store::debriefs::Debrief {
    let mut conn = app.db.acquire().await.unwrap();
    let id = kelve_store::home::debrief_of(&mut conn, handover)
        .await
        .unwrap()
        .expect("a debrief");
    kelve_store::debriefs::get(&mut conn, id)
        .await
        .unwrap()
        .unwrap()
}

/// The hand-over the opened work is.
async fn handover_of(app: &Shared, opened: i64) -> i64 {
    let mut conn = app.db.acquire().await.unwrap();
    sqlx::query_scalar("select id from handovers where opened = ? order by id desc limit 1")
        .bind(opened)
        .fetch_one(&mut *conn)
        .await
        .unwrap()
}

/// kelve's model does every one of its jobs waiting, and kelve's work
/// runs after each.
async fn model_works(app: &Shared) -> usize {
    let mut done = 0;
    loop {
        common::jobs(app).await;
        match model::worker::run_once(app).await.unwrap() {
            Some(handed) => {
                assert_eq!(handed, HandedIn::Yes);
                done += 1;
            }
            None => return done,
        }
        assert!(done < 20, "kelve's model's work never stopped");
    }
}

/// The opening tags in a job's material, by name, wherever they are.
fn tags_in(value: &Value) -> std::collections::BTreeSet<String> {
    let mut found = std::collections::BTreeSet::new();
    match value {
        Value::String(text) => {
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix('<')
                    && !rest.starts_with('/')
                {
                    let name: String = rest
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                        .collect();
                    if !name.is_empty() {
                        found.insert(name);
                    }
                }
            }
        }
        Value::Array(items) => found.extend(items.iter().flat_map(tags_in)),
        Value::Object(fields) => found.extend(fields.values().flat_map(tags_in)),
        _ => {}
    }
    found
}

fn decisions_of(view: &kelve_core::views::LogView) -> Vec<&kelve_core::views::LogDecision> {
    view.requests
        .iter()
        .flat_map(|r| &r.steps)
        .filter_map(|s| match s {
            LogStep::Decision(d) => Some(d.as_ref()),
            LogStep::Stage(_) => None,
        })
        .collect()
}

// ---------------------------------------------------------------- the tests

/// The kinds of job kelve has kept, for the agent or its model.
async fn kinds(app: &Shared) -> Vec<String> {
    let mut conn = app.db.acquire().await.unwrap();
    sqlx::query_scalar("select kind from asks")
        .fetch_all(&mut *conn)
        .await
        .unwrap()
}

#[tokio::test]
async fn with_no_key_the_agent_writes_its_account_and_no_debrief_is_ever_asked_for() {
    let (app, stand) = kelve(false).await;
    let dir = repo();
    logged(&app, "s").await;
    let opened = hand_over(&app, &dir, "s").await;
    let log = opened.log.clone().expect("a log");
    assert!(log.work.is_some() && !log.again && !log.ready);
    let job = agent::next(&app, &its_own(opened.id))
        .await
        .unwrap()
        .expect("its account");
    assert_eq!(job.kind, ACCOUNT, "the account, never a debrief");
    let d = debrief_of(&app, handover_of(&app, opened.id).await).await;
    assert!(d.found, "a decision log");
    agent::hand_in(&app, &its_own(opened.id), job.job, account())
        .await
        .unwrap();
    common::jobs(&app).await;
    assert!(
        stand.sent().is_empty(),
        "kelve's model is never called without a key"
    );
    // The decisions wait for the key; the log says it's being read.
    let view = kelve_server::log::view(&app, handover_of(&app, opened.id).await)
        .await
        .unwrap();
    assert_eq!(view.state, LogState::Reading);
    assert!(!kinds(&app).await.contains(&DEBRIEF.to_string()));
    // Asking for any other kind of job is refused: the account is the one.
    let other = Caller {
        kind: Some(DEBRIEF.into()),
        ..common::caller()
    };
    assert!(agent::next(&app, &other).await.is_err());
}

#[tokio::test]
async fn work_kelve_has_seen_before_still_gets_a_log() {
    let (app, stand) = kelve(true).await;
    let dir = repo();
    logged(&app, "s").await;
    let first = hand_over(&app, &dir, "s").await;
    let job = agent::next(&app, &its_own(first.id))
        .await
        .unwrap()
        .unwrap();
    agent::hand_in(&app, &its_own(first.id), job.job, account())
        .await
        .unwrap();
    model_works(&app).await;
    // One commit, handed over on its own, of a file that work changed
    // already: a piece of work of its own, with its own log.
    let code: String = (0..31)
        .map(|n| format!("pub fn column_{n}() -> u32 {{ {n} }}\n"))
        .collect();
    std::fs::write(dir.join("src/export.rs"), code).unwrap();
    git(&dir, &["commit", "-q", "-am", "One more column"]);
    let head = String::from_utf8(
        std::process::Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(&dir)
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    let one = hand_over_as(
        &app,
        &dir,
        "s",
        json!({ "what": "change", "commit": head.trim() }),
    )
    .await;
    assert_ne!(one.id, first.id);
    let log = one.log.clone().expect("a log");
    assert!(!log.again, "its own piece of work");
    assert_ne!(log.work, first.log.clone().unwrap().work);
    let job = agent::next(&app, &its_own(one.id))
        .await
        .unwrap()
        .expect("its account");
    assert_eq!(job.kind, ACCOUNT);
    agent::hand_in(&app, &its_own(one.id), job.job, account())
        .await
        .unwrap();
    let before = stand.sent().len();
    model_works(&app).await;
    assert!(
        stand.sent().len() > before,
        "kelve's model found its decisions"
    );
    let view = kelve_server::log::view(&app, handover_of(&app, one.id).await)
        .await
        .unwrap();
    assert_eq!(view.state, LogState::Ready);
    assert!(!decisions_of(&view).is_empty());
    assert!(!kinds(&app).await.contains(&DEBRIEF.to_string()));
}

#[tokio::test]
async fn handing_the_same_work_over_again_brings_its_log_up_to_date() {
    let (app, _stand) = kelve(true).await;
    let dir = repo();
    logged(&app, "s").await;
    let first = hand_over(&app, &dir, "s").await;
    let job = agent::next(&app, &its_own(first.id))
        .await
        .unwrap()
        .unwrap();
    agent::hand_in(&app, &its_own(first.id), job.job, account())
        .await
        .unwrap();
    model_works(&app).await;
    let was = handover_of(&app, first.id).await;
    let work = first.log.clone().unwrap().work;
    // More on the same branch, handed over again.
    std::fs::write(dir.join("src/more.rs"), "pub fn more() {}\n").unwrap();
    let again = hand_over(&app, &dir, "s").await;
    assert_eq!(again.id, first.id, "the same work");
    let log = again.log.clone().expect("a log");
    assert!(log.again);
    assert_eq!(log.work, work, "the same piece of work");
    let now = handover_of(&app, again.id).await;
    assert_ne!(now, was);
    // Its account is asked for again, and the log found afresh, up to date.
    let job = agent::next(&app, &its_own(again.id))
        .await
        .unwrap()
        .expect("its account again");
    assert_eq!(job.kind, ACCOUNT);
    let view = kelve_server::log::view(&app, now).await.unwrap();
    assert_eq!(view.state, LogState::Reading);
    agent::hand_in(&app, &its_own(again.id), job.job, account())
        .await
        .unwrap();
    model_works(&app).await;
    let view = kelve_server::log::view(&app, now).await.unwrap();
    assert_eq!(view.state, LogState::Ready);
    assert_eq!(debrief_of(&app, now).await.id, work.unwrap());
    assert!(!kinds(&app).await.contains(&DEBRIEF.to_string()));
}

#[tokio::test]
async fn the_account_and_the_trace_make_a_checked_log_and_questions_never_about_a_correction() {
    let (app, stand) = kelve(true).await;
    let dir = repo();
    logged(&app, "s").await;
    let opened = hand_over(&app, &dir, "s").await;
    assert!(opened.log.as_ref().unwrap().work.is_some());
    let handover = handover_of(&app, opened.id).await;
    assert!(debrief_of(&app, handover).await.found);

    // The agent that did the work is asked for its account, by the work's
    // number.
    let job = agent::next(&app, &its_own(opened.id))
        .await
        .unwrap()
        .expect("its account");
    assert_eq!(job.kind, ACCOUNT);
    assert!(
        job.instructions
            .contains("you write no questions and no answers")
    );
    assert!(
        job.material["change"]
            .as_str()
            .unwrap()
            .contains("src/export.rs")
    );
    // A shape it can't take goes back to it.
    let wrong = agent::hand_in(&app, &its_own(opened.id), job.job, json!({ "decisions": [{ "chose": "" , "over": [], "why": "", "kind": "scope" }], "checks": "" }))
        .await
        .unwrap();
    assert!(
        matches!(
            wrong,
            HandedIn::No {
                put_aside: false,
                ..
            }
        ),
        "{wrong:?}"
    );
    let handed = agent::hand_in(&app, &its_own(opened.id), job.job, account())
        .await
        .unwrap();
    assert_eq!(handed, HandedIn::Yes);

    // kelve's model finds the decisions: its first answer cites an event
    // that isn't in the trace, and goes back once, saying so.
    let mut bad = answer_for(
        "decisions",
        &json!({ "requests": [{ "request": 0, "events": "[1] Person: x\n[2] Tool Read: a → ok\n[3] x\n[4] x\n[5] x" }], "account": "x" }),
    );
    bad["requests"][0]["decisions"][0]["events"] = json!([99]);
    stand.say(bad);
    assert_eq!(
        model_works(&app).await,
        2,
        "the decisions, then the questions"
    );
    let sent = stand.sent();
    let tried: Vec<&String> = sent
        .iter()
        .filter(|m| m.contains(&format!("kind=\"{DECISIONS}@1\"")))
        .collect();
    assert_eq!(tried.len(), 2, "asked again once");
    assert!(
        tried[1].contains("Decision 1 cites event 99, which isn't in the trace you were given"),
        "{}",
        tried[1]
    );
    // What it was given: the trace, numbered and fenced, the account, the
    // change; never kelve's own checks.
    assert!(
        tried[0].contains("<trace request=\\\"0\\\""),
        "{}",
        tried[0]
    );
    assert!(tried[0].contains("[3] Tool Bash: cargo build → failed"));
    assert!(tried[0].contains("<account>"));
    assert!(!tried[0].contains("\"recordIds\""));
    assert!(!tried[0].contains("\"accountItems\""));

    // The log: the request, its stages counted from the trace, and the
    // decisions, each checked.
    let view = kelve_server::api::log::view(State(app.clone()), Me, UrlPath(handover))
        .await
        .unwrap()
        .0;
    assert_eq!(view.state, LogState::Ready);
    assert_eq!(view.title, "CSV export for invoices");
    assert_eq!(view.branch, "export-csv");
    assert!(view.traced);
    assert_eq!((view.calls, view.failed), (3, 1));
    assert_eq!(view.requests.len(), 1);
    assert_eq!(
        view.requests[0].said.as_deref(),
        Some("Add a CSV export to the invoices page.")
    );
    let LogStep::Stage(first) = &view.requests[0].steps[0] else {
        panic!("a stage first: {:?}", view.requests[0].steps);
    };
    assert_eq!(first.kind, StageKind::Looked);
    let decisions = decisions_of(&view);
    assert_eq!(decisions.len(), 2);
    let server = decisions[0];
    assert_eq!(server.chose, "Built the CSV on the server, in Rust");
    assert_eq!(server.checked, Checked::Agree);
    assert_eq!(server.why_source, WhySource::Account);
    assert_eq!(server.lines[0].path, "src/export.rs");
    assert_eq!(server.seen.len(), 1);
    // The account's other decision, which the trace doesn't show: what it
    // said it ran to check isn't in the trace.
    let tests = decisions[1];
    assert_eq!(tests.chose, "Tested the export in Rust, and not the button");
    assert_eq!(tests.checked, Checked::Contradicted);
    assert_eq!(
        tests.mismatches,
        vec!["It said it ran the tests. The trace shows no test command: only `cargo build`."]
    );

    // The questions, written from the log: one at a time, each with the
    // piece of the log it's about.
    let asked = kelve_server::api::log::questions(State(app.clone()), Me, UrlPath(handover))
        .await
        .unwrap()
        .0;
    assert!(!asked.writing);
    assert_eq!(asked.questions.len(), 2);
    assert_eq!(asked.questions[0].decision.id, server.id);
    assert_eq!(
        asked.questions[0].request.as_deref(),
        Some("Add a CSV export to the invoices page.")
    );
    assert_eq!(view.questions, 2);

    // The person corrects the second on the log: its question goes, and a
    // question written afresh never asks about it.
    let corrected = kelve_server::api::log::correct(
        State(app.clone()),
        Me,
        UrlPath(tests.id),
        Json(LogCorrectIn {
            words: "Test the button too, with a browser test.".into(),
        }),
    )
    .await
    .unwrap()
    .0;
    let call = corrected.call.expect("the person's call");
    assert!(!call.right);
    assert_eq!(
        call.words.as_deref(),
        Some("Test the button too, with a browser test.")
    );
    let asked = kelve_server::log::questions(&app, handover).await.unwrap();
    assert_eq!(asked.questions.len(), 1);
    assert_eq!(asked.questions[0].decision.id, server.id);
    // Handed over again, with more: found again, with the person's call
    // kept, and the questions written again never about the decision they
    // corrected.
    let more: String = (30..40)
        .map(|n| format!("pub fn column_{n}() -> u32 {{ {n} }}\n"))
        .collect();
    let mut code = std::fs::read_to_string(dir.join("src/export.rs")).unwrap();
    code.push_str(&more);
    std::fs::write(dir.join("src/export.rs"), code).unwrap();
    git(&dir, &["commit", "-qam", "More columns"]);
    hand_over(&app, &dir, "s").await;
    let job = agent::next(&app, &its_own(opened.id))
        .await
        .unwrap()
        .expect("its account again");
    assert_eq!(job.kind, ACCOUNT);
    agent::hand_in(&app, &its_own(opened.id), job.job, account())
        .await
        .unwrap();
    model_works(&app).await;
    let handover = handover_of(&app, opened.id).await;
    let asked = kelve_server::log::questions(&app, handover).await.unwrap();
    assert_eq!(asked.questions.len(), 1, "{:?}", asked.questions);
    assert_eq!(asked.questions[0].decision.chose, server.chose);
    let view = kelve_server::log::view(&app, handover).await.unwrap();
    let again = decisions_of(&view);
    assert!(
        again[1].call.as_ref().is_some_and(|c| !c.right),
        "the person's call kept"
    );

    // The other is answered: it waits as an answer, till kelve's work
    // passes it on, as it has the correction already.
    let left = kelve_server::api::log::answer(
        State(app.clone()),
        Me,
        Json(LogAnswerIn {
            decision: again[0].id,
            answer: "Yes: the server, always, for anything paged.".into(),
        }),
    )
    .await
    .unwrap()
    .0;
    assert!(left.questions.is_empty());
    let waiting = answers::waiting(&app).await.unwrap();
    assert_eq!(waiting.len(), 1);
    assert!(waiting[0].question.as_deref().unwrap().ends_with('?'));
    assert_eq!(
        waiting[0].answer,
        "Yes: the server, always, for anything paged."
    );
    assert_eq!(waiting[0].decision.chose, server.chose);
    assert_eq!(waiting[0].work.title, "CSV export for invoices");
    assert!(
        rules(&app)
            .await
            .iter()
            .any(|r| r.said == "Test the button too, with a browser test."),
        "the correction, written down"
    );
    assert!(answers::taken(&app, waiting[0].id).await.unwrap());
    assert!(!answers::taken(&app, waiting[0].id).await.unwrap());
    assert!(answers::waiting(&app).await.unwrap().is_empty());

    // Right, after all: the call changes, and a correction not yet taken
    // would go with it.
    let right = kelve_server::api::log::right(State(app.clone()), Me, UrlPath(again[0].id))
        .await
        .unwrap()
        .0;
    assert!(right.call.unwrap().right);

    // Each job's material uses only the tags its instructions name.
    let mut conn = app.db.acquire().await.unwrap();
    let kept: Vec<(String, String)> = sqlx::query_as("select kind, material from asks")
        .fetch_all(&mut *conn)
        .await
        .unwrap();
    for kind in [ACCOUNT, DECISIONS, QUESTIONS_FROM_LOG] {
        let named: std::collections::BTreeSet<String> = kelve_core::instructions::tags(kind)
            .iter()
            .map(|t| t.to_string())
            .collect();
        let mut seen = 0;
        for (_, material) in kept.iter().filter(|(k, _)| k == kind) {
            let used = tags_in(&serde_json::from_str(material).unwrap());
            assert!(used.is_subset(&named), "{kind}: {used:?}");
            assert!(!used.is_empty(), "{kind}");
            seen += 1;
        }
        assert!(seen > 0, "{kind}");
    }
}

#[tokio::test]
async fn with_no_trace_the_log_is_the_account_alone() {
    let (app, stand) = kelve(true).await;
    let dir = repo();
    // Nothing logged for this session, and no transcript.
    let opened = hand_over(&app, &dir, "quiet").await;
    let job = agent::next(&app, &its_own(opened.id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.kind, ACCOUNT);
    agent::hand_in(&app, &its_own(opened.id), job.job, account())
        .await
        .unwrap();
    model_works(&app).await;
    assert!(
        !stand
            .sent()
            .iter()
            .any(|m| m.contains(&format!("kind=\"{DECISIONS}@1\""))),
        "nothing to find decisions in"
    );
    let view = kelve_server::log::view(&app, handover_of(&app, opened.id).await)
        .await
        .unwrap();
    assert_eq!(view.state, LogState::Ready);
    assert!(!view.traced);
    let decisions = decisions_of(&view);
    assert_eq!(decisions.len(), 2);
    assert!(decisions.iter().all(|d| d.checked == Checked::AccountOnly));
    assert!(decisions.iter().all(|d| d.mismatches.is_empty()));
    assert!(
        stand
            .sent()
            .iter()
            .any(|m| m.contains(&format!("kind=\"{QUESTIONS_FROM_LOG}@1\"")))
    );
}

#[tokio::test]
async fn without_its_account_in_time_the_log_is_found_from_the_trace_alone() {
    let (app, _stand) = kelve(true).await;
    let dir = repo();
    logged(&app, "s").await;
    let opened = hand_over(&app, &dir, "s").await;
    // Waiting for the account: kelve's model has nothing to do yet.
    assert_eq!(model_works(&app).await, 0);
    let handover = handover_of(&app, opened.id).await;
    let view = kelve_server::log::view(&app, handover).await.unwrap();
    assert_eq!(view.state, LogState::Reading);
    // The wait passes.
    {
        let mut conn = app.db.acquire().await.unwrap();
        sqlx::query("update asks set created_at = created_at - ? where kind = 'account'")
            .bind(kelve_server::decisions::WAIT_MS + 1)
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    assert_eq!(model_works(&app).await, 2);
    let view = kelve_server::log::view(&app, handover).await.unwrap();
    assert_eq!(view.state, LogState::Ready);
    let decisions = decisions_of(&view);
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0].checked, Checked::TraceOnly);
    assert_eq!(decisions[0].why_source, WhySource::None);
    assert!(decisions[0].why.is_empty(), "never a reason made up");
    // The account comes too late: it isn't asked for any more.
    assert!(
        agent::next(&app, &its_own(opened.id))
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn a_rule_that_held_after_a_decisions_call_is_the_one_it_followed() {
    let (app, _stand) = kelve(true).await;
    let dir = repo();
    logged(&app, "s").await;
    // A rule of the person's, given to the session, that held after its
    // first call (`c1`): the decision there followed it, though the model
    // didn't say.
    let rule = kelve_server::persona::keep(
        &app,
        None,
        &[kelve_core::persona::Record {
            said: "Read the routes first.".into(),
            rule: "Read the routes before changing a page.".into(),
            ..kelve_core::persona::Record::default()
        }],
    )
    .await
    .unwrap()[0];
    {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::persona::give(&mut conn, "s", rule, "start", None, 0, None)
            .await
            .unwrap();
        let held = kelve_core::persona::Outcome {
            record: rule,
            held: true,
            ignored: false,
        };
        kelve_store::persona::outcome(&mut conn, "s", &held, Some("c1"))
            .await
            .unwrap();
        // Broken after another call: never what a decision followed.
        let broken = kelve_core::persona::Outcome {
            record: rule,
            held: false,
            ignored: false,
        };
        kelve_store::persona::outcome(&mut conn, "s", &broken, Some("c2"))
            .await
            .unwrap();
    }
    let opened = hand_over(&app, &dir, "s").await;
    {
        let mut conn = app.db.acquire().await.unwrap();
        sqlx::query("update asks set created_at = created_at - ? where kind = 'account'")
            .bind(kelve_server::decisions::WAIT_MS + 1)
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    model_works(&app).await;
    let handover = handover_of(&app, opened.id).await;
    let view = kelve_server::log::view(&app, handover).await.unwrap();
    let decisions = decisions_of(&view);
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0].from_record, Some(rule));
}

#[tokio::test]
async fn work_with_no_log_says_so() {
    let (app, _stand) = kelve(true).await;
    let missing = kelve_server::api::log::view(State(app.clone()), Me, UrlPath(999))
        .await
        .unwrap_err();
    assert!(
        missing.message.contains("no decision log"),
        "{}",
        missing.message
    );
    let missing = kelve_server::api::log::right(State(app.clone()), Me, UrlPath(999))
        .await
        .unwrap_err();
    assert!(
        missing.message.contains("isn’t there any more"),
        "{}",
        missing.message
    );
}

/// How many times kelve's model was asked to write an answer down as rules.
fn expanded(stand: &Stand) -> usize {
    stand
        .sent()
        .iter()
        .filter(|m| m.contains("<material kind=\"expand@2\">"))
        .count()
}

/// The rules in the person's persona, the newest first.
async fn rules(app: &Shared) -> Vec<kelve_core::persona::Record> {
    let mut conn = app.db.acquire().await.unwrap();
    let persona = kelve_store::persona::current(&mut conn).await.unwrap();
    kelve_store::persona::records(&mut conn, persona)
        .await
        .unwrap()
}

#[tokio::test]
async fn answers_on_the_log_become_rules_once_and_wait_with_no_key() {
    let (app, stand) = kelve(true).await;
    let dir = repo();
    logged(&app, "s").await;
    let opened = hand_over(&app, &dir, "s").await;
    let handover = handover_of(&app, opened.id).await;
    let job = agent::next(&app, &its_own(opened.id))
        .await
        .unwrap()
        .expect("its account");
    agent::hand_in(&app, &its_own(opened.id), job.job, account())
        .await
        .unwrap();
    model_works(&app).await;
    let view = kelve_server::log::view(&app, handover).await.unwrap();
    let found = decisions_of(&view);
    let (server, tests) = (found[0].clone(), found[1].clone());
    assert_eq!(expanded(&stand), 0);

    // A correction on the log becomes a rule, with the correction as what
    // it rests on and the decision as where it came from.
    let words = "Test the button too, with a browser test.";
    let _ = kelve_server::api::log::correct(
        State(app.clone()),
        Me,
        UrlPath(tests.id),
        Json(LogCorrectIn {
            words: words.into(),
        }),
    )
    .await
    .unwrap();
    model_works(&app).await;
    assert_eq!(expanded(&stand), 1);
    assert!(answers::waiting(&app).await.unwrap().is_empty());
    let kept = rules(&app).await;
    assert_eq!(kept.len(), 1);
    let rule = &kept[0];
    assert_eq!(rule.said, words);
    assert_eq!(rule.origin.decision, Some(tests.id));
    assert_eq!(rule.origin.handover, Some(handover));
    assert_eq!(rule.about.did, tests.chose);
    assert_eq!(rule.about.question, "", "a correction answers no question");
    assert_eq!(rule.about.root, dir.display().to_string());
    let mut conn = app.db.acquire().await.unwrap();
    let inputs = kelve_store::persona::inputs_of(&mut conn, rule.id)
        .await
        .unwrap();
    drop(conn);
    assert_eq!(inputs.len(), 1);
    assert_eq!(inputs[0].said, words);
    assert_eq!(inputs[0].decision, Some(tests.id));
    let work: Value = serde_json::from_str(&inputs[0].work).unwrap();
    assert_eq!(work["files"], json!(["src/export.rs"]));
    assert!(
        work["change"].as_str().unwrap().contains("column_0"),
        "{work}"
    );
    assert_eq!(work["commands"], json!(["cargo build"]));
    assert_eq!(work["tools"], json!(["Read", "Bash"]));
    assert_eq!(work["notTaken"], json!(tests.over));

    // An answer to a question does the same, with the question beside it.
    let asked = kelve_server::log::questions(&app, handover).await.unwrap();
    let question = asked.questions[0].clone();
    assert_eq!(question.decision.id, server.id);
    let answer = "Yes: the server, for anything paged.";
    let _ = kelve_server::api::log::answer(
        State(app.clone()),
        Me,
        Json(LogAnswerIn {
            decision: server.id,
            answer: answer.into(),
        }),
    )
    .await
    .unwrap();
    model_works(&app).await;
    assert_eq!(expanded(&stand), 2);
    let kept = rules(&app).await;
    assert_eq!(kept.len(), 2);
    let rule = &kept[0];
    assert_eq!(rule.said, answer);
    assert_eq!(rule.origin.decision, Some(server.id));
    assert_eq!(rule.about.did, server.chose);
    assert!(
        rule.about.question.ends_with('?'),
        "{}",
        rule.about.question
    );

    // Neither is passed on again: not by the job, nor the sweep.
    assert_eq!(answers::expand_waiting(&app).await.unwrap(), 0);
    answers::queue(&app).await.unwrap();
    model_works(&app).await;
    assert_eq!(expanded(&stand), 2);
    assert_eq!(rules(&app).await.len(), 2);

    // With no key, a correction waits as given; with a key again, it's
    // written down.
    model::change(
        &app,
        ModelIn {
            key: Some(String::new()),
            ..ModelIn::default()
        },
    )
    .await
    .unwrap();
    assert!(!model::ready(&app).await);
    let later = "Build it on the server only when the list is paged.";
    let _ = kelve_server::api::log::correct(
        State(app.clone()),
        Me,
        UrlPath(server.id),
        Json(LogCorrectIn {
            words: later.into(),
        }),
    )
    .await
    .unwrap();
    common::jobs(&app).await;
    assert_eq!(answers::expand_waiting(&app).await.unwrap(), 0);
    let waiting = answers::waiting(&app).await.unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].answer, later);
    assert_eq!(expanded(&stand), 2);
    model::change(
        &app,
        ModelIn {
            key: Some(KEY.into()),
            ..ModelIn::default()
        },
    )
    .await
    .unwrap();
    model_works(&app).await;
    assert_eq!(expanded(&stand), 3);
    assert!(answers::waiting(&app).await.unwrap().is_empty());
    let kept = rules(&app).await;
    assert_eq!(kept.len(), 3);
    assert_eq!(kept[0].said, later);
}
