//! What came of checks, as the loop tells it (round two): once, at the next
//! hand-over, in the agent's own words, and as home's top line. In a line,
//! with the verdict's words.

use kelve_core::questions::result_line;
use kelve_store::questions as store;

use crate::error::ApiResult;
use crate::state::Shared;

/// What's told at the hand-over.
const TOLD: &str = "results";
/// The first hand-over looks back a day.
const FIRST_MS: i64 = 24 * 60 * 60 * 1000;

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
