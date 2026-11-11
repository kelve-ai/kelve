//! What an older kelve put in for skills, taken out: its links in each
//! agent's own skills folder and `/kelve-jobs`, as `kelve setup` runs; and
//! `kelve setup --remove`, which takes out everything setup put in: kelve's
//! hook, from every agent that has it, the reasoning summaries it turned
//! on, and the yes to kelve starting the agent for comparisons
//! (`server::agent_loop::links`, `server::hooks`, `server::check_runner`).

use std::path::{Path, PathBuf};

use kelve_core::hook::Agent;
use kelve_server::agent_loop::links;

use crate::style;

/// Where the person's own skills are kept: `KELVE_SKILLS`, or
/// `~/.kelve/skills`, as kelve's server has them.
pub fn skills_dir(home: &Path) -> PathBuf {
    std::env::var("KELVE_SKILLS")
        .ok()
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::home_dir()
                .unwrap_or_else(|| home.to_path_buf())
                .join(".kelve")
                .join("skills")
        })
}

/// Takes out what an older kelve put in each agent for skills: kelve's
/// links in its skills folder, and the `/kelve-jobs` command, kelve's own
/// only. A line for each agent it changed.
pub fn take_out_older(home: &Path, claude: &Path) -> Vec<String> {
    let skills = skills_dir(home);
    let mut said = Vec::new();
    for agent in Agent::ALL {
        let links = match links::unlink(agent, home, claude, &skills) {
            Ok(line) => !line.is_empty(),
            Err(e) => {
                said.push(e);
                false
            }
        };
        let command = kelve_server::hooks::take_out_command(agent, home, claude);
        let what = match (links, command) {
            (true, true) => "kelve’s links to your skills and its /kelve-jobs command",
            (true, false) => "kelve’s links to your skills",
            (false, true) => "kelve’s /kelve-jobs command",
            (false, false) => continue,
        };
        said.push(format!(
            "Took {what} out of {}: kelve gives your rules through its hook now. Your skills themselves stay in {}.",
            agent.shown(),
            kelve_server::reader::shown(&skills)
        ));
    }
    said
}

/// `kelve setup --remove`: takes kelve's hook out of every agent's
/// settings, and anything an older kelve put in for skills, leaving the
/// rest as it was, and stops kelve starting their agent for comparisons.
pub async fn remove() -> anyhow::Result<()> {
    let (home, claude) = crate::hook::homes()?;
    style::head("setup --remove");
    let mut did = false;
    for line in take_out_older(&home, &claude) {
        style::line(&format!("✓ {line}"));
        did = true;
    }
    for agent in Agent::ALL {
        if kelve_server::hooks::installed(agent, &home, &claude) {
            match kelve_server::hooks::set(agent, false, &home, &claude) {
                Ok(said) => {
                    style::line(&format!("✓ {said}"));
                    did = true;
                }
                Err(e) => style::line(&e),
            }
        }
    }
    // kelve starting the agent for comparisons: off, so none runs.
    let data = kelve_server::config::data_dir();
    if kelve_server::check_runner::allowed(&data).is_some() {
        match kelve_server::check_runner::allow(&data, None) {
            Ok(()) => {
                style::line(
                    "✓ kelve no longer starts your agent for comparisons, so they don’t run.",
                );
                did = true;
            }
            Err(e) => style::line(&format!(
                "kelve couldn't stop starting your agent for comparisons: {e}. Turn it off in Settings, under Agents."
            )),
        }
    }
    // The rule an older kelve added for its check runs, in Claude Code's
    // settings.
    match kelve_server::hooks::take_out_runs_rule(&claude) {
        Ok(Some(said)) => {
            style::line(&format!("✓ {said}"));
            did = true;
        }
        Ok(None) => {}
        Err(e) => style::line(&e),
    }
    // Claude Code's reasoning summaries, when kelve set them: a value the
    // person had stays.
    match kelve_server::hooks::stop_asking_for_summaries(&claude, &data) {
        Ok(Some(said)) => {
            style::line(&format!("✓ {said}"));
            did = true;
        }
        Ok(None) => {}
        Err(e) => style::line(&e),
    }
    if did {
        crate::hook::hook_changed().await;
    } else {
        style::line(
            "kelve's hook wasn't in any agent's settings, and kelve wasn't starting your agent for comparisons.",
        );
    }
    style::line(
        "kelve is still connected to your agent as an MCP server: take that out in the agent, as `claude mcp remove kelve`, say.",
    );
    Ok(())
}
