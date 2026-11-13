//! What kelve's hook keeps from one moment of the person's agent's work to
//! a later one: text for an agent that can't be given it at the moment
//! (Antigravity), until its next call to its model; and what a subagent was
//! asked, from the call that hands it the work until it starts. Kept a day.

use crate::{Conn, Result, now};

/// How long what's kept here is kept: a day.
const DAY: i64 = 24 * 60 * 60 * 1000;

/// Keeps what kelve has for an agent until it next calls its model.
pub async fn hold_for(conn: &mut Conn, session: &str, text: &str) -> Result<()> {
    sqlx::query("insert into held_for_agent (session, text, at) values (?, ?, ?)")
        .bind(session)
        .bind(text)
        .bind(now())
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// What was kept for an agent, oldest first, now given: kept no longer.
pub async fn take_held(conn: &mut Conn, session: &str) -> Result<Vec<String>> {
    let texts: Vec<String> =
        sqlx::query_scalar("delete from held_for_agent where session = ? returning text")
            .bind(session)
            .fetch_all(&mut *conn)
            .await?;
    Ok(texts)
}

/// Keeps what a subagent of a kind is asked, until it starts.
pub async fn keep_brief(conn: &mut Conn, session: &str, kind: &str, brief: &str) -> Result<()> {
    sqlx::query("insert into briefs (session, kind, brief, at) values (?, ?, ?, ?)")
        .bind(session)
        .bind(kind)
        .bind(brief)
        .bind(now())
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// What a subagent starting now was asked: the oldest brief kept for a
/// subagent of its kind (or of any, when either isn't known), now taken.
pub async fn take_brief(conn: &mut Conn, session: &str, kind: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar(
        "delete from briefs where id = (
           select id from briefs
            where session = ?1 and (kind = ?2 or kind = '' or ?2 = '')
            order by (kind = ?2) desc, id limit 1)
         returning brief",
    )
    .bind(session)
    .bind(kind)
    .fetch_optional(&mut *conn)
    .await?)
}

/// Forgets what was kept more than a day ago.
pub async fn sweep(conn: &mut Conn) -> Result<()> {
    for table in ["held_for_agent", "briefs"] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "delete from {table} where at < ?"
        )))
        .bind(now() - DAY)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[tokio::test]
    async fn held_text_and_briefs_are_taken_once_oldest_first() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        hold_for(&mut conn, "s", "a").await.unwrap();
        hold_for(&mut conn, "s", "b").await.unwrap();
        assert_eq!(take_held(&mut conn, "s").await.unwrap(), ["a", "b"]);
        assert!(take_held(&mut conn, "s").await.unwrap().is_empty());
        keep_brief(&mut conn, "s", "Explore", "find the routes")
            .await
            .unwrap();
        keep_brief(&mut conn, "s", "general-purpose", "add the flag")
            .await
            .unwrap();
        assert_eq!(
            take_brief(&mut conn, "s", "general-purpose").await.unwrap(),
            Some("add the flag".into())
        );
        assert_eq!(take_brief(&mut conn, "t", "Explore").await.unwrap(), None);
        assert_eq!(
            take_brief(&mut conn, "s", "").await.unwrap(),
            Some("find the routes".into())
        );
        assert_eq!(take_brief(&mut conn, "s", "Explore").await.unwrap(), None);
        sweep(&mut conn).await.unwrap();
    }
}
