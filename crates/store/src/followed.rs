//! Whether the agent did what a line says, each time it was given at a
//! moment kelve can check (`core::followed`): per line and per session.
//! Runs of Try it are kept apart (`tries`), never counted here.

use crate::{Conn, Result};

/// One time a line was given, and what the agent did after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged<'a> {
    pub session: &'a str,
    pub subagent: &'a str,
    pub line: i64,
    pub given_at: i64,
    pub followed: bool,
    pub call: Option<&'a str>,
    pub at: Option<i64>,
}

/// Keeps what a check found, once: a time already judged stays as it was.
pub async fn keep(conn: &mut Conn, j: &Judged<'_>) -> Result<()> {
    sqlx::query(
        "insert into followed (session, subagent, line, given_at, followed, call, at)
         values (?, ?, ?, ?, ?, ?, ?)
         on conflict do nothing",
    )
    .bind(j.session)
    .bind(j.subagent)
    .bind(j.line)
    .bind(j.given_at)
    .bind(j.followed)
    .bind(j.call)
    .bind(j.at)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The times each line given in a session was judged already, as (line,
/// subagent, given_at).
pub async fn judged_in(conn: &mut Conn, session: &str) -> Result<Vec<(i64, String, i64)>> {
    Ok(
        sqlx::query_as("select line, subagent, given_at from followed where session = ?")
            .bind(session)
            .fetch_all(&mut *conn)
            .await?,
    )
}

/// Each line's count: how many times it was judged, and followed.
pub async fn by_line(conn: &mut Conn) -> Result<Vec<(i64, i64, i64)>> {
    Ok(
        sqlx::query_as("select line, count(*), sum(followed) from followed group by line")
            .fetch_all(&mut *conn)
            .await?,
    )
}

/// The times a session's agent did it the person's way: the line, and the
/// step that showed it (its call and when), in order.
pub async fn your_way(
    conn: &mut Conn,
    session: &str,
) -> Result<Vec<(i64, Option<String>, Option<i64>)>> {
    Ok(sqlx::query_as(
        "select line, call, at from followed where session = ? and followed = 1 order by at, given_at",
    )
    .bind(session)
    .fetch_all(&mut *conn)
    .await?)
}

/// How many times each session's agent did it the person's way.
pub async fn by_session(conn: &mut Conn) -> Result<Vec<(String, i64)>> {
    Ok(
        sqlx::query_as("select session, sum(followed) from followed group by session")
            .fetch_all(&mut *conn)
            .await?,
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use crate::memory;

    #[tokio::test]
    async fn each_time_is_kept_once_and_counted_by_line_and_session() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let line = crate::lines::keep(&mut conn, &kelve_core::line::Line::default())
            .await
            .expect("a line");
        let j = |given_at, followed| Judged {
            session: "s",
            subagent: "",
            line,
            given_at,
            followed,
            call: Some("c"),
            at: Some(given_at + 5),
        };
        keep(&mut conn, &j(1, true)).await.expect("kept");
        keep(&mut conn, &j(1, false)).await.expect("kept once");
        keep(&mut conn, &j(2, false)).await.expect("kept");
        assert_eq!(by_line(&mut conn).await.expect("read"), [(line, 2, 1)]);
        assert_eq!(
            by_session(&mut conn).await.expect("read"),
            [("s".to_string(), 1)]
        );
        assert_eq!(
            your_way(&mut conn, "s").await.expect("read"),
            [(line, Some("c".to_string()), Some(6))]
        );
        assert_eq!(judged_in(&mut conn, "s").await.expect("read").len(), 2);
    }
}
