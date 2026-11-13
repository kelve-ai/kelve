//! kelve's own model, on the person's key. The person chooses a provider
//! and a model in Settings, and gives kelve an API key, which it seals with
//! the install's key before keeping it, never sends back to the browser and
//! never logs. Checking the key asks the provider about the model, which
//! costs nothing. Its jobs (`core::instructions`) are asked of it here
//! (`ask`), directly, while the person waits.
//!
//! A provider gets only a job's instructions and its material: fenced, and
//! with secrets stripped again before it leaves. Nothing kelve sends or gets
//! back is logged, only the kind of job, a status and the tokens it took.

use std::time::Duration;

use kelve_core::model::{
    self as core, ModelChecked, ModelIn, ModelOption, ModelProvider, ModelView,
};
use kelve_core::views::ServerEvent;
use serde_json::Value;

use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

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

/// The client kelve's model's calls go through: an answer can take minutes.
fn http() -> &'static reqwest::Client {
    static HTTP: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    HTTP.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(5 * 60))
            .connect_timeout(Duration::from_secs(10))
            .user_agent(concat!("kelve/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_default()
    })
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
            http: http().clone(),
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

    /// One answer to a job's message: the model's reply.
    async fn call(
        &self,
        kind: &str,
        system: &str,
        user: &str,
        schema: &Value,
    ) -> Result<core::Reply, String> {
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

    /// One call, made again with a short wait while the provider is busy
    /// or rate limits it: its answer as JSON, or what to tell the person,
    /// in a full sentence.
    async fn send(
        &self,
        kind: &str,
        request: impl Fn() -> reqwest::RequestBuilder,
    ) -> Result<Value, String> {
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
                    format!(
                        "{who} answered with something kelve couldn’t read. It tries again soon."
                    )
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
                    return Err(format!(
                        "{who} turned the key away. Check it, or paste a new one, in Settings."
                    ));
                }
                404 => {
                    return Err(format!(
                        "{who} doesn’t offer {} to this key. Choose another model in Settings.",
                        self.model
                    ));
                }
                402 => {
                    return Err(format!(
                        "{who} says the account behind the key needs paying for. Add credit there, then kelve carries on."
                    ));
                }
                429 | 500 | 502 | 503 | 504 | 529 => {
                    last = format!(
                        "{who} is busy or limiting this key just now. kelve tries again soon."
                    );
                    wait(attempt, after).await;
                }
                _ => {
                    return Err(format!(
                        "{who} turned kelve’s request away. kelve tries again later."
                    ));
                }
            }
        }
        Err(last)
    }

    /// Checks the key and the model with the smallest call there is, one
    /// that costs nothing: asking the provider about the model.
    pub async fn check(&self) -> Result<(), String> {
        let path = format!("/v1/models/{}", self.model);
        self.send("check", || self.request(reqwest::Method::GET, &path))
            .await
            .map(|_| ())
    }
}

/// A job for kelve's model: which of its jobs (`core::instructions`), its
/// material, and kelve's own check of its answer.
pub struct Job {
    pub name: &'static str,
    pub material: Value,
    pub check: Check,
}

/// kelve's own check of an answer: why it doesn't fit, in a sentence.
pub type Check = Box<dyn Fn(&Value) -> Result<(), String> + Send + Sync>;

// What a job holds is never printed: its name only.
impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Job")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// Why kelve's model gave no answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// No key is kept for the provider chosen.
    NoKey,
    /// The answer didn't fit, twice: why, and the last answer, for what of
    /// it can still be kept.
    Shape { why: String, value: Value },
    /// Anything else, in a full sentence that says what to do.
    Stopped(String),
}

/// What the person is told when something needs a key.
pub const NEEDS_KEY: &str =
    "This needs a key for kelve’s model. Paste one, and kelve carries on from here.";

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoKey => f.write_str(NEEDS_KEY),
            Error::Shape { why, .. } => write!(
                f,
                "kelve’s model answered twice in a shape kelve couldn’t take: {why}"
            ),
            Error::Stopped(said) => f.write_str(said),
        }
    }
}

impl From<ApiError> for Error {
    fn from(e: ApiError) -> Self {
        tracing::warn!(error = %e.message, "kelve's model couldn't reach the store");
        Error::Stopped("Something went wrong inside kelve. Try again in a moment.".into())
    }
}

/// Asks kelve's model to do a job. Its material is stripped of secrets
/// again and fenced; its instructions go first, so the provider caches
/// them. An answer that doesn't fit is asked for once more, saying why; a
/// second that doesn't is `Error::Shape`, with it.
pub async fn ask(app: &Shared, job: Job) -> Result<Value, Error> {
    let model = Model::of(app).await?.ok_or(Error::NoKey)?;
    let Some(instructions) = kelve_core::instructions::get(job.name) else {
        return Err(Error::Stopped(
            "kelve doesn’t know that job. Update kelve, then try again.".into(),
        ));
    };
    let kind = instructions.id();
    let schema = kelve_core::instructions::schema(job.name);
    let system = core::system(&instructions.text);
    let material = kelve_core::redact::redact_value(&job.material);
    let mut retry: Option<String> = None;
    loop {
        let user = core::user(&kind, &material, retry.as_deref());
        let reply = model
            .call(&kind, &system, &user, &schema)
            .await
            .map_err(Error::Stopped)?;
        tracing::info!(
            kind = %kind,
            provider = model.provider.name(),
            tokens_in = reply.tokens_in,
            tokens_out = reply.tokens_out,
            cached_in = reply.cached_in,
            "kelve's model answered"
        );
        let Some(text) = reply.text else {
            return Err(Error::Stopped(reply.stopped.unwrap_or_else(|| {
                "The model gave no answer. Try again in a moment.".into()
            })));
        };
        let (why, value) = match serde_json::from_str::<Value>(text.trim()) {
            Ok(value) if value.is_object() => {
                let value = match model.provider {
                    ModelProvider::OpenAi => core::without_nulls(&schema, &value),
                    ModelProvider::Anthropic => value,
                };
                match (job.check)(&value) {
                    Ok(()) => return Ok(value),
                    Err(why) => (why, value),
                }
            }
            _ => (
                "The answer must be one JSON object, in the shape the job gives.".to_string(),
                Value::Null,
            ),
        };
        tracing::info!(kind = %kind, again = retry.is_none(), "kelve's model's answer didn't fit");
        if retry.is_some() {
            return Err(Error::Shape { why, value });
        }
        retry = Some(why);
    }
}

/// Whether a key is kept for the provider the person chose.
pub async fn ready(app: &Shared) -> bool {
    let provider = app.settings().model_provider;
    matches!(key(app, provider).await, Ok(Some(_)))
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

/// kelve's model as Settings shows it.
pub async fn view(app: &Shared) -> ApiResult<ModelView> {
    let settings = app.settings();
    let provider = settings.model_provider;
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
        key: key.as_deref().map(core::masked),
    })
}

/// Changes kelve's model: the provider, the model or the key. A key is
/// checked for its shape before it's kept, sealed; `""` forgets it.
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
    if let Some(k) = change.key.as_deref() {
        let k = k.trim();
        if k.is_empty() {
            keep_key(app, provider, None).await?;
        } else {
            core::check_key(provider, k).map_err(ApiError::bad_request)?;
            keep_key(app, provider, Some(k)).await?;
        }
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
        Ok(())
    })
    .await?;
    app.publish(ServerEvent::Settings);
    // What waited for a key is done now.
    if change.key.as_deref().is_some_and(|k| !k.trim().is_empty()) {
        crate::pipeline::key_given(app).await?;
    }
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
        Ok(()) => ModelChecked {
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
        },
        Err(said) => ModelChecked { ok: false, said },
    })
}
