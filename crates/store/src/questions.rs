//! The one-question loop: each question kelve asks from a skill's pile, as
//! the person met it; the one question under a part; and what came of
//! checks, told once at the next hand-over.

use crate::{Conn, Result, now};

/// A question as the person met it: when it was last shown, and how often
/// they let it go.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Met {
    pub debrief: i64,
    pub key: String,
    pub seen_at: Option<i64>,
    pub skipped: i64,
}

/// How the person met the questions of some debriefs.
pub async fn met(conn: &mut Conn, debriefs: &[i64]) -> Result<Vec<Met>> {
    if debriefs.is_empty() {
        return Ok(Vec::new());
    }
    let ids = serde_json::to_string(debriefs).unwrap_or_else(|_| "[]".into());
    Ok(sqlx::query_as(
        "select debrief, key, seen_at, skipped from questions
          where debrief in (select value from json_each(?))",
    )
    .bind(ids)
    .fetch_all(&mut *conn)
    .await?)
}

/// A question was shown.
pub async fn seen(conn: &mut Conn, debrief: i64, key: &str) -> Result<()> {
    sqlx::query(
        "insert into questions (debrief, key, seen_at) values (?, ?, ?)
         on conflict (debrief, key) do update set seen_at = excluded.seen_at",
    )
    .bind(debrief)
    .bind(key)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A question was let go with Esc.
pub async fn skip(conn: &mut Conn, debrief: i64, key: &str) -> Result<()> {
    sqlx::query(
        "insert into questions (debrief, key, seen_at, skipped) values (?, ?, ?, 1)
         on conflict (debrief, key) do update set seen_at = excluded.seen_at, skipped = skipped + 1",
    )
    .bind(debrief)
    .bind(key)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The agent drafted its answer, and its question when kelve had none.
pub async fn drafted(conn: &mut Conn, id: i64, question: Option<&str>, draft: &str) -> Result<()> {
    sqlx::query(
        "update part_questions set draft = ?, question = coalesce(?, question), state = 'drafted'
          where id = ? and state in ('asked', 'drafted')",
    )
    .bind(draft)
    .bind(question)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The person answered it, or let it go: it's never asked again.
pub async fn settle(conn: &mut Conn, id: i64, state: &str) -> Result<()> {
    sqlx::query("update part_questions set state = ?, settled_at = ? where id = ?")
        .bind(state)
        .bind(now())
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// A part's check that settled: its skill, where, and what it found.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Checked {
    pub skill: String,
    pub root: String,
    pub heading: String,
    /// `works`, `no_difference` or `failed`.
    pub state: String,
    pub note: Option<String>,
    pub checked_at: i64,
    /// What its latest check decided at the text it has now, in the six
    /// verdicts, when it did.
    pub verdict: Option<String>,
}

/// It was told now.
pub async fn tell(conn: &mut Conn, what: &str, at: i64) -> Result<()> {
    sqlx::query(
        "insert into told (what, at) values (?, ?) on conflict (what) do update set at = excluded.at",
    )
    .bind(what)
    .bind(at)
    .execute(&mut *conn)
    .await?;
    Ok(())
}
