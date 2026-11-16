//! The sandbox's tasks, kelve's own and the person's, for the person on
//! this browser: the tree by areas, a task's page with their flow as they left it, what the
//! editor offers as they pause, keeping their flow as typed, a run of it,
//! their flow beside Standard Co.'s, the lines they've changed from the file
//! it opened with, and the agent writing one alone.

use axum::Json;
use axum::extract::{Path as UrlPath, State};
use kelve_core::sandbox::{
    self, AreaView, BesideView, ChangedView, FlowIn, OfferIn, OfferView, RunIn, RunView, TaskView,
};
use kelve_store::flows::{self, Whose};
use serde::{Deserialize, Serialize};

use crate::auth::Me;
use crate::error::{ApiError, ApiResult};
use crate::sandbox::{self as tree, made};
use crate::state::Shared;

/// The longest flow kelve reads: far more than any task needs.
const LONGEST: usize = 64 * 1024;

/// The character's name, for `{name}` in tasks' words.
async fn name(app: &Shared) -> ApiResult<String> {
    let mut conn = app.db.acquire().await?;
    Ok(kelve_store::persona::get(&mut conn).await?.name)
}

/// The sandbox's tree by areas, as the explorer lists it.
pub async fn areas(State(app): State<Shared>, _me: Me) -> ApiResult<Json<Vec<AreaView>>> {
    let nodes = tree::tree(&app).await?;
    let tasks = tree::tasks(&app, &nodes).await?;
    let shown = kelve_core::tree::shown(&nodes, &|id| tasks.get(id).map(|t| t.title.clone()));
    Ok(Json(sandbox::areas(&shown, &tasks, &name(&app).await?)))
}

pub async fn task(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<String>,
) -> ApiResult<Json<TaskView>> {
    let t = made(&app, &id).await?;
    let nodes = tree::tree(&app).await?;
    let shown = kelve_core::tree::shown(&nodes, &|x| (x == id).then(|| t.title.clone()));
    let mut view = sandbox::task(&t, &name(&app).await?, &shown);
    let mut conn = app.db.acquire().await?;
    view.flow = flows::get(&mut conn, &id, Whose::You).await?;
    view.dot = flows::get(&mut conn, &id, Whose::Dot).await?;
    Ok(Json(view))
}

pub async fn offer(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<String>,
    Json(ask): Json<OfferIn>,
) -> ApiResult<Json<OfferView>> {
    let t = made(&app, &id).await?;
    readable(&ask.flow)?;
    Ok(Json(sandbox::offer_view(&t, &ask)))
}

/// A flow, as typed.
#[derive(Debug, Deserialize)]
pub struct Typed {
    flow: String,
}

/// Keeps the person's flow as they typed it.
pub async fn keep(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<String>,
    Json(typed): Json<Typed>,
) -> ApiResult<()> {
    made(&app, &id).await?;
    readable(&typed.flow)?;
    let mut conn = app.db.acquire().await?;
    flows::put(&mut conn, &id, Whose::You, &typed.flow).await?;
    Ok(())
}

pub async fn run(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<String>,
    Json(ask): Json<RunIn>,
) -> ApiResult<Json<RunView>> {
    let t = made(&app, &id).await?;
    readable(&ask.flow)?;
    if let Some(w) = &ask.whatif
        && !t.whatifs.iter().any(|x| &x.id == w)
    {
        return Err(ApiError::bad_request(
            "This task has no such what-if. Reload the page and try again.",
        ));
    }
    let run = crate::jobs::run_flow(&app, &id, &ask.flow, &sandbox::course(&ask)).await?;
    Ok(Json(sandbox::run_view(&t, &ask, run)))
}

/// Their flow beside Standard Co.'s, lines matched. The flow comes in the
/// request's body, never its address, which a log or history might keep.
pub async fn beside(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<String>,
    Json(typed): Json<Typed>,
) -> ApiResult<Json<BesideView>> {
    let t = made(&app, &id).await?;
    readable(&typed.flow)?;
    Ok(Json(BesideView {
        rows: sandbox::beside(&t, &typed.flow),
    }))
}

/// The lines of their flow changed from the file it opened with, and how
/// far into its lessons it has got: asked as they write.
pub async fn changed(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<String>,
    Json(ask): Json<FlowIn>,
) -> ApiResult<Json<ChangedView>> {
    let t = made(&app, &id).await?;
    readable(&ask.flow)?;
    Ok(Json(sandbox::changed_view(&t, &ask)))
}

/// The agent's own flow for a task it hasn't seen.
#[derive(Debug, Serialize)]
pub struct Written {
    flow: String,
}

/// The agent writes a task alone, from what it's learnt, on the person's
/// key: with none, kelve says so (`needsKey`).
pub async fn alone(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<String>,
) -> ApiResult<Json<Written>> {
    let t = made(&app, &id).await?;
    if !t.alone {
        return Err(ApiError::bad_request(
            "This task is yours to write: open it, and write your flow.",
        ));
    }
    let flow = crate::jobs::alone(&app, &id).await?;
    Ok(Json(Written { flow }))
}

fn readable(flow: &str) -> ApiResult<()> {
    if flow.len() > LONGEST {
        return Err(ApiError::bad_request(
            "That flow is too long for kelve to read. Take some lines out and try again.",
        ));
    }
    Ok(())
}

/// What the task's flow, as kept, taught: "What Pip learnt".
pub async fn learnt(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<String>,
) -> ApiResult<Json<kelve_core::views::LearntView>> {
    made(&app, &id).await?;
    Ok(Json(crate::tries::learnt(&app, &id).await?))
}

/// Starts Try it on a task (learning from its flow first), or Compare with
/// standard: the page follows it as each part is ready.
pub async fn try_it(
    State(app): State<Shared>,
    _me: Me,
    Json(ask): Json<kelve_core::views::TryIn>,
) -> ApiResult<Json<kelve_core::views::TryView>> {
    Ok(Json(crate::tries::start(&app, ask).await?))
}

/// A try, as it stands.
pub async fn a_try(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<String>,
) -> ApiResult<Json<kelve_core::views::TryView>> {
    if !kelve_core::tries::valid_id(&id) {
        return Err(ApiError::not_found("That try isn't kept any more."));
    }
    Ok(Json(crate::tries::get(&app, &id).await?))
}
