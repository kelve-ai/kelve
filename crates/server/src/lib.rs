//! kelve's local service: it keeps what the person's agent handed over and
//! asks it for a debrief (`agent_loop`), learns the person's skills from
//! what they correct (`agent_loop::learn`), hands those skills to their
//! agents through the hook (`moment`), and serves the
//! web app, on the person's own computer (docs/architecture.md).

pub mod agent;
pub mod agent_loop;
pub mod answers;
pub mod api;
pub mod auth;
pub mod check_runner;
pub mod check_runs;
pub mod code;
pub mod compare;
pub mod config;
pub mod counts;
pub mod crypto;
pub mod debriefs;
pub mod decisions;
pub mod earlier;
pub mod error;
pub mod expand;
pub mod first_run;
pub mod handoff;
pub mod handover;
pub mod home;
pub mod hooks;
pub mod hosted;
pub mod how_you_work;
pub mod log;
pub mod model;
pub mod moment;
pub mod persona;
pub mod pipeline;
pub mod problems;
pub mod reader;
pub mod results;
pub mod run_env;
pub mod settings;
pub mod skill_checks;
pub mod skills_home;
pub mod skills_sync;
pub mod spec;
pub mod state;
pub mod teach;
pub mod trace;
pub mod under_part;
pub mod updates;
pub mod v2jobs;
pub mod web;
pub mod working;
pub mod your_agent;

use std::future::IntoFuture;
use std::time::Duration;

use axum::Router;
use axum::http::{HeaderValue, header};
use axum::routing::get;
use tower_http::compression::CompressionLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

pub use config::{Config, ConfigError};
pub use state::{App, Shared};

/// The most a request may carry.
const BODY_LIMIT: usize = 4 * 1024 * 1024;

/// What kelve's pages may load and run: only kelve's own, nothing inline
/// but styles, and never anything a model wrote. Only kelve's own pages may
/// frame it: the first run shows the example in one.
const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
img-src 'self' data:; connect-src 'self'; font-src 'self'; frame-ancestors 'self'; \
base-uri 'none'; form-action 'self'; object-src 'none'";

/// Every route kelve serves.
pub fn router(app: Shared) -> Router {
    Router::new()
        .nest("/api", api::router())
        .route("/signin", get(auth::sign_in))
        .route("/healthz", get(|| async { "ok" }))
        .fallback(web::serve)
        // Gzipped for a browser that takes it: the web app's scripts and
        // kelve's answers alike. Not the event stream, which its default
        // leaves alone, so each event reaches the page as it's sent.
        .layer(CompressionLayer::new())
        .layer(RequestBodyLimitLayer::new(BODY_LIMIT))
        .layer(axum::middleware::from_fn_with_state(
            app.clone(),
            auth::guard,
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::REFERRER_POLICY,
            HeaderValue::from_static("same-origin"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CSP),
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(app)
}

/// Opens and migrates the store, and starts the work done in the background.
async fn start(config: Config) -> Result<Shared, ServeError> {
    let db = kelve_store::open(&config.store).await?;
    kelve_store::migrate_file(&db, &config.store).await?;
    let app = App::new(config, db).await?;
    // The first skill follows the first answer, in a store from before it did.
    if let Err(e) = first_run::repair(&app).await {
        tracing::warn!(error = %e.message, "couldn't check the first skill against the first answer");
    }
    // How you work, in a store from when it was Everywhere, and checked.
    if let Err(e) = how_you_work::settle(&app).await {
        tracing::warn!(error = %e.message, "couldn't put the How you work skill right");
    }
    problems::watch(&app.config.data);
    pipeline::start(&app);
    model::start(&app);
    counts::start(&app);
    hosted::start(&app);
    updates::start(&app);
    skills_sync::start(&app);
    hooks::up_to_date(&app.config.agents_home, &app.config.claude_dir);
    // Skills linked into agents' folders, in step with what's on disk now.
    agent_loop::links::sent_in_step(&app).await;
    agent_loop::links::sync_setting(&app).await;
    // Comparisons a restart left go on.
    if let Err(e) = compare::resume(&app).await {
        tracing::warn!(error = %e.message, "couldn't pick up the comparisons going");
    }
    Ok(app)
}

/// Runs kelve: opens and migrates the store, starts the pipeline, and serves until
/// told to stop. `hand_off` gives the person each one-time sign-in link:
/// the first as kelve starts listening, and each one `kelve open` asks for
/// after. It opens their browser, or shows the link where they started
/// kelve, and says whether a browser opened.
pub async fn serve(
    config: Config,
    hand_off: impl Fn(&str) -> bool + Send + Sync + 'static,
) -> Result<(), ServeError> {
    let bind = config.bind;
    let app = start(config).await?;
    app.set_hand_off(std::sync::Arc::new(hand_off));
    let listener = tokio::net::TcpListener::bind(bind).await?;
    let link = auth::new_link(&app)
        .await
        .map_err(|e| ServeError::Start(e.message))?;
    app.hand_off(&link);
    tracing::info!(url = %app.config.url, %bind, "kelve is running");
    let stopping = app.clone();
    let server = axum::serve(listener, router(app.clone()))
        .with_graceful_shutdown(async move {
            // A signal, or `kelve stop`.
            tokio::select! {
                () = shutdown() => {},
                () = stopping.stopped() => {},
            }
            stopping.stop();
        })
        .into_future();
    // Requests in flight get a few seconds. One that takes longer doesn't
    // keep kelve running, and pressing Ctrl+C again stops it at once.
    let grace = async {
        app.stopped().await;
        tokio::select! {
            () = tokio::time::sleep(GRACE) => {},
            _ = tokio::signal::ctrl_c() => {},
        }
    };
    tokio::select! {
        served = server => served?,
        () = grace => tracing::warn!("stopped with requests still in flight"),
    }
    // A check's runs end, group and all: kelve started them, so none goes
    // on without it. Its check runs again from the start when kelve does.
    app.runner.stop_all();
    // Jobs running finish too, so what they did is kept, as when `kelve
    // update` restarts kelve. One cut short runs again from the start.
    tokio::select! {
        done = app.jobs_done(JOBS_GRACE) => if !done {
            tracing::warn!("stopped with jobs still running; they run again when kelve starts");
        },
        _ = tokio::signal::ctrl_c() => {},
    }
    // With no check's runs left going, nothing of them is kept on disk:
    // every base, warm build and cloned cache goes, to be made again by the
    // next check.
    if !app.runner.any() {
        check_runs::clear(&check_runs::dir(&app));
    }
    Ok(())
}

/// How long requests in flight get to finish once kelve is told to stop.
const GRACE: Duration = Duration::from_secs(5);

/// How long jobs running get to finish after that.
const JOBS_GRACE: Duration = Duration::from_secs(20);

async fn shutdown() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    let pressed = tokio::select! {
        () = ctrl_c => true,
        () = terminate => false,
    };
    let wait = GRACE.as_secs();
    if pressed {
        tracing::info!(
            "stopping; finishing requests in flight, for up to {wait} seconds (Ctrl+C again stops now)"
        );
    } else {
        tracing::info!("stopping; finishing requests in flight, for up to {wait} seconds");
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
}

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error(transparent)]
    Store(#[from] kelve_store::Error),
    #[error("couldn't listen: {0}")]
    Io(#[from] std::io::Error),
    #[error("couldn't start: {0}")]
    Start(String),
}
