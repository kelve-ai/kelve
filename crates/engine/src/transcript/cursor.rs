//! Cursor's agent transcripts: `~/.cursor/projects/<folder>/
//! agent-transcripts/<conversation>/<conversation>.jsonl`, a message a
//! line (`{role, message: {content: [...]}}`), its blocks `text` and
//! `tool_use`. Not in Cursor's docs: as its staff described them on its
//! forum, and as seen in its files on this computer, 13 November 2026.
//! They hold no tool results, reasoning, ids or times, so a call's end
//! isn't known, and nothing is read from a time on but the whole.

use super::*;

impl Reader {
    /// A line of a Cursor transcript.
    pub(super) fn cursor(&mut self, v: &Value) {
        let blocks = v.pointer("/message/content").and_then(Value::as_array);
        match v.get("role").and_then(Value::as_str) {
            Some("user") => {
                let said: Vec<&str> = blocks
                    .into_iter()
                    .flatten()
                    .filter_map(|b| b.get("text").and_then(Value::as_str))
                    .collect();
                self.prompt(None, &said.join("\n"));
            }
            Some("assistant") => {
                for b in blocks.into_iter().flatten() {
                    match b.get("type").and_then(Value::as_str) {
                        Some("text") => {
                            if let Some(t) = b.get("text").and_then(Value::as_str) {
                                self.said(Kind::Words, None, t);
                            }
                        }
                        // An MCP tool comes as `CallDynamicTool`, its
                        // server and tool named inside (seen in agent
                        // 2026.11.13): kelve's reads as asking kelve.
                        Some("tool_use")
                            if b.get("name").and_then(Value::as_str) == Some("CallDynamicTool") =>
                        {
                            let input = b.get("input").unwrap_or(&Value::Null);
                            let name = format!(
                                "mcp__{}__{}",
                                input
                                    .get("namespace")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default(),
                                input
                                    .get("toolName")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                            );
                            self.call(
                                None,
                                None,
                                Some(&name),
                                input.get("arguments").unwrap_or(&Value::Null),
                            );
                        }
                        Some("tool_use") => self.call(
                            None,
                            None,
                            b.get("name").and_then(Value::as_str),
                            b.get("input").unwrap_or(&Value::Null),
                        ),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}
