//! The web app's API, under `/api` (docs/architecture.md). Every route
//! checks who's asking first: the person, signed in on this browser (`Me`),
//! or kelve's own command line on this computer (`Agent`), which `kelve
//! mcp` speaks for the person's coding agent. It can hand work over, take
//! its account of that work and hand it in, see what's kept for it, and
//! pass on what kelve's hook sees. It never reads what kelve keeps beyond a
//! job's material.

pub mod agent;
pub mod compare;
pub mod log;
pub mod me;
pub mod model;
pub mod persona;
pub mod problems;
pub mod reader;
pub mod settings;
pub mod stream;

use axum::Router;
use axum::routing::{delete, get, post};

use crate::state::Shared;

pub fn router() -> Router<Shared> {
    Router::new()
        .route("/me", get(me::me))
        .route("/settings", get(settings::get).post(settings::post))
        .route(
            "/settings/agent",
            get(settings::agents).post(settings::set_agents),
        )
        .route("/settings/model", get(model::get).post(model::post))
        .route("/settings/model/check", post(model::check))
        .merge(persona::router())
        .merge(compare::router())
        .route("/everything", delete(me::everything))
        .route("/stop", post(me::stop))
        .route("/update", get(crate::updates::for_me))
        .route("/agent/update", get(crate::updates::for_agent))
        .route("/agent/update/tell", post(crate::updates::tell_agent))
        .route("/stream", get(stream::stream))
        .route("/tabs/here", post(stream::here))
        .route("/tabs/gone", post(stream::gone))
        .route("/tabs/showed", post(stream::showed))
        .route("/signout", post(crate::auth::sign_out))
        .route("/signin-link", post(crate::auth::link))
        .route("/agent/hello", post(agent::hello))
        .route("/agent/open", post(agent::open))
        .route("/agent/next", post(agent::next))
        .route("/agent/answer", post(agent::answer))
        .route("/agent/aside", post(agent::aside))
        .route("/agent/kept", get(agent::kept))
        .route("/agent/hook", post(agent::hook_changed))
        .route("/agent/moment", post(crate::moment::moment))
        .route("/opened/{id}", get(reader::one))
        // The decision log of a hand-over, and the questions from it.
        .route("/log", get(log::latest))
        .route("/log/{handover}", get(log::view))
        .route("/log/{handover}/questions", get(log::questions))
        .route("/log/decisions/{id}/right", post(log::right))
        .route("/log/decisions/{id}/correct", post(log::correct))
        .route("/log/questions/answer", post(log::answer))
        .route("/log/questions/seen", post(log::seen))
        .route("/log/questions/skip", post(log::skip))
        .route("/problems", get(problems::list).post(problems::from_page))
        .route("/problems/{id}", delete(problems::forget))
        // An address under /api that isn't one of these is an error, never
        // the web app's page.
        .fallback(no_such)
}

async fn no_such() -> crate::error::ApiError {
    crate::error::ApiError::not_found("kelve has no such address.")
}
