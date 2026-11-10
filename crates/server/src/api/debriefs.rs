//! Home, the first run, and the change handed over for a question, for the
//! person signed in on this browser (`Me`) only: their agent reaches
//! debriefs through its jobs.

use axum::Json;
use axum::extract::{Path as UrlPath, Query, State};
use kelve_core::views::{
    CodeFound, CodePlaces, DebriefChangeView, DebriefDiffView, HomeView, QuestionPage,
};
use serde::{Deserialize, Serialize};

use crate::auth::Me;
use crate::code;
use crate::debriefs;
use crate::error::ApiResult;
use crate::state::Shared;

pub async fn home(State(app): State<Shared>, _me: Me) -> ApiResult<Json<HomeView>> {
    Ok(Json(crate::home::view(&app).await?))
}

/// "Not now", to the next thing to do on home: the hook is asked about
/// again tomorrow, and anything else once something new comes.
#[derive(Debug, Deserialize)]
pub struct LaterIn {
    pub ask: String,
}

pub async fn later(
    State(app): State<Shared>,
    _me: Me,
    Json(later): Json<LaterIn>,
) -> ApiResult<Json<HomeView>> {
    crate::home::put_off(&app, &later.ask).await?;
    Ok(Json(crate::home::view(&app).await?))
}

/// Someone's first run: the work kelve chose for their first question and
/// the skill it goes into, or what their recent work is in when none fits.
pub async fn first_run(
    State(app): State<Shared>,
    _me: Me,
) -> ApiResult<Json<Option<kelve_core::views::FirstRunView>>> {
    Ok(Json(crate::first_run::view(&app).await?))
}

/// The agent stopped before it wrote its question: it's asked for again,
/// and the question page waits for it.
pub async fn again(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
) -> ApiResult<Json<QuestionPage>> {
    debriefs::again(&app, id).await?;
    Ok(Json(crate::teach::handed_over(&app, id).await?))
}

/// The debrief asked for, of work too small for one.
#[derive(Debug, Serialize)]
pub struct Asked {
    pub id: String,
}

pub async fn debrief_it(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(handover): UrlPath<i64>,
) -> ApiResult<Json<Asked>> {
    let id = debriefs::debrief_it(&app, handover).await?;
    Ok(Json(Asked { id: id.to_string() }))
}

pub async fn change(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
) -> ApiResult<Json<DebriefChangeView>> {
    Ok(Json(debriefs::change(&app, id).await?))
}

#[derive(Debug, Deserialize)]
pub struct PathIn {
    pub path: String,
}

pub async fn diff(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Query(p): Query<PathIn>,
) -> ApiResult<Json<DebriefDiffView>> {
    Ok(Json(debriefs::diff(&app, id, &p.path).await?))
}

/// What was handed over, file by file, while there's no debrief of it.
pub async fn handover_change(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
) -> ApiResult<Json<DebriefChangeView>> {
    Ok(Json(debriefs::handover_change(&app, id).await?))
}

/// One file of what was handed over, while there's no debrief of it.
pub async fn handover_diff(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Query(p): Query<PathIn>,
) -> ApiResult<Json<DebriefDiffView>> {
    Ok(Json(debriefs::handover_diff(&app, id, &p.path).await?))
}

#[derive(Debug, Deserialize)]
pub struct FindIn {
    #[serde(default)]
    pub q: String,
}

#[derive(Debug, Deserialize)]
pub struct NameIn {
    pub name: String,
    /// The file it was asked from: what's nearest it comes first.
    #[serde(default)]
    pub path: String,
}

/// Finding a file or a name, beside a debrief.
pub async fn find(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Query(p): Query<FindIn>,
) -> ApiResult<Json<CodeFound>> {
    let c = code::of_debrief(&app, id).await?;
    Ok(Json(code::run(c, move |c| code::find(c, &p.q)).await?))
}

/// Where a name is defined, beside a debrief.
pub async fn defined(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Query(p): Query<NameIn>,
) -> ApiResult<Json<CodePlaces>> {
    let c = code::of_debrief(&app, id).await?;
    Ok(Json(
        code::run(c, move |c| code::defined(c, &p.name, &p.path)).await?,
    ))
}

/// Where a name is used, beside a debrief.
pub async fn used(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Query(p): Query<NameIn>,
) -> ApiResult<Json<CodePlaces>> {
    let c = code::of_debrief(&app, id).await?;
    Ok(Json(
        code::run(c, move |c| code::used(c, &p.name, &p.path)).await?,
    ))
}

/// The names in a file that lead somewhere, beside a debrief.
pub async fn names(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Query(p): Query<PathIn>,
) -> ApiResult<Json<Vec<String>>> {
    let c = code::of_debrief(&app, id).await?;
    Ok(Json(
        code::run(c, move |c| code::names_in(c, &p.path)).await?,
    ))
}

/// Finding a file or a name, in work handed over with no debrief.
pub async fn handover_find(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Query(p): Query<FindIn>,
) -> ApiResult<Json<CodeFound>> {
    let c = code::of_handover(&app, id).await?;
    Ok(Json(code::run(c, move |c| code::find(c, &p.q)).await?))
}

/// Where a name is defined, in work handed over with no debrief.
pub async fn handover_defined(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Query(p): Query<NameIn>,
) -> ApiResult<Json<CodePlaces>> {
    let c = code::of_handover(&app, id).await?;
    Ok(Json(
        code::run(c, move |c| code::defined(c, &p.name, &p.path)).await?,
    ))
}

/// Where a name is used, in work handed over with no debrief.
pub async fn handover_used(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Query(p): Query<NameIn>,
) -> ApiResult<Json<CodePlaces>> {
    let c = code::of_handover(&app, id).await?;
    Ok(Json(
        code::run(c, move |c| code::used(c, &p.name, &p.path)).await?,
    ))
}

/// The names in a file that lead somewhere, in work handed over with no debrief.
pub async fn handover_names(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Query(p): Query<PathIn>,
) -> ApiResult<Json<Vec<String>>> {
    let c = code::of_handover(&app, id).await?;
    Ok(Json(
        code::run(c, move |c| code::names_in(c, &p.path)).await?,
    ))
}
