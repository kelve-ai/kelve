//! `kelve moment`: what kelve's hook runs, on each agent's own events
//! (`core::agents`, `core::hook`). The installed command names the agent
//! and the event:
//! `kelve moment --agent codex --on PostToolUse`. While the person's
//! persona has lines or a character, it gives them: as the session starts,
//! as they send a message, before a tool and as each applies, and again
//! after the agent compacts its conversation (`server::persona`). It reads
//! the event on standard input, answers in a fraction of a second or says
//! nothing, and starts nothing when kelve isn't running. Never an error. At
//! every event it passes on what the session log keeps
//! (`core::hook::step`): on events kelve only logs, that alone. What it
//! prints is as the agent takes it at that event, and what the agent needs
//! to hear when kelve has nothing (`core::agents::Agent::answer`).

use std::io::Read;
use std::time::Duration;

use kelve_core::agents::{Agent, Reply};
use kelve_core::hook::moment;
use serde_json::Value;

use crate::client::Kelve;

/// How long the hook waits for kelve.
const WAIT: Duration = Duration::from_millis(200);
/// How long it waits at a session's first moment: kelve has the most to say
/// then, the rules the session starts with, and a rule it says once a
/// session is lost if the hook gives up first.
const FIRST_WAIT: Duration = Duration::from_millis(500);

/// The agent and event, from the command's flags, else from the event, for
/// a hook installed before they were named: Claude Code's.
fn which(agent: Option<&str>, on: Option<&str>, event: &Value) -> (Agent, String) {
    let agent = agent.and_then(Agent::parse).unwrap_or(Agent::Claude);
    let on = on
        .map(str::to_string)
        .or_else(|| event["hook_event_name"].as_str().map(str::to_string))
        .unwrap_or_else(|| "UserPromptSubmit".into());
    (agent, on)
}

/// `kelve moment`.
pub async fn run(agent: Option<&str>, on: Option<&str>) -> anyhow::Result<()> {
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return Ok(());
    }
    let mut event: Value = serde_json::from_str(&input).unwrap_or(Value::Null);
    let (agent, on) = which(agent, on, &event);
    // Kiro gives the person's message in a variable of its own.
    if let (Some(var), Some(fields)) = (agent.adapter().prompt_var, event.as_object_mut())
        && !fields.contains_key("prompt")
        && let Ok(said) = std::env::var(var)
    {
        fields.insert("prompt".into(), said.into());
    }
    let Some(m) = moment(agent, &on, &event) else {
        say(agent.quiet(&on));
        return Ok(());
    };
    // An event only logged: nothing to say.
    let logged = m.what == "logged";
    let wait = if logged {
        // Never a session's first: that's for the moment kelve speaks at.
        WAIT
    } else if m.what == "compacted" || first_moment(&m.session) {
        FIRST_WAIT
    } else {
        WAIT
    };
    let text = match Kelve::new(wait) {
        Ok(kelve) => match kelve.send(kelve.post("/api/agent/moment").json(&m)).await {
            Ok(v) => v["text"].as_str().unwrap_or_default().to_string(),
            Err(_) => String::new(),
        },
        Err(_) => String::new(),
    };
    say(agent.answer(&on, &text));
    Ok(())
}

/// Prints what the agent takes, and ends as it must: exiting 2 is how some
/// agents take a refusal or a reason to go on.
fn say(reply: Reply) {
    if let Some(out) = reply.out {
        anstream::println!("{out}");
    }
    if let Some(err) = reply.err {
        anstream::eprintln!("{err}");
    }
    if reply.code != 0 {
        std::process::exit(i32::from(reply.code));
    }
}

/// A session's id as a file's name: its letters, digits and dashes, 64 at most.
fn session_name(session: &str) -> String {
    session
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(64)
        .collect()
}

/// Whether this is the session's first moment the hook has seen: each
/// session leaves an empty file in the temporary folder as it's first seen.
fn first_moment(session: &str) -> bool {
    let name = session_name(session);
    if name.is_empty() {
        return false;
    }
    let seen = std::env::temp_dir().join(format!("kelve-moment-seen-{name}"));
    if seen.exists() {
        return false;
    }
    std::fs::write(&seen, b"").is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_hook_installed_before_agents_were_named_is_claude_codes() {
        let (agent, on) = which(
            None,
            None,
            &json!({ "hook_event_name": "PostToolUseFailure" }),
        );
        assert_eq!((agent, on.as_str()), (Agent::Claude, "PostToolUseFailure"));
        let (agent, on) = which(Some("cursor"), Some("postToolUse"), &json!({}));
        assert_eq!((agent, on.as_str()), (Agent::Cursor, "postToolUse"));
    }

    #[test]
    fn a_sessions_first_moment_is_the_first_only() {
        let session = format!("first-moment-test-{}", std::process::id());
        assert!(first_moment(&session));
        assert!(!first_moment(&session));
        assert!(!first_moment(""), "no session, no first");
        let _ =
            std::fs::remove_file(std::env::temp_dir().join(format!("kelve-moment-seen-{session}")));
    }
}
