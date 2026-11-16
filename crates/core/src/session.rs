//! What happened in a session of the person's agent, event by event, as
//! kelve's hook keeps it in the session log and as the agent's own
//! transcript has it (`engine::transcript`): the person's messages, each
//! tool call and how it ended, the agent's words and reasoning summaries,
//! and the subagents it started; and each event read as a line of a flow,
//! as the log shows a session (`as_flow`). The person's words are read
//! without the agent's harness markup, and an error's first lines are
//! kept, with secrets stripped. No IO.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::agents::Agent;
use crate::flow::Verb;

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

// ---------------------------------------------------------------- read as a flow

/// One event of a session read as a line of a flow, as the log shows it:
/// what it is (`you`, or the verb it reads as), the line itself, and what
/// came back, folded under it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FlowLine {
    /// `you` for the person's message; else the verb: `read`, `search`,
    /// `edit`, `run`, `hand`, `ask`, `plan`, `think` or `say`.
    pub kind: &'static str,
    /// The line, as a flow writes it: `read src/csv.rs`, `say: Done.`.
    pub text: String,
    /// What came back, or the rest of what was said, when there's more.
    pub back: Option<String>,
    pub failed: bool,
    pub at: Option<i64>,
    /// The tool call's id, as the agent names it.
    pub call: Option<String>,
}

/// The most of a line's own words shown on it; the rest is folded under it.
const LINE: usize = 240;
/// The most of what came back that's kept under a line.
const BACK: usize = 2_000;

/// A session's event as a line of a flow, its tools read as the agent's
/// adapter says (`agents::Agent::verb`), in the folder `cwd` the session
/// worked in (files under it are shown from it): None for what isn't a
/// line, such as a compaction, or the person's message with nothing left
/// once the harness's markup is out.
pub fn as_flow(e: &Event, agent: Option<Agent>, cwd: Option<&str>) -> Option<FlowLine> {
    let line = |kind: &'static str, text: String, back: Option<String>| FlowLine {
        kind,
        text,
        back,
        failed: e.ended == Some(Ended::Failed),
        at: e.at,
        call: e.call.clone(),
    };
    let words = || e.text.as_deref().unwrap_or_default().trim().to_string();
    match e.kind? {
        Kind::Prompt => {
            let said = said(&words());
            (!said.is_empty()).then(|| line("you", one_line(&said), more(&said)))
        }
        Kind::Words | Kind::TurnEnd => {
            let w = words();
            (!w.is_empty()).then(|| line("say", format!("say: {}", one_line(&w)), more(&w)))
        }
        Kind::Reasoning => {
            let w = words();
            (!w.is_empty()).then(|| line("think", format!("think: {}", one_line(&w)), more(&w)))
        }
        Kind::Compacted => None,
        Kind::Subagent => {
            let w = words();
            Some(line(
                "hand",
                format!(
                    "hand a helper: {}",
                    one_line(if w.is_empty() { "the work" } else { &w })
                ),
                more(&w),
            ))
        }
        Kind::Tool => {
            let tool = e.tool.as_deref().unwrap_or_default();
            let input: Value = e
                .input
                .as_deref()
                .and_then(|i| serde_json::from_str(i).ok())
                .unwrap_or_else(|| Value::String(e.input.clone().unwrap_or_default()));
            let verb = agent.and_then(|a| a.verb(tool));
            let (kind, text, mut back) = tool_line(tool, verb, &input, cwd);
            if e.ended == Some(Ended::Failed)
                && let Some(error) = e.error.as_deref().filter(|t| !t.trim().is_empty())
            {
                back = Some(match back {
                    Some(b) => format!("{b}\n{}", error.trim()),
                    None => error.trim().to_string(),
                });
            }
            Some(line(kind, text, back.map(|b| clip(&redact(&b), BACK))))
        }
    }
}

/// The first line of what was said, clipped, on one line.
fn one_line(text: &str) -> String {
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    clip(first.trim(), LINE)
}

/// All of what was said, when the line shows only part of it.
fn more(text: &str) -> Option<String> {
    (one_line(text) != text.trim()).then(|| clip(text.trim(), BACK))
}

/// A field of a tool's input, as text: the first of `keys` it has.
fn field(input: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| match input.get(*k)? {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        // A command given as a list: `["bash", "-lc", "cargo test"]`.
        Value::Array(parts) => {
            let parts: Vec<&str> = parts.iter().filter_map(Value::as_str).collect();
            match parts.as_slice() {
                [shell, flag, command] if shell.ends_with("sh") && flag.starts_with('-') => {
                    Some((*command).to_string())
                }
                [] => None,
                _ => Some(parts.join(" ")),
            }
        }
        _ => None,
    })
}

/// A path as the session saw it, from the folder it worked in.
fn from_cwd(path: &str, cwd: Option<&str>) -> String {
    cwd.map(|c| c.trim_end_matches('/'))
        .filter(|c| !c.is_empty())
        .and_then(|c| path.strip_prefix(c))
        .and_then(|r| r.strip_prefix('/'))
        .unwrap_or(path)
        .to_string()
}

/// A tool call as a line: its verb, the line, and what it was given that's
/// worth folding under it (a command, or what an edit changed).
fn tool_line(
    tool: &str,
    verb: Option<Verb>,
    input: &Value,
    cwd: Option<&str>,
) -> (&'static str, String, Option<String>) {
    let name = tool.to_lowercase();
    let file = field(
        input,
        &[
            "file_path",
            "path",
            "notebook_path",
            "target_file",
            "absolute_path",
            "file",
        ],
    )
    .map(|f| from_cwd(&f, cwd));
    let text = |s: &str| clip(&one_line(s), LINE);
    if let Some(rest) = name.strip_prefix("mcp__kelve__") {
        let asked = field(input, &["facing", "question", "query", "about", "text"])
            .unwrap_or_else(|| rest.replace('_', " "));
        return ("ask", format!("ask kelve: {}", text(&asked)), None);
    }
    if verb == Some(Verb::Read) && file.is_some() {
        return (
            "read",
            format!("read {}", file.unwrap_or_default())
                .trim()
                .to_string(),
            None,
        );
    }
    if let Some(v @ (Verb::Read | Verb::Search)) = verb {
        let what = field(
            input,
            &[
                "pattern",
                "glob_pattern",
                "query",
                "url",
                "regex",
                "path",
                "target_directory",
            ],
        )
        .unwrap_or_default();
        return (
            v.name(),
            format!("{} {}", v.name(), text(&what)).trim().to_string(),
            None,
        );
    }
    if verb == Some(Verb::Say) {
        let said = field(input, &["message", "content", "text", "summary"]).unwrap_or_default();
        return ("say", format!("say: {}", text(&said)), more(&said));
    }
    if verb == Some(Verb::Edit) {
        let patch = input
            .as_str()
            .map(str::to_string)
            .or_else(|| field(input, &["patch", "input"]));
        let file = file.or_else(|| {
            patch.as_deref().and_then(|p| {
                p.lines().find_map(|l| {
                    ["*** Update File: ", "*** Add File: ", "*** Delete File: "]
                        .iter()
                        .find_map(|m| l.strip_prefix(m))
                        .map(|f| from_cwd(f.trim(), cwd))
                })
            })
        });
        let back = match (
            field(input, &["old_string"]),
            field(input, &["new_string", "content"]),
        ) {
            (Some(old), Some(new)) => Some(diff(&old, &new)),
            (None, Some(new)) => Some(diff("", &new)),
            _ => patch,
        };
        return (
            "edit",
            format!("edit {}", file.unwrap_or_default())
                .trim()
                .to_string(),
            back,
        );
    }
    if verb == Some(Verb::Run) {
        let command = field(input, &["command", "cmd"]).unwrap_or_default();
        return (
            "run",
            format!("run {}", text(&command)).trim().to_string(),
            Some(format!("$ {command}")),
        );
    }
    if verb == Some(Verb::Hand) {
        let who =
            field(input, &["subagent_type", "agent_type"]).unwrap_or_else(|| "a helper".into());
        let what = field(input, &["description", "prompt", "message"]).unwrap_or_default();
        let back = field(input, &["prompt", "message"]).filter(|p| one_line(p) != p.trim());
        return ("hand", format!("hand {who}: {}", text(&what)), back);
    }
    if verb == Some(Verb::Ask) {
        let q = input
            .get("questions")
            .and_then(|q| q.get(0))
            .and_then(|q| field(q, &["question"]))
            .or_else(|| field(input, &["question", "prompt"]))
            .unwrap_or_default();
        return ("ask", format!("ask you: {}", text(&q)), None);
    }
    if verb == Some(Verb::Plan) {
        let plan = field(input, &["plan", "explanation"]).or_else(|| {
            input
                .get("todos")
                .or_else(|| input.get("plan"))
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|i| field(i, &["content", "step"]))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
        });
        let plan = plan.unwrap_or_default();
        return ("plan", format!("plan: {}", text(&plan)), more(&plan));
    }
    (
        "run",
        format!("run {}", if tool.is_empty() { "a tool" } else { tool }),
        None,
    )
}

/// What an edit changed, as a diff shows it: what went, then what came.
fn diff(old: &str, new: &str) -> String {
    let mut out: Vec<String> = old.lines().map(|l| format!("- {l}")).collect();
    out.extend(new.lines().map(|l| format!("+ {l}")));
    out.join("\n")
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

    #[test]
    fn events_read_as_lines_of_a_flow() {
        let tool = |tool: &str, input: &str| Event {
            kind: Some(Kind::Tool),
            tool: Some(tool.into()),
            input: Some(input.into()),
            ..Event::default()
        };
        let cwd = Some("/w/ledger");
        let claude = Some(Agent::Claude);
        let line = |e: &Event| as_flow(e, claude, cwd).map(|l| (l.kind, l.text));
        assert_eq!(
            line(&tool("Read", r#"{"file_path":"/w/ledger/src/a.rs"}"#)),
            Some(("read", "read src/a.rs".into()))
        );
        assert_eq!(
            line(&tool("Grep", r#"{"pattern":"total"}"#)),
            Some(("search", "search total".into()))
        );
        assert_eq!(
            as_flow(
                &tool("shell", r#"{"command":["bash","-lc","cargo test"]}"#),
                Some(Agent::Codex),
                cwd
            )
            .map(|l| l.text),
            Some("run cargo test".into())
        );
        assert_eq!(
            line(&tool(
                "Task",
                r#"{"subagent_type":"Explore","description":"find the export"}"#
            )),
            Some(("hand", "hand Explore: find the export".into()))
        );
        assert_eq!(
            line(&tool(
                "AskUserQuestion",
                r#"{"questions":[{"question":"Which account?"}]}"#
            )),
            Some(("ask", "ask you: Which account?".into()))
        );
        assert_eq!(
            line(&tool(
                "TodoWrite",
                r#"{"todos":[{"content":"Read"},{"content":"Fix"}]}"#
            )),
            Some(("plan", "plan: Read".into()))
        );
        assert_eq!(
            line(&tool("mcp__kelve__ask_kelve", r#"{"facing":"a red test"}"#)),
            Some(("ask", "ask kelve: a red test".into()))
        );
        assert_eq!(
            line(&tool("Frobnicate", "{}")),
            Some(("run", "run Frobnicate".into()))
        );
        let edit = as_flow(
            &tool(
                "Edit",
                r#"{"file_path":"src/a.rs","old_string":"a","new_string":"b"}"#,
            ),
            claude,
            cwd,
        )
        .unwrap();
        assert_eq!(
            (edit.text.as_str(), edit.back.as_deref()),
            ("edit src/a.rs", Some("- a\n+ b"))
        );
        let words = as_flow(
            &Event::said(Kind::Words, Some(5), "Done.\n\nAll green."),
            claude,
            cwd,
        )
        .unwrap();
        assert_eq!(
            (
                words.kind,
                words.text.as_str(),
                words.back.as_deref(),
                words.at
            ),
            ("say", "say: Done.", Some("Done.\n\nAll green."), Some(5))
        );
        assert_eq!(
            line(&Event::said(
                Kind::Prompt,
                None,
                "<system-reminder>x</system-reminder>"
            )),
            None
        );
        assert_eq!(line(&Event::said(Kind::Compacted, None, "")), None);
        assert_eq!(
            line(&Event::said(Kind::Subagent, None, "Explore the export")),
            Some(("hand", "hand a helper: Explore the export".into()))
        );
        let failed = Event {
            ended: Some(Ended::Failed),
            error: Some("1 failed".into()),
            ..tool("Bash", r#"{"command":"cargo test"}"#)
        };
        let run = as_flow(&failed, claude, cwd).unwrap();
        assert!(run.failed);
        assert_eq!(run.back.as_deref(), Some("$ cargo test\n1 failed"));
    }
}
