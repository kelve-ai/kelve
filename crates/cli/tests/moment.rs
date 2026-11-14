//! kelve's hook, `kelve moment`, as each agent runs it: the `kelve` command
//! as built, on a store of its own in a temporary folder, with no kelve
//! running. Each agent's fixtures (`core/src/agents/fixtures`) are driven
//! through a session: the right lines at each moment the agent takes text,
//! in its own wrapping, and nothing where it has none; once each, for the
//! agent and for each subagent; the end of a turn held once, with what the
//! session log shows. Then Claude Code's moments in full, the budgets, and
//! the hook's time, beside a kelve that's writing.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use kelve_core::agents::{Agent, Hook, Lands, Moment, Wrap};
use kelve_core::flow::Verb;
use kelve_core::line::{Line, Parts, Triggers};
use kelve_core::persona::{
    END_LEAD, PLAN_LEAD, QUESTION_LEAD, START_LEAD, STEP_LEAD, STUCK_LEAD, SUBAGENT_LEAD,
};
use kelve_store::Pool;
use serde_json::{Value, json};

/// A kelve of its own: its data in a temporary folder, never anyone's.
struct Place {
    dir: PathBuf,
}

/// What the hook printed, how it ended, and how long it took.
#[derive(Debug)]
struct Out {
    out: String,
    err: String,
    code: i32,
    took: Duration,
}

impl Place {
    fn new(name: &str) -> Place {
        let dir = std::env::temp_dir().join(format!(
            "kelve-moment-{name}-{}-{}",
            std::process::id(),
            uuid()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Place { dir }
    }

    fn store_path(&self) -> PathBuf {
        self.dir.join("data").join("kelve.db")
    }

    /// The store, as kelve's app opens it.
    async fn store(&self) -> Pool {
        kelve_store::open_current(&self.store_path())
            .await
            .unwrap()
            .0
    }

    /// Runs `kelve moment` for an agent's event, as its hook does.
    fn hook(&self, agent: Agent, on: &str, event: &Value) -> Out {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kelve"));
        command
            .args(["moment", "--agent", agent.name(), "--on", on])
            .env("KELVE_DATA", self.dir.join("data"))
            .env("KELVE_SECRET_FILE", self.dir.join("secret"))
            .env_remove("KELVE_STORE")
            .env_remove("RUST_LOG")
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Kiro gives the person's message in a variable of its own.
        if let Some(var) = agent.adapter().prompt_var {
            match event["prompt"].as_str() {
                Some(said) => command.env(var, said),
                None => command.env_remove(var),
            };
        }
        let started = Instant::now();
        let mut child = command.spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(event.to_string().as_bytes())
            .unwrap();
        let done = child.wait_with_output().unwrap();
        Out {
            out: String::from_utf8_lossy(&done.stdout).trim().to_string(),
            err: String::from_utf8_lossy(&done.stderr).trim().to_string(),
            code: done.status.code().unwrap_or(-1),
            took: started.elapsed(),
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn uuid() -> String {
    format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
}

// ---------------------------------------------------------------- the persona

const PROMPT: &str = "Add a --json flag to the list command";
const THINKING: &str = "I'll assume the invoice field means the due date.";
const PLAN: &str = "Plan: 1. Write the code for the --json flag on the list command. 2. Show it.";
const QUESTION: &str = "Should the --json flag on the list command get a test of its own?";

fn line(when: &str, act: &str, rather: &str, situations: &[&str], triggers: Triggers) -> Line {
    let mut l = Line::new(&Parts {
        when: when.into(),
        act: act.into(),
        rather: rather.into(),
        ..Parts::default()
    });
    l.said = vec![format!("{act}, I said")];
    l.situations = situations.iter().map(|s| s.to_string()).collect();
    l.triggers = triggers;
    l.area = "start-here".into();
    l
}

/// The person's lines: one for the message, one for the tests' command
/// and the code, one for being done, one for being stuck, one for what the
/// agent thinks, and one a reader would be given.
fn persona() -> Vec<Line> {
    vec![
        line(
            "you add a flag to a command",
            "add a test for the flag first",
            "writing the flag's code first",
            &[
                "Adding a --json flag to the list command",
                "Adding a flag to a command",
            ],
            Triggers::default(),
        ),
        line(
            "you run the tests",
            "run only the tests for the code you changed first",
            "running the whole suite",
            &["Running the tests"],
            Triggers {
                files: vec!["src/**".into()],
                tool: None,
                command: Some(r"^(cargo|npm|bun) test\b".into()),
            },
        ),
        line(
            "you're about to say the work is done",
            "say which checks you ran and which you didn't",
            "saying only that it's done",
            &[],
            Triggers::default(),
        ),
        line(
            "a command fails again with the same error",
            "read the whole error before you change anything",
            "trying it a third time",
            &[],
            Triggers::default(),
        ),
        line(
            "you assume what an invoice field means",
            "ask them what it means",
            "guessing",
            &["Guessing what an invoice field means"],
            Triggers::default(),
        ),
        line(
            "you search a codebase for where a thing is defined",
            "start from its tests",
            "reading files at random",
            &["Searching for where something is defined"],
            Triggers::default(),
        ),
    ]
}

const FLAG: usize = 0;
const TESTS: usize = 1;
const DONE: usize = 2;
const STUCK: usize = 3;
const ASSUME: usize = 4;
const SEARCH: usize = 5;

async fn seed(place: &Place) -> Vec<Line> {
    let pool = place.store().await;
    let mut conn = pool.acquire().await.unwrap();
    let mut kept = Vec::new();
    for l in persona() {
        let id = kelve_store::lines::keep(&mut conn, &l).await.unwrap();
        kept.push(
            kelve_store::lines::one(&mut conn, id)
                .await
                .unwrap()
                .unwrap(),
        );
    }
    kelve_store::persona::set_character(&mut conn, "voice: dry, brief\nlikes: a good table\n")
        .await
        .unwrap();
    kelve_store::persona::set_name(&mut conn, "Pip")
        .await
        .unwrap();
    drop(conn);
    pool.close().await;
    kept
}

// ---------------------------------------------------------------- reading what the hook said

/// What kelve said, unwrapped from the agent's way of taking it at the
/// event: the reason a call was refused (`refuse`), or its other way.
fn said(agent: Agent, on: &str, out: &Out, refuse: bool) -> String {
    let hook = agent.hook(on).unwrap();
    let way = hook
        .ways
        .iter()
        .find(|w| (w.lands == Lands::Refusal) == refuse)
        .unwrap_or_else(|| panic!("{} {on}: no way to say it", agent.name()));
    let json = || -> Value {
        serde_json::from_str(&out.out)
            .unwrap_or_else(|_| panic!("{} {on}: not JSON: {out:?}", agent.name()))
    };
    let text = match way.wrap {
        Wrap::Plain => out.out.clone(),
        Wrap::Specific => {
            let v = json();
            assert_eq!(v["hookSpecificOutput"]["hookEventName"], on);
            v["hookSpecificOutput"]["additionalContext"]
                .as_str()
                .unwrap_or_default()
                .to_string()
        }
        Wrap::Key(key) => json()[key].as_str().unwrap_or_default().to_string(),
        Wrap::Refuse => {
            let v = json();
            assert_eq!(v["hookSpecificOutput"]["permissionDecision"], "deny");
            v["hookSpecificOutput"]["permissionDecisionReason"]
                .as_str()
                .unwrap_or_default()
                .to_string()
        }
        Wrap::RefuseFlat => {
            let v = json();
            assert_eq!(v["permissionDecision"], "deny");
            v["permissionDecisionReason"]
                .as_str()
                .unwrap_or_default()
                .to_string()
        }
        Wrap::RefuseCursor => {
            let v = json();
            assert_eq!(v["permission"], "deny");
            v["agent_message"].as_str().unwrap_or_default().to_string()
        }
        Wrap::Decision(value) => {
            let v = json();
            assert_eq!(v["decision"], value);
            v["reason"].as_str().unwrap_or_default().to_string()
        }
        Wrap::Stderr => {
            assert_eq!(out.code, 2, "{} {on}: {out:?}", agent.name());
            return out.err.clone();
        }
        Wrap::Steps => json()["injectSteps"][0]["ephemeralMessage"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
    };
    assert_eq!(out.code, 0, "{} {on}: {out:?}", agent.name());
    assert!(
        !text.is_empty(),
        "{} {on}: said nothing: {out:?}",
        agent.name()
    );
    text
}

/// The hook said nothing, as the agent needs to hear nothing.
fn nothing(agent: Agent, on: &str, out: &Out) {
    let quiet = agent.quiet(on).out.unwrap_or_default();
    assert_eq!(
        (out.out.as_str(), out.code),
        (quiet.as_str(), 0),
        "{} {on}: expected nothing: {out:?}",
        agent.name()
    );
    assert!(out.err.is_empty(), "{} {on}: {out:?}", agent.name());
}

// ---------------------------------------------------------------- shaping the fixtures

fn fixtures(agent: Agent) -> Value {
    let text = match agent {
        Agent::Claude => include_str!("../../core/src/agents/fixtures/claude.json"),
        Agent::Codex => include_str!("../../core/src/agents/fixtures/codex.json"),
        Agent::Cursor => include_str!("../../core/src/agents/fixtures/cursor.json"),
        Agent::Copilot => include_str!("../../core/src/agents/fixtures/copilot.json"),
        Agent::Gemini => include_str!("../../core/src/agents/fixtures/gemini.json"),
        Agent::Antigravity => include_str!("../../core/src/agents/fixtures/antigravity.json"),
        Agent::Kiro => include_str!("../../core/src/agents/fixtures/kiro.json"),
        Agent::Droid => include_str!("../../core/src/agents/fixtures/droid.json"),
        Agent::Qwen => include_str!("../../core/src/agents/fixtures/qwen.json"),
        Agent::Qoder => include_str!("../../core/src/agents/fixtures/qoder.json"),
        Agent::Augment => include_str!("../../core/src/agents/fixtures/augment.json"),
        Agent::OpenCode => include_str!("../../core/src/agents/fixtures/opencode.json"),
        _ => "{}",
    };
    serde_json::from_str(text).unwrap()
}

/// One of an agent's fixtures, with fields set: `null` takes one out.
fn with(event: &Value, set: &Value) -> Value {
    let mut e = event.clone();
    for (k, v) in set.as_object().unwrap() {
        if v.is_null() {
            e.as_object_mut().unwrap().remove(k);
        } else {
            e[k] = v.clone();
        }
    }
    e
}

/// An event for a tool call, in the shape the agent's own fixture has:
/// `tool_name` and `tool_input` in most, Copilot's `toolName` and
/// `toolArgs` as text, Antigravity's `toolCall`.
fn call(event: &Value, tool: &str, input: &Value) -> Value {
    let mut e = event.clone();
    let o = e.as_object_mut().unwrap();
    for gone in ["error", "error_message", "tool_error"] {
        o.remove(gone);
    }
    if o.contains_key("toolCall") {
        o.insert("toolCall".into(), json!({ "name": tool, "args": input }));
    } else if o.contains_key("toolName") || o.contains_key("sessionId") {
        o.insert("toolName".into(), json!(tool));
        o.insert("toolArgs".into(), json!(input.to_string()));
    } else {
        o.insert("tool_name".into(), json!(tool));
        o.insert("tool_input".into(), input.clone());
    }
    e
}

/// The same event, in another session.
fn in_session(event: &Value, session: &str) -> Value {
    let mut e = event.clone();
    for key in [
        "session_id",
        "sessionId",
        "conversation_id",
        "conversationId",
    ] {
        if e.get(key).is_some() {
            e[key] = json!(session);
        }
    }
    e
}

/// The event the agent's hook runs on for one of kelve's moments, first
/// among those that are it.
fn hook_for(agent: Agent, m: Moment) -> Option<&'static Hook> {
    agent
        .adapter()
        .hooks?
        .events
        .iter()
        .find(|h| h.moments.first() == Some(&m))
}

/// Whether the agent's model reads what kelve says at an event, other than
/// as a refusal's reason.
fn talks(agent: Agent, on: &str) -> bool {
    agent
        .hook(on)
        .is_some_and(|h| h.ways.iter().any(|w| w.lands != Lands::Refusal))
}

fn tool_of(agent: Agent, verb: Verb) -> Option<&'static str> {
    agent
        .adapter()
        .tools
        .iter()
        .find(|(_, v)| *v == verb)
        .map(|(name, _)| *name)
}

/// A transcript in the agent's own form, its last step's words saying
/// `words`, where kelve reads the agent's transcripts.
fn transcript(place: &Place, agent: Agent, words: &str) -> Option<PathBuf> {
    let lines = match agent {
        Agent::Claude => vec![
            json!({ "type": "user", "timestamp": "2026-11-13T10:00:00.000Z", "message": { "role": "user", "content": PROMPT } }),
            json!({ "type": "assistant", "timestamp": "2026-11-13T10:00:01.000Z", "message": { "role": "assistant", "content": [
                { "type": "thinking", "thinking": words, "signature": "x" },
                { "type": "text", "text": "Reading the command first." },
                { "type": "tool_use", "id": "toolu_9", "name": "Read", "input": { "file_path": "/work/ledger/src/cli.rs" } },
            ] } }),
            json!({ "type": "user", "timestamp": "2026-11-13T10:00:02.000Z", "message": { "role": "user", "content": [
                { "type": "tool_result", "tool_use_id": "toolu_9", "content": "fn main() {}" },
            ] } }),
        ],
        Agent::Qwen => vec![
            json!({ "uuid": "u1", "sessionId": "q", "timestamp": "2026-11-13T10:00:00.000Z", "type": "user", "message": { "role": "user", "parts": [{ "text": PROMPT }] } }),
            json!({ "uuid": "u2", "sessionId": "q", "timestamp": "2026-11-13T10:00:01.000Z", "type": "assistant", "message": { "role": "model", "parts": [
                { "text": words, "thought": true },
                { "text": "Reading the command first." },
                { "functionCall": { "id": "call_9", "name": "read_file", "args": { "absolute_path": "/work/ledger/src/cli.rs" } } },
            ] } }),
            json!({ "uuid": "u3", "sessionId": "q", "timestamp": "2026-11-13T10:00:02.000Z", "type": "tool_result", "message": { "role": "user", "parts": [
                { "functionResponse": { "id": "call_9", "name": "read_file", "response": { "output": "fn main() {}" } } },
            ] }, "toolCallResult": { "callId": "call_9", "status": "success" } }),
        ],
        _ => return None,
    };
    let path = place.dir.join(format!("{}.jsonl", agent.name()));
    let text: Vec<String> = lines.iter().map(Value::to_string).collect();
    std::fs::write(&path, text.join("\n") + "\n").unwrap();
    Some(path)
}

// ---------------------------------------------------------------- every agent

/// An agent's session, from its own fixtures, through `kelve moment`: at
/// each moment, the lines it should be given in its own wrapping where it
/// takes text, and nothing where it doesn't.
async fn session(agent: Agent) {
    let name = agent.name();
    let place = Place::new(name);
    let lines = seed(&place).await;
    let sentence = |i: usize| lines[i].sentence.clone();
    let fx = fixtures(agent);
    let run = tool_of(agent, Verb::Run).unwrap();
    let edit = tool_of(agent, Verb::Edit).unwrap();
    let before = hook_for(agent, Moment::BeforeTool).map(|h| h.on);
    let after = hook_for(agent, Moment::AfterTool).unwrap().on;
    let failure = agent
        .adapter()
        .hooks
        .unwrap()
        .events
        .iter()
        .find(|h| h.on.to_lowercase().contains("failure"))
        .map_or(after, |h| h.on);
    let before_talks = before.is_some_and(|on| talks(agent, on));

    // The session starts: the character, every line, and when to ask.
    let start = hook_for(agent, Moment::Start).unwrap().on;
    let out = place.hook(agent, start, &fx[start]);
    if talks(agent, start) {
        let text = said(agent, start, &out, false);
        assert!(text.starts_with(START_LEAD), "{name}: {text}");
        assert!(text.contains("You're Pip. How you talk"), "{name}: {text}");
        assert!(text.contains(&sentence(FLAG)), "{name}: {text}");
        assert!(text.contains("ask_kelve"), "{name}: {text}");
    } else {
        nothing(agent, start, &out);
    }

    // The person's message: the line it matches, whole.
    if let Some(h) = hook_for(agent, Moment::Prompt) {
        let out = place.hook(agent, h.on, &with(&fx[h.on], &json!({ "prompt": PROMPT })));
        if talks(agent, h.on) {
            let text = said(agent, h.on, &out, false);
            assert!(text.contains(&sentence(FLAG)), "{name}: {text}");
            assert!(text.contains("Their words"), "{name}: whole: {text}");
            assert!(!text.contains(&sentence(DONE)), "{name}: {text}");
        } else {
            nothing(agent, h.on, &out);
        }
    }

    // A subagent starts, handed its work: the lines matched to what it was
    // asked, whole, and the rest one line each.
    let subagent = hook_for(agent, Moment::SubagentStart).map(|h| h.on);
    if let Some(on) = subagent {
        if let (Some(hand), Some(b)) = (tool_of(agent, Verb::Hand), before) {
            let brief = json!({ "prompt": PROMPT, "subagent_type": "general-purpose" });
            let out = place.hook(agent, b, &call(&fx[b], hand, &brief));
            nothing(agent, b, &out);
        }
        let start = with(
            &fx[on],
            &json!({ "agent_id": "sub1", "agent_type": "general-purpose" }),
        );
        let out = place.hook(agent, on, &start);
        if talks(agent, on) {
            let text = said(agent, on, &out, false);
            assert!(text.starts_with(SUBAGENT_LEAD), "{name}: {text}");
            assert!(text.contains(&sentence(FLAG)), "{name}: {text}");
            assert!(!text.contains("You're Pip"), "{name}: {text}");
        } else {
            nothing(agent, on, &out);
        }
    }

    // Before a tool: a line its command fires, whole.
    if let Some(b) = before {
        let out = place.hook(
            agent,
            b,
            &call(&fx[b], run, &json!({ "command": "cargo test" })),
        );
        if before_talks {
            let text = said(agent, b, &out, false);
            assert!(text.contains(&sentence(TESTS)), "{name}: {text}");
        } else {
            nothing(agent, b, &out);
        }
    }

    // The same command fails twice: a line about being stuck, once.
    let failed = with(
        &call(&fx[failure], run, &json!({ "command": "cargo build" })),
        &json!({ "error": "Exit code 101\nerror: could not compile `ledger`" }),
    );
    nothing(agent, failure, &place.hook(agent, failure, &failed));
    let out = place.hook(agent, failure, &failed);
    let held = !talks(agent, failure) && agent.speaks_at(Moment::Batch);
    if talks(agent, failure) {
        let text = said(agent, failure, &out, false);
        assert!(text.starts_with(STUCK_LEAD), "{name}: {text}");
        assert!(text.contains(&sentence(STUCK)), "{name}: {text}");
    } else {
        nothing(agent, failure, &out);
    }
    nothing(agent, failure, &place.hook(agent, failure, &failed));

    // After an edit: where nothing can be said before a tool, the line its
    // file fires.
    let edited = call(
        &fx[after],
        edit,
        &json!({ "file_path": "/work/ledger/src/cli.rs" }),
    );
    let out = place.hook(agent, after, &edited);
    if talks(agent, after) && !before_talks {
        let text = said(agent, after, &out, false);
        assert!(text.contains(&sentence(TESTS)), "{name}: {text}");
    } else {
        nothing(agent, after, &out);
    }

    // Between steps: a line matched to its latest words, from its
    // transcript; or what was kept for it.
    if let Some(h) = hook_for(agent, Moment::Batch) {
        let mut event = with(&fx[h.on], &json!({ "invocationNum": 3 }));
        if let Some(path) = transcript(&place, agent, THINKING) {
            event["transcript_path"] = json!(path.display().to_string());
        }
        let out = place.hook(agent, h.on, &event);
        if held {
            let text = said(agent, h.on, &out, false);
            assert!(text.contains(&sentence(STUCK)), "{name}: {text}");
            assert!(text.contains(&sentence(TESTS)), "{name}: {text}");
        } else if transcript(&place, agent, THINKING).is_some() {
            let text = said(agent, h.on, &out, false);
            assert!(text.starts_with(STEP_LEAD), "{name}: {text}");
            assert!(text.contains(&sentence(ASSUME)), "{name}: {text}");
        } else {
            nothing(agent, h.on, &out);
        }
    }

    // About to say it's done, with a file changed since the last build: held
    // once, with what the session shows, as the agent takes a reason to go
    // on.
    if let Some(h) = hook_for(agent, Moment::TurnEnd) {
        let end = with(
            &fx[h.on],
            &json!({ "last_assistant_message": "Added the flag.", "stop_hook_active": false }),
        );
        let out = place.hook(agent, h.on, &end);
        if talks(agent, h.on) {
            let text = said(agent, h.on, &out, false);
            assert!(text.starts_with(END_LEAD), "{name}: {text}");
            assert!(text.contains(&sentence(DONE)), "{name}: {text}");
            assert!(
                text.contains("What the session shows: you changed src/cli.rs after you last ran the tests or a build."),
                "{name}: {text}"
            );
        } else {
            nothing(agent, h.on, &out);
        }
        nothing(agent, h.on, &place.hook(agent, h.on, &end));
        // The next turn: never when the turn already went on for a hook,
        // and never when nothing changed.
        if let Some(p) = hook_for(agent, Moment::Prompt) {
            place.hook(
                agent,
                p.on,
                &with(&fx[p.on], &json!({ "prompt": "Now the docs." })),
            );
            nothing(agent, h.on, &place.hook(agent, h.on, &end));
            place.hook(agent, after, &edited);
            let again = with(&end, &json!({ "stop_hook_active": true }));
            nothing(agent, h.on, &place.hook(agent, h.on, &again));
            if talks(agent, h.on) {
                said(agent, h.on, &place.hook(agent, h.on, &end), false);
            }
        }
    }

    // A subagent that changed nothing hands back: nothing. Its own tool
    // calls: the lines again, for it, though the agent had them.
    if subagent.is_some() {
        if let Some(h) = hook_for(agent, Moment::SubagentEnd) {
            let end = with(
                &fx[h.on],
                &json!({ "agent_id": "sub1", "stop_hook_active": false }),
            );
            nothing(agent, h.on, &place.hook(agent, h.on, &end));
        }
        if let Some(b) = before {
            let own = with(
                &call(&fx[b], run, &json!({ "command": "cargo test" })),
                &json!({ "agent_id": "sub1" }),
            );
            let out = place.hook(agent, b, &own);
            if before_talks {
                assert!(said(agent, b, &out, false).contains(&sentence(TESTS)));
                nothing(agent, b, &place.hook(agent, b, &own));
            } else {
                nothing(agent, b, &out);
            }
        }
    }

    // A plan that goes against a line, and a question a line answers:
    // refused once each, with the line, where the agent's hook can refuse
    // them.
    let refuses =
        |m: Moment| {
            agent.adapter().hooks.unwrap().events.iter().find(|h| {
                h.moments.contains(&m) && h.ways.iter().any(|w| w.lands == Lands::Refusal)
            })
        };
    if let (Some(h), Some(tool)) = (refuses(Moment::Plan), agent.adapter().plans.first()) {
        let plan = in_session(&call(&fx[h.on], tool, &json!({ "plan": PLAN })), "planning");
        let text = said(agent, h.on, &place.hook(agent, h.on, &plan), true);
        assert!(text.starts_with(PLAN_LEAD), "{name}: {text}");
        assert!(text.contains(&sentence(FLAG)), "{name}: {text}");
        nothing(agent, h.on, &place.hook(agent, h.on, &plan));
    }
    if let (Some(h), Some(tool)) = (refuses(Moment::Question), tool_of(agent, Verb::Ask)) {
        let asked = in_session(
            &call(&fx[h.on], tool, &json!({ "question": QUESTION })),
            "asking",
        );
        let text = said(agent, h.on, &place.hook(agent, h.on, &asked), true);
        assert!(text.starts_with(QUESTION_LEAD), "{name}: {text}");
        assert!(text.contains(&sentence(FLAG)), "{name}: {text}");
        nothing(agent, h.on, &place.hook(agent, h.on, &asked));
    }
}

macro_rules! each_agent {
    ($($test:ident: $agent:expr,)*) => {$(
        #[tokio::test]
        async fn $test() {
            session($agent).await;
        }
    )*};
}

each_agent! {
    claude_codes_session: Agent::Claude,
    codexs_session: Agent::Codex,
    cursors_session: Agent::Cursor,
    copilots_session: Agent::Copilot,
    gemini_clis_session: Agent::Gemini,
    antigravitys_session: Agent::Antigravity,
    kiros_session: Agent::Kiro,
    droids_session: Agent::Droid,
    qwen_codes_session: Agent::Qwen,
    qoders_session: Agent::Qoder,
    augments_session: Agent::Augment,
    opencodes_session: Agent::OpenCode,
}

#[test]
fn every_agent_with_hooks_has_its_session_here() {
    let hooked = Agent::ALL
        .into_iter()
        .filter(|a| a.adapter().hooks.is_some())
        .count();
    assert_eq!(hooked, 12, "add the agent to each_agent!");
}

// ---------------------------------------------------------------- Claude Code, in full

fn claude(session: &str, on: &str, more: Value) -> Value {
    let mut e = json!({ "session_id": session, "cwd": "/work/ledger", "hook_event_name": on });
    for (k, v) in more.as_object().unwrap() {
        e[k] = v.clone();
    }
    e
}

#[tokio::test]
async fn a_read_only_subagent_gets_no_line_about_writing_and_compacts_on_its_own() {
    let place = Place::new("reader");
    let lines = seed(&place).await;
    let a = Agent::Claude;
    place.hook(
        a,
        "SessionStart",
        &claude("s", "SessionStart", json!({ "source": "startup" })),
    );
    let explore = claude(
        "s",
        "SubagentStart",
        json!({ "agent_id": "ex1", "agent_type": "Explore" }),
    );
    let text = said(
        a,
        "SubagentStart",
        &place.hook(a, "SubagentStart", &explore),
        false,
    );
    assert!(text.contains(&lines[SEARCH].sentence), "{text}");
    for writes in [FLAG, TESTS] {
        assert!(!text.contains(&lines[writes].sentence), "{text}");
    }
    // Its own tool call: the line again, for it alone.
    let read = claude(
        "s",
        "PreToolUse",
        json!({ "agent_id": "ex1", "tool_name": "Bash", "tool_input": { "command": "cargo test" } }),
    );
    let text = said(a, "PreToolUse", &place.hook(a, "PreToolUse", &read), false);
    assert!(text.contains(&lines[TESTS].sentence), "{text}");
    nothing(a, "PreToolUse", &place.hook(a, "PreToolUse", &read));
    // The agent's own: given to it once too.
    let main = claude(
        "s",
        "PreToolUse",
        json!({ "tool_name": "Bash", "tool_input": { "command": "cargo test" } }),
    );
    said(a, "PreToolUse", &place.hook(a, "PreToolUse", &main), false);
    nothing(a, "PreToolUse", &place.hook(a, "PreToolUse", &main));
    // The subagent compacts, and starts again: its own lines again, and only
    // its own forgotten.
    said(
        a,
        "SubagentStart",
        &place.hook(a, "SubagentStart", &explore),
        false,
    );
    said(a, "PreToolUse", &place.hook(a, "PreToolUse", &read), false);
    nothing(a, "PreToolUse", &place.hook(a, "PreToolUse", &main));
}

#[tokio::test]
async fn between_steps_one_line_a_step_and_none_past_one_step_in_ten() {
    let place = Place::new("steps");
    let lines = seed(&place).await;
    let a = Agent::Claude;
    place.hook(
        a,
        "UserPromptSubmit",
        &claude(
            "s",
            "UserPromptSubmit",
            json!({ "prompt": "Fix the invoice" }),
        ),
    );
    let path = transcript(&place, a, THINKING).unwrap();
    let batch = claude(
        "s",
        "PostToolBatch",
        json!({ "transcript_path": path.display().to_string(), "tool_calls": [] }),
    );
    let tool = |n: usize| {
        claude(
            "s",
            "PostToolUse",
            json!({ "tool_name": "Read", "tool_use_id": format!("t{n}"), "tool_input": { "file_path": "/work/ledger/README.md" } }),
        )
    };
    place.hook(a, "PostToolUse", &tool(1));
    let text = said(
        a,
        "PostToolBatch",
        &place.hook(a, "PostToolBatch", &batch),
        false,
    );
    assert!(text.contains(&lines[ASSUME].sentence), "{text}");
    // Each line once a step, and once only.
    nothing(a, "PostToolBatch", &place.hook(a, "PostToolBatch", &batch));
    // Past one step in ten, nothing between steps, though the words match.
    let words = "I'll search the codebase for where the invoice is defined.";
    transcript(&place, a, words);
    for n in 2..=9 {
        place.hook(a, "PostToolUse", &tool(n));
    }
    nothing(a, "PostToolBatch", &place.hook(a, "PostToolBatch", &batch));
    for n in 10..=11 {
        place.hook(a, "PostToolUse", &tool(n));
    }
    let text = said(
        a,
        "PostToolBatch",
        &place.hook(a, "PostToolBatch", &batch),
        false,
    );
    assert!(text.contains(&lines[SEARCH].sentence), "{text}");
}

#[tokio::test]
async fn a_task_marked_done_takes_the_turns_one_hold() {
    let place = Place::new("task");
    let lines = seed(&place).await;
    let a = Agent::Claude;
    place.hook(
        a,
        "UserPromptSubmit",
        &claude(
            "s",
            "UserPromptSubmit",
            json!({ "prompt": "Fix the totals" }),
        ),
    );
    place.hook(
        a,
        "PostToolUse",
        &claude("s", "PostToolUse", json!({ "tool_name": "Edit", "tool_input": { "file_path": "/work/ledger/src/totals.rs" } })),
    );
    let done = claude(
        "s",
        "TaskCompleted",
        json!({ "task_id": "1", "task_subject": "Fix the totals" }),
    );
    let text = said(
        a,
        "TaskCompleted",
        &place.hook(a, "TaskCompleted", &done),
        false,
    );
    assert!(
        text.starts_with(END_LEAD) && text.contains(&lines[DONE].sentence),
        "{text}"
    );
    assert!(
        text.contains("you changed src/totals.rs, and haven't run the tests or a build this turn."),
        "{text}"
    );
    let stop = claude(
        "s",
        "Stop",
        json!({ "last_assistant_message": "Fixed.", "stop_hook_active": false }),
    );
    nothing(a, "Stop", &place.hook(a, "Stop", &stop));
}

#[tokio::test]
async fn nothing_is_said_with_no_persona_and_the_log_is_kept_all_the_same() {
    let place = Place::new("empty");
    let a = Agent::Claude;
    for (on, more) in [
        ("SessionStart", json!({ "source": "startup" })),
        ("UserPromptSubmit", json!({ "prompt": PROMPT })),
        (
            "PreToolUse",
            json!({ "tool_name": "Bash", "tool_input": { "command": "cargo test" } }),
        ),
        (
            "PostToolUse",
            json!({ "tool_name": "Edit", "tool_input": { "file_path": "/work/ledger/src/cli.rs" } }),
        ),
        (
            "Stop",
            json!({ "last_assistant_message": "Done.", "stop_hook_active": false }),
        ),
    ] {
        nothing(a, on, &place.hook(a, on, &claude("s", on, more)));
    }
    let pool = place.store().await;
    let kinds: Vec<String> =
        sqlx::query_scalar("select kind from session_events where session = 's' order by seq")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(kinds, ["prompt", "tool", "turn_end"]);
    pool.close().await;
}

#[tokio::test]
async fn off_in_an_agent_nothing_is_said_there_and_the_log_is_kept() {
    let place = Place::new("off");
    seed(&place).await;
    {
        let pool = place.store().await;
        let mut conn = pool.acquire().await.unwrap();
        kelve_store::settings::put(&mut conn, &json!({ "off": ["claude"] }))
            .await
            .unwrap();
        drop(conn);
        pool.close().await;
    }
    let a = Agent::Claude;
    for (on, more) in [
        ("SessionStart", json!({ "source": "startup" })),
        ("UserPromptSubmit", json!({ "prompt": PROMPT })),
    ] {
        nothing(a, on, &place.hook(a, on, &claude("s", on, more)));
    }
    let pool = place.store().await;
    let kinds: Vec<String> =
        sqlx::query_scalar("select kind from session_events where session = 's' order by seq")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(kinds, ["prompt"]);
    // On again, it's given at the next session's start.
    let mut conn = pool.acquire().await.unwrap();
    kelve_store::settings::put(&mut conn, &json!({ "off": [] }))
        .await
        .unwrap();
    drop(conn);
    pool.close().await;
    let start = place.hook(
        a,
        "SessionStart",
        &claude("t", "SessionStart", json!({ "source": "startup" })),
    );
    assert!(said(a, "SessionStart", &start, false).contains(START_LEAD));
}

#[tokio::test]
async fn whatever_goes_wrong_the_agents_turn_goes_on() {
    let place = Place::new("wrong");
    // A store kelve can't read: not SQLite at all.
    std::fs::create_dir_all(place.store_path().parent().unwrap()).unwrap();
    std::fs::write(place.store_path(), "not a database").unwrap();
    for (agent, on) in [
        (Agent::Claude, "UserPromptSubmit"),
        (Agent::Cursor, "preToolUse"),
        (Agent::Antigravity, "Stop"),
        (Agent::Copilot, "preToolUse"),
    ] {
        let event =
            json!({ "session_id": "s", "conversationId": "s", "sessionId": "s", "prompt": PROMPT });
        nothing(agent, on, &place.hook(agent, on, &event));
    }
    // Not JSON, or an event no hook of kelve's is on.
    let out = place.hook(Agent::Claude, "Stop", &json!("not an event"));
    nothing(Agent::Claude, "Stop", &out);
    nothing(
        Agent::Claude,
        "Notification",
        &place.hook(Agent::Claude, "Notification", &json!({})),
    );
}

// ---------------------------------------------------------------- the hook's time

/// A store as a person who uses kelve daily has one: sixty lines, a
/// month's session log of tens of thousands of events, and a long session
/// of their agent going on.
async fn busy(place: &Place) -> Vec<Line> {
    let mut lines = seed(place).await;
    let pool = place.store().await;
    let mut conn = pool.acquire().await.unwrap();
    for n in 0..54 {
        let l = line(
            &format!("you work on part {n} of the ledger's reports"),
            &format!("check part {n} against its totals"),
            "assuming it adds up",
            &[&format!("Working on part {n} of the reports")],
            Triggers {
                files: vec![format!("reports/part{n}/**")],
                tool: None,
                command: Some(format!(r"^make part{n}\b")),
            },
        );
        kelve_store::lines::keep(&mut conn, &l).await.unwrap();
        lines.push(l);
    }
    use kelve_store::session_log::{NewEvent, log};
    let input = json!({ "command": "cargo test --all" }).to_string();
    let mut tx = sqlx::Connection::begin(&mut *conn).await.unwrap();
    for session in 0..40 {
        let s = if session == 0 {
            "long".to_string()
        } else {
            format!("old{session}")
        };
        for n in 0..1_000 {
            let e = if n % 50 == 0 {
                NewEvent {
                    kind: "prompt",
                    text: Some("Fix the totals in the report"),
                    ..NewEvent::default()
                }
            } else {
                NewEvent {
                    kind: "tool",
                    tool: Some("Bash"),
                    input: Some(&input),
                    ended: Some(if n % 7 == 0 { "failed" } else { "ok" }),
                    subagent: (n % 3 == 0).then_some("sub1"),
                    ..NewEvent::default()
                }
            };
            log(&mut tx, &s, "claude", &e).await.unwrap();
        }
    }
    tx.commit().await.unwrap();
    drop(conn);
    pool.close().await;
    lines
}

/// Each of Claude Code's moments in a long session, timed.
fn timed_moments(place: &Place, path: &str) -> Vec<(&'static str, Duration)> {
    let a = Agent::Claude;
    let s = "long";
    let moments = [
        ("SessionStart", json!({ "source": "compact" })),
        (
            "UserPromptSubmit",
            json!({ "prompt": "Add a --json flag to the list command and test the invoice totals" }),
        ),
        (
            "SubagentStart",
            json!({ "agent_id": "sub9", "agent_type": "general-purpose" }),
        ),
        (
            "PreToolUse",
            json!({ "tool_name": "Bash", "tool_input": { "command": "cargo test" } }),
        ),
        (
            "PostToolUse",
            json!({ "tool_name": "Edit", "tool_input": { "file_path": "/work/ledger/src/cli.rs" } }),
        ),
        (
            "PostToolUseFailure",
            json!({ "tool_name": "Bash", "tool_input": { "command": "cargo build" }, "error": "error: nope" }),
        ),
        (
            "PostToolBatch",
            json!({ "transcript_path": path, "tool_calls": [] }),
        ),
        (
            "PreToolUse",
            json!({ "tool_name": "ExitPlanMode", "tool_input": { "plan": PLAN } }),
        ),
        (
            "Stop",
            json!({ "last_assistant_message": "Done.", "stop_hook_active": false }),
        ),
    ];
    moments
        .into_iter()
        .map(|(on, more)| {
            let out = place.hook(a, on, &claude(s, on, more));
            assert!(out.code == 0 || out.code == 2, "{on}: {out:?}");
            (on, out.took)
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_hook_answers_in_under_200_ms_on_a_busy_store_beside_a_kelve_thats_writing() {
    const MOST: Duration = Duration::from_millis(200);
    let place = Place::new("time");
    busy(&place).await;
    let path = transcript(&place, Agent::Claude, THINKING).unwrap();
    let path = path.display().to_string();
    // Once to warm the system's caches, as a hook that runs all day is.
    timed_moments(&place, &path);
    let alone = timed_moments(&place, &path);
    // kelve's app open beside it, writing to the same store all the while.
    let app = place.store().await;
    let writing = tokio::spawn(async move {
        let mut wrote = 0u32;
        let until = Instant::now() + Duration::from_secs(4);
        while Instant::now() < until {
            let mut conn = app.acquire().await.unwrap();
            let mut tx = sqlx::Connection::begin(&mut *conn).await.unwrap();
            for n in 0..20 {
                sqlx::query("insert into jobs (kind, key, run_at) values ('test', ?, 0) on conflict (key) do update set run_at = run_at + 1")
                    .bind(format!("k{n}"))
                    .execute(&mut *tx)
                    .await
                    .unwrap();
            }
            tx.commit().await.unwrap();
            wrote += 1;
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        app.close().await;
        wrote
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    let beside = timed_moments(&place, &path);
    let wrote = writing.await.unwrap();
    assert!(wrote > 50, "kelve kept writing: {wrote}");
    for (when, times) in [("alone", &alone), ("beside a kelve writing", &beside)] {
        let shown: Vec<String> = times
            .iter()
            .map(|(on, took)| format!("{on} {}ms", took.as_millis()))
            .collect();
        println!("the hook's time, {when}: {}", shown.join(", "));
        for (on, took) in times {
            assert!(*took < MOST, "{on} took {took:?} {when}");
        }
    }
}
