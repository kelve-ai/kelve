//! The persona, learning from a run, and drawing a new look: only the
//! person. Its name, its character's file, where it's on and taking a line
//! out are kept at once; learning and drawing need the key for kelve's
//! model, and with none,
//! kelve says so (`needsKey`): learning waits for one, and the app asks for
//! one, then asks again.

use axum::Json;
use axum::extract::{Path, State};
use kelve_core::character::Look;
use kelve_core::sandbox::{self, TaskView};
use kelve_core::views::{
    AgentOnIn, ChangeIn, Learnt, LineView, LookBack, NameIn, PersonaView, ServerEvent,
};
use kelve_store::{lines, persona as store};
use serde::Deserialize;

use crate::auth::Me;
use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// The persona: its name, the agents it's on in, its look, its character,
/// its lines by area, and what a session starts with.
pub async fn get(State(app): State<Shared>, _me: Me) -> ApiResult<Json<PersonaView>> {
    Ok(Json(crate::persona::view(&app).await?))
}

/// Learns lines from the person's flow for the task, as they last kept it.
pub async fn learn(
    State(app): State<Shared>,
    _me: Me,
    Path(task): Path<String>,
) -> ApiResult<Json<Learnt>> {
    Ok(Json(crate::jobs::learn_from_flow(&app, &task).await?))
}

/// What the person says the agent looks like.
#[derive(Debug, Deserialize)]
pub struct Described {
    pub description: String,
}

/// Draws the agent from their description, and keeps the look.
pub async fn look(
    State(app): State<Shared>,
    _me: Me,
    Json(d): Json<Described>,
) -> ApiResult<Json<Look>> {
    Ok(Json(crate::jobs::look(&app, &d.description).await?))
}

/// The persona changed: the page that's open shows it, and what it is now.
async fn changed(app: &Shared) -> ApiResult<Json<PersonaView>> {
    app.publish(ServerEvent::Persona);
    Ok(Json(crate::persona::view(app).await?))
}

/// Puts back the look it had before one was tried on.
pub async fn put_back(
    State(app): State<Shared>,
    _me: Me,
    Json(back): Json<LookBack>,
) -> ApiResult<Json<PersonaView>> {
    if let Some(look) = &back.look {
        look.check().map_err(|_| {
            ApiError::bad_request("That look can't be drawn. Draw a new one instead.")
        })?;
    }
    let mut conn = app.db.acquire().await?;
    store::set_look(&mut conn, back.described.trim(), back.look.as_ref()).await?;
    drop(conn);
    changed(&app).await
}

/// Turns the persona on or off in one of the agents kelve is in.
pub async fn on_in(
    State(app): State<Shared>,
    _me: Me,
    Json(o): Json<AgentOnIn>,
) -> ApiResult<Json<PersonaView>> {
    crate::agents::set_on(&app, &o.agent, o.on).await?;
    Ok(Json(crate::persona::view(&app).await?))
}

/// The most letters a name has.
pub const NAME_LETTERS: usize = 24;

/// Gives the agent a name of their choosing.
pub async fn name(
    State(app): State<Shared>,
    _me: Me,
    Json(n): Json<NameIn>,
) -> ApiResult<Json<PersonaView>> {
    let name = n.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > NAME_LETTERS || name.chars().any(char::is_control)
    {
        return Err(ApiError::bad_request(format!(
            "Give it a name of 1 to {NAME_LETTERS} letters."
        )));
    }
    let mut conn = app.db.acquire().await?;
    store::set_name(&mut conn, &name).await?;
    drop(conn);
    changed(&app).await
}

/// The character's file, as the quarters open it: its prompts, and the
/// character as they've written it.
pub async fn character(State(app): State<Shared>, _me: Me) -> ApiResult<Json<TaskView>> {
    let mut conn = app.db.acquire().await?;
    let p = store::get(&mut conn).await?;
    let mut view = sandbox::character(&crate::content::get().character, &p.name);
    view.flow = Some(p.character).filter(|c| !c.is_empty());
    Ok(Json(view))
}

/// The character, as written in its file.
#[derive(Debug, Deserialize)]
pub struct Written {
    pub character: String,
}

/// The most a character holds, in characters.
pub const CHARACTER_LETTERS: usize = 4_000;

/// Keeps the character as it's written, once anything in it is answered:
/// with nothing answered, the agent has no character. It's compiled a
/// little after it last changes (`jobs::compile_soon`).
pub async fn keep_character(
    State(app): State<Shared>,
    _me: Me,
    Json(w): Json<Written>,
) -> ApiResult<()> {
    if w.character.chars().count() > CHARACTER_LETTERS {
        return Err(ApiError::bad_request(format!(
            "Keep who it is to {CHARACTER_LETTERS} characters or fewer."
        )));
    }
    let answered = !kelve_core::character::answers(&w.character).is_empty();
    let text = if answered { w.character.trim_end() } else { "" };
    let mut conn = app.db.acquire().await?;
    store::set_character(&mut conn, text).await?;
    drop(conn);
    app.publish(ServerEvent::Persona);
    crate::jobs::compile_soon(&app).await;
    Ok(())
}

/// Changes a line to the person's own words: kept as theirs, in place of
/// the line it was (kept, marked replaced), checked in code as every line
/// is, then the moments it's matched on, and its floor, written again.
pub async fn change(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<i64>,
    Json(c): Json<ChangeIn>,
) -> ApiResult<Json<LineView>> {
    let mut conn = app.db.acquire().await?;
    let old = lines::one(&mut conn, id)
        .await?
        .filter(|l| l.state == kelve_core::line::State::Active)
        .ok_or_else(|| ApiError::not_found("That line isn't there any more."))?;
    drop(conn);
    let sentence = c.sentence.split_whitespace().collect::<Vec<_>>().join(" ");
    let parts = kelve_core::line::read_sentence(&sentence).map_err(ApiError::bad_request)?;
    let nouns = match &old.origin {
        kelve_core::line::Origin::Task { task, .. } => crate::sandbox::task(&app, task)
            .await?
            .map(|t| kelve_core::learn::nouns(&t))
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    // Their words are theirs: a name or a reason in them may stay.
    let cx = kelve_core::line::Context {
        allowed: format!("{sentence}\n{}\n{}", old.sentence, old.said.join("\n")),
        nouns,
        reasons: vec![parts.reason.clone()],
    };
    kelve_core::line::check(&parts, &cx)
        .map_err(|why| ApiError::bad_request(format!("kelve can't keep it like that. {why}")))?;
    let mut line = kelve_core::line::Line::new(&parts);
    line.trait_ = old.trait_.clone();
    line.area = old.area.clone();
    line.origin = old.origin.clone();
    line.moments = old.moments.clone();
    line.said = old.said.clone();
    if !line.said.contains(&sentence) {
        line.said.push(sentence);
    }
    let mut conn = app.db.acquire().await?;
    let new = lines::replace(&mut conn, id, &line).await?;
    let kept = lines::one(&mut conn, new)
        .await?
        .ok_or_else(|| ApiError::internal("a line changed wasn't there"))?;
    let mut view = crate::persona::line_view(&kept);
    view.count = crate::tries::counted(&mut conn, &kept).await?;
    drop(conn);
    app.publish(ServerEvent::Persona);
    crate::jobs::moments(&app, &[new]).await;
    Ok(Json(view))
}

/// Takes a line out: it's never given again.
pub async fn remove(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<i64>,
) -> ApiResult<Json<PersonaView>> {
    let mut conn = app.db.acquire().await?;
    if !lines::remove(&mut conn, id).await? {
        return Err(ApiError::not_found("That line isn't there any more."));
    }
    drop(conn);
    changed(&app).await
}
