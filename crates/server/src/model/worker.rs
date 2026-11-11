//! Does kelve's own jobs with its model: takes each kept job of a kind in
//! `OWN` as it's kept, asks the model with the job's instructions, material
//! and shape check, and hands the answer in as the person's agent would
//! (`agent::keep`), so the work that asked for it runs again with it. With
//! no key, or past the day's limit, the jobs wait, and Settings and home
//! say why.

use std::time::Duration;

use kelve_core::views::ServerEvent;
use serde_json::Value;

use super::{Error, Job, KELVE, Shape};
use crate::agent::{self, HandedIn};
use crate::state::Shared;

/// How long the worker waits, with nothing to do or after something went
/// wrong, before it looks again, unless it's woken first.
const IDLE: Duration = Duration::from_secs(60);

/// How many of kelve's own jobs its model does at once: a hand-over's
/// pieces side by side, within what providers allow a key.
pub const SIDE_BY_SIDE: usize = 3;

/// Does kelve's own jobs until kelve stops.
pub async fn work(app: &Shared) {
    loop {
        if app.is_stopping() {
            return;
        }
        match run_once(app).await {
            Ok(Some(_)) => continue,
            Ok(None) => {}
            Err(e) => {
                tracing::info!(error = %e, "kelve's model couldn't do a job; it waits");
                if let Error::Stopped(said) = e {
                    app.model.said(Some(said));
                }
                app.publish(ServerEvent::Settings);
            }
        }
        tokio::select! {
            () = app.model.wake.notified() => {},
            () = tokio::time::sleep(IDLE) => {},
            () = app.stopped() => return,
        }
    }
}

/// Does the next of kelve's own jobs, if one waits and kelve's model can:
/// what became of its answer, or None when there was nothing to do. A job
/// it couldn't do now waits again; one it answered in a shape kelve can't
/// take goes the way an agent's would.
pub async fn run_once(app: &Shared) -> Result<Option<HandedIn>, Error> {
    if !super::ready(app).await || super::over_limit(app).await? {
        return Ok(None);
    }
    let row = {
        let mut conn = app.db.acquire().await?;
        kelve_store::asks::take_own(&mut conn, KELVE).await?
    };
    let Some(row) = row else {
        return Ok(None);
    };
    // Another worker takes the next job, while this one does its own.
    app.model.wake.notify_one();
    crate::agent_loop::taken(app, &row).await;
    app.publish(ServerEvent::Asks);
    let Some(instructions) = agent::instructions(&row.kind) else {
        tracing::warn!(kind = %row.kind, "no instructions for one of kelve's own jobs");
        release(app, row.id).await;
        return Err(Error::Stopped(
            "Something went wrong inside kelve. It tries again soon.".into(),
        ));
    };
    let material: Value = serde_json::from_str(&row.material).unwrap_or(Value::Null);
    let schema: Value = serde_json::from_str(&row.schema).unwrap_or(Value::Null);
    let (kind, whole, tries) = (row.kind.clone(), material.clone(), row.tries);
    let job = Job {
        kind: instructions.id(),
        instructions: instructions.text,
        material: agent::given(&row.kind, material),
        shape: Shape {
            schema,
            check: Some(Box::new(move |v: &Value| {
                agent::shape(&kind, &whole, v, tries)
            })),
        },
    };
    let (value, model, cost) = match super::ask(app, job).await {
        Ok(answer) => (
            answer.value,
            Some(answer.model),
            (answer.tokens_in, answer.tokens_out),
        ),
        // What didn't fit goes the way an agent's would: told, and the job
        // put aside after a second time.
        Err(Error::Shape {
            value,
            tokens_in,
            tokens_out,
            ..
        }) => (value, None, (tokens_in, tokens_out)),
        Err(e) => {
            release(app, row.id).await;
            return Err(e);
        }
    };
    // What it cost, on the job, for what a piece of work's log took.
    {
        let mut conn = app.db.acquire().await?;
        kelve_store::asks::cost(&mut conn, row.id, cost.0, cost.1).await?;
    }
    let handed = agent::keep(app, &row, value, model.as_deref(), KELVE).await?;
    if handed == HandedIn::Yes {
        app.model.said(None);
    }
    Ok(Some(handed))
}

/// Lets go of a job kelve's model took and couldn't do now.
async fn release(app: &Shared, id: i64) {
    let released = match app.db.acquire().await {
        Ok(mut conn) => kelve_store::asks::release(&mut conn, id)
            .await
            .map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    if let Err(e) = released {
        tracing::warn!(error = %e, "couldn't let go of one of kelve's own jobs");
    }
    app.publish(ServerEvent::Asks);
}
