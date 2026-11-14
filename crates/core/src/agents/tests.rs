#![allow(clippy::unwrap_used)]
use super::settings::*;
use super::*;

/// Each agent's events, as its docs give them, with made-up content
/// (`fixtures/<agent>.json`).
fn fixtures(agent: Agent) -> Option<Value> {
    let text = match agent {
        Agent::Claude => include_str!("fixtures/claude.json"),
        Agent::Codex => include_str!("fixtures/codex.json"),
        Agent::Cursor => include_str!("fixtures/cursor.json"),
        Agent::Copilot => include_str!("fixtures/copilot.json"),
        Agent::Gemini => include_str!("fixtures/gemini.json"),
        Agent::Antigravity => include_str!("fixtures/antigravity.json"),
        Agent::Kiro => include_str!("fixtures/kiro.json"),
        Agent::Droid => include_str!("fixtures/droid.json"),
        Agent::Qwen => include_str!("fixtures/qwen.json"),
        Agent::Qoder => include_str!("fixtures/qoder.json"),
        Agent::Augment => include_str!("fixtures/augment.json"),
        Agent::OpenCode => include_str!("fixtures/opencode.json"),
        _ => return None,
    };
    Some(serde_json::from_str(text).unwrap())
}

#[test]
fn every_agent_is_known_by_its_names() {
    let mut names = std::collections::HashSet::new();
    for agent in Agent::ALL {
        let a = agent.adapter();
        assert!(names.insert(a.name), "{} twice", a.name);
        assert_eq!(Agent::parse(a.name), Some(agent));
        assert_eq!(Agent::parse(a.shown), Some(agent));
        for alias in a.aliases {
            assert_eq!(Agent::parse(alias), Some(agent), "{alias}");
        }
        assert!(!a.marks.is_empty() || !a.commands.is_empty(), "{}", a.name);
    }
    assert_eq!(Agent::parse("Claude Code"), Some(Agent::Claude));
    assert_eq!(Agent::parse("factory"), Some(Agent::Droid));
    assert_eq!(Agent::parse("nobody"), None);
}

#[test]
fn every_event_kelve_runs_on_has_a_fixture_and_reads_as_its_moment() {
    for agent in Agent::ALL {
        let Some(hooks) = agent.adapter().hooks else {
            assert!(fixtures(agent).is_none());
            continue;
        };
        let events = fixtures(agent).unwrap();
        let events = events.as_object().unwrap();
        let on: Vec<&str> = hooks.events.iter().map(|h| h.on).collect();
        let fixed: Vec<&str> = events.keys().map(String::as_str).collect();
        assert_eq!(on, fixed, "{}: its events, in order", agent.name());
        for hook in hooks.events {
            let event = &events[hook.on];
            let at = agent.moment(hook.on, event).unwrap();
            assert!(hook.moments.contains(&at), "{} {}", agent.name(), hook.on);
            // Read whole by the hook, without a panic; where it's passed
            // on, it says whose and where.
            if let Some(m) = crate::hook::moment(agent, hook.on, event) {
                assert_eq!(m.at, at);
                assert!(!m.session.is_empty(), "{} {}", agent.name(), hook.on);
                assert_eq!(m.cwd, "/work/ledger", "{} {}", agent.name(), hook.on);
                assert!(!serde_json::to_string(&m).unwrap().contains("sam@"));
            }
        }
    }
    let claude = fixtures(Agent::Claude).unwrap();
    assert_eq!(
        Agent::Claude.moment("SessionStart", &claude["SessionStart"]),
        Some(Moment::Compacted)
    );
    let qwen = fixtures(Agent::Qwen).unwrap();
    assert_eq!(
        Agent::Qwen.moment("PreToolUse", &qwen["PreToolUse"]),
        Some(Moment::Plan)
    );
    assert_eq!(Agent::Claude.moment("Notification", &claude["Stop"]), None);
}

#[test]
fn what_each_agent_can_be_told_is_declared_where_it_can_be() {
    for agent in Agent::ALL {
        let Some(hooks) = agent.adapter().hooks else {
            continue;
        };
        for hook in hooks.events {
            for way in hook.ways {
                let fits = match way.lands {
                    Lands::Refusal => hook.moments.contains(&Moment::BeforeTool),
                    Lands::Continue => hook.moments.iter().any(|m| {
                        matches!(m, Moment::TurnEnd | Moment::SubagentEnd | Moment::TaskDone)
                    }),
                    Lands::Prompt => hook.moments.contains(&Moment::Prompt),
                    Lands::Summary => hook.moments.contains(&Moment::Compacting),
                    _ => true,
                };
                assert!(fits, "{} {} {:?}", agent.name(), hook.on, way.lands);
            }
        }
    }
    // The lowest common ground: every agent with hooks hears something
    // after a tool or before its next request, and refusing or a turn
    // that goes on, where its docs say so.
    for agent in [
        Agent::Claude,
        Agent::Codex,
        Agent::Gemini,
        Agent::Cursor,
        Agent::Copilot,
    ] {
        assert!(agent.speaks_at(Moment::Start), "{}", agent.name());
        assert!(agent.speaks_at(Moment::AfterTool), "{}", agent.name());
        assert!(!agent.ways(Moment::TurnEnd).is_empty(), "{}", agent.name());
        assert!(
            agent
                .ways(Moment::BeforeTool)
                .iter()
                .any(|(_, w)| w.lands == Lands::Refusal),
            "{}",
            agent.name()
        );
    }
    // Claude Code and Codex add the person's message, before a tool, and a
    // subagent's start; Claude Code alone, a step.
    for agent in [Agent::Claude, Agent::Codex] {
        for m in [Moment::Prompt, Moment::BeforeTool, Moment::SubagentStart] {
            assert!(agent.speaks_at(m), "{} {m:?}", agent.name());
        }
    }
    assert!(Agent::Claude.speaks_at(Moment::Batch));
    assert!(!Agent::Codex.speaks_at(Moment::Batch));
    assert!(!Agent::Cursor.speaks_at(Moment::Prompt));
    assert!(!Agent::Copilot.speaks_at(Moment::Prompt));
    assert!(!Agent::Gemini.speaks_at(Moment::BeforeTool));
    assert!(Agent::Antigravity.speaks_at(Moment::Batch));
    assert!(Agent::Zed.ways(Moment::Start).is_empty());
}

/// What the hook prints at an event in the first way it has there, or
/// what the agent needs to hear when there's none.
fn answer(agent: Agent, on: &str, text: &str) -> Reply {
    match agent.hook(on).and_then(|h| h.ways.first()) {
        Some(way) => agent.answer_with(on, *way, text),
        None => agent.quiet(on),
    }
}

#[test]
fn each_agent_is_answered_its_own_way() {
    let out = |agent: Agent, on: &str| {
        let r = answer(agent, on, "a line");
        serde_json::from_str::<Value>(r.out.as_deref().unwrap_or("null")).unwrap_or(Value::Null)
    };
    assert_eq!(
        out(Agent::Claude, "PostToolUse")["hookSpecificOutput"]["additionalContext"],
        "a line"
    );
    assert_eq!(
        out(Agent::Claude, "PreToolUse")["hookSpecificOutput"]["hookEventName"],
        "PreToolUse"
    );
    assert_eq!(
        out(Agent::Cursor, "postToolUse")["additional_context"],
        "a line"
    );
    assert_eq!(out(Agent::Cursor, "stop")["followup_message"], "a line");
    assert_eq!(
        out(Agent::Copilot, "sessionStart")["additionalContext"],
        "a line"
    );
    assert_eq!(out(Agent::Copilot, "agentStop")["decision"], "block");
    assert_eq!(out(Agent::Gemini, "AfterAgent")["decision"], "deny");
    assert_eq!(
        out(Agent::Antigravity, "PreInvocation")["injectSteps"][0]["ephemeralMessage"],
        "a line"
    );
    assert_eq!(
        answer(Agent::Kiro, "PostToolUse", "a line").out.as_deref(),
        Some("a line")
    );
    assert_eq!(
        answer(Agent::OpenCode, "context", "a line").out.as_deref(),
        Some("a line")
    );
    // Refusing, in each agent's shape.
    let refuse = |agent: Agent, on: &str| {
        let (_, way) = agent
            .ways(Moment::BeforeTool)
            .into_iter()
            .find(|(e, w)| *e == on && w.lands == Lands::Refusal)
            .unwrap();
        agent.answer_with(on, way, "not yet")
    };
    let claude: Value =
        serde_json::from_str(&refuse(Agent::Claude, "PreToolUse").out.unwrap()).unwrap();
    assert_eq!(claude["hookSpecificOutput"]["permissionDecision"], "deny");
    let cursor: Value =
        serde_json::from_str(&refuse(Agent::Cursor, "preToolUse").out.unwrap()).unwrap();
    assert_eq!(
        (
            cursor["permission"].as_str(),
            cursor["agent_message"].as_str()
        ),
        (Some("deny"), Some("not yet"))
    );
    let kiro = refuse(Agent::Kiro, "PreToolUse");
    assert_eq!(
        (kiro.err.as_deref(), kiro.code, kiro.out),
        (Some("not yet"), 2, None)
    );
    // Nothing to say: nothing, or what the agent needs to hear then.
    assert_eq!(answer(Agent::Claude, "PostToolUse", "  "), Reply::default());
    assert_eq!(
        answer(Agent::Cursor, "preToolUse", "").out.as_deref(),
        Some("{}")
    );
    assert_eq!(
        answer(Agent::Cursor, "subagentStart", "a line")
            .out
            .as_deref(),
        Some("{}")
    );
    assert_eq!(
        answer(Agent::Antigravity, "Stop", "").out.as_deref(),
        Some(r#"{"decision":"stop"}"#)
    );
    assert_eq!(answer(Agent::Augment, "Stop", "a line"), Reply::default());
    // Up to what each agent's docs allow.
    let long = "x".repeat(20_000);
    let said = |agent: Agent, on: &str| -> usize {
        let v: Value = serde_json::from_str(&answer(agent, on, &long).out.unwrap()).unwrap();
        v["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
            .chars()
            .count()
    };
    assert_eq!(said(Agent::Claude, "UserPromptSubmit"), 10_000);
    assert_eq!(said(Agent::Codex, "UserPromptSubmit"), MOST);
}

const THEIRS: &str = r#"{
  "model": "opus",
  "hooks": {
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "echo hi" }] }],
    "Stop": [{ "hooks": [{ "type": "command", "command": "say done" }] }]
  }
}"#;

#[test]
fn every_agents_hook_goes_in_once_and_comes_out_leaving_theirs() {
    for agent in Agent::ALL {
        let Some(hooks) = agent.adapter().hooks else {
            assert_eq!(put_hooks(agent, "{}").unwrap(), "{}");
            continue;
        };
        let with = put_hooks(agent, "").unwrap();
        assert!(installed(agent, &with), "{}", agent.name());
        assert!(partly(agent, &with), "{}", agent.name());
        assert_eq!(
            put_hooks(agent, &with).unwrap(),
            with,
            "{} once",
            agent.name()
        );
        for hook in hooks.events {
            assert!(
                with.contains(&agent.command(hook.on))
                    || with.contains(&format!("\"{}\"", hook.on)),
                "{} {}",
                agent.name(),
                hook.on
            );
        }
        match take_hooks(agent, &with).unwrap() {
            None => assert!(matches!(
                hooks.layout,
                Layout::Copilot | Layout::Kiro | Layout::Plugin
            )),
            Some(gone) => assert_eq!(
                serde_json::from_str::<Value>(&gone).unwrap(),
                json!({}),
                "{}",
                agent.name()
            ),
        }
    }
    // Beside what was there, kept as it was.
    let with = put_hooks(Agent::Claude, THEIRS).unwrap();
    let v: Value = serde_json::from_str(&with).unwrap();
    assert_eq!(v["model"], "opus");
    assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "say done");
    assert_eq!(v["hooks"]["UserPromptSubmit"].as_array().unwrap().len(), 2);
    assert_eq!(
        v["hooks"]["PostToolUse"][0]["hooks"][0]["command"],
        "kelve moment --agent claude --on PostToolUse"
    );
    assert!(
        v["hooks"]["PreToolUse"][0].get("matcher").is_none(),
        "every tool"
    );
    let without: Value =
        serde_json::from_str(&take_hooks(Agent::Claude, &with).unwrap().unwrap()).unwrap();
    assert_eq!(without, serde_json::from_str::<Value>(THEIRS).unwrap());
    // Each agent's own shape.
    let cursor: Value = serde_json::from_str(
        &put_hooks(
            Agent::Cursor,
            r#"{"version":1,"hooks":{"stop":[{"command":"say done"}]}}"#,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(cursor["hooks"]["stop"][0]["command"], "say done");
    assert_eq!(
        cursor["hooks"]["postToolUseFailure"][0]["command"],
        "kelve moment --agent cursor --on postToolUseFailure"
    );
    let droid: Value = serde_json::from_str(&put_hooks(Agent::Droid, "").unwrap()).unwrap();
    assert!(droid["PostToolUse"].is_array(), "at the top of its file");
    let gemini: Value = serde_json::from_str(&put_hooks(Agent::Gemini, "").unwrap()).unwrap();
    assert_eq!(gemini["hooks"]["AfterTool"][0]["hooks"][0]["name"], "kelve");
    let gravity: Value =
        serde_json::from_str(&put_hooks(Agent::Antigravity, r#"{"theirs":{"Stop":[]}}"#).unwrap())
            .unwrap();
    assert_eq!(
        gravity["kelve"]["PreInvocation"][0]["command"],
        "kelve moment --agent antigravity --on PreInvocation"
    );
    assert_eq!(gravity["kelve"]["PostToolUse"][0]["matcher"], "*");
    assert!(gravity["theirs"].is_object(), "theirs stays");
    let augment: Value = serde_json::from_str(&put_hooks(Agent::Augment, "").unwrap()).unwrap();
    assert_eq!(
        augment["hooks"]["PostToolUse"][0]["hooks"][0]["command"],
        "kelve moment --agent augment --on PostToolUse"
    );
    // Copilot refuses a tool when a hook fails: kelve's never does.
    let copilot: Value = serde_json::from_str(&put_hooks(Agent::Copilot, "").unwrap()).unwrap();
    let pre = &copilot["hooks"]["preToolUse"][0];
    assert_eq!(
        pre["bash"],
        "kelve moment --agent copilot --on preToolUse || true"
    );
    assert_eq!(
        pre["powershell"],
        "kelve moment --agent copilot --on preToolUse; exit 0"
    );
    let kiro: Value = serde_json::from_str(&put_hooks(Agent::Kiro, "").unwrap()).unwrap();
    assert_eq!(kiro["version"], "v1");
    assert_eq!(kiro["hooks"][0]["trigger"], "SessionStart");
    let plugin = put_hooks(Agent::OpenCode, "").unwrap();
    assert!(plugin.contains(r#"spawn("kelve", ["moment", "--agent", "opencode""#));
    assert!(plugin.contains("e.system.push"));
    assert!(put_hooks(Agent::Codex, "{ not json").is_err());
}

#[test]
fn an_older_kelves_hook_is_kelves_and_brought_up_to_date() {
    // On fewer events, and before tools by a matcher.
    let older = r#"{"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"kelve moment --agent claude --on UserPromptSubmit"}]}],"PreToolUse":[{"matcher":"Read|Bash","hooks":[{"type":"command","command":"kelve moment --agent claude --on PreToolUse"}]}],"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}}"#;
    assert!(partly(Agent::Claude, older) && !installed(Agent::Claude, older));
    let now = put_hooks(Agent::Claude, older).unwrap();
    assert!(installed(Agent::Claude, &now));
    let v: Value = serde_json::from_str(&now).unwrap();
    assert_eq!(v["hooks"]["PreToolUse"].as_array().unwrap().len(), 1);
    assert!(now.contains("say done"));
    // A hook on an event kelve no longer runs on goes.
    let mut extra: Value = serde_json::from_str(&now).unwrap();
    extra["hooks"]["Notification"] = json!([{ "hooks": [{ "type": "command", "command": "kelve moment --agent claude --on Notification" }] }]);
    let extra = extra.to_string();
    assert!(!installed(Agent::Claude, &extra));
    assert!(
        !put_hooks(Agent::Claude, &extra)
            .unwrap()
            .contains("Notification")
    );
    // What the public kelve ran before the session log, and Augment's
    // script from before Augment ran commands.
    let before = r#"{ "hooks": { "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "kelve notes --waiting" }] }] } }"#;
    assert!(partly(Agent::Claude, before));
    assert_eq!(
        serde_json::from_str::<Value>(&take_hooks(Agent::Claude, before).unwrap().unwrap())
            .unwrap(),
        json!({})
    );
    let script = r#"{"hooks":{"PostToolUse":[{"hooks":[{"type":"command","command":"/home/sam/.augment/hooks/kelve-moment.sh PostToolUse"}]}]}}"#;
    assert!(partly(Agent::Augment, script) && !installed(Agent::Augment, script));
    assert!(
        !put_hooks(Agent::Augment, script)
            .unwrap()
            .contains("kelve-moment.sh")
    );
    // Kelve's own file, from an older kelve.
    let kiro = put_hooks(Agent::Kiro, "")
        .unwrap()
        .replace("PostCompact", "Elsewhen");
    assert!(!installed(Agent::Kiro, &kiro));
    assert!(!partly(
        Agent::Claude,
        r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}}"#
    ));
}

#[test]
fn kelves_mcp_server_goes_in_beside_theirs_and_comes_out_alone() {
    let kelve = "/opt/kelve/bin/kelve";
    for agent in Agent::ALL {
        let Mcp::Json { at, .. } = agent.adapter().mcp else {
            assert_eq!(put_mcp(agent, "", kelve).unwrap(), None);
            assert!(
                mcp_command(agent, McpCommand::Add, kelve)
                    .unwrap()
                    .contains(&kelve.to_string())
            );
            continue;
        };
        let mut theirs = json!({ "other": { "command": "x" } });
        for key in at.iter().rev() {
            theirs = json!({ *key: theirs });
        }
        theirs["theme"] = json!("dark");
        let theirs = theirs.to_string();
        let with = put_mcp(agent, &theirs, kelve).unwrap().unwrap();
        assert!(mcp_in(agent, &with), "{}", agent.name());
        assert!(with.contains(kelve), "{}", agent.name());
        assert_eq!(
            put_mcp(agent, &with, kelve).unwrap(),
            None,
            "{} once",
            agent.name()
        );
        // Moved: set again, where kelve is now.
        assert!(
            put_mcp(agent, &with, "/usr/local/bin/kelve")
                .unwrap()
                .is_some()
        );
        let gone = take_mcp(agent, &with).unwrap().unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&gone).unwrap(),
            serde_json::from_str::<Value>(&theirs).unwrap(),
            "{}",
            agent.name()
        );
        assert_eq!(take_mcp(agent, &gone).unwrap(), None);
        // Made where there was nothing, and gone with what held it.
        let alone = put_mcp(agent, "", kelve).unwrap().unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&take_mcp(agent, &alone).unwrap().unwrap()).unwrap(),
            json!({})
        );
        assert!(mcp_by_hand(agent, kelve).contains("\"kelve\""));
    }
    let copilot: Value =
        serde_json::from_str(&put_mcp(Agent::Copilot, "", kelve).unwrap().unwrap()).unwrap();
    assert_eq!(copilot["mcpServers"]["kelve"]["tools"], json!(["*"]));
    let opencode: Value =
        serde_json::from_str(&put_mcp(Agent::OpenCode, "", kelve).unwrap().unwrap()).unwrap();
    assert_eq!(
        opencode["mcp"]["servers"]["kelve"]["command"],
        json!([kelve, "mcp"])
    );
    let amp: Value =
        serde_json::from_str(&put_mcp(Agent::Amp, "", kelve).unwrap().unwrap()).unwrap();
    assert!(amp["amp.mcpServers"]["kelve"].is_object());
    // Settings with comments kelve can't keep are left as they are.
    assert!(put_mcp(Agent::Zed, "// mine\n{}", kelve).is_err());
    assert_eq!(
        mcp_command(Agent::Claude, McpCommand::Add, kelve)
            .unwrap()
            .join(" "),
        "claude mcp add --scope user kelve -- /opt/kelve/bin/kelve mcp"
    );
    assert_eq!(
        any_mcp(kelve),
        json!({ "mcpServers": { "kelve": { "command": kelve, "args": ["mcp"] } } }).to_string()
    );
}

#[test]
fn reasoning_summaries_are_merged_in_and_a_value_the_person_set_is_theirs() {
    let theirs = "{\n  \"model\": \"opus\",\n  \"hooks\": {}\n}\n";
    let Turned::On(on) = summaries_on(Agent::Claude, theirs).unwrap() else {
        panic!("set");
    };
    let v: Value = serde_json::from_str(&on).unwrap();
    assert_eq!(v["showThinkingSummaries"], true);
    assert_eq!(v["model"], "opus");
    assert_eq!(summaries_on(Agent::Claude, &on).unwrap(), Turned::Already);
    assert_eq!(
        summaries_on(Agent::Claude, r#"{"showThinkingSummaries": false}"#).unwrap(),
        Turned::Off
    );
    assert!(matches!(
        summaries_on(Agent::Claude, "").unwrap(),
        Turned::On(_)
    ));
    assert!(summaries_on(Agent::Claude, "{ not json").is_err());
    let off: Value = serde_json::from_str(&summaries_off(Agent::Claude, &on).unwrap()).unwrap();
    assert!(off.get("showThinkingSummaries").is_none());
    assert_eq!(off["model"], "opus");
    let kept = r#"{"showThinkingSummaries": false}"#;
    assert_eq!(summaries_off(Agent::Claude, kept).unwrap(), kept);
    // Only Claude Code has a setting kelve turns on.
    let with: Vec<&str> = Agent::ALL
        .into_iter()
        .filter(|a| a.adapter().summaries.is_some())
        .map(Agent::name)
        .collect();
    assert_eq!(with, ["claude"]);
}

#[test]
fn where_each_agent_keeps_its_sessions_is_declared() {
    let read: Vec<&str> = Agent::ALL
        .into_iter()
        .filter(|a| a.adapter().sessions.is_some())
        .map(Agent::name)
        .collect();
    assert_eq!(
        read,
        ["claude", "codex", "cursor", "copilot", "gemini", "qwen"]
    );
    assert_eq!(
        Agent::Copilot.adapter().sessions.unwrap().by_id,
        Some("session-state/{id}/events.jsonl")
    );
}

#[test]
fn how_well_kelve_works_with_each_agent_follows_what_it_offers() {
    for agent in Agent::ALL {
        let a = agent.adapter();
        // With no hook kelve uses, lines come only when it asks.
        assert_eq!(a.hooks.is_none(), a.works == Works::Asking, "{}", a.shown);
    }
    let best: Vec<Agent> = Agent::ALL
        .into_iter()
        .filter(|a| a.adapter().works == Works::Best)
        .collect();
    assert_eq!(best, [Agent::Claude], "the one it was tried with most");
    assert_eq!(
        Works::Partly.said("Cursor and Gemini CLI", true),
        "Cursor and Gemini CLI get your lines at some moments only."
    );
    assert_eq!(
        Works::Asking.said("Zed", false),
        "Zed gets your lines only when it asks kelve."
    );
}
