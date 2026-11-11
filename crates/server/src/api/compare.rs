//! Comparing, for the person signed in on this browser (`Me`) only
//! (`crate::compare`): the past tasks a comparison could redo, starting one,
//! how far it's got, the two runs of a pair of arms as decision logs with
//! their decisions paired, the person's blind picks, finishing and the
//! reveal, and the experiment's summary. Never the agent's.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use kelve_core::compare::Against;
use kelve_core::views::{
    ComparePickIn, CompareStartIn, CompareSummary, CompareTasks, CompareView, ComparisonProgress,
};

use crate::auth::Me;
use crate::compare;
use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

pub fn router() -> Router<Shared> {
    Router::new()
        .route("/comparisons", get(tasks).post(start))
        .route("/comparisons/summary", get(summary))
        .route("/comparisons/{id}", get(progress))
        .route("/comparisons/{id}/{against}", get(view))
        .route("/comparisons/{id}/{against}/finish", post(finish))
        .route("/comparisons/pairs/{pair}/pick", post(pick))
        .route("/comparisons/pairs/{pair}/same", post(same))
}

fn against_of(name: &str) -> ApiResult<Against> {
    Against::parse(name)
        .ok_or_else(|| ApiError::not_found("There’s no such comparison. Reload the page."))
}

async fn tasks(State(app): State<Shared>, _me: Me) -> ApiResult<Json<CompareTasks>> {
    Ok(Json(compare::tasks(&app).await?))
}

async fn start(
    State(app): State<Shared>,
    _me: Me,
    Json(s): Json<CompareStartIn>,
) -> ApiResult<Json<ComparisonProgress>> {
    Ok(Json(compare::start(&app, s.task).await?))
}

async fn summary(State(app): State<Shared>, _me: Me) -> ApiResult<Json<CompareSummary>> {
    Ok(Json(compare::summary(&app).await?))
}

async fn progress(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<i64>,
) -> ApiResult<Json<ComparisonProgress>> {
    Ok(Json(compare::progress(&app, id).await?))
}

async fn view(
    State(app): State<Shared>,
    _me: Me,
    Path((id, against)): Path<(i64, String)>,
) -> ApiResult<Json<CompareView>> {
    Ok(Json(compare::view(&app, id, against_of(&against)?).await?))
}

async fn finish(
    State(app): State<Shared>,
    _me: Me,
    Path((id, against)): Path<(i64, String)>,
) -> ApiResult<Json<CompareView>> {
    Ok(Json(
        compare::finish(&app, id, against_of(&against)?).await?,
    ))
}

async fn pick(
    State(app): State<Shared>,
    _me: Me,
    Path(pair): Path<i64>,
    Json(p): Json<ComparePickIn>,
) -> ApiResult<Json<CompareView>> {
    Ok(Json(compare::pick(&app, pair, p.run).await?))
}

async fn same(
    State(app): State<Shared>,
    _me: Me,
    Path(pair): Path<i64>,
) -> ApiResult<Json<CompareView>> {
    Ok(Json(compare::same(&app, pair).await?))
}
