//! kelve's own model, on the person's key. The person chooses a provider
//! and a model in Settings, and gives kelve an API key, which it seals with
//! the install's key before keeping it, never sends back to the browser and
//! never logs. Checking the key asks the provider about the model, which
//! costs nothing.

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
            http: app.http.clone(),
        }))
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let url = format!("{}{path}", self.base.trim_end_matches('/'));
        let r = self.http.request(method, url);
        match self.provider {
            ModelProvider::Anthropic => r
                .header("x-api-key", &self.key)
                .header("anthropic-version", core::ANTHROPIC_VERSION),
            ModelProvider::OpenAi => r.bearer_auth(&self.key),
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
