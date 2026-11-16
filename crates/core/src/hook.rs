//! What kelve's hook reads in each of the person's agent's events,
//! whichever agent: the session, the folder, the tool and what it was
//! given, how a call ended, what the person said, and what the session log
//! keeps of it (`step`). Each agent's events, and what each is, are its
//! adapter's (`agents`); what's here holds for all of them. One command,
//! `kelve moment`, naming the agent and the event, runs on each. No IO.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::agents::{self, Agent, Lands};
use crate::flow::Verb;

/// A moment in the agent's work, as kelve's hook takes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Moment {
    /// Which of kelve's moments it is (`agents::Moment`).
    pub at: agents::Moment,
    /// What kelve does there: `start`, `compacted`, `prompt`, `subagent`
    /// (one starts), `hand` (the agent hands a subagent work: the lines for
    /// that, and keep what it's asked), `before` (about to use a tool, where
    /// it takes text then), `read`, `edit`, `ran`, `failed`, `back` (after a
    /// tool; `back`, a subagent reported back), `next` (about
    /// to call its model: what was kept for it, and its latest words),
    /// `plan`, `question` (put to the person, where the call can be
    /// refused), `end` (about to say it's done); or `logged`: kelve only
    /// keeps it in the session log.
    pub what: String,
    pub session: String,
    /// The subagent it happened in, by the agent's id for it; None for the
    /// agent itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// A subagent's kind, as the agent names it (`Explore`): as it starts,
    /// or as it's handed its work.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub cwd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The command it ran, as a key for knowing when the same thing passes,
    /// with secrets stripped; or the tool and the file. What the command
    /// printed and what an edit wrote never go here: the session log keeps
    /// only a clip of a tool's input and the first lines of an error
    /// (`step`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The whole command it runs, or ran, as typed, with secrets stripped
    /// and clipped (`RAN`): what its intents are read from
    /// (`command::intents`). What it printed never goes here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ran: Option<String>,
    /// The tool it used, or is about to, as the agent names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// The agent can't be given text now: keep it for its next `next`.
    pub hold: bool,
    /// What the lines are matched against, short and with secrets
    /// stripped: the person's message (`PROMPT`), what a subagent is
    /// asked, the plan, the question, a failed call's error, or the
    /// agent's last message as it's about to say it's done.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// About to say it's done again, after kelve held its end once: the
    /// agent's turn already went on for a hook.
    pub again: bool,
    /// What the session log keeps of this event (`step`), when it keeps
    /// anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<Step>,
    /// Where the agent keeps its own transcript of the session, when its
    /// event says (`engine::transcript`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transcript: Option<String>,
    /// The tool call's id, as the agent names it, before it or after.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call: Option<String>,
}

/// What the session log keeps of one event in the agent's work: the
/// person's message, a tool call and how it ended, the agent's words, a
/// subagent starting, the agent's last message as its turn (or a
/// subagent's) ends, or that it compacted its conversation. Every text is
/// clipped and has its secrets stripped. Kept on the person's computer, in
/// order, a month (`store::session_log`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// What it is, as `session::Kind` names it.
    pub kind: String,
    /// The tool call's id, as the agent names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// What the tool was given, as JSON, clipped (`STEP_INPUT`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    /// `ok` or `failed`, when the event says how it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<String>,
    /// How much its result held, in characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<i64>,
    /// The first lines of what a failed call said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The person's message, the agent's words, a subagent's brief, or the
    /// last message of a turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The subagent it happened in, by the agent's id for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subagent: Option<String>,
}

/// The most of a tool's input the log keeps, in characters.
pub const STEP_INPUT: usize = 2_000;
/// The most of the agent's words the log keeps, in characters.
pub const STEP_TEXT: usize = 4_000;

/// Text from an event, secrets stripped and clipped; None for none.
fn clean(text: &str, max: usize) -> Option<String> {
    let t = crate::text::clip(crate::redact::redact(text).trim(), max);
    (!t.is_empty()).then_some(t)
}

/// What the session log keeps of an agent's event, at one of kelve's
/// moments, if anything. Never anything but the fields named here: not
/// Cursor's `user_email`, nor anything else the event carries.
pub fn step(at: agents::Moment, on: &str, event: &Value) -> Option<Step> {
    use crate::session::Kind;
    let subagent = first_str(event, &["agent_id", "agentId", "subagent_id"]);
    let kind = |k: Kind| Step {
        kind: k.name().into(),
        subagent: subagent.clone(),
        ..Step::default()
    };
    let said = |keys: &[&str]| first_str(event, keys).and_then(|t| clean(&t, STEP_TEXT));
    match at {
        agents::Moment::Prompt => Some(Step {
            text: prompt_of(event),
            ..kind(Kind::Prompt)
        }),
        // Antigravity's first request of a turn carries the person's
        // message.
        agents::Moment::Batch if event.get("invocationNum").and_then(Value::as_i64) == Some(0) => {
            Some(Step {
                text: prompt_of(event),
                ..kind(Kind::Prompt)
            })
        }
        agents::Moment::Compacted => Some(kind(Kind::Compacted)),
        agents::Moment::Said => Some(Step {
            text: said(&["text"]),
            ..kind(if on.to_lowercase().contains("thought") {
                Kind::Reasoning
            } else {
                Kind::Words
            })
        }),
        agents::Moment::SubagentStart => Some(Step {
            text: said(&["task", "agent_type", "subagent_type", "agentName"]),
            ..kind(Kind::Subagent)
        }),
        agents::Moment::TurnEnd | agents::Moment::SubagentEnd => Some(Step {
            text: said(&[
                "last_assistant_message",
                "prompt_response",
                "response",
                "summary",
                "task_result",
            ]),
            ..kind(Kind::TurnEnd)
        }),
        agents::Moment::AfterTool => {
            let (tool, input, response) = call_of(event);
            let (failed, error) = failed_call(on, event, &input, &response);
            let error = failed
                .then(|| {
                    error.or_else(|| {
                        ["stderr", "error", "output", "stdout", "llmContent"]
                            .iter()
                            .filter_map(|k| response.get(*k).and_then(Value::as_str))
                            .chain(response.as_str())
                            .find(|t| !t.trim().is_empty())
                            .map(str::to_string)
                    })
                })
                .flatten()
                .map(|e| crate::session::error_lines(&e))
                .filter(|e| !e.is_empty());
            let input = (!input.is_null()).then(|| {
                let text =
                    serde_json::to_string(&crate::redact::redact_value(&input)).unwrap_or_default();
                crate::text::clip(&crate::redact::redact(&text), STEP_INPUT)
            });
            Some(Step {
                call: call_id(event),
                tool: (!tool.is_empty()).then_some(tool),
                input,
                ended: Some(if failed { "failed" } else { "ok" }.into()),
                size: size_of(&response),
                error,
                ..kind(Kind::Tool)
            })
        }
        _ => None,
    }
}
/// How much a tool's result held, in characters: its text where it has
/// text, else all of it as JSON; None when the event has none.
fn size_of(response: &Value) -> Option<i64> {
    let count = |s: &str| i64::try_from(s.chars().count()).unwrap_or(i64::MAX);
    match response {
        Value::Null => None,
        Value::String(s) => Some(count(s)),
        other => {
            let texts: Vec<&str> = ["stdout", "stderr", "output", "content", "llmContent"]
                .iter()
                .filter_map(|k| other.get(*k).and_then(Value::as_str))
                .collect();
            Some(if texts.is_empty() {
                count(&other.to_string())
            } else {
                texts.iter().map(|t| count(t)).sum()
            })
        }
    }
}

/// Where the agent keeps its transcript, as its event says: an absolute
/// path, or none.
pub fn transcript_of(event: &Value) -> Option<String> {
    first_str(event, &["transcript_path", "transcriptPath"])
        .filter(|p| p.starts_with('/') || p.chars().nth(1) == Some(':'))
}

/// A tool call's id, as the agent's event names it.
fn call_id(event: &Value) -> Option<String> {
    first_str(event, &["tool_use_id", "toolUseId", "tool_call_id"])
        .or_else(|| event.get("toolCall").and_then(|c| first_str(c, &["id"])))
}

/// A tool call's name, what it was given and what came back, from each
/// agent's after-tool event.
fn call_of(event: &Value) -> (String, Value, Value) {
    let call = event.get("toolCall");
    let input = unstring(
        ["tool_input", "toolArgs"]
            .iter()
            .find_map(|k| event.get(*k))
            .or_else(|| call.and_then(|c| c.get("args")))
            .unwrap_or(&Value::Null),
    );
    let tool = first_str(event, &["tool_name", "toolName"])
        .or_else(|| call.and_then(|c| first_str(c, &["name"])))
        .unwrap_or_default();
    let response = unstring(
        ["tool_response", "tool_output", "toolResult", "tool_result"]
            .iter()
            .find_map(|k| event.get(*k))
            .unwrap_or(&Value::Null),
    );
    (tool, input, response)
}

/// Whether a tool call failed: the event says so, or an error came with
/// it, or the command exited badly; and the error, when one came.
fn failed_call(on: &str, event: &Value, input: &Value, response: &Value) -> (bool, Option<String>) {
    let ran = ran_in(input);
    let error = first_str(event, &["error", "error_message", "tool_error"]).or_else(|| {
        response
            .get("error")
            .and_then(Value::as_str)
            .filter(|e| !e.is_empty())
            .map(str::to_string)
    });
    let bad_result = response
        .get("resultType")
        .or_else(|| response.get("result_type"))
        .and_then(Value::as_str)
        .is_some_and(|r| r != "success");
    let failed = on.to_lowercase().contains("failure")
        || event.get("tool_is_error").and_then(Value::as_bool) == Some(true)
        || error.is_some()
        || exit_code(response).is_some_and(|c| c != 0)
        || bad_result
        || response.get("interrupted").and_then(Value::as_bool) == Some(true)
        || ran
            .as_deref()
            .is_some_and(|c| failed_behind_filter(c, response));
    (failed, error)
}

/// The most of the person's message the hook passes on, in characters.
pub const PROMPT: usize = 4_000;

/// What the person sent, as each agent's event gives it: `prompt` in most,
/// `user_prompt` in Augment's, `lastUserInput` in Antigravity's. Short,
/// secrets stripped; None when there's none.
fn prompt_of(event: &Value) -> Option<String> {
    let text = first_str(
        event,
        &["prompt", "user_prompt", "userPrompt", "lastUserInput"],
    )?;
    let text = crate::text::clip(crate::redact::redact(&text).trim(), PROMPT);
    (!text.is_empty()).then_some(text)
}

/// What a pipe's last stage can be that only shows some of what came
/// before: the command exits as it does, whatever came before did.
const FILTERS: [&str; 10] = [
    "tail", "head", "grep", "rg", "less", "more", "cat", "tee", "sed", "awk",
];

/// What a command can start with that only reads or searches: its output
/// may say "error" without anything having failed.
const LOOKS: [&str; 16] = [
    "cat", "grep", "rg", "find", "ls", "git", "echo", "printf", "sed", "awk", "head", "tail", "jq",
    "wc", "diff", "less",
];

/// A command's stages, split at each pipe outside quotes: `a | b` is two,
/// `a || b` one.
fn stages(command: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut quote) = (0, None);
    let bytes = command.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        match (quote, b) {
            (None, b'\'' | b'"') => quote = Some(b),
            (Some(q), _) if b == q => quote = None,
            (None, b'|') if bytes.get(i + 1) != Some(&b'|') && (i == 0 || bytes[i - 1] != b'|') => {
                out.push(command[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(command[start..].trim());
    out
}

/// The commands run one after another (`a && b`, `a; b`), split outside
/// quotes, each trimmed.
fn commands(command: &str) -> Vec<&str> {
    let bytes = command.as_bytes();
    let (mut start, mut quote) = (0, None);
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        match (quote, b) {
            (None, b'\'' | b'"') => quote = Some(b),
            (Some(q), _) if b == q => quote = None,
            (None, b';') => {
                out.push(command[start..i].trim());
                start = i + 1;
            }
            (None, b'&') if bytes.get(i + 1) == Some(&b'&') => {
                out.push(command[start..i].trim());
                start = i + 2;
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(command[start.min(command.len())..].trim());
    out.retain(|c| !c.is_empty());
    out
}

/// The command that matters of several run one after another: the last
/// that does something besides moving, reading or searching (`ls; cargo
/// test | tail; ls` is `cargo test | tail`), else the last. And whether
/// others follow it, so the whole's exit isn't its own.
fn main_command(command: &str) -> (&str, bool) {
    let all = commands(command);
    let looks = |c: &str| {
        let first = first_word(stages(c).first().copied().unwrap_or_default());
        first == "cd" || LOOKS.contains(&first)
    };
    match all.iter().rposition(|c| !looks(c)) {
        Some(at) => (all[at], at + 1 < all.len()),
        None => (all.last().copied().unwrap_or(command.trim()), false),
    }
}

fn first_word(stage: &str) -> &str {
    stage.split_whitespace().next().unwrap_or_default()
}

/// Whether a command's last stage is a filter: then its exit code is the
/// filter's, and says nothing of the rest.
fn filtered(command: &str) -> bool {
    let s = stages(command);
    s.len() > 1 && s.last().is_some_and(|l| FILTERS.contains(&first_word(l)))
}

static CD: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| crate::text::re(r"^cd\s+\S+\s*&&\s*"));
static REDIRECT: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| crate::text::re(r"\s+\d?>&\d|\s+\d?>\s*/dev/null"));

/// A command as kelve knows it again, when the same thing is run once more:
/// the last of several run one after another, without moving into a folder
/// first, what only shows part of its output, or where its errors go.
/// `cd app && cargo test 2>&1 | tail -40` is `cargo test`, as `cargo test |
/// head` and `ls && cargo test` are.
pub fn command_key(command: &str) -> String {
    let mut c = main_command(command).0;
    while let Some(m) = CD.find(c) {
        c = &c[m.end()..];
    }
    let mut s = stages(c);
    while s.len() > 1 && s.last().is_some_and(|l| FILTERS.contains(&first_word(l))) {
        s.pop();
    }
    let c = REDIRECT.replace_all(&s.join(" | "), "").to_string();
    c.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A line that says something failed, as build and test tools print it.
static FAILURE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(
        r"(?m)^\s*(?:error(?:\[[A-Z]*\d+\])?:|test result: FAILED|FAILED\b|FAIL\b|--- FAIL|Traceback \(most recent call last\)|npm ERR!|fatal:|[A-Z]\w*(?:Error|Exception):)|\berror TS\d+:",
    )
});

/// Whether what a command printed shows it failed, when its exit code
/// can't: it was piped into a filter, or other commands followed it, and it
/// didn't only read or search.
fn failed_behind_filter(command: &str, response: &Value) -> bool {
    let (main, followed) = main_command(command);
    let first = stages(main)
        .first()
        .map(|s| first_word(CD.replace(s, "").as_ref()).to_string())
        .unwrap_or_default();
    if !(filtered(main) || followed) || LOOKS.contains(&first.as_str()) {
        return false;
    }
    let text = ["stdout", "stderr", "output"]
        .iter()
        .filter_map(|k| response.get(*k).and_then(Value::as_str))
        .chain(response.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    FAILURE.is_match(&text)
}

/// The first of these fields that holds text, at the top of a value.
fn first_str(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().filter_map(|k| v.get(*k)).find_map(|x| {
        x.as_str()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
    })
}

/// A value, or the JSON a string of it holds.
fn unstring(v: &Value) -> Value {
    match v {
        Value::String(s) => serde_json::from_str(s).unwrap_or_else(|_| v.clone()),
        other => other.clone(),
    }
}

/// The files a patch touches: Codex's `*** Update File: <path>`.
fn patched(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            ["*** Update File:", "*** Add File:"]
                .iter()
                .find_map(|p| l.strip_prefix(p))
                .map(|p| p.trim().to_string())
        })
        .collect()
}

/// The file a shell command only reads, when that's all it does:
/// `cat src/x.rs`, `sed -n '1,40p' src/x.rs`, `head src/x.rs`.
fn read_by(command: &str) -> Option<String> {
    let words: Vec<&str> = command.split_whitespace().collect();
    let (&first, rest) = words.split_first()?;
    if command.contains(['|', '>', ';', '&'])
        || !["cat", "head", "tail", "sed", "nl", "less", "bat"].contains(&first)
    {
        return None;
    }
    let files: Vec<&str> = rest
        .iter()
        .copied()
        .filter(|w| {
            !w.starts_with('-') && !w.starts_with('\'') && !w.starts_with('"') && w.contains('.')
        })
        .collect();
    match files.as_slice() {
        [one] => Some(one.trim_matches(['\'', '"']).to_string()),
        _ => None,
    }
}

/// The exit code a tool's response says, when it says one.
fn exit_code(response: &Value) -> Option<i64> {
    for k in ["exit_code", "exitCode", "exit", "returnCode", "code"] {
        if let Some(c) = response.get(k).and_then(Value::as_i64) {
            return Some(c);
        }
    }
    if let Some(c) = response
        .get("metadata")
        .and_then(|m| m.get("exit"))
        .and_then(Value::as_i64)
    {
        return Some(c);
    }
    let text = response.as_str().map(str::to_string).or_else(|| {
        first_str(
            response,
            &["output", "stdout", "textResultForLlm", "llmContent"],
        )
    })?;
    let lower = text.to_lowercase();
    for p in ["exit code:", "exit code", "exit status", "exited with code"] {
        if let Some(at) = lower.find(p) {
            let n: String = lower[at + p.len()..]
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(n) = n.parse() {
                return Some(n);
            }
        }
    }
    None
}

/// The folder a command moves to before it does anything else: `cd x &&
/// cargo test` works in `x`.
pub fn moved_to(command: &str) -> Option<String> {
    let first = commands(command).into_iter().next()?;
    match crate::command::words(first).as_slice() {
        [cd, dir] if cd == "cd" => Some(dir.clone()),
        _ => None,
    }
}
/// An agent's event, as kelve takes it: None for one it neither acts on
/// nor keeps anything of, or one another agent ran this agent's hook for.
/// `on` is the event, as the installed command names it.
pub fn moment(agent: Agent, on: &str, event: &Value) -> Option<Moment> {
    if agent.foreign(event) {
        return None;
    }
    let at = agent.moment(on, event)?;
    let hook = agent.hook(on)?;
    let speaks = hook.ways.iter().any(|w| w.lands != Lands::Refusal);
    let refuses = hook.ways.iter().any(|w| w.lands == Lands::Refusal);
    let (tool, input, response) = call_of(event);
    let verb = agent.verb(&tool);
    let session = first_str(
        event,
        &[
            "session_id",
            "sessionId",
            "conversation_id",
            "conversationId",
        ],
    )
    .unwrap_or_default();
    let root = ["workspace_roots", "workspacePaths", "workspaceRoots"]
        .iter()
        .find_map(|k| event.get(*k).and_then(|v| v.get(0)).and_then(Value::as_str))
        .map(str::to_string);
    let cwd = first_str(event, &["cwd"])
        .or_else(|| first_str(&input, &["Cwd", "cwd"]))
        .or(root)
        .unwrap_or_default();
    let mut m = Moment {
        at,
        what: "logged".into(),
        session,
        by: first_str(event, &["agent_id", "agentId", "subagent_id"]),
        kind: first_str(event, &["agent_type", "agentType", "subagent_type"]),
        cwd,
        file: None,
        command: None,
        ran: None,
        tool: (!tool.is_empty()).then(|| tool.clone()),
        hold: false,
        text: None,
        again: false,
        step: step(at, on, event),
        transcript: transcript_of(event),
        call: call_id(event),
    };
    let own = tool.to_lowercase().contains("kelve");
    let what = match at {
        agents::Moment::Start if speaks => Some("start"),
        agents::Moment::Compacted => Some("compacted"),
        agents::Moment::Prompt if speaks => {
            m.text = prompt_of(event);
            Some("prompt")
        }
        agents::Moment::Batch if speaks => Some("next"),
        agents::Moment::SubagentStart if speaks => {
            m.text = first_str(event, &["task", "prompt"]).and_then(|t| clean(&t, PROMPT));
            Some("subagent")
        }
        // Handing a subagent its work: the lines for handing work off, where
        // the agent takes text before a tool; and where it takes text as
        // the subagent starts, what it's asked, kept for then.
        agents::Moment::BeforeTool
            if verb == Some(Verb::Hand)
                && (speaks || agent.speaks_at(agents::Moment::SubagentStart)) =>
        {
            m.kind = first_str(
                &input,
                &["subagent_type", "agent_type", "agentType", "agent"],
            );
            m.text = Some(strings_of(
                &input,
                &["prompt", "description", "message", "task"],
            ))
            .filter(|t| !t.is_empty());
            Some("hand")
        }
        agents::Moment::Plan | agents::Moment::Question if refuses => {
            m.text = Some(strings_of(&input, &[])).filter(|t| !t.is_empty());
            Some(if at == agents::Moment::Plan {
                "plan"
            } else {
                "question"
            })
        }
        agents::Moment::BeforeTool if speaks && !own => before(&mut m, verb, &input),
        agents::Moment::AfterTool if !own => {
            m.hold = !speaks
                && agent
                    .ways(agents::Moment::Batch)
                    .iter()
                    .any(|(_, w)| w.lands == Lands::NextRequest);
            (speaks || m.hold)
                .then(|| after(&mut m, on, event, verb, &input, &response))
                .flatten()
        }
        agents::Moment::TurnEnd | agents::Moment::SubagentEnd | agents::Moment::TaskDone
            if speaks =>
        {
            m.again = continued(event);
            m.text = m.step.as_ref().and_then(|s| s.text.clone());
            Some("end")
        }
        _ => None,
    };
    match what {
        Some(what) => m.what = what.into(),
        None if m.step.is_none() => return None,
        None => m.hold = false,
    }
    Some(m)
}

/// Whether the agent's turn is already going on for a hook, as its event
/// says: Claude Code's `stop_hook_active` and those shaped like it, or
/// Cursor's count of follow-ups.
fn continued(event: &Value) -> bool {
    ["stop_hook_active", "stopHookActive"]
        .iter()
        .any(|k| event.get(*k).and_then(Value::as_bool) == Some(true))
        || event
            .get("loop_count")
            .and_then(Value::as_i64)
            .is_some_and(|n| n > 0)
}

/// The text in a tool's input, short and with secrets stripped: its fields
/// named in `keys` where it has them, else every text in it, in order.
fn strings_of(input: &Value, keys: &[&str]) -> String {
    fn all(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) if !s.trim().is_empty() => out.push(s.trim().to_string()),
            Value::Array(a) => a.iter().for_each(|x| all(x, out)),
            Value::Object(o) => o.values().for_each(|x| all(x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for k in keys {
        if let Some(v) = input.get(*k) {
            all(v, &mut out);
        }
    }
    if out.is_empty() {
        all(input, &mut out);
    }
    clean(&out.join(" / "), PROMPT).unwrap_or_default()
}

/// The command a tool ran, when it ran one: as kelve knows it again
/// (`command_key`), secrets stripped, from the folder it moved to first.
fn ran(m: &mut Moment, input: &Value) -> Option<String> {
    let ran = ran_in(input)?;
    // A command that moves first (`cd x && …`) works there, as in another
    // worktree: that's the folder its moment is about.
    if let Some(dir) = moved_to(&ran) {
        m.cwd = absolute(&m.cwd, &dir);
    }
    m.ran = Some(crate::text::clip(&crate::redact::redact(&ran), RAN));
    // Stripped of secrets: `export TOKEN=… && curl` is typed with them in.
    Some(crate::redact::redact(&command_key(&ran)))
}

/// The most of a command the hook passes on whole, in characters.
pub const RAN: usize = 2_000;

/// The command a tool's input runs, as typed: none for a patch.
fn ran_in(input: &Value) -> Option<String> {
    first_str(input, &["command", "CommandLine", "command_line", "cmd"])
        .filter(|c| !c.contains("*** Begin Patch"))
        .map(|c| c.trim().to_string())
}

/// The whole command a tool's input runs, as typed, secrets stripped:
/// none for a patch.
pub fn command_line(input: &Value) -> Option<String> {
    ran_in(input).map(|c| crate::redact::redact(&c))
}

/// The command a tool's input runs, as kelve knows it again
/// (`command_key`), secrets stripped: none for a patch.
pub fn command_in(input: &Value) -> Option<String> {
    ran_in(input).map(|c| crate::redact::redact(&command_key(&c)))
}

/// The file a tool is for, as its input names it, or as a patch does.
pub fn file_in(input: &Value) -> Option<String> {
    first_str(
        input,
        &[
            "file_path",
            "filePath",
            "path",
            "AbsolutePath",
            "TargetFile",
            "notebook_path",
            "target_file",
        ],
    )
    .or_else(|| {
        ["command", "patch", "input"]
            .iter()
            .filter_map(|k| input.get(*k).and_then(Value::as_str))
            .chain(input.as_str())
            .find_map(|t| patched(t).into_iter().next())
    })
}

/// About to use a tool: the file or the command, where there is one.
fn before(m: &mut Moment, verb: Option<Verb>, input: &Value) -> Option<&'static str> {
    if verb == Some(Verb::Run) {
        let command = ran(m, input)?;
        m.file = read_by(&command).map(|f| absolute(&m.cwd, &f));
        m.command = Some(command);
    } else {
        m.file = Some(absolute(&m.cwd, &file_in(input)?));
        m.command = Some(format!(
            "{} {}",
            m.tool.as_deref().unwrap_or_default(),
            m.file.as_deref().unwrap_or_default()
        ));
    }
    Some("before")
}

/// A tool call ended: it failed, read, edited or ran something, or a
/// subagent it handed work reported back.
fn after(
    m: &mut Moment,
    on: &str,
    event: &Value,
    verb: Option<Verb>,
    input: &Value,
    response: &Value,
) -> Option<&'static str> {
    let tool = m.tool.clone().unwrap_or_default();
    let command = if verb == Some(Verb::Run) {
        ran(m, input)
    } else {
        None
    };
    let file = file_in(input);
    if failed_call(on, event, input, response).0 {
        m.command = command.or_else(|| file.as_ref().map(|f| format!("{tool} {f}")));
        m.text = m.step.as_ref().and_then(|s| s.error.clone());
        return Some("failed");
    }
    let what = match verb? {
        Verb::Run => {
            let command = command?;
            let what = match read_by(&command) {
                Some(f) => {
                    m.file = Some(absolute(&m.cwd, &f));
                    "read"
                }
                None => "ran",
            };
            m.command = Some(command);
            return Some(what);
        }
        Verb::Read => "read",
        Verb::Edit => "edit",
        Verb::Hand => return Some("back"),
        _ => return None,
    };
    m.file = Some(absolute(&m.cwd, &file?));
    m.command = Some(format!("{tool} {}", m.file.as_deref().unwrap_or_default()));
    Some(what)
}

/// A path, made absolute against the folder the agent works in. One from
/// the home folder (`~/x`) stays as it is: kelve knows where home is.
fn absolute(cwd: &str, path: &str) -> String {
    if path.starts_with('/')
        || path == "~"
        || path.starts_with("~/")
        || path.chars().nth(1) == Some(':')
        || cwd.is_empty()
    {
        path.to_string()
    } else {
        format!(
            "{}/{}",
            cwd.trim_end_matches('/'),
            path.trim_start_matches("./")
        )
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use serde_json::json;

    /// What kelve acts on at an event: the moment without what the log
    /// keeps, and none for an event only logged.
    fn acted(agent: Agent, on: &str, event: &Value) -> Option<Moment> {
        let m = moment(agent, on, event)?;
        (m.what != "logged").then_some(Moment {
            step: None,
            transcript: None,
            ..m
        })
    }

    #[test]
    fn a_compaction_is_a_moment_and_so_is_any_other_start() {
        let compact = json!({ "session_id": "s", "cwd": "/w", "source": "compact" });
        for agent in [
            Agent::Claude,
            Agent::Codex,
            Agent::Qwen,
            Agent::Droid,
            Agent::Qoder,
        ] {
            let m = acted(agent, "SessionStart", &compact).unwrap();
            assert_eq!((m.what.as_str(), m.session.as_str()), ("compacted", "s"));
            assert_eq!(m.at, agents::Moment::Compacted);
        }
        let startup = json!({ "session_id": "s", "cwd": "/w", "source": "startup" });
        assert_eq!(
            acted(Agent::Codex, "SessionStart", &startup).unwrap().what,
            "start"
        );
        let kiro = json!({ "session_id": "k", "cwd": "/w", "summary": "…" });
        assert_eq!(
            acted(Agent::Kiro, "PostCompact", &kiro).unwrap().what,
            "compacted"
        );
        // Augment's start runs in the background: nothing said there.
        assert!(moment(Agent::Augment, "SessionStart", &startup).is_none());
    }

    #[test]
    fn before_a_tool_is_the_file_or_the_command_it_is_about_to_use() {
        let at = |agent, tool: &str, input: Value| {
            acted(
                agent,
                "PreToolUse",
                &json!({ "session_id": "s", "cwd": "/w", "tool_name": tool, "tool_input": input }),
            )
        };
        let read = at(Agent::Claude, "Read", json!({ "file_path": "src/lib.rs" })).unwrap();
        assert_eq!(
            (read.what.as_str(), read.file.as_deref()),
            ("before", Some("/w/src/lib.rs"))
        );
        let ran = at(
            Agent::Codex,
            "Bash",
            json!({ "command": "cargo add walkdir" }),
        )
        .unwrap();
        assert_eq!(
            (ran.what.as_str(), ran.command.as_deref(), ran.file),
            ("before", Some("cargo add walkdir"), None)
        );
        let patch =
            "*** Begin Patch\n*** Update File: Cargo.toml\n@@\n+walkdir = \"2\"\n*** End Patch";
        let edit = at(Agent::Codex, "apply_patch", json!({ "command": patch })).unwrap();
        assert_eq!(edit.file.as_deref(), Some("/w/Cargo.toml"));
        let qwen = at(Agent::Qwen, "read_file", json!({ "path": "/w/a.md" })).unwrap();
        assert_eq!(qwen.what, "before");
        // A plan or a question is its own moment.
        let plan = moment(
            Agent::Claude,
            "PreToolUse",
            &json!({ "session_id": "s", "tool_name": "ExitPlanMode", "tool_input": { "plan": "1. a" } }),
        );
        let plan = plan.unwrap();
        assert_eq!(
            (plan.what.as_str(), plan.text.as_deref()),
            ("plan", Some("1. a"))
        );
        let asked = json!({ "session_id": "s", "tool_name": "AskUserQuestion", "tool_input": {
            "questions": [{ "question": "Which table?", "options": [{ "label": "fees" }] }] } });
        let asked = moment(Agent::Claude, "PreToolUse", &asked).unwrap();
        assert_eq!(
            (asked.what.as_str(), asked.text.as_deref()),
            ("question", Some("Which table? / fees"))
        );
        // Handing a subagent its work: what it's asked, kept for its start.
        let hand = json!({ "session_id": "s", "tool_name": "Agent", "tool_input": {
            "description": "Find the routes", "prompt": "List every route.", "subagent_type": "Explore" } });
        let hand = moment(Agent::Claude, "PreToolUse", &hand).unwrap();
        assert_eq!(
            (hand.what.as_str(), hand.kind.as_deref()),
            ("hand", Some("Explore"))
        );
        assert_eq!(
            hand.text.as_deref(),
            Some("List every route. / Find the routes")
        );
        // Its report, as the agent reads it.
        let back = json!({ "session_id": "s", "tool_name": "Agent", "tool_input": { "prompt": "x" },
            "tool_response": "Done: 40 files." });
        assert_eq!(
            moment(Agent::Claude, "PostToolUse", &back).unwrap().what,
            "back"
        );
        // Where a subagent's start takes no text (Cursor), nothing's kept.
        let cursor_hand =
            json!({ "conversation_id": "k", "tool_name": "Task", "tool_input": { "prompt": "x" } });
        assert!(moment(Agent::Cursor, "preToolUse", &cursor_hand).is_none());
        assert_eq!(
            Agent::Claude.moment("PreToolUse", &json!({ "tool_name": "ExitPlanMode" })),
            Some(agents::Moment::Plan)
        );
        assert_eq!(
            Agent::Claude.moment("PreToolUse", &json!({ "tool_name": "AskUserQuestion" })),
            Some(agents::Moment::Question)
        );
        // Where an agent takes only a refusal before a tool, nothing's
        // passed on: it's logged once the call ends.
        let cursor = json!({ "conversation_id": "c", "cwd": "/w", "tool_name": "Read", "tool_input": { "file_path": "/w/a" } });
        assert!(moment(Agent::Cursor, "preToolUse", &cursor).is_none());
    }

    #[test]
    fn each_agents_events_read_as_kelves_moments() {
        let claude = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Read", "tool_input": { "file_path": "/w/src/a.rs" } });
        let m = acted(Agent::Claude, "PostToolUse", &claude).unwrap();
        assert_eq!(
            (m.what.as_str(), m.file.as_deref()),
            ("read", Some("/w/src/a.rs"))
        );
        let failed = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "cargo test" }, "error": "Exit code 101\nerror[E0425]: cannot find" });
        let m = acted(Agent::Claude, "PostToolUseFailure", &failed).unwrap();
        assert_eq!(
            (m.what.as_str(), m.command.as_deref()),
            ("failed", Some("cargo test"))
        );
        // Piped into a filter, a command exits as the filter does: what it
        // printed says it failed, and run again with another filter it's
        // the same command.
        let piped = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "cargo test 2>&1 | tail -40" }, "tool_response": { "stdout": "   Compiling dice v0.1.0\nerror: expected identifier, found reserved keyword `gen`\nerror: could not compile `dice`", "stderr": "" } });
        let m = acted(Agent::Claude, "PostToolUse", &piped).unwrap();
        assert_eq!(
            (m.what.as_str(), m.command.as_deref()),
            ("failed", Some("cargo test"))
        );
        let passed = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "cd /w && cargo test 2>&1 | tail -15" }, "tool_response": { "stdout": "test result: ok. 2 passed; 0 failed", "stderr": "" } });
        let m = acted(Agent::Claude, "PostToolUse", &passed).unwrap();
        assert_eq!(
            (m.what.as_str(), m.command.as_deref()),
            ("ran", Some("cargo test"))
        );
        // Run after something else, it's known by what it ran last.
        let after = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "ls -R | head -50 && python3 -m unittest 2>&1 | tail -30" }, "tool_response": { "stdout": "a.py\nFAIL: test_x (tests.T.test_x)\nAssertionError: Lists differ: ['a'] != []\nFAILED (failures=1)", "stderr": "" } });
        let m = acted(Agent::Claude, "PostToolUse", &after).unwrap();
        assert_eq!(
            (m.what.as_str(), m.command.as_deref()),
            ("failed", Some("python3 -m unittest"))
        );
        assert_eq!(command_key("echo 'a && b'; cargo test"), "cargo test");
        // Followed by something else, its exit is that one's: what it printed says.
        let then = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "python3 -m unittest 2>&1 | tail -40; ls" }, "tool_response": { "stdout": "AssertionError: Lists differ: ['a'] != []\nFAILED (failures=1)\nblog\nREADME.md", "stderr": "" } });
        let m = acted(Agent::Claude, "PostToolUse", &then).unwrap();
        assert_eq!(
            (m.what.as_str(), m.command.as_deref()),
            ("failed", Some("python3 -m unittest"))
        );
        // Searching for errors isn't failing.
        let search = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "grep -rn 'error:' src | head" }, "tool_response": { "stdout": "src/a.rs:3: error: no", "stderr": "" } });
        assert_eq!(
            acted(Agent::Claude, "PostToolUse", &search).unwrap().what,
            "ran"
        );
        // An edit says the file, and never what it wrote or replaced.
        let edit = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Edit", "tool_input": { "file_path": "/w/a.rs", "old_string": "sleep(30)", "new_string": "advance(30)" } });
        let m = acted(Agent::Claude, "PostToolUse", &edit).unwrap();
        assert_eq!(
            (m.what.as_str(), m.file.as_deref()),
            ("edit", Some("/w/a.rs"))
        );
        let sent = serde_json::to_string(&m).unwrap();
        assert!(
            !sent.contains("sleep(30)") && !sent.contains("advance(30)"),
            "{sent}"
        );
        // A command crosses with its secrets stripped, and what it printed stays behind.
        let secret = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "export GITHUB_TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123456789 && gh pr list" }, "tool_response": { "stdout": "", "stderr": "error: ghp_abcdefghijklmnopqrstuvwxyz0123456789 is bad" }, "error": "exit 1" });
        let m = acted(Agent::Claude, "PostToolUseFailure", &secret).unwrap();
        let sent = serde_json::to_string(&m).unwrap();
        assert!(!sent.contains("ghp_abc"), "{sent}");
        assert!(!sent.contains("is bad"), "{sent}");
        assert!(m.command.unwrap().contains("gh pr list"));
        // kelve's own tools say for themselves what went wrong.
        let own = json!({ "session_id": "s", "cwd": "/w", "tool_name": "mcp__kelve__ask_kelve", "tool_input": {}, "error": "kelve isn't running." });
        assert!(acted(Agent::Claude, "PostToolUseFailure", &own).is_none());
        // Codex: an edit is a patch; a read is a shell command; a failure an exit code.
        let patch = json!({ "session_id": "c", "cwd": "/w", "tool_name": "apply_patch", "tool_input": { "command": "*** Begin Patch\n*** Update File: src/b.rs\n@@\n-a\n+b\n*** End Patch" } });
        let m = acted(Agent::Codex, "PostToolUse", &patch).unwrap();
        assert_eq!(
            (m.what.as_str(), m.file.as_deref()),
            ("edit", Some("/w/src/b.rs"))
        );
        let cat = json!({ "session_id": "c", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "sed -n '1,80p' src/b.rs" }, "tool_response": { "exit_code": 0, "output": "fn b() {}" } });
        assert_eq!(
            acted(Agent::Codex, "PostToolUse", &cat)
                .unwrap()
                .file
                .as_deref(),
            Some("/w/src/b.rs")
        );
        let bad = json!({ "session_id": "c", "cwd": "/w", "tool_name": "Bash", "tool_input": { "command": "pytest" }, "tool_response": "Exit code: 1\nValueError: bad" });
        assert_eq!(
            acted(Agent::Codex, "PostToolUse", &bad).unwrap().what,
            "failed"
        );
        // Cursor's output is a string of JSON; its failure has error_message.
        let cursor = json!({ "conversation_id": "k", "cwd": "/w", "tool_name": "Write", "tool_input": { "file_path": "/w/x.md" }, "tool_output": "{\"ok\":true}" });
        assert_eq!(
            acted(Agent::Cursor, "postToolUse", &cursor).unwrap().what,
            "edit"
        );
        let cf = json!({ "conversation_id": "k", "cwd": "/w", "tool_name": "Shell", "tool_input": { "command": "npm test" }, "error_message": "Tests failed" });
        assert_eq!(
            acted(Agent::Cursor, "postToolUseFailure", &cf)
                .unwrap()
                .what,
            "failed"
        );
        // Copilot: camelCase, its args a string of JSON.
        let copilot = json!({ "sessionId": "p", "cwd": "/w", "toolName": "view", "toolArgs": "{\"path\":\"src/c.ts\"}" });
        assert_eq!(
            acted(Agent::Copilot, "postToolUse", &copilot)
                .unwrap()
                .file
                .as_deref(),
            Some("/w/src/c.ts")
        );
        // Augment: its failure says so in its own field.
        let augment = json!({ "conversation_id": "a", "workspace_roots": ["/w"], "tool_name": "launch-process", "tool_input": { "command": "make" }, "tool_is_error": true, "tool_output": "" });
        assert_eq!(
            acted(Agent::Augment, "PostToolUse", &augment).unwrap().what,
            "failed"
        );
        // Antigravity: no cwd, its call nested, and what it's given held for later.
        let gravity = json!({ "conversationId": "g", "workspacePaths": ["/w"], "toolCall": { "name": "run_command", "args": { "CommandLine": "go test", "Cwd": "/w" } }, "error": "exit status 1" });
        let m = acted(Agent::Antigravity, "PostToolUse", &gravity).unwrap();
        assert!(m.hold && m.what == "failed" && m.session == "g");
        assert_eq!(
            acted(
                Agent::Antigravity,
                "PreInvocation",
                &json!({ "conversationId": "g", "invocationNum": 3 })
            )
            .unwrap()
            .what,
            "next"
        );
        assert_eq!(
            acted(Agent::Gemini, "BeforeAgent", &json!({ "session_id": "s" }))
                .unwrap()
                .what,
            "prompt"
        );
        // A tool kelve has no verb for is only logged.
        let web = moment(
            Agent::Claude,
            "PostToolUse",
            &json!({ "session_id": "s", "tool_name": "WebSearch" }),
        )
        .unwrap();
        assert_eq!(web.what, "logged");
    }

    #[test]
    fn claude_codes_hook_run_by_cursor_is_left_to_cursors() {
        let event = json!({ "conversation_id": "c", "cursor_version": "3.1", "hook_event_name": "postToolUse", "tool_name": "Read", "tool_input": { "file_path": "/w/a" } });
        assert!(moment(Agent::Claude, "PostToolUse", &event).is_none());
        assert!(moment(Agent::Cursor, "postToolUse", &event).is_some());
    }

    #[test]
    fn where_a_command_moved_is_read() {
        assert_eq!(
            moved_to("cd /w/kelve-way2 && cargo test"),
            Some("/w/kelve-way2".into())
        );
        assert_eq!(moved_to("cargo test; cd /w"), None);
        assert_eq!(
            moved_to("cd '/w/my ledger' && cargo test"),
            Some("/w/my ledger".into())
        );
    }

    #[test]
    fn what_the_person_sent_is_read_from_each_agents_own_event() {
        let said = "No, that should exit 1, not 2.";
        let events = [
            (
                Agent::Claude,
                "UserPromptSubmit",
                json!({ "session_id": "c", "transcript_path": "/h/.claude/projects/w/c.jsonl", "cwd": "/w", "hook_event_name": "UserPromptSubmit", "prompt": said }),
            ),
            (
                Agent::Qoder,
                "UserPromptSubmit",
                json!({ "session_id": "q", "cwd": "/w", "prompt": said }),
            ),
            (
                Agent::Codex,
                "UserPromptSubmit",
                json!({ "session_id": "x", "transcript_path": null, "cwd": "/w", "turn_id": "t1", "prompt": said }),
            ),
            (
                Agent::Gemini,
                "BeforeAgent",
                json!({ "session_id": "g", "cwd": "/w", "prompt": said }),
            ),
            (
                Agent::Qwen,
                "UserPromptSubmit",
                json!({ "session_id": "w", "cwd": "/w", "prompt": said }),
            ),
            (
                Agent::Droid,
                "UserPromptSubmit",
                json!({ "session_id": "d", "cwd": "/w", "prompt": said }),
            ),
            (
                Agent::Kiro,
                "UserPromptSubmit",
                json!({ "session_id": "k", "cwd": "/w", "prompt": said }),
            ),
            (
                Agent::OpenCode,
                "prompt",
                json!({ "session_id": "o", "cwd": "/w", "prompt": said }),
            ),
        ];
        for (agent, on, event) in events {
            let m = acted(agent, on, &event).unwrap();
            assert_eq!(m.what, "prompt", "{agent:?}");
            assert_eq!(m.text.as_deref(), Some(said), "{agent:?}");
            assert_eq!(m.cwd, "/w", "{agent:?}");
        }
        // Where the agent drops what's said then, it's only logged.
        for (agent, on, event) in [
            (
                Agent::Copilot,
                "userPromptSubmitted",
                json!({ "sessionId": "p", "cwd": "/w", "prompt": said }),
            ),
            (
                Agent::Cursor,
                "beforeSubmitPrompt",
                json!({ "conversation_id": "k", "workspace_roots": ["/w"], "prompt": said, "user_email": "ada@example.com" }),
            ),
            (
                Agent::Augment,
                "PromptSubmit",
                json!({ "conversation_id": "a", "workspace_roots": ["/w"], "user_prompt": said }),
            ),
        ] {
            let m = moment(agent, on, &event).unwrap();
            assert_eq!(
                (m.what.as_str(), m.text.as_deref()),
                ("logged", None),
                "{agent:?}"
            );
            let step = m.step.clone().unwrap();
            assert_eq!(
                (step.kind.as_str(), step.text.as_deref()),
                ("prompt", Some(said))
            );
            assert!(
                !serde_json::to_string(&m).unwrap().contains("ada@"),
                "never the email"
            );
        }
        // Antigravity's first request of a turn carries it.
        let m = moment(
            Agent::Antigravity,
            "PreInvocation",
            &json!({ "conversationId": "g", "invocationNum": 0, "lastUserInput": said }),
        )
        .unwrap();
        assert_eq!(m.step.unwrap().text.as_deref(), Some(said));
        // None said, or nothing but spaces: none kept.
        for event in [json!({ "session_id": "c" }), json!({ "prompt": "  " })] {
            assert_eq!(
                acted(Agent::Claude, "UserPromptSubmit", &event)
                    .unwrap()
                    .text,
                None
            );
        }
        // Short, with its secrets stripped.
        let secret = format!(
            "use this key ghp_abcdefghijklmnopqrstuvwxyz0123456789 {}",
            "and more ".repeat(1_000)
        );
        let m = acted(
            Agent::Claude,
            "UserPromptSubmit",
            &json!({ "session_id": "c", "prompt": secret }),
        )
        .unwrap();
        let kept = m.text.clone().unwrap();
        assert!(!kept.contains("ghp_abc"), "{kept}");
        assert_eq!(kept.chars().count(), PROMPT);
        // Only as the person sends a message.
        let edit = json!({ "session_id": "c", "cwd": "/w", "tool_name": "Edit", "prompt": said, "tool_input": { "file_path": "/w/a.rs", "old_string": "a", "new_string": "b" } });
        assert_eq!(
            acted(Agent::Claude, "PostToolUse", &edit).unwrap().text,
            None
        );
    }

    #[test]
    fn the_log_keeps_every_tool_call_and_kelve_acts_only_on_what_it_knows() {
        let key = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGH";
        let grep = json!({ "session_id": "s", "cwd": "/w", "transcript_path": "/h/.claude/projects/w/s.jsonl",
            "tool_name": "Grep", "tool_use_id": "toolu_1",
            "tool_input": { "pattern": format!("fn main {key}"), "path": "/w" },
            "tool_response": { "content": "a.rs:1:fn main" } });
        let m = moment(Agent::Claude, "PostToolUse", &grep).unwrap();
        assert_eq!(m.what, "logged", "kelve doesn't act on a search");
        assert_eq!((m.session.as_str(), m.cwd.as_str()), ("s", "/w"));
        assert_eq!(
            m.transcript.as_deref(),
            Some("/h/.claude/projects/w/s.jsonl")
        );
        let kept = m.step.unwrap();
        assert_eq!(kept.kind, "tool");
        assert_eq!(kept.call.as_deref(), Some("toolu_1"));
        assert_eq!(kept.tool.as_deref(), Some("Grep"));
        assert_eq!(kept.ended.as_deref(), Some("ok"));
        assert_eq!(kept.size, Some(14));
        let input = kept.input.unwrap();
        assert!(input.contains("fn main [secret]"), "{input}");
        // A long input is clipped.
        let long = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Write",
            "tool_input": { "file_path": "/w/b.rs", "content": "x".repeat(10_000) } });
        let kept = moment(Agent::Claude, "PostToolUse", &long)
            .unwrap()
            .step
            .unwrap();
        assert_eq!(kept.input.unwrap().chars().count(), STEP_INPUT);
        // A subagent's call is logged as its.
        let theirs = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Grep", "tool_use_id": "t1",
            "agent_id": "abc", "agent_type": "Explore", "tool_input": { "pattern": "x" }, "tool_response": "" });
        let s = step(agents::Moment::AfterTool, "PostToolUse", &theirs).unwrap();
        assert_eq!(s.subagent.as_deref(), Some("abc"));
    }

    #[test]
    fn a_failed_call_keeps_the_first_lines_of_its_error() {
        let failed = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash",
            "tool_input": { "command": "cargo test" },
            "error": "Exit code 101\nerror[E0308]: mismatched types\n --> src/a.rs:1\nl4\nl5\nl6 not kept" });
        let s = step(agents::Moment::AfterTool, "PostToolUseFailure", &failed).unwrap();
        assert_eq!(s.ended.as_deref(), Some("failed"));
        let error = s.error.unwrap();
        assert!(error.starts_with("Exit code 101 / error[E0308]"), "{error}");
        assert!(!error.contains("l6"));
        let bad = json!({ "tool_name": "Bash", "tool_input": { "command": "make" },
            "tool_response": { "stdout": "", "stderr": "make: *** No rule", "exit_code": 2 } });
        let s = step(agents::Moment::AfterTool, "PostToolUse", &bad).unwrap();
        assert_eq!(s.error.as_deref(), Some("make: *** No rule"));
        let cursor = json!({ "conversation_id": "k", "tool_name": "Shell", "tool_input": { "command": "ls" },
            "error_message": "permission denied", "failure_type": "permission_denied" });
        let s = step(agents::Moment::AfterTool, "postToolUseFailure", &cursor).unwrap();
        assert_eq!(
            (s.ended.as_deref(), s.error.as_deref()),
            (Some("failed"), Some("permission denied"))
        );
    }

    #[test]
    fn the_log_keeps_words_subagents_and_turn_ends_from_each_agents_own_event() {
        let key = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGH";
        let cases = [
            (
                Agent::Claude,
                "Stop",
                json!({ "session_id": "s", "cwd": "/w", "last_assistant_message": format!("Done. {key}") }),
                "turn_end",
            ),
            (
                Agent::Codex,
                "Stop",
                json!({ "session_id": "s", "cwd": "/w", "last_assistant_message": "Done." }),
                "turn_end",
            ),
            (
                Agent::Gemini,
                "AfterAgent",
                json!({ "session_id": "s", "cwd": "/w", "prompt": "Go", "prompt_response": "Done." }),
                "turn_end",
            ),
            (
                Agent::Cursor,
                "afterAgentResponse",
                json!({ "conversation_id": "s", "workspace_roots": ["/w"], "text": "Done.", "user_email": "ada@example.com" }),
                "words",
            ),
            (
                Agent::Cursor,
                "afterAgentThought",
                json!({ "conversation_id": "s", "workspace_roots": ["/w"], "text": "Done, I think." }),
                "reasoning",
            ),
            (
                Agent::Copilot,
                "subagentStop",
                json!({ "sessionId": "s", "cwd": "/w", "agentId": "a1", "response": "Done." }),
                "turn_end",
            ),
        ];
        for (agent, on, event, kind) in cases {
            let m = moment(agent, on, &event).unwrap();
            // An end kelve can hold: its moment; else only the log's.
            let what = if kind == "turn_end" { "end" } else { "logged" };
            assert_eq!(
                (m.what.as_str(), m.session.as_str()),
                (what, "s"),
                "{agent:?}"
            );
            assert!(!m.again);
            let step = m.step.unwrap();
            assert_eq!(step.kind, kind, "{agent:?}");
            assert!(
                step.text.as_deref().unwrap().starts_with("Done"),
                "{agent:?}"
            );
            let kept = serde_json::to_string(&step).unwrap();
            assert!(!kept.contains("abcdefghijklmnop") && !kept.contains("ada@"));
        }
        let sub = moment(
            Agent::Claude,
            "SubagentStart",
            &json!({ "session_id": "s", "agent_id": "a1", "agent_type": "Explore" }),
        )
        .unwrap();
        let step = sub.step.unwrap();
        assert_eq!(
            (
                step.kind.as_str(),
                step.text.as_deref(),
                step.subagent.as_deref()
            ),
            ("subagent", Some("Explore"), Some("a1"))
        );
        let m = moment(
            Agent::Claude,
            "SessionStart",
            &json!({ "session_id": "s", "source": "compact" }),
        )
        .unwrap();
        assert_eq!(m.step.unwrap().kind, "compacted");
        // A turn that already went on for a hook.
        for again in [
            json!({ "session_id": "s", "stop_hook_active": true }),
            json!({ "conversation_id": "s", "loop_count": 1 }),
        ] {
            let agent = if again.get("loop_count").is_some() {
                Agent::Cursor
            } else {
                Agent::Claude
            };
            let on = if agent == Agent::Cursor {
                "stop"
            } else {
                "Stop"
            };
            assert!(moment(agent, on, &again).unwrap().again, "{again}");
        }
        // A session starting: kelve's moment, with nothing to log.
        assert!(
            moment(
                Agent::Codex,
                "SessionStart",
                &json!({ "session_id": "s", "source": "startup" })
            )
            .unwrap()
            .step
            .is_none()
        );
        assert!(transcript_of(&json!({ "transcript_path": "relative.jsonl" })).is_none());
        assert_eq!(
            transcript_of(&json!({ "transcriptPath": "/t/x.jsonl" })).as_deref(),
            Some("/t/x.jsonl")
        );
    }
}
