//! What came of checks, as the loop tells it (round two): once, at the next
//! hand-over, in the agent's own words, and as home's top line. In a line,
//! with the verdict's words.

use chrono::DateTime;
use kelve_core::Timestamp;
use kelve_core::questions::result_line;
use kelve_core::skills::PartKey;
use kelve_core::views::{PartCheck, ResultLine};
use kelve_store::questions as store;

use crate::error::ApiResult;
use crate::state::Shared;

/// What's told at the hand-over.
const TOLD: &str = "results";
/// How far back home's top line looks, and the first hand-over, in ms.
const BACK_MS: i64 = 7 * 24 * 60 * 60 * 1000;
/// The first hand-over looks back a day.
const FIRST_MS: i64 = 24 * 60 * 60 * 1000;

fn check_of(state: &str) -> PartCheck {
    match state {
        "works" => PartCheck::Works,
        "no_difference" => PartCheck::NoDifference,
        _ => PartCheck::Failed,
    }
}

/// What came of the latest check, for home: Enter opens the part in its
/// skill.
pub async fn latest(app: &Shared) -> ApiResult<Option<ResultLine>> {
    let mut conn = app.db.acquire().await?;
    let found = store::checked_since(&mut conn, kelve_store::now() - BACK_MS).await?;
    Ok(found.into_iter().find_map(|c| {
        let line = result_line(
            &c.heading,
            &c.state,
            c.verdict.as_deref(),
            c.note.as_deref().unwrap_or_default(),
        )?;
        Some(ResultLine {
            key: PartKey::new(&c.skill, &c.heading).to_string(),
            skill: c.skill,
            heading: c.heading,
            check: check_of(&c.state),
            line,
            at: Timestamp(DateTime::from_timestamp_millis(c.checked_at).unwrap_or_default()),
        })
    }))
}

/// What came of checks since the last hand-over, in a line, for the agent
/// to pass on: the latest, and that there are others. Told once.
pub async fn tell(app: &Shared) -> ApiResult<Option<String>> {
    let now = kelve_store::now();
    let mut conn = app.db.acquire().await?;
    let since = store::told_at(&mut conn, TOLD)
        .await?
        .unwrap_or(now - FIRST_MS);
    let found = store::checked_since(&mut conn, since).await?;
    store::tell(&mut conn, TOLD, now).await?;
    let mut lines = found.iter().filter_map(|c| {
        result_line(
            &c.heading,
            &c.state,
            c.verdict.as_deref(),
            c.note.as_deref().unwrap_or_default(),
        )
    });
    let Some(first) = lines.next() else {
        return Ok(None);
    };
    Ok(Some(match lines.count() {
        0 => first,
        _ => format!("{first} Other checks came back too: they’re on the skills page."),
    }))
}
