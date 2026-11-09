//! The one client for kelve's hosted service, which version 2's client
//! (`v2::client`) is built on, and which sends version 1 the weekly count.
//! It's the only place that retries: a short timeout on every call, and a
//! couple of retries with capped exponential backoff and full jitter on
//! what's worth retrying, as the AWS Builders' Library recommends, waiting as
//! long as the service's `Retry-After` asks when it says. A wait longer than
//! it keeps a call waiting is handed back, with how long.

use std::time::Duration;

use serde::de::DeserializeOwned;

use crate::{Counts, Problem};

/// What every request says made it.
pub const AGENT: &str = concat!("kelve/", env!("CARGO_PKG_VERSION"));

/// The largest answer the client reads: anything larger is refused, not
/// held in memory.
const MAX_BODY: usize = 8 * 1024 * 1024;

const ATTEMPTS: u32 = 3;
const FIRST_WAIT: Duration = Duration::from_millis(250);

/// The longest the client waits for a busy service before giving up for now.
const LONGEST_WAIT: Duration = Duration::from_secs(20);

/// Why the service couldn't be used, in sentences for the person.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("kelve couldn’t reach kelve.ai. Check you’re online; kelve will try again.")]
    Unreachable,
    /// Busy for a moment: try again `after` this long, when the service said.
    #[error("kelve.ai is busy. kelve will try again shortly.")]
    Busy { after: Option<Duration> },
    /// A limit the service keeps, or the service not taking requests for a
    /// while: try again `after` this long.
    #[error("{said}")]
    Limited { said: String, after: Duration },
    #[error("Sign in to kelve.ai again.")]
    SignIn,
    #[error("kelve.ai said no: {said}")]
    Refused { status: u16, said: String },
    #[error(
        "kelve couldn’t understand kelve.ai’s answer. Update kelve, and if it keeps happening, tell us."
    )]
    Unreadable,
}

pub type Result<T> = std::result::Result<T, Error>;

/// A client for the service at one address.
#[derive(Clone)]
pub struct Client {
    base: String,
    token: Option<String>,
    http: reqwest::Client,
}

// Never the key: only where, and whether there is one.
impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("base", &self.base)
            .field("signed_in", &self.token.is_some())
            .finish_non_exhaustive()
    }
}

impl Client {
    /// For the service at `base`, such as `https://graph.kelve.ai`, with the
    /// account's key, `token`, if the person signed in.
    pub fn new(base: &str, token: Option<String>) -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .connect_timeout(Duration::from_secs(4))
            .user_agent(AGENT)
            // Followed here instead, so a key never goes anywhere else.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| Error::Unreachable)?;
        Ok(Self {
            base: base.trim_end_matches('/').to_string(),
            token,
            http,
        })
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    /// The address of `path` in version `api` of the API.
    pub(crate) fn url_at(&self, api: &str, path: &str) -> String {
        format!("{}/{api}{path}", self.base)
    }

    /// The account's key, when the person signed in.
    pub(crate) fn key(&self) -> Option<&str> {
        self.token.as_deref()
    }

    pub(crate) fn http(&self) -> &reqwest::Client {
        &self.http
    }

    /// Sends a week's counts, to version 1 of the API. No key goes with
    /// them, whoever is signed in: the install's ID never goes beside
    /// anything the service gave an account.
    pub async fn send_counts(&self, counts: &Counts) -> Result<()> {
        let url = self.url_at("v1", "/counts");
        let _: Option<serde_json::Value> =
            self.send_as(|| self.http.post(&url).json(counts)).await?;
        Ok(())
    }

    /// Sends a request, retrying what's worth retrying. A 404 is None.
    pub(crate) async fn send_as<T: DeserializeOwned>(
        &self,
        build: impl Fn() -> reqwest::RequestBuilder,
    ) -> Result<Option<T>> {
        match self.send_bytes(build).await? {
            Some(body) => serde_json::from_slice(&body)
                .map(Some)
                .map_err(|_| Error::Unreadable),
            None => Ok(None),
        }
    }

    /// As [`Client::send_as`], for an answer that isn't JSON: its bytes.
    pub(crate) async fn send_bytes(
        &self,
        build: impl Fn() -> reqwest::RequestBuilder,
    ) -> Result<Option<Vec<u8>>> {
        let mut wait = FIRST_WAIT;
        for attempt in 1..=ATTEMPTS {
            let last = attempt == ATTEMPTS;
            let res = match self.execute(build()).await {
                Ok(res) => res,
                Err(e) if !last && (e.is_connect() || e.is_timeout() || e.is_request()) => {
                    tokio::time::sleep(jittered(wait)).await;
                    wait *= 2;
                    continue;
                }
                Err(_) => return Err(Error::Unreachable),
            };
            let status = res.status();
            if status.is_success() {
                return capped(res).await.map(Some);
            }
            if status == reqwest::StatusCode::NOT_FOUND {
                return Ok(None);
            }
            let busy = status == reqwest::StatusCode::TOO_MANY_REQUESTS
                || status == reqwest::StatusCode::SERVICE_UNAVAILABLE;
            if busy || status.is_server_error() {
                let asked = retry_after(&res);
                // A long wait the service asks for, a limit or the service
                // not taking requests for a while, comes with its own
                // sentence.
                if let Some(after) = asked.filter(|a| *a > LONGEST_WAIT)
                    && busy
                {
                    return Err(Error::Limited {
                        said: said(res, status).await,
                        after,
                    });
                }
                if last || asked.is_some_and(|a| a > LONGEST_WAIT) {
                    return Err(if busy {
                        Error::Busy { after: asked }
                    } else {
                        Error::Unreachable
                    });
                }
                tokio::time::sleep(asked.unwrap_or_else(|| jittered(wait))).await;
                wait *= 2;
                continue;
            }
            if status == reqwest::StatusCode::UNAUTHORIZED {
                return Err(Error::SignIn);
            }
            return Err(Error::Refused {
                status: status.as_u16(),
                said: said(res, status).await,
            });
        }
        Err(Error::Unreachable)
    }

    /// Sends a request, following a GET's redirects here, so the account's
    /// key never goes anywhere but the service.
    async fn execute(&self, req: reqwest::RequestBuilder) -> reqwest::Result<reqwest::Response> {
        use reqwest::header::{AUTHORIZATION, LOCATION};
        let mut req = req.build()?;
        let mut hops = 0;
        loop {
            let again = (req.method() == reqwest::Method::GET)
                .then(|| req.try_clone())
                .flatten();
            let res = self.http.execute(req).await?;
            let to = res
                .headers()
                .get(LOCATION)
                .and_then(|l| l.to_str().ok())
                .and_then(|l| res.url().join(l).ok());
            match (res.status().is_redirection(), again, to) {
                (true, Some(mut next), Some(to)) if hops < 5 => {
                    hops += 1;
                    if to.origin() != next.url().origin() {
                        next.headers_mut().remove(AUTHORIZATION);
                    }
                    *next.url_mut() = to;
                    req = next;
                }
                _ => return Ok(res),
            }
        }
    }
}

/// What the service said, from its problem details, or the status when there
/// are none.
pub(crate) async fn said(res: reqwest::Response, status: reqwest::StatusCode) -> String {
    capped(res)
        .await
        .ok()
        .and_then(|b| serde_json::from_slice::<Problem>(&b).ok())
        .map(|p| {
            if p.detail.is_empty() {
                p.title
            } else {
                p.detail
            }
        })
        .unwrap_or_else(|| status.to_string())
}

/// An answer's body, refused once it's larger than `MAX_BODY`.
async fn capped(mut res: reqwest::Response) -> Result<Vec<u8>> {
    if res.content_length().is_some_and(|n| n > MAX_BODY as u64) {
        return Err(Error::Unreadable);
    }
    let mut body = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| Error::Unreachable)? {
        if body.len() + chunk.len() > MAX_BODY {
            return Err(Error::Unreadable);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// How long the service asked to be left, in seconds, as `Retry-After` says.
fn retry_after(res: &reqwest::Response) -> Option<Duration> {
    res.headers()
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
}

/// Full jitter: anywhere from nothing to `wait`, so many kelves that lost
/// the service together don't all come back together.
fn jittered(wait: Duration) -> Duration {
    let mut bytes = [0u8; 8];
    let r = getrandom::fill(&mut bytes)
        .map(|()| u64::from_le_bytes(bytes))
        .unwrap_or(0);
    let ms = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX).max(1);
    Duration::from_millis(r % ms)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Instant;

    use axum::Router;
    use axum::http::{HeaderMap, StatusCode};
    use axum::routing::get;

    use super::*;

    async fn serve(router: Router) -> Client {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.ok() });
        Client::new(&format!("http://{addr}"), None).unwrap()
    }

    /// Asks the service at `/v2` for something, as version 2's client does.
    async fn ask(c: &Client) -> Result<Option<serde_json::Value>> {
        let url = c.url_at("v2", "");
        c.send_as(|| c.http().get(&url)).await
    }

    fn problem(title: &str, status: u16, detail: &str) -> String {
        serde_json::to_string(&Problem {
            kind: "about:blank".into(),
            title: title.into(),
            status,
            detail: detail.into(),
        })
        .unwrap()
    }

    #[tokio::test]
    async fn a_failing_service_is_tried_again_then_answers() {
        let calls = Arc::new(AtomicU32::new(0));
        let seen = calls.clone();
        let c = serve(Router::new().route(
            "/v2",
            get(move || {
                let n = seen.fetch_add(1, Ordering::SeqCst);
                async move {
                    if n == 0 {
                        (StatusCode::BAD_GATEWAY, String::new())
                    } else {
                        (StatusCode::OK, r#"{"ok":true}"#.to_string())
                    }
                }
            }),
        ))
        .await;
        assert_eq!(ask(&c).await.unwrap().unwrap()["ok"], true);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_service_that_asks_for_a_long_wait_is_left_alone() {
        let calls = Arc::new(AtomicU32::new(0));
        let seen = calls.clone();
        let c = serve(Router::new().route(
            "/v2",
            get(move || {
                seen.fetch_add(1, Ordering::SeqCst);
                async {
                    let mut h = HeaderMap::new();
                    h.insert("retry-after", "3600".parse().unwrap());
                    (
                        StatusCode::TOO_MANY_REQUESTS,
                        h,
                        problem("Enough for today", 429, "That’s as many as today allows."),
                    )
                }
            }),
        ))
        .await;
        assert_eq!(
            ask(&c).await.unwrap_err(),
            Error::Limited {
                said: "That’s as many as today allows.".into(),
                after: Duration::from_secs(3600)
            }
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn too_many_requests_waits_as_asked_then_says_busy_with_the_wait() {
        let calls = Arc::new(AtomicU32::new(0));
        let seen = calls.clone();
        let c = serve(Router::new().route(
            "/v2",
            get(move || {
                seen.fetch_add(1, Ordering::SeqCst);
                async {
                    let mut h = HeaderMap::new();
                    h.insert("retry-after", "1".parse().unwrap());
                    (StatusCode::TOO_MANY_REQUESTS, h, String::new())
                }
            }),
        ))
        .await;
        let started = Instant::now();
        assert_eq!(
            ask(&c).await.unwrap_err(),
            Error::Busy {
                after: Some(Duration::from_secs(1))
            }
        );
        assert_eq!(calls.load(Ordering::SeqCst), ATTEMPTS);
        // A second between each try, as Retry-After asked.
        assert!(started.elapsed() >= Duration::from_secs(u64::from(ATTEMPTS - 1)));
    }

    #[tokio::test]
    async fn a_refusal_says_what_the_service_said_and_is_not_retried() {
        let calls = Arc::new(AtomicU32::new(0));
        let seen = calls.clone();
        let c = serve(Router::new().route(
            "/v2",
            get(move || {
                seen.fetch_add(1, Ordering::SeqCst);
                async {
                    (
                        StatusCode::BAD_REQUEST,
                        problem("Bad request", 400, "That isn’t a run."),
                    )
                }
            }),
        ))
        .await;
        assert_eq!(
            ask(&c).await.unwrap_err().to_string(),
            "kelve.ai said no: That isn’t a run."
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_key_never_follows_a_redirect_elsewhere() {
        let elsewhere = serve(Router::new().route(
            "/seen",
            get(|h: HeaderMap| async move { h.contains_key("authorization").to_string() }),
        ))
        .await;
        // The same computer by another name: another origin.
        let to = format!(
            "{}/seen",
            elsewhere.base().replace("127.0.0.1", "localhost")
        );
        let here = serve(Router::new().route(
            "/v2",
            get(move || {
                let to = to.clone();
                async move { (StatusCode::FOUND, [("location", to)]) }
            }),
        ))
        .await;
        let c = Client::new(here.base(), Some("key".into())).unwrap();
        let url = c.url_at("v2", "");
        let sent: Option<bool> = c
            .send_as(|| c.http().get(&url).bearer_auth("key"))
            .await
            .unwrap();
        assert_eq!(sent, Some(false));
    }

    #[tokio::test]
    async fn an_unreachable_service_says_to_check_the_connection() {
        let c = Client::new("http://127.0.0.1:9", None).unwrap();
        assert_eq!(ask(&c).await.unwrap_err(), Error::Unreachable);
    }

    #[test]
    fn jitter_never_waits_longer_than_asked() {
        for _ in 0..100 {
            assert!(jittered(Duration::from_millis(250)) < Duration::from_millis(250));
        }
    }
}
