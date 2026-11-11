//! What home and the debrief's page read and change beyond the debrief
//! itself (docs/skills.md): handovers too small for a debrief, the person's
//! calls on decisions, what waits for their agent, and what happened lately
//! in their skills, a line each on home's timeline.

use crate::handovers::Handover;
use crate::{Conn, Result, now};

const HANDOVER: &str = "select h.id, h.opened, h.root, h.branch, h.base, h.change, h.head,
     h.uncommitted, h.agent, h.session, h.title, h.said, h.files, h.added, h.removed, h.cut,
     h.at, h.compared_at from handovers h";

/// Handovers since a time with no debrief, the latest first: work too small
/// for one, which home lists as one quiet line each. A handover whose work
/// has a debrief already, brought up to date by a later one in the same
/// session before it was sent, is that debrief's.
pub async fn small(conn: &mut Conn, since: i64, most: i64) -> Result<Vec<Handover>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{HANDOVER} where h.at >= ? and h.debrief is null
           and not exists (select 1 from debriefs d where d.handover = h.id)
         order by h.at desc, h.id desc limit ?"
    )))
    .bind(since)
    .bind(most)
    .fetch_all(&mut *conn)
    .await?)
}

/// The debrief of a handover, when it has one.
pub async fn debrief_of(conn: &mut Conn, handover: i64) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar::<_, Option<i64>>(
        "select coalesce(
           (select debrief from handovers where id = ?),
           (select id from debriefs where handover = ? order by made_at desc limit 1))",
    )
    .bind(handover)
    .bind(handover)
    .fetch_one(&mut *conn)
    .await?)
}

/// The person's call on a decision, or none to take it back, with the
/// note for their agent when they want it changed. Whether they want it
/// this way every time stays as it was.
pub async fn decide(
    conn: &mut Conn,
    decision: i64,
    choice: Option<&str>,
    note: Option<&str>,
) -> Result<bool> {
    let done = sqlx::query(
        "update decisions set choice = ?, note = ?,
           chosen_at = case when ? is null then null else ? end
         where id = ?",
    )
    .bind(choice)
    .bind(note)
    .bind(choice)
    .bind(now())
    .bind(decision)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Whether the person wants a decision this way every time, and the skill
/// it goes in, when they have it: none for a skill still to make.
pub async fn every_time(
    conn: &mut Conn,
    decision: i64,
    every_time: bool,
    skill: Option<i64>,
) -> Result<bool> {
    let done = sqlx::query("update decisions set every_time = ?, skill = ? where id = ?")
        .bind(every_time)
        .bind(skill.filter(|_| every_time))
        .bind(decision)
        .execute(&mut *conn)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Research not answered yet, the earliest first: what waits for the agent.
/// Each with its decision's number and title, and its debrief's title.
pub async fn research_waiting(conn: &mut Conn) -> Result<Vec<Waiting>> {
    Ok(sqlx::query_as(
        "select r.id, d.debrief, d.number, d.title, b.title as about from research r
           join decisions d on d.id = r.decision join debriefs b on b.id = d.debrief
          where r.state in ('waiting', 'running') order by r.asked_at, r.id",
    )
    .fetch_all(&mut *conn)
    .await?)
}

/// Something waiting for the person's agent.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Waiting {
    pub id: i64,
    pub debrief: i64,
    /// The decision's number, for research.
    pub number: i64,
    /// The decision's title, or the idea's name.
    pub title: String,
    /// The debrief's title.
    pub about: String,
}

/// A piece of work in which parts the person taught held: its debrief,
/// title, how many held, and when.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Held {
    pub debrief: i64,
    pub title: String,
    pub held: i64,
    pub at: i64,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
}
