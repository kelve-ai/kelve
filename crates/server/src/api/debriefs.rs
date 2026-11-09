//! Home, debriefs and their changes, for the person signed in on this
//! browser (`Me`) only: their agent reaches debriefs through its jobs.

use axum::Json;
use axum::extract::{Path as UrlPath, Query, State};
use kelve_core::views::{
    CodeFound, CodePlaces, DebriefChangeView, DebriefDiffView, DebriefView, HomeView,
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

/// A debrief of the agent's earlier work, asked for from home.
#[derive(Debug, Deserialize)]
pub struct EarlierIn {
    pub key: String,
}

pub async fn earlier(
    State(app): State<Shared>,
    _me: Me,
    Json(asked): Json<EarlierIn>,
) -> ApiResult<Json<Asked>> {
    let id = crate::earlier::ask(&app, &asked.key).await?;
    Ok(Json(Asked { id: id.to_string() }))
}

pub async fn one(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
) -> ApiResult<Json<DebriefView>> {
    Ok(Json(debriefs::view(&app, id).await?))
}

/// What the person is teaching their agent from one place in a debrief.
#[derive(Debug, Deserialize)]
pub struct TeachIn {
    pub key: String,
    pub words: String,
    #[serde(default)]
    pub taught: bool,
    #[serde(default)]
    pub target: Option<String>,
}

pub async fn teach(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Json(t): Json<TeachIn>,
) -> ApiResult<Json<DebriefView>> {
    debriefs::teach(&app, id, &t.key, &t.words, t.taught, t.target.as_deref()).await?;
    Ok(Json(debriefs::view(&app, id).await?))
}

/// Taking back what was taught, from a debrief that's been sent.
#[derive(Debug, Deserialize)]
pub struct TakeBackIn {
    pub key: String,
}

pub async fn take_back(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Json(t): Json<TakeBackIn>,
) -> ApiResult<Json<DebriefView>> {
    debriefs::take_back(&app, id, &t.key).await?;
    Ok(Json(debriefs::view(&app, id).await?))
}

/// Leaving something kelve caught, for now, or taking that back.
#[derive(Debug, Deserialize)]
pub struct LeaveIn {
    pub candidate: i64,
    pub left: bool,
}

pub async fn leave(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Json(l): Json<LeaveIn>,
) -> ApiResult<Json<DebriefView>> {
    debriefs::leave(&app, id, l.candidate, l.left).await?;
    Ok(Json(debriefs::view(&app, id).await?))
}

/// How far the person has got through a debrief.
#[derive(Debug, Deserialize)]
pub struct ReachIn {
    pub reached: u32,
}

pub async fn reach(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Json(r): Json<ReachIn>,
) -> ApiResult<Json<DebriefView>> {
    debriefs::reach(&app, id, r.reached).await?;
    Ok(Json(debriefs::view(&app, id).await?))
}

/// Look into a choice: the person's question for their agent.
#[derive(Debug, Deserialize)]
pub struct LookIn {
    pub n: u32,
    pub question: String,
}

pub async fn look_into(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Json(l): Json<LookIn>,
) -> ApiResult<Json<DebriefView>> {
    debriefs::look_into(&app, id, l.n, &l.question).await?;
    Ok(Json(debriefs::view(&app, id).await?))
}

/// An idea the work rests on, by name.
#[derive(Debug, Deserialize)]
pub struct IdeaIn {
    pub idea: String,
}

pub async fn explain(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Json(i): Json<IdeaIn>,
) -> ApiResult<Json<DebriefView>> {
    debriefs::explain(&app, id, &i.idea).await?;
    Ok(Json(debriefs::view(&app, id).await?))
}

pub async fn know(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Json(i): Json<IdeaIn>,
) -> ApiResult<Json<DebriefView>> {
    debriefs::know(&app, &i.idea).await?;
    Ok(Json(debriefs::view(&app, id).await?))
}

pub async fn send(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
) -> ApiResult<Json<DebriefView>> {
    Ok(Json(debriefs::send(&app, id).await?))
}

/// Saying which question.
#[derive(Debug, Deserialize)]
pub struct ForgetIn {
    pub n: u32,
    pub research: i64,
}

pub async fn forget_question(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Json(i): Json<ForgetIn>,
) -> ApiResult<Json<DebriefView>> {
    debriefs::forget_question(&app, id, i.n, i.research).await?;
    Ok(Json(debriefs::view(&app, id).await?))
}

/// What's written about a choice.
#[derive(Debug, Deserialize)]
pub struct NotesIn {
    pub title: String,
    pub markdown: String,
    /// The research the page has put in these notes, by id.
    #[serde(default)]
    pub placed: Vec<i64>,
}

pub async fn keep_notes(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Json(i): Json<NotesIn>,
) -> ApiResult<Json<()>> {
    debriefs::keep_notes(&app, id, &i.title, &i.markdown, &i.placed).await?;
    Ok(Json(()))
}

pub async fn ask_how(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
) -> ApiResult<Json<DebriefView>> {
    debriefs::ask_how(&app, id).await?;
    Ok(Json(debriefs::view(&app, id).await?))
}

pub async fn again(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
) -> ApiResult<Json<DebriefView>> {
    debriefs::again(&app, id).await?;
    Ok(Json(debriefs::view(&app, id).await?))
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
