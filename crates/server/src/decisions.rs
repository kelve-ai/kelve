//! Finding what the person's agent decided in work it handed over, as a
//! decision log (persona-loop-design.md, sections 2 and 3).
//!
//! Every hand-over that changed something is a piece of work with a log
//! (`on_handover`): of what the agent did since it last handed over other
//! work, whether or not kelve has seen those files before. Handing the same
//! work over again brings its log up to date. No debrief is ever asked for.
//!
//! As the work is handed over, kelve asks the agent for its account
//! (`account@2`): the decisions it made, what else was open, and why, while
//! it remembers. Once that's in, or after a short wait without it, kelve
//! reads the hand-over's trace (`trace::for_handover`), reduced, a request at
//! a time when it's long, and asks its own model to find the stages and the
//! decisions (`decisions@1`), with the account and the change beside it.
//! Each answer is checked in code as it comes (`core::decisions::read_found`)
//! and goes back once when it fails; then the log is settled, what the agent
//! said it ran or read matched against its tool calls, and kept. With no
//! trace at all, no log and no transcript, the log is the account alone,
//! every decision `account_only`. From the finished log, kelve's model writes
//! at most three questions (`questions_from_log@1`), kept on the decisions
//! they're about, as a debrief's questions are.
//!
//! With no key the model's jobs wait, and Settings and home say why
//! (`model::stopped`). Nothing here leaves but a job's material, to the
//! person's own model provider, fenced and with secrets stripped.

use std::path::Path;

use chrono::{DateTime, Utc};
use kelve_core::decisions::{self as core, Account, Askable, Facts, Found, Given, Log, Questions};
use kelve_core::fence::{fence, fence_with};
use kelve_core::instructions::{ACCOUNT, DECISIONS, QUESTIONS_FROM_LOG};
use kelve_core::trace::{Kind, Numbered, reduce};
use kelve_store::debriefs::Debrief;
use kelve_store::handovers::{self, Handover};
use kelve_store::{asks, log as store};
use serde_json::{Value, json};

use crate::agent::{self, Ask, Priority, Resume};
use crate::agent_loop::debrief::{changed_of, fit_change};
use crate::agent_loop::fail;
use crate::error::ApiResult;
use crate::pipeline::{self, Then};
use crate::state::Shared;
use crate::v2jobs;

/// How long kelve waits for the agent's account before it finds the
/// decisions from the trace alone: about ninety seconds, as the agent is
/// asked for it at once.
pub const WAIT_MS: i64 = 90 * 1000;
/// The most of the trace kelve's model reads at once, in characters: more,
/// and it's read a request at a time, a long request in parts.
pub const PIECE: usize = 60_000;
/// The most of the change given with it, in characters.
pub(crate) const CHANGE: usize = 24_000;
/// The most of the change given with the account, in characters.
const ACCOUNT_CHANGE: usize = 40_000;
/// How many of the person's other decisions the questions are written
/// beside, to spot what recurs.
const EARLIER: i64 = 40;
/// The most of each of the project's files of instructions given.
const PROJECT_FILE: usize = 8_000;

fn account_key(debrief: i64, handover: i64) -> String {
    format!("account:{debrief}:{handover}")
}

fn piece_key(debrief: i64, handover: i64, piece: usize) -> String {
    format!("decisions:{debrief}:{handover}:{piece}")
}

fn questions_key(debrief: i64, handover: i64) -> String {
    format!("log-questions:{debrief}:{handover}")
}

/// The pipeline job that finds a debrief's log, keyed by the debrief.
fn job_key(debrief: i64) -> String {
    format!("{}:{debrief}", v2jobs::DECISIONS)
}

fn resume(d: i64, h: i64) -> Resume {
    Resume::job(
        v2jobs::DECISIONS,
        job_key(d),
        json!({ "debrief": d, "handover": h }),
    )
}

fn at(ms: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(ms).unwrap_or_else(Utc::now)
}

/// What handing work over came to, for the agent: the piece of work it's
/// of, by its log, and whether this brought that log up to date.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Logged {
    /// The piece of work, by its log's id; none when nothing changed.
    pub work: Option<i64>,
    /// Whether it brings an earlier hand-over's log up to date.
    pub again: bool,
    /// Whether kelve's model has a key, to find the decisions with.
    pub ready: bool,
}

/// The agent handed its work over, as `open` kept it: a piece of work with
/// a log of what the agent did since it last handed over other work, or
/// the log of the same work brought up to date. The agent's account is
/// asked for at once. Nothing changed, nothing is kept.
pub async fn on_handover(
    app: &Shared,
    open: &crate::reader::Open,
    handover: i64,
) -> ApiResult<Logged> {
    let ready = crate::model::ready(app).await;
    let (h, files) = {
        let mut conn = app.db.acquire().await?;
        let h = handovers::get(&mut conn, handover)
            .await?
            .ok_or_else(|| crate::error::ApiError::internal("a handover not kept"))?;
        let files = handovers::files(&mut conn, handover).await?;
        (h, files)
    };
    if files.is_empty() {
        return Ok(Logged {
            work: None,
            again: false,
            ready,
        });
    }
    // The branch, from git, when the change's words didn't say; and the
    // repository, for its past task.
    let root = open.root.clone();
    let (branch, repo) = tokio::task::spawn_blocking(move || {
        (
            kelve_engine::git::branch(&root).unwrap_or_default(),
            kelve_engine::git::repository(&root).unwrap_or_default(),
        )
    })
    .await
    .unwrap_or_default();
    let (id, new) = {
        let mut conn = app.db.acquire().await?;
        if h.branch.is_empty() && !branch.is_empty() {
            kelve_store::agent_loop::set_branch(&mut conn, handover, &branch).await?;
        }
        handovers::set_repo(&mut conn, handover, &repo).await?;
        store::work_for(&mut conn, handover, &h.root, &h.session).await?
    };
    crate::agent_loop::debrief::keep_task(app, &h, Some(id), &open.root).await?;
    crate::agent_loop::debrief::ask(app, id)
        .await
        .map_err(crate::error::ApiError::from)?;
    app.publish(kelve_core::views::ServerEvent::Debriefs);
    Ok(Logged {
        work: Some(id),
        again: !new,
        ready,
    })
}

/// Starts finding a debrief's log as its work is handed over: asks the agent
/// for its account, written now, ahead of anything else waiting, and finds
/// the decisions once it's in, or after `WAIT_MS` without it.
pub async fn start(app: &Shared, d: &Debrief, h: &Handover) -> pipeline::Result<Then> {
    let key = account_key(d.id, h.id);
    // Asks for the account of earlier hand-overs of this work are let go.
    {
        let mut conn = app.db.acquire().await?;
        let older: Vec<(i64,)> = sqlx::query_as(
            "select id from asks where key like ? and key != ? and state in ('waiting', 'taken')",
        )
        .bind(format!("account:{}:%", d.id))
        .bind(&key)
        .fetch_all(&mut *conn)
        .await?;
        for (id,) in older {
            asks::drop(&mut conn, id).await?;
        }
    }
    let material = account_material(app, h).await.map_err(fail)?;
    let title = if h.title.is_empty() {
        "the work"
    } else {
        &h.title
    };
    let answer = agent::ask(
        app,
        &key,
        Ask {
            kind: ACCOUNT,
            about: format!("Its account of {title}"),
            opened: h.opened,
            material,
            schema: core::account_schema(),
            priority: Priority::Now,
            follows: None,
        },
        resume(d.id, h.id),
    )
    .await?;
    if answer.is_some() {
        return run(app, d.id).await;
    }
    {
        let mut conn = app.db.acquire().await?;
        if let Some(row) = asks::by_key(&mut conn, &key)
            .await?
            .filter(|r| r.state == "waiting")
        {
            asks::first(&mut conn, &[row.id]).await?;
        }
    }
    pipeline::add(
        app,
        v2jobs::DECISIONS,
        Some(&job_key(d.id)),
        json!({ "debrief": d.id, "handover": h.id }),
        at(kelve_store::now() + WAIT_MS),
    )
    .await?;
    Ok(Then::Done)
}

/// The pipeline job: finds the log of the debrief its payload names, as far
/// as it can now.
pub async fn job(app: &Shared, payload: &Value) -> pipeline::Result<Then> {
    match payload["debrief"].as_i64() {
        Some(id) => run(app, id).await,
        None => Ok(Then::Done),
    }
}

/// What the account job is given: the change, what the agent said as it
/// handed over, and the person's messages while it worked.
async fn account_material(app: &Shared, h: &Handover) -> ApiResult<Value> {
    let handed = {
        let mut conn = app.db.acquire().await?;
        handovers::new_files(&mut conn, h.id).await?
    };
    let (added, removed) = handed
        .iter()
        .fold((0, 0), |(a, r), f| (a + f.added, r + f.removed));
    let (change, cut) = fit_change(&handed, ACCOUNT_CHANGE);
    let said = crate::agent_loop::debrief::request_of(app, &h.session).await?;
    Ok(json!({
        "work": { "title": h.title, "files": handed.len(), "added": added, "removed": removed },
        "youSaid": (!h.said.is_empty()).then(|| fence("said", &h.said)),
        "change": fence_with("change", &[("shown", &h.change)], &change),
        "said": (!said.is_empty()).then(|| fence("said", &said)),
        "cut": cut,
    }))
}

/// The agent's account, once it's in; None when it isn't coming: set
/// aside, never asked, or past the wait. Or when to look again.
async fn account(
    app: &Shared,
    d: i64,
    h: i64,
) -> pipeline::Result<Result<Option<Account>, DateTime<Utc>>> {
    let mut conn = app.db.acquire().await?;
    let Some(row) = asks::by_key(&mut conn, &account_key(d, h)).await? else {
        return Ok(Ok(None));
    };
    let now = kelve_store::now();
    match row.state.as_str() {
        "answered" => {
            let value: Value = row
                .answer
                .as_deref()
                .and_then(|a| serde_json::from_str(a).ok())
                .unwrap_or(Value::Null);
            Ok(Ok(core::read_account(&value).ok()))
        }
        "waiting" | "taken" => {
            let due = row.created_at + WAIT_MS;
            if now < due {
                return Ok(Err(at(due)));
            }
            // Being written as the wait ends: a little longer.
            if row.state == "taken" && now < due + WAIT_MS {
                return Ok(Err(at(now + 30_000)));
            }
            asks::drop(&mut conn, row.id).await?;
            Ok(Ok(None))
        }
        _ => Ok(Ok(None)),
    }
}

/// Finds the log, as far as it can now: the account, then each piece of
/// the trace from kelve's model, then the log kept, then its questions.
/// Each step waits for what it asked, and the answer runs this again.
async fn run(app: &Shared, debrief: i64) -> pipeline::Result<Then> {
    let (d, h) = {
        let mut conn = app.db.acquire().await?;
        let Some(d) = kelve_store::debriefs::get(&mut conn, debrief).await? else {
            return Ok(Then::Done);
        };
        let Some(h) = (match d.handover {
            Some(id) => handovers::get(&mut conn, id).await?,
            None => None,
        }) else {
            return Ok(Then::Done);
        };
        (d, h)
    };
    if !d.found || d.state == "sent" {
        return Ok(Then::Done);
    }
    let account = match account(app, d.id, h.id).await? {
        Ok(a) => a,
        Err(when) => return Ok(Then::Again(when)),
    };
    let trace = crate::trace::for_handover(app, h.id).await.map_err(fail)?;
    let reduced = reduce(&trace);
    let mut facts = Facts::of(&trace, &reduced);
    let log = if reduced.events.is_empty() {
        // No log and no transcript: the account alone.
        account.as_ref().map(core::from_account).unwrap_or_default()
    } else {
        let handed = {
            let mut conn = app.db.acquire().await?;
            handovers::new_files(&mut conn, h.id).await?
        };
        let (records, held) = {
            let mut conn = app.db.acquire().await?;
            let mut sessions: Vec<String> =
                kelve_store::session_log::work_handovers(&mut conn, h.id)
                    .await?
                    .into_iter()
                    .map(|w| w.session)
                    .collect();
            sessions.dedup();
            (
                store::given_records(&mut conn, &sessions).await?,
                kelve_store::persona::held_calls(&mut conn, &sessions).await?,
            )
        };
        let pieces = core::pieces(&reduced, PIECE);
        let total = pieces.len();
        let mut answers: Vec<(Found, Vec<Numbered>)> = Vec::new();
        let mut waiting = false;
        for (i, piece) in pieces.iter().enumerate() {
            let material = material(
                &h,
                &reduced,
                piece,
                (i, total),
                account.as_ref(),
                &handed,
                &records,
            );
            let answer = agent::ask(
                app,
                &piece_key(d.id, h.id, i),
                Ask {
                    kind: DECISIONS,
                    about: format!(
                        "Finding what was decided in {}",
                        if h.title.is_empty() {
                            "the work"
                        } else {
                            &h.title
                        }
                    ),
                    opened: h.opened,
                    material,
                    schema: core::found_schema(),
                    priority: Priority::Now,
                    follows: None,
                },
                resume(d.id, h.id),
            )
            .await?;
            match answer {
                Some(a) => {
                    let events = events_of(&a.material);
                    match serde_json::from_value::<Found>(a.value) {
                        Ok(found) => answers.push((found, events)),
                        Err(e) => {
                            // Checked as it was handed in: only a change to
                            // the checks gets here.
                            tracing::warn!(error = %e, "a kept answer about decisions couldn't be read");
                        }
                    }
                }
                None => waiting = true,
            }
        }
        if waiting {
            return Ok(Then::Done);
        }
        let mut all: Vec<Numbered> = answers.iter().flat_map(|(_, e)| e.clone()).collect();
        all.sort_by_key(|e| e.n);
        all.dedup_by_key(|e| e.n);
        let found: Vec<Found> = answers.into_iter().map(|(f, _)| f).collect();
        let mut log = core::settle(&found, &all, account.as_ref());
        // A rule that held after one of a decision's tool calls is the one
        // it followed, where the model didn't say.
        core::follows_held(&mut log, &kelve_core::trace::call_ids(&trace), &held);
        log
    };
    facts.mismatches = log.mismatches.clone();
    keep(app, &d, &h, &log, &facts).await?;
    questions(app, d.id, h.id).await
}

/// The events a piece's material gave, as kelve kept them beside it.
fn events_of(material: &Value) -> Vec<Numbered> {
    material["events"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            Some(Numbered {
                n: usize::try_from(e["n"].as_u64()?).ok()?,
                kind: Kind::parse(e["kind"].as_str()?)?,
                line: e["line"].as_str()?.to_string(),
            })
        })
        .collect()
}

/// What `decisions@1` is given for one piece of the trace: its requests'
/// events, numbered and fenced; the agent's account; the change; and the
/// records the agent was given. And, kelve's own, never given the model:
/// the events and the change's lines its answer is checked against.
fn material(
    h: &Handover,
    reduced: &kelve_core::trace::Reduced,
    piece: &[core::Part],
    at: (usize, usize),
    account: Option<&Account>,
    handed: &[kelve_store::handovers::HandedFile],
    records: &[(i64, String)],
) -> Value {
    piece_material(
        &h.title,
        &h.change,
        reduced,
        piece,
        at,
        account,
        fit_change(handed, CHANGE),
        changed_of(handed),
        records,
    )
}

/// What `decisions@1` is given for one piece of any trace, a hand-over's or
/// a comparison's run's: the work's title, the change as shown and as it
/// fits, with its lines to check against, and the rest as `material` says.
#[allow(clippy::too_many_arguments)]
pub(crate) fn piece_material(
    title: &str,
    shown: &str,
    reduced: &kelve_core::trace::Reduced,
    piece: &[core::Part],
    (i, total): (usize, usize),
    account: Option<&Account>,
    (change, cut): (String, Option<String>),
    changed: Vec<kelve_core::debrief::Changed>,
    records: &[(i64, String)],
) -> Value {
    let requests: Vec<Value> = piece
        .iter()
        .map(|p| {
            let all = reduced.segments.get(p.segment);
            let whole = all.is_some_and(|s| s.from == p.from && s.to == p.to);
            let first = reduced.events.get(p.from).map_or(0, |e| e.n);
            let last = reduced
                .events
                .get(p.to.saturating_sub(1))
                .map_or(0, |e| e.n);
            let (first_s, last_s) = (first.to_string(), last.to_string());
            json!({
                "request": p.segment,
                "part": (!whole).then(|| format!("Part of this request: events {first} to {last}.")),
                "events": fence_with(
                    "trace",
                    &[("request", &p.segment.to_string()), ("from", &first_s), ("to", &last_s)],
                    &core::part_text(reduced, p),
                ),
            })
        })
        .collect();
    let events: Vec<Value> = piece
        .iter()
        .flat_map(|p| reduced.events.get(p.from..p.to).unwrap_or_default())
        .map(|e| json!({ "n": e.n, "kind": e.kind.name(), "line": e.line }))
        .collect();
    let records_text: Vec<String> = records
        .iter()
        .map(|(id, rule)| {
            if rule.trim().is_empty() {
                format!("{id}.")
            } else {
                format!("{id}. {}", rule.trim())
            }
        })
        .collect();
    json!({
        "work": { "title": title },
        "piece": (total > 1).then(|| format!("This is piece {} of {total} of the trace: answer for its requests only.", i + 1)),
        "requests": requests,
        "account": account.map(|a| fence("account", &core::account_text(a))),
        "change": fence_with("change", &[("shown", shown)], &change),
        "cut": cut,
        "records": (!records_text.is_empty()).then(|| fence("record", &records_text.join("\n"))),
        // kelve's own, to check the answer: never given to the model.
        "events": events,
        "changed": changed,
        "accountItems": account.map(|a| a.decisions.len()),
        "recordIds": records.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
    })
}

/// The events a piece's material gave, as kelve kept them beside it.
pub(crate) fn piece_events(material: &Value) -> Vec<Numbered> {
    events_of(material)
}

/// Whether kelve's model's answer about decisions is in the shape asked
/// for, and cites only what it was given: why not, in a sentence it can act
/// on.
pub(crate) fn shape(material: &Value, value: &Value) -> Result<(), String> {
    let events = events_of(material);
    let requests: Vec<usize> = material["requests"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["request"].as_u64().and_then(|n| usize::try_from(n).ok()))
        .collect();
    let changed: Vec<kelve_core::debrief::Changed> =
        serde_json::from_value(material["changed"].clone()).unwrap_or_default();
    let records: Vec<i64> =
        serde_json::from_value(material["recordIds"].clone()).unwrap_or_default();
    let account = material["accountItems"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok());
    let given = Given {
        requests: &requests,
        events: &events,
        changed: &changed,
        account,
        records: &records,
    };
    core::read_found(value, &given).map(|_| ())
}

/// Whether the agent's account is in its shape.
pub(crate) fn account_shape(value: &Value) -> Result<(), String> {
    core::read_account(value).map(|_| ())
}

/// Whether the questions written from a log are in their shape, and about
/// decisions in it the person hasn't corrected.
pub(crate) fn questions_shape(material: &Value, value: &Value) -> Result<(), String> {
    let askable: Vec<Askable> =
        serde_json::from_value(material["askable"].clone()).unwrap_or_default();
    core::read_questions(value, &askable).map(|_| ())
}

fn to_json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "[]".into())
}

/// Keeps the log, in one go: the debrief reads as ready with it.
async fn keep(
    app: &Shared,
    d: &Debrief,
    h: &Handover,
    log: &Log,
    facts: &Facts,
) -> pipeline::Result<()> {
    let stages: Vec<(String, &core::Stage)> = log
        .stages
        .iter()
        .map(|s| (s.kind.name().to_string(), s))
        .collect();
    let new_stages: Vec<store::NewStage<'_>> = stages
        .iter()
        .map(|(kind, s)| store::NewStage {
            segment: i64::try_from(s.segment).unwrap_or(0),
            kind,
            summary: &s.summary,
            from: i64::try_from(s.from).unwrap_or(0),
            to: i64::try_from(s.to).unwrap_or(0),
            calls: i64::from(s.calls),
            failed: i64::from(s.failed),
        })
        .collect();
    let kept: Vec<[String; 9]> = log
        .decisions
        .iter()
        .map(|x| {
            [
                match x.origin {
                    kelve_core::debrief::Origin::Said => "said".to_string(),
                    _ => "own".to_string(),
                },
                to_json(&x.lines),
                to_json(&x.over),
                to_json(&x.why_events),
                to_json(&x.events),
                to_json(&x.seen),
                to_json(&x.followed),
                to_json(&x.mismatches),
                String::new(),
            ]
        })
        .collect();
    let new: Vec<store::NewFound<'_>> = log
        .decisions
        .iter()
        .zip(&kept)
        .map(|(x, k)| store::NewFound {
            number: i64::try_from(x.number).unwrap_or(i64::MAX),
            title: &x.chose,
            origin: &k[0],
            lines: &k[1],
            over: &k[2],
            why: &x.why,
            why_source: x.why_source.name(),
            why_events: &k[3],
            decision_kind: x.kind.name(),
            events: &k[4],
            seen: &k[5],
            after: x.after.and_then(|a| i64::try_from(a).ok()),
            followed: &k[6],
            checked: x.checked.name(),
            mismatches: &k[7],
            from_record: x.record,
            segment: x.segment.and_then(|s| i64::try_from(s).ok()),
            place: x.events.iter().min().and_then(|p| i64::try_from(*p).ok()),
        })
        .collect();
    let title = if h.title.trim().is_empty() {
        "Your agent's work"
    } else {
        h.title.trim()
    };
    let mut tx = app.db.begin().await?;
    store::keep(&mut tx, d.id, title, &to_json(facts), &new_stages, &new).await?;
    tx.commit().await?;
    app.publish(kelve_core::views::ServerEvent::Debriefs);
    Ok(())
}

/// Asks kelve's model for the questions worth asking from the finished
/// log, or, once they're in, keeps them on their decisions: never one about
/// a decision the person corrected since.
async fn questions(app: &Shared, debrief: i64, handover: i64) -> pipeline::Result<Then> {
    let (rows, facts, h) = {
        let mut conn = app.db.acquire().await?;
        let rows = store::decisions(&mut conn, debrief).await?;
        let facts: Facts = store::facts(&mut conn, debrief)
            .await?
            .and_then(|f| serde_json::from_str(&f).ok())
            .unwrap_or_default();
        let h = handovers::get(&mut conn, handover).await?;
        (rows, facts, h)
    };
    let Some(h) = h else {
        return Ok(Then::Done);
    };
    if rows.is_empty() {
        return Ok(Then::Done);
    }
    let material = questions_material(app, debrief, &h, &rows, &facts).await?;
    let answer = agent::ask(
        app,
        &questions_key(debrief, handover),
        Ask {
            kind: QUESTIONS_FROM_LOG,
            about: format!(
                "Writing questions about {}",
                if h.title.is_empty() {
                    "the work"
                } else {
                    &h.title
                }
            ),
            opened: h.opened,
            material,
            schema: core::questions_schema(),
            priority: Priority::Now,
            follows: None,
        },
        resume(debrief, handover),
    )
    .await?;
    let Some(answer) = answer else {
        return Ok(Then::Done);
    };
    let asked: Questions = serde_json::from_value(answer.value).unwrap_or_default();
    // Read again: the person may have corrected one as they were written.
    let rows = {
        let mut conn = app.db.acquire().await?;
        store::decisions(&mut conn, debrief).await?
    };
    let kept: Vec<(i64, &str, &str)> = asked
        .questions
        .iter()
        .filter_map(|q| {
            let row = rows
                .iter()
                .find(|r| usize::try_from(r.number).ok() == Some(q.decision))?;
            (row.choice.as_deref() != Some("change")).then_some((
                row.id,
                q.question.trim(),
                q.worth.name(),
            ))
        })
        .collect();
    let cleaned: Vec<(i64, String, &str)> = kept
        .into_iter()
        .map(|(id, q, w)| {
            (
                id,
                kelve_core::text::clip(&kelve_core::redact::redact(q), core::QUESTION),
                w,
            )
        })
        .collect();
    let refs: Vec<(i64, &str, &str)> = cleaned
        .iter()
        .map(|(id, q, w)| (*id, q.as_str(), *w))
        .collect();
    {
        let mut conn = app.db.acquire().await?;
        store::set_questions(&mut conn, debrief, &refs).await?;
    }
    app.publish(kelve_core::views::ServerEvent::Debriefs);
    Ok(Then::Done)
}

/// What `questions_from_log@1` is given: the log, fenced; the project's own
/// files of instructions for agents; and decisions from the person's other
/// recent work. And, kelve's own, which decisions it may ask about.
async fn questions_material(
    app: &Shared,
    debrief: i64,
    h: &Handover,
    rows: &[store::Found],
    facts: &Facts,
) -> pipeline::Result<Value> {
    let log = log_of(rows, &stages_of(app, debrief).await?);
    let requests: Vec<(usize, Option<String>)> = facts
        .requests
        .iter()
        .map(|r| (r.segment, r.said.clone()))
        .collect();
    let calls: Vec<(usize, Option<String>)> = rows
        .iter()
        .filter_map(|r| {
            let n = usize::try_from(r.number).ok()?;
            match r.choice.as_deref() {
                Some("agree") => Some((n, None)),
                Some("change") => Some((n, Some(r.note.clone().unwrap_or_default()))),
                _ => None,
            }
        })
        .collect();
    let call_refs: Vec<(usize, Option<&str>)> =
        calls.iter().map(|(n, w)| (*n, w.as_deref())).collect();
    let mut log = log;
    log.mismatches = facts.mismatches.clone();
    let text = core::log_text(&requests, &log, &call_refs);
    let root = Path::new(&h.root).to_path_buf();
    let project: Vec<String> = crate::agent_loop::debrief::INSTRUCTIONS
        .iter()
        .filter_map(|rel| {
            crate::agent_loop::debrief::project_file(&root, rel).map(|t| {
                fence_with(
                    "project-file",
                    &[("file", rel)],
                    &kelve_core::text::clip(&t, PROJECT_FILE),
                )
            })
        })
        .collect();
    let earlier = {
        let mut conn = app.db.acquire().await?;
        store::earlier(&mut conn, debrief, EARLIER).await?
    };
    let earlier: Vec<String> = earlier
        .into_iter()
        .map(|(chose, kind)| {
            if kind.is_empty() {
                format!("- {chose}")
            } else {
                format!("- {chose} ({kind})")
            }
        })
        .collect();
    let askable: Vec<Askable> = rows
        .iter()
        .filter_map(|r| {
            Some(Askable {
                number: usize::try_from(r.number).ok()?,
                corrected: r.choice.as_deref() == Some("change"),
            })
        })
        .collect();
    Ok(json!({
        "work": { "title": h.title },
        "log": fence("log", &text),
        "projectFiles": (!project.is_empty()).then(|| project.join("\n")),
        "earlier": (!earlier.is_empty()).then(|| fence("earlier", &earlier.join("\n"))),
        // kelve's own, to check the answer: never given to the model.
        "askable": askable,
    }))
}

async fn stages_of(app: &Shared, debrief: i64) -> pipeline::Result<Vec<store::Stage>> {
    let mut conn = app.db.acquire().await?;
    Ok(store::stages(&mut conn, debrief).await?)
}

/// A log as kept, read back into its settled shape.
pub(crate) fn log_of(rows: &[store::Found], stages: &[store::Stage]) -> Log {
    let list = |s: &str| -> Vec<usize> { serde_json::from_str(s).unwrap_or_default() };
    Log {
        stages: stages
            .iter()
            .filter_map(|s| {
                Some(core::Stage {
                    segment: usize::try_from(s.segment).ok()?,
                    kind: core::StageKind::parse(&s.kind)?,
                    summary: s.summary.clone(),
                    from: usize::try_from(s.from_event).ok()?,
                    to: usize::try_from(s.to_event).ok()?,
                    calls: u32::try_from(s.calls).unwrap_or(0),
                    failed: u32::try_from(s.failed).unwrap_or(0),
                })
            })
            .collect(),
        decisions: rows
            .iter()
            .map(|r| core::Decision {
                number: usize::try_from(r.number).unwrap_or(0),
                segment: r.segment.and_then(|s| usize::try_from(s).ok()),
                chose: r.title.clone(),
                over: serde_json::from_str(&r.over).unwrap_or_default(),
                why: r.why.clone(),
                why_source: core::WhySource::parse(&r.why_source).unwrap_or(core::WhySource::None),
                why_events: list(&r.why_events),
                kind: core::DecisionKind::parse(&r.decision_kind)
                    .unwrap_or(core::DecisionKind::Approach),
                origin: match r.origin.as_str() {
                    "said" => kelve_core::debrief::Origin::Said,
                    "edit" => kelve_core::debrief::Origin::Edit,
                    _ => kelve_core::debrief::Origin::Own,
                },
                events: list(&r.events),
                seen: serde_json::from_str(&r.seen).unwrap_or_default(),
                after: r.after.and_then(|a| usize::try_from(a).ok()),
                followed: list(&r.followed),
                lines: serde_json::from_str(&r.lines).unwrap_or_default(),
                checked: core::Checked::parse(&r.checked).unwrap_or(core::Checked::TraceOnly),
                mismatches: serde_json::from_str(&r.mismatches).unwrap_or_default(),
                record: r.from_record,
            })
            .collect(),
        mismatches: Vec::new(),
    }
}

/// kelve's model couldn't find a log, twice: home and the log say so, and
/// it can be asked again.
pub(crate) async fn failed(app: &Shared, payload: &Value, why: &str) {
    let Some(id) = payload["debrief"].as_i64() else {
        return;
    };
    match app.db.acquire().await {
        Ok(mut conn) => {
            if let Err(e) = kelve_store::agent_loop::debrief_failed(&mut conn, id, why).await {
                tracing::warn!(error = %e, "couldn't keep that a log wasn't found");
            }
        }
        Err(e) => tracing::warn!(error = %e, "couldn't keep that a log wasn't found"),
    }
}

/// The agent's account won't come: the log is found without it, now.
pub(crate) async fn without_account(app: &Shared, payload: &Value) {
    let Some(id) = payload["debrief"].as_i64() else {
        return;
    };
    if let Err(e) = pipeline::add(
        app,
        v2jobs::DECISIONS,
        Some(&job_key(id)),
        payload.clone(),
        Utc::now(),
    )
    .await
    {
        tracing::warn!(error = %e, "couldn't go on finding a log without the agent's account");
    }
}
