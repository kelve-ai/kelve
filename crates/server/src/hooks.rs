//! Putting kelve's hook into the person's agent's settings, and taking it out,
//! only with their yes (`core::hook`): the files, read and written here, for
//! settings and for `kelve hook`.

use std::path::{Path, PathBuf};

use kelve_core::hook::{Agent, install, installed as holds, partly, remove};

/// Where an agent's hooks go: Claude Code's in its own folder, which may be
/// elsewhere; the rest from the home folder.
pub fn file(agent: Agent, home: &Path, claude: &Path) -> PathBuf {
    match agent {
        Agent::Claude => claude.join("settings.json"),
        _ => home.join(agent.file()),
    }
}

/// Where an agent's `/kelve-jobs` goes, if it has one: Claude Code's in its
/// own folder, the rest from the home folder.
fn command_file(agent: Agent, home: &Path, claude: &Path) -> Option<(PathBuf, String)> {
    let (path, says) = agent.slash_command()?;
    let base = if agent == Agent::Claude { claude } else { home };
    Some((base.join(path), says))
}

/// Whether a command file is kelve's own, as kelve wrote it now or before:
/// one the person changed is theirs.
fn kelves_command(text: &str, says: &str) -> bool {
    text == says || text == kelve_core::hook::JOBS_COMMAND_BEFORE
}

/// Whether the agent's settings hold kelve's hook.
pub fn installed(agent: Agent, home: &Path, claude: &Path) -> bool {
    let text = std::fs::read_to_string(file(agent, home, claude)).unwrap_or_default();
    holds(agent, &text)
}

/// Brings kelve's hook up to date in each agent's settings that hold it:
/// the person said yes to it, and a newer kelve may run on more events.
/// Only kelve's own entries change; what it can't change is logged.
pub fn up_to_date(home: &Path, claude: &Path) {
    for agent in Agent::ALL {
        let path = file(agent, home, claude);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        if !partly(agent, &text) {
            continue;
        }
        if holds(agent, &text) {
            // Its command, when a kelve from before it had none, or said
            // it otherwise: never over one the person changed.
            if let Some((command, says)) = command_file(agent, home, claude) {
                let was = std::fs::read_to_string(&command).ok();
                if was
                    .as_deref()
                    .is_none_or(|w| w != says && kelves_command(w, &says))
                {
                    let made = command
                        .parent()
                        .map_or(Ok(()), std::fs::create_dir_all)
                        .and_then(|()| std::fs::write(&command, says));
                    if let Err(e) = made {
                        tracing::warn!(agent = agent.name(), error = %e, "couldn't add kelve's command");
                    }
                }
            }
            continue;
        }
        match set(agent, true, home, claude) {
            Ok(_) => tracing::info!(agent = agent.name(), "brought kelve's hook up to date"),
            Err(e) => {
                tracing::warn!(agent = agent.name(), error = %e, "couldn't bring kelve's hook up to date")
            }
        }
    }
}

/// Takes the rule kelve once added to Claude Code's settings for its check
/// runs out, leaving the rest as it was: kelve starts its runs itself now,
/// so it's no longer needed. What was done, in a sentence, when it was
/// there; or why it couldn't be.
pub fn take_out_runs_rule(claude: &Path) -> Result<Option<String>, String> {
    let path = claude.join("settings.json");
    let was = std::fs::read_to_string(&path).unwrap_or_default();
    if !kelve_core::hook::allows_runs(&was) {
        return Ok(None);
    }
    let now = kelve_core::hook::disallow_runs(&was)?;
    std::fs::write(&path, now).map_err(|e| {
        format!(
            "kelve couldn't change {}: {e}. Check you can write there, and try again.",
            shown(&path)
        )
    })?;
    Ok(Some(format!(
        "Took kelve's rule for its check runs out of {}: kelve starts them itself now.",
        shown(&path)
    )))
}

fn shown(path: &Path) -> String {
    crate::reader::shown(path)
}

/// Puts kelve's hook in, or takes it out, leaving the rest of the agent's
/// settings as they were: what was done, in a sentence or two, or why not.
pub fn set(agent: Agent, on: bool, home: &Path, claude: &Path) -> Result<String, String> {
    let path = file(agent, home, claude);
    let cant = |e: std::io::Error| {
        format!(
            "kelve couldn't change {}: {e}. Check you can write there, and try again.",
            shown(&path)
        )
    };
    let was = std::fs::read_to_string(&path).unwrap_or_default();
    let home_text = home.display().to_string();
    if on {
        let now = install(agent, &was, &home_text)?;
        if let Some((script, says)) = agent.script() {
            let script = home.join(script);
            if let Some(dir) = script.parent() {
                std::fs::create_dir_all(dir).map_err(cant)?;
            }
            std::fs::write(&script, says).map_err(cant)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
                    .map_err(cant)?;
            }
        }
        if now != was {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(cant)?;
            }
            std::fs::write(&path, now).map_err(cant)?;
        }
        if let Some((command, says)) = command_file(agent, home, claude) {
            if let Some(dir) = command.parent() {
                std::fs::create_dir_all(dir).map_err(cant)?;
            }
            std::fs::write(&command, says).map_err(cant)?;
        }
        let mut said = format!(
            "{} is given your skills as it works. The hook is in {}.",
            agent.shown(),
            shown(&path)
        );
        if let Some(then) = agent.then() {
            said.push(' ');
            said.push_str(then);
        }
        Ok(said)
    } else {
        match remove(agent, &was)? {
            Some(now) if now != was => std::fs::write(&path, now).map_err(cant)?,
            Some(_) => {}
            None if path.exists() => std::fs::remove_file(&path).map_err(cant)?,
            None => {}
        }
        if let Some((script, _)) = agent.script() {
            let _ = std::fs::remove_file(home.join(script));
        }
        // kelve's own command only: one the person changed is theirs.
        if let Some((command, says)) = command_file(agent, home, claude)
            && std::fs::read_to_string(&command).is_ok_and(|t| kelves_command(&t, &says))
        {
            let _ = std::fs::remove_file(command);
        }
        Ok(format!("kelve's hook is out of {}.", shown(&path)))
    }
}

/// The file in kelve's data folder that says kelve set reasoning
/// summaries on in Claude Code's settings, so `kelve setup --remove` takes
/// out only what kelve put in.
const SUMMARIES_FILE: &str = "reasoning-summaries.json";

/// Turns on Claude Code's reasoning summaries in its user settings, with
/// the person's yes, merging into what's there; keeps that kelve did, in
/// its data folder. What was done, in a sentence, or why it couldn't be.
pub fn ask_for_summaries(claude: &Path, data: &Path) -> Result<String, String> {
    use kelve_core::hook::Summaries;
    let path = claude.join("settings.json");
    let cant = |e: std::io::Error| {
        format!(
            "kelve couldn't change {}: {e}. Check you can write there, and try again.",
            shown(&path)
        )
    };
    let was = std::fs::read_to_string(&path).unwrap_or_default();
    match kelve_core::hook::ask_for_summaries(&was)? {
        Summaries::Set(now) => {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(cant)?;
            }
            std::fs::create_dir_all(data).map_err(cant)?;
            std::fs::write(data.join(SUMMARIES_FILE), "{\"claude\": true}\n").map_err(cant)?;
            std::fs::write(&path, now).map_err(cant)?;
            Ok(format!(
                "Claude Code keeps summaries of its reasoning: `showThinkingSummaries` in {}.",
                shown(&path)
            ))
        }
        Summaries::Theirs => Ok("Claude Code keeps summaries of its reasoning already.".into()),
        Summaries::TheirsOff => Ok(format!(
            "Your Claude Code settings turn summaries of its reasoning off, so kelve left them as they are, in {}.",
            shown(&path)
        )),
    }
}

/// Whether kelve set Claude Code's reasoning summaries on.
pub fn asked_for_summaries(data: &Path) -> bool {
    std::fs::read_to_string(data.join(SUMMARIES_FILE))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .is_some_and(|v| v["claude"] == true)
}

/// Takes the reasoning summaries kelve set out of Claude Code's settings,
/// and only those: a value the person had is left. What was done, in a
/// sentence, when there was anything to do; or why it couldn't be.
pub fn stop_asking_for_summaries(claude: &Path, data: &Path) -> Result<Option<String>, String> {
    if !asked_for_summaries(data) {
        return Ok(None);
    }
    let path = claude.join("settings.json");
    let cant = |e: std::io::Error| {
        format!(
            "kelve couldn't change {}: {e}. Check you can write there, and try again.",
            shown(&path)
        )
    };
    let was = std::fs::read_to_string(&path).unwrap_or_default();
    let now = kelve_core::hook::stop_asking_for_summaries(&was)?;
    if now != was {
        std::fs::write(&path, now).map_err(cant)?;
    }
    let _ = std::fs::remove_file(data.join(SUMMARIES_FILE));
    Ok(Some(format!(
        "Took `showThinkingSummaries` out of {}: Claude Code no longer keeps summaries of its reasoning for kelve.",
        shown(&path)
    )))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn an_older_hook_is_brought_up_to_date_and_no_one_elses_is_touched() {
        let home =
            std::env::temp_dir().join(format!("kelve-hooks-{}", uuid::Uuid::now_v7().simple()));
        let claude = home.join(".claude");
        std::fs::create_dir_all(&claude).unwrap();
        std::fs::create_dir_all(home.join(".codex")).unwrap();
        // Claude Code's, from an older kelve: on fewer events, and before a
        // command alone, as kelve no longer runs it.
        let older = r#"{"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"kelve moment --agent claude --on UserPromptSubmit"}]}],"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"kelve moment --agent claude --on PreToolUse"}]}],"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}}"#;
        std::fs::write(claude.join("settings.json"), older).unwrap();
        // Codex's, with no kelve hook: never asked for, so never added.
        let theirs = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}}"#;
        std::fs::write(home.join(".codex/hooks.json"), theirs).unwrap();
        up_to_date(&home, &claude);
        assert!(installed(Agent::Claude, &home, &claude));
        let now = std::fs::read_to_string(claude.join("settings.json")).unwrap();
        assert!(
            now.contains("--on PostToolUseFailure") && now.contains("say done"),
            "{now}"
        );
        // Before a tool, now on the tools kelve gives records before, once.
        let v: serde_json::Value = serde_json::from_str(&now).unwrap();
        let before = v["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(before.len(), 1, "{now}");
        assert_eq!(
            before[0]["matcher"],
            "Read|Edit|Write|MultiEdit|NotebookEdit|Bash"
        );
        assert_eq!(
            std::fs::read_to_string(home.join(".codex/hooks.json")).unwrap(),
            theirs
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_hook_from_before_compaction_events_gets_them_as_kelve_starts() {
        let home =
            std::env::temp_dir().join(format!("kelve-hooks-{}", uuid::Uuid::now_v7().simple()));
        let claude = home.join(".claude");
        // Each agent with an event after compacting, its hook as an older
        // kelve installed it, without it.
        let agents: Vec<Agent> = Agent::ALL
            .into_iter()
            .filter(|a| a.after_compacting().is_some())
            .collect();
        for agent in &agents {
            set(*agent, true, &home, &claude).unwrap();
            let path = file(*agent, &home, &claude);
            let (event, _) = agent.after_compacting().unwrap();
            let was = std::fs::read_to_string(&path).unwrap();
            let older = match serde_json::from_str::<serde_json::Value>(&was) {
                // Kiro's own file: written whole, with its other events.
                Ok(v) if v["hooks"].is_array() => {
                    was.replace(&format!("--on {event}"), "--on PostToolUse")
                }
                Ok(mut v) => {
                    let hooks = if v["hooks"].is_object() {
                        &mut v["hooks"]
                    } else {
                        &mut v
                    };
                    hooks.as_object_mut().unwrap().remove(event);
                    v.to_string()
                }
                Err(_) => panic!("{was}"),
            };
            std::fs::write(&path, &older).unwrap();
            assert!(!installed(*agent, &home, &claude), "{}", agent.name());
        }
        up_to_date(&home, &claude);
        for agent in &agents {
            assert!(installed(*agent, &home, &claude), "{}", agent.name());
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_hook_from_before_gets_kelve_jobs_and_one_the_person_changed_is_kept() {
        let home =
            std::env::temp_dir().join(format!("kelve-hooks-{}", uuid::Uuid::now_v7().simple()));
        let claude = home.join(".claude");
        set(Agent::Claude, true, &home, &claude).unwrap();
        let command = claude.join("commands/kelve-jobs.md");
        std::fs::remove_file(&command).unwrap();
        // As kelve starts, a current hook with no command gets it.
        up_to_date(&home, &claude);
        assert!(command.exists());
        // One an older kelve wrote is brought up to date.
        std::fs::write(&command, kelve_core::hook::JOBS_COMMAND_BEFORE).unwrap();
        up_to_date(&home, &claude);
        assert!(
            std::fs::read_to_string(&command)
                .unwrap()
                .contains("kelve's jobs session")
        );
        // One the person changed stays, even as the hook comes out.
        std::fs::write(&command, "Mine.\n").unwrap();
        up_to_date(&home, &claude);
        set(Agent::Claude, false, &home, &claude).unwrap();
        assert_eq!(std::fs::read_to_string(&command).unwrap(), "Mine.\n");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn each_agents_hook_goes_in_and_comes_out_leaving_theirs() {
        let home =
            std::env::temp_dir().join(format!("kelve-hooks-{}", uuid::Uuid::now_v7().simple()));
        let claude = home.join(".claude");
        std::fs::create_dir_all(home.join(".cursor")).unwrap();
        std::fs::write(
            home.join(".cursor/hooks.json"),
            r#"{"version":1,"hooks":{"stop":[{"command":"say done"}]}}"#,
        )
        .unwrap();
        for agent in Agent::ALL {
            set(agent, true, &home, &claude).unwrap();
            assert!(installed(agent, &home, &claude), "{}", agent.name());
            // `/kelve-jobs`, where the agent has commands, makes a session
            // kelve's jobs session.
            match command_file(agent, &home, &claude) {
                Some((command, _)) => {
                    let says = std::fs::read_to_string(&command).unwrap();
                    assert!(
                        says.contains("kelve's jobs session")
                            && says.contains("kelve wait --agent"),
                        "{}: {says}",
                        agent.name()
                    );
                    set(agent, false, &home, &claude).unwrap();
                    assert!(!command.exists(), "{}'s command goes", agent.name());
                }
                None => set(agent, false, &home, &claude).map(|_| ()).unwrap(),
            }
            assert!(!installed(agent, &home, &claude), "{}", agent.name());
        }
        let with: Vec<&str> = Agent::ALL
            .iter()
            .filter(|a| a.slash_command().is_some())
            .map(|a| a.name())
            .collect();
        assert_eq!(
            with,
            [
                "claude",
                "codex",
                "gemini",
                "antigravity",
                "droid",
                "qwen",
                "qoder",
                "augment"
            ]
        );
        assert_eq!(
            claude.join("commands/kelve-jobs.md"),
            command_file(Agent::Claude, &home, &claude).unwrap().0
        );
        assert_eq!(
            home.join(".codex/prompts/kelve-jobs.md"),
            command_file(Agent::Codex, &home, &claude).unwrap().0
        );
        assert!(
            !home.join(".copilot/hooks/kelve.json").exists(),
            "kelve's own file goes"
        );
        assert!(
            !claude.join("commands/kelve-jobs.md").exists(),
            "/kelve-jobs goes with the hook"
        );
        assert!(
            !home.join(".augment/hooks/kelve-moment.sh").exists(),
            "and its script"
        );
        let cursor = std::fs::read_to_string(home.join(".cursor/hooks.json")).unwrap();
        assert!(cursor.contains("say done") && !cursor.contains("kelve moment"));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn reasoning_summaries_go_in_with_a_yes_and_only_kelves_come_out() {
        let home =
            std::env::temp_dir().join(format!("kelve-summaries-{}", uuid::Uuid::now_v7().simple()));
        let (claude, data) = (home.join(".claude"), home.join("data"));
        let settings = claude.join("settings.json");
        std::fs::create_dir_all(&claude).unwrap();
        std::fs::write(&settings, "{\"model\": \"opus\"}").unwrap();
        // Set: merged in, and kept that kelve did.
        ask_for_summaries(&claude, &data).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
        assert_eq!(
            (v["showThinkingSummaries"].clone(), v["model"].clone()),
            (true.into(), "opus".into())
        );
        assert!(asked_for_summaries(&data));
        // Removed: only what kelve put in.
        assert!(stop_asking_for_summaries(&claude, &data).unwrap().is_some());
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
        assert!(v.get("showThinkingSummaries").is_none());
        assert_eq!(v["model"], "opus");
        assert!(!asked_for_summaries(&data));
        assert_eq!(stop_asking_for_summaries(&claude, &data).unwrap(), None);
        // Already set by the person: theirs, and stays when kelve's are
        // taken out.
        let theirs = "{\"showThinkingSummaries\": true}";
        std::fs::write(&settings, theirs).unwrap();
        let said = ask_for_summaries(&claude, &data).unwrap();
        assert!(said.contains("already"), "{said}");
        assert!(!asked_for_summaries(&data));
        assert_eq!(stop_asking_for_summaries(&claude, &data).unwrap(), None);
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), theirs);
        // Off by the person: left off.
        std::fs::write(&settings, "{\"showThinkingSummaries\": false}").unwrap();
        ask_for_summaries(&claude, &data).unwrap();
        assert_eq!(
            std::fs::read_to_string(&settings).unwrap(),
            "{\"showThinkingSummaries\": false}"
        );
        // No settings file yet: one is made.
        std::fs::remove_file(&settings).unwrap();
        ask_for_summaries(&claude, &data).unwrap();
        assert!(
            std::fs::read_to_string(&settings)
                .unwrap()
                .contains("showThinkingSummaries")
        );
        std::fs::remove_dir_all(&home).ok();
    }
}
