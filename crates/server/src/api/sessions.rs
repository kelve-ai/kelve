//! The log: the agent's sessions, one read as a flow, and what the person
//! says it should have done instead at one of its lines, with what's
//! offered as they write it. Only the person.
//! Instead needs the key for kelve's model; with none, kelve says so
//! (`needsKey`), and the app asks for one, then for instead again.

use axum::Json;
use axum::extract::{Path, State};
use kelve_core::views::{
    InsteadIn, InsteadOffer, InsteadOfferIn, LineView, SessionRow, SessionView,
};

use crate::auth::Me;
use crate::error::ApiResult;
use crate::state::Shared;

pub async fn list(State(app): State<Shared>, _me: Me) -> ApiResult<Json<Vec<SessionRow>>> {
    Ok(Json(crate::sessions::list(&app).await?))
}

pub async fn one(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<String>,
) -> ApiResult<Json<SessionView>> {
    Ok(Json(crate::sessions::one(&app, &id).await?))
}

/// Keeps a line from what they wrote it should have done instead: the line.
pub async fn instead(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<String>,
    Json(i): Json<InsteadIn>,
) -> ApiResult<Json<LineView>> {
    let kept = crate::jobs::instead(&app, &id, i64::from(i.line), &i.wrote).await?;
    let mut conn = app.db.acquire().await?;
    let line = kelve_store::lines::one(&mut conn, kept.id).await?;
    Ok(Json(line.as_ref().map_or(kept, crate::persona::line_view)))
}

/// What's offered after the caret as they write what it should have done
/// instead: the rest of a verb, of a file the session used, or of `you`.
pub async fn offer(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<String>,
    Json(i): Json<InsteadOfferIn>,
) -> ApiResult<Json<InsteadOffer>> {
    Ok(Json(InsteadOffer {
        offer: crate::sessions::offer(&app, &id, &i.before).await?,
    }))
}
