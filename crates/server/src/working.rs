//! Whether your agent is working, for home and the line at the top of the
//! reader: from what its hook saw (`moment`), a session at a time: it works
//! from the person's prompt, or a tool it used, until its turn ends or it
//! hands work over. For an agent whose hook can't say when a turn ends, or
//! that has none, kelve knows only whether it was heard from lately, or
//! holds a job it took.

use chrono::Utc;
use kelve_core::views::AgentNow;

use crate::error::ApiResult;
use crate::state::Shared;

/// How long an agent counts as working after it was last heard from, when
/// its hook can't say when its turn ends, or it has none.
const WORKING_MS: i64 = 2 * 60 * 1000;
/// How long a session whose hook says when turns end counts as working with
/// nothing heard from it: a tool that takes longer than this is stuck, and
/// an agent that stopped without saying so has gone.
const QUIET_MS: i64 = 60 * 60 * 1000;
/// How long an agent holding a job counts as working on it: as long as a
/// big file takes to read, while it calls kelve only to hand it in.
const HOLDING_MS: i64 = 10 * 60 * 1000;
/// How long a working agent's clock runs from the person's last message.
const CLOCK_MS: i64 = 3 * 60 * 60 * 1000;

/// Whether the agent is working now, and what says so.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Working {
    pub working: bool,
    /// When it started, for a clock: the person's prompt in the session
    /// that's been at it longest, when its hook saw one lately.
    pub since: Option<i64>,
    /// When it stops counting as working if nothing more is heard (ms).
    pub until: Option<i64>,
    /// The agent, as it names itself to kelve, when it's working.
    pub by: Option<String>,
}

/// Whether the agent is working now, from everything kelve was told.
pub async fn now(conn: &mut kelve_store::Conn) -> ApiResult<Working> {
    let now = Utc::now().timestamp_millis();
    // What an agent that stopped held isn't being done.
    kelve_store::asks::let_go_of_lapsed(conn).await?;
    // Each session its hook saw: working since its prompt, until its turn
    // ends or it hands over; several sessions work if any does.
    let sessions = kelve_store::moments::sessions(conn).await?;
    let mut until: Option<i64> = None;
    let mut since: Option<i64> = None;
    for s in &sessions {
        if !crate::moment::working_kind(&s.what) {
            continue;
        }
        let ends =
            kelve_core::hook::Agent::parse(&s.agent).is_some_and(|a| a.says_when_turns_end());
        let expiry = s.at + if ends { QUIET_MS } else { WORKING_MS };
        if now < expiry {
            until = until.max(Some(expiry));
            if let Some(p) = s.prompt_at.filter(|p| now - p < CLOCK_MS) {
                since = Some(since.map_or(p, |s: i64| s.min(p)));
            }
        }
    }
    // A job taken and not handed in: working on it, unless a turn ended
    // since it was taken.
    let ended_since = |t: i64| {
        sessions
            .iter()
            .any(|s| !crate::moment::working_kind(&s.what) && s.at >= t)
    };
    let holding = kelve_store::asks::latest_taken(conn)
        .await?
        .filter(|t| now < t + HOLDING_MS && !ended_since(*t))
        .map(|t| t + HOLDING_MS);
    // With no hook heard from today, how lately it called is all kelve
    // knows: working, unless it handed over since the person last wrote,
    // as its call to open the work is itself.
    let latest = kelve_store::asks::latest_agent(conn).await?;
    let message = kelve_store::home::last_message_at(conn).await?;
    let handed_back = match (message, kelve_store::home::last_handover_at(conn).await?) {
        (_, None) => false,
        (Some(m), Some(h)) => h >= m,
        (None, Some(h)) => now - h < WORKING_MS,
    };
    let called = latest
        .as_ref()
        .filter(|_| sessions.is_empty() && !handed_back)
        .map(|a| a.last_seen_at + WORKING_MS)
        .filter(|u| now < *u);
    let until = until.max(holding).max(called);
    let working = until.is_some();
    let since = since.or(message.filter(|m| working && now - m < CLOCK_MS));
    Ok(Working {
        working,
        since,
        until,
        by: latest.filter(|_| working).map(|a| a.name),
    })
}

/// Whether your agent is working, as the web app shows it.
pub async fn view(app: &Shared) -> ApiResult<AgentNow> {
    let mut conn = app.db.acquire().await?;
    let w = now(&mut conn).await?;
    Ok(AgentNow {
        working: w.working,
        working_until: w.until,
        by: w.by,
    })
}
