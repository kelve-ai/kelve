//! The server's tests' stand-in for kelve's model: both providers'
//! endpoints, answering each of kelve's jobs in its shape, with the words in
//! `web/e2e/model-answers.json`, as the end-to-end tests' stand-in
//! (`web/e2e/model.ts`) does. No test reaches a real provider.

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use std::collections::VecDeque;
use std::sync::{Arc, LazyLock, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

static ANSWERS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../web/e2e/model-answers.json")).unwrap()
});

/// The stand-in, as the tests see it.
#[derive(Clone, Default)]
pub struct Model {
    /// The jobs it was asked, by name, in order.
    pub jobs: Arc<Mutex<Vec<String>>>,
    /// Each job's material, as it was sent.
    pub sent: Arc<Mutex<Vec<Value>>>,
    /// The statuses it answers with next, before it answers as it should.
    pub next: Arc<Mutex<VecDeque<u16>>>,
}

impl Model {
    pub fn jobs(&self) -> Vec<String> {
        self.jobs.lock().unwrap().clone()
    }

    pub fn sent(&self) -> Vec<Value> {
        self.sent.lock().unwrap().clone()
    }

    pub fn say(&self, status: u16) {
        self.next.lock().unwrap().push_back(status);
    }
}

/// The job's name and its material, from kelve's one message.
fn material(text: &str) -> (String, Value) {
    let job = text
        .split("<material kind=\"")
        .nth(1)
        .and_then(|r| r.split('@').next())
        .unwrap_or_default()
        .to_string();
    let start = text.find(">\n").map_or(0, |i| i + 2);
    let end = text.rfind("\n</material>").unwrap_or(text.len());
    let body =
        serde_json::from_str(text.get(start..end).unwrap_or_default()).unwrap_or(Value::Null);
    (job, body)
}

/// A line with the same cue as one they have replaces it, or is the same.
fn against(when: &str, act: &str, lines: &Value) -> (i64, i64) {
    let found = lines.as_array().into_iter().flatten().find(|l| {
        l["sentence"]
            .as_str()
            .is_some_and(|s| s.starts_with(&format!("When {when},")))
    });
    match found {
        Some(l)
            if l["sentence"]
                .as_str()
                .unwrap_or_default()
                .contains(&format!(", {act}, ")) =>
        {
            (l["number"].as_i64().unwrap_or_default(), 0)
        }
        Some(l) => (0, l["number"].as_i64().unwrap_or_default()),
        None => (0, 0),
    }
}

/// Their flow's lines, by number, from the material's numbered flow.
fn flow_lines(m: &Value) -> Vec<(u64, String)> {
    m["flow"]
        .as_str()
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (n, text) = l.trim_start().split_once("  ")?;
            Some((n.trim().parse().ok()?, text.trim().to_string()))
        })
        .collect()
}

fn learn(m: &Value) -> Value {
    let lines = flow_lines(m);
    let text = |n: u64| {
        lines
            .iter()
            .find(|(k, _)| *k == n)
            .map_or("", |(_, t)| t.as_str())
    };
    let at: Vec<(u64, Vec<String>)> = m["at"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| {
            let moments = a["moments"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
            (a["line"].as_u64().unwrap_or_default(), moments)
        })
        .collect();
    let mut kept: Vec<Value> = Vec::new();
    let mut cues: Vec<&str> = Vec::new();
    let mut taken: Vec<u64> = Vec::new();
    for r in ANSWERS["learn"].as_array().into_iter().flatten() {
        let when = r["when"].as_str().unwrap_or_default();
        let moment = r["moment"].as_str().unwrap_or_default();
        let step = r["step"].as_str();
        let found: Vec<u64> = at
            .iter()
            .filter(|(_, ms)| ms.iter().any(|x| x == moment))
            .map(|(n, _)| *n)
            .filter(|n| step.is_none_or(|s| text(*n).starts_with(s)))
            .collect();
        // Only what's on lines of theirs, where the material says which.
        let theirs = m["theirs"]
            .as_array()
            .map(|t| t.iter().filter_map(Value::as_u64).collect::<Vec<u64>>());
        let mine = theirs
            .as_ref()
            .is_none_or(|t| found.iter().any(|n| t.contains(n)));
        if found.is_empty() || !mine || cues.contains(&when) {
            continue;
        }
        cues.push(when);
        taken.extend(&found);
        let act = r["act"].as_str().unwrap_or_default();
        let reason = if r["reason"] == true {
            found
                .iter()
                .find_map(|n| text(*n).split_once("# ").map(|(_, r)| r.trim().to_string()))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let (same, replaces) = against(when, act, &m["lines"]);
        kept.push(if same != 0 {
            json!({ "lines": found, "is": "same", "number": same, "moments": r["moments"] })
        } else {
            json!({
                "lines": found, "when": when, "act": act, "rather": r["rather"], "unless": "",
                "reason": reason, "trait": r["trait"], "moments": r["moments"],
                "is": if replaces != 0 { "replaces" } else { "new" }, "number": replaces,
            })
        });
    }
    let left: Vec<Value> = lines
        .iter()
        .filter(|(n, t)| {
            !taken.contains(n) && ["read ", "edit ", "run "].iter().any(|v| t.starts_with(v))
        })
        .map(|(n, t)| json!({ "lines": [n], "what": t }))
        .collect();
    json!({ "kept": kept, "left": left })
}

fn instead(m: &Value) -> Value {
    let a = &ANSWERS["instead"];
    let moments = match m["at"].as_array() {
        Some(at) if !at.is_empty() => json!(at),
        _ => json!(["text"]),
    };
    let (same, replaces) = against(
        a["when"].as_str().unwrap_or_default(),
        a["act"].as_str().unwrap_or_default(),
        &m["lines"],
    );
    if same != 0 {
        return json!({ "is": "same", "number": same, "moments": moments });
    }
    json!({
        "when": a["when"], "act": a["act"], "rather": a["rather"], "unless": "", "reason": "",
        "trait": a["trait"], "last": a["last"], "moments": moments,
        "is": if replaces != 0 { "replaces" } else { "new" }, "number": replaces,
    })
}

fn moments(m: &Value) -> Value {
    let a = &ANSWERS["moments"];
    let lines: Vec<Value> = m["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| {
            json!({
                "line": l["number"], "situations": a["situations"],
                "fires": a["fires"], "not": a["not"],
            })
        })
        .collect();
    json!({ "lines": lines })
}

fn character(m: &Value) -> Value {
    let a = &ANSWERS["character"];
    let by_words: Vec<&str> = m["byWords"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let keys: Vec<Value> = m["answers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|k| {
            let key = k["key"].as_str().unwrap_or_default();
            let mut out = json!({ "key": key, "phrases": a["phrases"] });
            if by_words.contains(&key) {
                let you = |t: &Value| json!({ "voice": "you", "text": t });
                out["fires"] = a[key].as_array().into_iter().flatten().map(you).collect();
                out["not"] = a["not"].as_array().into_iter().flatten().map(you).collect();
            }
            out
        })
        .collect();
    json!({ "core": a["core"], "keys": keys })
}

/// The answer to a job, in its shape.
pub fn answer(job: &str, m: &Value) -> Value {
    match job {
        "learn" => learn(m),
        "instead" => instead(m),
        "moments" => moments(m),
        "character" => character(m),
        "look" => ANSWERS["look"].clone(),
        "twin" => ANSWERS["twin"].clone(),
        "alone" => {
            let t = &m["task"];
            json!({ "flow": format!(
                "read {}\nask {}: what do you need, exactly?\nsay: Done. Here is what I changed, and what I didn't check.",
                t["files"][0].as_str().unwrap_or("README.md"),
                t["who"].as_str().unwrap_or("Sam"),
            ) })
        }
        _ => json!({}),
    }
}

async fn respond(
    State(m): State<Model>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let key = headers
        .get("x-api-key")
        .or_else(|| headers.get("authorization"))
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if key.is_empty() || key.contains("wrong") {
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(json!({ "type": "error" })),
        )
            .into_response();
    }
    if let Some(s) = m.next.lock().unwrap().pop_front() {
        return (
            StatusCode::from_u16(s).unwrap(),
            [("retry-after", "0")],
            axum::Json(json!({ "type": "error", "error": { "type": "busy" } })),
        )
            .into_response();
    }
    let path = uri.path();
    if method == Method::GET
        && let Some(id) = path.strip_prefix("/v1/models/")
    {
        return axum::Json(json!({ "id": id, "type": "model" })).into_response();
    }
    let b: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let (text, openai) = match path {
        "/v1/messages" => (
            b["messages"][0]["content"].as_str().unwrap_or_default(),
            false,
        ),
        "/v1/responses" => (b["input"][0]["content"].as_str().unwrap_or_default(), true),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let (job, material) = material(text);
    m.jobs.lock().unwrap().push(job.clone());
    m.sent.lock().unwrap().push(material.clone());
    let text = answer(&job, &material).to_string();
    let usage = json!({ "input_tokens": 10, "output_tokens": 10 });
    if openai {
        axum::Json(
            json!({ "model": b["model"], "status": "completed", "output": [
            { "type": "message", "content": [{ "type": "output_text", "text": text }] }
        ], "usage": usage }),
        )
        .into_response()
    } else {
        axum::Json(json!({ "model": b["model"], "stop_reason": "end_turn",
            "content": [{ "type": "text", "text": text }], "usage": usage }))
        .into_response()
    }
}

/// Starts the stand-in on a port of its own: it, and where it is.
pub async fn start() -> (Model, String) {
    let model = Model::default();
    let router = Router::new().fallback(respond).with_state(model.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (model, url)
}
