//! The sandbox's tasks, for the person on this browser: the areas and
//! what's done, a task's page with their flow as they left it, what the
//! editor offers as they pause, keeping their flow as typed, a run of it,
//! their flow beside Standard's, where it parts from Standard's, and the
//! agent writing one alone.

use axum::Json;
use axum::extract::{Path as UrlPath, State};
use kelve_core::sandbox::{
    self, AreaView, BesideView, OfferIn, OfferView, PartsIn, PartsView, RunIn, RunView, TaskView,
};
use kelve_core::task::{Mode, Task};
use kelve_store::flows::{self, Whose};
use serde::{Deserialize, Serialize};

use crate::auth::Me;
use crate::content;
use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// The longest flow kelve reads: far more than any task needs.
const LONGEST: usize = 64 * 1024;

/// The character's name, for `{name}` in tasks' words.
async fn name(app: &Shared) -> ApiResult<String> {
    let mut conn = app.db.acquire().await?;
    Ok(kelve_store::persona::get(&mut conn).await?.name)
}

pub async fn areas(State(app): State<Shared>, _me: Me) -> ApiResult<Json<Vec<AreaView>>> {
    let done = {
        let mut conn = app.db.acquire().await?;
        let mut done = flows::done_tasks(&mut conn).await?;
        // "Who is Dot?" is done once the agent has a character.
        if !kelve_store::persona::get(&mut conn)
            .await?
            .character
            .is_empty()
        {
            done.extend(
                content::get()
                    .tasks
                    .iter()
                    .filter(|t| t.mode == Mode::Keys)
                    .map(|t| t.id.clone()),
            );
        }
        done
    };
    Ok(Json(sandbox::areas(
        content::get(),
        &name(&app).await?,
        &done,
    )))
}

pub async fn task(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<String>,
) -> ApiResult<Json<TaskView>> {
    let t = made(&id)?;
    let mut view = sandbox::task(content::get(), t, &name(&app).await?);
    let mut conn = app.db.acquire().await?;
    view.flow = if t.mode == Mode::Keys {
        // "Who is Dot?" is the character itself.
        Some(kelve_store::persona::get(&mut conn).await?.character).filter(|c| !c.is_empty())
    } else {
        flows::get(&mut conn, &id, Whose::You).await?
    };
    view.dot = flows::get(&mut conn, &id, Whose::Dot).await?;
    Ok(Json(view))
}

pub async fn offer(
    _me: Me,
    UrlPath(id): UrlPath<String>,
    Json(ask): Json<OfferIn>,
) -> ApiResult<Json<OfferView>> {
    let t = made(&id)?;
    readable(&ask.flow)?;
    Ok(Json(sandbox::offer_view(t, &ask)))
}

/// A flow, as typed.
#[derive(Debug, Deserialize)]
pub struct Typed {
    flow: String,
}

/// The most "Who is Dot?" holds, in characters.
pub const CHARACTER_LETTERS: usize = 4_000;

/// Keeps the person's flow as they typed it. "Who is Dot?" is kept as the
/// character, once anything in it is answered: with nothing answered, the
/// agent has no character.
pub async fn keep(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<String>,
    Json(typed): Json<Typed>,
) -> ApiResult<()> {
    let t = made(&id)?;
    readable(&typed.flow)?;
    let mut conn = app.db.acquire().await?;
    if t.mode != Mode::Keys {
        flows::put(&mut conn, &id, Whose::You, &typed.flow).await?;
        return Ok(());
    }
    if typed.flow.chars().count() > CHARACTER_LETTERS {
        return Err(ApiError::bad_request(format!(
            "Keep who it is to {CHARACTER_LETTERS} characters or fewer."
        )));
    }
    let answered = !kelve_core::character::answers(&typed.flow).is_empty();
    let text = if answered { typed.flow.trim_end() } else { "" };
    kelve_store::persona::set_character(&mut conn, text).await?;
    drop(conn);
    app.publish(kelve_core::views::ServerEvent::Persona);
    Ok(())
}

pub async fn run(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<String>,
    Json(ask): Json<RunIn>,
) -> ApiResult<Json<RunView>> {
    let t = runs(&id)?;
    readable(&ask.flow)?;
    if let Some(w) = &ask.whatif
        && !t.whatifs.iter().any(|x| &x.id == w)
    {
        return Err(ApiError::bad_request(
            "This task has no such what-if. Reload the page and try again.",
        ));
    }
    let run = crate::jobs::run_flow(&app, &id, &ask.flow, &sandbox::course(&ask)).await?;
    Ok(Json(sandbox::run_view(t, &ask, run)))
}

/// Their flow beside Standard's, lines matched. The flow comes in the
/// request's body, never its address, which a log or history might keep.
pub async fn beside(
    _me: Me,
    UrlPath(id): UrlPath<String>,
    Json(typed): Json<Typed>,
) -> ApiResult<Json<BesideView>> {
    let t = runs(&id)?;
    readable(&typed.flow)?;
    Ok(Json(BesideView {
        rows: sandbox::beside(t, &typed.flow),
    }))
}

/// Where their flow parts from Standard's, as kelve would learn from it,
/// and how far into its lessons it has got: asked as they write.
pub async fn parts(
    _me: Me,
    UrlPath(id): UrlPath<String>,
    Json(ask): Json<PartsIn>,
) -> ApiResult<Json<PartsView>> {
    let t = runs(&id)?;
    readable(&ask.flow)?;
    Ok(Json(sandbox::parts_view(t, &ask)))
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
    let t = runs(&id)?;
    if !t.alone {
        return Err(ApiError::bad_request(
            "This task is yours to write: open it, and write your flow.",
        ));
    }
    let flow = crate::jobs::alone(&app, &id).await?;
    Ok(Json(Written { flow }))
}

/// A task that's made, by its id.
fn made(id: &str) -> ApiResult<&'static Task> {
    content::get().task(id).ok_or_else(|| {
        ApiError::not_found("There's no such task. Choose one from the sandbox's areas.")
    })
}

/// A task with a flow that runs: not a file of prompts.
fn runs(id: &str) -> ApiResult<&'static Task> {
    let t = made(id)?;
    if t.mode == Mode::Keys {
        return Err(ApiError::bad_request(
            "This task is a file of prompts: it doesn't run, and has nothing to set beside.",
        ));
    }
    Ok(t)
}

fn readable(flow: &str) -> ApiResult<()> {
    if flow.len() > LONGEST {
        return Err(ApiError::bad_request(
            "That flow is too long for kelve to read. Take some lines out and try again.",
        ));
    }
    Ok(())
}
