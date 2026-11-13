//! `kelve moment`: what kelve's hook runs, on each agent's own events
//! (`core::agents`, `core::hook`). The installed command names the agent
//! and the event: `kelve moment --agent codex --on PostToolUse`. It reads
//! the event on standard input, keeps what the session log keeps of it,
//! and says the person's lines as they apply (`server::persona`), reading
//! and writing kelve's store itself: it works the same while kelve's app
//! is closed and while it's open. What it prints is as the agent takes it
//! at that event, in the best way the agent's adapter declares there, and
//! what the agent needs to hear when kelve has nothing. It never fails the
//! agent's turn: whatever goes wrong, it says nothing, and exits as the
//! agent needs.

use std::io::Read;
use std::time::Duration;

use kelve_core::agents::{Agent, Lands, Reply};
use kelve_core::hook::moment;
use serde_json::Value;

/// How long the hook may take before it gives up and says nothing: far
/// more than it needs (tens of milliseconds), so only a store that's stuck
/// costs the agent this.
const LIMIT: Duration = Duration::from_secs(1);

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
    let reply = tokio::time::timeout(LIMIT, answer(agent, &on, &event))
        .await
        .unwrap_or_else(|_| agent.quiet(&on));
    say(reply);
    Ok(())
}

/// What the hook prints for an event: kelve's text at it, in the agent's
/// way there, or what the agent needs to hear when kelve has nothing.
async fn answer(agent: Agent, on: &str, event: &Value) -> Reply {
    let Some(m) = moment(agent, on, event) else {
        return agent.quiet(on);
    };
    let path = kelve_server::config::store_path(&kelve_server::config::data_dir());
    let said = async {
        let pool = kelve_store::open_for_agent(&path).await?;
        let mut conn = pool.acquire().await?;
        let said = kelve_server::persona::at_moment(&mut conn, agent, &m).await;
        drop(conn);
        pool.close().await;
        said
    };
    let Ok(said) = said.await else {
        return agent.quiet(on);
    };
    // The way kelve's text reaches the agent here: the reason its call is
    // refused, or the best other way it has at this event.
    let way = agent
        .ways(m.at)
        .into_iter()
        .filter(|(at, _)| at.eq_ignore_ascii_case(on))
        .map(|(_, way)| way)
        .find(|way| (way.lands == Lands::Refusal) == said.refuse);
    match way {
        Some(way) if !said.text.is_empty() => agent.answer_with(on, way, &said.text),
        _ => agent.quiet(on),
    }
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
}
