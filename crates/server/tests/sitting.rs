//! The day's sitting, as the person uses it: home offers one debrief a day of
//! the work waiting, but on the first day, and with one piece of work, that
//! piece's own; its choices come from every debrief, the most worth teaching
//! first, the same choice in two pieces of work one; teaching one teaches it
//! in its own debrief, and ending the sitting sends that debrief to the same
//! learning as any. What isn't reached fades after three days, and the one
//! most worth it comes back once, beside new choices, and never alone.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::extract::State;
use kelve_core::views::{DebriefState, HomeAskKind};
use kelve_server::api::debriefs as api;
use kelve_server::auth::Me;
use kelve_server::sitting;
use kelve_server::state::Shared;

const RETRY: &str = "---
kelve: debrief/1
title: Retry failed downloads
---

## What it did

When a download fails, fetch [tries again](src/retry.rs:1-4), waiting longer each time.

## How it went about it

### Write the waiting by hand, with no retry crate
- lines: src/retry.rs 1-4
- could have: used the backoff crate
- ask: When is a crate worth it, rather than a few lines by hand?
- mistake: doing it the other way next time, with no rule?

It's [a few lines](src/retry.rs:1-4), and it adds no dependency.

### Start from 200 milliseconds
- lines: src/retry.rs 3
- ask: How soon should something try again?
- mistake: doing it the other way next time, with no rule?

[Short enough](src/retry.rs:3) that a blip is barely noticed.
";

const PROGRESS: &str = "---
kelve: debrief/1
title: Show progress while downloading
---

## What it did

fetch now [draws a bar](src/progress.rs:1-5) as it downloads.

## How it went about it

### Draw the bar by hand, with no progress crate
- lines: src/progress.rs 1-5
- could have: used indicatif
- ask: Is a progress crate worth it, rather than drawing the bar by hand?
- mistake: doing it the other way next time, with no rule?

It's [five lines](src/progress.rs:1-5), and it adds no dependency.

### Show the bar only when someone is watching
- lines: src/main.rs 2-4
- ask: When should a command show progress?
- mistake: doing it the other way next time, with no rule?

With `--quiet`, or [into a file](src/main.rs:2-4), there's no bar.
";

const TIMEOUT: &str = "---
kelve: debrief/1
title: Read the timeout from the environment
---

## What it did

fetch now [reads FETCH_TIMEOUT](src/config.rs:2-5) as well.

## How it went about it

### Let the environment win over the config file
- lines: src/config.rs 2-5
- ask: Which should win, the environment or a file?
- mistake: doing it the other way next time, with no rule?

Something set for [one run](src/config.rs:2-5) beats what's set for every run.
";

/// A debrief the agent wrote, ready to read, in `root`, written `ago`
/// milliseconds ago: its id.
async fn written(app: &Shared, root: &str, title: &str, markdown: &str, ago: i64) -> i64 {
    let mut conn = app.db.acquire().await.unwrap();
    let at = kelve_store::now() - ago;
    let id: i64 = sqlx::query_scalar(
        "insert into debriefs (root, made_at, updated_at) values (?, ?, ?) returning id",
    )
    .bind(root)
    .bind(at)
    .bind(at)
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    kelve_store::debriefs::written(&mut conn, id, title, "small", markdown)
        .await
        .unwrap();
    sqlx::query("update debriefs set updated_at = ? where id = ?")
        .bind(at)
        .bind(id)
        .execute(&mut *conn)
        .await
        .unwrap();
    id
}

/// One debrief sent before: it isn't the person's first day.
async fn not_the_first_day(app: &Shared) {
    let id = written(
        app,
        "/w/old",
        "Read the timeout in whole seconds",
        TIMEOUT,
        3_600_000,
    )
    .await;
    kelve_server::debriefs::send(app, id).await.unwrap();
}

async fn next(app: &Shared) -> Option<kelve_core::views::HomeNext> {
    api::home(State(app.clone()), Me).await.unwrap().0.next
}

/// Moves what the sitting keeps of a debrief's choices back `days` days.
async fn days_ago(app: &Shared, debrief: i64, column: &str, days: i64) {
    let day = (app.config.today() - chrono::Duration::days(days))
        .format("%Y-%m-%d")
        .to_string();
    let mut conn = app.db.acquire().await.unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "update sitting_choices set {column} = ? where debrief = ?"
    )))
    .bind(day)
    .bind(debrief)
    .execute(&mut *conn)
    .await
    .unwrap();
}

#[tokio::test]
async fn home_offers_one_debrief_a_day_of_every_piece_of_work_waiting() {
    let app = common::kelve(None).await;
    let retry = written(&app, "/w/fetch", "Retry failed downloads", RETRY, 60_000).await;
    let progress = written(
        &app,
        "/w/fetch",
        "Show progress while downloading",
        PROGRESS,
        1_000,
    )
    .await;

    // The first day: the first debrief is offered as it always was.
    let first = next(&app).await.unwrap();
    assert_eq!(first.title, "Debrief Show progress while downloading");
    assert_eq!(
        first.to.as_deref(),
        Some(format!("debrief/{progress}").as_str())
    );

    not_the_first_day(&app).await;
    let n = next(&app).await.unwrap();
    assert_eq!(n.kind, HomeAskKind::Debrief);
    assert_eq!(n.title, "Debrief today’s work");
    assert_eq!(
        n.sub,
        "3 choices I made in 2 pieces of work, the best first."
    );
    assert_eq!(n.to.as_deref(), Some("debrief/today"));
    assert_eq!(n.alt, "Not today");

    // The most worth teaching first: the same choice in both pieces of work,
    // one choice, from the newer, with both pieces' code; then the newer
    // work's own.
    let v = sitting::view(&app).await.unwrap();
    assert_eq!(v.id, "today");
    assert_eq!(v.title, "Today’s work");
    assert_eq!(
        v.did,
        "Two pieces of work in fetch. These are the choices most worth teaching me from, the best first, each with the work it came from. Stop whenever you like: the rest won’t pile up."
    );
    let titles: Vec<&str> = v.approach.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Draw the bar by hand, with no progress crate",
            "Show the bar only when someone is watching",
            "Start from 200 milliseconds",
        ]
    );
    let order = &v.sitting.as_ref().unwrap().order;
    assert_eq!(order[0].id, "a1");
    assert_eq!(
        order[0].from,
        ["Show progress while downloading", "Retry failed downloads"]
    );
    assert_eq!(order[2].from, ["Retry failed downloads"]);
    let paths: Vec<&str> = v.approach[0]
        .lines
        .iter()
        .map(|l| l.path.as_str())
        .collect();
    assert_eq!(
        paths,
        [
            format!("{progress}/src/progress.rs"),
            format!("{retry}/src/retry.rs")
        ]
    );
    assert!(
        v.approach[0]
            .why
            .contains(&format!("]({progress}/src/progress.rs:1-5)"))
    );

    // Taught here, it's taught in its own debrief, by the same key.
    let key = v.approach[0].teaching.as_ref().unwrap().key.clone();
    assert_eq!(
        key,
        format!("{progress}:approach:Draw the bar by hand, with no progress crate")
    );
    sitting::teach(
        &app,
        &key,
        "A crate is worth it once two callers need it.",
        true,
        None,
    )
    .await
    .unwrap();
    let own = kelve_server::debriefs::view(&app, progress).await.unwrap();
    assert!(own.approach[0].teaching.as_ref().unwrap().taught);
    // Gone past: it and its twin, but not the rest.
    let next_key = v.approach[1].teaching.as_ref().unwrap().key.clone();
    sitting::reach(&app, &[key, next_key]).await.unwrap();
    let v = sitting::view(&app).await.unwrap();
    assert_eq!(
        v.reached,
        2,
        "{:?}",
        v.approach.iter().map(|a| &a.title).collect::<Vec<_>>()
    );
    assert_eq!(
        v.approach.len(),
        3,
        "what was reached today stays on the page"
    );
    // With one piece of work left, home offers its own debrief.
    let n = next(&app).await.unwrap();
    assert_eq!(n.title, "Debrief Retry failed downloads");

    // Ended: the debrief something was taught in is sent, to its learning;
    // the other, with a choice not reached, waits in its debrief.
    let v = sitting::send(&app).await.unwrap();
    assert_eq!(v.state, DebriefState::Sent);
    assert_eq!(v.became.len(), 1);
    assert_eq!(
        v.became[0].from.as_deref(),
        Some("Show progress while downloading and Retry failed downloads")
    );
    let mut conn = app.db.acquire().await.unwrap();
    let state = |id: i64| {
        sqlx::query_scalar::<_, String>("select state from debriefs where id = ?").bind(id)
    };
    assert_eq!(state(progress).fetch_one(&mut *conn).await.unwrap(), "sent");
    assert_eq!(state(retry).fetch_one(&mut *conn).await.unwrap(), "ready");
    let learn: i64 = sqlx::query_scalar("select count(*) from jobs where key like ?")
        .bind(format!("%debrief:{progress}"))
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    assert_eq!(
        learn, 1,
        "the same learning as a debrief sent from its own page"
    );
    drop(conn);
    // One offer a day: nothing more today, and nothing says what was left.
    assert!(
        next(&app)
            .await
            .is_none_or(|n| n.kind != HomeAskKind::Debrief),
        "{:?}",
        next(&app).await
    );
}

#[tokio::test]
async fn before_the_evening_each_debrief_comes_as_its_ready() {
    let mut config = kelve_server::config::test_config();
    // It's never the evening in this test.
    config.evening = 24;
    let pool = kelve_store::open(&config.store).await.unwrap();
    kelve_store::migrate(&pool).await.unwrap();
    let app = kelve_server::state::App::new(config, pool).await.unwrap();
    written(&app, "/w/fetch", "Retry failed downloads", RETRY, 60_000).await;
    let progress = written(
        &app,
        "/w/fetch",
        "Show progress while downloading",
        PROGRESS,
        1_000,
    )
    .await;
    not_the_first_day(&app).await;

    // Two pieces of work waiting, but it isn't the evening: the newest
    // piece's own debrief, not the day's.
    let n = next(&app).await.unwrap();
    assert_eq!(n.title, "Debrief Show progress while downloading");
    assert_eq!(
        n.to.as_deref(),
        Some(format!("debrief/{progress}").as_str())
    );
}

#[tokio::test]
async fn what_isnt_reached_fades_after_three_days_and_comes_back_once() {
    let app = common::kelve(None).await;
    not_the_first_day(&app).await;
    let retry = written(&app, "/w/fetch", "Retry failed downloads", RETRY, 60_000).await;
    let progress = written(
        &app,
        "/w/fetch",
        "Show progress while downloading",
        PROGRESS,
        30_000,
    )
    .await;
    assert_eq!(sitting::summary(&app).await.unwrap().left, 3);

    // Three days on, unreached, both have faded: nothing is offered.
    days_ago(&app, retry, "first_day", 3).await;
    days_ago(&app, progress, "first_day", 3).await;
    let s = sitting::summary(&app).await.unwrap();
    assert_eq!((s.left, s.works.len()), (0, 0));
    assert!(
        next(&app)
            .await
            .is_none_or(|n| n.kind != HomeAskKind::Debrief),
        "{:?}",
        next(&app).await
    );
    assert!(
        sitting::view(&app).await.is_err(),
        "nothing to debrief today"
    );

    // New work: the one faded choice most worth it comes back, once,
    // ranked with the new.
    let timeout = written(
        &app,
        "/w/fetch",
        "Read the timeout from the environment",
        TIMEOUT,
        0,
    )
    .await;
    let v = sitting::view(&app).await.unwrap();
    let titles: Vec<&str> = v.approach.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Let the environment win over the config file",
            "Draw the bar by hand, with no progress crate",
        ]
    );
    let n = next(&app).await.unwrap();
    assert_eq!(n.title, "Debrief today’s work");
    assert!(
        n.sub.starts_with("2 choices I made in 2 pieces of work"),
        "{}",
        n.sub
    );

    // The next day, it's gone for good: the new work alone is its own
    // debrief, offered as it always was.
    days_ago(&app, progress, "back_day", 1).await;
    days_ago(&app, retry, "back_day", 1).await;
    let v = sitting::view(&app).await.unwrap();
    assert_eq!(v.approach.len(), 1);
    let n = next(&app).await.unwrap();
    assert_eq!(n.title, "Debrief Read the timeout from the environment");
    assert_eq!(n.to.as_deref(), Some(format!("debrief/{timeout}").as_str()));
}
