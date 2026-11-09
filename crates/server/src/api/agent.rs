//! What the person's own agent calls, through `kelve mcp` or the command line,
//! with this computer's secret: hand its work over to the person, take
//! kelve's jobs and hand in their answers, and see what's kept for it.
//!
//! The agent never reads what kelve keeps beyond a job's material: not their
//! skills' evidence, not the hosted service's key.

use axum::Json;
use axum::extract::State;
use kelve_core::views::Kept;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::reader::{open_at, show};
use crate::agent::{self, Caller, HandedIn, Job};
use crate::auth::Agent;
use crate::error::{ApiError, ApiResult};
use crate::reader;
use crate::state::Shared;

/// What the agent hands over: work, for its debrief. kelve opens nothing
/// else, no folder and no file (Nathan, 7 November).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// A change: what isn't committed, a branch against a base, or one
    /// commit.
    Change,
    /// A worktree: everything since it left its base, committed or not.
    Worktree,
    /// Anything else the agent names, a folder or a file: refused, with
    /// what to do instead.
    Other,
}

impl<'de> Deserialize<'de> for What {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<What, D::Error> {
        Ok(match String::deserialize(d)?.as_str() {
            "change" => What::Change,
            "worktree" => What::Worktree,
            _ => What::Other,
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenIn {
    pub what: What,
    /// Where, from the root: the folder the agent works in, when it says
    /// nothing else.
    pub path: Option<String>,
    /// The branch a change or a worktree is read against.
    pub base: Option<String>,
    /// One commit, for a change.
    pub commit: Option<String>,
    /// What it is, in a few words, as the agent would title it: shown at
    /// the top, in place of git's own title.
    #[serde(default)]
    pub title: String,
    /// The agent's own line about the work: what it is, or what changed
    /// and why.
    #[serde(default)]
    pub said: String,
    /// The person asked for a debrief of this work ("debrief this").
    #[serde(default)]
    pub debrief: bool,
    #[serde(flatten)]
    pub caller: Caller,
}

/// What handing work over came to, for the agent: its number, and whether
/// the person sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    /// Its number: what the agent gives next_job, as `for`, to take only its jobs.
    pub id: i64,
    pub title: String,
    pub shown: bool,
    /// Work handed over: whether a debrief is due, and, when it is, its
    /// number, for the agent to write it now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debrief: Option<crate::agent_loop::debrief::Handed>,
    /// Whether it's to wait for kelve's jobs as they come, in the
    /// background, as no other session is (`kelve wait`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wait: bool,
}

/// The longest title an agent may give the work.
const TITLE: usize = 80;
/// The longest line an agent may say about the work.
const SAID: usize = 200;

/// Shows the person work their agent hands over, and asks for its debrief
/// when one is due.
pub async fn open(
    State(app): State<Shared>,
    _agent: Agent,
    Json(asked): Json<OpenIn>,
) -> ApiResult<Json<Opened>> {
    agent::hello(&app, &asked.caller).await?;
    let path = asked.path.as_deref().map(str::trim).unwrap_or_default();
    let change = match asked.what {
        What::Change => match (&asked.commit, &asked.base) {
            (Some(c), _) if !c.trim().is_empty() => format!("commit {}", c.trim()),
            (_, Some(b)) if !b.trim().is_empty() => format!("against {}", b.trim()),
            _ => "uncommitted".to_string(),
        },
        What::Worktree => {
            let base = asked
                .base
                .as_deref()
                .map(str::trim)
                .filter(|b| !b.is_empty())
                .unwrap_or("main");
            format!("since {base}")
        }
        What::Other => {
            return Err(ApiError::bad_request(
                "kelve shows only work you hand over, for its debrief: open with what: worktree and the branch it'll merge into as base. It doesn't open folders or files.",
            ));
        }
    };
    if path.is_empty() {
        return Err(ApiError::bad_request(
            "Say where, from the root: the folder you're working in.",
        ));
    }
    // What the person committed since the last handover there is compared
    // with it first, so it's learned from before more is handed over.
    if let Err(e) = crate::agent_loop::after::look(&app, path, None, None).await {
        tracing::warn!(error = %e.message, "couldn't compare what was committed with a handover");
    }
    let id = open_at(&app, path, &change).await?;
    let plain = |text: &str, most: usize| -> String {
        text.chars()
            .filter(|c| !c.is_control())
            .take(most)
            .collect::<String>()
            .trim()
            .to_string()
    };
    let (title, said) = (plain(&asked.title, TITLE), plain(&asked.said, SAID));
    {
        let mut conn = app.db.acquire().await?;
        kelve_store::reader::opened_by(&mut conn, id, &asked.caller.agent, &title, &said).await?;
    }
    let open = reader::opened(&app, id).await?;
    // Work handed over is kept as it is now, to compare with what's
    // committed later.
    let mut debrief = None;
    match crate::handover::record(&app, &open, &asked.caller.agent, &title, &said).await {
        Ok(Some(handover)) => {
            match crate::agent_loop::debrief::on_handover(&app, &open, handover, asked.debrief)
                .await
            {
                Ok(handed) => debrief = Some(handed),
                Err(e) => {
                    tracing::warn!(error = %e.message, "couldn't ask for a debrief of what was handed over")
                }
            }
        }
        Ok(None) => {}
        Err(e) => {
            tracing::warn!(error = %e.message, "couldn't keep what the agent handed over")
        }
    }
    // Work goes to the browser only with a debrief to go through: to the tab
    // they have, as its debrief shows on home anyway, or with none, to a tab
    // of its own. Work with nothing to teach shows on home, where Debrief it
    // asks for one, and opens nothing.
    let worth = debrief.as_ref().is_some_and(|d| d.debrief.is_some());
    let shown = worth && (app.show_in_tab(id) || show(&app, id).await?);
    // The session it's in waits for kelve's jobs, while none does: in Claude
    // Code, where a background command that ends wakes the agent.
    let wait = app.settings().jobs_in_sessions
        && !app.waiter_here()
        && asked.caller.agent.to_ascii_lowercase().contains("claude");
    Ok(Json(Opened {
        id,
        title: open.row.title.clone(),
        shown,
        debrief,
        wait,
    }))
}

/// Where the agent opened kelve from, as the person said "Open kelve".
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstIn {
    /// The folder it works in.
    #[serde(default)]
    pub path: String,
}

/// What kelve has for the agent as the person opens kelve: on the first
/// time, an offer to make of a debrief of its earlier work (`earlier`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstOut {
    pub text: String,
}

pub async fn first(
    State(app): State<Shared>,
    _agent: Agent,
    Json(asked): Json<FirstIn>,
) -> ApiResult<Json<FirstOut>> {
    let text = crate::earlier::offer(&app, &asked.path).await?;
    Ok(Json(FirstOut { text }))
}

/// Says the agent is here: what settings show as connected.
pub async fn hello(
    State(app): State<Shared>,
    _agent: Agent,
    Json(caller): Json<Caller>,
) -> ApiResult<Json<Value>> {
    agent::hello(&app, &caller).await?;
    Ok(Json(serde_json::json!({ "connected": true })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NextIn {
    #[serde(flatten)]
    pub caller: Caller,
    /// The caller can say kelve is still preparing the next part
    /// (`Next::Preparing`). An older `kelve mcp`, which can't, is given
    /// none then, as before.
    #[serde(default)]
    pub says_preparing: bool,
}

/// The next job, or, for one thing opened, that kelve is still preparing
/// its next part: the agent asks again.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Next {
    Job(Box<Job>),
    Preparing { preparing: bool },
}

/// The next job for the agent, or none. Asked for one thing opened, by its
/// number, kelve waits a while for its next part, while it's prepared.
pub async fn next(
    State(app): State<Shared>,
    _agent: Agent,
    Json(asked): Json<NextIn>,
) -> ApiResult<Json<Option<Next>>> {
    let wait = match asked.caller.only {
        Some(_) => PREPARING,
        None => std::time::Duration::ZERO,
    };
    let (job, preparing) =
        agent::next_waiting(&app, &asked.caller, Default::default(), wait).await?;
    Ok(Json(match job {
        Some(job) => Some(Next::Job(Box::new(job))),
        None if preparing && asked.says_preparing => Some(Next::Preparing { preparing }),
        None => None,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerIn {
    pub job: i64,
    pub answer: Value,
    /// false when it's the last job the agent will take: no next one is
    /// taken for it, and it's told how many are left.
    #[serde(default = "more")]
    pub more: bool,
    #[serde(flatten)]
    pub caller: Caller,
}

fn more() -> bool {
    true
}

/// What became of an answer, and the next job, when it was taken.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Answered {
    #[serde(flatten)]
    pub handed_in: HandedIn,
    pub next: Option<Job>,
    /// How many jobs are left, when the agent said it took its last.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<i64>,
    /// No next job came in time, but kelve is still preparing the next part
    /// of what the agent asked for by its number: it asks again.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub preparing: bool,
}

/// The most kelve waits, as an answer comes in, for work running then to
/// ask for something more.
const LINGER: std::time::Duration = std::time::Duration::from_secs(5);

/// The most kelve waits for the next part of one thing opened, asked for by
/// its number, while its own work runs: a debrief's next job comes a little
/// after the answer before it. Inside the two minutes the command line waits for a reply
/// (`kelve mcp`), with `SPEND` before it.
const PREPARING: std::time::Duration = std::time::Duration::from_secs(45);

/// The most time kelve spends on what's due, as an answer comes in,
/// before it starts nothing more and replies: well inside the two minutes
/// the command line waits for it (`kelve mcp`), however much is due.
const SPEND: std::time::Duration = std::time::Duration::from_secs(15);

/// The agent hands in its answer to a job.
pub async fn answer(
    State(app): State<Shared>,
    _agent: Agent,
    Json(given): Json<AnswerIn>,
) -> ApiResult<Json<Answered>> {
    // The file the job was for: the next for the same comes first.
    let answered = {
        let mut conn = app.db.acquire().await?;
        kelve_store::asks::get(&mut conn, given.job).await?
    };
    let after = kelve_store::asks::After {
        resume_key: answered.as_ref().and_then(|a| a.resume_key.as_deref()),
    };
    let handed_in = agent::hand_in(&app, &given.caller, given.job, given.answer).await?;
    let (next, preparing) = match handed_in {
        HandedIn::Yes => {
            // The work the answer was for runs before the next job is
            // given, so what it asks next is in the list: its own job
            // first, ahead of whatever else is due, then what follows from
            // it. An agent waits for this reply and gives up after a
            // while, so past `SPEND` the rest is the workers'.
            let spent = std::time::Instant::now() + SPEND;
            if let Some(key) = answered.as_ref().and_then(|a| a.resume_key.as_deref()) {
                crate::pipeline::run_key(&app, key)
                    .await
                    .map_err(ApiError::internal)?;
            }
            for _ in 0..20 {
                if std::time::Instant::now() >= spent
                    || crate::pipeline::run_once(&app)
                        .await
                        .map_err(ApiError::internal)?
                        .is_none()
                {
                    break;
                }
            }
            if !given.more {
                let mut conn = app.db.acquire().await?;
                let left = kelve_store::asks::waiting(&mut conn).await?;
                return Ok(Json(Answered {
                    handed_in,
                    next: None,
                    left: Some(left),
                    preparing: false,
                }));
            }
            // Work running in the background as the answer came may ask
            // for something in a moment: wait for it, rather than telling the
            // agent there's nothing more, so it stops. A little, for any
            // job; for one thing's, asked for by its number, while that
            // thing's next part is prepared.
            let wait = match given.caller.only {
                Some(_) => PREPARING,
                None => LINGER,
            };
            agent::next_waiting(&app, &given.caller, after, wait).await?
        }
        HandedIn::No { .. } => (None, false),
    };
    Ok(Json(Answered {
        handed_in,
        next,
        left: None,
        preparing,
    }))
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProgressIn {
    pub job: i64,
    pub run: agent::Run,
    #[serde(flatten)]
    pub caller: Caller,
}

/// A run of a job started, or finished, as the agent says.
pub async fn progress(
    State(app): State<Shared>,
    _agent: Agent,
    Json(given): Json<ProgressIn>,
) -> ApiResult<Json<Value>> {
    agent::progress(&app, &given.caller, given.job, given.run).await?;
    Ok(Json(serde_json::json!({ "kept": true })))
}

/// What's kept for the agent, the most wanted first.
pub async fn kept(State(app): State<Shared>, _agent: Agent) -> ApiResult<Json<Vec<Kept>>> {
    let mut conn = app.db.acquire().await?;
    Ok(Json(
        kelve_store::asks::open(&mut conn)
            .await?
            .into_iter()
            .map(|a| Kept {
                id: a.id,
                kind: a.kind,
                about: a.about,
                taken: a.state == "taken",
            })
            .collect(),
    ))
}

/// Which `kelve wait` asks.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct WaiterIn {
    pub waiter: String,
}

/// How many jobs wait for an agent doing them as they come: what `kelve
/// wait` asks, till there's one.
pub async fn waiting(
    State(app): State<Shared>,
    _agent: Agent,
    axum::extract::Query(who): axum::extract::Query<WaiterIn>,
) -> ApiResult<Json<Value>> {
    // One session waits at a time: another is told it needn't.
    if !app.waiter_seen(&who.waiter) {
        return Ok(Json(serde_json::json!({ "waiting": 0, "another": true })));
    }
    let mut conn = app.db.acquire().await?;
    let waiting = kelve_store::asks::waiting_as_they_come(&mut conn).await?;
    Ok(Json(serde_json::json!({ "waiting": waiting })))
}

/// The command line put kelve's hook in the agent's settings, or took it
/// out: a page that's open says so at once.
pub async fn hook_changed(State(app): State<Shared>, _agent: Agent) -> Json<serde_json::Value> {
    // Setup may have linked the person's skills into an agent's folder too.
    crate::agent_loop::links::sync_setting(&app).await;
    app.publish(kelve_core::views::ServerEvent::Settings);
    Json(serde_json::json!({}))
}
