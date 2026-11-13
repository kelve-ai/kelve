//! `kelve-author`: for writing kelve's tasks and episodes, by agents and
//! people alike. Every command reads `content/` from disk, prints JSON when
//! stdout isn't a terminal (or with `--json`) and a plain reading otherwise,
//! and exits 0 when all is well, 1 when it found problems, and 2 when it was
//! used wrongly. It never ships: releases build `-p kelve` only.

mod check;
mod disk;
mod episode;
mod explain;
mod explore;
mod flags;
mod golden;
mod lint;
mod new;
mod play;
mod report;
mod run;
mod sandbox;
#[cfg(test)]
mod tests;
mod words;

use clap::{Parser, Subcommand};
use disk::Disk;
use report::{Findings, emit, json_wanted, misuse, text_of};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "kelve-author",
    about = "Write kelve's tasks and episodes: check them, run flows in them, explore what can be reached, and test people's own wording.",
    after_help = "Prints JSON when stdout isn't a terminal, or with --json. Exits 0 when all is well, 1 when it found problems, 2 when used wrongly.\n\nThe workflow for agents is in .claude/skills/write-a-task/SKILL.md; the format is in docs/tasks.md."
)]
struct Cli {
    /// The content/ folder (found from the working folder when not given).
    #[arg(long, global = true)]
    content: Option<PathBuf>,
    /// Print JSON, even in a terminal.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Every problem, with a code, where it is and how to fix it.
    #[command(
        after_help = "Examples:\n  kelve-author check\n  kelve-author check a-late-fee --json\n  kelve-author check a-late-fee --only errors\n\nExits 1 when there's an error (or, with --strict, a warning)."
    )]
    Check {
        /// Tasks or episodes to check, by id; all of them when none.
        ids: Vec<String>,
        /// Only errors, or only warnings.
        #[arg(long, value_parser = ["errors", "warnings"])]
        only: Option<String>,
        /// Fail on warnings too.
        #[arg(long)]
        strict: bool,
    },
    /// Every area, theme and task: made or coming, and how its check stands.
    #[command(after_help = "Examples:\n  kelve-author status\n  kelve-author status --json")]
    Status,
    /// Scaffold a task or an episode, already passing check.
    #[command(subcommand)]
    New(new::New),
    /// Run a flow in a task's world, as the sandbox runs it.
    #[command(
        after_help = "Examples:\n  kelve-author run a-late-fee                  # Standard's flow\n  kelve-author run a-late-fee my.flow --whatif away\n  printf 'read invoice.rs\\nsay: Done.' | kelve-author run a-late-fee -\n  kelve-author run a-late-fee my.flow --stop   # stop where the flow has no block, as the sandbox does"
    )]
    Run(run::Args),
    /// Can every ending, happening, rule, text and test be reached? A
    /// witness flow for each, and why the rest can't be.
    #[command(
        after_help = "Examples:\n  kelve-author explore a-late-fee\n  kelve-author explore a-late-fee --target ending:10\n  kelve-author explore a-late-fee --detail --json\n\nExits 1 when something can't be reached, or a planned flow doesn't run as planned."
    )]
    Explore(explore::Args),
    /// Check each rule's examples of people's own wording, like unit tests.
    #[command(
        after_help = "Examples:\n  kelve-author words a-late-fee\n  kelve-author words --json\n\nExits 1 when an example doesn't reach its rule, or a near miss does."
    )]
    Words(words::Args),
    /// Run the recorded golden runs again, and say what differs.
    #[command(
        after_help = "Examples:\n  kelve-author golden\n  kelve-author golden a-late-fee --update\n\nExits 1 when a run differs from what was recorded (without --update)."
    )]
    Golden(golden::Args),
    /// Episodes: every persona through every fork.
    #[command(subcommand)]
    Episode(episode::Cmd),
    /// A model plays a task through its verbs, as Standard (stand-in model only for now).
    #[command(
        after_help = "Examples:\n  kelve-author play a-late-fee --as standard\n  kelve-author play a-late-fee --as standard --times 5 --json\n\nOnly the stand-in model is wired up. Playing with a real model spends usage: it waits for Nathan's yes."
    )]
    Play(play::Args),
    /// The long story of a problem's code, with an example of the fix.
    #[command(
        after_help = "Examples:\n  kelve-author explain flag-never-set\n  kelve-author explain        # every code"
    )]
    Explain {
        /// A code, as check, explore or words gives it.
        code: Option<String>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json = json_wanted(cli.json);
    if let Command::Explain { code } = &cli.command {
        return explain::explain(json, code.as_deref());
    }
    let disk = match Disk::find(cli.content.as_deref()).and_then(Disk::read) {
        Ok(d) => d,
        Err(e) => {
            misuse(json, &e);
            return ExitCode::from(2);
        }
    };
    match cli.command {
        Command::Check { ids, only, strict } => run_check(&disk, json, &ids, only, strict),
        Command::Status => status(&disk, json),
        Command::New(n) => new::new(&disk, json, n),
        Command::Run(a) => run::run(&disk, json, a),
        Command::Explore(a) => explore::command(&disk, json, a),
        Command::Words(a) => words::command(&disk, json, a),
        Command::Golden(a) => golden::command(&disk, json, a),
        Command::Episode(c) => episode::command(&disk, json, c),
        Command::Play(a) => play::command(&disk, json, a),
        Command::Explain { .. } => ExitCode::SUCCESS,
    }
}

/// An id that isn't a task's or an episode's.
fn unknown(disk: &Disk, ids: &[String]) -> Option<String> {
    let content = disk.content().ok()?;
    ids.iter()
        .find(|id| content.task(id).is_none() && content.episode(id).is_none())
        .map(|id| {
            let mut known: Vec<&str> = content.tasks.iter().map(|t| t.id.as_str()).collect();
            known.extend(content.episodes.iter().map(|e| e.id.as_str()));
            format!(
                "There's no task or episode called {id}. Made ones: {}.",
                known.join(", ")
            )
        })
}

fn run_check(
    disk: &Disk,
    json: bool,
    ids: &[String],
    only: Option<String>,
    strict: bool,
) -> ExitCode {
    if let Some(e) = unknown(disk, ids) {
        misuse(json, &e);
        return ExitCode::from(2);
    }
    let mut f = Findings::split(check::check(disk, ids));
    let failed = !f.errors.is_empty() || (strict && !f.warnings.is_empty());
    match only.as_deref() {
        Some("errors") => f.warnings.clear(),
        Some("warnings") => f.errors.clear(),
        _ => {}
    }
    let value = serde_json::json!({
        "ok": !failed,
        "checked": if ids.is_empty() { vec!["everything".to_string()] } else { ids.to_vec() },
        "errors": f.errors,
        "warnings": f.warnings,
    });
    emit(json, &value, || {
        let mut out: Vec<String> = f.errors.iter().chain(&f.warnings).map(text_of).collect();
        out.push(format!(
            "{} errors, {} warnings{}",
            f.errors.len(),
            f.warnings.len(),
            if failed { "" } else { ": sound" }
        ));
        out.join("\n\n")
    });
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn status(disk: &Disk, json: bool) -> ExitCode {
    let content = match check::content(disk) {
        Ok(c) => c,
        Err(e) => {
            misuse(json, &e);
            return ExitCode::from(1);
        }
    };
    let all = check::check(disk, &[]);
    let mut areas = Vec::new();
    let mut text = Vec::new();
    for a in &content.areas {
        let mut themes = Vec::new();
        text.push(format!("{} ({})", a.title, a.id));
        for th in &a.themes {
            let mut tasks = Vec::new();
            text.push(format!("  {} ({})", th.title, th.id));
            for l in &th.tasks {
                let mine: Vec<&report::Finding> = all
                    .iter()
                    .filter(|f| f.file.contains(&format!("/{}/", l.id)))
                    .collect();
                let errors = mine
                    .iter()
                    .filter(|f| f.severity == report::Severity::Error)
                    .count();
                let warnings = mine.len() - errors;
                let state = if l.coming { "coming" } else { "made" };
                tasks.push(serde_json::json!({
                    "id": l.id, "title": l.title, "size": l.size, "state": state,
                    "errors": errors, "warnings": warnings,
                }));
                text.push(if l.coming {
                    format!("    {:<40} coming", l.id)
                } else {
                    format!(
                        "    {:<40} made, {errors} errors, {warnings} warnings",
                        l.id
                    )
                });
            }
            themes.push(serde_json::json!({ "id": th.id, "title": th.title, "tasks": tasks }));
        }
        areas.push(serde_json::json!({ "id": a.id, "title": a.title, "themes": themes }));
    }
    let episodes: Vec<serde_json::Value> = content
        .listed_episodes
        .iter()
        .map(|l| {
            let n = all
                .iter()
                .filter(|f| f.file.contains(&format!("/{}/", l.id)))
                .count();
            text.push(format!(
                "episode {:<32} {}",
                l.id,
                if l.coming { "coming".to_string() } else { format!("made, {n} findings") }
            ));
            serde_json::json!({ "id": l.id, "title": l.title, "state": if l.coming { "coming" } else { "made" }, "findings": n })
        })
        .collect();
    emit(
        json,
        &serde_json::json!({ "areas": areas, "episodes": episodes }),
        || text.join("\n"),
    );
    ExitCode::SUCCESS
}
