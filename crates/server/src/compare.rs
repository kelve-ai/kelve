//! Comparing (persona-loop-design.md, section 6): one past task redone by
//! the person's agent three ways, twice each, with nothing, with their
//! persona and with a stand-in's records; each run read as a decision log;
//! the decisions paired by what they're about; and the person's blind picks,
//! then the reveal (`core::compare`).
//!
//! 1. The task (`eligible`): a past task no record of the persona was
//!    taught from, done after the answers it tests where it can be, where at
//!    least one record applies by the stage's own choosing code, small
//!    enough to redo in minutes. When none qualifies kelve says so, and never
//!    falls back to a taught one.
//! 2. The stand-in (`stand_in@1`, kelve's own model): records of a persona
//!    of kind `placebo`, as many and as long as the person's, for the kinds
//!    of work the task involves, written without sight of theirs. Never
//!    shown as theirs and never given outside a comparison.
//! 3. The runs, through the check runs' machinery: the person's own agent,
//!    started headless in its own sandbox with their yes at setup, on a
//!    fresh copy of the task's starting commit each time, the same model,
//!    with no skill file in the copy, each given its set of records through
//!    kelve's hook from a file beside it (`check_runs::give_records`), never
//!    the live persona. Claude Code is asked for reasoning summaries for the
//!    run. Its last step builds the change and runs the tests. A run that
//!    didn't finish or build doesn't count, and is said plainly.
//! 4. Each run's decision log, as a hand-over's is made: its transcript read
//!    and reduced, `decisions@1` on kelve's own model, the same checks.
//! 5. Pairing (`pair@1`, kelve's own model), checked in code, then each pair
//!    of arms derived in code: the same, different, made by one side only,
//!    or varying between runs, never asked about.
//! 6. The blind picks: each pair of arms shows its runs as Run 1 and Run 2,
//!    in an order chosen at random and kept. Until the person has finished
//!    picking both ways, nothing says which is which, and tokens and turns
//!    are withheld: the persona's runs are the same in both, so revealing one
//!    would give the other away. A pick for the side without their persona
//!    is kept against the record that caused the difference (`against`).
//!
//! Nothing here leaves but a job's material, to the person's own model
//! provider, fenced and with secrets stripped.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use kelve_core::Timestamp;
use kelve_core::compare::{
    self as core, Against, Arm, Grouped, Item, Length, PairState, Picked, RunDecisions, Tally,
};
use kelve_core::decisions::{self as found, Facts, Found, Log};
use kelve_core::fence::fence;
use kelve_core::instructions::{DECISIONS, PAIR, STAND_IN};
use kelve_core::persona::{self, Moment, Record, State, When};
use kelve_core::skills::runs::{self, Recipe};
use kelve_core::trace::{Event, Kind, Numbered, Trace, reduce};
use kelve_core::views::{
    CompareCost, ComparePair, ComparePick, CompareReveal, CompareRevealPick, CompareRun,
    CompareShare, CompareSummary, CompareTask, CompareTasks, CompareView, ComparisonItem,
    ComparisonProgress, ComparisonState, LogDecision, LogLines, LogRequest, LogSeen, LogStage,
    LogStep, ServerEvent,
};
use kelve_store::checks::{self, PastTask};
use kelve_store::comparisons::{self as store, Comparison, NewPair};
use kelve_store::handovers::HandedFile;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::agent::{self, Ask, Priority, Resume};
use crate::agent_loop::debrief::{changed_of, fit_change};
use crate::check_runner::{self, Ready};
use crate::check_runs;
use crate::error::{ApiError, ApiResult};
use crate::pipeline::{self, Failed, Then};
use crate::state::Shared;
use crate::v2jobs;

// ---------------------------------------------------------------- what's said

/// Said when kelve may not start the person's agent: comparing starts it.
pub const NOT_STARTED: &str = "Comparisons don’t run until you let kelve start your agent for checks and comparisons. Turn it on in Settings, under Skill checks, or run `kelve setup` again.";
/// Said when kelve's own model can't read the runs.
pub const NO_MODEL: &str = "Comparing needs kelve’s own model to read each run. Give it a key in Settings, under kelve’s model, then compare again.";
/// Said when the persona has nothing to compare.
pub const NO_RECORDS: &str = "There’s nothing to compare yet: how you decide has no lines. Answer a question about your agent’s work first.";
/// Said when no past task qualifies.
pub const NONE_QUALIFIES: &str = "None of your past tasks can show how you decide yet. Each one was taught from, has none of your lines applying to it, or is too big to redo in minutes, and kelve never compares on work it learned from.";
/// Said when a comparison is going already.
const ONE_AT_A_TIME: &str =
    "A comparison is already going. Wait for it to finish, then start another.";
/// What the stand-in is, at its reveal.
const STAND_IN_IS: &str = "The stand-in is lines of the same number and length, written for the same kind of work without seeing yours.";

fn no_hook(recipe: &Recipe) -> String {
    format!(
        "Comparing gives {} how you decide through kelve’s hook, which isn’t in its settings. Run `kelve setup` to add it, then compare again.",
        recipe.agent.shown()
    )
}

/// The most past tasks looked through.
const LOOK: i64 = 80;
/// The biggest change a task may have kept and still be redone in minutes.
const MOST_FILES: u32 = 12;
const MOST_LINES: u32 = 600;

/// The key a comparison's runs go by in the runner, apart from checks'.
fn runner_key(id: i64) -> i64 {
    -id
}

fn job_key(id: i64) -> String {
    format!("{}:{id}", v2jobs::COMPARE)
}

fn resume_with(id: i64, run: Option<i64>) -> Resume {
    Resume::job(
        v2jobs::COMPARE,
        job_key(id),
        json!({ "comparison": id, "run": run }),
    )
}

fn timestamp(ms: i64) -> Timestamp {
    Timestamp(kelve_store::at(ms))
}

fn plural(n: u32, one: &str, many: &str) -> String {
    match n {
        1 => format!("one {one}"),
        n => format!("{n} {many}"),
    }
}

/// A random bit, from the system.
fn coin() -> bool {
    let mut b = [0u8; 1];
    if getrandom::fill(&mut b).is_err() {
        b[0] = uuid::Uuid::now_v7().as_bytes()[15];
    }
    b[0] & 1 == 1
}

/// A list shuffled at random.
fn shuffled<T>(mut items: Vec<T>) -> Vec<T> {
    for i in (1..items.len()).rev() {
        let mut b = [0u8; 4];
        if getrandom::fill(&mut b).is_err() {
            b.copy_from_slice(&uuid::Uuid::now_v7().as_bytes()[12..16]);
        }
        let j = usize::try_from(u32::from_le_bytes(b)).unwrap_or(0) % (i + 1);
        items.swap(i, j);
    }
    items
}

// ---------------------------------------------------------------- the persona

/// The person's work persona, and its records: every one, and the active
/// ones. None when there's no work persona yet.
async fn persona_of(app: &Shared) -> ApiResult<Option<(i64, Vec<Record>)>> {
    let mut conn = app.db.acquire().await?;
    let work = kelve_store::persona::personas(&mut conn)
        .await?
        .into_iter()
        .find(|p| p.kind == persona::Kind::Work.name());
    let Some(work) = work else {
        return Ok(None);
    };
    let records = kelve_store::persona::records(&mut conn, work.id).await?;
    Ok(Some((work.id, records)))
}

fn active(records: &[Record]) -> Vec<Record> {
    records
        .iter()
        .filter(|r| r.state == State::Active && !r.rule.trim().is_empty())
        .cloned()
        .collect()
}

// ---------------------------------------------------------------- choosing the task

/// A past task a comparison could redo, and why.
#[derive(Debug, Clone)]
pub struct Eligible {
    pub task: PastTask,
    /// The persona's records that apply to it, by id.
    pub records: Vec<i64>,
    /// Whether it was done after the answers it tests.
    pub later: bool,
    pub files: u32,
    pub lines: u32,
    /// The kinds of work its change involves, as people name them.
    pub kinds: Vec<String>,
    pub why: Vec<String>,
}

/// What the person kept of a task, read from its repository: each file's
/// path and how many lines it added and took out. None when it can't be
/// read.
async fn kept_change(task: &PastTask) -> Option<Vec<(String, u32, u32)>> {
    let kept = task.kept.clone()?;
    let (root, start) = (task.root.clone(), task.start.clone());
    tokio::task::spawn_blocking(move || {
        kelve_engine::git::between_commits(Path::new(&root), &start, &kept).ok()
    })
    .await
    .ok()
    .flatten()
    .filter(|c| !c.more)
    .map(|c| {
        c.files
            .into_iter()
            .map(|f| (f.path, f.added, f.removed))
            .collect()
    })
}

/// The records of `records` that apply to a task, by the stage's own
/// choosing code: at the person's message, its request; at a tool, each
/// file its change touched.
fn applying(task: &PastTask, files: &[String], records: &[Record]) -> Vec<i64> {
    let mut found: BTreeSet<i64> = BTreeSet::new();
    let asked = Moment {
        asked: Some(&task.request),
        ..Moment::new(When::Prompt, &task.root)
    };
    found.extend(persona::choose(&asked, records, &[]).iter().map(|r| r.id));
    for f in files {
        for tool in ["Read", "Edit"] {
            let at = Moment {
                file: Some(f),
                tool: Some(tool),
                ..Moment::new(When::Tool, &task.root)
            };
            found.extend(persona::choose(&at, records, &[]).iter().map(|r| r.id));
        }
    }
    found.into_iter().collect()
}

/// The past tasks a comparison could redo, the best first, each with why:
/// never one whose hand-over, session or kept work fed any record of the
/// persona; one where at least one of its active records applies; small
/// enough to redo in minutes; done after the answers it tests first, then
/// the one most records apply to, then the smallest. Empty when none
/// qualifies, or the persona has no records.
pub async fn eligible(app: &Shared) -> ApiResult<Vec<Eligible>> {
    let Some((_, all)) = persona_of(app).await? else {
        return Ok(Vec::new());
    };
    let live = active(&all);
    if live.is_empty() {
        return Ok(Vec::new());
    }
    if let Err(e) = crate::skill_checks::from_history(app).await {
        tracing::info!(error = %e.message, "couldn't read recent commits as past tasks");
    }
    let mut conn = app.db.acquire().await?;
    // What the persona was taught from: hand-overs, their sessions, and
    // the work kept from them.
    let taught: BTreeSet<i64> = all.iter().filter_map(|r| r.origin.handover).collect();
    let mut sessions: BTreeSet<String> = BTreeSet::new();
    for h in &taught {
        if let Some(h) = kelve_store::handovers::get(&mut conn, *h).await? {
            sessions.insert(h.session);
        }
    }
    let tasks = checks::tasks(&mut conn, LOOK).await?;
    let taught_work: BTreeSet<(String, Option<String>)> = tasks
        .iter()
        .filter(|t| t.handover.is_some_and(|h| taught.contains(&h)))
        .map(|t| (t.root.clone(), t.kept.clone()))
        .collect();
    let mut out = Vec::new();
    let mut seen: BTreeSet<(String, Option<String>)> = BTreeSet::new();
    for t in tasks {
        if !seen.insert((t.root.clone(), t.kept.clone()))
            || taught_work.contains(&(t.root.clone(), t.kept.clone()))
        {
            continue;
        }
        let mut handover = t.handover;
        if handover.is_none()
            && let Some(d) = t.debrief
        {
            handover = kelve_store::debriefs::get(&mut conn, d)
                .await?
                .and_then(|d| d.handover);
        }
        if let Some(h) = handover {
            if taught.contains(&h) {
                continue;
            }
            let session = kelve_store::handovers::get(&mut conn, h)
                .await?
                .map(|h| h.session);
            if session.is_some_and(|s| !s.is_empty() && sessions.contains(&s)) {
                continue;
            }
        }
        if check_runs::inside(app, Path::new(&t.root)) {
            continue;
        }
        let Some(change) = kept_change(&t).await else {
            continue;
        };
        let files = u32::try_from(change.len()).unwrap_or(u32::MAX);
        let lines: u32 = change.iter().map(|(_, a, r)| a + r).sum();
        if files == 0 || files > MOST_FILES || lines > MOST_LINES {
            continue;
        }
        let paths: Vec<String> = change.iter().map(|(p, _, _)| p.clone()).collect();
        let records = applying(&t, &paths, &live);
        if records.is_empty() {
            continue;
        }
        let taught_at = live
            .iter()
            .filter(|r| records.contains(&r.id))
            .map(|r| r.origin.at)
            .max()
            .unwrap_or(0);
        let later = t.at > taught_at;
        let mut kinds: Vec<String> = Vec::new();
        for p in &paths {
            if let Some(k) = kelve_core::skills::work::kind_of(p) {
                let label = k.label().to_string();
                if !kinds.contains(&label) {
                    kinds.push(label);
                }
            }
        }
        let n = u32::try_from(records.len()).unwrap_or(u32::MAX);
        let why = vec![
            "kelve never learned from it.".to_string(),
            if later {
                "You did it after you taught the lines it tests.".to_string()
            } else {
                "You did it before the lines it tests were taught, so it’s a weaker test."
                    .to_string()
            },
            match n {
                1 => "One of your lines applies to it.".to_string(),
                n => format!("{n} of your lines apply to it."),
            },
            format!(
                "Your change was {} and {}, so each run takes minutes.",
                plural(files, "file", "files"),
                plural(lines, "line", "lines")
            ),
        ];
        out.push(Eligible {
            task: t,
            records,
            later,
            files,
            lines,
            kinds,
            why,
        });
    }
    out.sort_by(|a, b| {
        b.later
            .cmp(&a.later)
            .then(b.records.len().cmp(&a.records.len()))
            .then(a.lines.cmp(&b.lines))
            .then(b.task.at.cmp(&a.task.at))
    });
    Ok(out)
}

/// Why a comparison can't start now, in a sentence that says what to do:
/// kelve may not start the person's agent, its sandbox doesn't run here,
/// kelve's hook isn't in it, or kelve's own model can't read the runs.
pub async fn blocked(app: &Shared) -> Option<String> {
    let recipe = match check_runner::agent(app) {
        None => return Some(NOT_STARTED.into()),
        Some(Err(why)) => return Some(why),
        Some(Ok(r)) => r,
    };
    let hooked = runs::pushes(&recipe, runs::Os::this())
        && crate::hooks::installed(
            recipe.agent,
            &app.config.agents_home,
            &app.config.claude_dir,
        );
    if !hooked {
        return Some(no_hook(&recipe));
    }
    if !crate::model::ready(app).await {
        return Some(NO_MODEL.into());
    }
    None
}

fn state_of(name: &str) -> ComparisonState {
    match name {
        "making" => ComparisonState::Making,
        "running" => ComparisonState::Running,
        "reading" => ComparisonState::Reading,
        "pairing" => ComparisonState::Pairing,
        "ready" => ComparisonState::Ready,
        "finished" => ComparisonState::Finished,
        _ => ComparisonState::Failed,
    }
}

async fn request_of(app: &Shared, c: &Comparison) -> ApiResult<String> {
    let mut conn = app.db.acquire().await?;
    Ok(checks::task(&mut conn, c.task)
        .await?
        .map(|t| t.request)
        .unwrap_or_default())
}

/// The tasks a comparison could redo, what starting one means, and the
/// comparisons there are: the reader's.
pub async fn tasks(app: &Shared) -> ApiResult<CompareTasks> {
    let records = persona_of(app)
        .await?
        .map(|(_, r)| active(&r))
        .unwrap_or_default();
    let list = eligible(app).await?;
    let none = if records.is_empty() {
        Some(NO_RECORDS.to_string())
    } else {
        list.is_empty().then(|| NONE_QUALIFIES.to_string())
    };
    let made = {
        let mut conn = app.db.acquire().await?;
        store::all(&mut conn).await?
    };
    let mut comparisons = Vec::new();
    for c in made {
        comparisons.push(ComparisonItem {
            id: c.id,
            request: request_of(app, &c).await?,
            made: timestamp(c.made),
            state: state_of(&c.state),
        });
    }
    Ok(CompareTasks {
        tasks: list
            .into_iter()
            .map(|e| CompareTask {
                task: e.task.id,
                request: e.task.request,
                at: timestamp(e.task.at),
                later: e.later,
                records: u32::try_from(e.records.len()).unwrap_or(u32::MAX),
                files: e.files,
                lines: e.lines,
                why: e.why,
            })
            .collect(),
        none,
        runs: u32::try_from(core::RUNS).unwrap_or(6),
        runs_said: core::runs_said(),
        blocked: blocked(app).await,
        comparisons,
    })
}

// ---------------------------------------------------------------- starting

/// Starts a comparison of a past task: only with the person's yes to kelve
/// starting their agent, kelve's hook in it and kelve's model ready, on a
/// task that qualifies, one at a time. Its runs are named and kept in an
/// order chosen at random, as is which run each pair of arms shows first.
pub async fn start(app: &Shared, task: i64) -> ApiResult<ComparisonProgress> {
    if let Some(why) = blocked(app).await {
        return Err(ApiError::conflict(why));
    }
    let Some(Ok(recipe)) = check_runner::agent(app) else {
        return Err(ApiError::conflict(NOT_STARTED));
    };
    {
        let mut conn = app.db.acquire().await?;
        if !store::going(&mut conn).await?.is_empty() {
            return Err(ApiError::conflict(ONE_AT_A_TIME));
        }
    }
    let Some((persona, all)) = persona_of(app).await? else {
        return Err(ApiError::conflict(NO_RECORDS));
    };
    let chosen = eligible(app)
        .await?
        .into_iter()
        .find(|e| e.task.id == task)
        .ok_or_else(|| {
            ApiError::bad_request(
                "That task can’t be compared: kelve learned from it, none of your lines applies to it, or it’s too big. Choose one of those listed.",
            )
        })?;
    // The records its runs with the persona are given, as they are now.
    let given: Vec<i64> = active(&all)
        .into_iter()
        .filter(|r| r.scope.in_scope(&chosen.task.root))
        .map(|r| r.id)
        .collect();
    let model = runs::model(&recipe, &app.settings().check_model).map(|(id, _)| id.to_string());
    let mut planned: Vec<(&str, i64, String)> = Vec::new();
    for arm in Arm::ALL {
        for repeat in 1..=core::RUNS_EACH {
            planned.push((
                arm.name(),
                i64::try_from(repeat).unwrap_or(1),
                check_runs::name(),
            ));
        }
    }
    let planned = shuffled(planned);
    let records = serde_json::to_string(&given).unwrap_or_else(|_| "[]".into());
    let id = {
        let mut conn = app.db.acquire().await?;
        store::make(
            &mut conn,
            &store::New {
                task,
                persona,
                records: &records,
                agent: recipe.agent.name(),
                model: model.as_deref(),
                nothing_first: coin(),
                stand_in_first: coin(),
                runs: &planned,
            },
        )
        .await?
    };
    tracing::info!(comparison = id, "a comparison started");
    pipeline::add(
        app,
        v2jobs::COMPARE,
        Some(&job_key(id)),
        json!({ "comparison": id }),
        chrono::Utc::now(),
    )
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;
    app.publish(ServerEvent::Comparisons);
    progress(app, id).await
}

/// Picks up the comparisons a restart left: their runs going are made to
/// start again, from a fresh copy, and each takes its next step.
pub async fn resume(app: &Shared) -> ApiResult<()> {
    let going = {
        let mut conn = app.db.acquire().await?;
        store::going(&mut conn).await?
    };
    for c in going {
        {
            let mut conn = app.db.acquire().await?;
            for r in store::runs(&mut conn, c.id).await? {
                if r.state == "running" {
                    store::run_state(&mut conn, r.id, "waiting").await?;
                }
            }
        }
        pipeline::add(
            app,
            v2jobs::COMPARE,
            Some(&job_key(c.id)),
            json!({ "comparison": c.id }),
            chrono::Utc::now(),
        )
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    }
    Ok(())
}

// ---------------------------------------------------------------- the job

fn fail(e: impl std::fmt::Display) -> Failed {
    Failed::Other(e.to_string())
}

/// Marks a comparison failed, saying why.
async fn failed_with(app: &Shared, id: i64, why: &str) -> pipeline::Result<()> {
    let mut conn = app.db.acquire().await?;
    store::set_state(&mut conn, id, "failed", Some(why)).await?;
    drop(conn);
    tracing::info!(comparison = id, "a comparison stopped");
    app.publish(ServerEvent::Comparisons);
    Ok(())
}

async fn set_state(app: &Shared, id: i64, state: &str) -> pipeline::Result<()> {
    let mut conn = app.db.acquire().await?;
    store::set_state(&mut conn, id, state, None).await?;
    drop(conn);
    app.publish(ServerEvent::Comparisons);
    Ok(())
}

/// The pipeline job: takes a comparison as far as it can go now. Each step
/// that asks kelve's model waits for its answer, which runs this again.
pub async fn job(app: &Shared, payload: &Value) -> pipeline::Result<Then> {
    let Some(id) = payload["comparison"].as_i64() else {
        return Ok(Then::Done);
    };
    for _ in 0..5 {
        let c = {
            let mut conn = app.db.acquire().await?;
            store::get(&mut conn, id).await?
        };
        let Some(c) = c else {
            return Ok(Then::Done);
        };
        let went_on = match c.state.as_str() {
            "making" => make_stand_in(app, &c).await?,
            "running" => {
                run(app, &c).await?;
                false
            }
            "reading" => read_logs(app, &c).await?,
            "pairing" => pair(app, &c).await?,
            _ => false,
        };
        if !went_on {
            break;
        }
    }
    Ok(Then::Done)
}

/// One of kelve's own jobs failed twice and was put aside: a run's log, so
/// that run doesn't count; or the stand-in or the pairing, so the
/// comparison stops, saying so.
pub(crate) async fn failed(app: &Shared, payload: &Value) {
    let Some(id) = payload["comparison"].as_i64() else {
        return;
    };
    let went = async {
        match payload["run"].as_i64() {
            Some(run) => {
                let mut conn = app.db.acquire().await?;
                store::run_failed(
                    &mut conn,
                    run,
                    "kelve’s model couldn’t read what this run decided, so it doesn’t count.",
                )
                .await?;
                drop(conn);
                pipeline::add(
                    app,
                    v2jobs::COMPARE,
                    Some(&job_key(id)),
                    json!({ "comparison": id }),
                    chrono::Utc::now(),
                )
                .await
            }
            None => {
                failed_with(
                    app,
                    id,
                    "kelve’s model couldn’t do its part of this comparison. Compare again.",
                )
                .await
            }
        }
    };
    if let Err(e) = went.await {
        tracing::warn!(error = %e, "couldn't keep that one of a comparison's jobs failed");
    }
}

// ---------------------------------------------------------------- the stand-in

/// What `stand_in@1` is given: how many records, how long each is, and the
/// kinds of work the task involves. Never the records themselves.
pub fn stand_in_material(records: &[Record], kinds: &[String]) -> Value {
    let lengths: Vec<Length> = records
        .iter()
        .map(|r| Length {
            rule: r.rule.trim().chars().count(),
            why: r.why.trim().chars().count(),
        })
        .collect();
    let work = if kinds.is_empty() {
        "Software work in one repository".to_string()
    } else {
        kinds.join(", ")
    };
    json!({
        "count": lengths.len(),
        "lengths": lengths,
        "work": fence("work", &work),
    })
}

/// Whether the stand-in's answer is in its shape, as many and as long as
/// it was asked.
pub(crate) fn stand_in_shape(material: &Value, value: &Value) -> Result<(), String> {
    let wanted: Vec<Length> =
        serde_json::from_value(material["lengths"].clone()).unwrap_or_default();
    core::read_stand_in(value, &wanted).map(|_| ())
}

/// The records a comparison's persona runs are given, as they were when it
/// started.
async fn persona_records(app: &Shared, c: &Comparison) -> ApiResult<Vec<Record>> {
    let ids: Vec<i64> = serde_json::from_str(&c.records).unwrap_or_default();
    let mut conn = app.db.acquire().await?;
    let mut out = Vec::new();
    for id in ids {
        if let Some((_, mut r)) = kelve_store::persona::one(&mut conn, id).await? {
            // As it was given: a record retired since still counts here.
            r.state = State::Active;
            out.push(r);
        }
    }
    Ok(out)
}

/// The stand-in's records.
async fn placebo_records(app: &Shared, c: &Comparison) -> ApiResult<Vec<Record>> {
    let Some(p) = c.placebo else {
        return Ok(Vec::new());
    };
    let mut conn = app.db.acquire().await?;
    Ok(kelve_store::persona::records(&mut conn, p).await?)
}

/// Asks kelve's model for the stand-in, or, once it's in, keeps it as a
/// persona of kind `placebo`, never on: whether the comparison went on.
async fn make_stand_in(app: &Shared, c: &Comparison) -> pipeline::Result<bool> {
    let mine = persona_records(app, c).await.map_err(|e| fail(e.message))?;
    let task = {
        let mut conn = app.db.acquire().await?;
        checks::task(&mut conn, c.task).await?
    };
    let Some(task) = task else {
        failed_with(app, c.id, "The task it compares is gone.").await?;
        return Ok(false);
    };
    if mine.is_empty() {
        failed_with(app, c.id, NO_RECORDS).await?;
        return Ok(false);
    }
    let paths: Vec<String> = kept_change(&task)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|(p, _, _)| p)
        .collect();
    let mut kinds: Vec<String> = Vec::new();
    for p in &paths {
        if let Some(k) = kelve_core::skills::work::kind_of(p) {
            let label = k.label().to_string();
            if !kinds.contains(&label) {
                kinds.push(label);
            }
        }
    }
    let answer = agent::ask(
        app,
        &format!("stand-in:{}", c.id),
        Ask {
            kind: STAND_IN,
            about: "Writing a stand-in to compare against".into(),
            opened: None,
            material: stand_in_material(&mine, &kinds),
            schema: core::stand_in_schema(mine.len()),
            priority: Priority::Now,
            follows: None,
        },
        resume_with(c.id, None),
    )
    .await?;
    let Some(answer) = answer else {
        return Ok(false);
    };
    let wanted: Vec<Length> =
        serde_json::from_value(answer.material["lengths"].clone()).unwrap_or_default();
    let written = match core::read_stand_in(&answer.value, &wanted) {
        Ok(w) => w,
        Err(why) => {
            tracing::warn!(error = %why, "a kept stand-in couldn't be read");
            failed_with(
                app,
                c.id,
                "kelve’s model couldn’t write the stand-in. Compare again.",
            )
            .await?;
            return Ok(false);
        }
    };
    let mut tx = app.db.begin().await?;
    let placebo =
        kelve_store::persona::make(&mut tx, "Stand-in", persona::Kind::Placebo, false).await?;
    for r in &written {
        let mut record = core::placebo_record(r);
        record.rule = kelve_core::redact::redact(&record.rule);
        record.why = kelve_core::redact::redact(&record.why);
        record.said = record.rule.clone();
        kelve_store::persona::keep(&mut tx, placebo, &record).await?;
    }
    store::set_placebo(&mut tx, c.id, placebo).await?;
    store::set_state(&mut tx, c.id, "running", None).await?;
    tx.commit().await?;
    app.publish(ServerEvent::Comparisons);
    Ok(true)
}

// ---------------------------------------------------------------- the runs

/// A run's change, file by file, as kelve keeps it to read: its hunks as a
/// hand-over keeps them.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct RunFile {
    path: String,
    status: String,
    added: i64,
    removed: i64,
    hunks: String,
}

impl RunFile {
    fn handed(&self) -> HandedFile {
        HandedFile {
            path: self.path.clone(),
            status: self.status.clone(),
            moved_from: None,
            skip: None,
            added: self.added,
            removed: self.removed,
            hunks: self.hunks.clone(),
            text: None,
        }
    }
}

/// Starts the comparison's runs in the background, unless they're going:
/// only with the person's yes, and with their agent signed in.
async fn run(app: &Shared, c: &Comparison) -> pipeline::Result<()> {
    if app.runner.going(runner_key(c.id)) {
        return Ok(());
    }
    let recipe = match check_runner::agent(app) {
        None => return failed_with(app, c.id, NOT_STARTED).await,
        Some(Err(why)) => return failed_with(app, c.id, &why).await,
        Some(Ok(r)) => r,
    };
    match check_runner::ready(app, &recipe, false).await {
        Ready::Yes => {}
        Ready::SignedOut => {
            return failed_with(app, c.id, &runs::sign_in_first(&recipe).said()).await;
        }
        Ready::Missing => {
            return failed_with(app, c.id, &runs::install_first(&recipe).said()).await;
        }
    }
    if !app.runner.take(runner_key(c.id), 0) {
        return Ok(());
    }
    let (app, id) = (app.clone(), c.id);
    tokio::spawn(async move {
        let _working = app.working();
        let went = run_all(&app, id, &recipe).await;
        let stopped = app.runner.stopped(runner_key(id));
        tidy(&app, id).await;
        match went {
            Ok(()) if !stopped => {
                if let Err(e) = after_runs(&app, id).await {
                    tracing::warn!(comparison = id, error = %e, "couldn't go on from a comparison's runs");
                }
            }
            Ok(()) => {}
            Err(e) => {
                tracing::warn!(comparison = id, error = %e, "a comparison's runs couldn't be done");
                if !stopped {
                    let _ =
                        failed_with(&app, id, "Its runs couldn’t be done. Compare again.").await;
                }
            }
        }
        app.runner.done(runner_key(id));
        crate::skill_checks::sweep(&app).await;
        app.publish(ServerEvent::Comparisons);
    });
    Ok(())
}

/// Takes away what's left of a comparison's runs: their folders.
async fn tidy(app: &Shared, id: i64) {
    let Ok(mut conn) = app.db.acquire().await else {
        return;
    };
    let rows = store::runs(&mut conn, id).await.unwrap_or_default();
    drop(conn);
    for r in rows {
        let place = check_runs::place(app, &r.run);
        if Path::new(&place.folder).exists() {
            check_runs::remove(&place);
        }
    }
}

/// Once the runs have ended: on to reading them, unless the persona's runs
/// or both of the others' all failed.
async fn after_runs(app: &Shared, id: i64) -> pipeline::Result<()> {
    let rows = {
        let mut conn = app.db.acquire().await?;
        store::runs(&mut conn, id).await?
    };
    if rows
        .iter()
        .any(|r| r.state != "done" && r.state != "failed")
    {
        // Some never ran: they go again with the job.
        return Ok(());
    }
    let done = |arm: Arm| {
        rows.iter()
            .filter(|r| r.arm == arm.name() && r.state == "done")
            .count()
    };
    if done(Arm::Persona) == 0 {
        return failed_with(
            app,
            id,
            "Neither run with how you decide counted, so there’s nothing to compare. Compare again.",
        )
        .await;
    }
    if done(Arm::None) == 0 && done(Arm::Placebo) == 0 {
        return failed_with(
            app,
            id,
            "None of the runs to compare against counted, so there’s nothing to compare. Compare again.",
        )
        .await;
    }
    set_state(app, id, "reading").await?;
    pipeline::add(
        app,
        v2jobs::COMPARE,
        Some(&job_key(id)),
        json!({ "comparison": id }),
        chrono::Utc::now(),
    )
    .await
}

/// Takes every skill file out of a run's copy, and the folder it was in
/// when that's left empty: a run never reads the person's skills.
fn without_skills(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let path = e.path();
        let Ok(kind) = e.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if e.file_name() != ".git" {
                without_skills(&path);
            }
        } else if e.file_name() == "SKILL.md" && std::fs::remove_file(&path).is_ok() {
            // Its folder goes too when nothing else is in it.
            let _ = std::fs::remove_dir(dir);
        }
    }
}

/// Asks Claude Code for summaries of its reasoning in a run, through the
/// run's own settings: absent, they're simply not there.
fn ask_for_summaries(place: &runs::Place) {
    let path = place.settings();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    if let Ok(kelve_core::hook::Summaries::Set(on)) = kelve_core::hook::ask_for_summaries(&text) {
        let _ = std::fs::write(&path, on);
    }
}

/// How many turns a run took, as its agent says in its last line where it
/// does (`num_turns`); else its tool calls and one more.
fn turns_of(transcript: &str, calls: usize) -> i64 {
    let said = transcript
        .lines()
        .rev()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .find_map(|v| {
            (v["type"] == "result")
                .then(|| v["num_turns"].as_i64())
                .flatten()
        });
    said.unwrap_or_else(|| i64::try_from(calls).unwrap_or(i64::MAX).saturating_add(1))
}

/// A run's trace: what its agent's transcript says, from the request on.
fn trace_of(agent: kelve_core::hook::Agent, transcript: &Path, request: &str) -> Trace {
    let mut events = kelve_engine::transcript::read(agent, transcript, 0);
    if events.first().is_none_or(|e| e.kind != Some(Kind::Prompt)) {
        events.insert(
            0,
            Event::said(Kind::Prompt, None, &kelve_core::redact::redact(request)),
        );
    }
    Trace { events }
}

/// A run's change against the task's start, file by file, with secrets
/// masked: never a skill file, which kelve took out of the copy.
fn change_of(root: &Path, start: &str, work: &Path, paths: &[String]) -> Vec<RunFile> {
    let mut out = Vec::new();
    for path in paths.iter().filter(|p| !check_runs::is_skill_file(p)) {
        let before = kelve_engine::git::file_at(root, start, path).ok().flatten();
        let after = std::fs::read_to_string(work.join(path)).ok();
        let status = match (&before, &after) {
            (None, Some(_)) => "added",
            (Some(_), None) => "deleted",
            _ => "modified",
        };
        let mask = |t: &Option<String>| kelve_core::redact::redact(t.as_deref().unwrap_or(""));
        let (hunks, added, removed) = kelve_engine::git::hunks(&mask(&before), &mask(&after));
        if hunks.is_empty() {
            continue;
        }
        out.push(RunFile {
            path: path.clone(),
            status: status.into(),
            added: i64::from(added),
            removed: i64::from(removed),
            hunks: serde_json::to_string(&hunks).unwrap_or_else(|_| "[]".into()),
        });
    }
    out
}

/// The records kelve's hook gave a run, by id, as it kept them in the run's
/// temporary folder, and the tool calls after which one held, with it:
/// none when it gave none.
fn gave(place: &runs::Place) -> (BTreeSet<i64>, Vec<(String, i64)>) {
    let text = std::fs::read_to_string(place.gave_records()).unwrap_or_default();
    let kept: BTreeMap<String, persona::RunSession> = match serde_json::from_str(&text) {
        Ok(kept) => kept,
        // As a run's hook kept it before it kept more: what it gave.
        Err(_) => {
            let given: BTreeMap<String, Vec<persona::Given>> =
                serde_json::from_str(&text).unwrap_or_default();
            return (
                given.values().flatten().map(|g| g.record).collect(),
                Vec::new(),
            );
        }
    };
    let records = kept
        .values()
        .flat_map(|s| s.past.had.iter().map(|h| h.record))
        .collect();
    let held = kept.into_values().flat_map(|s| s.held).collect();
    (records, held)
}

/// Prepares the comparison's runs that haven't run, starts them, and reads
/// what each did: the base of the task's start commit, built warm first
/// where it can be; each run a fresh copy, with no skill file, given its
/// arm's records through kelve's hook, on the same model.
async fn run_all(app: &Shared, id: i64, recipe: &Recipe) -> Result<(), String> {
    let key = runner_key(id);
    let (c, task, rows) = {
        let mut conn = app.db.acquire().await.map_err(|e| e.to_string())?;
        let c = store::get(&mut conn, id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or("the comparison is gone")?;
        let task = checks::task(&mut conn, c.task)
            .await
            .map_err(|e| e.to_string())?
            .ok_or("the task it compares is gone")?;
        let rows = store::runs(&mut conn, id)
            .await
            .map_err(|e| e.to_string())?;
        (c, task, rows)
    };
    let mine = persona_records(app, &c).await.map_err(|e| e.message)?;
    let placebo = placebo_records(app, &c).await.map_err(|e| e.message)?;
    let todo: Vec<store::Run> = rows
        .into_iter()
        .filter(|r| r.state == "waiting" || r.state == "running")
        .collect();
    if todo.is_empty() {
        return Ok(());
    }
    // The base for the task's start commit, shared by every run on it.
    let runs_dir = check_runs::dir(app);
    let (dir, root, start) = (runs_dir.clone(), task.root.clone(), task.start.clone());
    let mut keep = app.runner.bases();
    let base = tokio::task::spawn_blocking(move || {
        let base = check_runs::base(&dir, Path::new(&root), &start)?;
        keep.push(base.name.clone());
        check_runs::sweep(&dir, &keep);
        Ok::<_, String>(base)
    })
    .await
    .map_err(|e| e.to_string())??;
    app.runner.uses(key, &base.name);
    let base = std::sync::Arc::new(base);
    let b = base.clone();
    let warm = tokio::task::spawn_blocking(move || check_runs::warm(&b))
        .await
        .map_err(|e| e.to_string())??;
    if let Some(warm) = warm {
        let ended = check_runner::run(
            app,
            key,
            Path::new(&warm.script()),
            Path::new(&warm.folder),
            std::time::Duration::from_secs(runs::TIMEOUT_S),
        )
        .await?;
        if ended == check_runner::Ended::Stopped {
            return Ok(());
        }
    }
    let given = std::sync::Arc::new(check_runs::Given {
        heading: String::new(),
        addition: runs::Addition {
            path: String::new(),
            text: String::new(),
            append: false,
            name: None,
        },
        home: None,
        push: None,
        agent: recipe.agent,
    });
    let mut places: Vec<(store::Run, runs::Place, Vec<Record>)> = Vec::new();
    for r in todo {
        let place = check_runs::place(app, &r.run);
        let records = match Arm::parse(&r.arm) {
            Some(Arm::Persona) => mine.clone(),
            Some(Arm::Placebo) => placebo.clone(),
            _ => Vec::new(),
        };
        let (p, base, request, given, model, recipe, recs) = (
            place.clone(),
            base.clone(),
            task.request.clone(),
            given.clone(),
            c.model.clone(),
            *recipe,
            records.clone(),
        );
        let start = task.start.clone();
        tokio::task::spawn_blocking(move || {
            let setting = check_runs::prepare(
                &p,
                &recipe,
                &base,
                &request,
                &given,
                false,
                true,
                None,
                model.as_deref(),
            )?;
            without_skills(Path::new(&p.work));
            check_runs::give_records(&p, &recs)?;
            if recipe.agent == kelve_core::hook::Agent::Claude {
                ask_for_summaries(&p);
            }
            let spec = runs::spec(&recipe, &p, &start, None, &setting);
            let _ = std::fs::write(
                Path::new(&p.folder).join("spec.json"),
                serde_json::to_string_pretty(&spec).unwrap_or_default(),
            );
            Ok::<_, String>(())
        })
        .await
        .map_err(|e| e.to_string())??;
        places.push((r, place, records));
    }
    if app.runner.stopped(key) {
        return Ok(());
    }
    let ends = futures::future::join_all(places.iter().map(|(r, place, _)| async move {
        if let Ok(mut conn) = app.db.acquire().await {
            let _ = store::run_state(&mut conn, r.id, "running").await;
        }
        app.publish(ServerEvent::Comparisons);
        tracing::info!(comparison = id, run = %place.run, "a comparison's run started");
        let ended = check_runner::run(
            app,
            key,
            Path::new(&place.script()),
            Path::new(&place.folder),
            std::time::Duration::from_secs(runs::TIMEOUT_S),
        )
        .await;
        tracing::info!(comparison = id, run = %place.run, ended = ?ended, "a comparison's run ended");
        ended
    }))
    .await;
    if app.runner.stopped(key) {
        // Stopped as kelve stops: the runs go again when it starts.
        return Ok(());
    }
    for ((r, place, records), ended) in places.iter().zip(ends) {
        let said = read_run(app, recipe, &task, r, place, records, ended).await?;
        if let Some(said) = said {
            let mut conn = app.db.acquire().await.map_err(|e| e.to_string())?;
            store::run_failed(&mut conn, r.id, &said)
                .await
                .map_err(|e| e.to_string())?;
        }
        check_runs::remove(place);
        app.publish(ServerEvent::Comparisons);
    }
    Ok(())
}

/// Reads one run back as it ended and keeps what it did: or why it doesn't
/// count, plainly.
#[allow(clippy::too_many_arguments)]
async fn read_run(
    app: &Shared,
    recipe: &Recipe,
    task: &PastTask,
    r: &store::Run,
    place: &runs::Place,
    records: &[Record],
    ended: Result<check_runner::Ended, String>,
) -> Result<Option<String>, String> {
    match ended {
        Err(why) if why == check_runner::NO_SHELL => return Ok(Some(why)),
        Err(_) => return Ok(Some("It couldn’t be started, so it doesn’t count.".into())),
        Ok(check_runner::Ended::TimedOut) => {
            return Ok(Some(format!(
                "It ran past {} minutes and was stopped, so it doesn’t count.",
                runs::TIMEOUT_S / 60
            )));
        }
        Ok(check_runner::Ended::Stopped) => {
            return Ok(Some("It was stopped, so it doesn’t count.".into()));
        }
        Ok(check_runner::Ended::Ran(_)) => {}
    }
    if check_runs::signed_out(place) {
        app.runner.signed_out(recipe.agent);
        return Ok(Some(format!(
            "{} wasn’t signed in, so it didn’t run. Sign it in, then compare again.",
            recipe.agent.shown()
        )));
    }
    if check_runs::sandbox_failed(place) {
        return Ok(Some(format!(
            "{}’s sandbox couldn’t start, so it didn’t run.",
            recipe.agent.shown()
        )));
    }
    let wrote = std::fs::metadata(place.transcript()).is_ok_and(|m| m.len() > 0);
    if !wrote {
        return Ok(Some("It didn’t finish, so it doesn’t count.".into()));
    }
    let (p, root) = (place.clone(), task.root.clone());
    let read = tokio::task::spawn_blocking(move || check_runs::read(&p, Path::new(&root), ""))
        .await
        .ok()
        .flatten();
    let Some(read) = read else {
        return Ok(Some("It didn’t finish, so it doesn’t count.".into()));
    };
    if read
        .guards
        .as_ref()
        .is_some_and(|g| g.get("build").and_then(Value::as_str) == Some("failed"))
    {
        return Ok(Some("Its change didn’t build, so it doesn’t count.".into()));
    }
    let (agent, transcript, request) = (
        recipe.agent,
        PathBuf::from(place.transcript()),
        task.request.clone(),
    );
    let text = std::fs::read_to_string(&transcript).unwrap_or_default();
    let trace = tokio::task::spawn_blocking(move || trace_of(agent, &transcript, &request))
        .await
        .map_err(|e| e.to_string())?;
    let calls = trace
        .events
        .iter()
        .filter(|e| e.kind == Some(Kind::Tool))
        .count();
    let paths: Vec<String> = read.changed.iter().map(|(p, _)| p.clone()).collect();
    let (root, start, work) = (
        PathBuf::from(&task.root),
        task.start.clone(),
        PathBuf::from(&place.work),
    );
    let change = tokio::task::spawn_blocking(move || change_of(&root, &start, &work, &paths))
        .await
        .map_err(|e| e.to_string())?;
    let (gave, held) = gave(place);
    let given: Vec<(i64, String)> = records
        .iter()
        .filter(|x| gave.contains(&x.id))
        .map(|x| (x.id, x.rule.clone()))
        .collect();
    let (trace_json, change_json, given_json, held_json) = (
        serde_json::to_string(&trace).map_err(|e| e.to_string())?,
        serde_json::to_string(&change).map_err(|e| e.to_string())?,
        serde_json::to_string(&given).map_err(|e| e.to_string())?,
        serde_json::to_string(&held).map_err(|e| e.to_string())?,
    );
    let mut conn = app.db.acquire().await.map_err(|e| e.to_string())?;
    store::run_read(
        &mut conn,
        r.id,
        &store::Read {
            tokens: read.transcript.tokens.and_then(|t| i64::try_from(t).ok()),
            turns: Some(turns_of(&text, calls)),
            model: read.transcript.model.as_deref(),
            given: &given_json,
            trace: &trace_json,
            change: &change_json,
            held: &held_json,
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(None)
}

// ---------------------------------------------------------------- each run's log

/// Finds each finished run's decision log as a hand-over's is found: its
/// trace reduced, a request at a time when it's long, `decisions@1` on
/// kelve's own model with the run's change and the records it was given,
/// each answer checked, then settled. Whether every log is in.
async fn read_logs(app: &Shared, c: &Comparison) -> pipeline::Result<bool> {
    let rows = {
        let mut conn = app.db.acquire().await?;
        store::runs(&mut conn, c.id).await?
    };
    let mut waiting = false;
    for r in rows.iter().filter(|r| r.state == "done" && r.log.is_none()) {
        if !read_log(app, c, r).await? {
            waiting = true;
        }
    }
    if waiting {
        return Ok(false);
    }
    let rows = {
        let mut conn = app.db.acquire().await?;
        store::runs(&mut conn, c.id).await?
    };
    // A run whose log couldn't be read was marked failed: the arms are
    // looked at again.
    let done = |arm: Arm| {
        rows.iter()
            .filter(|r| r.arm == arm.name() && r.state == "done")
            .count()
    };
    if done(Arm::Persona) == 0 || (done(Arm::None) == 0 && done(Arm::Placebo) == 0) {
        failed_with(
            app,
            c.id,
            "kelve’s model couldn’t read enough of the runs to compare them. Compare again.",
        )
        .await?;
        return Ok(false);
    }
    set_state(app, c.id, "pairing").await?;
    Ok(true)
}

/// One run's log, as far as it can be found now: whether it's kept.
async fn read_log(app: &Shared, c: &Comparison, r: &store::Run) -> pipeline::Result<bool> {
    let trace: Trace = r
        .trace
        .as_deref()
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or_default();
    let files: Vec<RunFile> = r
        .change
        .as_deref()
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or_default();
    let handed: Vec<HandedFile> = files.iter().map(RunFile::handed).collect();
    let records: Vec<(i64, String)> = serde_json::from_str(&r.given).unwrap_or_default();
    let reduced = reduce(&trace);
    let facts = Facts::of(&trace, &reduced);
    let pieces = found::pieces(&reduced, crate::decisions::PIECE);
    let total = pieces.len();
    let mut answers: Vec<(Found, Vec<Numbered>)> = Vec::new();
    let mut waiting = false;
    for (i, piece) in pieces.iter().enumerate() {
        let material = crate::decisions::piece_material(
            "A redo of a past task",
            "the run's change",
            &reduced,
            piece,
            (i, total),
            None,
            fit_change(&handed, crate::decisions::CHANGE),
            changed_of(&handed),
            &records,
        );
        let answer = agent::ask(
            app,
            &format!("compare-decisions:{}:{}:{i}", c.id, r.id),
            Ask {
                kind: DECISIONS,
                about: "Finding what was decided in a comparison's run".into(),
                opened: None,
                material,
                schema: found::found_schema(),
                priority: Priority::Now,
                follows: None,
            },
            resume_with(c.id, Some(r.id)),
        )
        .await?;
        match answer {
            Some(a) => {
                let events = crate::decisions::piece_events(&a.material);
                match serde_json::from_value::<Found>(a.value) {
                    Ok(f) => answers.push((f, events)),
                    Err(e) => {
                        tracing::warn!(error = %e, "a kept answer about a run's decisions couldn't be read");
                    }
                }
            }
            None => waiting = true,
        }
    }
    if waiting {
        return Ok(false);
    }
    let mut all: Vec<Numbered> = answers.iter().flat_map(|(_, e)| e.clone()).collect();
    all.sort_by_key(|e| e.n);
    all.dedup_by_key(|e| e.n);
    let found: Vec<Found> = answers.into_iter().map(|(f, _)| f).collect();
    let mut log = found::settle(&found, &all, None);
    // A rule that held after one of a decision's tool calls is the one it
    // followed, where the model didn't say: as a person's own log has it.
    let held: Vec<(String, i64)> = serde_json::from_str(&r.held).unwrap_or_default();
    found::follows_held(&mut log, &kelve_core::trace::call_ids(&trace), &held);
    let mut conn = app.db.acquire().await?;
    store::run_log(
        &mut conn,
        r.id,
        &serde_json::to_string(&log).map_err(fail)?,
        &serde_json::to_string(&facts).map_err(fail)?,
    )
    .await?;
    Ok(true)
}

// ---------------------------------------------------------------- pairing

/// A finished run with its log.
#[derive(Debug, Clone)]
struct Logged {
    row: store::Run,
    arm: Arm,
    log: Log,
    facts: Facts,
}

fn logged(rows: Vec<store::Run>) -> Vec<Logged> {
    rows.into_iter()
        .filter(|r| r.state == "done")
        .filter_map(|row| {
            let log: Log = serde_json::from_str(row.log.as_deref()?).ok()?;
            let facts: Facts = row
                .facts
                .as_deref()
                .and_then(|f| serde_json::from_str(f).ok())
                .unwrap_or_default();
            Some(Logged {
                arm: Arm::parse(&row.arm)?,
                row,
                log,
                facts,
            })
        })
        .collect()
}

/// What `pair@1` is given: the request, and each run's decisions under it,
/// the runs numbered at random. And, kelve's own, never given the model:
/// every id, and which run each number is.
fn pair_material(request: &str, runs: &[(usize, &Logged)]) -> Value {
    let mut items: Vec<Item> = Vec::new();
    for (n, l) in runs {
        for d in &l.log.decisions {
            items.push(Item {
                id: core::item_id(*n, d.number),
                run: *n,
                chose: d.chose.clone(),
                kind: d.kind,
                over: d.over.clone(),
            });
        }
    }
    items.sort_by_key(|i| i.run);
    json!({
        "request": fence("request", request),
        "decisions": fence("decisions", &core::items_text(&items)),
        // kelve's own, to check and read the answer.
        "ids": items.iter().map(|i| i.id.clone()).collect::<Vec<_>>(),
        "runs": runs.iter().map(|(n, l)| json!([n, l.row.id])).collect::<Vec<_>>(),
    })
}

/// Whether `pair@1`'s answer is in its shape, naming only decisions given,
/// each once.
pub(crate) fn pair_shape(material: &Value, value: &Value) -> Result<(), String> {
    let ids: Vec<String> = serde_json::from_value(material["ids"].clone()).unwrap_or_default();
    core::read_pairs(value, &ids).map(|_| ())
}

/// A decision as a pair shows it: its run's row and its number in that
/// run's log.
type Shown = Option<(i64, usize)>;

/// A decision's id in `pair@1`, as its run's row and its number.
fn decision_of(id: &str, runs: &BTreeMap<usize, i64>) -> Option<(i64, usize)> {
    let (run, number) = id.strip_prefix('r')?.split_once('d')?;
    Some((*runs.get(&run.parse().ok()?)?, number.parse().ok()?))
}

/// Asks kelve's model to pair the runs' decisions, or, once it's in, keeps
/// what each pair of arms decided alike and differently: whether the
/// comparison went on.
async fn pair(app: &Shared, c: &Comparison) -> pipeline::Result<bool> {
    let rows = {
        let mut conn = app.db.acquire().await?;
        store::runs(&mut conn, c.id).await?
    };
    let request = request_of(app, c).await.map_err(|e| fail(e.message))?;
    let all = logged(rows);
    let order = shuffled((0..all.len()).collect::<Vec<_>>());
    let numbered: Vec<(usize, &Logged)> = order
        .iter()
        .enumerate()
        .map(|(n, i)| (n + 1, &all[*i]))
        .collect();
    let answer = agent::ask(
        app,
        &format!("pair:{}", c.id),
        Ask {
            kind: PAIR,
            about: "Pairing what a comparison's runs decided".into(),
            opened: None,
            material: pair_material(&request, &numbered),
            schema: core::pair_schema(),
            priority: Priority::Now,
            follows: None,
        },
        resume_with(c.id, None),
    )
    .await?;
    let Some(answer) = answer else {
        return Ok(false);
    };
    let ids: Vec<String> =
        serde_json::from_value(answer.material["ids"].clone()).unwrap_or_default();
    let numbers: BTreeMap<usize, i64> = answer.material["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((usize::try_from(p[0].as_u64()?).ok()?, p[1].as_i64()?)))
        .collect();
    let grouped: Grouped = match core::read_pairs(&answer.value, &ids) {
        Ok(g) => g,
        Err(why) => {
            tracing::warn!(error = %why, "a kept pairing couldn't be read");
            failed_with(
                app,
                c.id,
                "kelve’s model couldn’t pair what the runs decided. Compare again.",
            )
            .await?;
            return Ok(false);
        }
    };
    // Each run's decisions by their id in the answer, in the order the
    // runs are kept, which says nothing of their arms.
    let by_row: BTreeMap<i64, usize> = numbers.iter().map(|(n, row)| (*row, *n)).collect();
    let runs: Vec<RunDecisions> = all
        .iter()
        .filter_map(|l| {
            let n = by_row.get(&l.row.id)?;
            Some(RunDecisions {
                arm: l.arm,
                ids: l
                    .log
                    .decisions
                    .iter()
                    .map(|d| core::item_id(*n, d.number))
                    .collect(),
            })
        })
        .collect();
    let record_of = |id: &str| -> Option<i64> {
        let (row, number) = decision_of(id, &numbers)?;
        all.iter()
            .find(|l| l.row.id == row)?
            .log
            .decisions
            .iter()
            .find(|d| d.number == number)?
            .record
    };
    let mine: BTreeSet<i64> = serde_json::from_str::<Vec<i64>>(&c.records)
        .unwrap_or_default()
        .into_iter()
        .collect();
    let mut tx = app.db.begin().await?;
    for against in Against::ALL {
        let paired = core::pair_arms(&grouped, &runs, against);
        let kept: Vec<(String, Shown, Shown, Option<i64>)> = paired
            .iter()
            .map(|p| {
                let record = p
                    .persona
                    .as_deref()
                    .filter(|_| p.state.differs())
                    .and_then(record_of)
                    .filter(|r| mine.contains(r));
                let about = if p.about.is_empty() {
                    p.persona
                        .as_deref()
                        .or(p.other.as_deref())
                        .and_then(|id| decision_of(id, &numbers))
                        .and_then(|(row, number)| {
                            all.iter()
                                .find(|l| l.row.id == row)?
                                .log
                                .decisions
                                .iter()
                                .find(|d| d.number == number)
                                .map(|d| d.chose.clone())
                        })
                        .unwrap_or_default()
                } else {
                    p.about.clone()
                };
                (
                    kelve_core::text::clip(&kelve_core::redact::redact(&about), found::LINE),
                    p.persona
                        .as_deref()
                        .and_then(|id| decision_of(id, &numbers)),
                    p.other.as_deref().and_then(|id| decision_of(id, &numbers)),
                    record,
                )
            })
            .collect();
        let new: Vec<NewPair<'_>> = paired
            .iter()
            .zip(&kept)
            .map(|(p, (about, mine, theirs, record))| NewPair {
                about,
                state: p.state.name(),
                persona_run: mine.map(|(r, _)| r),
                persona_decision: mine.and_then(|(_, n)| i64::try_from(n).ok()),
                other_run: theirs.map(|(r, _)| r),
                other_decision: theirs.and_then(|(_, n)| i64::try_from(n).ok()),
                record: *record,
            })
            .collect();
        store::keep_pairs(&mut tx, c.id, against.name(), &new).await?;
    }
    store::set_state(&mut tx, c.id, "ready", None).await?;
    tx.commit().await?;
    tracing::info!(comparison = c.id, "a comparison is ready to pick");
    app.publish(ServerEvent::Comparisons);
    Ok(false)
}

// ---------------------------------------------------------------- what the person sees

/// How far a comparison has got, said plainly. Nothing in it says which run
/// had what.
pub async fn progress(app: &Shared, id: i64) -> ApiResult<ComparisonProgress> {
    let (c, rows) = comparison(app, id).await?;
    let total = u32::try_from(rows.len()).unwrap_or(0);
    let count = |s: &str| u32::try_from(rows.iter().filter(|r| r.state == s).count()).unwrap_or(0);
    let (finished, failed, running) = (count("done"), count("failed"), count("running"));
    let read = u32::try_from(
        rows.iter()
            .filter(|r| r.state == "done" && r.log.is_some())
            .count(),
    )
    .unwrap_or(0);
    let state = state_of(&c.state);
    let waits = match state {
        ComparisonState::Making | ComparisonState::Reading | ComparisonState::Pairing => {
            crate::model::stopped(app).await?
        }
        _ => None,
    };
    let said = match (state, waits) {
        (_, Some(waits)) => waits,
        (ComparisonState::Making, None) => "kelve’s model is writing the stand-in’s lines.".into(),
        (ComparisonState::Running, None) => format!(
            "Your agent is redoing the task: {finished} of {total} runs done{}.",
            match failed {
                0 => String::new(),
                1 => ", and one didn’t count".into(),
                n => format!(", and {n} didn’t count"),
            }
        ),
        (ComparisonState::Reading, None) => {
            format!("kelve’s model is reading each run: {read} of {finished} read.")
        }
        (ComparisonState::Pairing, None) => {
            "kelve’s model is pairing what the runs decided.".into()
        }
        (ComparisonState::Ready, None) => "Ready: pick at each difference.".into(),
        (ComparisonState::Finished, None) => "Finished: you’ve picked both ways.".into(),
        (ComparisonState::Failed, None) => c
            .said
            .clone()
            .unwrap_or_else(|| "It couldn’t go on. Compare again.".into()),
    };
    Ok(ComparisonProgress {
        id,
        request: request_of(app, &c).await?,
        state,
        said,
        runs: total,
        finished,
        failed,
        running,
        failures: rows
            .iter()
            .filter(|r| r.state == "failed")
            .filter_map(|r| r.said.clone())
            .collect(),
    })
}

async fn comparison(app: &Shared, id: i64) -> ApiResult<(Comparison, Vec<store::Run>)> {
    let mut conn = app.db.acquire().await?;
    let c = store::get(&mut conn, id)
        .await?
        .ok_or_else(|| ApiError::not_found("There’s no such comparison. Reload the page."))?;
    let rows = store::runs(&mut conn, id).await?;
    Ok((c, rows))
}

fn first_of(c: &Comparison, against: Against) -> bool {
    match against {
        Against::Nothing => c.nothing_first,
        Against::StandIn => c.stand_in_first,
    }
}

fn done_of(c: &Comparison, against: Against) -> bool {
    match against {
        Against::Nothing => c.nothing_done.is_some(),
        Against::StandIn => c.stand_in_done.is_some(),
    }
}

/// Whether the person has finished picking both ways: then, and only then,
/// which run had what is said.
fn revealed(c: &Comparison) -> bool {
    c.nothing_done.is_some() && c.stand_in_done.is_some()
}

fn n32(n: impl TryInto<u32>) -> u32 {
    n.try_into().unwrap_or(0)
}

/// A decision as the log shows it, numbered by its log: the record it
/// followed only once revealed.
fn decision_view(d: &found::Decision, log: &Log, reveal: bool) -> LogDecision {
    LogDecision {
        id: i64::try_from(d.number).unwrap_or(0),
        number: n32(d.number),
        chose: d.chose.clone(),
        over: d.over.clone(),
        why: d.why.clone(),
        why_source: d.why_source,
        why_events: d.why_events.iter().map(|e| n32(*e)).collect(),
        kind: d.kind,
        origin: d.origin,
        events: d.events.iter().map(|e| n32(*e)).collect(),
        seen: d
            .seen
            .iter()
            .map(|s| LogSeen {
                text: s.text.clone(),
                events: s.events.iter().map(|e| n32(*e)).collect(),
            })
            .collect(),
        after: d.after.map(n32),
        after_chose: d.after.and_then(|a| {
            log.decisions
                .iter()
                .find(|o| o.number == a)
                .map(|o| o.chose.clone())
        }),
        followed: d.followed.iter().map(|e| n32(*e)).collect(),
        lines: d
            .lines
            .iter()
            .map(|l| LogLines {
                path: l.path.clone(),
                from: l.from,
                to: l.to,
            })
            .collect(),
        checked: d.checked,
        mismatches: d.mismatches.clone(),
        from_record: d.record.filter(|_| reveal),
        call: None,
    }
}

/// A run's log as the timeline shows it.
fn run_view(l: Option<&Logged>, reveal: bool) -> CompareRun {
    let Some(l) = l else {
        return CompareRun {
            requests: Vec::new(),
            calls: 0,
            failed: 0,
        };
    };
    let mut segments: Vec<Option<usize>> =
        l.facts.requests.iter().map(|r| Some(r.segment)).collect();
    for d in &l.log.decisions {
        if !segments.contains(&d.segment) {
            segments.push(d.segment);
        }
    }
    let mut requests = Vec::new();
    for segment in segments {
        let request = segment.and_then(|s| l.facts.requests.iter().find(|r| r.segment == s));
        let mut steps: Vec<((usize, u8), LogStep)> = Vec::new();
        for s in l.log.stages.iter().filter(|s| Some(s.segment) == segment) {
            steps.push((
                (s.from, 0),
                LogStep::Stage(LogStage {
                    kind: s.kind,
                    summary: s.summary.clone(),
                    from: n32(s.from),
                    to: n32(s.to),
                    calls: s.calls,
                    failed: s.failed,
                }),
            ));
        }
        for d in l.log.decisions.iter().filter(|d| d.segment == segment) {
            steps.push((
                (d.place(), 1),
                LogStep::Decision(Box::new(decision_view(d, &l.log, reveal))),
            ));
        }
        if steps.is_empty() && request.is_none() {
            continue;
        }
        steps.sort_by_key(|(k, _)| *k);
        requests.push(LogRequest {
            said: request.and_then(|r| r.said.clone()),
            at: None,
            steps: steps.into_iter().map(|(_, s)| s).collect(),
        });
    }
    CompareRun {
        requests,
        calls: l.facts.calls,
        failed: l.facts.failed,
    }
}

/// What a side's runs took, on average over those that counted.
fn cost(rows: &[&Logged]) -> CompareCost {
    let mean = |xs: Vec<i64>| -> Option<i64> {
        let n = i64::try_from(xs.len()).ok().filter(|n| *n > 0)?;
        Some(xs.iter().sum::<i64>() / n)
    };
    CompareCost {
        tokens: mean(rows.iter().filter_map(|l| l.row.tokens).collect()),
        turns: mean(rows.iter().filter_map(|l| l.row.turns).collect()).map(n32),
        runs: n32(rows.len()),
    }
}

fn pick_of(picked: Option<&str>, persona_first: bool) -> Option<ComparePick> {
    let p = Picked::parse(picked?)?;
    Some(match (p, persona_first) {
        (Picked::Same, _) => ComparePick::Same,
        (Picked::Persona, true) | (Picked::Other, false) => ComparePick::Run1,
        (Picked::Persona, false) | (Picked::Other, true) => ComparePick::Run2,
    })
}

/// One comparison of the person's persona against nothing or the stand-in:
/// two logs, Run 1 and Run 2, their decisions paired, the person's picks,
/// and, once they've finished picking both ways, the reveal. Before it,
/// nothing says which run had their persona, and tokens and turns are
/// withheld.
pub async fn view(app: &Shared, id: i64, against: Against) -> ApiResult<CompareView> {
    let (c, rows) = comparison(app, id).await?;
    let request = request_of(app, &c).await?;
    let state = state_of(&c.state);
    let ready = matches!(state, ComparisonState::Ready | ComparisonState::Finished);
    let empty = || CompareRun {
        requests: Vec::new(),
        calls: 0,
        failed: 0,
    };
    if !ready {
        let p = progress(app, id).await?;
        return Ok(CompareView {
            id,
            against,
            request,
            state,
            said: Some(p.said),
            repeats: 0,
            run1: empty(),
            run2: empty(),
            pairs: Vec::new(),
            differences: 0,
            picked: 0,
            finished: false,
            reveal: None,
        });
    }
    let reveal = revealed(&c);
    let all = logged(rows);
    let mine: Vec<&Logged> = all.iter().filter(|l| l.arm == Arm::Persona).collect();
    let theirs: Vec<&Logged> = all.iter().filter(|l| l.arm == against.other()).collect();
    let shown_mine = mine.first().copied();
    let shown_theirs = theirs.first().copied();
    let persona_first = first_of(&c, against);
    let pairs = {
        let mut conn = app.db.acquire().await?;
        store::pairs(&mut conn, id, against.name()).await?
    };
    let on = |run: Option<i64>, n: Option<i64>, shown: Option<&Logged>| -> Option<u32> {
        (run? == shown?.row.id).then(|| n.map(n32)).flatten()
    };
    let mut views = Vec::new();
    for p in &pairs {
        let state = PairState::parse(&p.state).unwrap_or(PairState::Varies);
        let mine = on(p.persona_run, p.persona_decision, shown_mine);
        let theirs = on(p.other_run, p.other_decision, shown_theirs);
        let (run1, run2) = if persona_first {
            (mine, theirs)
        } else {
            (theirs, mine)
        };
        views.push(ComparePair {
            id: p.id,
            about: p.about.clone(),
            state,
            run1,
            run2,
            pick: pick_of(p.picked.as_deref(), persona_first),
        });
    }
    let differences = n32(views.iter().filter(|p| p.state.differs()).count());
    let picked = n32(views
        .iter()
        .filter(|p| p.state.differs() && p.pick.is_some())
        .count());
    let repeats = n32(mine.len().min(theirs.len()));
    let (side1, side2) = if persona_first {
        (run_view(shown_mine, reveal), run_view(shown_theirs, reveal))
    } else {
        (run_view(shown_theirs, reveal), run_view(shown_mine, reveal))
    };
    let said = (theirs.is_empty()).then(|| match against {
        Against::Nothing => {
            "Neither run with nothing counted, so there’s nothing to compare against here.".into()
        }
        Against::StandIn => {
            "Neither run with the stand-in counted, so there’s nothing to compare against here."
                .into()
        }
    });
    let rules: BTreeMap<i64, String> = mine
        .iter()
        .flat_map(|l| serde_json::from_str::<Vec<(i64, String)>>(&l.row.given).unwrap_or_default())
        .collect();
    let reveal = reveal.then(|| {
        let picks: Vec<(Picked, &kelve_store::comparisons::Pair)> = pairs
            .iter()
            .filter(|p| PairState::parse(&p.state).is_some_and(PairState::differs))
            .filter_map(|p| Some((Picked::parse(p.picked.as_deref()?)?, p)))
            .collect();
        let tally = Tally::of(&picks.iter().map(|(k, _)| *k).collect::<Vec<_>>());
        let n = if persona_first { 1 } else { 2 };
        let other = if persona_first { 2 } else { 1 };
        let chosen = tally.persona + tally.other;
        let preferred = match chosen {
            0 => "There was no difference you chose between.".to_string(),
            _ => format!(
                "You preferred {} in {} of the {} differences you chose between.",
                if against == Against::StandIn {
                    "yours"
                } else {
                    "it"
                },
                tally.persona,
                chosen
            ),
        };
        let same = match tally.same {
            0 => String::new(),
            1 => " One was the same to you.".into(),
            k => format!(" {k} were the same to you."),
        };
        let said = match against {
            Against::Nothing => format!("Run {n} had how you decide. {preferred}{same}"),
            Against::StandIn => {
                format!("Run {n} had how you decide. Run {other} had a stand-in. {preferred}{same}")
            }
        };
        let (c1, c2) = if persona_first {
            (cost(&mine), cost(&theirs))
        } else {
            (cost(&theirs), cost(&mine))
        };
        CompareReveal {
            persona: if persona_first { 1 } else { 2 },
            preferred: tally.persona,
            other: tally.other,
            same: tally.same,
            said,
            stand_in: (against == Against::StandIn).then(|| STAND_IN_IS.to_string()),
            run1: c1,
            run2: c2,
            picks: picks
                .iter()
                .map(|(k, p)| CompareRevealPick {
                    pair: p.id,
                    pick: pick_of(Some(k.name()), persona_first).unwrap_or(ComparePick::Same),
                    persona: *k == Picked::Persona,
                    record: p.record,
                    rule: p.record.and_then(|r| rules.get(&r).cloned()),
                })
                .collect(),
        }
    });
    Ok(CompareView {
        id,
        against,
        request,
        state,
        said,
        repeats,
        run1: side1,
        run2: side2,
        pairs: views,
        differences,
        picked,
        finished: done_of(&c, against),
        reveal,
    })
}

/// A pair the person picks at: one that differs, in a comparison ready for
/// picks, where they haven't finished.
async fn pickable(app: &Shared, pair: i64) -> ApiResult<(Comparison, store::Pair, Against)> {
    let mut conn = app.db.acquire().await?;
    let p = store::pair(&mut conn, pair)
        .await?
        .ok_or_else(|| ApiError::not_found("There’s no such difference. Reload the page."))?;
    let c = store::get(&mut conn, p.comparison)
        .await?
        .ok_or_else(|| ApiError::not_found("There’s no such comparison. Reload the page."))?;
    let against = Against::parse(&p.against)
        .ok_or_else(|| ApiError::internal("a pair of an unknown kind"))?;
    if c.state != "ready" || done_of(&c, against) {
        return Err(ApiError::conflict(
            "You’ve finished picking here. Reload the page to see how it came out.",
        ));
    }
    if !PairState::parse(&p.state).is_some_and(PairState::differs) {
        return Err(ApiError::bad_request(
            "The runs didn’t differ here in a way that holds, so there’s nothing to pick.",
        ));
    }
    Ok((c, p, against))
}

/// The person picks the decision they prefer at a difference: Run 1's or
/// Run 2's. A pick for the side without their persona is kept against the
/// record that caused the difference.
pub async fn pick(app: &Shared, pair: i64, run: u8) -> ApiResult<CompareView> {
    if run != 1 && run != 2 {
        return Err(ApiError::bad_request("Pick Run 1 or Run 2."));
    }
    let (c, p, against) = pickable(app, pair).await?;
    let persona = (run == 1) == first_of(&c, against);
    let picked = if persona {
        Picked::Persona
    } else {
        Picked::Other
    };
    let record = p.record.filter(|_| !persona);
    {
        let mut conn = app.db.acquire().await?;
        store::pick(&mut conn, pair, picked.name(), record).await?;
    }
    app.publish(ServerEvent::Comparisons);
    view(app, c.id, against).await
}

/// The two decisions at a difference are the same to the person.
pub async fn same(app: &Shared, pair: i64) -> ApiResult<CompareView> {
    let (c, _, against) = pickable(app, pair).await?;
    {
        let mut conn = app.db.acquire().await?;
        store::pick(&mut conn, pair, Picked::Same.name(), None).await?;
    }
    app.publish(ServerEvent::Comparisons);
    view(app, c.id, against).await
}

/// The person has finished picking for one pair of arms: every difference
/// picked or the same to them. Once both are finished, the comparison is,
/// and the reveal comes.
pub async fn finish(app: &Shared, id: i64, against: Against) -> ApiResult<CompareView> {
    let (c, _) = comparison(app, id).await?;
    if c.state != "ready" && c.state != "finished" {
        return Err(ApiError::conflict(
            "It isn’t ready to pick yet. Wait for it, then pick.",
        ));
    }
    let pairs = {
        let mut conn = app.db.acquire().await?;
        store::pairs(&mut conn, id, against.name()).await?
    };
    let left = pairs
        .iter()
        .filter(|p| {
            PairState::parse(&p.state).is_some_and(PairState::differs) && p.picked.is_none()
        })
        .count();
    if left > 0 {
        return Err(ApiError::bad_request(match left {
            1 => "Pick at the last difference first, or say it’s the same to you.".to_string(),
            n => {
                format!("Pick at each difference first, or say it’s the same to you: {n} are left.")
            }
        }));
    }
    let mut conn = app.db.acquire().await?;
    store::done(&mut conn, id, against.name()).await?;
    let c = store::get(&mut conn, id)
        .await?
        .ok_or_else(|| ApiError::not_found("There’s no such comparison. Reload the page."))?;
    if revealed(&c) && c.state == "ready" {
        store::set_state(&mut conn, id, "finished", None).await?;
        tracing::info!(comparison = id, "a comparison was revealed");
    }
    drop(conn);
    app.publish(ServerEvent::Comparisons);
    view(app, id, against).await
}

/// The experiment so far, across finished comparisons: of the decisions
/// that differ, the share the person preferred from their persona's run,
/// against nothing and against the stand-in, and in how many tasks their
/// persona's run won the majority. No pass mark.
pub async fn summary(app: &Shared) -> ApiResult<CompareSummary> {
    let finished: Vec<Comparison> = {
        let mut conn = app.db.acquire().await?;
        store::all(&mut conn)
            .await?
            .into_iter()
            .filter(|c| c.state == "finished")
            .collect()
    };
    let mut tallies: BTreeMap<Against, Vec<Tally>> = BTreeMap::new();
    for c in &finished {
        for against in Against::ALL {
            let pairs = {
                let mut conn = app.db.acquire().await?;
                store::pairs(&mut conn, c.id, against.name()).await?
            };
            let picks: Vec<Picked> = pairs
                .iter()
                .filter(|p| PairState::parse(&p.state).is_some_and(PairState::differs))
                .filter_map(|p| Picked::parse(p.picked.as_deref()?))
                .collect();
            if !picks.is_empty() {
                tallies.entry(against).or_default().push(Tally::of(&picks));
            }
        }
    }
    let share = |a: Against| {
        let s = core::share(tallies.get(&a).map(Vec::as_slice).unwrap_or_default());
        CompareShare {
            tasks: s.tasks,
            preferred: s.persona,
            other: s.other,
            same: s.same,
            share: s.share,
            won: s.won,
        }
    };
    Ok(CompareSummary {
        comparisons: n32(finished.len()),
        nothing: share(Against::Nothing),
        stand_in: share(Against::StandIn),
    })
}

/// How many times the person preferred the run without their persona at a
/// difference this record caused: for the persona's page.
pub async fn against(app: &Shared, record: i64) -> ApiResult<u32> {
    let mut conn = app.db.acquire().await?;
    Ok(n32(store::against(&mut conn, record).await?))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_claude_code_run_asks_for_reasoning_summaries_in_its_own_settings() {
        let dir =
            std::env::temp_dir().join(format!("kelve-compare-{}", uuid::Uuid::now_v7().simple()));
        let place = runs::Place::new(&dir.display().to_string(), "r-abc");
        std::fs::create_dir_all(&place.folder).unwrap();
        std::fs::write(place.settings(), r#"{"sandbox":{"enabled":true}}"#).unwrap();
        ask_for_summaries(&place);
        let settings: Value =
            serde_json::from_str(&std::fs::read_to_string(place.settings()).unwrap()).unwrap();
        assert_eq!(settings[kelve_core::hook::THINKING_SUMMARIES], true);
        assert_eq!(settings["sandbox"]["enabled"], true);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn turns_are_the_agents_count_or_its_calls_and_one() {
        let said = "{\"type\":\"system\"}\n{\"type\":\"result\",\"num_turns\":9}\n";
        assert_eq!(turns_of(said, 3), 9);
        assert_eq!(turns_of("{\"type\":\"result\"}", 3), 4);
    }

    #[test]
    fn a_decision_s_id_in_the_pairing_is_its_run_and_number() {
        let runs: BTreeMap<usize, i64> = [(1, 40), (2, 41)].into_iter().collect();
        assert_eq!(decision_of("r2d3", &runs), Some((41, 3)));
        assert_eq!(decision_of("r9d1", &runs), None);
        assert_eq!(decision_of("x", &runs), None);
    }
}
