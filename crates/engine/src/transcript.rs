//! Reading the person's agent's own transcript of a session, loosely: the
//! person's messages, the agent's words between tool calls, its reasoning
//! summaries where a thinking block has text, and each tool call with how
//! it ended (`core::session::Event`). Claude Code's JSONL, then Codex's
//! rollout files. Each agent calls its format internal, so a line in a
//! shape kelve doesn't know is skipped, never an error; a file that can't
//! be read is nothing. Secrets are stripped as each text is read, and long
//! text clipped.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::Path;

use kelve_core::hook::Agent;
use kelve_core::redact::{redact, redact_value};
use kelve_core::session::{Ended, Event, Kind, Subagent, error_lines, said};
use kelve_core::text::clip;
use serde_json::Value;

/// The most of any one text read, in characters: more than a reduced
/// trace keeps, so it can choose.
pub const TEXT: usize = 8_000;
/// The most of a tool's input read, in characters.
pub const INPUT: usize = kelve_core::hook::STEP_INPUT;

/// A session's events from a time on (milliseconds; 0 for all), as its
/// agent's transcript at `path` has them. Only Claude Code's and Codex's
/// are read; any other agent's is nothing.
pub fn read(agent: Agent, path: &Path, from: i64) -> Vec<Event> {
    match whole(agent, path, false) {
        Some(reader) => since(reader.out, from),
        None => Vec::new(),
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
    let file = std::fs::File::open(path).ok()?;
    let lines = BufReader::new(file)
        .lines()
        .map_while(Result::ok)
        .filter_map(|l| serde_json::from_str::<Value>(&l).ok());
    let mut reader = Reader {
        subagent,
        ..Reader::default()
    };
    match agent {
        Agent::Claude => lines.for_each(|v| reader.claude(&v)),
        Agent::Codex => lines.for_each(|v| reader.codex(&v)),
        _ => return None,
    }
    Some(reader)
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
/// call's result (`toolUseResult.agentId`). Codex's subagents aren't read:
/// its docs don't say how they're kept.
pub fn read_with_subagents(agent: Agent, path: &Path, from: i64) -> Read {
    let Some(reader) = whole(agent, path, false) else {
        return Read::default();
    };
    let links = reader.links.clone();
    let briefs = reader.briefs.clone();
    let events = since(reader.out, from);
    if agent != Agent::Claude {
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
            let theirs: Vec<Event> = whole(Agent::Claude, &file, true)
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

    /// A line of Claude Code's transcript: `user` and `assistant` lines,
    /// their `message.content` a string or blocks (`text`, `thinking`,
    /// `tool_use`, `tool_result`). Subagents' lines, kelve's own reminders
    /// (`isMeta`) and the rest are skipped; a compaction's summary is a
    /// compaction.
    fn claude(&mut self, v: &Value) {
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

    /// The person's message, but not what the agent's own app puts in
    /// their place: a command's output, a reminder, an interruption.
    fn prompt(&mut self, at: Option<i64>, t: &str) {
        let t = said(t);
        if t.is_empty() || t.starts_with("[Request interrupted") {
            return;
        }
        self.said(Kind::Prompt, at, &t);
    }

    /// A line of a Codex rollout: `{timestamp, type, payload}`. The
    /// person's messages from `event_msg` `user_message`, which has only
    /// what they typed; the agent's words, reasoning summaries and tool
    /// calls and their output from `response_item`; `compacted`.
    fn codex(&mut self, v: &Value) {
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

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    /// A transcript written by hand, in Claude Code's shape.
    const CLAUDE: &str = r#"{"type":"queue-operation","operation":"enqueue","timestamp":"2026-11-10T09:59:59.000Z","sessionId":"s"}
{"type":"user","timestamp":"2026-11-10T10:00:00.000Z","message":{"role":"user","content":"Add a --json flag to the list command"}}
{"type":"user","isMeta":true,"timestamp":"2026-11-10T10:00:00.100Z","message":{"role":"user","content":"Caveat: a reminder"}}
{"type":"assistant","timestamp":"2026-11-10T10:00:01.000Z","message":{"role":"assistant","content":[{"type":"thinking","thinking":"","signature":"abc"}]}}
{"type":"assistant","timestamp":"2026-11-10T10:00:02.000Z","message":{"role":"assistant","content":[{"type":"thinking","thinking":"The flag belongs in cli.rs.","signature":"abc"}]}}
{"type":"assistant","timestamp":"2026-11-10T10:00:03.000Z","message":{"role":"assistant","content":[{"type":"text","text":"Reading the command first."},{"type":"tool_use","id":"toolu_1","name":"Read","input":{"file_path":"/w/src/cli.rs"}}]}}
{"type":"user","timestamp":"2026-11-10T10:00:04.000Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"fn main() {}"}]},"toolUseResult":{"type":"text"}}
{"type":"assistant","timestamp":"2026-11-10T10:00:05.000Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"toolu_2","name":"Bash","input":{"command":"export API_TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123456789 && cargo test"}}]}}
{"type":"user","timestamp":"2026-11-10T10:00:06.000Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_2","is_error":true,"content":[{"type":"text","text":"error[E0308]: mismatched types\n --> src/cli.rs:3"}]}]}}
{"type":"assistant","isSidechain":true,"timestamp":"2026-11-10T10:00:06.500Z","message":{"role":"assistant","content":[{"type":"text","text":"A subagent's words"}]}}
{"type":"assistant","timestamp":"2026-11-10T10:00:07.000Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"toolu_3","name":"Edit","input":{"file_path":"/w/src/cli.rs"}}]}}
{"type":"something-new","timestamp":"2026-11-10T10:00:07.500Z","whatever":[1,2,3]}
not json at all
{"type":"user","timestamp":"2026-11-10T10:00:08.000Z","message":{"role":"user","content":[{"type":"text","text":"[Request interrupted by user]"}]}}
{"type":"user","timestamp":"2026-11-10T10:00:09.000Z","message":{"role":"user","content":[{"type":"text","text":"<local-command-stdout>ok</local-command-stdout>"}]}}
{"type":"user","isCompactSummary":true,"timestamp":"2026-11-10T10:00:10.000Z","message":{"role":"user","content":"This session is being continued"}}
{"type":"user","timestamp":"2026-11-10T10:00:11.000Z","message":{"role":"user","content":[{"type":"text","text":"Now document it"}]}}
{"type":"assistant","timestamp":"2026-11-10T10:00:12.000Z","message":{"role":"assistant","content":"not blocks"}}
"#;

    /// A rollout written by hand, in Codex's shape.
    const CODEX: &str = r#"{"timestamp":"2026-11-10T10:00:00.000Z","type":"session_meta","payload":{"id":"x","cwd":"/w"}}
{"timestamp":"2026-11-10T10:00:00.100Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>…</environment_context>"}]}}
{"timestamp":"2026-11-10T10:00:00.200Z","type":"event_msg","payload":{"type":"user_message","message":"Add a --json flag"}}
{"timestamp":"2026-11-10T10:00:01.000Z","type":"response_item","payload":{"type":"reasoning","summary":[{"type":"summary_text","text":"Looking at the CLI first."}],"encrypted_content":"zzz"}}
{"timestamp":"2026-11-10T10:00:01.500Z","type":"response_item","payload":{"type":"reasoning","summary":[],"encrypted_content":"zzz"}}
{"timestamp":"2026-11-10T10:00:02.000Z","type":"response_item","payload":{"type":"function_call","name":"shell","arguments":"{\"command\":[\"bash\",\"-lc\",\"cargo test\"]}","call_id":"call_1"}}
{"timestamp":"2026-11-10T10:00:03.000Z","type":"response_item","payload":{"type":"function_call_output","call_id":"call_1","output":"{\"output\":\"error: could not compile\\n\",\"metadata\":{\"exit_code\":101,\"duration_seconds\":1.2}}"}}
{"timestamp":"2026-11-10T10:00:04.000Z","type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","input":"*** Begin Patch\n*** Update File: src/cli.rs\n*** End Patch","call_id":"call_2","status":"completed"}}
{"timestamp":"2026-11-10T10:00:05.000Z","type":"response_item","payload":{"type":"custom_tool_call_output","call_id":"call_2","output":"Exit code: 0\nWall time: 0 seconds\nOutput:\nSuccess."}}
{"timestamp":"2026-11-10T10:00:05.500Z","type":"event_msg","payload":{"type":"agent_message","message":"Added the flag."}}
{"timestamp":"2026-11-10T10:00:06.000Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Added the flag."}]}}
{"timestamp":"2026-11-10T10:00:07.000Z","type":"compacted","payload":{"message":"summary"}}
{"timestamp":"2026-11-10T10:00:08.000Z","type":"turn_context","payload":{"cwd":"/w","model":"m"}}
{"timestamp":"2026-11-10T10:00:09.000Z","type":"response_item","payload":{"type":"web_search_call","status":"completed"}}
"#;

    fn file(name: &str, text: &str) -> std::path::PathBuf {
        crate::tests::folder(&[(name, text)]).join(name)
    }

    fn kinds(events: &[Event]) -> Vec<Kind> {
        events.iter().filter_map(|e| e.kind).collect()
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
        assert!(read(Agent::Gemini, &path, 0).is_empty(), "no reader yet");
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
