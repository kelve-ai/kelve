//! Setting kelve up, as the installer does once kelve is in place:
//! finding the person's coding agents, and connecting each to kelve with
//! their yes: kelve's hook in its settings, so kelve keeps a log of each
//! session and gives the agent their lines as it works, and kelve's MCP
//! server (`server::hooks`, `core::agents`). Then, where an agent has a
//! setting for it, summaries of its reasoning, asked for once. Run by
//! their agent, it does each, and says so. Run again, it changes nothing
//! that's in already. `kelve setup --undo` takes out everything setup put
//! in.

use std::io::{BufRead, IsTerminal, Write};

use anyhow::Context;
use kelve_core::agents::{Agent, Works};
use kelve_server::hooks::{self, Places};

use crate::client::Kelve;
use crate::style;

/// Where the person's agents keep their settings: the home folder as the
/// system has it, unless kelve was given another, and Claude Code's own
/// folder.
fn places() -> anyhow::Result<Places> {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let home = var("KELVE_AGENTS_HOME")
        .map(std::path::PathBuf::from)
        .or_else(std::env::home_dir)
        .context("kelve can't find your home folder, so it can't find your agents' settings.")?;
    let claude = var("KELVE_CLAUDE_DIR")
        .or_else(|| var("CLAUDE_CONFIG_DIR"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| home.join(".claude"));
    Ok(Places { home, claude })
}

/// Tells a running kelve its agents changed, so a page that's open says
/// so; nothing when kelve isn't running.
async fn hook_changed() {
    if let Ok(kelve) = Kelve::new(std::time::Duration::from_secs(2)) {
        let _ = kelve.send(kelve.post("/api/agent/hook")).await;
    }
}

/// Asks the person, in the terminal: the question, then its choices on a
/// line of their own, the one taken marked with kelve's square. ← and → move
/// it, return takes it, and a choice's first letter takes that one. Where the
/// terminal can't give keys one at a time, they type the choice instead.
fn ask(question: &str, choices: &[&str], default: usize) -> anyhow::Result<usize> {
    style::line(question);
    match pick(choices, default) {
        Ok(Some(i)) => Ok(i),
        Ok(None) => anyhow::bail!("Setup stopped. Run `kelve setup` to start it again."),
        Err(_) => {
            // In place of the choices, if they were drawn.
            crossterm::execute!(
                std::io::stderr(),
                crossterm::cursor::MoveToColumn(0),
                crossterm::terminal::Clear(crossterm::terminal::ClearType::CurrentLine)
            )
            .ok();
            typed(choices, default)
        }
    }
}

/// The choice taken with the keys, or none when the person stops setup with
/// Ctrl-C or Esc.
fn pick(choices: &[&str], default: usize) -> std::io::Result<Option<usize>> {
    use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    use crossterm::{cursor, queue, terminal};

    /// Puts the terminal back as it was, however this ends.
    struct Raw;
    impl Drop for Raw {
        fn drop(&mut self) {
            terminal::disable_raw_mode().ok();
            crossterm::execute!(std::io::stderr(), cursor::Show).ok();
        }
    }

    // The choices, the one at `at` marked; with the keys, while choosing.
    let row = |at: usize, keys: bool| {
        let shown: Vec<String> = choices
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if i == at {
                    format!("{} {}", style::mark(), style::bold(c))
                } else {
                    format!("  {}", style::soft(c))
                }
            })
            .collect();
        let keys = if keys {
            format!("    {}", style::soft("← → then return"))
        } else {
            String::new()
        };
        format!("  {}{keys}", shown.join("   "))
    };
    let draw = |text: String| -> std::io::Result<()> {
        let mut err = std::io::stderr();
        queue!(
            err,
            cursor::MoveToColumn(0),
            terminal::Clear(terminal::ClearType::CurrentLine)
        )?;
        err.flush()?;
        anstream::eprint!("{text}");
        std::io::stderr().flush()
    };

    terminal::enable_raw_mode()?;
    let _raw = Raw;
    crossterm::execute!(std::io::stderr(), cursor::Hide)?;
    let mut at = default;
    let taken = loop {
        draw(row(at, true))?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        match key.code {
            KeyCode::Left | KeyCode::Up | KeyCode::BackTab => {
                at = (at + choices.len() - 1) % choices.len();
            }
            KeyCode::Right | KeyCode::Down | KeyCode::Tab => at = (at + 1) % choices.len(),
            KeyCode::Enter => break Some(at),
            KeyCode::Esc => break None,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break None,
            KeyCode::Char(c) => {
                let c = c.to_lowercase().to_string();
                if let Some(i) = choices
                    .iter()
                    .position(|ch| ch.to_lowercase().starts_with(&c))
                {
                    at = i;
                    break Some(at);
                }
            }
            _ => {}
        }
    };
    draw(taken.map_or_else(String::new, |at| row(at, false)))?;
    anstream::eprint!("\r\n");
    Ok(taken)
}

/// The choice typed, or the default when they just press return.
fn typed(choices: &[&str], default: usize) -> anyhow::Result<usize> {
    let shown: Vec<String> = choices
        .iter()
        .enumerate()
        .map(|(i, c)| {
            if i == default {
                format!("[{c}]")
            } else {
                (*c).to_string()
            }
        })
        .collect();
    loop {
        anstream::print!(
            "  Type one, or return for the one in brackets: {} ",
            shown.join(" / ")
        );
        std::io::stdout().flush().ok();
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line)?;
        let said = line.trim().to_lowercase();
        if said.is_empty() {
            return Ok(default);
        }
        if let Some(i) = choices
            .iter()
            .position(|c| c.to_lowercase().starts_with(&said))
        {
            return Ok(i);
        }
    }
}

/// Names, as a sentence lists them: "Claude Code, Codex and Cursor".
fn named(agents: &[Agent]) -> String {
    let names: Vec<&str> = agents.iter().map(|a| a.shown()).collect();
    kelve_core::text::listed(&names, "and")
}

/// How well kelve works with the agents it connected, a sentence for each
/// way (`Works`), best first; and which agent it works best with, when
/// none of them is it, so no one expects more of theirs than it gives.
fn how_well(agents: &[Agent]) -> String {
    let mut ways: Vec<Works> = agents.iter().map(|a| a.adapter().works).collect();
    ways.sort();
    ways.dedup();
    let mut said: Vec<String> = ways
        .iter()
        .map(|w| {
            let these: Vec<Agent> = agents
                .iter()
                .copied()
                .filter(|a| a.adapter().works == *w)
                .collect();
            w.said(&named(&these), these.len() > 1)
        })
        .collect();
    if !ways.contains(&Works::Best) {
        let best: Vec<Agent> = Agent::ALL
            .iter()
            .copied()
            .filter(|a| a.adapter().works == Works::Best)
            .collect();
        said.push(Works::Best.said(&named(&best), best.len() > 1));
    }
    said.join(" ")
}

/// `kelve setup`: finds the person's agents and connects each to kelve,
/// asking once in a terminal, or, run by their agent, taking installing
/// kelve as their yes.
pub async fn setup(agent: Option<&str>) -> anyhow::Result<()> {
    let person = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let places = places()?;
    let me = std::env::current_exe().context("kelve can't tell where it's installed.")?;
    style::head("setup");
    let agents = match agent {
        Some(name) => vec![Agent::parse(name).with_context(|| {
            format!(
                "kelve doesn't know an agent called “{name}”. Say one of {}.",
                kelve_core::text::listed(&Agent::ALL.map(Agent::name), "or")
            )
        })?],
        None => hooks::found(&places),
    };
    let me_shown = me.display().to_string();
    if agents.is_empty() {
        style::line(&format!(
            "No coding agent kelve knows is installed here. Give yours kelve as an MCP server, {}, then run `kelve setup` again.",
            kelve_core::agents::any_mcp(&me_shown)
        ));
        return Ok(());
    }
    style::line(&format!("Found {}.", named(&agents)));
    // Run by their agent, or with the installer piped in, there's no one to
    // ask: asking to install kelve was the yes, and it says so, and exactly
    // what it did.
    let yes = if person {
        ask(
            "Connect kelve to them? Each gets one hook and kelve's MCP server in its own settings.",
            &["Yes", "No"],
            0,
        )? == 0
    } else {
        style::line(
            "No terminal to ask in, so kelve takes installing it as yes, and says what it did.",
        );
        true
    };
    let mut fresh = Vec::new();
    if yes {
        for agent in &agents {
            match hooks::connect(*agent, &places, &me) {
                Ok(said) => {
                    if !said.contains("connected already") {
                        fresh.push(*agent);
                    }
                    style::line(&format!("✓ {said}"));
                }
                Err(e) => style::line(&e),
            }
        }
        style::line(&how_well(&agents));
        style::line("`kelve setup --undo` takes it all out.");
    }

    // Summaries of the agents' reasoning, so kelve's lines can meet their
    // thinking: a change to their own settings, so asked of the person,
    // and left off when there's no one to ask.
    let summarised: Vec<Agent> = agents
        .iter()
        .copied()
        .filter(|a| a.adapter().summaries.is_some())
        .collect();
    let data = kelve_server::config::data_dir();
    if yes && person && !summarised.is_empty() {
        let ask_it = format!(
            "Have {} keep summaries of {} reasoning, so kelve can show why they did things? It changes one setting.",
            named(&summarised),
            if summarised.len() == 1 {
                "its"
            } else {
                "their"
            }
        );
        if ask(&ask_it, &["Yes", "No"], 0)? == 0 {
            for agent in summarised {
                match hooks::summaries_on(agent, &places, &data) {
                    Ok(said) => style::line(&format!("✓ {said}")),
                    Err(e) => style::line(&e),
                }
            }
        }
    }

    // Try it and kelve's checks run the person's agent: only with their
    // own yes, asked here, never taken from installing (it spends their
    // usage). Settings turns it off again.
    let runnable: Vec<Agent> = agents
        .iter()
        .copied()
        .filter(|a| a.headless().is_some() || a.runs_through().is_some())
        .collect();
    if yes && !runnable.is_empty() {
        if person {
            let let_it = ask(
                &format!("{} Let it?", kelve_core::tries::consent(&named(&runnable))),
                &["Yes", "No"],
                0,
            )? == 0;
            match start_agent(&data, let_it).await {
                Ok(()) if let_it => {
                    style::line("✓ Try it can run your agent. Settings turns it off.")
                }
                Ok(()) => style::line("Try it won't run your agent. Settings turns it on."),
                Err(e) => style::line(&format!(
                    "kelve couldn't keep that: {e}. Settings has it too."
                )),
            }
        } else {
            style::line(&format!(
                "Try it runs {} only with your yes: turn it on in Settings.",
                named(&runnable)
            ));
        }
    }

    hook_changed().await;
    style::line(&format!(
        "Any other agent with MCP: give it kelve as a server, {}.",
        kelve_core::agents::any_mcp(&me_shown)
    ));
    // kelve opens: on arriving, the first time.
    let opened = crate::open::opened(crate::open::Opens::Home)
        .await
        .unwrap_or(false);
    let shown = if opened {
        "It’s open in your browser"
    } else {
        "Run `kelve` to see it"
    };
    style::line(&format!("kelve is set up. {shown}."));
    if !fresh.is_empty() {
        style::line(&format!(
            "Start {} again, so they have kelve.",
            named(&fresh)
        ));
    }
    Ok(())
}

/// Keeps whether kelve may start the person's agent for checks and Try
/// it, in kelve's settings in its store, beside the rest of them.
async fn start_agent(data: &std::path::Path, on: bool) -> anyhow::Result<()> {
    let pool = kelve_store::open_for_agent(&kelve_server::config::store_path(data)).await?;
    let mut conn = pool.acquire().await?;
    let mut settings = kelve_store::settings::get(&mut conn).await?;
    if let Some(o) = settings.as_object_mut() {
        o.insert("startAgent".into(), on.into());
    }
    kelve_store::settings::put(&mut conn, &settings).await?;
    drop(conn);
    pool.close().await;
    Ok(())
}

/// `kelve setup --undo`: takes out everything setup put in, from every
/// agent kelve knows, leaving the rest as it was: its hook, its MCP server
/// and the reasoning summaries kelve turned on.
pub async fn undo() -> anyhow::Result<()> {
    let places = places()?;
    let data = kelve_server::config::data_dir();
    style::head("setup --undo");
    let mut did = false;
    for agent in Agent::ALL {
        for done in [
            hooks::disconnect(agent, &places),
            hooks::summaries_off(agent, &places, &data),
        ] {
            match done {
                Ok(Some(said)) => {
                    style::line(&format!("✓ {said}"));
                    did = true;
                }
                Ok(None) => {}
                Err(e) => style::line(&e),
            }
        }
    }
    if did {
        hook_changed().await;
    } else {
        style::line("kelve wasn't in any agent's settings.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_says_how_well_kelve_works_with_the_agents_it_connected() {
        assert_eq!(
            how_well(&[Agent::Cursor, Agent::Claude]),
            "kelve works best with Claude Code. Cursor gets your lines at some moments only."
        );
        // Without the one it works best with, it says which that is.
        assert_eq!(
            how_well(&[Agent::Windsurf, Agent::Codex, Agent::Kiro]),
            "Codex and Kiro get your lines at most moments. Windsurf gets your lines only when it asks kelve. kelve works best with Claude Code."
        );
    }
}
