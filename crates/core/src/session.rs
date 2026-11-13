//! What happened in a session of the person's agent, event by event, as
//! kelve's hook keeps it in the session log and as the agent's own
//! transcript has it (`engine::transcript`): the person's messages, each
//! tool call and how it ended, the agent's words and reasoning summaries,
//! and the subagents it started. The person's words are read without the
//! agent's harness markup, and an error's first lines are kept, with
//! secrets stripped. No IO.

use serde::{Deserialize, Serialize};

use crate::redact::redact;
use crate::text::clip;

/// What an event is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The person's message.
    Prompt,
    /// A tool call, and how it ended when that's known.
    Tool,
    /// The agent's words between tool calls, from its transcript.
    Words,
    /// A summary of the agent's reasoning, where its transcript has one.
    Reasoning,
    /// A subagent started, with its brief or its kind.
    Subagent,
    /// The agent's turn ended, with its last message when the hook gave it.
    TurnEnd,
    /// The agent compacted its conversation.
    Compacted,
}

impl Kind {
    /// As the session log keeps it: `prompt`, `tool`, `words`,
    /// `reasoning`, `subagent`, `turn_end`, `compacted`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Prompt => "prompt",
            Kind::Tool => "tool",
            Kind::Words => "words",
            Kind::Reasoning => "reasoning",
            Kind::Subagent => "subagent",
            Kind::TurnEnd => "turn_end",
            Kind::Compacted => "compacted",
        }
    }

    pub fn parse(name: &str) -> Option<Kind> {
        Some(match name {
            "prompt" => Kind::Prompt,
            "tool" => Kind::Tool,
            "words" => Kind::Words,
            "reasoning" => Kind::Reasoning,
            "subagent" => Kind::Subagent,
            "turn_end" => Kind::TurnEnd,
            "compacted" => Kind::Compacted,
            _ => return None,
        })
    }
}

/// How a tool call ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ended {
    Ok,
    Failed,
}

impl Ended {
    pub fn name(self) -> &'static str {
        match self {
            Ended::Ok => "ok",
            Ended::Failed => "failed",
        }
    }

    pub fn parse(name: &str) -> Option<Ended> {
        match name {
            "ok" => Some(Ended::Ok),
            "failed" => Some(Ended::Failed),
            _ => None,
        }
    }
}

/// One thing that happened in a session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub kind: Option<Kind>,
    /// When, in milliseconds since 1970, when it's known.
    pub at: Option<i64>,
    /// The tool call's id, as the agent names it, to tell the same call in
    /// the log and the transcript.
    pub call: Option<String>,
    /// The tool's name.
    pub tool: Option<String>,
    /// What the tool was given, as text: usually JSON.
    pub input: Option<String>,
    pub ended: Option<Ended>,
    /// How much the tool's result held, in characters.
    pub size: Option<i64>,
    /// The first lines of what a failed call said.
    pub error: Option<String>,
    /// The person's message, the agent's words or reasoning, or its last
    /// message as its turn ended.
    pub text: Option<String>,
    /// Where the agent was working as it happened, as its hook or its
    /// transcript said.
    #[serde(default)]
    pub cwd: Option<String>,
    /// The subagent it happened in, by the agent's id for it; None for the
    /// session's own events.
    #[serde(default)]
    pub by: Option<String>,
}

impl Event {
    /// An event of this kind, with this text.
    pub fn said(kind: Kind, at: Option<i64>, text: &str) -> Event {
        Event {
            kind: Some(kind),
            at,
            text: Some(text.to_string()),
            ..Event::default()
        }
    }
}

/// A subagent the session started: its own events carry its id in `by`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subagent {
    /// The agent's id for it.
    pub id: String,
    /// What it was asked to do, in a few words, as the session described
    /// it.
    #[serde(default)]
    pub description: String,
    /// Its type, as the agent names it: `Explore`.
    #[serde(default)]
    pub kind: Option<String>,
    /// The tool call that started it, in the session or in another
    /// subagent.
    #[serde(default)]
    pub call: Option<String>,
}

/// The agent's latest words and reasoning summaries, oldest first: those
/// just before the tool calls that ended its last step, or at the end, in
/// a session's events in order. What a line between steps is matched
/// against.
pub fn latest(events: &[Event]) -> Option<String> {
    let mut said: Vec<&str> = events
        .iter()
        .rev()
        .skip_while(|e| e.kind == Some(Kind::Tool))
        .take_while(|e| matches!(e.kind, Some(Kind::Words | Kind::Reasoning)))
        .filter_map(|e| e.text.as_deref())
        .collect();
    said.reverse();
    let said = said.join("\n");
    (!said.trim().is_empty()).then_some(said)
}

/// The most of a failed call's error that's kept, in characters.
pub const ERROR: usize = 300;

/// How many lines of a failed call's error are kept.
pub const ERROR_LINES: usize = 5;

/// The first lines of an error, on one line, clipped.
pub fn error_lines(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(ERROR_LINES)
        .collect();
    clean(&lines.join(" / "), ERROR)
}

/// Clean text: secrets stripped, then clipped.
fn clean(text: &str, max: usize) -> String {
    clip(redact(text).trim(), max)
}

// ---------------------------------------------------------------- the person's words

/// Wrappers the agent's own app puts around what it adds to a message, by
/// tag: dropped whole, with what's inside.
const DROPPED: [&str; 17] = [
    "system-reminder",
    "local-command-stdout",
    "local-command-stderr",
    "local-command-caveat",
    "command-message",
    "user-prompt-submit-hook",
    "bash-stdout",
    "bash-stderr",
    "task-notification",
    "ide_opened_file",
    "ide_selection",
    "environment_context",
    "user_instructions",
    "persisted-output",
    "timestamp",
    "attached_files",
    "uploaded_documents",
];

/// Wrappers around the person's own words: the tags go, the words stay.
const UNWRAPPED: [&str; 4] = ["command-name", "command-args", "bash-input", "user_query"];

/// The person's message as they said it: the agent's harness markup taken
/// out (reminders, command and hook wrappers and their output), the
/// person's own words left, and "(pasted text)" where they pasted
/// something in. Its runs of blank lines made one.
pub fn said(text: &str) -> String {
    let mut t = text.to_string();
    // A paste, whole or as a reference.
    t = cut_tag(&t, "pasted_content", Some("(pasted text)"));
    for tag in DROPPED {
        t = cut_tag(&t, tag, None);
    }
    t = t.replace(
        "</command-name>\n<command-args>",
        "</command-name><command-args>",
    );
    for tag in UNWRAPPED {
        t = t
            .replace(&format!("<{tag}>"), "")
            .replace(&format!("</{tag}>"), " ");
    }
    let mut out: Vec<&str> = Vec::new();
    for l in t.lines().map(str::trim_end) {
        if l.trim().is_empty() && out.last().is_none_or(|p| p.trim().is_empty()) {
            continue;
        }
        out.push(l);
    }
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    out.join("\n").trim().to_string()
}

/// Text with each `<tag …>…</tag>`, and each `<tag …/>`, taken out, or put
/// in place of by `with`. An opening tag never closed is taken out alone.
fn cut_tag(text: &str, tag: &str, with: Option<&str>) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        // `<pasted_content_x` is another tag.
        if !after.starts_with(['>', ' ', '/', '\n', '\t']) {
            out.push_str(&rest[..i + open.len()]);
            rest = after;
            continue;
        }
        out.push_str(&rest[..i]);
        let Some(end) = after.find('>') else {
            rest = "";
            break;
        };
        let self_closing = after[..end].ends_with('/');
        let mut next = &after[end + 1..];
        if !self_closing && let Some(c) = next.find(&close) {
            next = &next[c + close.len()..];
        }
        if let Some(w) = with {
            if !out.is_empty() && !out.ends_with(char::is_whitespace) {
                out.push(' ');
            }
            out.push_str(w);
            if !next.is_empty() && !next.starts_with(char::is_whitespace) {
                out.push(' ');
            }
        }
        rest = next;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_and_endings_read_back_as_they_are_kept() {
        for k in [
            Kind::Prompt,
            Kind::Tool,
            Kind::Words,
            Kind::Reasoning,
            Kind::Subagent,
            Kind::TurnEnd,
            Kind::Compacted,
        ] {
            assert_eq!(Kind::parse(k.name()), Some(k));
        }
        assert_eq!(Kind::parse("other"), None);
        assert_eq!(Ended::parse(Ended::Failed.name()), Some(Ended::Failed));
        assert_eq!(Ended::parse("?"), None);
    }

    #[test]
    fn the_persons_words_are_shown_without_the_harness_markup() {
        assert_eq!(
            said(
                "Fix the retry.\n<pasted_content id=\"3\">a long log\nmore</pasted_content>\nThen test it."
            ),
            "Fix the retry.\n(pasted text)\nThen test it."
        );
        assert_eq!(
            said("Look at <pasted_content id=\"1\"/> please"),
            "Look at (pasted text) please"
        );
        assert_eq!(
            said("<system-reminder>Be careful.</system-reminder>Add tests"),
            "Add tests"
        );
        assert_eq!(
            said(
                "<command-message>review</command-message>\n<command-name>/review</command-name>\n<command-args>the export</command-args>"
            ),
            "/review the export"
        );
        assert_eq!(said("<local-command-stdout>ok</local-command-stdout>"), "");
        // Someone's own angle brackets stay.
        assert_eq!(said("Use Vec<String> here"), "Use Vec<String> here");
        // An unclosed paste takes nothing after its tag with it.
        assert_eq!(said("A <pasted_content id=2> b"), "A (pasted text) b");
    }

    #[test]
    fn an_errors_first_lines_are_kept_on_one_line_without_secrets() {
        let e = error_lines(
            "\n  error: it failed\n\nkey sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123\nthird\nfourth\nfifth\nsixth",
        );
        assert!(e.starts_with("error: it failed / key "), "{e}");
        assert!(!e.contains("abcdefghijklmnop"), "{e}");
        assert!(!e.contains("sixth"), "{e}");
    }
}
