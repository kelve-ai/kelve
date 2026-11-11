//! kelve's own model, on the person's key. The person chooses a provider
//! and a model in Settings, and gives kelve an API key, which it seals with
//! the install's key before keeping it, never sends back to the browser and
//! never logs. kelve's own jobs (the kinds in [`OWN`]) are done by this
//! model, not by the person's agent: `worker` takes them as they're kept,
//! and hands each answer in through the same shape check the agent's go
//! through (`agent::keep`), so nothing downstream changes.
//!
//! A provider gets only a job's instructions and its material: fenced, and
//! with secrets stripped again before it leaves. Nothing kelve sends or gets
//! back is logged, only the kind of job, a status and the tokens it took.
//! What each call costs is kept (`model_usage`), and past the person's daily
//! limit kelve's own jobs wait until the next day.

pub mod worker;

use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use chrono::{Datelike, Duration as Days, TimeZone};
use kelve_core::model::{
    self as core, ModelChecked, ModelIn, ModelOption, ModelProvider, ModelUse, ModelView,
};
use kelve_core::views::ServerEvent;
use serde_json::Value;
use tokio::sync::Notify;

use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// The kinds of job kelve's own model does, never the person's agent. To
/// give a kind to kelve's model, add its name here: its instructions
/// (`core::instructions`), its material and its shape check
/// (`agent::shape`) stay as they are. Kept in the store as kelve starts
/// (`own_kinds`), so what waits for the agent leaves them out.
pub const OWN: &[&str] = &kelve_core::instructions::OWN_NAMES;

/// How kelve names itself as the one that answered a job.
pub const KELVE: &str = "kelve";

/// What kelve holds for its model while it runs: what wakes the worker,
/// what last stopped it, and the client its calls go through.
#[derive(Debug, Default)]
pub struct Kept {
    /// Wakes the worker: a job was kept, or the key or limit changed.
    pub wake: Notify,
    /// Why kelve's model last couldn't do a job, in a full sentence, until
    /// one goes through or the key changes.
    problem: Mutex<Option<String>>,
    http: OnceLock<reqwest::Client>,
}

impl Kept {
    fn http(&self) -> &reqwest::Client {
        self.http.get_or_init(|| {
            reqwest::Client::builder()
                // A model's answer can take minutes.
                .timeout(Duration::from_secs(10 * 60))
                .connect_timeout(Duration::from_secs(10))
                .user_agent(concat!("kelve/", env!("CARGO_PKG_VERSION")))
                .build()
                .unwrap_or_default()
        })
    }

    pub fn problem(&self) -> Option<String> {
        self.problem.lock().ok().and_then(|p| p.clone())
    }

    fn said(&self, problem: Option<String>) {
        if let Ok(mut p) = self.problem.lock() {
            *p = problem;
        }
    }
}

/// A job for kelve's model: what kind it is (`explain@2`), its
/// instructions, its material, and the shape its answer must fit.
pub struct Job {
    pub kind: String,
    pub instructions: String,
    pub material: Value,
    pub shape: Shape,
}

/// The shape an answer must fit: a JSON Schema, which the provider holds
/// the model to, and kelve's own check of it, which says why not in a
/// sentence the model can act on.
pub struct Shape {
    pub schema: Value,
    pub check: Option<Check>,
}

/// kelve's own check of an answer: why it doesn't fit, in a sentence.
pub type Check = Box<dyn Fn(&Value) -> Result<(), String> + Send + Sync>;

// What a job holds is never printed: its kind only.
impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Job")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Shape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shape")
            .field("checked", &self.check.is_some())
            .finish_non_exhaustive()
    }
}

/// kelve's model's answer: its value, what it took, and which model gave it.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub value: Value,
    pub tokens_in: i64,
    pub tokens_out: i64,
    pub model: String,
}

/// Why kelve's model gave no answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// No key is kept for the provider chosen.
    NoKey,
    /// Today's use has reached the person's limit.
    OverLimit,
    /// The answer didn't fit, twice: why, and the last answer.
    Shape {
        why: String,
        value: Value,
        tokens_in: i64,
        tokens_out: i64,
    },
    /// Anything else, in a full sentence that says what to do.
    Stopped(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoKey => f.write_str("kelve’s model needs a key. Add one in Settings."),
            Error::OverLimit => f.write_str(
                "Today’s limit for kelve’s model is reached, so its jobs wait until tomorrow. Raise the daily limit to carry on now.",
            ),
            Error::Shape { why, .. } => write!(
                f,
                "kelve’s model answered twice in a shape kelve couldn’t take: {why}"
            ),
            Error::Stopped(said) => f.write_str(said),
        }
    }
}

impl From<kelve_store::Error> for Error {
    fn from(e: kelve_store::Error) -> Self {
        ApiError::from(e).into()
    }
}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        ApiError::from(e).into()
    }
}

impl From<ApiError> for Error {
    fn from(e: ApiError) -> Self {
        tracing::warn!(error = %e.message, "kelve's model couldn't reach the store");
        Error::Stopped("Something went wrong inside kelve. It tries again soon.".into())
    }
}

/// The name a provider's key is kept under, sealed.
fn secret_name(provider: ModelProvider) -> String {
    format!("keys.model.{}", provider.name())
}

/// The key kept for a provider, unsealed: it goes nowhere but that
/// provider.
async fn key(app: &Shared, provider: ModelProvider) -> ApiResult<Option<String>> {
    let mut conn = app.db.acquire().await?;
    let sealed = kelve_store::settings::secret(&mut conn, &secret_name(provider)).await?;
    Ok(sealed
        .and_then(|s| app.config.key.open(&s))
        .and_then(|b| String::from_utf8(b).ok()))
}

/// Keeps a provider's key, sealed with the install's key, or forgets it.
async fn keep_key(app: &Shared, provider: ModelProvider, key: Option<&str>) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    match key {
        Some(k) => {
            let sealed = app.config.key.seal(k.as_bytes());
            kelve_store::settings::put_secret(&mut conn, &secret_name(provider), &sealed).await?;
        }
        None => kelve_store::settings::delete_secret(&mut conn, &secret_name(provider)).await?,
    }
    Ok(())
}

/// Whether kelve's model can do its jobs: a key is kept for the provider
/// the person chose.
pub async fn ready(app: &Shared) -> bool {
    let provider = app.settings().model_provider;
    matches!(key(app, provider).await, Ok(Some(_)))
}

/// kelve's model, as the person chose it, with their key: an Anthropic
/// client or an OpenAI one behind one type.
pub struct Model {
    pub provider: ModelProvider,
    pub model: &'static str,
    key: String,
    base: String,
    http: reqwest::Client,
}

impl std::fmt::Debug for Model {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Model")
            .field("provider", &self.provider)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

/// How many times a call is made when the provider is busy, and the
/// longest kelve waits between.
const TRIES: u32 = 3;
const LONGEST_WAIT: Duration = Duration::from_secs(20);

impl Model {
    /// kelve's model as the person chose it, or None with no key kept.
    pub async fn of(app: &Shared) -> ApiResult<Option<Model>> {
        let settings = app.settings();
        let provider = settings.model_provider;
        Ok(key(app, provider).await?.map(|key| Model {
            provider,
            model: provider.model(&settings.model),
            key,
            base: app
                .config
                .endpoints
                .model
                .clone()
                .unwrap_or_else(|| provider.base().to_string()),
            http: app.model.http().clone(),
        }))
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let url = format!("{}{path}", self.base.trim_end_matches('/'));
        let r = self.http.request(method, url);
        match self.provider {
            ModelProvider::Anthropic => {
                let r = r
                    .header("x-api-key", &self.key)
                    .header("anthropic-version", core::ANTHROPIC_VERSION);
                match core::anthropic_beta(self.model) {
                    Some(beta) => r.header("anthropic-beta", beta),
                    None => r,
                }
            }
            ModelProvider::OpenAi => r.bearer_auth(&self.key),
        }
    }

    /// One call, made again with a short wait while the provider is busy
    /// or rate limits it: its answer as JSON, or what to tell the person.
    async fn send(
        &self,
        kind: &str,
        request: impl Fn() -> reqwest::RequestBuilder,
    ) -> Result<Value, Error> {
        let who = self.provider.shown();
        let mut last = String::new();
        for attempt in 0..TRIES {
            let sent = request().send().await;
            let res = match sent {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!(
                        kind,
                        provider = self.provider.name(),
                        timeout = e.is_timeout(),
                        "couldn't reach kelve's model"
                    );
                    last = format!("kelve couldn’t reach {who}. It tries again soon.");
                    wait(attempt, None).await;
                    continue;
                }
            };
            let status = res.status().as_u16();
            let after = res
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse::<f64>().ok());
            if res.status().is_success() {
                return res.json::<Value>().await.map_err(|_| {
                    tracing::warn!(
                        kind,
                        provider = self.provider.name(),
                        "kelve's model answered with something that isn't JSON"
                    );
                    Error::Stopped(format!(
                        "{who} answered with something kelve couldn’t read. It tries again soon."
                    ))
                });
            }
            tracing::info!(
                kind,
                provider = self.provider.name(),
                status,
                attempt,
                "kelve's model turned a call away"
            );
            match status {
                401 | 403 => {
                    return Err(Error::Stopped(format!(
                        "{who} turned the key away. Check it, or paste a new one, in Settings."
                    )));
                }
                404 => {
                    return Err(Error::Stopped(format!(
                        "{who} doesn’t offer {} to this key. Choose another model in Settings.",
                        self.model
                    )));
                }
                402 => {
                    return Err(Error::Stopped(format!(
                        "{who} says the account behind the key needs paying for. Add credit there, then kelve carries on."
                    )));
                }
                429 | 500 | 502 | 503 | 504 | 529 => {
                    last = format!(
                        "{who} is busy or limiting this key just now. kelve tries again soon."
                    );
                    wait(attempt, after).await;
                }
                _ => {
                    return Err(Error::Stopped(format!(
                        "{who} turned kelve’s request away. kelve tries again later."
                    )));
                }
            }
        }
        Err(Error::Stopped(last))
    }

    /// One answer to a job's message: the model's reply.
    async fn call(
        &self,
        kind: &str,
        system: &str,
        user: &str,
        schema: &Value,
    ) -> Result<core::Reply, Error> {
        match self.provider {
            ModelProvider::Anthropic => {
                let body = core::anthropic_body(self.model, system, user, schema);
                let got = self
                    .send(kind, || {
                        self.request(reqwest::Method::POST, "/v1/messages")
                            .json(&body)
                    })
                    .await?;
                Ok(core::anthropic_reply(&got, self.model))
            }
            ModelProvider::OpenAi => {
                let body = core::openai_body(self.model, kind, system, user, schema);
                let got = self
                    .send(kind, || {
                        self.request(reqwest::Method::POST, "/v1/responses")
                            .json(&body)
                    })
                    .await?;
                Ok(core::openai_reply(&got, self.model))
            }
        }
    }

    /// Checks the key and the model with the smallest call there is, one
    /// that costs nothing: asking the provider about the model.
    pub async fn check(&self) -> Result<(), Error> {
        let path = format!("/v1/models/{}", self.model);
        self.send("check", || self.request(reqwest::Method::GET, &path))
            .await
            .map(|_| ())
    }
}

/// Waits before calling again: as long as the provider asked, up to a
/// limit, else a little longer each time.
async fn wait(attempt: u32, asked: Option<f64>) {
    let wait = match asked {
        Some(s) if s.is_finite() && s >= 0.0 => Duration::from_secs_f64(s).min(LONGEST_WAIT),
        _ => Duration::from_secs(4u64.pow(attempt)).min(LONGEST_WAIT),
    };
    tokio::time::sleep(wait).await;
}

/// Asks kelve's model to do a job. Its material is stripped of secrets
/// again and fenced; its instructions go first, so the provider caches
/// them. An answer that doesn't fit is asked for once more, saying why; a
/// second that doesn't is an error. Each call's cost is kept.
pub async fn ask(app: &Shared, job: Job) -> Result<Answer, Error> {
    let model = Model::of(app).await?.ok_or(Error::NoKey)?;
    let system = core::system(&job.instructions);
    let material = kelve_core::redact::redact_value(&job.material);
    let mut retry: Option<String> = None;
    let (mut tokens_in, mut tokens_out) = (0, 0);
    loop {
        if over_limit(app).await? {
            return Err(Error::OverLimit);
        }
        let user = core::user(&job.kind, &material, retry.as_deref());
        let reply = model
            .call(&job.kind, &system, &user, &job.shape.schema)
            .await?;
        tokens_in += reply.tokens_in;
        tokens_out += reply.tokens_out;
        {
            let mut conn = app.db.acquire().await?;
            kelve_store::model::used(
                &mut conn,
                &kelve_store::model::Used {
                    kind: &job.kind,
                    provider: model.provider.name(),
                    model: &reply.model,
                    tokens_in: reply.tokens_in,
                    tokens_out: reply.tokens_out,
                    cached_in: reply.cached_in,
                },
            )
            .await?;
        }
        tracing::info!(
            kind = %job.kind,
            provider = model.provider.name(),
            tokens_in = reply.tokens_in,
            tokens_out = reply.tokens_out,
            cached_in = reply.cached_in,
            "kelve's model answered"
        );
        let Some(text) = reply.text else {
            return Err(Error::Stopped(
                reply
                    .stopped
                    .unwrap_or_else(|| "The model gave no answer.".into()),
            ));
        };
        let checked = match serde_json::from_str::<Value>(text.trim()) {
            Ok(value) => {
                let value = match model.provider {
                    ModelProvider::OpenAi => core::without_nulls(&job.shape.schema, &value),
                    ModelProvider::Anthropic => value,
                };
                let fits = match (&job.shape.check, value.is_object()) {
                    (_, false) => Err(
                        "The answer must be one JSON object, in the shape the job gives."
                            .to_string(),
                    ),
                    (Some(check), true) => check(&value),
                    (None, true) => Ok(()),
                };
                match fits {
                    Ok(()) => {
                        return Ok(Answer {
                            value,
                            tokens_in,
                            tokens_out,
                            model: reply.model,
                        });
                    }
                    Err(why) => (why, value),
                }
            }
            Err(_) => (
                "The answer must be one JSON object, in the shape the job gives.".to_string(),
                Value::Null,
            ),
        };
        let (why, value) = checked;
        tracing::info!(kind = %job.kind, again = retry.is_none(), "kelve's model's answer didn't fit");
        if retry.is_some() {
            return Err(Error::Shape {
                why,
                value,
                tokens_in,
                tokens_out,
            });
        }
        retry = Some(why);
    }
}

/// When the day the person is in began, in ms, and when their week did:
/// Monday.
fn day_and_week(app: &Shared) -> (i64, i64) {
    let today = app.config.today();
    let start = |d: chrono::NaiveDate| {
        d.and_hms_opt(0, 0, 0)
            .and_then(|t| app.config.offset.from_local_datetime(&t).single())
            .map(|t| t.timestamp_millis())
            .unwrap_or(0)
    };
    let monday = today - Days::days(i64::from(today.weekday().num_days_from_monday()));
    (start(today), start(monday))
}

/// Tokens in and out since a time.
async fn used_since(app: &Shared, since: i64) -> ApiResult<ModelUse> {
    let mut conn = app.db.acquire().await?;
    let (tokens_in, tokens_out) = kelve_store::model::used_since(&mut conn, since).await?;
    Ok(ModelUse {
        tokens_in,
        tokens_out,
    })
}

/// Whether today's use has reached the person's daily limit.
pub async fn over_limit(app: &Shared) -> ApiResult<bool> {
    let (today, _) = day_and_week(app);
    Ok(used_since(app, today).await?.total() >= app.settings().model_daily)
}

/// Makes these the kinds of job kelve's own model does: [`OWN`], as kelve
/// starts; a test gives its own.
pub async fn mark_own(app: &Shared, kinds: &[&str]) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    kelve_store::model::set_own_kinds(&mut conn, kinds).await?;
    drop(conn);
    app.model.wake.notify_one();
    Ok(())
}

/// kelve's own jobs waiting, or in hand.
pub async fn waiting(app: &Shared) -> ApiResult<i64> {
    let mut conn = app.db.acquire().await?;
    Ok(kelve_store::asks::waiting_own(&mut conn).await?)
}

/// What stops kelve's own jobs now, in a full sentence: no key while some
/// wait, the day's limit, or what last went wrong.
pub async fn stopped(app: &Shared) -> ApiResult<Option<String>> {
    let waiting = waiting(app).await?;
    if !ready(app).await {
        return Ok((waiting > 0).then(|| {
            format!(
                "{} waiting for a key. Add one, and kelve’s model does {}.",
                match waiting {
                    1 => "One of kelve’s jobs is".to_string(),
                    n => format!("{n} of kelve’s jobs are"),
                },
                if waiting == 1 { "it" } else { "them" }
            )
        }));
    }
    if over_limit(app).await? {
        return Ok(Some(Error::OverLimit.to_string()));
    }
    Ok(app.model.problem())
}

/// kelve's model as Settings shows it.
pub async fn view(app: &Shared) -> ApiResult<ModelView> {
    let settings = app.settings();
    let provider = settings.model_provider;
    let (today, week) = day_and_week(app);
    let today = used_since(app, today).await?;
    let key = key(app, provider).await?;
    Ok(ModelView {
        provider,
        providers: ModelProvider::ALL
            .iter()
            .map(|p| ModelOption {
                value: p.name().into(),
                label: p.shown().into(),
                what: String::new(),
            })
            .collect(),
        model: provider.model(&settings.model).into(),
        models: provider
            .models()
            .iter()
            .map(|(id, label, what)| ModelOption {
                value: (*id).into(),
                label: (*label).into(),
                what: (*what).into(),
            })
            .collect(),
        ready: key.is_some(),
        key: key.as_deref().map(core::masked),
        over_limit: today.total() >= settings.model_daily,
        today,
        week: used_since(app, week).await?,
        daily_limit: settings.model_daily,
        daily_limits: core::DAILY_CHOICES.to_vec(),
        waiting: waiting(app).await?,
        said: stopped(app).await?,
    })
}

/// Changes kelve's model: the provider, the model, the key or the daily
/// limit. A key is checked for its shape before it's kept, sealed; `""`
/// forgets it.
pub async fn change(app: &Shared, change: ModelIn) -> ApiResult<ModelView> {
    let provider = change.provider.unwrap_or(app.settings().model_provider);
    if let Some(m) = change.model.as_deref()
        && !provider.models().iter().any(|(id, _, _)| *id == m)
    {
        return Err(ApiError::bad_request(format!(
            "kelve doesn’t offer that model from {}. Choose one of those shown.",
            provider.shown()
        )));
    }
    if let Some(limit) = change.daily_limit
        && !(10_000..=1_000_000_000).contains(&limit)
    {
        return Err(ApiError::bad_request(
            "Choose one of the daily limits shown.",
        ));
    }
    if let Some(k) = change.key.as_deref() {
        let k = k.trim();
        if k.is_empty() {
            keep_key(app, provider, None).await?;
        } else {
            core::check_key(provider, k).map_err(ApiError::bad_request)?;
            keep_key(app, provider, Some(k)).await?;
        }
        app.model.said(None);
    }
    app.update_settings(|s| {
        if let Some(p) = change.provider
            && p != s.model_provider
        {
            s.model_provider = p;
            s.model = String::new();
        }
        if let Some(m) = &change.model {
            s.model = m.clone();
        }
        if let Some(limit) = change.daily_limit {
            s.model_daily = limit;
        }
        Ok(())
    })
    .await?;
    app.model.wake.notify_one();
    // Answers on the decision log that waited for a key go on now.
    if change.key.as_deref().is_some_and(|k| !k.trim().is_empty()) {
        crate::answers::queue(app).await?;
    }
    app.publish(ServerEvent::Settings);
    view(app).await
}

/// Checks the key kept with one tiny call, and says whether it worked, in a
/// full sentence.
pub async fn check(app: &Shared) -> ApiResult<ModelChecked> {
    let Some(model) = Model::of(app).await? else {
        return Ok(ModelChecked {
            ok: false,
            said: "There’s no key to check. Paste one first.".into(),
        });
    };
    Ok(match model.check().await {
        Ok(()) => {
            app.model.said(None);
            app.model.wake.notify_one();
            ModelChecked {
                ok: true,
                said: format!(
                    "It works: {} answered, and {} is yours to use.",
                    model.provider.shown(),
                    model
                        .provider
                        .models()
                        .iter()
                        .find(|(id, _, _)| *id == model.model)
                        .map(|(_, l, _)| *l)
                        .unwrap_or(model.model)
                ),
            }
        }
        Err(e) => ModelChecked {
            ok: false,
            said: e.to_string(),
        },
    })
}

/// Starts the worker that does kelve's own jobs, once the kinds that are
/// its own are kept.
pub fn start(app: &Shared) {
    let app = app.clone();
    tokio::spawn(async move {
        if let Err(e) = mark_own(&app, OWN).await {
            tracing::warn!(error = %e.message, "couldn't keep the kinds of job kelve's model does");
        }
        // A few at once, so a hand-over's pieces are answered side by side;
        // a provider that limits the key says so, and each waits its turn.
        for _ in 1..worker::SIDE_BY_SIDE {
            let app = app.clone();
            tokio::spawn(async move { worker::work(&app).await });
        }
        worker::work(&app).await;
    });
}
