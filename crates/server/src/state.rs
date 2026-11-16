//! What the server holds while it runs: its config, its person's settings,
//! the stream of events the web app listens to, the tabs open on it, and a
//! way to wake the pipeline when there's work.

use std::sync::OnceLock;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use kelve_core::views::ServerEvent;
use kelve_store::Pool;
use tokio::sync::{Notify, broadcast, watch};

use crate::config::Config;
use crate::error::{ApiError, ApiResult};
use crate::settings::Settings;

pub type Shared = Arc<App>;

pub struct App {
    pub config: Config,
    pub db: Pool,
    /// For calls out.
    pub http: reqwest::Client,
    /// The secret kelve shares with its command line.
    pub secret: String,
    settings: RwLock<Arc<Settings>>,
    /// Settings change one at a time (`update_settings`): a change read,
    /// made and written beside another would lose it.
    changing_settings: tokio::sync::Mutex<()>,
    pub events: broadcast::Sender<ServerEvent>,
    /// Wakes the pipeline: a job was added.
    pub wake: Notify,
    /// Lines are made one learning at a time, so what's learnt next sees
    /// what was learnt before, and a run asked for twice at once (by the
    /// page, and by the queue as a key is given) is learnt from once.
    pub learning: tokio::sync::Mutex<()>,
    /// The sandbox's tree changes one change at a time (`server::sandbox`),
    /// so two at once never add kelve's tasks twice, or move into a folder
    /// another is deleting.
    pub arranging: tokio::sync::Mutex<()>,
    stopping: watch::Sender<bool>,
    /// Where a new sign-in link goes: to the person, through whatever runs
    /// kelve, never back to whoever asked for it.
    hand_off: OnceLock<HandOff>,
    /// How many of kelve's jobs are running: stopping lets them finish.
    working: std::sync::atomic::AtomicUsize,
    /// How many tabs are open on kelve: each holds the event stream.
    tabs: std::sync::atomic::AtomicUsize,
    /// When a tab was last there: its stream ended, or a tab out of sight
    /// said it's still open. kelve's start, to begin with.
    seen: std::sync::Mutex<Instant>,
    /// Signing in to the person's account, while their browser has it.
    signing_in: std::sync::atomic::AtomicBool,
    /// The agent's own files of the sessions last opened in the log, as
    /// read so far (`sessions::Readings`).
    pub readings: crate::sessions::Readings,
}

/// A tab open on kelve, until it's dropped.
#[derive(Debug)]
pub struct Tab(Shared);

impl Drop for Tab {
    fn drop(&mut self) {
        self.0
            .tabs
            .fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        self.0.here();
    }
}

/// A job running, until it's dropped.
#[derive(Debug)]
pub struct Working<'a>(&'a App);

impl Drop for Working<'_> {
    fn drop(&mut self) {
        self.0
            .working
            .fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Gives a one-time sign-in link to the person: opens their browser with
/// it, or shows it where they started kelve. Whether a browser opened.
pub type HandOff = Arc<dyn Fn(&str) -> bool + Send + Sync>;

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl App {
    pub async fn new(config: Config, db: Pool) -> Result<Shared, crate::ServeError> {
        let secret = crate::config::ensure_secret(&config.secret_file)
            .map_err(|e| crate::ServeError::Start(e.to_string()))?;
        let settings = load_settings(&db).await?;
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(120))
            .connect_timeout(Duration::from_secs(10))
            .user_agent(concat!(
                "kelve/",
                env!("CARGO_PKG_VERSION"),
                " (+https://kelve.ai)"
            ))
            .build()
            .map_err(|e| crate::ServeError::Start(e.to_string()))?;
        let (events, _) = broadcast::channel(256);
        Ok(Arc::new(App {
            config,
            db,
            http,
            secret,
            settings: RwLock::new(Arc::new(settings)),
            changing_settings: tokio::sync::Mutex::new(()),
            events,
            wake: Notify::new(),
            learning: tokio::sync::Mutex::new(()),
            arranging: tokio::sync::Mutex::new(()),
            stopping: watch::Sender::new(false),
            hand_off: OnceLock::new(),
            working: std::sync::atomic::AtomicUsize::new(0),
            tabs: std::sync::atomic::AtomicUsize::new(0),
            seen: std::sync::Mutex::new(Instant::now()),
            signing_in: std::sync::atomic::AtomicBool::new(false),
            readings: crate::sessions::Readings::default(),
        }))
    }

    /// Sets where sign-in links go, once.
    pub fn set_hand_off(&self, hand_off: HandOff) {
        let _ = self.hand_off.set(hand_off);
    }

    /// Gives a sign-in link to the person. Whether a browser opened; with
    /// nowhere to give it, it goes nowhere.
    pub fn hand_off(&self, link: &str) -> bool {
        self.hand_off.get().is_some_and(|give| give(link))
    }

    pub fn settings(&self) -> Arc<Settings> {
        self.settings.read().map(|s| s.clone()).unwrap_or_default()
    }

    /// Saves the person's settings, whole. For a change to some of them,
    /// `update_settings`, which reads and writes under one lock.
    pub async fn save_settings(&self, settings: Settings) -> ApiResult<()> {
        let value = serde_json::to_value(&settings).map_err(ApiError::internal)?;
        let mut conn = self.db.acquire().await?;
        kelve_store::settings::put(&mut conn, &value).await?;
        if let Ok(mut s) = self.settings.write() {
            *s = Arc::new(settings);
        }
        Ok(())
    }

    /// Changes the person's settings: `change` is given them as they are
    /// now and changes what it's about, and they're saved. One change at a
    /// time, so two made together both hold. The settings as they are
    /// after; a change that says what's wrong saves nothing.
    pub async fn update_settings(
        &self,
        change: impl FnOnce(&mut Settings) -> ApiResult<()>,
    ) -> ApiResult<Arc<Settings>> {
        let _one = self.changing_settings.lock().await;
        let mut settings = (*self.settings()).clone();
        change(&mut settings)?;
        self.save_settings(settings).await?;
        Ok(self.settings())
    }

    /// Reads the settings again, after something outside the settings page
    /// changed them, such as deleting everything.
    pub async fn reload(&self) -> ApiResult<()> {
        let settings = load_settings(&self.db).await?;
        if let Ok(mut s) = self.settings.write() {
            *s = Arc::new(settings);
        }
        Ok(())
    }

    /// Tells the web app something changed.
    pub fn publish(&self, event: ServerEvent) {
        // Nobody listening is fine.
        let _ = self.events.send(event);
    }

    /// Starts stopping: live streams end, so tabs left open don't hold
    /// kelve up.
    pub fn stop(&self) {
        self.stopping.send_replace(true);
    }

    pub fn is_stopping(&self) -> bool {
        *self.stopping.borrow()
    }

    /// Counts a job as running until what this gives is dropped.
    pub fn working(&self) -> Working<'_> {
        self.working
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Working(self)
    }

    /// Waits until no job is running, for up to `most`. Whether none is.
    pub async fn jobs_done(&self, most: Duration) -> bool {
        let since = std::time::Instant::now();
        while self.working.load(std::sync::atomic::Ordering::SeqCst) > 0 {
            if since.elapsed() >= most {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        true
    }

    /// Counts a tab as open until what this gives is dropped.
    pub fn tab(self: &Arc<Self>) -> Tab {
        self.tabs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Tab(self.clone())
    }

    /// A tab is there now.
    pub fn here(&self) {
        if let Ok(mut seen) = self.seen.lock() {
            *seen = Instant::now();
        }
    }

    /// How long kelve has been without a tab: none while one is open.
    pub fn idle_for(&self) -> Option<Duration> {
        if self.tabs.load(std::sync::atomic::Ordering::SeqCst) > 0 {
            return None;
        }
        self.seen.lock().ok().map(|seen| seen.elapsed())
    }

    /// Starts signing in, unless it's started already. Whether this started it.
    pub fn start_signing_in(&self) -> bool {
        !self
            .signing_in
            .swap(true, std::sync::atomic::Ordering::SeqCst)
    }

    pub fn end_signing_in(&self) {
        self.signing_in
            .store(false, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn is_signing_in(&self) -> bool {
        self.signing_in.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Ready once kelve has started stopping.
    pub async fn stopped(&self) {
        let _ = self
            .stopping
            .subscribe()
            .wait_for(|stopping| *stopping)
            .await;
    }
}

async fn load_settings(db: &Pool) -> Result<Settings, kelve_store::Error> {
    let mut conn = db.acquire().await?;
    let value = kelve_store::settings::get(&mut conn).await?;
    // Nothing kept yet: a new install, with every default.
    if value.as_object().is_some_and(serde_json::Map::is_empty) {
        return Ok(Settings::default());
    }
    Ok(serde_json::from_value(value).unwrap_or_else(|e| {
        tracing::error!(error = %e, "the saved settings don't read, so kelve starts without them");
        Settings::default()
    }))
}
