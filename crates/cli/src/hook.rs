//! `kelve hook`: a hook in the agent's settings that runs `kelve moment`, added
//! only with the person's yes.

use std::path::PathBuf;

use anyhow::{Context, bail};

use crate::client::Kelve;

/// The folder the agent works in.
pub fn here() -> String {
    std::env::current_dir()
        .map(|d| d.display().to_string())
        .unwrap_or_default()
}

/// The home folder, and Claude Code's own folder, which may be elsewhere.
pub(crate) fn homes() -> anyhow::Result<(PathBuf, PathBuf)> {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    // The home folder as the system has it: `HOME`, or on Windows the
    // user's profile.
    let home = var("KELVE_AGENTS_HOME")
        .map(PathBuf::from)
        .or_else(std::env::home_dir)
        .context("kelve can't find your home folder, so it can't find your agent's settings.")?;
    let claude = var("KELVE_CLAUDE_DIR")
        .or_else(|| var("CLAUDE_CONFIG_DIR"))
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".claude"));
    Ok((home, claude))
}

/// `kelve hook install|remove <agent>`: adds kelve's entries to the
/// agent's hooks, or takes them out, leaving the rest as it was
/// (`core::hook`).
pub async fn hook(install: bool, agent: &str) -> anyhow::Result<()> {
    let Some(agent) = kelve_core::hook::Agent::parse(agent) else {
        let names: Vec<&str> = kelve_core::hook::Agent::ALL
            .iter()
            .map(|a| a.name())
            .collect();
        bail!(
            "kelve has hooks for {}. Other agents read your skills as kelve's instructions ask.",
            names.join(", ")
        );
    };
    let (home, claude) = homes()?;
    let said =
        kelve_server::hooks::set(agent, install, &home, &claude).map_err(anyhow::Error::msg)?;
    anstream::println!("{said}");
    hook_changed().await;
    Ok(())
}

/// Tells a running kelve its hook changed, so a page that's open says so;
/// nothing when kelve isn't running.
pub(crate) async fn hook_changed() {
    if let Ok(kelve) = Kelve::new(std::time::Duration::from_secs(2)) {
        let _ = kelve.send(kelve.post("/api/agent/hook")).await;
    }
}
