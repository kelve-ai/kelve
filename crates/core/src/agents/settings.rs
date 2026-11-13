//! kelve's hook and MCP server in an agent's own settings, put in and
//! taken out only with the person's yes: given what a file holds, what it
//! should hold. kelve adds only its own entries, and takes out only those,
//! leaving everything else in the file as it was; a file it can't read it
//! leaves alone. No IO: the caller reads and writes the files, and runs any
//! command.

use serde_json::{Map, Value, json};

use super::{Agent, COMMAND, Entry, Layout, Mcp, Moment, opencode};

/// What older kelves ran, taken out as kelve's own: before the session
/// log, and Augment's script, from before Augment ran commands inline.
const LEGACY: [&str; 2] = ["kelve notes --waiting", "kelve-moment.sh"];

/// Files an older kelve put in, which go with its hook: Augment's script.
pub const LEFT_BEHIND: [(Agent, &str); 1] = [(Agent::Augment, "hooks/kelve-moment.sh")];

/// Whether a piece of an agent's file is kelve's hook.
fn is_kelves(v: &Value) -> bool {
    match v {
        Value::String(s) => s.starts_with(COMMAND) || LEGACY.iter().any(|l| s.contains(l)),
        Value::Array(a) => a.iter().any(is_kelves),
        Value::Object(o) => o.values().any(is_kelves),
        _ => false,
    }
}

/// A file, parsed: empty for an empty one, an error for one that isn't a
/// JSON object, which kelve then leaves alone.
fn parse(agent: Agent, text: &str) -> Result<Map<String, Value>, String> {
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(format!(
            "{}'s settings aren't JSON kelve can read, so they're left as they are.",
            agent.shown()
        )),
    }
}

fn write(settings: &Map<String, Value>) -> String {
    let mut text = serde_json::to_string_pretty(settings).unwrap_or_else(|_| "{}".into());
    text.push('\n');
    text
}

fn unreadable(agent: Agent) -> String {
    format!(
        "{}'s hooks are in a shape kelve can't read, so they're left as they are.",
        agent.shown()
    )
}

/// Whether kelve's hook on an event runs on tools, so needs a matcher
/// where the agent wants one.
fn on_tools(moments: &[Moment]) -> bool {
    moments.contains(&Moment::BeforeTool) || moments.contains(&Moment::AfterTool)
}

/// kelve's entry for each event, as it goes in a file the agent shares.
fn entries(agent: Agent) -> Vec<(&'static str, Value)> {
    let Some(hooks) = agent.adapter().hooks else {
        return Vec::new();
    };
    hooks
        .events
        .iter()
        .map(|h| {
            let command = agent.command(h.on);
            let entry = match hooks.layout {
                Layout::Flat => json!({ "command": command }),
                Layout::Named if !on_tools(h.moments) => {
                    json!({ "type": "command", "command": command })
                }
                Layout::Named => json!({
                    "matcher": "*",
                    "hooks": [{ "type": "command", "command": command }],
                }),
                Layout::Nested { named: true, .. } => {
                    json!({ "hooks": [{ "name": "kelve", "type": "command", "command": command }] })
                }
                _ => json!({ "hooks": [{ "type": "command", "command": command }] }),
            };
            (h.on, entry)
        })
        .collect()
}

/// kelve's own file, for an agent that reads a folder of them.
fn own(agent: Agent) -> Option<String> {
    let hooks = agent.adapter().hooks?;
    let value = match hooks.layout {
        Layout::Copilot => {
            let mut by_event = Map::new();
            for h in hooks.events {
                let command = agent.command(h.on);
                // Copilot refuses a tool when its hook exits otherwise than
                // 0, kelve missing included: this one never does.
                by_event.insert(
                    h.on.into(),
                    json!([{
                        "type": "command",
                        "bash": format!("{command} || true"),
                        "powershell": format!("{command}; exit 0"),
                        "timeoutSec": 10,
                    }]),
                );
            }
            json!({ "version": 1, "hooks": by_event })
        }
        Layout::Kiro => {
            let list: Vec<Value> = hooks
                .events
                .iter()
                .map(|h| {
                    json!({
                        "name": format!("kelve {}", h.on),
                        "trigger": h.on,
                        "action": { "type": "command", "command": agent.command(h.on) },
                        "timeout": 10,
                        "enabled": true,
                    })
                })
                .collect();
            json!({ "version": "v1", "hooks": list })
        }
        Layout::Plugin => return Some(opencode::PLUGIN.to_string()),
        _ => return None,
    };
    Some(format!(
        "{}\n",
        serde_json::to_string_pretty(&value).unwrap_or_default()
    ))
}

/// Where an agent's events are, in a file it shares.
fn container(agent: Agent, settings: &Map<String, Value>) -> Option<&Map<String, Value>> {
    match agent.adapter().hooks?.layout {
        Layout::Nested { under: None, .. } => Some(settings),
        Layout::Nested {
            under: Some(key), ..
        } => settings.get(key).and_then(Value::as_object),
        Layout::Flat => settings.get("hooks").and_then(Value::as_object),
        Layout::Named => settings.get("kelve").and_then(Value::as_object),
        _ => None,
    }
}

/// kelve's entries in a file the agent shares, by event.
fn kelves(agent: Agent, settings: &Map<String, Value>) -> Vec<(String, Value)> {
    let Some(events) = container(agent, settings) else {
        return Vec::new();
    };
    let mut out: Vec<(String, Value)> = events
        .iter()
        .filter_map(|(event, on)| on.as_array().map(|on| (event, on)))
        .flat_map(|(event, on)| {
            on.iter()
                .filter(|e| is_kelves(e))
                .map(|e| (event.clone(), e.clone()))
        })
        .collect();
    out.sort_by_key(|(event, _)| event.clone());
    out
}

/// Whether an agent's file holds any of kelve's hook: then the person said
/// yes to it, and it's kept up to date.
pub fn partly(agent: Agent, text: &str) -> bool {
    match agent.adapter().hooks.map(|h| h.layout) {
        None => false,
        Some(Layout::Plugin) => text.contains(r#"["moment", "--agent""#),
        Some(_) => parse(agent, text).is_ok_and(|s| is_kelves(&Value::Object(s))),
    }
}

/// Whether an agent's file holds kelve's hook just as this kelve puts it
/// in: on every event it runs on, and on no other.
pub fn installed(agent: Agent, text: &str) -> bool {
    if let Some(own) = own(agent) {
        return match agent.adapter().hooks.map(|h| h.layout) {
            Some(Layout::Plugin) => text == own,
            _ => {
                serde_json::from_str::<Value>(text).ok() == serde_json::from_str::<Value>(&own).ok()
            }
        };
    }
    let Ok(settings) = parse(agent, text) else {
        return false;
    };
    let mut want: Vec<(String, Value)> = entries(agent)
        .into_iter()
        .map(|(e, v)| (e.to_string(), v))
        .collect();
    want.sort_by_key(|(event, _)| event.clone());
    !want.is_empty() && kelves(agent, &settings) == want
}

/// The file without kelve's entries, and nothing else changed.
fn without(agent: Agent, mut settings: Map<String, Value>) -> Result<Map<String, Value>, String> {
    let Some(layout) = agent.adapter().hooks.map(|h| h.layout) else {
        return Ok(settings);
    };
    let key = match layout {
        Layout::Named => {
            settings.remove("kelve");
            return Ok(settings);
        }
        Layout::Nested { under, .. } => under,
        _ => Some("hooks"),
    };
    let events = match key {
        Some(k) => match settings.get_mut(k) {
            None => return Ok(settings),
            Some(Value::Object(o)) => o,
            Some(_) => return Err(unreadable(agent)),
        },
        None => &mut settings,
    };
    let names: Vec<String> = events.keys().cloned().collect();
    for name in names {
        if let Some(on) = events.get_mut(&name).and_then(Value::as_array_mut) {
            let had = on.len();
            on.retain(|e| !is_kelves(e));
            if on.is_empty() && had > 0 {
                events.remove(&name);
            }
        }
    }
    if let Some(k) = key
        && settings
            .get(k)
            .and_then(Value::as_object)
            .is_some_and(Map::is_empty)
    {
        settings.remove(k);
        if layout == Layout::Flat && settings.len() == 1 && settings.contains_key("version") {
            settings.remove("version");
        }
    }
    Ok(settings)
}

/// The agent's file with kelve's hook in, once, on each of its events.
pub fn put_hooks(agent: Agent, text: &str) -> Result<String, String> {
    if let Some(own) = own(agent) {
        return Ok(own);
    }
    let Some(layout) = agent.adapter().hooks.map(|h| h.layout) else {
        return Ok(text.to_string());
    };
    if installed(agent, text) {
        return Ok(text.to_string());
    }
    let mut settings = without(agent, parse(agent, text)?)?;
    if layout == Layout::Named {
        let mut set = Map::new();
        set.insert("enabled".into(), json!(true));
        for (event, entry) in entries(agent) {
            set.insert(event.into(), json!([entry]));
        }
        settings.insert("kelve".into(), Value::Object(set));
        return Ok(write(&settings));
    }
    if layout == Layout::Flat {
        settings.entry("version").or_insert(json!(1));
    }
    let events = match layout {
        Layout::Nested { under: None, .. } => &mut settings,
        Layout::Nested {
            under: Some(key), ..
        } => {
            let hooks = settings.entry(key).or_insert_with(|| json!({}));
            hooks.as_object_mut().ok_or_else(|| unreadable(agent))?
        }
        _ => {
            let hooks = settings.entry("hooks").or_insert_with(|| json!({}));
            hooks.as_object_mut().ok_or_else(|| unreadable(agent))?
        }
    };
    for (event, entry) in entries(agent) {
        let on = events.entry(event).or_insert_with(|| json!([]));
        on.as_array_mut()
            .ok_or_else(|| unreadable(agent))?
            .push(entry);
    }
    Ok(write(&settings))
}

/// The agent's file with kelve's hook taken out, and nothing else; None
/// when the file is kelve's own, to be deleted.
pub fn take_hooks(agent: Agent, text: &str) -> Result<Option<String>, String> {
    if own(agent).is_some() {
        return Ok(None);
    }
    let settings = parse(agent, text)?;
    if !is_kelves(&Value::Object(settings.clone())) {
        return Ok(Some(text.to_string()));
    }
    Ok(Some(write(&without(agent, settings)?)))
}

/// kelve's MCP server, as an agent's file holds it.
fn mcp_entry(entry: Entry, kelve: &str) -> Value {
    match entry {
        Entry::Plain => json!({ "command": kelve, "args": ["mcp"] }),
        Entry::Stdio => json!({ "type": "stdio", "command": kelve, "args": ["mcp"] }),
        Entry::Copilot => {
            json!({ "type": "local", "command": kelve, "args": ["mcp"], "tools": ["*"] })
        }
        Entry::OpenCode => json!({ "type": "local", "command": [kelve, "mcp"] }),
    }
}

/// The agent's command that adds, takes out or shows kelve's MCP server,
/// with kelve where it is; None for an agent that keeps it in a file kelve
/// writes.
pub fn mcp_command(agent: Agent, which: McpCommand, kelve: &str) -> Option<Vec<String>> {
    let Mcp::Command { add, remove, get } = agent.adapter().mcp else {
        return None;
    };
    let args = match which {
        McpCommand::Add => add,
        McpCommand::Remove => remove,
        McpCommand::Get => get,
    };
    Some(args.iter().map(|a| a.replace("{kelve}", kelve)).collect())
}

/// Which of an agent's MCP commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum McpCommand {
    Add,
    Remove,
    Get,
}

/// kelve's MCP server as the person would add it to an agent's file by
/// hand: the keys it goes under, and the entry.
pub fn mcp_by_hand(agent: Agent, kelve: &str) -> String {
    let Mcp::Json { at, entry, .. } = agent.adapter().mcp else {
        return format!("{kelve} mcp");
    };
    let mut value = json!({ "kelve": mcp_entry(entry, kelve) });
    for key in at.iter().rev() {
        value = json!({ *key: value });
    }
    value.to_string()
}

/// Whether an agent's file holds kelve's MCP server.
pub fn mcp_in(agent: Agent, text: &str) -> bool {
    let Mcp::Json { at, .. } = agent.adapter().mcp else {
        return false;
    };
    let Ok(settings) = parse(agent, text) else {
        return false;
    };
    let mut here = &Value::Object(settings);
    for key in at {
        match here.get(*key) {
            Some(v) => here = v,
            None => return false,
        }
    }
    here.get("kelve").is_some()
}

/// The agent's file with kelve's MCP server in, as this kelve runs it,
/// merged into what's there; None when it's in already, just so.
pub fn put_mcp(agent: Agent, text: &str, kelve: &str) -> Result<Option<String>, String> {
    let Mcp::Json { at, entry, .. } = agent.adapter().mcp else {
        return Ok(None);
    };
    let mut settings = parse(agent, text)?;
    let want = mcp_entry(entry, kelve);
    let mut here = &mut settings;
    for key in at {
        here = here
            .entry(*key)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| unreadable(agent))?;
    }
    if here.get("kelve") == Some(&want) {
        return Ok(None);
    }
    here.insert("kelve".into(), want);
    Ok(Some(write(&settings)))
}

/// The agent's file without kelve's MCP server, and what held only it;
/// None when it wasn't there.
pub fn take_mcp(agent: Agent, text: &str) -> Result<Option<String>, String> {
    let Mcp::Json { at, .. } = agent.adapter().mcp else {
        return Ok(None);
    };
    if !mcp_in(agent, text) {
        return Ok(None);
    }
    let mut settings = parse(agent, text)?;
    fn take(map: &mut Map<String, Value>, at: &[&str]) {
        match at.split_first() {
            None => {
                map.remove("kelve");
            }
            Some((key, rest)) => {
                if let Some(inner) = map.get_mut(*key).and_then(Value::as_object_mut) {
                    take(inner, rest);
                    if inner.is_empty() {
                        map.remove(*key);
                    }
                }
            }
        }
    }
    take(&mut settings, at);
    Ok(Some(write(&settings)))
}

/// What turning an agent's reasoning summaries on came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Turned {
    /// kelve set it: the settings, with it on.
    On(String),
    /// The person has it on already: nothing changes, and it stays theirs.
    Already,
    /// The person has it off: kelve leaves their choice as it is.
    Off,
}

/// An agent's settings with its reasoning summaries on, merged into
/// what's there; a value the person set is theirs.
pub fn summaries_on(agent: Agent, text: &str) -> Result<Turned, String> {
    let Some(s) = agent.adapter().summaries else {
        return Ok(Turned::Already);
    };
    let mut settings = parse(agent, text)?;
    match settings.get(s.key) {
        Some(Value::Bool(true)) => Ok(Turned::Already),
        Some(_) => Ok(Turned::Off),
        None => {
            settings.insert(s.key.into(), Value::Bool(true));
            Ok(Turned::On(write(&settings)))
        }
    }
}

/// An agent's settings without the reasoning summaries kelve turned on,
/// and nothing else changed; as they were when they aren't on.
pub fn summaries_off(agent: Agent, text: &str) -> Result<String, String> {
    let Some(s) = agent.adapter().summaries else {
        return Ok(text.to_string());
    };
    let mut settings = parse(agent, text)?;
    if settings.get(s.key) != Some(&Value::Bool(true)) {
        return Ok(text.to_string());
    }
    settings.remove(s.key);
    Ok(write(&settings))
}
