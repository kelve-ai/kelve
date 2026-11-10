//! The one-question loop, for the person signed in on this browser (`Me`)
//! only (`server::teach`, `server::under_part`): the question at the
//! hand-over, going deeper in a skill's pile, one more, answering and
//! letting go, the one question under a part, and research asked with a `?`
//! line as an answer is written.

use axum::Json;
use axum::extract::{Path, Query, State};
use kelve_core::views::{AnsweredView, QuestionPage, ResearchAskView, TeachWaiting};
use serde::Deserialize;

use crate::agent_loop::research::{self, AskIn, AtIn, ForgetIn};
use crate::auth::Me;
use crate::error::ApiResult;
use crate::state::Shared;
use crate::teach::{self, AnswerIn, Named, NextIn, PartIn};
use crate::under_part;

/// The skills with questions waiting, the one to go deeper in next first.
pub async fn waiting(State(app): State<Shared>, _me: Me) -> ApiResult<Json<Vec<TeachWaiting>>> {
    Ok(Json(teach::waiting(&app).await?))
}

/// Going deeper in a skill: its best question.
pub async fn one(
    State(app): State<Shared>,
    _me: Me,
    Path(skill): Path<String>,
) -> ApiResult<Json<QuestionPage>> {
    Ok(Json(
        teach::next(
            &app,
            &NextIn {
                skill: Some(skill),
                not: Vec::new(),
            },
        )
        .await?,
    ))
}

/// The question at the hand-over, by the debrief of the work.
pub async fn handed_over(
    State(app): State<Shared>,
    _me: Me,
    Path(debrief): Path<i64>,
) -> ApiResult<Json<QuestionPage>> {
    Ok(Json(teach::handed_over(&app, debrief).await?))
}

/// One more: the next question most worth teaching.
pub async fn next(
    State(app): State<Shared>,
    _me: Me,
    Json(asked): Json<NextIn>,
) -> ApiResult<Json<QuestionPage>> {
    Ok(Json(teach::next(&app, &asked).await?))
}

pub async fn seen(State(app): State<Shared>, _me: Me, Json(q): Json<Named>) -> ApiResult<Json<()>> {
    teach::seen(&app, &q).await?;
    Ok(Json(()))
}

pub async fn skip(State(app): State<Shared>, _me: Me, Json(q): Json<Named>) -> ApiResult<Json<()>> {
    teach::skip(&app, &q).await?;
    Ok(Json(()))
}

pub async fn answer(
    State(app): State<Shared>,
    _me: Me,
    Json(a): Json<AnswerIn>,
) -> ApiResult<Json<AnsweredView>> {
    Ok(Json(teach::answer(&app, &a).await?))
}

/// A part the person answered, as it stands now: its check, and its
/// question.
pub async fn part(
    State(app): State<Shared>,
    _me: Me,
    Query(p): Query<PartIn>,
) -> ApiResult<Json<AnsweredView>> {
    Ok(Json(teach::part(&app, &p).await?))
}

/// The question under a part, answered: the part's next paragraph.
pub async fn part_answer(
    State(app): State<Shared>,
    _me: Me,
    Json(a): Json<under_part::AnswerIn>,
) -> ApiResult<Json<AnsweredView>> {
    Ok(Json(under_part::answer(&app, &a).await?))
}

/// The question under a part, let go.
pub async fn part_dismiss(
    State(app): State<Shared>,
    _me: Me,
    Json(a): Json<under_part::AnswerIn>,
) -> ApiResult<Json<AnsweredView>> {
    Ok(Json(under_part::dismiss(&app, a.id).await?))
}

/// The research asked where an answer is written: on a question, or the
/// one question under a part.
pub async fn research(
    State(app): State<Shared>,
    _me: Me,
    Query(at): Query<AtIn>,
) -> ApiResult<Json<Vec<ResearchAskView>>> {
    Ok(Json(research::at(&app, &at).await?))
}

/// A `?` line: the person's agent looks into it, in kelve's jobs session.
pub async fn research_ask(
    State(app): State<Shared>,
    _me: Me,
    Json(a): Json<AskIn>,
) -> ApiResult<Json<ResearchAskView>> {
    Ok(Json(research::ask_for(&app, &a).await?))
}

/// Research let go with Esc.
pub async fn research_forget(
    State(app): State<Shared>,
    _me: Me,
    Json(f): Json<ForgetIn>,
) -> ApiResult<Json<()>> {
    research::forget(&app, &f).await?;
    Ok(Json(()))
}

/// The edit an answer made, to take it back.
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
