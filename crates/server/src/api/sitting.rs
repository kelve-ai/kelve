//! The day's sitting, for the person signed in on this browser (`Me`) only:
//! today's debrief page, at `/api/debriefs/today`, with the same calls as a
//! debrief's own (`server::sitting`).

use axum::Json;
use axum::extract::{Query, State};
use kelve_core::views::{CodeFound, CodePlaces, DebriefChangeView, DebriefDiffView, DebriefView};
use serde::Deserialize;

use super::debriefs::{ForgetIn, IdeaIn, LeaveIn, LookIn, NotesIn, PathIn, TakeBackIn, TeachIn};
use crate::auth::Me;
use crate::error::ApiResult;
use crate::sitting;
use crate::state::Shared;

pub async fn one(State(app): State<Shared>, _me: Me) -> ApiResult<Json<DebriefView>> {
    Ok(Json(sitting::view(&app).await?))
}

pub async fn teach(
    State(app): State<Shared>,
    _me: Me,
    Json(t): Json<TeachIn>,
) -> ApiResult<Json<DebriefView>> {
    sitting::teach(&app, &t.key, &t.words, t.taught, t.target.as_deref()).await?;
    Ok(Json(sitting::view(&app).await?))
}

pub async fn take_back(
    State(app): State<Shared>,
    _me: Me,
    Json(t): Json<TakeBackIn>,
) -> ApiResult<Json<DebriefView>> {
    sitting::take_back(&app, &t.key).await?;
    Ok(Json(sitting::view(&app).await?))
}

pub async fn leave(
    State(app): State<Shared>,
    _me: Me,
    Json(l): Json<LeaveIn>,
) -> ApiResult<Json<DebriefView>> {
    sitting::leave(&app, l.candidate, l.left).await?;
    Ok(Json(sitting::view(&app).await?))
}

/// The choices the person went past, by what each is taught under.
#[derive(Debug, Deserialize)]
pub struct ReachIn {
    #[serde(default)]
    pub keys: Vec<String>,
}

pub async fn reach(
    State(app): State<Shared>,
    _me: Me,
    Json(r): Json<ReachIn>,
) -> ApiResult<Json<DebriefView>> {
    sitting::reach(&app, &r.keys).await?;
    Ok(Json(sitting::view(&app).await?))
}

pub async fn look_into(
    State(app): State<Shared>,
    _me: Me,
    Json(l): Json<LookIn>,
) -> ApiResult<Json<DebriefView>> {
    sitting::look_into(&app, l.n, &l.question).await?;
    Ok(Json(sitting::view(&app).await?))
}

pub async fn explain(
    State(app): State<Shared>,
    _me: Me,
    Json(i): Json<IdeaIn>,
) -> ApiResult<Json<DebriefView>> {
    sitting::explain(&app, &i.idea).await?;
    Ok(Json(sitting::view(&app).await?))
}

pub async fn know(
    State(app): State<Shared>,
    _me: Me,
    Json(i): Json<IdeaIn>,
) -> ApiResult<Json<DebriefView>> {
    crate::debriefs::know(&app, &i.idea).await?;
    Ok(Json(sitting::view(&app).await?))
}

pub async fn send(State(app): State<Shared>, _me: Me) -> ApiResult<Json<DebriefView>> {
    Ok(Json(sitting::send(&app).await?))
}

pub async fn forget_question(
    State(app): State<Shared>,
    _me: Me,
    Json(i): Json<ForgetIn>,
) -> ApiResult<Json<DebriefView>> {
    sitting::forget_question(&app, i.n, i.research).await?;
    Ok(Json(sitting::view(&app).await?))
}

pub async fn keep_notes(
    State(app): State<Shared>,
    _me: Me,
    Json(i): Json<NotesIn>,
) -> ApiResult<Json<()>> {
    sitting::keep_notes(&app, &i.title, &i.markdown, &i.placed).await?;
    Ok(Json(()))
}

pub async fn change(State(app): State<Shared>, _me: Me) -> ApiResult<Json<DebriefChangeView>> {
    Ok(Json(sitting::change(&app).await?))
}

pub async fn diff(
    State(app): State<Shared>,
    _me: Me,
    Query(p): Query<PathIn>,
) -> ApiResult<Json<DebriefDiffView>> {
    Ok(Json(sitting::diff(&app, &p.path).await?))
}

/// Finding a file or a name in today's work.
pub async fn find(
    State(app): State<Shared>,
    _me: Me,
    Query(p): Query<super::debriefs::FindIn>,
) -> ApiResult<Json<CodeFound>> {
    Ok(Json(sitting::find(&app, &p.q).await?))
}

/// Where a name is defined, in today's work.
pub async fn defined(
    State(app): State<Shared>,
    _me: Me,
    Query(p): Query<super::debriefs::NameIn>,
) -> ApiResult<Json<CodePlaces>> {
    Ok(Json(sitting::places(&app, &p.name, &p.path, false).await?))
}

/// Where a name is used, in today's work.
pub async fn used(
    State(app): State<Shared>,
    _me: Me,
    Query(p): Query<super::debriefs::NameIn>,
) -> ApiResult<Json<CodePlaces>> {
    Ok(Json(sitting::places(&app, &p.name, &p.path, true).await?))
}

/// The names in a file of today's work that lead somewhere.
pub async fn names(
    State(app): State<Shared>,
    _me: Me,
    Query(p): Query<PathIn>,
) -> ApiResult<Json<Vec<String>>> {
    Ok(Json(sitting::names(&app, &p.path).await?))
}
