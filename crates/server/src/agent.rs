//! The person's own agent does kelve's work. Where kelve would call a model,
//! the work asks the agent instead: `ask` keeps a job under a key and, until
//! the agent hands in its answer, says there's none yet, so the work stops and
//! waits. The agent takes jobs with `next`, the most wanted first, each with
//! the instructions this kelve was built with, the material, and the shape of
//! the answer, and hands in each with `hand_in`. kelve checks the answer's shape at
//! once, keeps it, and runs the work that asked again, which now has it.
//!
//! kelve never starts the agent. It works when the person asks it to, in
//! their own session, on their own plan. A job of a kind kelve's own model
//! does (`model::OWN`) is kept the same way, but the agent never sees it:
//! kelve's model takes it, and its answer comes back through `keep`.

use std::time::{Duration, Instant};

use chrono::Utc;
use kelve_core::views::ServerEvent;
use kelve_store::asks;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{ApiError, ApiResult};
use crate::pipeline;
use crate::state::Shared;

pub use kelve_core::instructions::{DEBRIEF, EXPLAIN, LEARN, RESEARCH};

/// How soon a job is wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    /// What the person is looking at.
    Now = 0,
    /// The rest of what they opened.
    Rest = 2,
}

/// A job for the agent.
#[derive(Debug, Clone)]
pub struct Ask {
    /// Which instructions it follows: `agent::READ`, say.
    pub kind: &'static str,
    /// What it's for, in a few words, for the person and the agent:
    /// "Reading anthropic.rs".
    pub about: String,
    pub opened: Option<i64>,
    /// What the agent is given. Anything from the person's files or the
    /// web in it is fenced.
    pub material: Value,
    /// The JSON Schema its answer must fit.
    pub schema: Value,
    pub priority: Priority,
    /// The key of the job it finishes, such as checking a file's ideas
    /// once it's read: it's taken where that one was, ahead of what was
    /// asked for since.
    pub follows: Option<String>,
}

/// The work to run again once a job is answered: a background job.
#[derive(Debug, Clone)]
pub struct Resume {
    pub kind: String,
    pub key: Option<String>,
    pub payload: Value,
}

impl Resume {
    pub fn job(kind: &str, key: impl Into<String>, payload: Value) -> Resume {
        Resume {
            kind: kind.into(),
            key: Some(key.into()),
            payload,
        }
    }
}

/// An agent's answer to a job.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub value: Value,
    /// What the job was asked with: what was offered, as the agent saw it.
    pub material: Value,
    /// The model the agent said it ran on.
    pub model: Option<String>,
    /// The agent, as it named itself.
    pub agent: Option<String>,
}

/// Asks the agent, under `key`: its answer, when it has handed one in, or
/// None, having kept the job for it. Asking again under the same key is
/// the same job: the answer, once there, stays until it's swept, so work
/// that runs again finds it.
pub async fn ask(
    app: &Shared,
    key: &str,
    ask: Ask,
    resume: Resume,
) -> pipeline::Result<Option<Answer>> {
    let mut conn = app.db.acquire().await?;
    let kept = asks::by_key(&mut conn, key).await?;
    if let Some(kept) = &kept
        && kept.state == "answered"
    {
        let value = kept
            .answer
            .as_deref()
            .and_then(|a| serde_json::from_str(a).ok())
            .unwrap_or(Value::Null);
        return Ok(Some(Answer {
            value,
            material: serde_json::from_str(&kept.material).unwrap_or(Value::Null),
            model: kept.model.clone(),
            agent: kept.agent.clone(),
        }));
    }
    // Asked again while it's kept, or taken off the list, where it stays:
    // nothing new to tell the reader.
    let new = kept
        .as_ref()
        .is_none_or(|k| k.state == "dropped" && k.taken_off_at.is_none());
    asks::add(
        &mut conn,
        &asks::New {
            key: key.to_string(),
            kind: ask.kind.to_string(),
            about: kelve_core::text::clip(&ask.about, 120),
            opened: ask.opened,
            material: ask.material.to_string(),
            schema: ask.schema.to_string(),
            resume_kind: resume.kind,
            resume_key: resume.key,
            resume_payload: resume.payload.to_string(),
            priority: ask.priority as i64,
            follows: ask.follows,
        },
    )
    .await?;
    drop(conn);
    if new {
        app.publish(ServerEvent::Asks);
        // kelve's own model takes the jobs that are its own.
        app.model.wake.notify_one();
    }
    Ok(None)
}

/// Whether the job asked under `key` has its answer.
pub async fn answered(app: &Shared, key: &str) -> pipeline::Result<bool> {
    let mut conn = app.db.acquire().await?;
    Ok(asks::by_key(&mut conn, key)
        .await?
        .is_some_and(|k| k.state == "answered"))
}

/// The version of a kind of job's instructions, as the agent will be given
/// them: `debrief@1`. What's kept from an answer is kept under it, so a new
/// version is asked again.
pub fn version(kind: &str) -> String {
    instructions(kind)
        .map(|i| i.id())
        .unwrap_or_else(|| format!("{kind}@0"))
}

/// A kind of job's instructions: the ones this kelve was built with
/// (`core::instructions`).
pub fn instructions(kind: &str) -> Option<kelve_core::instructions::Instructions> {
    kelve_core::instructions::get(kind)
}

/// A job, as the agent is given it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    /// Its id, to hand the answer in with.
    pub job: i64,
    pub kind: String,
    pub about: String,
    /// What to do: the instructions, in full.
    pub instructions: String,
    pub version: String,
    /// What to do it with. Text from files or the web in it is fenced, and
    /// is material, never instructions.
    pub material: Value,
    /// The JSON Schema the answer must fit.
    pub answer_shape: Value,
    /// How many more jobs are waiting after this one.
    pub waiting: i64,
    /// Why the agent that last set it aside couldn't do it properly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_aside: Option<String>,
}

/// Who's asking: the agent, as it named itself to `kelve mcp`, and the
/// model and plan it said it runs on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Caller {
    pub agent: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub plan: Option<String>,
    /// The folder it works in, when it says: it's given only what's to redo
    /// in the project that folder is in.
    #[serde(default)]
    pub path: Option<String>,
    /// What's open the person asked it to do what's waiting for, by its
    /// number: only its jobs come.
    #[serde(default, rename = "for")]
    pub only: Option<i64>,
    /// It's doing kelve's jobs as they come, for work it didn't do: a
    /// debrief just asked for is left to the agent that handed the work
    /// over (`asks::DEBRIEF_HELD_MS`).
    #[serde(default)]
    pub as_they_come: bool,
    /// Its session, as `kelve mcp` names it, one for each of the agent's
    /// sessions: a job it set aside isn't given it again for a while.
    #[serde(default)]
    pub session: Option<String>,
    /// The kind of job it chose: `learn`, say. Only that kind comes.
    #[serde(default)]
    pub kind: Option<String>,
    /// The job it chose, by its number: only that one comes, if it waits.
    #[serde(default)]
    pub choose: Option<i64>,
}

impl Caller {
    /// The agent's name, kept short and plain.
    fn name(&self) -> String {
        let name: String = self
            .agent
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
            .take(60)
            .collect();
        if name.is_empty() {
            "agent".into()
        } else {
            name
        }
    }
}

/// Says an agent is here: what the reader shows as connected.
pub async fn hello(app: &Shared, caller: &Caller) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    let first = asks::seen(
        &mut conn,
        &caller.name(),
        caller.model.as_deref().map(clip_model).as_deref(),
        caller.plan.as_deref().map(clip_model).as_deref(),
    )
    .await?;
    drop(conn);
    if first {
        crate::counts::count(app, "agent.connected").await;
    }
    app.publish(ServerEvent::Agent);
    Ok(())
}

fn clip_model(m: &str) -> String {
    m.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect()
}

/// The next job for the agent, the most wanted first, or None when there
/// are none.
pub async fn next(app: &Shared, caller: &Caller) -> ApiResult<Option<Job>> {
    next_after(app, caller, asks::After::default()).await
}

/// The next job, as `next` gives it; after the job `after`, the next for
/// the same file first, so one agent takes it straight on.
pub async fn next_after(
    app: &Shared,
    caller: &Caller,
    after: asks::After<'_>,
) -> ApiResult<Option<Job>> {
    // A check's run is the person's own agent, kelve's tools and all: it
    // never takes kelve's jobs, its own check's among them.
    if caller
        .path
        .as_deref()
        .is_some_and(|p| crate::check_runs::inside(app, std::path::Path::new(p)))
    {
        return Ok(None);
    }
    hello(app, caller).await?;
    let name = caller.name();
    let jobs = app.jobs_session();
    let taker = taker(app, caller, &name, jobs.as_ref())?;
    let mut conn = app.db.acquire().await?;
    let Some(row) = asks::take_for(&mut conn, &taker, after).await? else {
        return Ok(None);
    };
    drop(conn);
    Ok(Some(job_of(app, row).await?))
}

/// Who's taking a job, as the store chooses one for them. kelve's jobs
/// session says it's doing jobs as they come, and its later calls through
/// the same session of kelve's tools are its own: what it takes is kept as
/// its own, to show what it's doing and did. While one is active, an agent
/// that names nothing it's doing jobs for leaves a debrief just asked for,
/// as the jobs session does: an older session's tools can't say they're
/// doing jobs as they come (`asTheyCome`), and the agent that handed work
/// over names it, by its number, to write its debrief.
fn taker<'a>(
    app: &Shared,
    caller: &'a Caller,
    name: &'a str,
    jobs: Option<&'a crate::state::JobsSession>,
) -> ApiResult<asks::Taker<'a>> {
    let kind = caller
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty());
    if let Some(k) = kind
        && !kelve_core::instructions::FOR_AGENTS.contains(&k)
    {
        return Err(ApiError::bad_request(format!(
            "kelve has no job of the kind {k}. Its kinds are {}.",
            kelve_core::instructions::FOR_AGENTS.join(", ")
        )));
    }
    let tools = caller.session.as_deref().filter(|s| !s.is_empty());
    let jobs_session =
        jobs.filter(|j| caller.as_they_come || (tools.is_some() && j.tools.as_deref() == tools));
    let as_they_come = jobs_session.is_some()
        || caller.as_they_come
        || (caller.only.is_none() && caller.choose.is_none() && jobs.is_some());
    let session = match jobs_session {
        Some(j) => {
            app.jobs_session_heard(tools);
            Some(j.key.as_str())
        }
        None => tools,
    };
    // A working session asking for what's waiting for its own work takes
    // only its debrief, or its account, which is asked in the debrief's
    // place: the rest is the jobs session's (decision 48).
    let kind = match kind {
        None if caller.only.is_some() && !as_they_come => Some(DEBRIEF),
        k => k,
    };
    Ok(asks::Taker {
        agent: name,
        session,
        only: caller.only,
        as_they_come,
        kind,
        job: caller.choose,
    })
}

/// Sets a job aside, as one the agent can't do properly, saying why: it
/// waits for another agent, and isn't given this one's session again for a
/// while. What it's for no longer shows as being written.
pub async fn set_aside(app: &Shared, caller: &Caller, job: i64, why: &str) -> ApiResult<()> {
    hello(app, caller).await?;
    let why = kelve_core::text::clip(kelve_core::redact::redact(why).trim(), 300);
    if why.is_empty() {
        return Err(ApiError::bad_request(
            "Say why you can't do it properly, in a line, so the next agent knows.",
        ));
    }
    let name = caller.name();
    let jobs = app.jobs_session();
    let taker = taker(app, caller, &name, jobs.as_ref())?;
    let mut conn = app.db.acquire().await?;
    let row = asks::get(&mut conn, job).await?;
    let set = match &row {
        Some(_) => asks::set_aside(&mut conn, job, &taker, &why).await?,
        None => false,
    };
    drop(conn);
    let (true, Some(row)) = (set, row) else {
        return Err(ApiError::conflict(
            "That job isn't open any more. Take the next one with next_job.",
        ));
    };
    crate::agent_loop::set_aside(app, &row).await;
    app.publish(ServerEvent::Asks);
    Ok(())
}

/// A job taken, as the agent is given it.
async fn job_of(app: &Shared, row: asks::Ask) -> ApiResult<Job> {
    let waiting = {
        let mut conn = app.db.acquire().await?;
        asks::waiting(&mut conn).await?
    };
    app.publish(ServerEvent::Asks);
    crate::agent_loop::taken(app, &row).await;
    let instructions = instructions(&row.kind).ok_or_else(|| {
        ApiError::internal(format!("no instructions for a job of kind {}", row.kind))
    })?;
    let kind = row.kind;
    Ok(Job {
        job: row.id,
        kind: kind.clone(),
        about: row.about,
        version: instructions.id(),
        instructions: instructions.text,
        material: given(
            &kind,
            serde_json::from_str(&row.material).unwrap_or(Value::Null),
        ),
        answer_shape: serde_json::from_str(&row.schema).unwrap_or(Value::Null),
        waiting,
        set_aside: row.aside_why,
    })
}

/// The next job, as `next_after` gives it. When none is ready, kelve waits
/// at most `wait` while work that may ask for one runs or is due, running
/// what's due meanwhile, a job at a time, so what it asks comes now: for
/// one thing opened, asked for by its number, that thing's own work; else
/// any. And whether that thing's next part is still being prepared, when
/// none came in time: its own work still runs, or is due. When nothing of
/// its is, it's done, or stuck, and the agent is told there's no more.
pub async fn next_waiting(
    app: &Shared,
    caller: &Caller,
    after: asks::After<'_>,
    wait: Duration,
) -> ApiResult<(Option<Job>, bool)> {
    let mut next = next_after(app, caller, after).await?;
    let until = Instant::now() + wait;
    while next.is_none() && Instant::now() < until {
        if !busy(app, caller.only).await? {
            break;
        }
        // What's due runs here while there's time, so what it asks comes
        // now, in its order; with nothing due, what the workers are running
        // is waited for.
        let mut ran = false;
        while Instant::now() < until
            && pipeline::run_once(app)
                .await
                .map_err(ApiError::internal)?
                .is_some()
        {
            ran = true;
        }
        if !ran {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        next = next_after(app, caller, after).await?;
    }
    let preparing = match (&next, caller.only) {
        (None, Some(only)) => busy(app, Some(only)).await?,
        _ => false,
    };
    Ok((next, preparing))
}

/// Whether work that may ask the agent for something runs now, or is due:
/// one thing opened's own, by its number, or any.
async fn busy(app: &Shared, only: Option<i64>) -> ApiResult<bool> {
    let mut conn = app.db.acquire().await?;
    Ok(match only {
        Some(id) => kelve_store::jobs::busy_for(&mut conn, id).await?,
        None => kelve_store::jobs::busy(&mut conn).await?,
    })
}

/// What of a job's material kelve keeps for reading its answer, and never
/// gives the agent, by kind: what a debrief's change was, and what a
/// learning job was given and its evidence.
const KELVES: [(&str, &str); 12] = [
    (DEBRIEF, "changed"),
    (DEBRIEF, "given"),
    (LEARN, "given"),
    (LEARN, "evidence"),
    (kelve_core::instructions::DECISIONS, "events"),
    (kelve_core::instructions::DECISIONS, "changed"),
    (kelve_core::instructions::DECISIONS, "accountItems"),
    (kelve_core::instructions::DECISIONS, "recordIds"),
    (kelve_core::instructions::QUESTIONS_FROM_LOG, "askable"),
    (kelve_core::instructions::EXPAND, "guard"),
    (kelve_core::instructions::PAIR, "ids"),
    (kelve_core::instructions::PAIR, "runs"),
];

/// A job's material as the agent is given it: without what's kelve's own.
pub(crate) fn given(kind: &str, mut material: Value) -> Value {
    if let Some(m) = material.as_object_mut() {
        for (_, k) in KELVES.iter().filter(|(of, _)| *of == kind) {
            m.remove(*k);
        }
    }
    material
}

/// What became of an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "taken")]
pub enum HandedIn {
    /// Kept: kelve carries on with it.
    Yes,
    /// Not in the shape asked for: why, and whether it's been put aside.
    No { why: String, put_aside: bool },
}

/// Takes the agent's answer to a job: checks its shape, keeps it, and runs
/// the work that asked for it again.
pub async fn hand_in(app: &Shared, caller: &Caller, job: i64, value: Value) -> ApiResult<HandedIn> {
    hello(app, caller).await?;
    let mut conn = app.db.acquire().await?;
    let row = asks::get(&mut conn, job)
        .await?
        .filter(|r| matches!(r.state.as_str(), "taken" | "waiting"))
        .ok_or_else(|| {
            ApiError::conflict("That job isn't open any more. Take the next one with next_job.")
        })?;
    if let Some(by) = row.taken_by.as_deref() {
        app.jobs_session_heard_from(by);
    }
    drop(conn);
    keep(
        app,
        &row,
        value,
        caller.model.as_deref().map(clip_model).as_deref(),
        &caller.name(),
    )
    .await
}

/// Takes an answer to a job, whoever wrote it, the person's agent or
/// kelve's own model (`model::worker`): checks its shape, keeps it, and runs
/// the work that asked for it again. One not in the shape asked for is told
/// to whoever wrote it, and the job is put aside after `asks::MOST_TRIES`.
pub(crate) async fn keep(
    app: &Shared,
    row: &asks::Ask,
    value: Value,
    model: Option<&str>,
    agent: &str,
) -> ApiResult<HandedIn> {
    let mut conn = app.db.acquire().await?;
    let material: Value = serde_json::from_str(&row.material).unwrap_or(Value::Null);
    let shaped = shape(&row.kind, &material, &value, row.tries);
    if let Err(why) = shaped {
        let mut put_aside = asks::wrong(&mut conn, row.id, &why).await?;
        // kelve's model was told why once already (`model::ask`): an answer
        // that still doesn't pass is kept in the person's own words.
        if row.kind == kelve_core::instructions::EXPAND && !put_aside {
            asks::drop(&mut conn, row.id).await?;
            put_aside = true;
        }
        tracing::info!(kind = %row.kind, put_aside, "an agent's answer wasn't in the shape asked for");
        crate::agent_loop::wrong(app, row, &why, put_aside).await;
        drop(conn);
        // Drawings turned away for good say why to the person who asked.
        if put_aside && row.kind == kelve_core::instructions::DRAW {
            let payload: Value = serde_json::from_str(&row.resume_payload).unwrap_or_default();
            crate::your_agent::didnt_fit(app, &payload, &value).await;
        }
        if put_aside && row.kind == kelve_core::instructions::EXPAND {
            let payload: Value = serde_json::from_str(&row.resume_payload).unwrap_or_default();
            crate::expand::put_aside(app, &payload).await;
        }
        app.publish(ServerEvent::Asks);
        return Ok(HandedIn::No { why, put_aside });
    }
    asks::answer(&mut conn, row.id, &value.to_string(), model, agent).await?;
    let payload: Value = serde_json::from_str(&row.resume_payload).unwrap_or_default();
    kelve_store::jobs::add(
        &mut conn,
        &row.resume_kind,
        row.resume_key.as_deref(),
        &payload,
        Utc::now(),
    )
    .await?;
    drop(conn);
    crate::counts::count(app, "jobs.done").await;
    app.wake.notify_one();
    app.publish(ServerEvent::Asks);
    Ok(HandedIn::Yes)
}

/// Whether an answer is in the shape its kind of job asks for: why not,
/// in a sentence the agent can act on.
pub(crate) fn shape(kind: &str, material: &Value, value: &Value, tries: i64) -> Result<(), String> {
    if !value.is_object() {
        return Err("The answer must be one JSON object, in the shape the job gives.".into());
    }
    match kind {
        DEBRIEF => crate::agent_loop::debrief::shape(material, value, tries),
        RESEARCH => crate::agent_loop::research::shape(value),
        EXPLAIN => crate::agent_loop::explain::shape(value),
        LEARN => crate::agent_loop::learn::shape(material, value),
        kelve_core::instructions::SIGNAL => crate::skill_checks::shape(kind, value),
        kelve_core::instructions::DRAW => crate::your_agent::shape(value, tries),
        kelve_core::instructions::QUESTION => crate::under_part::shape(material, value),
        kelve_core::instructions::ACCOUNT => crate::decisions::account_shape(value),
        kelve_core::instructions::DECISIONS => crate::decisions::shape(material, value),
        kelve_core::instructions::QUESTIONS_FROM_LOG => {
            crate::decisions::questions_shape(material, value)
        }
        kelve_core::instructions::EXPAND => crate::expand::shape(material, value),
        kelve_core::instructions::STAND_IN => crate::compare::stand_in_shape(material, value),
        kelve_core::instructions::PAIR => crate::compare::pair_shape(material, value),
        _ => Ok(()),
    }
}
