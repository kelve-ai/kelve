//! The person's personas, for the person signed in on this browser: a
//! persona's rules, with the answers each rests on, where each came from
//! and how it's been used; changing a rule's words, adding one, removing
//! one, and widening or narrowing where it applies (`crate::persona`);
//! trying a moment; their personas, and which is on; and bringing their
//! existing answers over (`crate::expand::bring`). Never the agent's: a
//! persona is the person's alone.

use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use kelve_core::views::{
    PersonaBroughtView, PersonaEditedView, PersonaNameIn, PersonaRecordView, PersonaRewordIn,
    PersonaRuleIn, PersonaScopeIn, PersonaTryIn, PersonaTryView, PersonaView, PersonasView,
};
use serde::Deserialize;

use crate::auth::Me;
use crate::error::ApiResult;
use crate::persona;
use crate::state::Shared;

pub fn router() -> Router<Shared> {
    Router::new()
        .route("/persona", get(page))
        .route("/persona/rules", post(add))
        .route("/persona/records/{id}/reword", post(reword))
        .route("/persona/records/{id}/retire", post(retire))
        .route("/persona/records/{id}/scope", post(scope))
        .route("/persona/try", post(try_it))
        .route("/persona/bring", post(bring))
        .route("/persona/personas", get(personas).post(make))
        .route("/persona/personas/{id}/rename", post(rename))
        .route("/persona/personas/{id}/on", post(turn_on))
}

/// Which persona: the one that's on when none is named.
#[derive(Debug, Default, Deserialize)]
struct Which {
    persona: Option<i64>,
}

async fn page(
    State(app): State<Shared>,
    _me: Me,
    Query(which): Query<Which>,
) -> ApiResult<Json<PersonaView>> {
    Ok(Json(persona::page(&app, which.persona).await?))
}

async fn add(
    State(app): State<Shared>,
    _me: Me,
    Query(which): Query<Which>,
    Json(rule): Json<PersonaRuleIn>,
) -> ApiResult<Json<PersonaEditedView>> {
    Ok(Json(persona::add(&app, which.persona, &rule.rule).await?))
}

async fn reword(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<i64>,
    Json(change): Json<PersonaRewordIn>,
) -> ApiResult<Json<PersonaEditedView>> {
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

async fn try_it(
    State(app): State<Shared>,
    _me: Me,
    Json(t): Json<PersonaTryIn>,
) -> ApiResult<Json<PersonaTryView>> {
    Ok(Json(persona::try_it(&app, t).await?))
}

async fn bring(State(app): State<Shared>, _me: Me) -> ApiResult<Json<PersonaBroughtView>> {
    Ok(Json(crate::expand::bring(&app).await?))
}

async fn personas(State(app): State<Shared>, _me: Me) -> ApiResult<Json<PersonasView>> {
    Ok(Json(persona::personas(&app).await?))
}

async fn make(
    State(app): State<Shared>,
    _me: Me,
    Json(name): Json<PersonaNameIn>,
) -> ApiResult<Json<PersonasView>> {
    Ok(Json(persona::make(&app, &name.name).await?))
}

async fn rename(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<i64>,
    Json(name): Json<PersonaNameIn>,
) -> ApiResult<Json<PersonasView>> {
    Ok(Json(persona::rename(&app, id, &name.name).await?))
}

async fn turn_on(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<i64>,
) -> ApiResult<Json<PersonasView>> {
    Ok(Json(persona::turn_on(&app, id).await?))
}
