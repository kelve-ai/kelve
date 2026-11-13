//! What the server's tests share: a kelve with a fresh store of its own,
//! and a way to run kelve's work until there's none left.

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

pub mod model;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use kelve_server::config::test_config;
use kelve_server::state::{App, Shared};
use serde_json::Value;
use tower::ServiceExt;

/// A kelve with a store of its own.
pub async fn kelve() -> Shared {
    kelve_with(|_| {}).await
}

/// A kelve as `kelve` makes one, its config changed first: the stand-in
/// model's address, say.
pub async fn kelve_with(change: impl FnOnce(&mut kelve_server::config::Config)) -> Shared {
    let mut config = test_config();
    change(&mut config);
    let pool = kelve_store::open(&config.store).await.unwrap();
    kelve_store::migrate(&pool).await.unwrap();
    App::new(config, pool).await.unwrap()
}

/// A folder of files, in a temporary folder of its own.
pub fn folder(files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("kelve-test-{}", uuid::Uuid::now_v7().simple()));
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    std::fs::canonicalize(&root).unwrap()
}

/// Makes every background job due now, as if time had passed.
pub async fn due_now(app: &Shared) {
    let mut conn = app.db.acquire().await.unwrap();
    sqlx::query("update jobs set run_at = 0 where locked_at is null")
        .execute(&mut *conn)
        .await
        .unwrap();
}

/// Runs every background job, as if a few seconds passed between rounds:
/// what's due, then what each asked to run soon after, for a few rounds.
pub async fn jobs(app: &Shared) {
    for _ in 0..4 {
        due_now(app).await;
        let mut ran = 0;
        while kelve_server::pipeline::run_once(app)
            .await
            .unwrap()
            .is_some()
        {
            ran += 1;
            assert!(ran < 500, "kelve's jobs never stopped");
        }
        if ran == 0 {
            return;
        }
    }
}

/// Signs a browser in, as `kelve open` does, and says its cookie.
pub async fn signed_in(app: &Shared) -> (Router, String) {
    let links: Arc<Mutex<Vec<String>>> = Arc::default();
    let keep = links.clone();
    app.set_hand_off(Arc::new(move |link: &str| {
        keep.lock().unwrap().push(link.to_string());
        false
    }));
    let router = kelve_server::router(app.clone());
    let (status, _, _) = call(
        &router,
        "POST",
        "/api/signin-link",
        None,
        Some(&format!("Bearer {}", app.secret)),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let link = links.lock().unwrap().last().cloned().unwrap();
    let path = link.trim_start_matches("http://localhost:4600").to_string();
    let (_, _, cookie) = call(&router, "GET", &path, None, None, None).await;
    (router, cookie.expect("a session cookie"))
}

pub async fn call(
    router: &Router,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    auth: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, String, Option<String>) {
    let mut r = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "localhost:4600")
        .header("sec-fetch-site", "same-origin");
    if let Some(c) = cookie {
        r = r.header(header::COOKIE, c);
    }
    if let Some(a) = auth {
        r = r.header(header::AUTHORIZATION, a);
    }
    let r = match body {
        Some(b) => r
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string())),
        None => r.body(Body::empty()),
    }
    .unwrap();
    let res = router.clone().oneshot(r).await.unwrap();
    let status = res.status();
    let cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(str::to_string);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned(), cookie)
}
