//! What the server holds while it runs: its config, its person's settings,
//! the stream of events the web app listens to, and a way to wake the
//! pipeline when there's work.

use std::sync::OnceLock;
use std::sync::{Arc, RwLock};
use std::time::Duration;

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
    /// kelve's hosted service, version 1 of its API, unless the install
    /// has none: only the weekly counts go to it, when the person says yes
    /// (`counts`).
    pub graph: Option<kelve_graph_api::client::Client>,
    /// kelve.ai from the app: a sign-in to it under way.
    pub hosted: crate::hosted::Hosted,
    /// The secret kelve shares with its command line.
    pub secret: String,
    settings: RwLock<Arc<Settings>>,
    /// Settings change one at a time (`update_settings`): a change read,
    /// made and written beside another would lose it.
    changing_settings: tokio::sync::Mutex<()>,
    pub events: broadcast::Sender<ServerEvent>,
    /// Wakes the pipeline: a job was added.
    pub wake: Notify,
    stopping: watch::Sender<bool>,
    /// Where a new sign-in link goes: to the person, through whatever runs
    /// kelve, never back to whoever asked for it.
    hand_off: OnceLock<HandOff>,
    /// How many of kelve's jobs are running: stopping lets them finish.
    working: std::sync::atomic::AtomicUsize,
    /// When a tab last said it's open, and what's handed over for one to show.
    tabs: std::sync::Mutex<Tabs>,
    /// kelve's jobs session, as `kelve wait` keeps it up: one at a time.
    jobs: std::sync::Mutex<Jobs>,
    /// The repositories read for exploring the code beside a debrief.
    pub code: crate::code::Indexes,
}

/// How long after kelve last heard from its jobs session it's taken to be
/// doing kelve's jobs still: ten minutes. `kelve wait` asks every two
/// seconds, and ends within minutes to be run again; between, the session
/// does a job, which it may hold ten minutes without a word
/// (`asks::LEASE_MS`), calling kelve as it takes it, says how far it's got
/// and hands it in. A check's runs are heard as they write their
/// transcripts too (`check_runs::heard_lately`), so a long run is never
/// taken for a session gone quiet.
pub const JOBS_SESSION_GONE: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// kelve's jobs session: the one session the person started to do kelve's
/// jobs, as `kelve wait` named it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobsSession {
    /// Who it is, from the agent and its session or folder: the same each
    /// time it runs `kelve wait`.
    pub key: String,
    pub agent: String,
    pub model: Option<String>,
    /// The folder it runs in.
    pub folder: String,
    /// When it started, and when kelve last heard from it, in ms since 1970.
    pub since: i64,
    pub seen_at: i64,
    /// Its session of kelve's tools, once it took a job saying it's doing
    /// them as they come: its later calls are its own too.
    pub tools: Option<String>,
}

/// The jobs session, and the one before it, when a newer took its place:
/// that one is told to stop.
#[derive(Debug, Default)]
struct Jobs {
    session: Option<JobsSession>,
    seen: Option<std::time::Instant>,
    replaced: Option<String>,
    /// The day kelve last had a working session tell the person how to
    /// start one, when none was.
    told_how: Option<chrono::NaiveDate>,
}

impl Jobs {
    fn active(&self) -> Option<&JobsSession> {
        self.session
            .as_ref()
            .filter(|_| self.seen.is_some_and(|at| at.elapsed() < JOBS_SESSION_GONE))
    }
}

/// The tabs kelve has open in the person's browser, as far as it can tell. A
/// tab out of sight closes its stream, as browsers allow so few of them, so
/// each says it's there now and then, and shows what's waiting when it's back.
#[derive(Debug, Default)]
struct Tabs {
    seen: Option<std::time::Instant>,
    /// What's handed over and not yet shown, and when, in ms since 1970.
    waiting: Option<(i64, i64)>,
}

/// How long after a tab last said it's there it's taken to be open: browsers
/// slow a hidden tab's timers to about once a minute, and it says so every 30
/// seconds, so this allows for a slow one.
const TAB_GONE: std::time::Duration = std::time::Duration::from_secs(150);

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
        let graph = match config.endpoints.graph.as_str() {
            "" => None,
            url => Some(
                kelve_graph_api::client::Client::new(url, None)
                    .map_err(|e| crate::ServeError::Start(e.to_string()))?,
            ),
        };
        let (events, _) = broadcast::channel(256);
        Ok(Arc::new(App {
            config,
            db,
            http,
            graph,
            hosted: crate::hosted::Hosted::default(),
            secret,
            settings: RwLock::new(Arc::new(settings)),
            changing_settings: tokio::sync::Mutex::new(()),
            events,
            wake: Notify::new(),
            stopping: watch::Sender::new(false),
            hand_off: OnceLock::new(),
            working: std::sync::atomic::AtomicUsize::new(0),
            tabs: std::sync::Mutex::default(),
            jobs: std::sync::Mutex::default(),
            code: crate::code::Indexes::default(),
        }))
    }

    /// A session's `kelve wait` asked whether any of kelve's jobs wait: it's
    /// kelve's jobs session now, the newest taking the place of any before
    /// it, unless it's the one a newer took the place of, which is told
    /// another is (false). A page that's open hears when one comes.
    pub fn jobs_session_seen(&self, who: JobsSession) -> bool {
        let (came, mine) = {
            let mut jobs = self.jobs.lock().unwrap_or_else(|p| p.into_inner());
            let active = jobs.active().cloned();
            match active {
                Some(now) if now.key == who.key => {
                    // The name it gave, unless it gave none this time.
                    let agent = if who.agent == "agent" {
                        now.agent.clone()
                    } else {
                        who.agent.clone()
                    };
                    jobs.session = Some(JobsSession {
                        agent,
                        model: who.model.or(now.model),
                        seen_at: who.seen_at,
                        tools: now.tools.clone(),
                        ..now
                    });
                    jobs.seen = Some(std::time::Instant::now());
                    (false, true)
                }
                Some(_) if jobs.replaced.as_deref() == Some(who.key.as_str()) => (false, false),
                active => {
                    jobs.replaced = active.map(|a| a.key);
                    // The same session back after a quiet spell keeps its name.
                    let mut who = who;
                    if who.agent == "agent"
                        && let Some(was) = jobs.session.as_ref().filter(|s| s.key == who.key)
                    {
                        who.agent = was.agent.clone();
                    }
                    jobs.session = Some(who);
                    jobs.seen = Some(std::time::Instant::now());
                    (true, true)
                }
            }
        };
        if came {
            self.publish(ServerEvent::Agent);
        }
        mine
    }

    /// kelve heard from its jobs session as it took or handed in a job,
    /// through its session of kelve's tools, when it says.
    pub fn jobs_session_heard(&self, tools: Option<&str>) {
        let mut jobs = self.jobs.lock().unwrap_or_else(|p| p.into_inner());
        if jobs.active().is_some() {
            jobs.seen = Some(std::time::Instant::now());
            if let Some(s) = jobs.session.as_mut() {
                s.seen_at = kelve_store::now();
                if let Some(t) = tools {
                    s.tools = Some(t.to_string());
                }
            }
        }
    }

    /// kelve heard from the session `key` names, through a job it holds: it
    /// said how far it's got, or handed it in. When that's the jobs
    /// session, it's doing kelve's jobs still, even after a quiet spell.
    pub fn jobs_session_heard_from(&self, key: &str) {
        let came = {
            let mut jobs = self.jobs.lock().unwrap_or_else(|p| p.into_inner());
            let was = jobs.active().is_some();
            match jobs.session.as_mut() {
                Some(s) if s.key == key => {
                    s.seen_at = kelve_store::now();
                    jobs.seen = Some(std::time::Instant::now());
                    !was
                }
                _ => false,
            }
        };
        if came {
            self.publish(ServerEvent::Agent);
        }
    }

    /// kelve's jobs session, when one is doing kelve's jobs now: heard from
    /// in the last ten minutes, itself or through a check's run it started.
    pub fn jobs_session(&self) -> Option<JobsSession> {
        let mut jobs = self.jobs.lock().unwrap_or_else(|p| p.into_inner());
        if jobs.active().is_none()
            && jobs.session.is_some()
            && let Some(ago) = crate::check_runs::heard_lately(&self.config.data)
            && ago < JOBS_SESSION_GONE
        {
            let at = std::time::Instant::now().checked_sub(ago);
            jobs.seen = at.or(jobs.seen);
            if let Some(s) = jobs.session.as_mut() {
                s.seen_at = kelve_store::now() - i64::try_from(ago.as_millis()).unwrap_or(0);
            }
        }
        jobs.active().cloned()
    }

    /// The latest jobs session, active or not, since kelve started.
    pub fn jobs_session_latest(&self) -> Option<JobsSession> {
        self.jobs
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .session
            .clone()
    }

    /// Whether a jobs session is doing kelve's jobs now.
    pub fn jobs_session_here(&self) -> bool {
        self.jobs_session().is_some()
    }

    /// Whether to have a working session tell the person how to start a
    /// jobs session: once a day, and only while none is.
    pub fn tell_how_to_start_jobs(&self, today: chrono::NaiveDate) -> bool {
        let mut jobs = self.jobs.lock().unwrap_or_else(|p| p.into_inner());
        if jobs.active().is_some() || jobs.told_how == Some(today) {
            return false;
        }
        jobs.told_how = Some(today);
        true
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

    fn tabs(&self) -> std::sync::MutexGuard<'_, Tabs> {
        self.tabs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A tab says it's open.
    pub fn tab_here(&self) {
        self.tabs().seen = Some(std::time::Instant::now());
    }

    /// A tab closes: another may still say it's here.
    pub fn tab_gone(&self) {
        self.tabs().seen = None;
    }

    /// Shows what was opened in a tab the person has, if one's open: at once
    /// where one's in sight, and otherwise when they come back to it. Whether
    /// one was.
    pub fn show_in_tab(&self, opened: i64) -> bool {
        {
            let mut tabs = self.tabs();
            if !tabs.seen.is_some_and(|at| at.elapsed() < TAB_GONE) {
                return false;
            }
            let at = chrono::Utc::now().timestamp_millis();
            tabs.waiting = Some((opened, at));
            drop(tabs);
            self.publish(ServerEvent::Show { opened, at });
        }
        true
    }

    /// What's handed over and waiting for a tab to show it.
    pub fn tab_waiting(&self) -> Option<(i64, i64)> {
        self.tabs().waiting
    }

    /// A tab has shown it, or left it alone as the person was typing there.
    pub fn tab_showed(&self, opened: i64) {
        let mut tabs = self.tabs();
        if tabs.waiting.is_some_and(|(waiting, _)| waiting == opened) {
            tabs.waiting = None;
        }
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
    let mut settings: Settings = serde_json::from_value(value).unwrap_or_else(|e| {
        tracing::error!(error = %e, "the saved settings don't read, so kelve starts without them");
        Settings::default()
    });
    // Checks kept as waiting for a yes run unasked now.
    settings.checks = settings.checks.now();
    Ok(settings)
}
