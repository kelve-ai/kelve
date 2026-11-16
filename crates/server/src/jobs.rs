//! kelve's model's jobs (`core::instructions`), as the app asks for them:
//! learning lines from the person's flow for a task (`learn_from_flow`), a line from what
//! the person wrote instead (`instead`), the moments each new or changed
//! line is matched on (`moments`), compiling the character (`character`),
//! drawing the agent (`look`), and its own flow for a task (`alone`).
//!
//! Learning, instead, the look and alone are called directly, while the
//! person waits, and each answer is checked in code before anything is
//! kept. With no key, they say so (`NeedsKey`): the app, knowing there's
//! none (`Me::has_key`), asks for one there and asks again once it's given.
//! Learning from a flow, the moments of each line, and the character, compiled a little after it's last changed, wait in the
//! store's small queue (`store::jobs`) until there's a key; after a
//! failure, a job's tried again from there (`pipeline`).

use axum::http::StatusCode;
use kelve_core::character::{self, CompileAnswer, KEYS_AT, Look};
use kelve_core::examples::{self, Sent};
use kelve_core::instructions::{self as jobs, Alone};
use kelve_core::learn::{self, Against, Answer, Fold, Have, Is, Item};
use kelve_core::line::Origin;
use kelve_core::matching::Owner;
use kelve_core::views::{KeptPart, Learnt, LeftPart, LineView, ServerEvent};
use kelve_core::world::Course;
use kelve_store::examples::Example;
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
pub const MOMENTS: &str = "moments";
pub const CHARACTER: &str = "character";
pub const INSTEAD: &str = "instead";
pub const LOOK: &str = "look";
pub const ALONE: &str = "alone";

/// How long a job that failed waits before it's tried again from the queue.
const AGAIN_AFTER: chrono::Duration = chrono::Duration::minutes(1);

/// How long after the character's file last changed it's compiled: it's
/// kept as it's typed.
const COMPILE_AFTER: chrono::Duration = chrono::Duration::seconds(20);

/// The jobs that wait in the queue for a key: what no one may be there to
/// ask for again. The rest the app asks for again itself once a key is
/// given, so keeping them too would ask twice.
const WAIT_FOR_KEY: [&str; 3] = [LEARN, MOMENTS, CHARACTER];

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

/// Puts a job in the queue to be done by itself, at `at`: one a key, a
/// later asking moving it on. Without a key, it waits for one there.
async fn later(
    app: &Shared,
    kind: &str,
    key: &str,
    payload: &Value,
    at: chrono::DateTime<chrono::Utc>,
) {
    let Ok(mut conn) = app.db.acquire().await else {
        return;
    };
    match kelve_store::jobs::add(&mut conn, kind, Some(key), payload, at).await {
        Ok(()) => app.wake.notify_one(),
        Err(e) => {
            tracing::warn!(job = kind, error = %e, "couldn't keep a job of kelve's model's for later")
        }
    }
}

/// Runs a job the queue kept, as its kind says: what the pipeline does.
pub async fn run_queued(app: &Shared, kind: &str, payload: &Value) -> JobResult<()> {
    let text = |name: &str| payload[name].as_str().unwrap_or_default().to_string();
    match kind {
        LEARN => learning(app, &text("task")).await.map(|_| ()),
        MOMENTS => writing_moments(app, payload["line"].as_i64().unwrap_or_default()).await,
        CHARACTER => compiling(app).await,
        INSTEAD => instead_now(
            app,
            &text("session"),
            payload["seq"].as_i64().unwrap_or_default(),
            &text("wrote"),
        )
        .await
        .map(|_| ()),
        LOOK => drawing(app, &text("description")).await.map(|_| ()),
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

/// Runs the person's flow for a task in its world, in a course, and keeps
/// the flow as typed. The run.
pub async fn run_flow(
    app: &Shared,
    task_id: &str,
    flow: &str,
    course: &Course,
) -> JobResult<kelve_core::world::Run> {
    let task = task(app, task_id).await?;
    let run = kelve_core::world::run(&task, flow, course);
    let mut conn = app.db.acquire().await?;
    flows::put(&mut conn, task_id, Whose::You, flow).await?;
    Ok(run)
}

/// A task, kelve's or the person's own, by its id.
async fn task(app: &Shared, id: &str) -> JobResult<std::sync::Arc<kelve_core::task::Task>> {
    crate::sandbox::task(app, id)
        .await?
        .ok_or_else(|| JobError::Api(ApiError::not_found("kelve has no such task.")))
}

// ---------------------------------------------------------------- learn

/// Learns lines from the person's flow for a task, as they last kept it,
/// when they ask: the behavioural parts kelve's model keeps, each folded
/// into the persona's lines, and what it left out. Whatever they wrote is
/// theirs: a flow needn't run, nor reach its end. With no key, `NeedsKey`,
/// and it's done once one is given.
pub async fn learn_from_flow(app: &Shared, task_id: &str) -> JobResult<Learnt> {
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

/// Learning from a task's flow, as the queue keeps it: one a task.
fn learn_key(task_id: &str) -> String {
    format!("learn:{task_id}")
}

fn learn_payload(task_id: &str) -> Value {
    json!({ "task": task_id })
}

async fn learning(app: &Shared, task_id: &str) -> JobResult<Learnt> {
    let task = task(app, task_id).await?;
    let _one = app.learning.lock().await;
    let mut conn = app.db.acquire().await?;
    let flow = flows::get(&mut conn, task_id, Whose::You)
        .await?
        .unwrap_or_default();
    // Nothing of theirs in the file the task opened with teaches nothing,
    // and the same flow again teaches what it did: the model isn't asked.
    if kelve_core::sandbox::changed(&task, &flow).is_empty() {
        return Ok(Learnt::default());
    }
    if let Some(l) = flows::learnt_from(&mut conn, task_id, &flow).await? {
        let before: Learnt = serde_json::from_value(l).unwrap_or_default();
        // Only while every line it made or said again is still theirs: one
        // taken out or replaced since, and it's learnt afresh.
        let mut live = true;
        for k in &before.kept {
            live &= lines::one(&mut conn, k.line)
                .await?
                .is_some_and(|l| l.state == kelve_core::line::State::Active);
        }
        if live {
            return Ok(before);
        }
    }
    let have = lines::live(&mut conn).await?;
    drop(conn);
    let parsed = kelve_core::flow::parse(&flow, &task.names());
    let check_have = have.clone();
    let check_flow = parsed.clone();
    let check_text = flow.clone();
    let check_task = task.clone();
    let theirs = learn::theirs(&task, &flow);
    let check_theirs = theirs.clone();
    let check = Box::new(move |v: &Value| {
        let answer: Answer = serde_json::from_value(v.clone())
            .map_err(|_| "Answer with kept and left: two lists, in the shape given.".to_string())?;
        learn::check(
            &answer,
            &check_have,
            &check_flow,
            Some(&check_theirs),
            &|i: &Item| learn::context(&check_task, &check_text, &i.lines),
        )
    });
    let answered = model::ask(
        app,
        Job {
            name: jobs::LEARN,
            material: learn::material(&task, &flow, &Have::of(&have)),
            check,
        },
    )
    .await;
    // What fits is kept; what failed twice is dropped.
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
    let mut learnt = Learnt::default();
    let mut new: Vec<i64> = Vec::new();
    // Never two lines on one cue, even from an answer that didn't fit.
    let mut made: Vec<(String, Vec<kelve_core::moments::Moment>)> = Vec::new();
    let against = Against {
        have: &have,
        flow: Some(&parsed),
        theirs: Some(&theirs),
        at: None,
    };
    let mut conn = app.db.acquire().await?;
    for item in &answer.kept {
        let cx = learn::context(&task, &flow, &item.lines);
        let at = learn::compiled(&item.moments).unwrap_or_default();
        let cue = item.parts.tidy().when;
        let twice = item.is != Is::Same
            && made
                .iter()
                .any(|(c, m)| learn::one_cue((c, m), (&cue, &at), false));
        if let Err(why) = learn::check_item(item, &cx, &against) {
            tracing::info!(task = task_id, lines = ?item.lines, why = %why, "a part kelve's model kept failed its checks twice; dropped");
            learnt.dropped += 1;
            continue;
        }
        if twice {
            learnt.dropped += 1;
            continue;
        }
        if item.is != Is::Same {
            made.push((cue, at));
        }
        let origin = Origin::Task {
            task: task_id.to_string(),
            lines: item.lines.clone(),
            // A task of their own may go; kelve's own are named as built in.
            title: if kelve_core::tree::own(task_id) {
                task.title.clone()
            } else {
                String::new()
            },
        };
        let said = learn::said(&parsed, &item.lines);
        let line = apply(
            &mut conn,
            learn::fold(item, said, &task.area, origin),
            &mut learnt,
        )
        .await?;
        if line != 0 {
            if item.is != Is::Same {
                new.push(line);
            }
            learnt.kept.push(KeptPart {
                lines: item.lines.clone(),
                line,
            });
        }
    }
    learnt.left = answer
        .left
        .iter()
        .filter(|l| !l.lines.is_empty() && !l.what.trim().is_empty())
        .map(|l| LeftPart {
            lines: l.lines.clone(),
            what: l.what.trim().to_string(),
        })
        .collect();
    for id in &new {
        if let Some(l) = lines::one(&mut conn, *id).await? {
            learnt.lines.push(LineView::of(&l));
        }
    }
    flows::learnt(
        &mut conn,
        task_id,
        &flow,
        &serde_json::to_value(&learnt).unwrap_or_default(),
    )
    .await?;
    drop(conn);
    app.publish(ServerEvent::Persona);
    moments(app, &new).await;
    Ok(learnt)
}

/// Folds a part into the persona's lines, as `core::learn::fold` says:
/// the line it made or said again, or 0 when the line it names isn't
/// there to say again.
async fn apply(conn: &mut kelve_store::Conn, fold: Fold, learnt: &mut Learnt) -> JobResult<i64> {
    Ok(match fold {
        Fold::Keep(line) => lines::keep(conn, &line).await?,
        Fold::Reinforce { id, said } => {
            if lines::one(conn, id).await?.is_none() {
                return Ok(0);
            }
            lines::merge(conn, id, &said).await?;
            learnt.same.push(id);
            id
        }
        Fold::Replace { id, line } => {
            learnt.replaced.push(id);
            lines::replace(conn, id, &line).await?
        }
    })
}

// ---------------------------------------------------------------- moments

/// Writes the moments each line is matched on by meaning, in the queue,
/// one job a line: they're given meanwhile by their situations and
/// sentence.
pub async fn moments(app: &Shared, ids: &[i64]) {
    for id in ids {
        later(
            app,
            MOMENTS,
            &format!("moments:{id}"),
            &json!({ "line": id }),
            chrono::Utc::now(),
        )
        .await;
    }
}

/// Every active line with no moments written for it yet gets them: those
/// kept before kelve wrote them. Once, as kelve starts.
pub async fn moments_for_older_lines(app: &Shared) -> JobResult<usize> {
    let mut conn = app.db.acquire().await?;
    let ids = lines::without_examples(&mut conn).await?;
    drop(conn);
    moments(app, &ids).await;
    Ok(ids.len())
}

async fn writing_moments(app: &Shared, id: i64) -> JobResult<()> {
    let mut conn = app.db.acquire().await?;
    let Some(line) = lines::one(&mut conn, id)
        .await?
        .filter(|l| l.state == kelve_core::line::State::Active)
    else {
        return Ok(());
    };
    drop(conn);
    let avoid = match &line.origin {
        Origin::Task { task, .. } => crate::sandbox::task(app, task)
            .await?
            .map(|t| learn::nouns(&t))
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let sent = vec![Sent { line, avoid }];
    let check_sent = sent.clone();
    let value = model::ask(
        app,
        Job {
            name: jobs::MOMENTS,
            material: examples::material(&sent),
            check: Box::new(move |v| {
                serde_json::from_value::<examples::Answer>(v.clone())
                    .map_err(|_| "Answer with lines: one for each line given.".to_string())?
                    .check(&check_sent)
            }),
        },
    )
    .await?;
    let answer: examples::Answer = serde_json::from_value(value).unwrap_or_default();
    let Some(a) = answer.lines.iter().find(|a| a.line == id) else {
        return Ok(());
    };
    let situations: Vec<String> = a.situations.iter().map(|s| s.trim().to_string()).collect();
    let mut conn = app.db.acquire().await?;
    lines::situations(&mut conn, id, &situations).await?;
    crate::matching::keep(&mut conn, &Owner::Line(id), &stored(&a.fires, &a.not)).await?;
    Ok(())
}

/// Examples as the store keeps them.
fn stored(fires: &[examples::Voiced], not: &[examples::Voiced]) -> Vec<Example> {
    examples::kept(fires, not)
        .into_iter()
        .map(|(kind, voice, text)| Example { kind, voice, text })
        .collect()
}

// ---------------------------------------------------------------- instead

/// How many lines either side of the moment go with it.
const AROUND: i64 = 3;

/// A line from what the person wrote the agent should have done instead,
/// at one of its lines of a real session (`seq`, the line's number as the
/// log shows it): folded into the persona's lines as a part from a flow
/// is. The one job that sends their real work, redacted.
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
    let Some(at) = crate::sessions::around(app, session, seq, AROUND).await? else {
        return Err(JobError::Api(ApiError::not_found(
            "Say what it should have done under one of its own lines, in a session that's still in the log.",
        )));
    };
    let mut conn = app.db.acquire().await?;
    let have = lines::live(&mut conn).await?;
    drop(conn);
    let cx = kelve_core::line::Context {
        allowed: format!("{wrote}\n{}\n{}", at.moment, at.around.join("\n")),
        nouns: Vec::new(),
        reasons: vec![wrote.to_string()],
    };
    let check_have = have.clone();
    let check_cx = cx.clone();
    let check_at = at.moments.clone();
    let value = model::ask(
        app,
        Job {
            name: jobs::INSTEAD,
            material: jobs::instead_material(
                &at.moment,
                &at.around,
                &at.moments,
                wrote,
                &Have::of(&have),
            ),
            check: Box::new(move |v| {
                let item: Item = serde_json::from_value(v.clone())
                    .map_err(|_| "Answer with one part, in the shape given.".to_string())?;
                learn::check_item(
                    &Item {
                        lines: Vec::new(),
                        ..item
                    },
                    &check_cx,
                    &Against {
                        have: &check_have,
                        flow: None,
                        theirs: None,
                        at: Some(&check_at),
                    },
                )
            }),
        },
    )
    .await?;
    let item: Item = Item {
        lines: Vec::new(),
        ..serde_json::from_value(value).unwrap_or_default()
    };
    let origin = Origin::Session {
        session: session.to_string(),
        seq,
    };
    let mut conn = app.db.acquire().await?;
    let mut learnt = Learnt::default();
    let fold = learn::fold(
        &item,
        vec![wrote.to_string()],
        kelve_core::line::LOG,
        origin,
    );
    let id = apply(&mut conn, fold, &mut learnt).await?;
    lines::instead(&mut conn, session, seq, id).await?;
    let Some(line) = lines::one(&mut conn, id).await? else {
        return Err(JobError::Api(ApiError::internal(
            "a line kept wasn't there",
        )));
    };
    drop(conn);
    app.publish(ServerEvent::Persona);
    if item.is != Is::Same {
        moments(app, &[id]).await;
    }
    Ok(LineView::of(&line))
}

// ---------------------------------------------------------------- the character

/// Compiles the character a little after the person last changed its
/// file: in the queue, so a burst of typing makes one job.
pub async fn compile_soon(app: &Shared) {
    later(
        app,
        CHARACTER,
        CHARACTER,
        &json!({}),
        chrono::Utc::now() + COMPILE_AFTER,
    )
    .await;
}

/// Compiles the character from the file as it is now: its core and
/// phrases kept with the persona, and for the keys found by words, the
/// moments they're matched on. Nothing is asked when the file is as it was
/// compiled; with nothing in it, what was compiled goes.
async fn compiling(app: &Shared) -> JobResult<()> {
    let mut conn = app.db.acquire().await?;
    let p = store::get(&mut conn).await?;
    drop(conn);
    let file = p.character.clone();
    if character::answers(&file).is_empty() {
        let mut conn = app.db.acquire().await?;
        if p.compiled.is_some() {
            store::set_compiled(&mut conn, None).await?;
        }
        for k in KEYS_AT.iter().filter(|k| k.by_words) {
            crate::matching::keep(&mut conn, &Owner::Character(k.key.into()), &[]).await?;
        }
        return Ok(());
    }
    if p.compiled.as_ref().is_some_and(|c| c.from == file) {
        return Ok(());
    }
    let check_file = file.clone();
    let value = model::ask(
        app,
        Job {
            name: jobs::CHARACTER,
            material: character::compile_material(&file),
            check: Box::new(move |v| {
                serde_json::from_value::<CompileAnswer>(v.clone())
                    .map_err(|_| "Answer with core and keys, in the shape given.".to_string())?
                    .check(&check_file)
            }),
        },
    )
    .await?;
    let answer: CompileAnswer = serde_json::from_value(value).unwrap_or_default();
    let mut conn = app.db.acquire().await?;
    store::set_compiled(&mut conn, Some(&answer.compiled(&file))).await?;
    for k in KEYS_AT.iter().filter(|k| k.by_words) {
        let given = answer
            .keys
            .iter()
            .find(|a| character::key_at(&a.key).is_some_and(|at| at.key == k.key));
        let kept = given.map_or_else(Vec::new, |a| stored(&a.fires, &a.not));
        crate::matching::keep(&mut conn, &Owner::Character(k.key.into()), &kept).await?;
    }
    drop(conn);
    app.publish(ServerEvent::Persona);
    Ok(())
}

// ---------------------------------------------------------------- the look, and alone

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
    let task = task(app, task_id).await?;
    let mut conn = app.db.acquire().await?;
    let p = store::get(&mut conn).await?;
    let have: Vec<String> = lines::live(&mut conn)
        .await?
        .into_iter()
        .map(|l| l.sentence)
        .collect();
    let paragraph = crate::persona::spoken(&mut conn).await?.core;
    drop(conn);
    let value = model::ask(
        app,
        Job {
            name: jobs::ALONE,
            material: jobs::alone_material(&task, &p.name, &have, &paragraph),
            check: Box::new({
                let task = task.clone();
                move |v| {
                    serde_json::from_value::<Alone>(v.clone())
                        .map_err(|_| "Answer with flow: the flow, as text.".to_string())?
                        .check(&task)
                }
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
