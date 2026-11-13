//! Copilot CLI's sessions: `~/.copilot/session-state/<session>/
//! events.jsonl`, an event a line (`{id, timestamp, parentId, agentId,
//! type, data}`). Where they are is in its config folder's reference
//! (docs.github.com/en/copilot/reference/copilot-cli-reference/
//! cli-config-dir-reference); each event's form is its SDK's streaming
//! events (/copilot-sdk/features/streaming-events), which the file is
//! taken to share; read 13 November 2026.

use super::*;

impl Reader {
    /// A line of a Copilot CLI session.
    pub(super) fn copilot(&mut self, v: &Value) {
        let at = at_of(v);
        let d = v.get("data").unwrap_or(&Value::Null);
        let str_of = |k: &str| d.get(k).and_then(Value::as_str);
        let by = v.get("agentId").and_then(Value::as_str).map(str::to_string);
        let before = self.out.len();
        match v.get("type").and_then(Value::as_str) {
            Some("user.message") => {
                if let Some(t) = str_of("content") {
                    self.prompt(at, t);
                }
            }
            Some("assistant.reasoning") => {
                if let Some(t) = str_of("content") {
                    self.said(Kind::Reasoning, at, t);
                }
            }
            Some("assistant.message") => {
                if let Some(t) = str_of("reasoningText") {
                    self.said(Kind::Reasoning, at, t);
                }
                if let Some(t) = str_of("content") {
                    self.said(Kind::Words, at, t);
                }
            }
            Some("tool.execution_start") => self.call(
                at,
                str_of("toolCallId"),
                str_of("toolName"),
                d.get("arguments").unwrap_or(&Value::Null),
            ),
            Some("tool.execution_complete") => {
                let failed = d.get("success").and_then(Value::as_bool) == Some(false);
                let shown = d
                    .get("error")
                    .filter(|e| !e.is_null())
                    .map(|e| e.get("message").unwrap_or(e))
                    .or_else(|| d.get("result").map(|r| r.get("content").unwrap_or(r)))
                    .unwrap_or(&Value::Null);
                self.result(str_of("toolCallId"), failed, shown);
            }
            _ => {}
        }
        // A subagent's events carry its id.
        for e in &mut self.out[before..] {
            e.by.clone_from(&by);
        }
    }
}
