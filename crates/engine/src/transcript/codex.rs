//! Codex's rollout files: `{timestamp, type, payload}` a line, as its
//! source writes them (github.com/openai/codex, `rollout/`), read 13
//! November 2026. Rollouts older than a week are compressed, and aren't
//! read. From Codex 0.169 (seen 16 November 2026) the model calls one
//! tool, `exec`, with JavaScript that calls the real ones, so its
//! `response_item` lines say only "exec"; what happened is in
//! `event_msg` `item_completed` items, whose ids (`exec-…`) are the ones
//! its hooks give as `tool_use_id`. A rollout with items is read from
//! them alone.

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
        if v.get("type").and_then(Value::as_str) == Some("event_msg")
            && str_of("type") == Some("item_completed")
        {
            self.items_now();
            if let Some(item) = p.get("item") {
                self.codex_item(at, item);
            }
            return;
        }
        let before = self.out.len();
        let older = |r: &mut Self| {
            if !r.items {
                r.older.extend(before..r.out.len());
            }
        };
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
            _ if self.items => {}
            _ => {
                self.codex_older(at, v, p);
                older(self);
            }
        }
    }

    /// An `item_completed` item: the person's words, the agent's words and
    /// reasoning, a command and how it ended, each file changed, and an
    /// MCP tool call. kelve's own words (`HookPrompt`) are left out: the
    /// log places them from what kelve gave.
    fn codex_item(&mut self, at: Option<i64>, item: &Value) {
        let str_of = |k: &str| item.get(k).and_then(Value::as_str);
        let texts = |k: &str| -> String {
            item.get(k)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|c| c.get("text").and_then(Value::as_str).or_else(|| c.as_str()))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let id = str_of("id");
        match str_of("type") {
            Some("UserMessage") => self.prompt(at, &texts("content")),
            Some("AgentMessage") => self.said(Kind::Words, at, &texts("content")),
            Some("Reasoning") => self.said(Kind::Reasoning, at, &texts("summary_text")),
            Some("CommandExecution") => {
                let command = match item.get("command") {
                    Some(Value::Array(parts)) => {
                        let parts: Vec<&str> = parts.iter().filter_map(Value::as_str).collect();
                        match parts.as_slice() {
                            [shell, flag, command]
                                if shell.ends_with("sh") && flag.starts_with('-') =>
                            {
                                (*command).to_string()
                            }
                            _ => parts.join(" "),
                        }
                    }
                    Some(Value::String(s)) => s.clone(),
                    _ => String::new(),
                };
                self.call(
                    at,
                    id,
                    Some("exec_command"),
                    &serde_json::json!({ "command": command }),
                );
                let failed = item
                    .get("exit_code")
                    .and_then(Value::as_i64)
                    .is_some_and(|c| c != 0)
                    || str_of("status") == Some("failed");
                let output = item
                    .get("aggregated_output")
                    .cloned()
                    .unwrap_or(Value::Null);
                self.result(id, failed, &output);
            }
            Some("FileChange") => {
                let changes = item.get("changes").and_then(Value::as_object);
                for (n, path) in changes.into_iter().flat_map(|c| c.keys()).enumerate() {
                    // The first change keeps the item's id, which its hook
                    // names; the rest are told apart.
                    let call = match (id, n) {
                        (Some(id), 0) => Some(id.to_string()),
                        (Some(id), n) => Some(format!("{id}#{n}")),
                        (None, _) => None,
                    };
                    self.call(
                        at,
                        call.as_deref(),
                        Some("apply_patch"),
                        &serde_json::json!({ "file_path": path }),
                    );
                    let failed = str_of("status") == Some("failed");
                    self.result(call.as_deref(), failed, &Value::Null);
                }
            }
            Some("McpToolCall") => {
                let name = format!(
                    "mcp__{}__{}",
                    str_of("server").unwrap_or_default(),
                    str_of("tool").unwrap_or_default()
                );
                self.call(
                    at,
                    id,
                    Some(&name),
                    item.get("arguments").unwrap_or(&Value::Null),
                );
                let result = item.get("result").cloned().unwrap_or(Value::Null);
                let failed = result.get("isError").and_then(Value::as_bool) == Some(true)
                    || str_of("status") == Some("failed");
                self.result(
                    id,
                    failed,
                    &result.get("content").cloned().unwrap_or(result.clone()),
                );
            }
            _ => {}
        }
    }

    /// A line of an older rollout, before its work was kept as items.
    fn codex_older(&mut self, at: Option<i64>, v: &Value, p: &Value) {
        let str_of = |k: &str| p.get(k).and_then(Value::as_str);
        match (v.get("type").and_then(Value::as_str), str_of("type")) {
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

/// The model a Codex session ran on, from its rollout's `turn_context`
/// (its `--json` stream doesn't name one): the last given.
pub fn codex_model(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    BufReader::new(file)
        .lines()
        .map_while(Result::ok)
        .filter_map(|l| serde_json::from_str::<Value>(&l).ok())
        .filter(|v| v.get("type").and_then(Value::as_str) == Some("turn_context"))
        .filter_map(|v| {
            v.pointer("/payload/model")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .last()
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
