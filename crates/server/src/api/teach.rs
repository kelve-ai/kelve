//! Teaching a skill a choice at a time, for the person signed in on this
//! browser (`Me`) only (`server::teach`).

use axum::Json;
use axum::extract::{Path, State};
use kelve_core::views::{TeachView, TeachWaiting};
use serde::Deserialize;

use crate::auth::Me;
use crate::error::ApiResult;
use crate::state::Shared;
use crate::teach::{self, AskIn, ChoiceIn, ForgetIn, SheetIn};

pub async fn waiting(State(app): State<Shared>, _me: Me) -> ApiResult<Json<Vec<TeachWaiting>>> {
    Ok(Json(teach::waiting(&app).await?))
}

pub async fn one(
    State(app): State<Shared>,
    _me: Me,
    Path(skill): Path<String>,
) -> ApiResult<Json<TeachView>> {
    Ok(Json(teach::view(&app, &skill).await?))
}

pub async fn sheet(
    State(app): State<Shared>,
    _me: Me,
    Path(skill): Path<String>,
    Json(s): Json<SheetIn>,
) -> ApiResult<Json<()>> {
    teach::keep_sheet(&app, &skill, &s).await?;
    Ok(Json(()))
}

pub async fn add(
    State(app): State<Shared>,
    _me: Me,
    Path(skill): Path<String>,
    Json(s): Json<SheetIn>,
) -> ApiResult<Json<TeachView>> {
    Ok(Json(teach::add(&app, &skill, &s).await?))
}

pub async fn later(
    State(app): State<Shared>,
    _me: Me,
    Path(skill): Path<String>,
    Json(c): Json<ChoiceIn>,
) -> ApiResult<Json<TeachView>> {
    Ok(Json(teach::later(&app, &skill, &c).await?))
}

pub async fn look(
    State(app): State<Shared>,
    _me: Me,
    Path(skill): Path<String>,
    Json(a): Json<AskIn>,
) -> ApiResult<Json<TeachView>> {
    teach::look(&app, &skill, &a).await?;
    Ok(Json(teach::view(&app, &skill).await?))
}

pub async fn forget(
    State(app): State<Shared>,
    _me: Me,
    Path(skill): Path<String>,
    Json(f): Json<ForgetIn>,
) -> ApiResult<Json<TeachView>> {
    teach::forget(&app, &skill, &f).await?;
    Ok(Json(teach::view(&app, &skill).await?))
}

/// The edit a sheet made, to take it back.
#[derive(Debug, Deserialize)]
pub struct UndoIn {
    pub edit: i64,
}

pub async fn undo(
    State(app): State<Shared>,
    _me: Me,
    Json(u): Json<UndoIn>,
) -> ApiResult<Json<()>> {
    teach::undo(&app, u.edit).await?;
    Ok(Json(()))
}
