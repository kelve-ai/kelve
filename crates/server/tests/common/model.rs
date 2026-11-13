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

fn learn(m: &Value) -> Value {
    let mut kept: Vec<String> = Vec::new();
    let answers: Vec<Value> = m["partings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let n = p["number"].clone();
            let cue = p["cue"].as_str().unwrap_or_default().to_lowercase();
            let theirs = p["theirs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" / ")
                .to_lowercase();
            let rule = ANSWERS["learn"].as_array().into_iter().flatten().find(|r| {
                cue.contains(r["cue"].as_str().unwrap_or_default())
                    && r["theirs"].as_str().is_none_or(|t| theirs.contains(t))
            });
            let Some(r) = rule else {
                return json!({ "parting": n, "is": "order" });
            };
            let when = r["when"].as_str().unwrap_or_default();
            if kept.iter().any(|k| k == when) {
                return json!({ "parting": n, "is": "order" });
            }
            kept.push(when.to_string());
            let act = r["act"].as_str().unwrap_or_default();
            let (same, replaces) = against(when, act, &m["lines"]);
            if same != 0 {
                return json!({ "parting": n, "is": "same", "same": same });
            }
            json!({
                "parting": n, "is": "line", "when": when, "act": act, "rather": r["rather"],
                "unless": "",
                "reason": if r["reason"] == true { p["reason"][0].as_str().unwrap_or_default() } else { "" },
                "trait": r["trait"], "replaces": replaces,
            })
        })
        .collect();
    json!({ "answers": answers })
}

fn instead(m: &Value) -> Value {
    let a = &ANSWERS["instead"];
    let (same, replaces) = against(
        a["when"].as_str().unwrap_or_default(),
        a["act"].as_str().unwrap_or_default(),
        &m["lines"],
    );
    if same != 0 {
        return json!({ "parting": 0, "is": "same", "same": same });
    }
    json!({
        "parting": 0, "is": "line", "when": a["when"], "act": a["act"], "rather": a["rather"],
        "unless": "", "reason": "", "trait": a["trait"], "last": a["last"], "replaces": replaces,
    })
}

/// The answer to a job, in its shape.
pub fn answer(job: &str, m: &Value) -> Value {
    match job {
        "learn" => learn(m),
        "instead" => instead(m),
        "situations" => {
            let lines: Vec<Value> = m["lines"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|l| {
                    let s = l["sentence"].as_str().unwrap_or_default();
                    let tests = s.contains(" test");
                    json!({
                        "line": l["number"],
                        "files": if tests { json!(["tests/**"]) } else { json!([]) },
                        "tool": "",
                        "command": if tests { r"\btest\b" } else { "" },
                        "situations": ANSWERS["situations"],
                    })
                })
                .collect();
            json!({ "lines": lines })
        }
        "look" => ANSWERS["look"].clone(),
        "voice" => ANSWERS["voice"].clone(),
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
