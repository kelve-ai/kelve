//! The `kelve` command: open kelve, and run it.

mod client;
mod config;
mod mcp;
mod moment;
mod open;
mod setup;
mod status;
mod style;
mod update;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "kelve",
    version,
    about = "Make your coding agent work the way you do.",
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
    /// the environment: see docs/developing.md.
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
    Open,
    /// kelve for your coding agent, over MCP
    ///
    /// Your agent starts this itself: `kelve setup` connects it.
    Mcp,
    /// What kelve has for your agent now: what its hook runs
    ///
    /// Reads the event your agent gives it, keeps it in the session's log,
    /// and prints your rules as they apply, or nothing.
    Moment {
        /// The agent whose hook this is: claude, codex, cursor, copilot,
        /// gemini, antigravity, kiro, droid, qwen, qoder, augment or
        /// opencode.
        #[arg(long)]
        agent: Option<String>,
        /// The event, as the agent names it.
        #[arg(long)]
        on: Option<String>,
    },
    /// Set kelve up: connect your agents to it
    ///
    /// The installer runs this. It finds the coding agents installed here,
    /// and, with your yes, adds kelve's hook and MCP server to each one's
    /// own settings, so kelve keeps a log of each session and gives your
    /// lines as it works.
    ///
    ///   kelve setup
    ///   kelve setup --agent codex
    ///   kelve setup --undo
    #[command(verbatim_doc_comment)]
    Setup {
        /// Connect only this agent: claude, codex, cursor, copilot, gemini,
        /// antigravity, kiro, droid, qwen, qoder, augment, opencode,
        /// windsurf, devin, cline, zed or amp.
        #[arg(long)]
        agent: Option<String>,
        /// Take out everything setup put in: kelve's hook and MCP server
        /// from every agent, and the reasoning summaries it turned on.
        #[arg(long)]
        undo: bool,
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
        Command::Open => open::open().await,
        Command::Mcp => mcp::serve().await,
        Command::Setup { undo: true, .. } => setup::undo().await,
        Command::Setup { agent, .. } => setup::setup(agent.as_deref()).await,
        Command::Moment { agent, on } => moment::run(agent.as_deref(), on.as_deref()).await,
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
