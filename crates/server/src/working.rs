//! Whether your agent is working, for the line at the top of the reader:
//! kelve knows only whether it has called lately, or holds a job it took.

use chrono::Utc;
use kelve_core::views::AgentNow;

use crate::error::ApiResult;
use crate::state::Shared;

/// How lately an agent must have called kelve to be working.
const WORKING_MS: i64 = 2 * 60 * 1000;
/// How long an agent holding a job counts as working on it: as long as a
/// big file takes to read, while it calls kelve only to hand it in.
const HOLDING_MS: i64 = 10 * 60 * 1000;

/// Whether your agent is working, as the web app shows it.
pub async fn view(app: &Shared) -> ApiResult<AgentNow> {
    let mut conn = app.db.acquire().await?;
    // What an agent that stopped held isn't being done.
    kelve_store::asks::let_go_of_lapsed(&mut conn).await?;
    // Working while it's called kelve lately, or holds a job taken lately.
    let latest = kelve_store::asks::latest_agent(&mut conn).await?;
    let seen = latest.as_ref().map(|a| a.last_seen_at + WORKING_MS);
    let holding = kelve_store::asks::latest_taken(&mut conn)
        .await?
        .map(|at| at + HOLDING_MS);
    drop(conn);
    let working_until = seen.max(holding);
    let working = working_until.is_some_and(|until| Utc::now().timestamp_millis() < until);
    Ok(AgentNow {
        working,
        working_until,
        by: latest.filter(|_| working).map(|a| a.name),
    })
}
