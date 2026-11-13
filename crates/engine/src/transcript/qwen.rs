//! Qwen Code's sessions: JSONL in `~/.qwen/projects/<folder>/chats/`, a
//! chat record a line (`user`, `assistant`, `tool_result`, `system`), each
//! message in Gemini's form, as its source writes them (github.com/QwenLM/
//! qwen-code, `chatRecordingService.ts`), read 13 November 2026. A thought
//! is a part marked `thought`; a call, a `functionCall` part.

use super::gemini::parts_text;
use super::*;

impl Reader {
    /// A line of a Qwen Code session.
    pub(super) fn qwen(&mut self, v: &Value) {
        let at = at_of(v);
        if let Some(cwd) = v.get("cwd").and_then(Value::as_str) {
            self.cwd = Some(cwd.to_string());
        }
        let parts = v.pointer("/message/parts");
        match v.get("type").and_then(Value::as_str) {
            Some("user") => self.prompt(at, &parts_text(parts)),
            Some("assistant") => {
                for part in parts.and_then(Value::as_array).into_iter().flatten() {
                    if let Some(call) = part.get("functionCall") {
                        self.call(
                            at,
                            call.get("id").and_then(Value::as_str),
                            call.get("name").and_then(Value::as_str),
                            call.get("args").unwrap_or(&Value::Null),
                        );
                    } else if let Some(t) = part.get("text").and_then(Value::as_str) {
                        let kind = if part.get("thought").and_then(Value::as_bool) == Some(true) {
                            Kind::Reasoning
                        } else {
                            Kind::Words
                        };
                        self.said(kind, at, t);
                    }
                }
            }
            Some("tool_result") => {
                let result = v.get("toolCallResult").unwrap_or(&Value::Null);
                let id = result.get("callId").and_then(Value::as_str).or_else(|| {
                    parts
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .find_map(|p| p.pointer("/functionResponse/id").and_then(Value::as_str))
                });
                let error = result.get("error").filter(|e| !e.is_null());
                let failed = error.is_some()
                    || result.get("status").and_then(Value::as_str) == Some("error");
                let shown = error
                    .and_then(|e| e.get("message").or(Some(e)))
                    .or_else(|| result.get("resultDisplay"))
                    .unwrap_or(&Value::Null);
                self.result(id, failed, shown);
            }
            Some("system")
                if v.get("subtype")
                    .and_then(Value::as_str)
                    .is_some_and(|s| s.contains("compress")) =>
            {
                self.push(Event {
                    kind: Some(Kind::Compacted),
                    at,
                    ..Event::default()
                });
            }
            _ => {}
        }
    }
}
