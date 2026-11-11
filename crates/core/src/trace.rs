//! What the person's agent did in a piece of work, in order, and that order
//! made small enough for a model to read: the trace a hand-over's decisions
//! are found in.
//!
//! A trace is built from two sources. kelve's hook keeps a log of each
//! session (the person's messages, each tool call and how it ended, the
//! agent's last message of a turn); and the agent's own transcript, where
//! kelve can read it, adds the agent's words between tool calls and its
//! reasoning summaries (`engine::transcript`). `merge` puts them together;
//! `reduce` numbers every event, splits the trace into one segment for each
//! of the person's requests, shows each tool call as one line with its
//! result as a status and a size, and clips long text. `Reduced::text` is
//! what a model reads. Secrets are stripped again here, whatever came in.
//! No IO.

use serde::{Deserialize, Serialize};
use serde_json::Value;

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
    /// The agent's turn ended, with its last message when the hook gave it.
    TurnEnd,
    /// The agent compacted its conversation.
    Compacted,
}

impl Kind {
    /// As the session log keeps it: `prompt`, `tool`, `turn_end`,
    /// `compacted`; and `words` and `reasoning`, which only transcripts
    /// have.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Prompt => "prompt",
            Kind::Tool => "tool",
            Kind::Words => "words",
            Kind::Reasoning => "reasoning",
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

/// A piece of work's events, in order, and the subagents among them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trace {
    pub events: Vec<Event>,
    #[serde(default)]
    pub subagents: Vec<Subagent>,
}

/// The most of each kind of text a reduced trace keeps, in characters.
pub const PROMPT: usize = 2_000;
pub const WORDS: usize = 1_500;
pub const INPUT: usize = 300;
pub const ERROR: usize = 300;

/// How many lines of a failed call's error are kept.
pub const ERROR_LINES: usize = 5;

/// One event, numbered, as a model reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Numbered {
    /// Its number in the whole trace, from 1.
    pub n: usize,
    pub kind: Kind,
    /// The event as one line (or a paragraph, for words), without its
    /// number: clipped, secrets stripped.
    pub line: String,
    /// The subagent's stretch it's in, by its place in
    /// `Reduced::stretches`; None for the session's own.
    #[serde(skip)]
    pub by: Option<usize>,
    /// The tool call's id, for a tool call that has one.
    #[serde(skip)]
    pub call: Option<String>,
}

impl Numbered {
    /// An event of the session's own, numbered.
    pub fn new(n: usize, kind: Kind, line: &str) -> Numbered {
        Numbered {
            n,
            kind,
            line: line.to_string(),
            by: None,
            call: None,
        }
    }

    /// Whether it's in one of the session's subagents.
    pub fn in_subagent(&self) -> bool {
        self.by.is_some()
    }
}

/// The events that came of one of the person's requests.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Segment {
    /// The request, as said (`said`), clipped, secrets stripped; None for
    /// what came before the first one the trace has.
    pub request: Option<String>,
    /// When it was made, when that's known.
    pub at: Option<i64>,
    /// Indices into `Reduced::events`, from and to (not including). The
    /// events of the subagents started in it are among them.
    pub from: usize,
    pub to: usize,
    /// The trace it came from, of those reduced together (`reduce_all`).
    pub group: usize,
}

/// A subagent's work: its events, together, just after the tool call that
/// started it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Stretch {
    /// The agent's id for it.
    pub id: String,
    /// What it was asked to do, in a few words.
    pub description: String,
    /// The request it was started in, by its place in `Reduced::segments`.
    pub segment: usize,
    /// The number of the call that started it; None when that isn't in the
    /// trace.
    pub call: Option<usize>,
    /// Indices into `Reduced::events`, from and to (not including).
    pub from: usize,
    pub to: usize,
}

/// A trace made small enough to read: every event numbered, one segment
/// for each of the person's requests, and a stretch for each subagent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Reduced {
    pub events: Vec<Numbered>,
    pub segments: Vec<Segment>,
    pub stretches: Vec<Stretch>,
}

impl Reduced {
    /// What a model reads of one segment: each of the session's own
    /// events on its own line, numbered `[12]`; a subagent's are read
    /// apart (`stretch_text`). Empty for a segment there isn't.
    pub fn text(&self, segment: usize) -> String {
        let Some(s) = self.segments.get(segment) else {
            return String::new();
        };
        lines(
            self.events
                .get(s.from..s.to)
                .unwrap_or_default()
                .iter()
                .filter(|e| !e.in_subagent()),
        )
    }

    /// What a model reads of a subagent's stretch, numbered as in the
    /// whole trace.
    pub fn stretch_text(&self, stretch: usize) -> String {
        let Some(s) = self.stretches.get(stretch) else {
            return String::new();
        };
        lines(
            self.events
                .get(s.from..s.to)
                .unwrap_or_default()
                .iter()
                .filter(|e| e.by == Some(stretch)),
        )
    }

    /// The event numbered `n`, if there is one.
    pub fn event(&self, n: usize) -> Option<&Numbered> {
        n.checked_sub(1).and_then(|i| self.events.get(i))
    }

    /// The segments of each trace reduced together, as ranges of
    /// `segments`, in order.
    pub fn groups(&self) -> Vec<std::ops::Range<usize>> {
        let mut out: Vec<std::ops::Range<usize>> = Vec::new();
        for (i, s) in self.segments.iter().enumerate() {
            match out.last_mut() {
                Some(r) if self.segments[r.start].group == s.group => r.end = i + 1,
                _ => out.push(i..i + 1),
            }
        }
        out
    }
}

/// Events as a model reads them, each on its own line, numbered.
fn lines<'a>(events: impl Iterator<Item = &'a Numbered>) -> String {
    events
        .map(|e| format!("[{}] {}", e.n, e.line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Text on one line, with its runs of spaces and breaks made one space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Clean text: secrets stripped, then clipped.
fn clean(text: &str, max: usize) -> String {
    clip(redact(text).trim(), max)
}

/// What a tool was given, in a line: the command, the file or the
/// pattern, where the input names one, else its short fields, else the
/// input itself.
fn input_line(input: &str) -> String {
    let input = input.trim();
    let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(input) else {
        return one_line(input);
    };
    for key in [
        "command",
        "cmd",
        "file_path",
        "path",
        "pattern",
        "query",
        "url",
        "description",
        "prompt",
    ] {
        match fields.get(key) {
            Some(Value::String(s)) if !s.trim().is_empty() => {
                let rest: Vec<String> = fields
                    .iter()
                    .filter(|(k, _)| k.as_str() != key)
                    .filter_map(|(k, v)| short(v).map(|v| format!("{k}={v}")))
                    .collect();
                let main = one_line(s);
                return if rest.is_empty() || key == "command" || key == "cmd" {
                    main
                } else {
                    format!("{main} ({})", rest.join(", "))
                };
            }
            Some(Value::Array(words)) if key == "command" || key == "cmd" => {
                let words: Vec<&str> = words.iter().filter_map(Value::as_str).collect();
                if !words.is_empty() {
                    return one_line(&words.join(" "));
                }
            }
            _ => {}
        }
    }
    let short_ones: Vec<String> = fields
        .iter()
        .filter_map(|(k, v)| short(v).map(|v| format!("{k}={v}")))
        .collect();
    if short_ones.is_empty() {
        one_line(input)
    } else {
        short_ones.join(", ")
    }
}

/// A field's value, when it's short enough to name in a line.
fn short(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if s.chars().count() <= 80 && !s.contains('\n') => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// A number with its thousands marked: 12,345.
fn thousands(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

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

/// One event as a line, without its number; None for one with nothing to
/// say.
fn line(e: &Event) -> Option<(Kind, String)> {
    let kind = e.kind?;
    let text = e.text.as_deref().map(str::trim).filter(|t| !t.is_empty());
    let said = match kind {
        Kind::Prompt => {
            let said = said(text?);
            if said.is_empty() {
                return None;
            }
            format!("Person: {}", clean(&said, PROMPT))
        }
        Kind::Words => format!("Agent: {}", clean(text?, WORDS)),
        Kind::Reasoning => format!("Agent's reasoning (summary): {}", clean(text?, WORDS)),
        Kind::TurnEnd => match text {
            Some(t) => format!("Turn ends. Agent's last message: {}", clean(t, WORDS)),
            None => "Turn ends.".to_string(),
        },
        Kind::Compacted => "The agent compacted its conversation.".to_string(),
        Kind::Tool => {
            let tool = e.tool.as_deref().map(str::trim).unwrap_or_default();
            let tool = if tool.is_empty() { "tool" } else { tool };
            let input = e
                .input
                .as_deref()
                .map(|i| clean(&input_line(&redact(i)), INPUT))
                .unwrap_or_default();
            let call = if input.is_empty() {
                format!("Tool {tool}")
            } else {
                format!("Tool {tool}: {input}")
            };
            let size = e
                .size
                .map(|s| format!(", {} characters", thousands(s)))
                .unwrap_or_default();
            let result = match e.ended {
                Some(Ended::Ok) => format!("ok{size}"),
                Some(Ended::Failed) => {
                    let error = e
                        .error
                        .as_deref()
                        .map(error_lines)
                        .filter(|l| !l.is_empty())
                        .map(|l| format!(": {l}"))
                        .unwrap_or_default();
                    format!("failed{size}{error}")
                }
                None => "no result seen".to_string(),
            };
            format!("{call} → {result}")
        }
    };
    Some((kind, one_line_but_words(kind, &said)))
}

/// Every line on one line, but for the agent's words and reasoning, whose
/// paragraphs are kept, joined by a single break.
fn one_line_but_words(kind: Kind, text: &str) -> String {
    match kind {
        Kind::Words | Kind::Reasoning | Kind::Prompt | Kind::TurnEnd => text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => one_line(text),
    }
}

/// A trace, reduced: each event numbered from 1, in order, each
/// subagent's events together just after the call that started it; a
/// segment for each of the person's requests, starting at it; one before
/// the first, for what came before it, when there's anything; and a
/// stretch for each subagent.
pub fn reduce(trace: &Trace) -> Reduced {
    reduce_all(std::slice::from_ref(trace))
}

/// Several traces reduced as one, numbered on from each other, each
/// starting segments of its own: the stretches a log took at each
/// hand-over, in order.
pub fn reduce_all(traces: &[Trace]) -> Reduced {
    let mut out = Reduced::default();
    for (group, trace) in traces.iter().enumerate() {
        let first_segment = out.segments.len();
        for (e, sub) in ordered(trace) {
            let Some((kind, line)) = line(e) else {
                continue;
            };
            let at = out.events.len();
            let by = match sub {
                Some(sub) => {
                    // A subagent's own brief is its call's, already shown.
                    if kind == Kind::Prompt {
                        continue;
                    }
                    let open = out
                        .stretches
                        .last()
                        .filter(|s| s.id == sub.id && s.to == at)
                        .is_some();
                    if !open {
                        let call = sub.call.as_deref().and_then(|c| {
                            out.events
                                .iter()
                                .rev()
                                .find(|n| n.call.as_deref() == Some(c))
                                .map(|n| n.n)
                        });
                        if out.segments.len() == first_segment {
                            out.segments.push(Segment {
                                request: None,
                                at: None,
                                from: at,
                                to: at,
                                group,
                            });
                        }
                        out.stretches.push(Stretch {
                            id: sub.id.clone(),
                            description: clip(&one_line(&said(&sub.description)), 80),
                            segment: out.segments.len() - 1,
                            call,
                            from: at,
                            to: at,
                        });
                    }
                    Some(out.stretches.len() - 1)
                }
                None => {
                    let request = (kind == Kind::Prompt)
                        .then(|| e.text.as_deref().map(|t| clean(&said(t), PROMPT)))
                        .flatten();
                    let starts = out.segments.len() == first_segment
                        || request.as_deref().is_some_and(|r| !go_ahead(r));
                    if starts {
                        if let Some(last) = out.segments.last_mut() {
                            last.to = at;
                        }
                        out.segments.push(Segment {
                            request,
                            at: if kind == Kind::Prompt { e.at } else { None },
                            from: at,
                            to: at,
                            group,
                        });
                    }
                    None
                }
            };
            out.events.push(Numbered {
                n: at + 1,
                kind,
                line,
                by,
                call: e.call.clone().filter(|_| kind == Kind::Tool),
            });
            if let Some(i) = by {
                out.stretches[i].to = at + 1;
            }
        }
        if out.segments.len() > first_segment
            && let Some(last) = out.segments.last_mut()
        {
            last.to = out.events.len();
        }
    }
    out
}

/// A trace's events in the order they're read: the session's own, each
/// subagent's just after the call that started it (a subagent's own
/// subagents the same way), and those of a subagent whose call isn't there
/// at the end. Each with its subagent.
fn ordered(trace: &Trace) -> Vec<(&Event, Option<&Subagent>)> {
    let mut out: Vec<(&Event, Option<&Subagent>)> = Vec::new();
    let mut placed: Vec<bool> = vec![false; trace.subagents.len()];
    let own: Vec<&Event> = trace.events.iter().filter(|e| e.by.is_none()).collect();
    place(trace, &own, None, &mut placed, &mut out, 0);
    for (i, sub) in trace.subagents.iter().enumerate() {
        if !placed[i] {
            placed[i] = true;
            let events: Vec<&Event> = trace
                .events
                .iter()
                .filter(|e| e.by.as_deref() == Some(sub.id.as_str()))
                .collect();
            place(trace, &events, Some(sub), &mut placed, &mut out, 1);
        }
    }
    out
}

fn place<'a>(
    trace: &'a Trace,
    events: &[&'a Event],
    sub: Option<&'a Subagent>,
    placed: &mut Vec<bool>,
    out: &mut Vec<(&'a Event, Option<&'a Subagent>)>,
    depth: usize,
) {
    for e in events {
        out.push((e, sub));
        let Some(call) = e.call.as_deref().filter(|_| e.kind == Some(Kind::Tool)) else {
            continue;
        };
        if depth > 4 {
            continue;
        }
        for (i, s) in trace.subagents.iter().enumerate() {
            if placed[i] || s.call.as_deref() != Some(call) {
                continue;
            }
            placed[i] = true;
            let theirs: Vec<&Event> = trace
                .events
                .iter()
                .filter(|x| x.by.as_deref() == Some(s.id.as_str()))
                .collect();
            place(trace, &theirs, Some(s), placed, out, depth + 1);
        }
    }
}

/// Each numbered event's tool call id: the id at `n - 1`, none for an
/// event that isn't a call or has none.
pub fn call_ids(reduced: &Reduced) -> Vec<Option<String>> {
    reduced.events.iter().map(|e| e.call.clone()).collect()
}

// ---------------------------------------------------------------- the person's words

/// Wrappers the agent's own app puts around what it adds to a message, by
/// tag: dropped whole, with what's inside.
const DROPPED: [&str; 14] = [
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
];

/// Wrappers around the person's own words: the tags go, the words stay.
const UNWRAPPED: [&str; 3] = ["command-name", "command-args", "bash-input"];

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

/// The most of a request shown before it's opened, in characters.
pub const SAID_SHORT: usize = 200;

/// The first sentence or two of what the person said, on one line, at
/// most `SAID_SHORT` characters.
pub fn said_short(text: &str) -> String {
    let all = one_line(text);
    let mut out = String::new();
    let mut sentences = 0;
    let chars: Vec<char> = all.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        out.push(*c);
        let ends =
            matches!(c, '.' | '?' | '!') && chars.get(i + 1).is_none_or(|n| n.is_whitespace());
        if ends {
            sentences += 1;
            if sentences == 2 || out.chars().count() >= SAID_SHORT / 2 {
                break;
            }
        }
    }
    clip(out.trim(), SAID_SHORT)
}

/// Words that, alone, only let the agent go on: a go-ahead, or a short
/// answer to its question.
const GO_AHEAD: [&str; 46] = [
    "yes", "yeah", "yep", "yup", "y", "ok", "okay", "k", "sure", "go", "ahead", "do", "it",
    "continue", "carry", "on", "proceed", "please", "thanks", "thank", "you", "lgtm", "agreed",
    "fine", "good", "great", "perfect", "sounds", "that", "that's", "works", "decide", "later",
    "no", "nope", "both", "all", "of", "them", "right", "correct", "cool", "keep", "going", "next",
    "done",
];

/// Whether a request is only a go-ahead or a short answer ("Yes", "Decide
/// later", "Go ahead", "B"): it gets no decisions of its own, and what
/// follows is read with the request before it.
pub fn go_ahead(request: &str) -> bool {
    let words: Vec<String> = request
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() || words.len() > 5 {
        return false;
    }
    // A choice among options it gave: "B", "2", "option 2".
    let choice = |w: &str| w.chars().count() == 1 || w.parse::<u32>().is_ok() || w == "option";
    words
        .iter()
        .all(|w| GO_AHEAD.contains(&w.as_str()) || choice(w))
}

/// Text to compare by: its first 200 characters, on one line, secrets
/// stripped, as the log and the transcript each keep it.
fn likeness(text: Option<&str>) -> String {
    let text = one_line(&redact(text.unwrap_or_default()));
    text.trim_end_matches('…').chars().take(200).collect()
}

/// Whether two texts are the same text, one perhaps clipped.
fn same_text(a: Option<&str>, b: Option<&str>) -> bool {
    let (a, b) = (likeness(a), likeness(b));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let n = a.chars().count().min(b.chars().count()).min(200);
    n >= 20.min(a.chars().count().max(b.chars().count())) && a.chars().take(n).eq(b.chars().take(n))
}

/// A session's log and its transcript, as one: the transcript's events,
/// which say more, with what only the log has added where it happened. A
/// tool call in both is the transcript's, given the log's result when the
/// transcript has none yet (it can lag); the person's message and the
/// agent's last one, when the transcript has them too, are the
/// transcript's. With no transcript, the log.
pub fn merge(log: &[Event], transcript: &[Event]) -> Vec<Event> {
    if transcript.is_empty() {
        return log.to_vec();
    }
    let mut out: Vec<Event> = transcript.to_vec();
    let mut extra: Vec<Event> = Vec::new();
    for e in log {
        let found = match e.kind {
            Some(Kind::Tool) => e.call.as_deref().and_then(|call| {
                out.iter()
                    .position(|t| t.kind == Some(Kind::Tool) && t.call.as_deref() == Some(call))
            }),
            Some(Kind::Prompt) => out.iter().position(|t| {
                t.kind == Some(Kind::Prompt) && same_text(t.text.as_deref(), e.text.as_deref())
            }),
            Some(Kind::TurnEnd) => out.iter().position(|t| {
                matches!(t.kind, Some(Kind::Words | Kind::TurnEnd))
                    && same_text(t.text.as_deref(), e.text.as_deref())
            }),
            Some(Kind::Compacted) => out.iter().position(|t| {
                t.kind == Some(Kind::Compacted)
                    && match (t.at, e.at) {
                        (Some(a), Some(b)) => (a - b).abs() < 5 * 60 * 1000,
                        _ => true,
                    }
            }),
            _ => None,
        };
        match found {
            Some(i) => {
                let t = &mut out[i];
                if t.kind == Some(Kind::Tool) && t.ended.is_none() {
                    t.ended = e.ended;
                    t.size = t.size.or(e.size);
                    t.error = t.error.clone().or_else(|| e.error.clone());
                }
            }
            None => extra.push(e.clone()),
        }
    }
    out.extend(extra);
    // In time; what has no time keeps its place after what came before it.
    let mut last = i64::MIN;
    let mut keyed: Vec<(i64, usize, Event)> = out
        .into_iter()
        .enumerate()
        .map(|(i, e)| {
            if let Some(at) = e.at {
                last = at;
            }
            (e.at.unwrap_or(last), i, e)
        })
        .collect();
    keyed.sort_by_key(|(at, i, _)| (*at, *i));
    keyed.into_iter().map(|(_, _, e)| e).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(at: i64, call: &str, name: &str, input: &str) -> Event {
        Event {
            kind: Some(Kind::Tool),
            at: Some(at),
            call: Some(call.into()),
            tool: Some(name.into()),
            input: Some(input.into()),
            ..Event::default()
        }
    }

    fn ended(mut e: Event, how: Ended, size: i64, error: Option<&str>) -> Event {
        e.ended = Some(how);
        e.size = Some(size);
        e.error = error.map(str::to_string);
        e
    }

    fn trace() -> Trace {
        Trace {
            subagents: Vec::new(),
            events: vec![
                Event::said(Kind::Words, Some(1), "Picking up where we left off."),
                Event::said(
                    Kind::Prompt,
                    Some(10),
                    "Add a --json flag to the list command",
                ),
                Event::said(
                    Kind::Reasoning,
                    Some(11),
                    "The flag belongs in cli.rs; serde is already a dependency.",
                ),
                ended(
                    tool(12, "c1", "Read", r#"{"file_path":"/w/src/cli.rs"}"#),
                    Ended::Ok,
                    12_345,
                    None,
                ),
                Event::said(
                    Kind::Words,
                    Some(13),
                    "I'll add the flag and print with serde_json.",
                ),
                ended(
                    tool(
                        14,
                        "c2",
                        "Bash",
                        r#"{"command":"cargo test","description":"Run the tests"}"#,
                    ),
                    Ended::Failed,
                    2_048,
                    Some(
                        "error[E0308]: mismatched types\n  --> src/cli.rs:12:5\n\nmore\nmore\nmore\nsixth line",
                    ),
                ),
                tool(
                    15,
                    "c3",
                    "Edit",
                    r#"{"file_path":"/w/src/cli.rs","old_string":"a","new_string":"b"}"#,
                ),
                Event::said(Kind::TurnEnd, Some(16), "Added --json. The tests pass."),
                Event::said(Kind::Prompt, Some(20), "Now document it"),
                Event {
                    kind: Some(Kind::Compacted),
                    at: Some(21),
                    ..Event::default()
                },
            ],
        }
    }

    #[test]
    fn every_event_is_numbered_and_each_request_starts_a_segment() {
        let r = reduce(&trace());
        assert_eq!(r.events.len(), 10);
        assert_eq!(
            r.events.iter().map(|e| e.n).collect::<Vec<_>>(),
            (1..=10).collect::<Vec<_>>()
        );
        assert_eq!(r.segments.len(), 3, "{:?}", r.segments);
        assert_eq!(r.segments[0].request, None, "what came before the first");
        assert_eq!((r.segments[0].from, r.segments[0].to), (0, 1));
        assert_eq!(
            r.segments[1].request.as_deref(),
            Some("Add a --json flag to the list command")
        );
        assert_eq!((r.segments[1].from, r.segments[1].to), (1, 8));
        assert_eq!((r.segments[2].from, r.segments[2].to), (8, 10));
        assert_eq!(r.event(4).unwrap().kind, Kind::Tool);
        assert!(r.event(0).is_none() && r.event(11).is_none());
    }

    #[test]
    fn a_segments_text_numbers_each_event_and_shows_tools_as_a_status_and_a_size() {
        let r = reduce(&trace());
        let text = r.text(1);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            "[2] Person: Add a --json flag to the list command"
        );
        assert_eq!(
            lines[1],
            "[3] Agent's reasoning (summary): The flag belongs in cli.rs; serde is already a dependency."
        );
        assert_eq!(
            lines[2],
            "[4] Tool Read: /w/src/cli.rs → ok, 12,345 characters"
        );
        assert_eq!(
            lines[3],
            "[5] Agent: I'll add the flag and print with serde_json."
        );
        assert_eq!(
            lines[4],
            "[6] Tool Bash: cargo test → failed, 2,048 characters: error[E0308]: mismatched types / --> src/cli.rs:12:5 / more / more / more"
        );
        assert!(
            !text.contains("sixth line"),
            "five lines of an error at most"
        );
        assert_eq!(
            lines[5],
            "[7] Tool Edit: /w/src/cli.rs (old_string=a, new_string=b) → no result seen"
        );
        assert_eq!(
            lines[6],
            "[8] Turn ends. Agent's last message: Added --json. The tests pass."
        );
        assert_eq!(lines.len(), 7);
        assert_eq!(
            r.text(2),
            "[9] Person: Now document it\n[10] The agent compacted its conversation."
        );
        assert_eq!(r.text(3), "", "no such segment");
    }

    #[test]
    fn a_trace_with_no_request_is_one_segment_and_an_empty_one_none() {
        let r = reduce(&Trace {
            subagents: Vec::new(),
            events: vec![tool(1, "a", "Bash", r#"{"command":"ls"}"#)],
        });
        assert_eq!(r.segments.len(), 1);
        assert_eq!(r.text(0), "[1] Tool Bash: ls → no result seen");
        let empty = reduce(&Trace::default());
        assert!(empty.events.is_empty() && empty.segments.is_empty());
        assert_eq!(empty.text(0), "");
    }

    #[test]
    fn events_with_nothing_to_say_are_left_out_and_not_numbered() {
        let r = reduce(&Trace {
            subagents: Vec::new(),
            events: vec![
                Event::said(Kind::Words, Some(1), "   "),
                Event::default(),
                Event::said(Kind::Prompt, Some(2), "Go"),
                Event::said(Kind::Reasoning, Some(3), ""),
                Event {
                    kind: Some(Kind::TurnEnd),
                    ..Event::default()
                },
            ],
        });
        assert_eq!(r.text(0), "[1] Person: Go\n[2] Turn ends.");
    }

    #[test]
    fn secrets_are_stripped_again_wherever_they_are() {
        let key = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGH";
        let r = reduce(&Trace {
            subagents: Vec::new(),
            events: vec![
                Event::said(Kind::Prompt, Some(1), &format!("use {key}")),
                Event::said(
                    Kind::Words,
                    Some(2),
                    &format!("Set ANTHROPIC_API_KEY={key}"),
                ),
                ended(
                    tool(
                        3,
                        "a",
                        "Bash",
                        &format!(r#"{{"command":"export ANTHROPIC_API_KEY={key} && run"}}"#),
                    ),
                    Ended::Failed,
                    10,
                    Some(&format!("bad key {key}")),
                ),
                Event::said(Kind::TurnEnd, Some(4), &format!("Done with {key}")),
            ],
        });
        let all: String = (0..r.segments.len()).map(|i| r.text(i)).collect();
        assert!(
            !all.contains("abcdefghijklmnopqrstuvwxyz0123456789"),
            "{all}"
        );
        assert!(all.contains(crate::redact::SECRET), "{all}");
        assert!(
            !r.segments[0]
                .request
                .as_deref()
                .unwrap()
                .contains("abcdefghijklmnop")
        );
    }

    #[test]
    fn long_text_is_clipped_and_a_tools_input_kept_to_one_line() {
        let long = "word ".repeat(2_000);
        let r = reduce(&Trace {
            subagents: Vec::new(),
            events: vec![
                Event::said(Kind::Prompt, None, &long),
                Event::said(Kind::Words, None, &long),
                tool(
                    0,
                    "a",
                    "Write",
                    &format!(r#"{{"content":"{}"}}"#, "x\\n".repeat(500)),
                ),
                tool(
                    0,
                    "b",
                    "Bash",
                    "{\"command\":\"cargo test \\\\\\n  --all\"}",
                ),
                tool(0, "c", "Odd", "not json\nat all"),
            ],
        });
        let lines: Vec<&str> = r.events.iter().map(|e| e.line.as_str()).collect();
        assert!(lines[0].chars().count() <= PROMPT + "Person: ".len());
        assert!(lines[1].chars().count() <= WORDS + "Agent: ".len());
        assert!(lines[1].ends_with('…'));
        assert!(!lines[2].contains('\n'));
        assert!(lines[2].chars().count() <= INPUT + 40, "{}", lines[2]);
        assert!(
            lines[3].starts_with("Tool Bash: cargo test \\ --all"),
            "{}",
            lines[3]
        );
        assert_eq!(lines[4], "Tool Odd: not json at all → no result seen");
    }

    #[test]
    fn codex_commands_given_as_words_read_as_a_command() {
        assert_eq!(
            input_line(r#"{"command":["bash","-lc","cargo test"],"workdir":"/w"}"#),
            "bash -lc cargo test"
        );
        assert_eq!(input_line(r#"{"a":1,"b":true}"#), "a=1, b=true");
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(thousands(12), "12");
    }

    #[test]
    fn the_log_and_the_transcript_merge_without_saying_anything_twice() {
        let transcript = vec![
            Event::said(
                Kind::Prompt,
                Some(10),
                "Add a --json flag to the list command",
            ),
            Event::said(Kind::Words, Some(11), "Reading the command first."),
            ended(
                tool(12, "c1", "Read", r#"{"file_path":"/w/a.rs"}"#),
                Ended::Ok,
                100,
                None,
            ),
            // The transcript lags: no result yet.
            tool(13, "c2", "Bash", r#"{"command":"cargo test"}"#),
            Event::said(
                Kind::Words,
                Some(14),
                "Added --json. The tests pass now, all of them.",
            ),
        ];
        let log = vec![
            Event::said(
                Kind::Prompt,
                Some(9),
                "Add a --json flag to the list command",
            ),
            ended(
                tool(12, "c1", "Read", r#"{"file_path":"/w/a.rs"}"#),
                Ended::Ok,
                100,
                None,
            ),
            ended(
                tool(13, "c2", "Bash", r#"{"command":"cargo test"}"#),
                Ended::Failed,
                50,
                Some("test failed"),
            ),
            // Only the log has it: written after the transcript was read.
            ended(
                tool(15, "c9", "Bash", r#"{"command":"git status"}"#),
                Ended::Ok,
                10,
                None,
            ),
            Event::said(
                Kind::TurnEnd,
                Some(16),
                "Added --json. The tests pass now, all of them.",
            ),
        ];
        let merged = merge(&log, &transcript);
        let kinds: Vec<(Option<Kind>, Option<&str>)> =
            merged.iter().map(|e| (e.kind, e.call.as_deref())).collect();
        assert_eq!(
            kinds,
            vec![
                (Some(Kind::Prompt), None),
                (Some(Kind::Words), None),
                (Some(Kind::Tool), Some("c1")),
                (Some(Kind::Tool), Some("c2")),
                (Some(Kind::Words), None),
                (Some(Kind::Tool), Some("c9")),
            ]
        );
        assert_eq!(merged[3].ended, Some(Ended::Failed), "the log's result");
        assert_eq!(merged[3].error.as_deref(), Some("test failed"));
        // With no transcript, the log as it is.
        assert_eq!(merge(&log, &[]), log);
    }

    #[test]
    fn kinds_and_endings_read_back_as_they_are_kept() {
        for k in [
            Kind::Prompt,
            Kind::Tool,
            Kind::Words,
            Kind::Reasoning,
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
        let long = format!(
            "{} And the rest. More after that.",
            "word ".repeat(30).trim()
        );
        let short = said_short(&long);
        assert!(short.chars().count() <= SAID_SHORT, "{short}");
        assert_eq!(said_short("One. Two. Three."), "One. Two.");
        // In the trace, too: a request is said cleanly, and one that's only
        // markup is nothing.
        let r = reduce(&Trace {
            subagents: Vec::new(),
            events: vec![
                Event::said(
                    Kind::Prompt,
                    Some(1),
                    "<system-reminder>x</system-reminder>",
                ),
                Event::said(
                    Kind::Prompt,
                    Some(2),
                    "Go <pasted_content id=\"1\">x</pasted_content>",
                ),
            ],
        });
        assert_eq!(r.events.len(), 1);
        assert_eq!(r.segments[0].request.as_deref(), Some("Go (pasted text)"));
    }

    #[test]
    fn a_go_ahead_is_read_with_the_request_before_it() {
        for yes in [
            "Yes",
            "yes please",
            "Decide later",
            "Go ahead.",
            "OK, do it",
            "B",
            "2",
            "lgtm",
        ] {
            assert!(go_ahead(yes), "{yes}");
        }
        for not in [
            "Fix the bug",
            "Yes, but use serde instead",
            "No tests in the browser please, keep it all in Rust",
        ] {
            assert!(!go_ahead(not), "{not}");
        }
        let r = reduce(&Trace {
            subagents: Vec::new(),
            events: vec![
                Event::said(Kind::Prompt, Some(1), "Add a flag"),
                Event::said(Kind::Words, Some(2), "Shall I?"),
                Event::said(Kind::Prompt, Some(3), "Yes"),
                Event::said(Kind::Words, Some(4), "Done."),
                Event::said(Kind::Prompt, Some(5), "Now document it"),
            ],
        });
        let requests: Vec<Option<&str>> = r.segments.iter().map(|s| s.request.as_deref()).collect();
        assert_eq!(requests, [Some("Add a flag"), Some("Now document it")]);
        assert_eq!(
            r.text(0).lines().count(),
            4,
            "the go-ahead is still in the trace"
        );
        assert_eq!(r.segments[1].at, Some(5));
    }

    #[test]
    fn a_subagents_work_is_its_own_stretch_just_after_the_call_that_started_it() {
        let sub = |at: i64, call: &str, name: &str| Event {
            by: Some("a1".into()),
            ..tool(at, call, name, r#"{"command":"ls"}"#)
        };
        let t = Trace {
            subagents: vec![Subagent {
                id: "a1".into(),
                description: "Find the routes".into(),
                kind: Some("Explore".into()),
                call: Some("start".into()),
            }],
            events: vec![
                Event::said(Kind::Prompt, Some(1), "Add an export"),
                tool(
                    2,
                    "start",
                    "Agent",
                    r#"{"description":"Find the routes","prompt":"Look"}"#,
                ),
                // Logged in time with the session's own, run side by side.
                Event {
                    by: Some("a1".into()),
                    ..Event::said(Kind::Prompt, Some(3), "Look")
                },
                sub(4, "s1", "Grep"),
                tool(5, "own", "Read", r#"{"file_path":"/w/a.rs"}"#),
                sub(6, "s2", "Read"),
            ],
        };
        let r = reduce(&t);
        assert_eq!(r.stretches.len(), 1);
        let st = &r.stretches[0];
        assert_eq!(
            (st.call, st.segment, st.description.as_str()),
            (Some(2), 0, "Find the routes")
        );
        let lines: Vec<(usize, Option<usize>)> = r.events.iter().map(|e| (e.n, e.by)).collect();
        assert_eq!(
            lines,
            [(1, None), (2, None), (3, Some(0)), (4, Some(0)), (5, None)]
        );
        assert_eq!(
            r.text(0),
            "[1] Person: Add an export\n[2] Tool Agent: Find the routes (prompt=Look) → no result seen\n[5] Tool Read: /w/a.rs → no result seen"
        );
        assert!(r.stretch_text(0).starts_with("[3] Tool Grep"));
        assert_eq!(call_ids(&r)[1].as_deref(), Some("start"));
        // Two traces reduced together number on, each with its own requests.
        let both = reduce_all(&[t.clone(), t]);
        assert_eq!(both.events.len(), 10);
        assert_eq!(both.groups(), vec![0..1, 1..2]);
        assert_eq!(both.stretches[1].call, Some(7));
    }
}
