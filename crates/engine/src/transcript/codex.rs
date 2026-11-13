//! Codex's rollout files: `{timestamp, type, payload}` a line, as its
//! source writes them (github.com/openai/codex, `rollout/`), read 13
//! November 2026. Rollouts older than a week are compressed, and aren't
//! read.

use super::*;

impl Reader {
    /// A line of a Codex rollout: `{timestamp, type, payload}`. The
    /// person's messages from `event_msg` `user_message`, which has only
    /// what they typed; the agent's words, reasoning summaries and tool
    /// calls and their output from `response_item`; `compacted`.
    pub(super) fn codex(&mut self, v: &Value) {
        let at = at_of(v);
        let Some(p) = v.get("payload") else {
            return;
        };
        let str_of = |k: &str| p.get(k).and_then(Value::as_str);
        match (v.get("type").and_then(Value::as_str), str_of("type")) {
            (Some("turn_context"), _) => {
                if let Some(cwd) = str_of("cwd") {
                    self.cwd = Some(cwd.to_string());
                }
            }
            (Some("compacted"), _) => self.push(Event {
                kind: Some(Kind::Compacted),
                at,
                ..Event::default()
            }),
            (Some("event_msg"), Some("user_message")) => {
                if let Some(t) = str_of("message") {
                    self.prompt(at, t);
                }
            }
            (Some("response_item"), Some("message")) if str_of("role") == Some("assistant") => {
                let said: Vec<&str> = p
                    .get("content")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c.get("text").and_then(Value::as_str))
                    .collect();
                self.said(Kind::Words, at, &said.join("\n"));
            }
            (Some("response_item"), Some("reasoning")) => {
                let said: Vec<&str> = p
                    .get("summary")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c.get("text").and_then(Value::as_str))
                    .collect();
                self.said(Kind::Reasoning, at, &said.join("\n"));
            }
            (Some("response_item"), Some("function_call")) => self.call(
                at,
                str_of("call_id"),
                str_of("name"),
                p.get("arguments").unwrap_or(&Value::Null),
            ),
            (Some("response_item"), Some("custom_tool_call")) => self.call(
                at,
                str_of("call_id"),
                str_of("name"),
                p.get("input").unwrap_or(&Value::Null),
            ),
            (Some("response_item"), Some("local_shell_call")) => self.call(
                at,
                str_of("call_id"),
                Some("shell"),
                p.get("action").unwrap_or(&Value::Null),
            ),
            (Some("response_item"), Some("function_call_output" | "custom_tool_call_output")) => {
                let output = p.get("output").unwrap_or(&Value::Null);
                self.result(
                    str_of("call_id"),
                    codex_failed(output),
                    &codex_output(output),
                );
            }
            _ => {}
        }
    }
}

/// What a Codex tool's output says, as text: its `content`, or the
/// `output` in a shell's JSON, or itself.
fn codex_output(output: &Value) -> Value {
    match output {
        Value::Object(o) => o.get("content").cloned().unwrap_or(Value::Null),
        Value::String(s) => match serde_json::from_str::<Value>(s) {
            Ok(Value::Object(o)) => o.get("output").cloned().unwrap_or_else(|| output.clone()),
            _ => output.clone(),
        },
        other => other.clone(),
    }
}

/// Whether a Codex tool's output says it failed: `success: false`, a
/// shell's non-zero `exit_code`, or "Exit code: N" with N not 0.
fn codex_failed(output: &Value) -> bool {
    let parsed = match output {
        Value::String(s) => serde_json::from_str::<Value>(s).unwrap_or(Value::Null),
        other => other.clone(),
    };
    if parsed.get("success").and_then(Value::as_bool) == Some(false) {
        return true;
    }
    if let Some(code) = parsed
        .get("metadata")
        .and_then(|m| m.get("exit_code"))
        .and_then(Value::as_i64)
    {
        return code != 0;
    }
    let (_, said) = result_text(&codex_output(output));
    said.lines()
        .take(3)
        .find_map(|l| l.trim().strip_prefix("Exit code:"))
        .and_then(|n| n.trim().parse::<i64>().ok())
        .is_some_and(|n| n != 0)
}
