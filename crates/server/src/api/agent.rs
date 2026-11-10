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
    /// How many of kelve's jobs wait while no jobs session is doing them,
    /// for the agent to tell the person how to start one: once a day.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jobs_waiting: Option<i64>,
    /// What came of checks since the last hand-over, in a line, for the
    /// agent to pass on before the rest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub results: Option<String>,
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
                "kelve takes only work you hand over, for its debrief: hand_over with the branch it'll merge into as base. It doesn't open folders or files.",
            ));
        }
    };
    if path.is_empty() {
        return Err(ApiError::bad_request(
            "Say where, from the root: the folder you're working in.",
        ));
    }
    // A check's run is kelve's own, never work to hand over.
    if crate::check_runs::inside(&app, std::path::Path::new(path)) {
        return Err(ApiError::bad_request(
            "That's a check's run, in kelve's own folder: it isn't work to hand over. Hand in the check's job instead.",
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
    // Work goes to the browser only once kelve has a question about it: to
    // the tab they have, or with none, to a tab of its own. A debrief still
    // to be written opens nothing yet: its question opens the browser as it's
    // handed in (`question_of`). With nothing worth asking, kelve says
    // nothing, and the work is kept on home.
    let asks = match debrief.as_ref().filter(|d| !d.due).and_then(|d| d.debrief) {
        Some(d) => crate::teach::handed_over(&app, d)
            .await
            .is_ok_and(|p| p.question.is_some()),
        None => false,
    };
    let shown = asks && (app.show_in_tab(id) || show(&app, id).await?);
    // Only kelve's jobs session does kelve's jobs: with none, and some
    // waiting, the agent tells the person how to start one, once a day.
    let waiting = if app.jobs_session_here() {
        0
    } else {
        let mut conn = app.db.acquire().await?;
        kelve_store::asks::waiting_as_they_come(&mut conn).await?
    };
    let jobs_waiting =
        (waiting > 0 && app.tell_how_to_start_jobs(app.config.today())).then_some(waiting);
    let results = crate::results::tell(&app).await?;
    Ok(Json(Opened {
        id,
        title: open.row.title.clone(),
        shown,
        debrief,
        jobs_waiting,
        results,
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
    /// What was opened for the person's first question, when kelve started
    /// one: its jobs are taken with this as `for`.
    pub opened: Option<i64>,
}

pub async fn first(
    State(app): State<Shared>,
    _agent: Agent,
    Json(asked): Json<FirstIn>,
) -> ApiResult<Json<FirstOut>> {
    let (text, opened) = crate::earlier::offer(&app, &asked.path).await?;
    Ok(Json(FirstOut { text, opened }))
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
    /// A debrief taken: the link to its one question, for the agent to give
    /// the person, or none when there's nothing worth asking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    /// A debrief taken with a question, and no session doing kelve's jobs:
    /// the answer won't be checked until one is started.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_jobs_session: bool,
    /// The job taken was a debrief: with no question, kelve says nothing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub debrief: bool,
}

/// How many times, a quarter of a second apart, the hand-in waits for a
/// debrief just taken to be kept, before saying whether it has a question.
const QUESTION_TRIES: u32 = 40;

/// The link to a hand-over's question, when its debrief, just taken, has
/// one: as the agent gives it to the person. The question opens in their
/// browser now, and not before, so work with nothing worth asking opens
/// nothing.
async fn question_of(app: &Shared, kind: &str, key: &str) -> Option<String> {
    if kind != kelve_core::instructions::DEBRIEF {
        return None;
    }
    let debrief: i64 = key
        .strip_prefix("debrief:")?
        .split(':')
        .next()?
        .parse()
        .ok()?;
    // The debrief is kept by the pipeline's own job, which a worker may be
    // running as the answer comes: its question is there once that's done.
    let mut page = crate::teach::handed_over(app, debrief).await.ok()?;
    for _ in 0..QUESTION_TRIES {
        if !page.writing {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        page = crate::teach::handed_over(app, debrief).await.ok()?;
    }
    page.question.as_ref()?;
    if let Some(opened) = opened_of(app, debrief).await
        && !app.show_in_tab(opened)
        && let Err(e) = show(app, opened).await
    {
        tracing::warn!(error = %e.message, "couldn't show a hand-over's question");
    }
    Some(format!("{}/q/{debrief}", app.config.url))
}

/// What was handed over for a debrief, as kelve's links name it (`#/o/<id>`).
async fn opened_of(app: &Shared, debrief: i64) -> Option<i64> {
    let mut conn = app.db.acquire().await.ok()?;
    let handover = kelve_store::debriefs::get(&mut conn, debrief)
        .await
        .ok()??
        .handover?;
    kelve_store::handovers::get(&mut conn, handover)
        .await
        .ok()??
        .opened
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
    let mut question = None;
    let mut no_jobs_session = false;
    let mut debrief = false;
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
            // A debrief taken: its question, as the person will see it.
            if let Some(a) = &answered {
                debrief = a.kind == kelve_core::instructions::DEBRIEF;
                question = question_of(&app, &a.kind, &a.key).await;
                no_jobs_session = question.is_some() && !app.jobs_session_here();
            }
            if !given.more {
                let mut conn = app.db.acquire().await?;
                let left = kelve_store::asks::waiting(&mut conn).await?;
                return Ok(Json(Answered {
                    handed_in,
                    next: None,
                    left: Some(left),
                    preparing: false,
                    question,
                    no_jobs_session,
                    debrief,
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
        question,
        no_jobs_session,
        debrief,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AsideIn {
    pub job: i64,
    /// Why the agent can't do it properly, in a line.
    #[serde(default)]
    pub why: String,
    #[serde(flatten)]
    pub caller: Caller,
}

/// The agent sets a job aside, as one it can't do properly, saying why.
pub async fn aside(
    State(app): State<Shared>,
    _agent: Agent,
    Json(given): Json<AsideIn>,
) -> ApiResult<Json<Value>> {
    agent::set_aside(&app, &given.caller, given.job, &given.why).await?;
    Ok(Json(serde_json::json!({ "setAside": true })))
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

#[derive(Debug, Clone, Deserialize)]
pub struct PrepareIn {
    pub job: i64,
    /// The agent that will run them, by name: claude, codex, gemini and so on.
    #[serde(rename = "runAs")]
    pub run_as: String,
    /// `kelve check collect`, reading the runs as they are, not making them
    /// afresh.
    #[serde(default)]
    pub collect: bool,
    #[serde(flatten)]
    pub caller: Caller,
}

/// Prepares a check's runs, or a blind judge's, for the agent that holds
/// the job: each run's spec (`core::skills::runs`).
pub async fn prepare(
    State(app): State<Shared>,
    _agent: Agent,
    Json(given): Json<PrepareIn>,
) -> ApiResult<Json<Value>> {
    agent::hello(&app, &given.caller).await?;
    let specs = crate::skill_checks::prepare(&app, given.job, &given.run_as, given.collect).await?;
    Ok(Json(serde_json::json!({ "runs": specs })))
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

/// Which `kelve wait` asks: the agent, as it names itself, the model it
/// said, and its session, where it has one to give, or the folder it runs in.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct WaiterIn {
    pub agent: String,
    pub model: Option<String>,
    pub session: Option<String>,
    pub folder: String,
    /// What an older `kelve wait` gave in their place: its own process.
    pub waiter: String,
}

/// How many jobs wait for kelve's jobs session: what `kelve wait` asks,
/// till there's one. The session asking is kelve's jobs session, the newest
/// taking the place of any before it, which is told so when it asks again.
pub async fn waiting(
    State(app): State<Shared>,
    _agent: Agent,
    axum::extract::Query(who): axum::extract::Query<WaiterIn>,
) -> ApiResult<Json<Value>> {
    let plain = |t: &str, most: usize| -> String {
        t.chars()
            .filter(|c| !c.is_control())
            .take(most)
            .collect::<String>()
            .trim()
            .to_string()
    };
    let agent = plain(&who.agent, 60);
    let by = who
        .session
        .as_deref()
        .map(|s| plain(s, 120))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| plain(&who.folder, 500));
    // Who it is by its session, or folder, alone: the same session naming
    // its agent in one call and not in the next is still one session.
    let key = if by.is_empty() {
        plain(&who.waiter, 120)
    } else {
        by
    };
    let now = kelve_store::now();
    let session = crate::state::JobsSession {
        key,
        agent: if agent.is_empty() {
            "agent".into()
        } else {
            agent
        },
        model: who
            .model
            .as_deref()
            .map(|m| plain(m, 100))
            .filter(|m| !m.is_empty()),
        folder: plain(&who.folder, 500),
        since: now,
        seen_at: now,
        tools: None,
    };
    let was = app.jobs_session().map(|s| s.key);
    let key = session.key.clone();
    if !app.jobs_session_seen(session) {
        return Ok(Json(serde_json::json!({ "waiting": 0, "another": true })));
    }
    if was.as_deref() != Some(key.as_str()) {
        crate::counts::count(&app, "jobs.started").await;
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
