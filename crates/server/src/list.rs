//! Your agent's list: what it's doing now, what's next for what you have
//! open, what you asked for in other things, and what's ready for you, from
//! the jobs kelve keeps for it.

use chrono::Utc;
use kelve_core::views::{AgentList, ServerEvent};

use crate::error::ApiResult;
use crate::state::Shared;

/// How lately an agent must have called kelve to be working.
const WORKING_MS: i64 = 2 * 60 * 1000;
/// How long an agent holding a job counts as working on it: as long as a
/// big file takes to read, while it calls kelve only to hand it in.
const HOLDING_MS: i64 = 10 * 60 * 1000;
/// Takes things off the list: the person doesn't want them done. Each job a row
/// stands for is put aside, and stays so when the work asks for it again, or
/// the same thing is opened again.
pub async fn take_off(app: &Shared, asks: &[i64]) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    for id in asks {
        kelve_store::asks::drop(&mut conn, *id).await?;
    }
    drop(conn);
    app.publish(ServerEvent::Asks);
    Ok(())
}

/// Moves a thing on the list to the front.
pub async fn first(app: &Shared, asks: &[i64]) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    kelve_store::asks::first(&mut conn, asks).await?;
    drop(conn);
    app.publish(ServerEvent::Asks);
    Ok(())
}

/// Your agent's list, as the web app shows it.
pub async fn view(app: &Shared) -> ApiResult<AgentList> {
    let mut conn = app.db.acquire().await?;
    // What an agent that stopped held isn't being done.
    kelve_store::asks::let_go_of_lapsed(&mut conn).await?;
    // Working while it's called kelve lately, or holds a job taken lately.
    let latest = kelve_store::asks::latest_agent(&mut conn).await?;
    let seen = latest.as_ref().map(|a| a.last_seen_at + WORKING_MS);
    let holding = kelve_store::asks::latest_taken(&mut conn)
        .await?
        .map(|at| at + HOLDING_MS);
    let working_until = seen.max(holding);
    let working = working_until.is_some_and(|until| Utc::now().timestamp_millis() < until);
    // What you have open.
    let open = kelve_store::reader::lately(&mut conn, 1)
        .await?
        .first()
        .map(|o| o.id);
    drop(conn);
    Ok(AgentList {
        working,
        working_until,
        by: latest.filter(|_| working).map(|a| a.name),
        open,
        now: Vec::new(),
        next: Vec::new(),
        elsewhere: Vec::new(),
        ready: Vec::new(),
    })
}
