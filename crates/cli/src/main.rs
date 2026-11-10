//! The `kelve` command: open kelve, and run it.

mod check;
mod client;
mod config;
mod hook;
mod jobs;
mod mcp;
mod moment;
mod open;
mod setup;
mod skills_setup;
mod status;
mod style;
mod update;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "kelve",
    version,
    about = "Make your coding agent better as you work, and prove it.",
    styles = style::HELP
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

// Each command's help starts with a line short enough for any terminal;
// what follows shows in its own `--help`, kept as written, so it fits too.
#[derive(Debug, Subcommand)]
enum Command {
    /// Run kelve in this terminal, and open it in your browser
    ///
    /// `kelve open` starts kelve by itself, in the background; this runs it
    /// here instead, showing what it does. kelve reads its settings from
    /// the environment: see docs/self-hosting.md.
    #[command(verbatim_doc_comment)]
    Serve {
        /// Started by `kelve open`, in the background.
        #[arg(long, hide = true)]
        background: bool,
    },
    /// Open kelve in your browser
    ///
    /// kelve opens in your browser, starting first if it isn't running,
    /// with a new link that signs you in, once.
    #[command(verbatim_doc_comment)]
    Open {
        /// What kelve opened before it showed only work handed over: refused.
        #[arg(hide = true)]
        path: Option<std::path::PathBuf>,
    },
    /// What opened a change before kelve showed only work handed over: refused.
    #[command(hide = true)]
    Diff {
        #[arg(hide = true)]
        what: Option<String>,
    },
    /// kelve's tools for your coding agent, over MCP
    ///
    /// Your agent starts this itself. Add it once, for Claude Code:
    ///
    ///   claude mcp add --scope user kelve -- kelve mcp
    ///
    /// Then ask your agent: Open kelve.
    #[command(verbatim_doc_comment)]
    Mcp,
    /// Take kelve's next job, for an agent without MCP
    ///
    ///   kelve job                        the next job, as JSON
    ///   kelve job --for 12               the next job for the work handed over as 12
    ///   kelve job --kind learn           the next job of one kind
    ///   kelve job --job 7                job 7, if it's waiting
    ///   kelve job done 7 < answer.json   hand in job 7's answer
    ///   kelve job aside 7 "why"          set job 7 aside, saying why
    #[command(verbatim_doc_comment)]
    Job {
        #[command(subcommand)]
        done: Option<JobCommand>,
        /// The agent, as it names itself.
        #[arg(long, default_value = "agent", global = true)]
        agent: String,
        /// The model the agent runs on.
        #[arg(long, global = true)]
        model: Option<String>,
        /// Only the jobs for one piece of work handed over, by its number.
        #[arg(long = "for", global = true)]
        only: Option<i64>,
        /// Only jobs of one kind: debrief, learn, research, explain, compare,
        /// signal, judge or draw.
        #[arg(long)]
        kind: Option<String>,
        /// One job, by its number.
        #[arg(long)]
        job: Option<i64>,
    },
    /// A check's runs: prepare them, then hand them in
    ///
    /// For kelve's jobs session, doing a check (a compare or judge job).
    /// kelve prepares each run in its own folder and prints its spec, one a
    /// line, as JSON; you start each headless with its command, write how
    /// its build and tests went to its guards file, then collect.
    ///
    ///   kelve check prepare 12 --agent claude
    ///   kelve check collect 12 --agent claude
    #[command(verbatim_doc_comment)]
    Check {
        #[command(subcommand)]
        what: CheckCommand,
    },
    /// What's kept for your agent to do
    Kept,
    /// Wait for kelve's jobs, in the session you leave doing them
    ///
    /// The session that runs it is kelve's jobs session. It ends when any
    /// are waiting, saying how many and how to do them, or within 8
    /// minutes with none, saying to run it again. Start a session of your
    /// agent with /kelve-jobs, or tell it:
    ///
    ///   Do kelve's jobs as they come.
    #[command(verbatim_doc_comment)]
    Wait {
        /// How long to wait for a job, in minutes.
        #[arg(long, default_value_t = jobs::MINUTES, value_parser = clap::value_parser!(u64).range(1..=1440))]
        minutes: u64,
        /// The agent, as it names itself: claude-code, say.
        #[arg(long, default_value = "agent")]
        agent: String,
        /// The model the agent runs on.
        #[arg(long)]
        model: Option<String>,
        /// The agent's session, if it has one to give.
        #[arg(long)]
        session: Option<String>,
    },
    /// What kelve has for your agent now: what its hook runs
    ///
    /// Reads the event your agent gives it, and prints your skills as they
    /// apply, or nothing.
    Moment {
        /// The agent whose hook this is: claude, codex, cursor, copilot,
        /// gemini, antigravity, kiro, droid, qwen, qoder or augment.
        #[arg(long)]
        agent: Option<String>,
        /// The event, as the agent names it.
        #[arg(long)]
        on: Option<String>,
        /// For a benchmark run: hand over the skills in this folder, one
        /// folder each with its SKILL.md, without kelve running or the
        /// network.
        #[arg(long, value_name = "SKILLS")]
        bench: Option<std::path::PathBuf>,
    },
    /// Set kelve up: connect your agent, and add its hook
    ///
    /// The installer runs this. It connects the agent running it, or the one
    /// installed, and adds kelve's hook so it gets your skills as it works.
    ///
    ///   kelve setup
    ///   kelve setup --agent codex
    ///   kelve setup --remove
    #[command(verbatim_doc_comment)]
    Setup {
        /// The agent to connect: claude, codex, cursor or gemini.
        #[arg(long)]
        agent: Option<String>,
        /// Take out what setup put in: kelve's hook, the links to your
        /// skills in each agent's skills folder, and Claude Code's
        /// permission to start kelve's check runs.
        #[arg(long)]
        remove: bool,
    },
    /// Give your agent your skills as it works
    ///
    /// Adds kelve's hook to your agent's settings, or takes it out, and
    /// leaves the rest of the file as it was. For claude, codex, cursor,
    /// copilot, gemini, antigravity, kiro, droid, qwen, qoder and augment:
    ///
    ///   kelve hook install claude
    ///   kelve hook remove codex
    #[command(verbatim_doc_comment)]
    Hook {
        #[command(subcommand)]
        what: HookCommand,
    },
    /// Update kelve to its newest version
    ///
    /// Downloads the newest release for this computer, checks it against
    /// the release's checksums, and puts it in place of this one. A kelve
    /// running on an older version restarts on the new one, once the work
    /// it's doing is done.
    #[command(verbatim_doc_comment)]
    Update,
    /// Whether kelve is running
    Status,
    /// Stop kelve
    Stop,
}

#[derive(Debug, Subcommand)]
enum HookCommand {
    /// Add kelve's hook to an agent's settings
    Install {
        /// The agent: claude, codex, cursor, copilot, gemini, antigravity, kiro, droid, qwen, qoder or augment.
        agent: String,
    },
    /// Take kelve's hook out of an agent's settings
    Remove {
        /// The agent, as for install.
        agent: String,
    },
}

#[derive(Debug, Subcommand)]
enum CheckCommand {
    /// Prepare a job's runs, and print their specs
    Prepare {
        /// The job's number.
        job: i64,
        /// Your agent, which runs them: claude, codex, gemini, qwen,
        /// copilot, droid, augment or cursor.
        #[arg(long)]
        agent: String,
    },
    /// Hand in a job's runs, as their folders stand
    Collect {
        /// The job's number.
        job: i64,
        /// Your agent, as for prepare.
        #[arg(long)]
        agent: String,
    },
}

#[derive(Debug, Subcommand)]
enum JobCommand {
    /// Hand in a job's answer, as JSON on standard input
    Done {
        /// The job's number.
        job: i64,
    },
    /// Set a job aside, as one you can't do properly, saying why
    Aside {
        /// The job's number.
        job: i64,
        /// Why, in a line, for the agent that takes it next.
        why: String,
    },
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    // Help, wrapped to the terminal like the rest, under kelve's mark.
    let brand = format!("{} {}", style::mark(), style::bold("kelve"));
    let matches = Cli::command()
        .term_width(style::width())
        .before_help(brand.clone())
        .mut_subcommands(|c| c.before_help(brand.clone()))
        .get_matches();
    let cli = match Cli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(e) => e.exit(),
    };
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "info,tower_http=warn,sqlx=warn".into());
    let logs = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr);
    // In a terminal, kelve's log takes its look; anywhere else, as it was.
    if style::styled() {
        logs.event_format(style::Log).init();
    } else {
        logs.init();
    }
    // What updating on Windows left behind, once it's no longer running.
    update::tidy();
    let outcome = match cli.command {
        Command::Serve { background } => open::serve(background).await,
        Command::Open { path: None } => open::open().await,
        Command::Open { path: Some(_) } | Command::Diff { .. } => open::only_handed_over(),
        Command::Mcp => mcp::serve().await,
        Command::Job {
            done: None,
            agent,
            model,
            only,
            kind,
            job,
        } => jobs::next(&agent, model.as_deref(), &jobs::Chosen { only, kind, job }).await,
        Command::Job {
            done: Some(JobCommand::Done { job }),
            agent,
            model,
            only,
            ..
        } => jobs::done(job, &agent, model.as_deref(), only).await,
        Command::Job {
            done: Some(JobCommand::Aside { job, why }),
            agent,
            model,
            ..
        } => jobs::aside(job, &why, &agent, model.as_deref()).await,
        Command::Check {
            what: CheckCommand::Prepare { job, agent },
        } => check::prepare(job, &agent).await,
        Command::Check {
            what: CheckCommand::Collect { job, agent },
        } => check::collect(job, &agent).await,
        Command::Kept => jobs::kept().await,
        Command::Wait {
            minutes,
            agent,
            model,
            session,
        } => {
            jobs::wait(
                minutes,
                &jobs::Waiter {
                    agent,
                    model,
                    session,
                },
            )
            .await
        }
        Command::Setup { remove: true, .. } => skills_setup::remove().await,
        Command::Setup { agent, .. } => setup::setup(agent.as_deref()).await,
        Command::Hook {
            what: HookCommand::Install { agent },
        } => hook::hook(true, &agent).await,
        Command::Hook {
            what: HookCommand::Remove { agent },
        } => hook::hook(false, &agent).await,
        Command::Moment { agent, on, bench } => {
            moment::run(agent.as_deref(), on.as_deref(), bench.as_deref()).await
        }
        Command::Update => update::update().await,
        Command::Status => status::status().await,
        Command::Stop => open::stop().await,
    };
    match outcome {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            // Each problem is a sentence that says what to do.
            style::problem(&format!("{e:#}"));
            std::process::ExitCode::FAILURE
        }
    }
}
