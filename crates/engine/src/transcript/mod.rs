//! Reading the person's agent's own transcript of a session, loosely: the
//! person's messages, the agent's words between tool calls, its reasoning
//! summaries where it kept them, and each tool call with how it ended
//! (`core::session::Event`). One reader for each form an agent writes
//! (`core::agents::Format`): Claude Code's, Codex's, Gemini CLI's, Copilot
//! CLI's, Qwen Code's and Cursor's. Each agent calls its form internal, so
//! a line in a shape kelve doesn't know is skipped, never an error; a file
//! that can't be read is nothing. Secrets are stripped as each text is
//! read, and long text clipped.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::Path;

use kelve_core::agents::{Agent, Format};
use kelve_core::redact::{redact, redact_value};
use kelve_core::session::{Ended, Event, Kind, Subagent, error_lines, said};
use kelve_core::text::clip;
use serde_json::Value;

/// The most of any one text read, in characters: more than a reduced
/// trace keeps, so it can choose.
pub const TEXT: usize = 8_000;
/// The most of a tool's input read, in characters.
pub const INPUT: usize = kelve_core::hook::STEP_INPUT;

mod claude;
mod codex;

pub use codex::codex_model;
mod copilot;
mod cursor;
mod gemini;
mod qwen;

/// A session's events from a time on (milliseconds; 0 for all), as its
/// agent's transcript at `path` has them; nothing for an agent whose
/// sessions kelve doesn't read.
pub fn read(agent: Agent, path: &Path, from: i64) -> Vec<Event> {
    since(Reading::default().on(agent, path).to_vec(), from)
}

/// A session's transcript as read so far, read on from where it stopped:
/// a session going on now grows its file a line at a time, and a long one
/// read whole takes most of a second. A line still being written is read
/// once it's whole; a file that got shorter is read again from its start.
#[derive(Default)]
pub struct Reading {
    reader: Reader,
    /// Where what's not read yet starts, in bytes.
    at: u64,
}

impl std::fmt::Debug for Reading {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reading")
            .field("at", &self.at)
            .field("events", &self.reader.out.len())
            .finish()
    }
}

impl Reading {
    /// The session's events so far, reading only what was written since
    /// last time. Nothing for an agent whose sessions kelve doesn't read,
    /// or a file that can't be read.
    pub fn on(&mut self, agent: Agent, path: &Path) -> &[Event] {
        use std::io::{Read as _, Seek, SeekFrom};
        let Some(format) = agent.adapter().sessions.map(|s| s.format) else {
            return &[];
        };
        // Gemini CLI's sessions before JSONL were one JSON document: read whole.
        if format == Format::Gemini && path.extension().is_some_and(|e| e == "json") {
            self.reader = whole(agent, path, false).unwrap_or_default();
            return &self.reader.out;
        }
        let Ok(mut file) = std::fs::File::open(path) else {
            *self = Self::default();
            return &[];
        };
        let len = file.metadata().map(|m| m.len()).unwrap_or_default();
        if len < self.at {
            *self = Self::default();
        }
        let mut more = Vec::new();
        if file.seek(SeekFrom::Start(self.at)).is_err()
            || file.take(len - self.at).read_to_end(&mut more).is_err()
        {
            return &self.reader.out;
        }
        // To the end of the last whole line, and a last line with no
        // newline after it when it's whole JSON: one being written isn't.
        let lines = more.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        let rest = &more[lines..];
        let upto = if !rest.is_empty() && serde_json::from_slice::<Value>(rest).is_ok() {
            more.len()
        } else {
            lines
        };
        self.reader.lines(format, &more[..upto]);
        self.at += upto as u64;
        &self.reader.out
    }
}

fn since(events: Vec<Event>, from: i64) -> Vec<Event> {
    events
        .into_iter()
        .filter(|e| match e.at {
            Some(at) => at >= from,
            None => from <= 0,
        })
        .collect()
}

/// A transcript read whole: None when it can't be read, or the agent has
/// no reader. A subagent's own file is read with its lines, which are all
/// marked as a subagent's.
fn whole(agent: Agent, path: &Path, subagent: bool) -> Option<Reader> {
    let format = agent.adapter().sessions?.format;
    let file = std::fs::File::open(path).ok()?;
    let mut reader = Reader {
        subagent,
        ..Reader::default()
    };
    // Gemini CLI's sessions before JSONL were one JSON document.
    if format == Format::Gemini && path.extension().is_some_and(|e| e == "json") {
        let whole: Value = serde_json::from_reader(BufReader::new(file)).ok()?;
        whole["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .for_each(|m| reader.gemini(m));
        return Some(reader);
    }
    reader.lines(format, BufReader::new(file));
    Some(reader)
}

/// A file read in one of the forms kelve reads, whatever agent wrote it:
/// what a run of Try it printed, for an agent whose stream is in another's
/// form (Qoder's is Claude Code's). Nothing for a file that can't be read.
pub fn read_as(format: Format, path: &Path) -> Vec<Event> {
    let Ok(file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let mut reader = Reader::default();
    reader.lines(format, BufReader::new(file));
    reader.out
}

/// The most of a transcript's end `tail` reads, in bytes: the agent's last
/// step or so, read in a millisecond or two.
pub const TAIL: u64 = 64 * 1024;

/// The events at the end of a session's transcript at `path`: its last
/// `TAIL` bytes, from the first whole line in them. What kelve's hook
/// reads of the agent's latest words between steps (`core::session::
/// latest`). Nothing for an agent whose sessions kelve doesn't read, or
/// for a file that can't be read.
pub fn tail(agent: Agent, path: &Path) -> Vec<Event> {
    use std::io::{Seek, SeekFrom};
    let Some(format) = agent.adapter().sessions.map(|s| s.format) else {
        return Vec::new();
    };
    let Ok(mut file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or_default();
    let from = len.saturating_sub(TAIL);
    if file.seek(SeekFrom::Start(from)).is_err() {
        return Vec::new();
    }
    let mut lines = BufReader::new(file);
    if from > 0 {
        // The first line is cut: skip it.
        let mut cut = Vec::new();
        if lines.read_until(b'\n', &mut cut).is_err() {
            return Vec::new();
        }
    }
    let mut reader = Reader::default();
    reader.lines(format, lines);
    reader.out
}

/// A session's events from a time on, and its subagents' work: each
/// subagent started by a call among those events (or by a subagent that
/// was), with all of its own events, marked as its (`Event::by`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Read {
    pub events: Vec<Event>,
    pub subagents: Vec<Subagent>,
}

/// The tools that start a subagent, as Claude Code names them.
const STARTS_SUBAGENT: [&str; 2] = ["Agent", "Task"];

/// A session's events from a time on, as `read`, with its subagents'.
/// Claude Code keeps each subagent's transcript beside the session's, in
/// `<session>/subagents/agent-<id>.jsonl`, with `agent-<id>.meta.json`
/// saying what it was asked (`description`), its type (`agentType`) and
/// the call that started it (`toolUseId`); without the meta file, the
/// session's own transcript ties the call to the subagent's id in the
/// call's result (`toolUseResult.agentId`). Other agents' subagents
/// aren't read: Codex keeps each as a thread of its own, and the rest say
/// nothing of it.
pub fn read_with_subagents(agent: Agent, path: &Path, from: i64) -> Read {
    let Some(reader) = whole(agent, path, false) else {
        return Read::default();
    };
    let links = reader.links.clone();
    let briefs = reader.briefs.clone();
    let events = since(reader.out, from);
    if agent.adapter().sessions.map(|s| s.format) != Some(Format::Claude) {
        return Read {
            events,
            subagents: Vec::new(),
        };
    }
    let folder = path.with_extension("").join("subagents");
    let Ok(listed) = std::fs::read_dir(&folder) else {
        return Read {
            events,
            subagents: Vec::new(),
        };
    };
    let mut known: Vec<Subagent> = Vec::new();
    for entry in listed.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(id) = name
            .strip_prefix("agent-")
            .and_then(|n| n.strip_suffix(".jsonl"))
        else {
            continue;
        };
        let meta: Value = std::fs::read_to_string(folder.join(format!("agent-{id}.meta.json")))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(Value::Null);
        let call = meta
            .get("toolUseId")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| links.get(id).cloned());
        let brief = call.as_deref().and_then(|c| briefs.get(c));
        let description = meta
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| brief.map(|b| b.0.clone()))
            .unwrap_or_default();
        let kind = meta
            .get("agentType")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| brief.and_then(|b| b.1.clone()));
        known.push(Subagent {
            id: id.to_string(),
            description: clip(redact(&description).trim(), 200),
            kind,
            call,
        });
    }
    known.sort_by(|a, b| a.id.cmp(&b.id));
    // Those started by a call read, and theirs, until there are no more.
    let mut calls: std::collections::HashSet<String> =
        events.iter().filter_map(|e| e.call.clone()).collect();
    let mut taken: Vec<(Subagent, Vec<Event>)> = Vec::new();
    loop {
        let before = taken.len();
        for sub in &known {
            if taken.iter().any(|(t, _)| t.id == sub.id) {
                continue;
            }
            if !sub.call.as_deref().is_some_and(|c| calls.contains(c)) {
                continue;
            }
            let file = folder.join(format!("agent-{}.jsonl", sub.id));
            let theirs: Vec<Event> = whole(agent, &file, true)
                .map(|r| r.out)
                .unwrap_or_default()
                .into_iter()
                .map(|mut e| {
                    e.by = Some(sub.id.clone());
                    e
                })
                .collect();
            calls.extend(theirs.iter().filter_map(|e| e.call.clone()));
            taken.push((sub.clone(), theirs));
        }
        if taken.len() == before {
            break;
        }
    }
    let mut out = events;
    let mut subagents = Vec::new();
    for (sub, theirs) in taken {
        out.extend(theirs);
        subagents.push(sub);
    }
    Read {
        events: out,
        subagents,
    }
}

/// Events read so far, and where each tool call is, by its id, to give it
/// its result; the folder the agent was in; for a subagent's own file,
/// that it is one; and, from the session's, each call that started a
/// subagent, with what it was asked and its type, and the subagent's id
/// for each.
#[derive(Default)]
struct Reader {
    out: Vec<Event>,
    calls: HashMap<String, usize>,
    cwd: Option<String>,
    subagent: bool,
    briefs: HashMap<String, (String, Option<String>)>,
    links: HashMap<String, String>,
    /// Where each message began among the events, by its id, for a
    /// transcript that can rewind to one (Gemini CLI's).
    begun: HashMap<String, usize>,
    /// A Codex rollout that keeps its work as `item_completed` items
    /// (0.169 on): those alone are read, and what was read before them
    /// from its older lines is taken back (`older`, their places).
    items: bool,
    older: Vec<usize>,
}

impl Reader {
    /// Reads each line of a transcript in an agent's form: one that isn't
    /// JSON, or is cut, is skipped.
    fn lines(&mut self, format: Format, from: impl BufRead) {
        let lines = from
            .lines()
            .map_while(Result::ok)
            .filter_map(|l| serde_json::from_str::<Value>(&l).ok());
        match format {
            Format::Claude => lines.for_each(|v| self.claude(&v)),
            Format::Codex => lines.for_each(|v| self.codex(&v)),
            Format::Gemini => lines.for_each(|v| self.gemini(&v)),
            Format::Copilot => lines.for_each(|v| self.copilot(&v)),
            Format::Qwen => lines.for_each(|v| self.qwen(&v)),
            Format::Cursor => lines.for_each(|v| self.cursor(&v)),
        }
    }
}

/// When a line was written, from its `timestamp`.
fn at_of(v: &Value) -> Option<i64> {
    v.get("timestamp")
        .and_then(Value::as_str)
        .and_then(kelve_core::Timestamp::parse)
        .map(|t| t.0.timestamp_millis())
}

/// Text with its secrets stripped, clipped; None when there's none.
fn text(t: &str, max: usize) -> Option<String> {
    let t = clip(redact(t).trim(), max);
    (!t.is_empty()).then_some(t)
}

/// A tool's input as JSON text, secrets stripped, clipped.
fn input(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        // Codex gives a function's arguments as a string of JSON.
        Value::String(s) => match serde_json::from_str::<Value>(s) {
            Ok(parsed @ Value::Object(_)) => input(&parsed),
            _ => text(s, INPUT),
        },
        other => text(
            &serde_json::to_string(&redact_value(other)).unwrap_or_default(),
            INPUT,
        ),
    }
}

/// How many characters a result held, and its text, from a string or a
/// list of text blocks.
fn result_text(v: &Value) -> (i64, String) {
    let joined = match v {
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .filter_map(|i| i.get("text").and_then(Value::as_str).or(i.as_str()))
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    (
        i64::try_from(joined.chars().count()).unwrap_or(i64::MAX),
        joined,
    )
}

impl Reader {
    fn push(&mut self, mut e: Event) {
        if e.cwd.is_none() {
            e.cwd = self.cwd.clone();
        }
        // The same text twice in a row is said once.
        if let Some(last) = self.out.last()
            && last.kind == e.kind
            && e.kind != Some(Kind::Tool)
            && last.text == e.text
        {
            return;
        }
        if e.kind == Some(Kind::Tool)
            && let Some(call) = &e.call
        {
            self.calls.insert(call.clone(), self.out.len());
        }
        self.out.push(e);
    }

    /// From here on, a Codex rollout's items alone: what its older lines
    /// gave is taken out, and the calls found again.
    fn items_now(&mut self) {
        if self.items {
            return;
        }
        self.items = true;
        let older = std::mem::take(&mut self.older);
        let mut i = 0;
        self.out.retain(|_| {
            let keep = !older.contains(&i);
            i += 1;
            keep
        });
        self.calls = self
            .out
            .iter()
            .enumerate()
            .filter_map(|(i, e)| Some((e.call.clone()?, i)))
            .collect();
    }

    fn said(&mut self, kind: Kind, at: Option<i64>, t: &str) {
        if let Some(t) = text(t, TEXT) {
            self.push(Event::said(kind, at, &t));
        }
    }

    fn call(&mut self, at: Option<i64>, call: Option<&str>, tool: Option<&str>, given: &Value) {
        self.push(Event {
            kind: Some(Kind::Tool),
            at,
            call: call.map(str::to_string),
            tool: tool.map(str::to_string),
            input: input(given),
            ..Event::default()
        });
    }

    /// A tool call's result, given to the call it answers.
    fn result(&mut self, call: Option<&str>, failed: bool, output: &Value) {
        let Some(&i) = call.and_then(|c| self.calls.get(c)) else {
            return;
        };
        let (size, said) = result_text(output);
        let e = &mut self.out[i];
        e.ended = Some(if failed { Ended::Failed } else { Ended::Ok });
        e.size = Some(size);
        e.error = failed.then(|| error_lines(&said)).filter(|e| !e.is_empty());
    }

    /// The person's message, but not what the agent's own app puts in
    /// their place: a command's output, a reminder, an interruption.
    fn prompt(&mut self, at: Option<i64>, t: &str) {
        let t = said(t);
        if t.is_empty() || t.starts_with("[Request interrupted") {
            return;
        }
        self.said(Kind::Prompt, at, &t);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    /// A transcript written by hand, in Claude Code's shape.
    const CLAUDE: &str = include_str!("../../fixtures/claude.jsonl");

    /// A rollout written by hand, in Codex's shape.
    const CODEX: &str = include_str!("../../fixtures/codex.jsonl");

    fn file(name: &str, text: &str) -> std::path::PathBuf {
        crate::tests::folder(&[(name, text)]).join(name)
    }

    fn kinds(events: &[Event]) -> Vec<Kind> {
        events.iter().filter_map(|e| e.kind).collect()
    }

    #[test]
    fn a_transcript_read_on_as_it_grows_is_read_as_it_would_be_whole() {
        let path = file("s.jsonl", "");
        let mut reading = Reading::default();
        // Written a piece at a time, with a line cut halfway: what's read
        // each time is what's whole, and at the end it's all there, once.
        let cut = CLAUDE.len() / 2;
        let half = CLAUDE[..cut].rfind('\n').map_or(0, |i| i + 1) + 7;
        for end in [half, cut, CLAUDE.len()] {
            std::fs::write(&path, &CLAUDE[..end]).expect("written");
            let so_far = reading.on(Agent::Claude, &path).len();
            assert_eq!(so_far, read(Agent::Claude, &path, 0).len());
        }
        assert_eq!(
            reading.on(Agent::Claude, &path),
            read(Agent::Claude, &path, 0).as_slice()
        );
        // Another file in its place, shorter: read again from its start.
        std::fs::write(&path, &CLAUDE[..half]).expect("written");
        assert_eq!(
            reading.on(Agent::Claude, &path),
            read(Agent::Claude, &path, 0).as_slice()
        );
        assert!(reading.on(Agent::Augment, &path).is_empty(), "no reader");
    }

    #[test]
    fn claude_codes_transcript_reads_as_events() {
        let path = file("s.jsonl", CLAUDE);
        let events = read(Agent::Claude, &path, 0);
        assert_eq!(
            kinds(&events),
            vec![
                Kind::Prompt,
                Kind::Reasoning,
                Kind::Words,
                Kind::Tool,
                Kind::Tool,
                Kind::Tool,
                Kind::Compacted,
                Kind::Prompt,
            ]
        );
        assert_eq!(
            events[0].text.as_deref(),
            Some("Add a --json flag to the list command")
        );
        assert_eq!(
            events[1].text.as_deref(),
            Some("The flag belongs in cli.rs.")
        );
        let read = &events[3];
        assert_eq!(
            (
                read.call.as_deref(),
                read.tool.as_deref(),
                read.ended,
                read.size
            ),
            (Some("toolu_1"), Some("Read"), Some(Ended::Ok), Some(12))
        );
        assert_eq!(
            read.input.as_deref(),
            Some(r#"{"file_path":"/w/src/cli.rs"}"#)
        );
        let bash = &events[4];
        assert_eq!(bash.ended, Some(Ended::Failed));
        assert!(
            bash.error
                .as_deref()
                .unwrap()
                .starts_with("error[E0308]: mismatched types")
        );
        assert!(
            !bash.input.as_deref().unwrap().contains("abcdefghijklmnop"),
            "secrets stripped: {:?}",
            bash.input
        );
        assert_eq!(events[5].ended, None, "no result yet");
        assert_eq!(events[7].text.as_deref(), Some("Now document it"));
        assert_eq!(
            events[0].at,
            kelve_core::Timestamp::parse("2026-11-10T10:00:00.000Z")
                .map(|t| t.0.timestamp_millis())
        );
    }

    #[test]
    fn a_transcript_is_read_from_a_time_on() {
        let path = file("s.jsonl", CLAUDE);
        let from = kelve_core::Timestamp::parse("2026-11-10T10:00:05.000Z")
            .expect("a time")
            .0
            .timestamp_millis();
        let events = read(Agent::Claude, &path, from);
        assert_eq!(
            kinds(&events),
            vec![Kind::Tool, Kind::Tool, Kind::Compacted, Kind::Prompt]
        );
        assert_eq!(
            events[0].ended,
            Some(Ended::Failed),
            "a call's result comes with it"
        );
    }

    #[test]
    fn codexs_rollout_reads_as_events() {
        let path = file("rollout.jsonl", CODEX);
        let events = read(Agent::Codex, &path, 0);
        assert_eq!(
            kinds(&events),
            vec![
                Kind::Prompt,
                Kind::Reasoning,
                Kind::Tool,
                Kind::Tool,
                Kind::Words,
                Kind::Compacted,
            ]
        );
        assert_eq!(events[0].text.as_deref(), Some("Add a --json flag"));
        assert_eq!(events[1].text.as_deref(), Some("Looking at the CLI first."));
        let shell = &events[2];
        assert_eq!(
            (shell.tool.as_deref(), shell.ended),
            (Some("shell"), Some(Ended::Failed))
        );
        assert_eq!(
            shell.input.as_deref(),
            Some(r#"{"command":["bash","-lc","cargo test"]}"#)
        );
        assert_eq!(shell.error.as_deref(), Some("error: could not compile"));
        let patch = &events[3];
        assert_eq!(
            (patch.tool.as_deref(), patch.ended),
            (Some("apply_patch"), Some(Ended::Ok))
        );
        assert_eq!(events[4].text.as_deref(), Some("Added the flag."));
    }

    #[test]
    fn codex_0_169s_rollout_reads_from_its_items_with_the_hooks_call_ids() {
        // A rollout of Codex 0.169.0 in code mode, kept from a run by hand
        // (16 November 2026), its folder and account taken out.
        let path = file(
            "items.jsonl",
            include_str!("../../fixtures/codex-items.jsonl"),
        );
        let events = read(Agent::Codex, &path, 0);
        let lines: Vec<String> = events
            .iter()
            .filter_map(|e| kelve_core::session::as_flow(e, Some(Agent::Codex), Some("/w/till")))
            .map(|l| l.text)
            .collect();
        // The person's words, twice (the request, and the answer resumed).
        let prompts: Vec<&Event> = events
            .iter()
            .filter(|e| e.kind == Some(Kind::Prompt))
            .collect();
        assert_eq!(prompts.len(), 2, "{lines:#?}");
        assert!(
            prompts[0]
                .text
                .as_deref()
                .unwrap_or_default()
                .starts_with("Every price we show")
        );
        // No step reads as `run exec`: each is what it was.
        assert!(!lines.iter().any(|l| l.contains("exec")), "{lines:#?}");
        assert!(lines.iter().any(|l| l.starts_with("run rg ")), "{lines:#?}");
        assert!(
            lines.iter().any(|l| l == "edit bank_export.py"),
            "{lines:#?}"
        );
        assert!(lines.iter().any(|l| l == "edit price.py"), "{lines:#?}");
        assert!(
            lines.iter().any(|l| l.starts_with("ask kelve: ")),
            "{lines:#?}"
        );
        // Calls by the ids its hooks give, and how each ended.
        let shell = events
            .iter()
            .find(|e| e.tool.as_deref() == Some("exec_command"))
            .unwrap();
        assert!(
            shell
                .call
                .as_deref()
                .unwrap_or_default()
                .starts_with("exec-")
        );
        assert_eq!(shell.ended, Some(Ended::Ok));
        // kelve's own words are its log's to place, not the transcript's.
        assert!(
            !lines.iter().any(|l| l.contains("before you say it's done")),
            "{lines:#?}"
        );
        assert_eq!(super::codex_model(&path).as_deref(), Some("gpt-6-luna"));
    }

    #[test]
    fn what_cant_be_read_is_nothing() {
        let missing = std::env::temp_dir().join("kelve-no-such-transcript.jsonl");
        assert!(read(Agent::Claude, &missing, 0).is_empty());
        let junk = file(
            "j.jsonl",
            "{\nnot json\n[1,2]\n\"x\"\n{\"type\":\"user\"}\n",
        );
        assert!(read(Agent::Claude, &junk, 0).is_empty());
        assert!(read(Agent::Codex, &junk, 0).is_empty());
        let path = file("s.jsonl", CLAUDE);
        assert!(read(Agent::Augment, &path, 0).is_empty(), "no reader");
    }

    #[test]
    fn gemini_clis_sessions_read_as_events_rewinds_and_all() {
        let path = file("session.jsonl", include_str!("../../fixtures/gemini.jsonl"));
        let events = read(Agent::Gemini, &path, 0);
        assert_eq!(
            kinds(&events),
            vec![
                Kind::Prompt,
                Kind::Reasoning,
                Kind::Words,
                Kind::Tool,
                Kind::Tool,
                Kind::Prompt,
            ]
        );
        assert_eq!(
            events[1].text.as_deref(),
            Some("Finding the command: It is in cli.ts.")
        );
        assert_eq!(
            (events[3].tool.as_deref(), events[3].ended),
            (Some("read_file"), Some(Ended::Ok))
        );
        assert_eq!(events[4].ended, Some(Ended::Failed));
        assert_eq!(events[4].error.as_deref(), Some("Error: 1 test failed"));
        assert_eq!(
            events[5].text.as_deref(),
            Some("Now document it"),
            "rewound past"
        );
        // Its older sessions, one document each.
        let old = file("session.json", include_str!("../../fixtures/gemini.json"));
        assert_eq!(read(Agent::Gemini, &old, 0).len(), 5);
    }

    #[test]
    fn qwen_codes_sessions_read_as_events() {
        let path = file("q.jsonl", include_str!("../../fixtures/qwen.jsonl"));
        let events = read(Agent::Qwen, &path, 0);
        assert_eq!(
            kinds(&events),
            vec![
                Kind::Prompt,
                Kind::Reasoning,
                Kind::Words,
                Kind::Tool,
                Kind::Tool,
                Kind::Compacted,
            ]
        );
        assert_eq!(events[3].ended, Some(Ended::Ok));
        assert_eq!(
            (events[4].ended, events[4].error.as_deref()),
            (Some(Ended::Failed), Some("Command exited with code 1"))
        );
        assert_eq!(events[0].cwd.as_deref(), Some("/work/ledger"));
    }

    #[test]
    fn copilot_clis_events_read_as_events_with_its_subagents_marked() {
        let path = file("events.jsonl", include_str!("../../fixtures/copilot.jsonl"));
        let events = read(Agent::Copilot, &path, 0);
        assert_eq!(
            kinds(&events),
            vec![
                Kind::Prompt,
                Kind::Reasoning,
                Kind::Words,
                Kind::Tool,
                Kind::Tool
            ]
        );
        assert_eq!(events[3].ended, Some(Ended::Ok));
        assert_eq!(events[3].size, Some(9));
        let theirs = &events[4];
        assert_eq!(
            (theirs.by.as_deref(), theirs.ended, theirs.error.as_deref()),
            (Some("sa1"), Some(Ended::Failed), Some("1 test failed"))
        );
    }

    #[test]
    fn cursors_transcripts_read_as_words_and_calls() {
        let path = file("c.jsonl", include_str!("../../fixtures/cursor.jsonl"));
        let events = read(Agent::Cursor, &path, 0);
        assert_eq!(
            kinds(&events),
            vec![Kind::Prompt, Kind::Words, Kind::Tool, Kind::Tool]
        );
        assert_eq!(events[0].text.as_deref(), Some("Add a --json flag"));
        assert_eq!(
            (events[3].tool.as_deref(), events[3].ended),
            (Some("StrReplace"), None)
        );
        // No times: read whole, or not at all.
        assert!(read(Agent::Cursor, &path, 1).is_empty());
    }

    #[test]
    fn a_subagents_own_transcript_is_read_with_the_call_that_started_it() {
        let main = r#"{"type":"user","cwd":"/w","timestamp":"2026-11-10T10:00:00.000Z","message":{"role":"user","content":"Add an export"}}
{"type":"assistant","cwd":"/w","timestamp":"2026-11-10T10:00:01.000Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"toolu_A","name":"Agent","input":{"description":"Find the routes","prompt":"Look","subagent_type":"Explore"}}]}}
{"type":"user","cwd":"/w","timestamp":"2026-11-10T10:00:09.000Z","toolUseResult":{"agentId":"abc","status":"completed"},"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_A","content":"Found."}]}}
"#;
        let sub = r#"{"type":"user","isSidechain":true,"agentId":"abc","timestamp":"2026-11-10T10:00:02.000Z","message":{"role":"user","content":"Look"}}
{"type":"assistant","isSidechain":true,"agentId":"abc","cwd":"/w","timestamp":"2026-11-10T10:00:03.000Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"s1","name":"Grep","input":{"pattern":"routes"}}]}}
{"type":"user","isSidechain":true,"agentId":"abc","timestamp":"2026-11-10T10:00:04.000Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"s1","content":"x"}]}}
"#;
        // No meta file: the session's own transcript ties the call to it.
        let dir = crate::tests::folder(&[
            ("sess.jsonl", main),
            ("sess/subagents/agent-abc.jsonl", sub),
            ("sess/subagents/agent-unrelated.jsonl", sub),
        ]);
        let read = read_with_subagents(Agent::Claude, &dir.join("sess.jsonl"), 0);
        assert_eq!(read.subagents.len(), 1, "{:?}", read.subagents);
        let s = &read.subagents[0];
        assert_eq!(
            (
                s.id.as_str(),
                s.description.as_str(),
                s.kind.as_deref(),
                s.call.as_deref()
            ),
            ("abc", "Find the routes", Some("Explore"), Some("toolu_A"))
        );
        let theirs: Vec<&Event> = read.events.iter().filter(|e| e.by.is_some()).collect();
        assert_eq!(theirs.len(), 2, "its brief and its call");
        assert_eq!(theirs[1].ended, Some(Ended::Ok));
        assert_eq!(read.events[0].cwd.as_deref(), Some("/w"));
        // The session's own reader still leaves a subagent's lines out.
        assert_eq!(
            read_with_subagents(Agent::Claude, &dir.join("sess.jsonl"), 0)
                .events
                .iter()
                .filter(|e| e.by.is_none())
                .count(),
            2
        );
        // With a meta file, it says what it was asked.
        std::fs::write(
            dir.join("sess/subagents/agent-abc.meta.json"),
            r#"{"agentType":"general-purpose","description":"Search the routes","toolUseId":"toolu_A"}"#,
        )
        .expect("written");
        let read = read_with_subagents(Agent::Claude, &dir.join("sess.jsonl"), 0);
        assert_eq!(read.subagents[0].description, "Search the routes");
        // A subagent started before the time read from isn't read.
        let late = kelve_core::Timestamp::parse("2026-11-10T10:00:05.000Z")
            .expect("a time")
            .0
            .timestamp_millis();
        assert!(
            read_with_subagents(Agent::Claude, &dir.join("sess.jsonl"), late)
                .subagents
                .is_empty()
        );
    }
}
