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
pub mod debriefs;
pub mod hosted;
pub mod me;
pub mod problems;
pub mod reader;
pub mod settings;
pub mod sitting;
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
        .route("/counts", get(settings::counts))
        .route("/known", get(settings::known))
        .route("/known/forget", post(settings::forget_known))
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
        .route("/hosted/runs", post(hosted::estimate))
        .route("/hosted/runs/quote", post(hosted::quote))
        .route("/hosted/runs/start", post(hosted::start))
        .route("/hosted/runs/{id}", get(hosted::run).delete(hosted::cancel))
        .route("/hosted/runs/{id}/confirm", post(hosted::confirm))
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
        .route("/agent/progress", post(agent::progress))
        .route("/agent/kept", get(agent::kept))
        .route("/agent/waiting", get(agent::waiting))
        .route("/agent/hook", post(agent::hook_changed))
        .route("/agent/moment", post(crate::moment::moment))
        .route("/agent/skills", get(agent_loop::skills))
        .route("/skills/edits/{id}/undo", post(agent_loop::undo))
        .route("/opened/{id}", get(reader::one))
        .route("/home", get(debriefs::home))
        .route("/home/later", post(debriefs::later))
        .route("/home/earlier", post(debriefs::earlier))
        // Teaching a skill a choice at a time.
        .route("/teach", get(teach::waiting))
        .route("/teach/undo", post(teach::undo))
        .route("/teach/{skill}", get(teach::one))
        .route("/teach/{skill}/sheet", post(teach::sheet))
        .route("/teach/{skill}/add", post(teach::add))
        .route("/teach/{skill}/later", post(teach::later))
        .route("/teach/{skill}/look", post(teach::look))
        .route("/teach/{skill}/forget", post(teach::forget))
        // The day's sitting: today's debrief page, with a debrief's calls.
        .route("/debriefs/today", get(sitting::one))
        .route("/debriefs/today/teach", post(sitting::teach))
        .route("/debriefs/today/leave", post(sitting::leave))
        .route("/debriefs/today/take-back", post(sitting::take_back))
        .route("/debriefs/today/reach", post(sitting::reach))
        .route("/debriefs/today/look", post(sitting::look_into))
        .route("/debriefs/today/explain", post(sitting::explain))
        .route("/debriefs/today/know", post(sitting::know))
        .route("/debriefs/today/send", post(sitting::send))
        .route("/debriefs/today/notes", post(sitting::keep_notes))
        .route("/debriefs/today/forget", post(sitting::forget_question))
        .route("/debriefs/today/change", get(sitting::change))
        .route("/debriefs/today/diff", get(sitting::diff))
        .route("/debriefs/today/find", get(sitting::find))
        .route("/debriefs/today/defined", get(sitting::defined))
        .route("/debriefs/today/used", get(sitting::used))
        .route("/debriefs/today/names", get(sitting::names))
        .route("/debriefs/{id}", get(debriefs::one))
        .route("/debriefs/{id}/teach", post(debriefs::teach))
        .route("/debriefs/{id}/leave", post(debriefs::leave))
        .route("/debriefs/{id}/take-back", post(debriefs::take_back))
        .route("/debriefs/{id}/reach", post(debriefs::reach))
        .route("/debriefs/{id}/look", post(debriefs::look_into))
        .route("/debriefs/{id}/explain", post(debriefs::explain))
        .route("/debriefs/{id}/know", post(debriefs::know))
        .route("/debriefs/{id}/send", post(debriefs::send))
        .route("/debriefs/{id}/again", post(debriefs::again))
        .route("/debriefs/{id}/how", post(debriefs::ask_how))
        .route("/debriefs/{id}/notes", post(debriefs::keep_notes))
        .route("/debriefs/{id}/forget", post(debriefs::forget_question))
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
