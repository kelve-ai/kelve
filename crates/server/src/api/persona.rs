//! The persona, learning from a run, and drawing a new look: only the
//! person. Its name, its character and taking a line out are kept at once;
//! learning and drawing need the key for kelve's model, and with none,
//! kelve says so (`needsKey`), and does it once one is given.

use axum::Json;
use axum::extract::{Path, State};
use kelve_core::character::Look;
use kelve_core::views::{CharacterIn, Learnt, LookBack, NameIn, PersonaView, ServerEvent};
use kelve_store::{lines, persona as store};
use serde::Deserialize;

use crate::auth::Me;
use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// The persona: its name, the agents it's on in, its look, its character,
/// its lines by area, and what a session starts with.
pub async fn get(State(app): State<Shared>, _me: Me) -> ApiResult<Json<PersonaView>> {
    Ok(Json(crate::persona::view(&app).await?))
}

/// Learns lines from the task's latest run that reached its end.
pub async fn learn(
    State(app): State<Shared>,
    _me: Me,
    Path(task): Path<String>,
) -> ApiResult<Json<Learnt>> {
    Ok(Json(crate::jobs::learn_from_run(&app, &task).await?))
}

/// What the person says the agent looks like.
#[derive(Debug, Deserialize)]
pub struct Described {
    pub description: String,
}

/// Draws the agent from their description, and keeps the look.
pub async fn look(
    State(app): State<Shared>,
    _me: Me,
    Json(d): Json<Described>,
) -> ApiResult<Json<Look>> {
    Ok(Json(crate::jobs::look(&app, &d.description).await?))
}

/// The persona changed: the page that's open shows it, and what it is now.
async fn changed(app: &Shared) -> ApiResult<Json<PersonaView>> {
    app.publish(ServerEvent::Persona);
    Ok(Json(crate::persona::view(app).await?))
}

/// Puts back the look it had before one was tried on.
pub async fn put_back(
    State(app): State<Shared>,
    _me: Me,
    Json(back): Json<LookBack>,
) -> ApiResult<Json<PersonaView>> {
    if let Some(look) = &back.look {
        look.check().map_err(|_| {
            ApiError::bad_request("That look can't be drawn. Draw a new one instead.")
        })?;
    }
    let mut conn = app.db.acquire().await?;
    store::set_look(&mut conn, back.described.trim(), back.look.as_ref()).await?;
    drop(conn);
    changed(&app).await
}

/// The most letters a name has.
pub const NAME_LETTERS: usize = 24;

/// Gives the agent a name of their choosing.
pub async fn name(
    State(app): State<Shared>,
    _me: Me,
    Json(n): Json<NameIn>,
) -> ApiResult<Json<PersonaView>> {
    let name = n.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > NAME_LETTERS || name.chars().any(char::is_control)
    {
        return Err(ApiError::bad_request(format!(
            "Give it a name of 1 to {NAME_LETTERS} letters."
        )));
    }
    let mut conn = app.db.acquire().await?;
    store::set_name(&mut conn, &name).await?;
    drop(conn);
    changed(&app).await
}

/// The most "Who is Dot?" holds, in characters.
pub const CHARACTER_LETTERS: usize = 4_000;

/// Keeps "Who is Dot?" as they wrote it.
pub async fn character(
    State(app): State<Shared>,
    _me: Me,
    Json(c): Json<CharacterIn>,
) -> ApiResult<Json<PersonaView>> {
    if c.text.chars().count() > CHARACTER_LETTERS {
        return Err(ApiError::bad_request(format!(
            "Keep who it is to {CHARACTER_LETTERS} characters or fewer."
        )));
    }
    let mut conn = app.db.acquire().await?;
    store::set_character(&mut conn, c.text.trim_end()).await?;
    drop(conn);
    changed(&app).await
}

/// Takes a line out: it's never given again.
pub async fn remove(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<i64>,
) -> ApiResult<Json<PersonaView>> {
    let mut conn = app.db.acquire().await?;
    if !lines::remove(&mut conn, id).await? {
        return Err(ApiError::not_found("That line isn't there any more."));
    }
    drop(conn);
    changed(&app).await
}
