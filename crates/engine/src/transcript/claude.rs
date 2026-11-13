//! Claude Code's transcript: a JSONL file a session, a line a block
//! (`user`, `assistant`, and lines of its own), each subagent's in a file
//! of its own beside it. Its docs call the form internal; what's read here
//! was seen in its files on this computer, 13 November 2026.

use super::*;

impl Reader {
    /// A line of Claude Code's transcript: `user` and `assistant` lines,
    /// their `message.content` a string or blocks (`text`, `thinking`,
    /// `tool_use`, `tool_result`). Subagents' lines, kelve's own reminders
    /// (`isMeta`) and the rest are skipped; a compaction's summary is a
    /// compaction.
    pub(super) fn claude(&mut self, v: &Value) {
        let at = at_of(v);
        let flag = |k: &str| v.get(k).and_then(Value::as_bool) == Some(true);
        if (flag("isSidechain") && !self.subagent) || flag("isMeta") {
            return;
        }
        if let Some(cwd) = v.get("cwd").and_then(Value::as_str) {
            self.cwd = Some(cwd.to_string());
        }
        // The result of a call that started a subagent names it.
        if let Some(agent) = v
            .get("toolUseResult")
            .and_then(|r| r.get("agentId"))
            .and_then(Value::as_str)
            && let Some(call) = v
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .find_map(|b| b.get("tool_use_id").and_then(Value::as_str))
        {
            self.links.insert(agent.to_string(), call.to_string());
        }
        if flag("isCompactSummary") {
            self.push(Event {
                kind: Some(Kind::Compacted),
                at,
                ..Event::default()
            });
            return;
        }
        let Some(content) = v.get("message").and_then(|m| m.get("content")) else {
            return;
        };
        match v.get("type").and_then(Value::as_str) {
            Some("user") => match content {
                Value::String(s) => self.prompt(at, s),
                Value::Array(blocks) => {
                    let mut said = Vec::new();
                    for b in blocks {
                        match b.get("type").and_then(Value::as_str) {
                            Some("text") => {
                                said.extend(b.get("text").and_then(Value::as_str));
                            }
                            Some("tool_result") => self.result(
                                b.get("tool_use_id").and_then(Value::as_str),
                                b.get("is_error").and_then(Value::as_bool) == Some(true),
                                b.get("content").unwrap_or(&Value::Null),
                            ),
                            _ => {}
                        }
                    }
                    if !said.is_empty() {
                        self.prompt(at, &said.join("\n"));
                    }
                }
                _ => {}
            },
            Some("assistant") => {
                for b in content.as_array().into_iter().flatten() {
                    match b.get("type").and_then(Value::as_str) {
                        Some("text") => {
                            if let Some(t) = b.get("text").and_then(Value::as_str) {
                                self.said(Kind::Words, at, t);
                            }
                        }
                        Some("thinking") => {
                            if let Some(t) = b.get("thinking").and_then(Value::as_str) {
                                self.said(Kind::Reasoning, at, t);
                            }
                        }
                        Some("tool_use") => {
                            let (id, name) = (
                                b.get("id").and_then(Value::as_str),
                                b.get("name").and_then(Value::as_str),
                            );
                            let given = b.get("input").unwrap_or(&Value::Null);
                            if let (Some(id), Some(name)) = (id, name)
                                && STARTS_SUBAGENT.contains(&name)
                            {
                                let field = |k: &str| {
                                    given.get(k).and_then(Value::as_str).map(str::to_string)
                                };
                                self.briefs.insert(
                                    id.to_string(),
                                    (
                                        field("description").unwrap_or_default(),
                                        field("subagent_type"),
                                    ),
                                );
                            }
                            self.call(at, id, name, given);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}
