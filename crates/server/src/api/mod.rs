//! The web app's API, under `/api` (docs/architecture.md). Every route
//! checks who's asking first: the person, signed in on this browser (`Me`),
//! or kelve's own command line on this computer (`Agent`), which `kelve
//! mcp` speaks for the person's coding agent. It can hand work over and
//! learn whether the person sees it, take kelve's jobs and
//! hand in their answers, see what's kept for it and how many wait, and
//! read the person's skills. It never reads what kelve keeps beyond a job's
//! material.

pub mod agent;
pub mod agent_loop;
pub mod compare;
pub mod debriefs;
pub mod hosted;
pub mod log;
pub mod me;
pub mod model;
pub mod persona;
pub mod problems;
pub mod reader;
pub mod settings;
pub mod skills;
pub mod stream;
pub mod teach;
pub mod your_agent;

use axum::Router;
use axum::routing::{delete, get, post};

use crate::state::Shared;

pub fn router() -> Router<Shared> {
    Router::new()
        .route("/me", get(me::me))
        .route("/as-they-come", get(me::as_they_come))
        .route("/jobs-session", get(me::jobs_session))
        .route("/settings", get(settings::get).post(settings::post))
        .merge(your_agent::router())
        .merge(persona::router())
        .merge(compare::router())
        .route("/counts", get(settings::counts))
        .route("/settings/model", get(model::get).post(model::post))
        .route("/settings/model/check", post(model::check))
        .route("/hosted", get(hosted::account))
        .route("/hosted/signin", post(hosted::sign_in))
        .route("/hosted/signin/stop", post(hosted::stop_signing_in))
        .route("/hosted/signout", post(hosted::sign_out))
        .route("/hosted/account/delete", post(hosted::delete_account))
        .route("/hosted/handle/check", post(hosted::check_handle))
        .route("/hosted/handle", post(hosted::choose_handle))
        .route("/hosted/page", post(hosted::set_page))
        .route("/hosted/scores", get(hosted::scores))
        .route("/hosted/scores/{id}", post(hosted::show_score))
        .route("/hosted/scores/{id}/image", get(hosted::score_image))
        .route("/hosted/keys", post(hosted::keep_key))
        .route("/hosted/keys/{kind}/{provider}", delete(hosted::forget_key))
        .route("/hosted/offer", get(hosted::offer))
        .route("/hosted/runs/quote", post(hosted::quote))
        .route("/hosted/runs/start", post(hosted::start))
        .route("/hosted/runs/{id}", get(hosted::run).delete(hosted::cancel))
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
        .route("/agent/first", post(agent::first))
        .route("/agent/next", post(agent::next))
        .route("/agent/answer", post(agent::answer))
        .route("/agent/aside", post(agent::aside))
        .route("/agent/kept", get(agent::kept))
        .route("/agent/waiting", get(agent::waiting))
        .route("/agent/hook", post(agent::hook_changed))
        .route("/agent/moment", post(crate::moment::moment))
        .route("/agent/skills", get(agent_loop::skills))
        .route("/skills/edits/{id}/undo", post(agent_loop::undo))
        .route("/opened/{id}", get(reader::one))
        .route("/home", get(debriefs::home))
        .route("/home/later", post(debriefs::later))
        .route("/first-run", get(debriefs::first_run))
        // The one-question loop: the question at the hand-over, going
        // deeper in a skill's pile, and the one question under a part.
        .route("/teach", get(teach::waiting))
        .route("/teach/undo", post(teach::undo))
        .route("/teach/next", post(teach::next))
        .route("/teach/seen", post(teach::seen))
        .route("/teach/skip", post(teach::skip))
        .route("/teach/answer", post(teach::answer))
        .route("/teach/part", get(teach::part))
        .route("/teach/part/answer", post(teach::part_answer))
        .route("/teach/part/dismiss", post(teach::part_dismiss))
        // A `?` line in an answer: research for the person's agent.
        .route(
            "/teach/research",
            get(teach::research).post(teach::research_ask),
        )
        .route("/teach/research/forget", post(teach::research_forget))
        .route("/teach/{skill}", get(teach::one))
        .route("/q/{debrief}", get(teach::handed_over))
        // The decision log of a hand-over, and the questions from it.
        .route("/log", get(log::latest))
        .route("/log/{handover}", get(log::view))
        .route("/log/{handover}/questions", get(log::questions))
        .route("/log/decisions/{id}/right", post(log::right))
        .route("/log/decisions/{id}/correct", post(log::correct))
        .route("/log/questions/answer", post(log::answer))
        .route("/log/questions/seen", post(log::seen))
        .route("/log/questions/skip", post(log::skip))
        .route("/debriefs/{id}/again", post(debriefs::again))
        .route("/debriefs/{id}/change", get(debriefs::change))
        .route("/debriefs/{id}/diff", get(debriefs::diff))
        .route("/debriefs/{id}/find", get(debriefs::find))
        .route("/debriefs/{id}/defined", get(debriefs::defined))
        .route("/debriefs/{id}/used", get(debriefs::used))
        .route("/debriefs/{id}/names", get(debriefs::names))
        .route("/handovers/{id}/debrief", post(debriefs::debrief_it))
        .route("/handovers/{id}/change", get(debriefs::handover_change))
        .route("/handovers/{id}/diff", get(debriefs::handover_diff))
        .route("/handovers/{id}/find", get(debriefs::handover_find))
        .route("/handovers/{id}/defined", get(debriefs::handover_defined))
        .route("/handovers/{id}/used", get(debriefs::handover_used))
        .route("/handovers/{id}/names", get(debriefs::handover_names))
        .route("/problems", get(problems::list).post(problems::from_page))
        .route("/problems/{id}", delete(problems::forget))
        .route("/skills", get(skills::list).post(skills::create))
        .route("/skills/{id}", get(skills::one).post(skills::save))
        .route("/skills/{id}/part", post(skills::part))
        .route("/skills/{id}/undo", post(skills::undo))
        .route("/skills/{id}/waiting", post(skills::waiting))
        .route("/skills/{id}/check", post(skills::check))
        .route("/skills/{id}/check/stop", post(skills::stop))
        .route(
            "/suggested/{id}",
            get(skills::suggested).post(skills::decide),
        )
        // An address under /api that isn't one of these is an error, never
        // the web app's page.
        .fallback(no_such)
}

async fn no_such() -> crate::error::ApiError {
    crate::error::ApiError::not_found("kelve has no such address.")
}
