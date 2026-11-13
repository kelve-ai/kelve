//! The hook's router: each moment in the person's agent's work, as `kelve
//! moment` passes it on (`core::hook`), and what kelve has for the agent
//! then. At every moment, the session log: what the hook saw, in order, and
//! where the agent's transcript is (`keep`). While the person's persona has
//! rules, those that apply, as the session starts, as they send a message,
//! before a tool and as each applies (`persona`); with none, nothing. For
//! an agent that can't be given text at the moment (Antigravity), what's
//! kept for it.

use std::path::{Path, PathBuf};

use axum::Json;
use axum::extract::State;
use kelve_core::session::{Ended, Kind};
use kelve_store::session_log::{self, NewEvent};
use serde::{Deserialize, Serialize};

use crate::auth::Agent;
use crate::error::ApiResult;
use crate::state::Shared;

/// A moment in the agent's work, as its hook saw it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MomentIn {
    /// `read`, `edit`, `ran`, `failed`, `prompt`, `next`, `compacted`,
    /// `start`, `before` or `logged`.
    pub what: String,
    pub session: String,
    /// The folder it works in.
    pub cwd: String,
    /// The file it read or edited, absolute.
    #[serde(default)]
    pub file: Option<String>,
    /// The command it ran, or the tool and what it was given, as a key for
    /// knowing when the same thing passes.
    #[serde(default)]
    pub command: Option<String>,
    /// The tool it used, or is about to, as the agent names it.
    #[serde(default)]
    pub tool: Option<String>,
    /// The agent, as its hook names it.
    #[serde(default)]
    pub agent: Option<String>,
    /// The agent can't be given text now: keep it until its next `next`.
    #[serde(default)]
    pub hold: bool,
    /// For `prompt`: what the person sent, when the agent's event says.
    #[serde(default)]
    pub prompt: Option<String>,
    /// What the session log keeps of the event (`core::hook::step`).
    #[serde(default)]
    pub step: Option<kelve_core::hook::Step>,
    /// Where the agent keeps its transcript, when its event said.
    #[serde(default)]
    pub transcript: Option<String>,
    /// The tool call's id, as the agent names it.
    #[serde(default)]
    pub call: Option<String>,
}

/// What kelve has for the agent at a moment: text to put before it, or
/// nothing.
#[derive(Debug, Clone, Default, Serialize)]
pub struct MomentOut {
    pub text: String,
}

/// A moment in the agent's work: what kelve keeps of it, and what it has
/// for the agent now.
pub async fn moment(
    State(app): State<Shared>,
    _agent: Agent,
    Json(mut m): Json<MomentIn>,
) -> ApiResult<Json<MomentOut>> {
    m.cwd = at_home(&m.cwd).display().to_string();
    let session = m.session.trim();
    if session.is_empty() {
        return Ok(Json(MomentOut::default()));
    }
    let agent = m.agent.as_deref().unwrap_or_default().trim();
    let hooked = kelve_core::agents::Agent::parse(agent);
    // The session log, in order; an event kelve only logs is nothing more.
    keep(&app, session, agent, &m).await;
    if m.what == "logged" {
        return Ok(Json(MomentOut::default()));
    }
    let text = match m.what.as_str() {
        // About to call its model: what was kept for it.
        "next" => {
            let mut conn = app.db.acquire().await?;
            kelve_store::moments::take_held(&mut conn, session)
                .await?
                .join("\n\n")
        }
        // The person's persona has rules: the hook gives them as they
        // apply; with none, nothing (`persona`).
        _ if crate::persona::is_on(&app).await? => {
            crate::persona::at_moment(&app, session, &m, hooked).await?
        }
        _ => String::new(),
    };
    if m.hold && !text.is_empty() {
        let mut conn = app.db.acquire().await?;
        kelve_store::moments::hold_for(&mut conn, session, &text).await?;
        return Ok(Json(MomentOut::default()));
    }
    Ok(Json(MomentOut { text }))
}

/// A folder as the hook gives it, with a `~` for the home folder put right.
fn at_home(path: &str) -> PathBuf {
    match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => std::env::home_dir().map_or_else(
            || PathBuf::from(path),
            |h| h.join(rest.trim_start_matches('/')),
        ),
        _ => PathBuf::from(path),
    }
}

/// Keeps what the session log keeps of a moment, and where its session's
/// transcript is. Secrets are stripped again before anything is kept. What
/// can't be kept is logged and let go: the hook's work goes on.
async fn keep(app: &Shared, session: &str, agent: &str, m: &MomentIn) {
    if let Err(e) = keep_or_fail(app, session, agent, m).await {
        tracing::warn!(error = %e.message, "couldn't keep a moment in the session log");
    }
}

async fn keep_or_fail(app: &Shared, session: &str, agent: &str, m: &MomentIn) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    if let Some(path) = m.transcript.as_deref().filter(|p| readable(p)) {
        session_log::keep_transcript(&mut conn, session, agent, path).await?;
    }
    let Some(step) = &m.step else {
        return Ok(());
    };
    if Kind::parse(&step.kind).is_none() {
        return Ok(());
    }
    let clean = |t: &Option<String>| t.as_deref().map(kelve_core::redact::redact);
    let (input, error, text) = (clean(&step.input), clean(&step.error), clean(&step.text));
    let ended = step
        .ended
        .as_deref()
        .and_then(Ended::parse)
        .map(Ended::name);
    session_log::log(
        &mut conn,
        session,
        agent,
        &NewEvent {
            kind: &step.kind,
            call: step.call.as_deref(),
            tool: step.tool.as_deref(),
            input: input.as_deref(),
            ended,
            size: step.size,
            error: error.as_deref(),
            text: text.as_deref(),
            cwd: Some(m.cwd.as_str()).filter(|c| !c.is_empty()),
            subagent: step.subagent.as_deref(),
        },
    )
    .await?;
    Ok(())
}

/// Whether a transcript's path is one kelve would read: absolute, a JSONL
/// file.
fn readable(path: &str) -> bool {
    let p = Path::new(path);
    p.is_absolute() && p.extension().is_some_and(|e| e == "jsonl")
}
