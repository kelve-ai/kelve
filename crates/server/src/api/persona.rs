//! The person's persona, for the person signed in on this browser: its
//! records, with where each came from and how it's been used; and their
//! changes to one: rewording it, retiring it, and widening or narrowing
//! where it applies (`crate::persona`). Never the agent's: a persona is
//! the person's alone.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use kelve_core::views::{PersonaRecordView, PersonaRewordIn, PersonaScopeIn, PersonaView};

use crate::auth::Me;
use crate::error::ApiResult;
use crate::persona;
use crate::state::Shared;

pub fn router() -> Router<Shared> {
    Router::new()
        .route("/persona", get(page))
        .route("/persona/records/{id}/reword", post(reword))
        .route("/persona/records/{id}/retire", post(retire))
        .route("/persona/records/{id}/scope", post(scope))
}

async fn page(State(app): State<Shared>, _me: Me) -> ApiResult<Json<PersonaView>> {
    Ok(Json(persona::page(&app).await?))
}

async fn reword(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<i64>,
    Json(change): Json<PersonaRewordIn>,
) -> ApiResult<Json<PersonaRecordView>> {
    Ok(Json(persona::reword(&app, id, &change.rule).await?))
}

async fn retire(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<i64>,
) -> ApiResult<Json<PersonaRecordView>> {
    Ok(Json(persona::retire(&app, id).await?))
}

async fn scope(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<i64>,
    Json(change): Json<PersonaScopeIn>,
) -> ApiResult<Json<PersonaRecordView>> {
    Ok(Json(persona::set_scope(&app, id, change.scope).await?))
}
