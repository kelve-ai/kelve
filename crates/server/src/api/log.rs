//! The decision log of work handed over, and the questions kelve wrote from
//! it, for the person signed in on this browser (`Me`) only
//! (`server::log`): the log as a timeline, its questions one at a time, and
//! what they do there: say a decision was right, correct it, answer a
//! question, or let it go.

use axum::Json;
use axum::extract::{Path, State};
use kelve_core::views::{LogAnswerIn, LogCorrectIn, LogDecision, LogQuestions, LogView};

use crate::auth::Me;
use crate::error::ApiResult;
use crate::log;
use crate::state::Shared;

/// A hand-over's decision log, as a timeline.
pub async fn view(
    State(app): State<Shared>,
    _me: Me,
    Path(handover): Path<i64>,
) -> ApiResult<Json<LogView>> {
    Ok(Json(log::view(&app, handover).await?))
}

/// The questions kelve wrote from a hand-over's log, the most worth asking
/// first.
pub async fn questions(
    State(app): State<Shared>,
    _me: Me,
    Path(handover): Path<i64>,
) -> ApiResult<Json<LogQuestions>> {
    Ok(Json(log::questions(&app, handover).await?))
}

/// The person says a decision was right.
pub async fn right(
    State(app): State<Shared>,
    _me: Me,
    Path(decision): Path<i64>,
) -> ApiResult<Json<LogDecision>> {
    Ok(Json(log::right(&app, decision).await?))
}

/// The person corrects a decision, in their own words.
pub async fn correct(
    State(app): State<Shared>,
    _me: Me,
    Path(decision): Path<i64>,
    Json(c): Json<LogCorrectIn>,
) -> ApiResult<Json<LogDecision>> {
    Ok(Json(log::correct(&app, decision, &c.words).await?))
}

/// The person answers a question about a decision.
pub async fn answer(
    State(app): State<Shared>,
    _me: Me,
    Json(a): Json<LogAnswerIn>,
) -> ApiResult<Json<LogQuestions>> {
    Ok(Json(log::answer(&app, &a).await?))
}

/// A question was shown.
pub async fn seen(
    State(app): State<Shared>,
    _me: Me,
    Json(a): Json<LogAnswerIn>,
) -> ApiResult<Json<()>> {
    log::seen(&app, a.decision).await?;
    Ok(Json(()))
}

/// A question was let go.
pub async fn skip(
    State(app): State<Shared>,
    _me: Me,
    Json(a): Json<LogAnswerIn>,
) -> ApiResult<Json<()>> {
    log::skip(&app, a.decision).await?;
    Ok(Json(()))
}
