//! Gemini CLI's sessions: JSONL in `~/.gemini/tmp/<project>/chats/`, a
//! line of the session's own, then a line a message, with lines that set,
//! patch or rewind what came before; before that, one JSON document with
//! its messages. As its source writes them (github.com/google-gemini/
//! gemini-cli, `chatRecordingService.ts`, `chatRecordingTypes.ts`), read
//! 13 November 2026: its docs give only where they are. A message from the
//! person is `user`; the agent's is `gemini`, with its tool calls, their
//! results and its thoughts on it.

use super::*;

impl Reader {
    /// A line of a Gemini CLI session, or a message of an older one.
    pub(super) fn gemini(&mut self, v: &Value) {
        // Rewound to a message: it and what followed are gone.
        if let Some(id) = v.get("$rewindTo").and_then(Value::as_str) {
            if let Some(&at) = self.begun.get(id) {
                self.out.truncate(at);
                self.calls.retain(|_, i| *i < at);
            }
            return;
        }
        let at = at_of(v);
        if let Some(id) = v.get("id").and_then(Value::as_str) {
            self.begun.insert(id.to_string(), self.out.len());
        }
        match v.get("type").and_then(Value::as_str) {
            Some("user") => {
                let said = parts_text(v.get("content"));
                self.prompt(at, &said);
            }
            Some("gemini") => {
                for thought in v
                    .get("thoughts")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let subject = thought
                        .get("subject")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let description = thought
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let said = match (subject.is_empty(), description.is_empty()) {
                        (false, false) => format!("{subject}: {description}"),
                        _ => format!("{subject}{description}"),
                    };
                    self.said(Kind::Reasoning, at, &said);
                }
                self.said(Kind::Words, at, &parts_text(v.get("content")));
                for call in v
                    .get("toolCalls")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let id = call.get("id").and_then(Value::as_str);
                    self.call(
                        at_of(call).or(at),
                        id,
                        call.get("name").and_then(Value::as_str),
                        call.get("args").unwrap_or(&Value::Null),
                    );
                    let status = call.get("status").and_then(Value::as_str);
                    if matches!(status, Some("success" | "error" | "cancelled")) {
                        let shown = call
                            .get("resultDisplay")
                            .filter(|d| d.is_string())
                            .or_else(|| call.get("result"))
                            .unwrap_or(&Value::Null);
                        self.result(id, status != Some("success"), shown);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The text of Gemini's parts: a string, or a list of parts, each with
/// `text`, thoughts left out.
pub(super) fn parts_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter(|p| p.get("thought").and_then(Value::as_bool) != Some(true))
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}
