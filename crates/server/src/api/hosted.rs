//! kelve.ai from the app, under `/api/hosted`: signing in and out,
//! deleting the account, the page's address and publishing the page,
//! sharing a score at its own link or taking it down, the person's provider
//! keys, and verified runs, from the offer to the score. Only the person
//! asks: every route takes `Me`.
//!
//! Signing in follows RFC 8252, as signing in to the shared graph did: kelve
//! listens on a port of its own for one sign-in, sends the person's
//! browser to kelve.ai with a PKCE challenge, and swaps the code that
//! comes back, with the verifier only it holds, for a key of its own.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use kelve_core::hosted::{
    AgentChoice, CredentialKind, EstimateView, ExampleCheckView, ExampleTaskView, HandleView,
    HostedView, KindChoice, ModelChoice, OfferView, Payer, QuoteIn, QuoteView, RunView, ScoreView,
    StartIn, TaskSquare, credential_problem, provider_name,
};
use kelve_core::views::{HostedSignIn, ServerEvent};
use kelve_graph_api::v2::client::Client;
use kelve_graph_api::v2::{self as v2, handle, tar};
use kelve_graph_api::{SignInCode, pkce_challenge};
use serde::Deserialize;
use tokio::sync::oneshot;

use crate::auth::Me;
use crate::error::{ApiError, ApiResult};
use crate::hosted::{self, Account, said};
use crate::state::Shared;

/// How long kelve waits for the browser to come back.
const WAIT: Duration = Duration::from_secs(10 * 60);

pub async fn account(State(app): State<Shared>, _me: Me) -> ApiResult<Json<HostedView>> {
    Ok(Json(hosted::view(&app).await?))
}

#[derive(Debug, Default, Deserialize)]
pub struct SignInWith {
    #[serde(default)]
    provider: Option<String>,
}

/// Starts signing in, with GitHub or Google: where to send the browser.
pub async fn sign_in(
    State(app): State<Shared>,
    _me: Me,
    with: Option<Json<SignInWith>>,
) -> ApiResult<Json<HostedSignIn>> {
    let provider = with.and_then(|Json(w)| w.provider);
    if let Some(p) = provider.as_deref()
        && !matches!(p, "github" | "google")
    {
        return Err(ApiError::bad_request("Sign in with GitHub or Google."));
    }
    let Some(service) = hosted::service(&app) else {
        return Err(ApiError::bad_request(
            "This kelve has no kelve.ai to sign in to. Take KELVE_GRAPH_URL=off out of where kelve runs, then try again.",
        ));
    };
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .await
        .map_err(ApiError::internal)?;
    let port = listener.local_addr().map_err(ApiError::internal)?.port();
    let redirect = format!("http://127.0.0.1:{port}/signed-in");
    let verifier = crate::crypto::token();
    let state = crate::crypto::token();
    let address = service
        .sign_in_address(
            &redirect,
            &state,
            &pkce_challenge(&verifier),
            provider.as_deref(),
        )
        .map_err(ApiError::internal)?;
    let (done, finished) = oneshot::channel();
    let waiting = Arc::new(Waiting {
        app: app.clone(),
        service,
        verifier,
        state,
        redirect,
        provider: provider.unwrap_or_else(|| "github".into()),
        done: std::sync::Mutex::new(Some(done)),
    });
    let back = Router::new()
        .route("/signed-in", get(signed_in))
        .with_state(waiting);
    let told = app.clone();
    let task = tokio::spawn(async move {
        let serving = axum::serve(listener, back).with_graceful_shutdown(async move {
            let _ = finished.await;
        });
        if tokio::time::timeout(WAIT, serving).await.is_err() {
            tracing::info!("a sign-in to kelve.ai ran out of time");
        }
        told.publish(ServerEvent::Settings);
    });
    // One sign-in at a time: a new one replaces any still waiting.
    if let Ok(mut w) = app.hosted.signing_in.lock()
        && let Some(old) = w.replace(task.abort_handle())
    {
        old.abort();
    }
    app.publish(ServerEvent::Settings);
    Ok(Json(HostedSignIn { address }))
}

/// Stops waiting for a sign-in the person gave up on.
pub async fn stop_signing_in(State(app): State<Shared>, _me: Me) -> ApiResult<Json<HostedView>> {
    app.hosted.stop_waiting();
    app.publish(ServerEvent::Settings);
    Ok(Json(hosted::view(&app).await?))
}

/// Signs out: kelve.ai forgets this kelve's key, and kelve forgets it too.
pub async fn sign_out(State(app): State<Shared>, _me: Me) -> ApiResult<Json<HostedView>> {
    if let Some(c) = hosted::client(&app).await?
        && let Err(e) = c.sign_out().await
    {
        // Forgotten here all the same: what's left there is a key nobody holds.
        tracing::warn!(error = %e, "kelve.ai couldn't be told this kelve signed out");
    }
    hosted::keep_account(&app, None).await?;
    tracing::info!("signed out of kelve.ai");
    app.publish(ServerEvent::Settings);
    Ok(Json(hosted::view(&app).await?))
}

/// Deletes the account on kelve.ai, with its page, character and scores,
/// then forgets its key here. If kelve.ai can't be reached, nothing is
/// forgotten, so the person can try again.
pub async fn delete_account(State(app): State<Shared>, _me: Me) -> ApiResult<Json<HostedView>> {
    let Some(c) = hosted::client(&app).await? else {
        return Err(ApiError::bad_request(
            "You’re not signed in to kelve.ai, so there’s no account to delete.",
        ));
    };
    match c.delete_account().await {
        // Already gone there: forgetting it here is all that's left.
        Ok(_) | Err(v2::client::Error::SignIn) => {}
        Err(e) => return Err(said(e)),
    }
    hosted::keep_account(&app, None).await?;
    tracing::info!("deleted the person's account on kelve.ai, as asked");
    app.publish(ServerEvent::Settings);
    Ok(Json(hosted::view(&app).await?))
}

// ---------------------------------------------------------------- the page

#[derive(Debug, Deserialize)]
pub struct HandleIn {
    handle: String,
}

/// Whether an address can be had, as it's typed: the rules anyone can
/// check first, then kelve.ai.
pub async fn check_handle(
    State(app): State<Shared>,
    _me: Me,
    Json(ask): Json<HandleIn>,
) -> ApiResult<Json<HandleView>> {
    if let Err(why) = handle::check(&ask.handle) {
        return Ok(Json(HandleView {
            handle: handle::normal(&ask.handle),
            available: false,
            why: Some(why.into()),
            instead: Vec::new(),
        }));
    }
    let c = hosted::signed_in(&app).await?;
    let c = c.check_handle(&ask.handle).await.map_err(said)?;
    Ok(Json(HandleView {
        handle: c.handle,
        available: c.available,
        why: c.why,
        instead: c.instead,
    }))
}

/// Takes an address for the person's page.
pub async fn choose_handle(
    State(app): State<Shared>,
    _me: Me,
    Json(ask): Json<HandleIn>,
) -> ApiResult<Json<HostedView>> {
    if let Err(why) = handle::check(&ask.handle) {
        return Err(ApiError::bad_request(why));
    }
    let c = hosted::signed_in(&app).await?;
    let a = c.choose_handle(&ask.handle).await.map_err(said)?;
    if let Some(mut held) = hosted::account(&app).await? {
        held.handle = a.handle;
        hosted::keep_account(&app, Some(&held)).await?;
    }
    app.publish(ServerEvent::Settings);
    Ok(Json(hosted::view(&app).await?))
}

#[derive(Debug, Deserialize)]
pub struct PageIn {
    public: bool,
}

/// Publishes the page, with the agent's character and name as they are
/// now, or takes it down.
pub async fn set_page(
    State(app): State<Shared>,
    _me: Me,
    Json(page): Json<PageIn>,
) -> ApiResult<Json<HostedView>> {
    let c = hosted::signed_in(&app).await?;
    hosted::set_page(&app, &c, page.public).await?;
    app.publish(ServerEvent::Settings);
    Ok(Json(hosted::view(&app).await?))
}

/// The account's scores, newest first.
pub async fn scores(State(app): State<Shared>, _me: Me) -> ApiResult<Json<Vec<ScoreView>>> {
    let Some(c) = hosted::client(&app).await? else {
        return Ok(Json(Vec::new()));
    };
    let scores = c.scores().await.map_err(said)?;
    Ok(Json(scores.iter().map(hosted::score_view).collect()))
}

#[derive(Debug, Deserialize)]
pub struct ShownIn {
    shown: bool,
}

/// Shares a score at its own link, or takes it down. Only the score goes.
/// While the page is published, a shared score shows there too, so the
/// agent's character and name go again with it, as they are now; sharing
/// publishes no page.
pub async fn show_score(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<String>,
    Json(shown): Json<ShownIn>,
) -> ApiResult<Json<ScoreView>> {
    let c = hosted::signed_in(&app).await?;
    if shown.shown && c.account().await.map_err(said)?.public {
        // Sent again, in case the agent changed since.
        hosted::set_page(&app, &c, true).await?;
    }
    let s = c
        .publish(&id, shown.shown)
        .await
        .map_err(said)?
        .ok_or_else(|| ApiError::not_found("kelve.ai has no such score of yours."))?;
    if shown.shown {
        crate::counts::count_once(&app, "scores.published", &id).await;
    }
    app.publish(ServerEvent::Settings);
    Ok(Json(hosted::score_view(&s)))
}

// ---------------------------------------------------------------- provider keys

#[derive(Deserialize)]
pub struct KeyIn {
    provider: String,
    #[serde(default)]
    kind: CredentialKind,
    key: String,
}

// Never the key.
impl std::fmt::Debug for KeyIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyIn")
            .field("provider", &self.provider)
            .finish_non_exhaustive()
    }
}

/// What a credential is called, as settings and errors say it.
fn called(kind: CredentialKind, provider: &str) -> String {
    match kind {
        CredentialKind::ApiKey => format!("{} key", provider_name(provider)),
        CredentialKind::Subscription => "Claude subscription token".into(),
    }
}

/// Keeps the person's key for a provider, sealed, in place of any kept.
pub async fn keep_key(
    State(app): State<Shared>,
    _me: Me,
    Json(k): Json<KeyIn>,
) -> ApiResult<Json<HostedView>> {
    let key = k.key.trim();
    if let Some(problem) = credential_problem(k.kind, key) {
        return Err(ApiError::bad_request(problem));
    }
    hosted::keep_provider_key(&app, &k.provider, k.kind, Some(key)).await?;
    tracing::info!(provider = %k.provider, kind = ?k.kind, "kept the person's {} for a provider", called(k.kind, &k.provider));
    app.publish(ServerEvent::Settings);
    Ok(Json(hosted::view(&app).await?))
}

/// Forgets the person's key for a provider: `api-key` or `subscription`.
pub async fn forget_key(
    State(app): State<Shared>,
    _me: Me,
    Path((kind, provider)): Path<(String, String)>,
) -> ApiResult<Json<HostedView>> {
    let kind = match kind.as_str() {
        "subscription" => CredentialKind::Subscription,
        _ => CredentialKind::ApiKey,
    };
    hosted::keep_provider_key(&app, &provider, kind, None).await?;
    tracing::info!(provider = %provider, kind = ?kind, "forgot a credential the person kept");
    app.publish(ServerEvent::Settings);
    Ok(Json(hosted::view(&app).await?))
}

// ---------------------------------------------------------------- a verified run

/// A retired task as the app shows it: its starting files without the
/// hidden tests, which are kept under `tests/`.
fn example_of(t: v2::ExampleTask) -> ExampleTaskView {
    ExampleTaskView {
        name: t.name,
        request: t.instruction,
        files: t
            .files
            .into_iter()
            .map(|f| f.path)
            .filter(|p| !p.starts_with("tests/"))
            .collect(),
        checks: t
            .checks
            .into_iter()
            .map(|c| ExampleCheckView {
                kind: c.kind,
                about: c.about,
            })
            .collect(),
    }
}

/// The agents and models kelve.ai offers, as the app shows them.
fn agents_of(offer: &v2::Offer) -> Vec<AgentChoice> {
    offer
        .agents
        .iter()
        .map(|a| AgentChoice {
            agent: a.agent.clone(),
            name: a.name.clone(),
            credentials: hosted::accepts([a]),
            models: a
                .models
                .iter()
                .map(|m| ModelChoice {
                    model: m.model.clone(),
                    name: m.name.clone(),
                    provider: m.provider.clone(),
                    provider_name: m.provider_name.clone(),
                    also_paid_by: m.also_paid_by.clone(),
                })
                .collect(),
        })
        .collect()
}

/// The ways to pay whose key or token kelve keeps.
async fn kept_payers(app: &Shared) -> ApiResult<Vec<Payer>> {
    Ok(hosted::kept_keys(app)
        .await?
        .iter()
        .filter_map(|k| Payer::of(k.kind, &k.provider))
        .collect())
}

/// What a run can be, each way to pay with the models it pays for, and,
/// for each kind of work, exactly what of the person's would go: one skill
/// of the parts that held on it.
pub async fn offer(State(app): State<Shared>, _me: Me) -> ApiResult<Json<OfferView>> {
    let c = hosted::signed_in(&app).await?;
    let (offer, account) = tokio::join!(c.offer(), c.account());
    let (offer, account) = (offer.map_err(said)?, account.map_err(said)?);
    let agents = agents_of(&offer);
    let accepts = hosted::accepts(&offer.agents);
    let your_model = hosted::your_model(&app, agents.iter().flat_map(|a| a.models.iter()));
    let payers =
        kelve_core::hosted::payers(&agents, your_model.as_deref(), &kept_payers(&app).await?);
    let mut kinds = Vec::new();
    for k in offer.kinds {
        let files = hosted::run_files(&app, &k.kind).await?;
        let parts = u32::try_from(
            files
                .iter()
                .map(|f| String::from_utf8_lossy(&f.bytes).matches("\n### ").count())
                .sum::<usize>(),
        )
        .unwrap_or(u32::MAX);
        kinds.push(KindChoice {
            preview: files
                .iter()
                .map(|f| String::from_utf8_lossy(&f.bytes).into_owned())
                .collect(),
            skills: hosted::listed(&files),
            digest: hosted::digest_of(&files),
            parts,
            kind: k.kind,
            name: k.name,
            about: k.about,
            tasks: k.tasks,
            examples: k.examples.into_iter().map(example_of).collect(),
        });
    }
    Ok(Json(OfferView {
        kinds,
        agents,
        payers,
        runs: hosted::runs_left(&account.runs),
        accepts,
    }))
}

/// The agent and model asked for, as kelve.ai offers them, and whether the
/// way to pay chosen pays for them.
fn chosen<'a>(
    offer: &'a v2::Offer,
    kind: &str,
    agent: &str,
    model: &str,
    payer: Payer,
) -> ApiResult<(&'a v2::KindOffer, &'a v2::AgentOffer, &'a v2::ModelOffer)> {
    let k = offer.kinds.iter().find(|k| k.kind == kind);
    let a = offer.agents.iter().find(|a| a.agent == agent);
    let m = a.and_then(|a| a.models.iter().find(|m| m.model == model));
    let (Some(k), Some(a), Some(m)) = (k, a, m) else {
        return Err(ApiError::bad_request(
            "kelve.ai doesn’t run that kind of work, agent or model. Choose from what it offers.",
        ));
    };
    let agents = agents_of(&v2::Offer {
        kinds: Vec::new(),
        agents: vec![a.clone()],
    });
    let pays = agents
        .first()
        .and_then(|a| {
            a.models
                .iter()
                .find(|x| x.model == m.model)
                .map(|x| payer.pays(a, x))
        })
        .unwrap_or(false);
    if !pays {
        return Err(ApiError::bad_request(format!(
            "{} can’t pay for {} in {}. Choose another way to pay, or another model.",
            payer_said(payer),
            m.name,
            a.name
        )));
    }
    Ok((k, a, m))
}

/// A way to pay, as an error says it: "Your Claude subscription", "An
/// OpenRouter key".
fn payer_said(p: Payer) -> String {
    match p {
        Payer::Subscription => "Your Claude subscription".into(),
        p => format!("An {} key", provider_name(p.provider())).replace("An Google", "A Google"),
    }
}

/// Who pays, as kelve.ai is told: none when it's the model's provider.
fn paid_by(payer: Payer, model: &v2::ModelOffer) -> Option<String> {
    (payer.credential() == CredentialKind::ApiKey && payer.provider() != model.provider)
        .then(|| payer.provider().to_string())
}

/// What a run would take, before anything of the person's goes: what the
/// run's step shows as its cost.
pub async fn quote(
    State(app): State<Shared>,
    _me: Me,
    Json(ask): Json<QuoteIn>,
) -> ApiResult<Json<QuoteView>> {
    let c = hosted::signed_in(&app).await?;
    let offer = c.offer().await.map_err(said)?;
    let (k, a, m) = chosen(&offer, &ask.kind, &ask.agent, &ask.model, ask.payer)?;
    let q = c
        .quote(&v2::QuoteRequest {
            kind: k.kind.clone(),
            agent: a.agent.clone(),
            model: m.model.clone(),
            credential: ask.payer.credential().into(),
            paid_by: paid_by(ask.payer, m),
        })
        .await
        .map_err(said)?;
    // A service that doesn't know this way to pay quotes the model's own
    // provider: say so, rather than a cost on a key that won't pay.
    if q.provider != ask.payer.provider() {
        return Err(ApiError::bad_request(format!(
            "kelve.ai can’t run {} on {} yet. Choose another way to pay.",
            m.name,
            payer_said(ask.payer)
                .to_lowercase()
                .replacen("your claude", "your Claude", 1)
        )));
    }
    Ok(Json(QuoteView {
        kind_name: k.name.clone(),
        agent_name: a.name.clone(),
        model_name: m.name.clone(),
        tasks: q.tasks,
        runs_per_task: q.runs_per_task,
        minutes: q.minutes,
        payer: ask.payer,
        provider_name: q.provider_name,
        dollars: q.dollars,
        agent_runs: q.tasks.saturating_mul(q.runs_per_task),
        runs_left: q.runs_left,
    }))
}

/// Starts a verified run from the run's step, in one go: what was shown
/// goes (`digest`), estimated, then confirmed with the person's key or
/// token, which kelve then keeps sealed. If it can't start, the estimate
/// is dropped, and kelve.ai deletes what it was sent.
pub async fn start(
    State(app): State<Shared>,
    _me: Me,
    Json(ask): Json<StartIn>,
) -> ApiResult<Json<RunView>> {
    let c = hosted::signed_in(&app).await?;
    let offer = c.offer().await.map_err(said)?;
    let (kind, agent, model) = chosen(&offer, &ask.kind, &ask.agent, &ask.model, ask.payer)?;
    let credential = ask.payer.credential();
    let provider = ask.payer.provider();
    let pasted = ask
        .key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_string);
    if let Some(problem) = pasted
        .as_deref()
        .and_then(|k| credential_problem(credential, k))
    {
        return Err(ApiError::bad_request(problem).with(serde_json::json!({ "key": true })));
    }
    let key = match &pasted {
        Some(k) => k.clone(),
        None => hosted::provider_key(&app, provider, credential)
            .await?
            .ok_or_else(|| {
                ApiError::bad_request(format!(
                    "Paste your {} to start the run.",
                    called(credential, provider)
                ))
                .with(serde_json::json!({ "key": true }))
            })?,
    };
    let files = hosted::run_files(&app, &kind.kind).await?;
    if files.is_empty() {
        return Err(ApiError::bad_request(format!(
            "None of your parts hold on {} yet, so there’s nothing to score. Teach your agent, and come back when three hold.",
            kind.name
        )));
    }
    if hosted::digest_of(&files) != ask.digest {
        return Err(ApiError::bad_request(
            "What would go changed since you looked. Look again, then start the run.",
        ));
    }
    let skills = tar::write(&files).map_err(ApiError::bad_request)?;
    let e = c
        .estimate_paying(
            &kind.kind,
            &agent.agent,
            &model.model,
            &skills,
            credential.into(),
            paid_by(ask.payer, model).as_deref(),
        )
        .await
        .map_err(said)?;
    let drop = |why: ApiError| {
        let c = c.clone();
        let run = e.run.clone();
        async move {
            if let Err(e) = c.cancel(&run).await {
                tracing::info!(error = %e, "couldn't drop an estimate that didn't start");
            }
            Err(why)
        }
    };
    if e.provider != provider {
        return drop(ApiError::bad_request(format!(
            "kelve.ai can’t run {} on that key yet. Choose another way to pay.",
            model.name
        )))
        .await;
    }
    tracing::info!(kind = %e.kind, model = %e.model, "sent the parts that held to kelve.ai for a run");
    let run = kelve_store::hosted::Run {
        id: e.run.clone(),
        kind: kind.kind.clone(),
        kind_name: kind.name.clone(),
        agent: agent.agent.clone(),
        agent_name: agent.name.clone(),
        model: model.model.clone(),
        model_name: model.name.clone(),
        provider: e.provider.clone(),
        provider_name: e.provider_name.clone(),
        state: "estimated".into(),
        score: None,
        score_view: None,
        at: 0,
    };
    {
        let mut conn = app.db.acquire().await?;
        kelve_store::hosted::add(&mut conn, &run).await?;
    }
    let status = match c.confirm_paying(&e.run, &key, credential.into()).await {
        Ok(s) => s,
        Err(v2::client::Error::Refused { status: 422, said }) => {
            return drop(ApiError::bad_request(said).with(serde_json::json!({ "key": true })))
                .await;
        }
        Err(e) => return drop(said(e)).await,
    };
    if let Some(k) = &pasted {
        hosted::keep_provider_key(&app, provider, credential, Some(k)).await?;
    }
    tracing::info!(run = %e.run, "started a verified run the person asked for");
    crate::counts::count(&app, "scores.started").await;
    app.publish(ServerEvent::Settings);
    Ok(Json(run_view(&app, &c, &run, status).await?))
}

/// A score's image, as a PNG, for the person to copy or save: the one its
/// page's link shows in a feed.
pub async fn score_image(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let c = hosted::signed_in(&app).await?;
    let png = c
        .score_image(&id)
        .await
        .map_err(said)?
        .ok_or_else(|| ApiError::not_found("kelve.ai has no such score of yours."))?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        png,
    )
        .into_response())
}

#[derive(Debug, Deserialize)]
pub struct RunIn {
    kind: String,
    agent: String,
    model: String,
    /// What pays: what they chose, or else what kelve keeps already, or
    /// else the first the agent takes.
    #[serde(default)]
    credential: Option<CredentialKind>,
    /// The digest of the skills the offer showed: what goes is what was
    /// shown, or nothing goes.
    #[serde(default)]
    digest: String,
}

/// Sends the person's skills to kelve.ai for a run, and has what it will
/// take back. Nothing runs until they confirm it. The skills leave here, so
/// they must be the ones the offer showed (`digest`).
pub async fn estimate(
    State(app): State<Shared>,
    _me: Me,
    Json(ask): Json<RunIn>,
) -> ApiResult<Json<EstimateView>> {
    let c = hosted::signed_in(&app).await?;
    let offer = c.offer().await.map_err(said)?;
    let kind = offer.kinds.iter().find(|k| k.kind == ask.kind);
    let agent = offer.agents.iter().find(|a| a.agent == ask.agent);
    let model = agent.and_then(|a| a.models.iter().find(|m| m.model == ask.model));
    let (Some(kind), Some(agent), Some(model)) = (kind, agent, model) else {
        return Err(ApiError::bad_request(
            "kelve.ai doesn’t run that kind of work, agent or model. Choose from what it offers.",
        ));
    };
    let files = hosted::run_files(&app, &kind.kind).await?;
    if files.is_empty() {
        return Err(ApiError::bad_request(format!(
            "None of your parts hold on {} yet, so there’s nothing to score. Teach your agent, and come back when three hold.",
            kind.name
        )));
    }
    // Every file shown before it goes: what goes is what was shown.
    if hosted::digest_of(&files) != ask.digest {
        return Err(ApiError::bad_request(
            "Your skills changed since you looked; look again.",
        ));
    }
    let skills = tar::write(&files).map_err(ApiError::bad_request)?;
    if skills.len() > v2::MOST_SKILLS {
        return Err(ApiError::bad_request(
            "Your skills come to more than a megabyte. Make them shorter, then try again.",
        ));
    }
    let accepts = hosted::accepts([agent]);
    let mut kept = Vec::new();
    for kind in &accepts {
        if hosted::provider_key(&app, &model.provider, *kind)
            .await?
            .is_some()
        {
            kept.push(*kind);
        }
    }
    // Estimated for what will pay, so confirming it never finds it was
    // estimated for something else.
    let paying = ask
        .credential
        .filter(|k| accepts.contains(k))
        .or_else(|| accepts.iter().copied().find(|k| kept.contains(k)))
        .unwrap_or(accepts[0]);
    let e = c
        .estimate_paying(
            &kind.kind,
            &agent.agent,
            &model.model,
            &skills,
            paying.into(),
            None,
        )
        .await
        .map_err(said)?;
    tracing::info!(kind = %e.kind, model = %e.model, "sent the parts that held to kelve.ai for an estimate");
    {
        let mut conn = app.db.acquire().await?;
        kelve_store::hosted::add(
            &mut conn,
            &kelve_store::hosted::Run {
                id: e.run.clone(),
                kind: kind.kind.clone(),
                kind_name: kind.name.clone(),
                agent: agent.agent.clone(),
                agent_name: agent.name.clone(),
                model: model.model.clone(),
                model_name: model.name.clone(),
                provider: e.provider.clone(),
                provider_name: e.provider_name.clone(),
                state: "estimated".into(),
                score: None,
                score_view: None,
                at: 0,
            },
        )
        .await?;
    }
    Ok(Json(EstimateView {
        run: e.run,
        kind_name: kind.name.clone(),
        agent_name: agent.name.clone(),
        model_name: model.name.clone(),
        tasks: e.tasks,
        runs_per_task: e.runs_per_task,
        minutes: e.minutes,
        provider: e.provider,
        provider_name: e.provider_name,
        dollars: e.dollars,
        agent_runs: e.tasks.saturating_mul(e.runs_per_task),
        runs_left: e.runs_left,
        accepts,
        kept,
        paying,
        skills: e
            .skills
            .into_iter()
            .map(|f| kelve_core::hosted::SkillFileView {
                path: f.path,
                bytes: u32::try_from(f.bytes).unwrap_or(u32::MAX),
            })
            .collect(),
    }))
}

#[derive(Default, Deserialize)]
pub struct ConfirmIn {
    #[serde(default)]
    key: Option<String>,
    /// What pays: an API key unless they chose their subscription.
    #[serde(default)]
    kind: CredentialKind,
}

// Never the key.
impl std::fmt::Debug for ConfirmIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfirmIn").finish_non_exhaustive()
    }
}

/// Starts a run the person confirmed, paid for on their own key for the
/// model's provider: the one they paste, which kelve then keeps sealed,
/// or the one it kept. The key goes to kelve.ai for this run and nowhere
/// else.
pub async fn confirm(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<String>,
    confirm: Option<Json<ConfirmIn>>,
) -> ApiResult<Json<RunView>> {
    let c = hosted::signed_in(&app).await?;
    let run = kept_run(&app, &id).await?;
    let Json(confirm) = confirm.unwrap_or_default();
    let kind = confirm.kind;
    let offer = c.offer().await.map_err(said)?;
    let agents = offer.agents.iter().filter(|a| a.agent == run.agent);
    if !hosted::accepts(agents).contains(&kind) {
        return Err(ApiError::bad_request(
            "kelve.ai takes an API key for this run. Paste one to start it.",
        )
        .with(serde_json::json!({ "key": true })));
    }
    let pasted = confirm
        .key
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());
    if let Some(problem) = pasted.as_deref().and_then(|k| credential_problem(kind, k)) {
        return Err(ApiError::bad_request(problem).with(serde_json::json!({ "key": true })));
    }
    let key = match &pasted {
        Some(k) => k.clone(),
        None => hosted::provider_key(&app, &run.provider, kind)
            .await?
            .ok_or_else(|| {
                ApiError::bad_request(format!(
                    "Paste your {} to start the run.",
                    called(kind, &run.provider)
                ))
                .with(serde_json::json!({ "key": true }))
            })?,
    };
    let status = match c.confirm_paying(&id, &key, kind.into()).await {
        Ok(s) => s,
        Err(v2::client::Error::Refused { status: 422, said }) => {
            // The key, most likely: ask for it again.
            return Err(ApiError::bad_request(said).with(serde_json::json!({ "key": true })));
        }
        Err(e) => return Err(said(e)),
    };
    if let Some(k) = &pasted {
        hosted::keep_provider_key(&app, &run.provider, kind, Some(k)).await?;
    }
    tracing::info!(run = %id, "started a verified run the person confirmed");
    crate::counts::count(&app, "scores.started").await;
    app.publish(ServerEvent::Settings);
    Ok(Json(run_view(&app, &c, &run, status).await?))
}

/// How a run stands, task by task, and its score once it's finished.
pub async fn run(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<String>,
) -> ApiResult<Json<RunView>> {
    let c = hosted::signed_in(&app).await?;
    let run = kept_run(&app, &id).await?;
    let status = c
        .run(&id)
        .await
        .map_err(said)?
        .ok_or_else(|| ApiError::not_found("kelve.ai has no such run. Start another."))?;
    Ok(Json(run_view(&app, &c, &run, status).await?))
}

/// Stops a run, or drops an estimate; kelve.ai deletes its skills.
pub async fn cancel(
    State(app): State<Shared>,
    _me: Me,
    Path(id): Path<String>,
) -> ApiResult<Json<RunView>> {
    let c = hosted::signed_in(&app).await?;
    let run = kept_run(&app, &id).await?;
    let status = c.cancel(&id).await.map_err(said)?;
    tracing::info!(run = %id, "cancelled a verified run, as asked");
    app.publish(ServerEvent::Settings);
    Ok(Json(run_view(&app, &c, &run, status).await?))
}

/// A run this kelve asked for.
async fn kept_run(app: &Shared, id: &str) -> ApiResult<kelve_store::hosted::Run> {
    let mut conn = app.db.acquire().await?;
    kelve_store::hosted::get(&mut conn, id)
        .await?
        .ok_or_else(|| ApiError::not_found("kelve has no such run. Start another from Your agent."))
}

/// A run as its page shows it, kept as it now stands.
async fn run_view(
    app: &Shared,
    c: &Client,
    run: &kelve_store::hosted::Run,
    s: v2::RunStatus,
) -> ApiResult<RunView> {
    let (state, name) = hosted::run_state(s.state);
    // The score as the account has it, so whether it's on the page is right.
    let score = match &s.score {
        Some(id) => c
            .scores()
            .await
            .map_err(said)?
            .iter()
            .find(|x| &x.id == id)
            .map(hosted::score_view),
        None => None,
    };
    if score.as_ref().is_some_and(|v| v.verified) {
        crate::counts::count_once(app, "scores.verified", &run.id).await;
    }
    {
        // Kept with the run, so home reads it without asking kelve.ai.
        let view = score.as_ref().and_then(|v| serde_json::to_string(v).ok());
        let mut conn = app.db.acquire().await?;
        kelve_store::hosted::stands(
            &mut conn,
            &run.id,
            name,
            s.score.as_deref(),
            view.as_deref(),
        )
        .await?;
    }
    // A run that finished shows on home, and is no longer one to go back to.
    if name != run.state {
        app.publish(ServerEvent::Settings);
    }
    Ok(RunView {
        run: run.id.clone(),
        state,
        kind_name: run.kind_name.clone(),
        agent_name: run.agent_name.clone(),
        model_name: run.model_name.clone(),
        squares: s
            .tasks
            .iter()
            .map(|t| match t.state {
                v2::TaskState::Waiting => TaskSquare::Waiting,
                v2::TaskState::Running => TaskSquare::Running,
                v2::TaskState::Better => TaskSquare::Better,
                v2::TaskState::Same => TaskSquare::Same,
                v2::TaskState::Worse => TaskSquare::Worse,
            })
            .collect(),
        minutes_left: s.minutes_left,
        paused_until: s.paused.map(|p| p.until),
        why: s.why,
        score,
    })
}

// ---------------------------------------------------------------- signing in

/// What one sign-in waits with.
struct Waiting {
    app: Shared,
    service: Client,
    verifier: String,
    state: String,
    redirect: String,
    provider: String,
    done: std::sync::Mutex<Option<oneshot::Sender<()>>>,
}

impl Waiting {
    fn finish(&self) {
        if let Some(done) = self.done.lock().ok().and_then(|mut d| d.take()) {
            let _ = done.send(());
        }
    }
}

#[derive(Debug, Deserialize)]
struct Back {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

/// The browser, back from kelve.ai. Only the state kelve made, which only
/// this sign-in's address carried, is listened to.
async fn signed_in(State(w): State<Arc<Waiting>>, Query(back): Query<Back>) -> Response {
    if back.state.as_deref() != Some(w.state.as_str()) {
        return page(
            &w,
            StatusCode::BAD_REQUEST,
            "This isn’t the sign-in kelve is waiting for. Sign in again from kelve’s settings.",
        )
        .await;
    }
    let who = if w.provider == "google" {
        "Google"
    } else {
        "GitHub"
    };
    let said = match (back.code, back.error) {
        (Some(code), _) => {
            let asked = SignInCode {
                code,
                code_verifier: w.verifier.clone(),
                redirect_uri: w.redirect.clone(),
            };
            match w.service.exchange(&asked).await {
                Ok(signed) => {
                    let account = Account {
                        key: signed.key,
                        handle: signed.handle,
                    };
                    match hosted::keep_account(&w.app, Some(&account)).await {
                        Ok(()) => {
                            tracing::info!("signed in to kelve.ai");
                            Ok("Close this tab and go back to kelve.".to_string())
                        }
                        Err(e) => {
                            tracing::error!(error = %e.message, "couldn't keep kelve.ai's key");
                            Err("kelve couldn’t keep the key kelve.ai gave it. Sign in again from kelve’s settings.".to_string())
                        }
                    }
                }
                Err(e) => Err(format!("{e} Sign in again from kelve’s settings.")),
            }
        }
        (None, Some(_)) => Err(format!(
            "{who} didn’t finish signing you in. Try again from kelve’s settings."
        )),
        (None, None) => {
            Err("kelve.ai sent no code back. Sign in again from kelve’s settings.".to_string())
        }
    };
    w.finish();
    w.app.publish(ServerEvent::Settings);
    match said {
        Ok(said) => page(&w, StatusCode::OK, &said).await,
        Err(said) => page(&w, StatusCode::BAD_REQUEST, &said).await,
    }
}

/// The browser tab the sign-in ended in: the person's agent, and a line.
async fn page(w: &Waiting, status: StatusCode, said: &str) -> Response {
    let (look, _) = hosted::look_and_name(&w.app).await;
    (
        status,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "no-referrer"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
            ),
        ],
        hosted::signed_in_page(&w.app, &look, status.is_success(), said),
    )
        .into_response()
}
