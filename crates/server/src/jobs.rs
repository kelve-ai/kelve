//! kelve's model's jobs (`core::instructions`), as the app asks for them:
//! learning lines from a finished run (`learn_from_run`), a line from what
//! the person wrote instead (`instead`), when each line applies
//! (`situations`), drawing the agent (`look`), its lines in an episode
//! (`voice`), and its own flow for a task (`alone`).
//!
//! Each is called directly, while the person waits, and its answer checked
//! in code before anything is kept. With no key, it says so (`NeedsKey`):
//! the app, knowing there's none (`Me::has_key`), asks for one there and
//! asks again once it's given. Learning from a run that ended, and when
//! lines apply, wait in the store's small queue (`store::jobs`) until one
//! is given; after a failure, a job's tried again from there (`pipeline`).
//! Nothing else waits.

use axum::http::StatusCode;
use kelve_core::character::{self, Look, Voiced};
use kelve_core::instructions::{self as jobs, Alone, Situations};
use kelve_core::learn::{self, Answer, Have, Is, Item, Parting};
use kelve_core::line::{Line, Origin};
use kelve_core::views::{Learnt, LineView, ServerEvent};
use kelve_core::world::Course;
use kelve_store::flows::{self, Whose};
use kelve_store::{lines, persona as store};
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::model::{self, Job};
use crate::state::Shared;

/// Why a job gave nothing.
#[derive(Debug)]
pub enum JobError {
    /// No key for kelve's model: the job waits for one.
    NeedsKey,
    /// The model couldn't do it, in a full sentence: it's tried again.
    Failed(String),
    /// Anything else, as the API says it.
    Api(ApiError),
}

pub type JobResult<T> = Result<T, JobError>;

impl From<ApiError> for JobError {
    fn from(e: ApiError) -> Self {
        JobError::Api(e)
    }
}

impl From<kelve_store::Error> for JobError {
    fn from(e: kelve_store::Error) -> Self {
        JobError::Api(e.into())
    }
}

impl From<sqlx::Error> for JobError {
    fn from(e: sqlx::Error) -> Self {
        JobError::Api(e.into())
    }
}

impl From<model::Error> for JobError {
    fn from(e: model::Error) -> Self {
        match e {
            model::Error::NoKey => JobError::NeedsKey,
            other => JobError::Failed(other.to_string()),
        }
    }
}

impl From<JobError> for ApiError {
    /// No key is a 428 the app reads (`needsKey`), to ask for one there.
    fn from(e: JobError) -> Self {
        match e {
            JobError::NeedsKey => {
                ApiError::new(StatusCode::PRECONDITION_REQUIRED, model::NEEDS_KEY)
                    .with(json!({ "needsKey": true }))
            }
            JobError::Failed(said) => ApiError::new(StatusCode::BAD_GATEWAY, said),
            JobError::Api(e) => e,
        }
    }
}

/// The kinds of job that wait in the queue, by what they do.
pub const LEARN: &str = "learn";
pub const SITUATIONS: &str = "situations";
pub const INSTEAD: &str = "instead";
pub const LOOK: &str = "look";
pub const VOICE: &str = "voice";
pub const ALONE: &str = "alone";

/// How long a job that failed waits before it's tried again from the queue.
const AGAIN_AFTER: chrono::Duration = chrono::Duration::minutes(1);

/// The jobs that wait in the queue for a key: what no one may be there to
/// ask for again. The rest the app asks for again itself once a key is
/// given, so keeping them too would ask twice.
const WAIT_FOR_KEY: [&str; 2] = [LEARN, SITUATIONS];

/// Keeps a job that couldn't be done now in the queue: waiting for a key,
/// or to be tried again soon. One a key: a burst of asking makes one job.
async fn queue(app: &Shared, kind: &str, key: &str, payload: &Value, why: &JobError) {
    if matches!(why, JobError::NeedsKey) && !WAIT_FOR_KEY.contains(&kind) {
        return;
    }
    let Ok(mut conn) = app.db.acquire().await else {
        return;
    };
    let kept = match why {
        JobError::NeedsKey => kelve_store::jobs::add_for_key(&mut conn, kind, key, payload).await,
        JobError::Failed(_) => {
            kelve_store::jobs::add(
                &mut conn,
                kind,
                Some(key),
                payload,
                chrono::Utc::now() + AGAIN_AFTER,
            )
            .await
        }
        JobError::Api(_) => return,
    };
    match kept {
        Ok(()) => app.wake.notify_one(),
        Err(e) => {
            tracing::warn!(job = kind, error = %e, "couldn't keep a job of kelve's model's for later")
        }
    }
}

/// Runs a job now, and keeps it for later when it can't be done.
async fn now_or_later<T>(
    app: &Shared,
    kind: &str,
    key: &str,
    payload: Value,
    result: JobResult<T>,
) -> JobResult<T> {
    if let Err(e @ (JobError::NeedsKey | JobError::Failed(_))) = &result {
        queue(app, kind, key, &payload, e).await;
    }
    result
}

/// Runs a job the queue kept, as its kind says: what the pipeline does.
pub async fn run_queued(app: &Shared, kind: &str, payload: &Value) -> JobResult<()> {
    let text = |name: &str| payload[name].as_str().unwrap_or_default().to_string();
    match kind {
        LEARN => learning(app, &text("task")).await.map(|_| ()),
        SITUATIONS => {
            let ids: Vec<i64> = payload["lines"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_i64)
                .collect();
            applying(app, &ids).await
        }
        INSTEAD => instead_now(
            app,
            &text("session"),
            payload["seq"].as_i64().unwrap_or_default(),
            &text("wrote"),
        )
        .await
        .map(|_| ()),
        LOOK => drawing(app, &text("description")).await.map(|_| ()),
        VOICE => voicing(app, &text("episode")).await.map(|_| ()),
        ALONE => writing_alone(app, &text("task")).await.map(|_| ()),
        other => {
            tracing::warn!(
                job = other,
                "a job of kelve's model's it doesn't know; dropped"
            );
            Ok(())
        }
    }
}

// ---------------------------------------------------------------- the sandbox

/// Runs the person's flow for a task in its world, in a course, keeps the
/// flow as typed, and keeps the run when it reached its end: what was
/// learnt from comes from these. One in the main course that ended with no
/// key yet leaves learning from it waiting for one, which the app asks for
/// there. The run.
pub async fn run_flow(
    app: &Shared,
    task_id: &str,
    flow: &str,
    course: &Course,
) -> JobResult<kelve_core::world::Run> {
    let task = task(task_id)?;
    let run = kelve_core::world::run(task, flow, course);
    let mut conn = app.db.acquire().await?;
    flows::put(&mut conn, task_id, Whose::You, flow).await?;
    if run.done && run.stop.is_none() {
        flows::keep_run(
            &mut conn,
            task_id,
            flow,
            &serde_json::to_value(course).unwrap_or(Value::Null),
            &serde_json::to_value(&run).unwrap_or(Value::Null),
        )
        .await?;
        drop(conn);
        if course.whatif.is_none() && !model::ready(app).await {
            queue(
                app,
                LEARN,
                &learn_key(task_id),
                &learn_payload(task_id),
                &JobError::NeedsKey,
            )
            .await;
        }
    }
    Ok(run)
}

fn task(id: &str) -> JobResult<&'static kelve_core::task::Task> {
    crate::content::get()
        .task(id)
        .ok_or_else(|| JobError::Api(ApiError::not_found("kelve has no such task.")))
}

// ---------------------------------------------------------------- learn

/// Learns lines from a task's latest run that reached its end, where it
/// parted from Standard's: what was kept, replaced or merged. With no key,
/// `NeedsKey`, and it's done once one is given.
pub async fn learn_from_run(app: &Shared, task_id: &str) -> JobResult<Learnt> {
    let result = learning(app, task_id).await;
    now_or_later(
        app,
        LEARN,
        &learn_key(task_id),
        learn_payload(task_id),
        result,
    )
    .await
}

/// Learning from a task's run, as the queue keeps it: one a task.
fn learn_key(task_id: &str) -> String {
    format!("learn:{task_id}")
}

fn learn_payload(task_id: &str) -> Value {
    json!({ "task": task_id })
}

async fn learning(app: &Shared, task_id: &str) -> JobResult<Learnt> {
    let task = task(task_id)?;
    let _one = app.learning.lock().await;
    let mut conn = app.db.acquire().await?;
    let Some(run) = flows::latest_run(&mut conn, task_id).await? else {
        return Err(JobError::Api(ApiError::conflict(
            "Run this task to its end first: kelve learns from a run that finishes.",
        )));
    };
    let course: Course =
        serde_json::from_value(run.course.clone()).unwrap_or_else(|_| Course::main());
    let Some(found) = learn::partings(task, &run.flow, &course) else {
        return Err(JobError::Api(ApiError::conflict(
            "That run didn't reach its end, so there's nothing to learn from it. Run it to its last say.",
        )));
    };
    let mut learnt = Learnt {
        lines: Vec::new(),
        same: Vec::new(),
        replaced: Vec::new(),
        order: found.partings.iter().filter(|p| p.order).count(),
        left: 0,
    };
    let sent: Vec<&Parting> = found
        .partings
        .iter()
        .filter(|p| !p.order)
        .filter(|p| run.learnt_at.is_none() || run.unlearnt.contains(&p.number))
        .collect();
    if sent.is_empty() {
        flows::learnt(&mut conn, run.id, &[]).await?;
        return Ok(learnt);
    }
    let have = lines::live(&mut conn).await?;
    drop(conn);
    let flow = run.flow.clone();
    let check_sent: Vec<Parting> = sent.iter().map(|p| (*p).clone()).collect();
    let check_have = have.clone();
    let check = Box::new(move |v: &Value| {
        let answer: Answer = serde_json::from_value(v.clone())
            .map_err(|_| "Answer with answers: a list, one for each parting.".to_string())?;
        let sent: Vec<&Parting> = check_sent.iter().collect();
        learn::check(&answer, &sent, &check_have, &|p| {
            learn::context(task, &flow, p)
        })
    });
    let answered = model::ask(
        app,
        Job {
            name: jobs::LEARN,
            material: learn::material(task, &run.flow, &sent, &Have::of(&have)),
            check,
        },
    )
    .await;
    // What fits is kept; what failed twice is dropped, and its parting kept
    // to learn from later.
    let answer: Answer = match answered {
        Ok(v) => serde_json::from_value(v).unwrap_or_default(),
        Err(model::Error::Shape { value, .. }) => {
            tracing::info!(
                task = task_id,
                "some of what kelve's model learnt didn't fit, twice"
            );
            serde_json::from_value(value).unwrap_or_default()
        }
        Err(e) => return Err(e.into()),
    };
    let mut done: Vec<usize> = Vec::new();
    let mut new: Vec<i64> = Vec::new();
    // Never two lines on one cue, even from an answer that didn't fit.
    let mut cues: Vec<String> = Vec::new();
    let mut conn = app.db.acquire().await?;
    for item in &answer.answers {
        let Some(p) = sent.iter().find(|p| p.number == item.parting) else {
            continue;
        };
        let cue = item.parts.tidy().when;
        if done.contains(&p.number)
            || learn::check_item(item, &have, &learn::context(task, &run.flow, p)).is_err()
            || (item.is == Is::Line && cues.iter().any(|c| kelve_core::line::near_cue(c, &cue)))
        {
            continue;
        }
        if item.is == Is::Line {
            cues.push(cue);
        }
        done.push(p.number);
        match item.is {
            Is::Order => learnt.order += 1,
            Is::Same => {
                lines::merge(&mut conn, item.same, &p.said).await?;
                learnt.same.push(item.same);
            }
            Is::Line => {
                let line = line_of(
                    item,
                    p.said.clone(),
                    &task.area,
                    Origin::Task {
                        task: task_id.to_string(),
                        lines: p.lines.clone(),
                    },
                );
                let id = if item.replaces != 0 {
                    learnt.replaced.push(item.replaces);
                    lines::replace(&mut conn, item.replaces, &line).await?
                } else {
                    lines::keep(&mut conn, &line).await?
                };
                new.push(id);
            }
        }
    }
    let unlearnt: Vec<usize> = sent
        .iter()
        .map(|p| p.number)
        .filter(|n| !done.contains(n))
        .collect();
    learnt.left = unlearnt.len();
    flows::learnt(&mut conn, run.id, &unlearnt).await?;
    for id in &new {
        if let Some(l) = lines::one(&mut conn, *id).await? {
            learnt.lines.push(LineView::of(&l));
        }
    }
    drop(conn);
    app.publish(ServerEvent::Persona);
    // When each applies: tried now, and kept for later if it can't be.
    if !new.is_empty() {
        let _ = situations(app, &new).await;
    }
    Ok(learnt)
}

/// A line from the model's item, with the person's words and where it came
/// from. Only a real session has a last time: a made-up task never stands
/// in for one.
fn line_of(item: &Item, said: Vec<String>, area: &str, origin: Origin) -> Line {
    let mut line = Line::new(&item.parts);
    line.said = said;
    line.trait_ = item.trait_.trim().to_string();
    line.area = area.to_string();
    if matches!(origin, Origin::Session { .. }) {
        line.last = item.last.trim().to_string();
    }
    line.origin = origin;
    line
}

// ---------------------------------------------------------------- situations

/// Gives lines when they apply: their triggers and situations, for the
/// pipeline. Kept for later when it can't be done now.
pub async fn situations(app: &Shared, ids: &[i64]) -> JobResult<()> {
    let result = applying(app, ids).await;
    let key = format!(
        "situations:{}",
        ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
    );
    now_or_later(app, SITUATIONS, &key, json!({ "lines": ids }), result).await
}

async fn applying(app: &Shared, ids: &[i64]) -> JobResult<()> {
    let mut conn = app.db.acquire().await?;
    let mut sent: Vec<(i64, String)> = Vec::new();
    for id in ids {
        if let Some(l) = lines::one(&mut conn, *id).await? {
            sent.push((l.id, l.sentence));
        }
    }
    drop(conn);
    if sent.is_empty() {
        return Ok(());
    }
    let numbers: Vec<i64> = sent.iter().map(|(id, _)| *id).collect();
    let check_numbers = numbers.clone();
    let value = model::ask(
        app,
        Job {
            name: jobs::SITUATIONS,
            material: jobs::situations_material(&sent),
            check: Box::new(move |v| {
                serde_json::from_value::<Situations>(v.clone())
                    .map_err(|_| "Answer with lines: one for each line given.".to_string())?
                    .check(&check_numbers)
            }),
        },
    )
    .await?;
    let answer: Situations = serde_json::from_value(value).unwrap_or_default();
    let mut conn = app.db.acquire().await?;
    for a in &answer.lines {
        if numbers.contains(&a.line) {
            let situations: Vec<String> =
                a.situations.iter().map(|s| s.trim().to_string()).collect();
            lines::applies(&mut conn, a.line, &a.triggers(), &situations).await?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- instead

/// How many lines either side of the moment go with it.
const AROUND: i64 = 3;

/// A line from what the person wrote the agent should have done instead,
/// at one of its lines of a real session (`seq`, the line's number as the
/// log shows it): it's kept, or merged with one of theirs that says the
/// same. The one job that sends their real work, redacted.
pub async fn instead(app: &Shared, session: &str, seq: i64, wrote: &str) -> JobResult<LineView> {
    let result = instead_now(app, session, seq, wrote).await;
    now_or_later(
        app,
        INSTEAD,
        &format!("instead:{session}:{seq}"),
        json!({ "session": session, "seq": seq, "wrote": wrote }),
        result,
    )
    .await
}

async fn instead_now(app: &Shared, session: &str, seq: i64, wrote: &str) -> JobResult<LineView> {
    let wrote = wrote.trim();
    if wrote.is_empty() {
        return Err(JobError::Api(ApiError::bad_request(
            "Write what it should have done instead, then keep it.",
        )));
    }
    let _one = app.learning.lock().await;
    let Some((moment, around)) = crate::sessions::around(app, session, seq, AROUND).await? else {
        return Err(JobError::Api(ApiError::not_found(
            "Say what it should have done under one of its own lines, in a session that's still in the log.",
        )));
    };
    let mut conn = app.db.acquire().await?;
    let have = lines::live(&mut conn).await?;
    drop(conn);
    let cx = kelve_core::line::Context {
        allowed: format!("{wrote}\n{moment}\n{}", around.join("\n")),
        nouns: Vec::new(),
        reasons: vec![wrote.to_string()],
    };
    let check_have = have.clone();
    let check_cx = cx.clone();
    let value = model::ask(
        app,
        Job {
            name: jobs::INSTEAD,
            material: jobs::instead_material(&moment, &around, wrote, &Have::of(&have)),
            check: Box::new(move |v| {
                let item: Item = serde_json::from_value(v.clone())
                    .map_err(|_| "Answer with one line, in the shape given.".to_string())?;
                if item.is == Is::Order {
                    return Err("Answer with a line, or same.".into());
                }
                learn::check_item(&Item { parting: 0, ..item }, &check_have, &check_cx)
            }),
        },
    )
    .await?;
    let item: Item = serde_json::from_value(value).unwrap_or_default();
    let mut conn = app.db.acquire().await?;
    let id = match item.is {
        Is::Same => {
            lines::merge(&mut conn, item.same, &[wrote.to_string()]).await?;
            item.same
        }
        _ => {
            let line = line_of(
                &item,
                vec![wrote.to_string()],
                "coding",
                Origin::Session {
                    session: session.to_string(),
                    seq,
                },
            );
            if item.replaces != 0 {
                lines::replace(&mut conn, item.replaces, &line).await?
            } else {
                lines::keep(&mut conn, &line).await?
            }
        }
    };
    lines::instead(&mut conn, session, seq, id).await?;
    let Some(line) = lines::one(&mut conn, id).await? else {
        return Err(JobError::Api(ApiError::internal(
            "a line kept wasn't there",
        )));
    };
    drop(conn);
    app.publish(ServerEvent::Persona);
    if item.is != Is::Same {
        let _ = situations(app, &[id]).await;
    }
    Ok(LineView::of(&line))
}

// ---------------------------------------------------------------- the character

/// Draws the agent from the person's description, and keeps the look.
pub async fn look(app: &Shared, description: &str) -> JobResult<Look> {
    let result = drawing(app, description).await;
    now_or_later(
        app,
        LOOK,
        "look",
        json!({ "description": description }),
        result,
    )
    .await
}

async fn drawing(app: &Shared, description: &str) -> JobResult<Look> {
    let description = description.trim();
    if description.is_empty() {
        return Err(JobError::Api(ApiError::bad_request(
            "Say how it looks, in a few words, then draw it.",
        )));
    }
    let value = model::ask(
        app,
        Job {
            name: jobs::LOOK,
            material: character::look_material(description),
            check: Box::new(|v| {
                serde_json::from_value::<Look>(v.clone())
                    .map_err(|_| "Answer with rows, colours, eyeRow and eyeColumns.".to_string())?
                    .check()
            }),
        },
    )
    .await?;
    let look: Look =
        serde_json::from_value(value).map_err(|e| JobError::Api(ApiError::internal(e)))?;
    let mut conn = app.db.acquire().await?;
    store::set_look(&mut conn, description, Some(&look)).await?;
    app.publish(ServerEvent::Persona);
    Ok(look)
}

/// The agent's lines in an episode, in its voice, kept for the character
/// as it is now.
pub async fn voice(app: &Shared, episode: &str) -> JobResult<Voiced> {
    let result = voicing(app, episode).await;
    now_or_later(
        app,
        VOICE,
        &format!("voice:{episode}"),
        json!({ "episode": episode }),
        result,
    )
    .await
}

async fn voicing(app: &Shared, episode_id: &str) -> JobResult<Voiced> {
    let Some(episode) = crate::content::get().episode(episode_id) else {
        return Err(JobError::Api(ApiError::not_found(
            "kelve has no such episode.",
        )));
    };
    let mut conn = app.db.acquire().await?;
    let p = store::get(&mut conn).await?;
    let theirs = flows::theirs(&mut conn).await?;
    drop(conn);
    let texts: Vec<&str> = theirs.iter().map(String::as_str).collect();
    let value = model::ask(
        app,
        Job {
            name: jobs::VOICE,
            material: character::voice_material(
                &p.name,
                &p.character,
                &character::voice(&texts),
                episode,
            ),
            check: Box::new(|v| {
                serde_json::from_value::<Voiced>(v.clone())
                    .map_err(|_| "Answer with a line for each place it speaks.".to_string())?
                    .check()
            }),
        },
    )
    .await?;
    let voiced: Voiced = serde_json::from_value(value.clone()).unwrap_or_default();
    let mut conn = app.db.acquire().await?;
    flows::put_voice(&mut conn, episode_id, &value, p.character_at).await?;
    app.publish(ServerEvent::Persona);
    Ok(voiced)
}

/// The agent's own flow for a task it hasn't seen, from the persona's
/// lines and character, kept as its flow for the task.
pub async fn alone(app: &Shared, task_id: &str) -> JobResult<String> {
    let result = writing_alone(app, task_id).await;
    now_or_later(
        app,
        ALONE,
        &format!("alone:{task_id}"),
        json!({ "task": task_id }),
        result,
    )
    .await
}

async fn writing_alone(app: &Shared, task_id: &str) -> JobResult<String> {
    let task = task(task_id)?;
    let mut conn = app.db.acquire().await?;
    let p = store::get(&mut conn).await?;
    let have: Vec<String> = lines::live(&mut conn)
        .await?
        .into_iter()
        .map(|l| l.sentence)
        .collect();
    let paragraph = crate::persona::paragraph(&mut conn).await?;
    drop(conn);
    let value = model::ask(
        app,
        Job {
            name: jobs::ALONE,
            material: jobs::alone_material(task, &p.name, &have, &paragraph),
            check: Box::new(move |v| {
                serde_json::from_value::<Alone>(v.clone())
                    .map_err(|_| "Answer with flow: the flow, as text.".to_string())?
                    .check(task)
            }),
        },
    )
    .await?;
    let flow = serde_json::from_value::<Alone>(value)
        .unwrap_or_default()
        .flow;
    let mut conn = app.db.acquire().await?;
    flows::put(&mut conn, task_id, Whose::Dot, flow.trim()).await?;
    app.publish(ServerEvent::Persona);
    Ok(flow.trim().to_string())
}
