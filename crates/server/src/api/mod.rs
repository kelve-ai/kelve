//! The web app's API, under `/api` (docs/architecture.md). Every route
//! checks who's asking first: the person, signed in on this browser (`Me`),
//! or kelve's own command line on this computer (`Agent`). It can ask for a
//! sign-in link, say it changed kelve's hook, learn whether a newer kelve
//! is out, and ask kelve to stop. It never reads what kelve keeps: not the
//! persona. kelve's hook and MCP server need none of this: they read and
//! write the store themselves (`persona`).

pub mod account;
pub mod agent;
pub mod me;
pub mod model;
pub mod persona;
pub mod problems;
pub mod sandbox;
pub mod sessions;
pub mod settings;
pub mod stream;
pub mod tasks;

use axum::Router;
use axum::routing::{delete, get, post, put};

use crate::state::Shared;

pub fn router() -> Router<Shared> {
    Router::new()
        .route("/me", get(me::me))
        .route("/toured", post(me::toured))
        .route("/here", get(me::here))
        .route("/account/sign-in", post(account::sign_in))
        .route("/account/sign-out", post(account::sign_out))
        .route(
            "/settings/agent",
            get(settings::agents).post(settings::set_agents),
        )
        .route("/settings/model", get(model::get).post(model::post))
        .route("/settings/model/check", post(model::check))
        .route("/everything", delete(me::everything))
        .route("/stop", post(me::stop))
        .route("/update", get(crate::updates::for_me))
        .route("/agent/update", get(crate::updates::for_agent))
        .route("/stream", get(stream::stream))
        .route("/signout", post(crate::auth::sign_out))
        .route("/signin-link", post(crate::auth::link))
        .route("/agent/hook", post(agent::hook_changed))
        .route("/persona", get(persona::get))
        .route("/persona/look", post(persona::look).put(persona::put_back))
        .route("/persona/name", put(persona::name))
        .route(
            "/persona/character",
            get(persona::character).put(persona::keep_character),
        )
        .route("/persona/agents", put(persona::on_in))
        .route("/persona/lines/{id}", put(persona::change))
        .route("/persona/lines/{id}/remove", post(persona::remove))
        .route("/sessions", get(sessions::list))
        .route("/sessions/{id}", get(sessions::one))
        .route("/sessions/{id}/instead", post(sessions::instead))
        .route("/sessions/{id}/offer", post(sessions::offer))
        .route("/tasks/{id}/learn", post(persona::learn))
        .route("/problems", get(problems::list).post(problems::from_page))
        .route("/problems/{id}", delete(problems::forget))
        .route("/areas", get(tasks::areas))
        .route("/sandbox", get(sandbox::list))
        .route("/sandbox/folders", post(sandbox::new_folder))
        .route("/sandbox/format", get(sandbox::format))
        .route("/sandbox/import", post(sandbox::import))
        .route("/sandbox/{id}", delete(sandbox::delete))
        .route("/sandbox/{id}/name", put(sandbox::rename))
        .route("/sandbox/{id}/move", post(sandbox::move_to))
        .route("/sandbox/{id}/export", get(sandbox::export))
        .route("/tasks/{id}", get(tasks::task))
        .route("/tasks/{id}/flow", put(tasks::keep))
        .route("/tasks/{id}/offer", post(tasks::offer))
        .route("/tasks/{id}/run", post(tasks::run))
        .route("/tasks/{id}/beside", post(tasks::beside))
        .route("/tasks/{id}/changed", post(tasks::changed))
        .route("/tasks/{id}/alone", post(tasks::alone))
        .route("/tasks/{id}/learnt", get(tasks::learnt))
        .route("/tries", post(tasks::try_it))
        .route("/tries/{id}", get(tasks::a_try))
        // An address under /api that isn't one of these is an error, never
        // the web app's page.
        .fallback(no_such)
}

async fn no_such() -> crate::error::ApiError {
    crate::error::ApiError::not_found("kelve has no such address.")
}
