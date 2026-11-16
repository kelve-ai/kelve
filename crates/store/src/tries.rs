//! Try it and Compare with standard, as they're kept: each try, what makes
//! it the same as another (its key), the lines it gives, and the page's
//! view of it as it moves on; and the sessions of its runs, kept apart
//! from the person's log. Private: nothing here leaves the person's
//! computer.

use crate::{Conn, Result, now};

/// A try, as kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct Try {
    pub id: String,
    pub task: String,
    pub key: String,
    pub learn: bool,
    pub agent: String,
    pub model: String,
    /// The lines the run with kelve is given, by id, as JSON.
    pub lines: String,
    pub state: String,
    /// The page's view, as JSON.
    pub view: String,
    pub started: i64,
    pub ended: Option<i64>,
}

/// Keeps a new try.
pub async fn add(conn: &mut Conn, t: &Try) -> Result<()> {
    sqlx::query(
        "insert into tries (id, task, key, learn, agent, model, lines, state, view, started)
         values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&t.id)
    .bind(&t.task)
    .bind(&t.key)
    .bind(t.learn)
    .bind(&t.agent)
    .bind(&t.model)
    .bind(&t.lines)
    .bind(&t.state)
    .bind(&t.view)
    .bind(t.started)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn get(conn: &mut Conn, id: &str) -> Result<Option<Try>> {
    Ok(sqlx::query_as("select * from tries where id = ?")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?)
}

/// The try's state and view as they are now; ended once it's done or
/// failed.
pub async fn set(conn: &mut Conn, id: &str, state: &str, view: &str) -> Result<()> {
    let ended = matches!(state, "done" | "failed").then(now);
    sqlx::query("update tries set state = ?, view = ?, ended = coalesce(ended, ?) where id = ?")
        .bind(state)
        .bind(view)
        .bind(ended)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// What the try was kept by, and who ran it, once that's known.
pub async fn keyed(
    conn: &mut Conn,
    id: &str,
    key: &str,
    agent: &str,
    model: &str,
    lines: &str,
) -> Result<()> {
    sqlx::query("update tries set key = ?, agent = ?, model = ?, lines = ? where id = ?")
        .bind(key)
        .bind(agent)
        .bind(model)
        .bind(lines)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The newest try kept by `key` that's done: the same pair, made already.
pub async fn done_by_key(conn: &mut Conn, key: &str) -> Result<Option<Try>> {
    Ok(sqlx::query_as(
        "select * from tries where key = ? and state = 'done' order by started desc limit 1",
    )
    .bind(key)
    .fetch_optional(&mut *conn)
    .await?)
}

/// The newest try of a task, as Compare with standard opens on.
pub async fn latest(conn: &mut Conn, task: Option<&str>) -> Result<Option<Try>> {
    Ok(sqlx::query_as(
        "select * from tries where (? is null or task = ?) order by started desc limit 1",
    )
    .bind(task)
    .bind(task)
    .fetch_optional(&mut *conn)
    .await?)
}

/// The newest tries, the latest first.
pub async fn recent(conn: &mut Conn, most: i64) -> Result<Vec<Try>> {
    Ok(
        sqlx::query_as("select * from tries order by started desc limit ?")
            .bind(most)
            .fetch_all(&mut *conn)
            .await?,
    )
}

/// When tries that ran the person's agent started, since `since`: what
/// pacing counts (`core::tries::wait`).
pub async fn starts(conn: &mut Conn, since: i64) -> Result<Vec<i64>> {
    Ok(sqlx::query_scalar(
        "select started from tries where started >= ? and agent != '' order by started",
    )
    .bind(since)
    .fetch_all(&mut *conn)
    .await?)
}

/// Whether a try is running now, besides `but`: one at a time.
pub async fn running(conn: &mut Conn) -> Result<Option<String>> {
    Ok(sqlx::query_scalar(
        "select id from tries where state not in ('done', 'failed') order by started desc limit 1",
    )
    .fetch_optional(&mut *conn)
    .await?)
}

/// Tries left unfinished, as kelve stopped: failed, said so.
pub async fn stopped(conn: &mut Conn) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar("select id from tries where state not in ('done', 'failed')")
            .fetch_all(&mut *conn)
            .await?,
    )
}

// ---------------------------------------------------------------- the runs' sessions

/// Keeps that a session is one of a try's runs, as its hook first saw it,
/// and where its transcript is when the hook said.
pub async fn keep_session(
    conn: &mut Conn,
    session: &str,
    try_id: &str,
    side: &str,
    transcript: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "insert into try_sessions (session, try, side, transcript, at) values (?, ?, ?, ?, ?)
         on conflict (session) do update set transcript = coalesce(excluded.transcript, try_sessions.transcript)",
    )
    .bind(session)
    .bind(try_id)
    .bind(side)
    .bind(transcript.filter(|t| !t.is_empty()))
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A try's runs' sessions: each session, its side and its transcript.
pub async fn sessions(
    conn: &mut Conn,
    try_id: &str,
) -> Result<Vec<(String, String, Option<String>)>> {
    Ok(sqlx::query_as(
        "select session, side, transcript from try_sessions where try = ? order by at",
    )
    .bind(try_id)
    .fetch_all(&mut *conn)
    .await?)
}

/// Whether a session is one of a try's runs.
pub async fn is_try_session(conn: &mut Conn, session: &str) -> Result<bool> {
    Ok(
        sqlx::query_scalar::<_, i64>("select count(*) from try_sessions where session = ?")
            .bind(session)
            .fetch_one(&mut *conn)
            .await?
            > 0,
    )
}

/// Takes a try's runs' sessions out of the log and what they were given:
/// their flows are kept in the try.
pub async fn forget_sessions(conn: &mut Conn, try_id: &str) -> Result<()> {
    for table in ["session_events", "given", "session_transcripts", "followed"] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "delete from {table} where session in (select session from try_sessions where try = ?)"
        )))
        .bind(try_id)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use crate::memory;

    #[tokio::test]
    async fn a_try_is_kept_found_by_its_key_once_done_and_its_runs_kept_apart() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let t = Try {
            id: "t1".into(),
            task: "your-first-flow".into(),
            key: "k".into(),
            learn: true,
            agent: "claude".into(),
            state: "learning".into(),
            view: "{}".into(),
            lines: "[]".into(),
            started: 1_000,
            ..Try::default()
        };
        add(&mut conn, &t).await.expect("kept");
        assert_eq!(running(&mut conn).await.expect("read"), Some("t1".into()));
        assert_eq!(done_by_key(&mut conn, "k").await.expect("read"), None);
        set(&mut conn, "t1", "done", "{\"id\":\"t1\"}")
            .await
            .expect("set");
        let done = done_by_key(&mut conn, "k")
            .await
            .expect("read")
            .expect("one");
        assert_eq!(done.view, "{\"id\":\"t1\"}");
        assert!(done.ended.is_some());
        assert_eq!(running(&mut conn).await.expect("read"), None);
        assert_eq!(starts(&mut conn, 0).await.expect("read"), [1_000]);
        assert_eq!(
            starts(&mut conn, 2_000).await.expect("read"),
            Vec::<i64>::new()
        );
        assert_eq!(
            latest(&mut conn, Some("your-first-flow"))
                .await
                .expect("read")
                .map(|t| t.id),
            Some("t1".into())
        );
        assert_eq!(latest(&mut conn, Some("other")).await.expect("read"), None);

        keep_session(&mut conn, "s-with", "t1", "with", None)
            .await
            .expect("kept");
        keep_session(&mut conn, "s-with", "t1", "with", Some("/x.jsonl"))
            .await
            .expect("kept");
        keep_session(&mut conn, "s-with", "t1", "with", None)
            .await
            .expect("kept");
        assert!(is_try_session(&mut conn, "s-with").await.expect("read"));
        assert!(!is_try_session(&mut conn, "s-other").await.expect("read"));
        assert_eq!(
            sessions(&mut conn, "t1").await.expect("read"),
            [(
                "s-with".to_string(),
                "with".to_string(),
                Some("/x.jsonl".to_string())
            )]
        );
        forget_sessions(&mut conn, "t1").await.expect("forgotten");
    }
}
