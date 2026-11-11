//! The session log: what kelve's hook saw in each of the person's agent's
//! sessions, in order (`core::hook::step`), and where each session's agent
//! keeps its own transcript. Read at hand-over to build the work's trace
//! (`server::trace`). Kept a month.

use crate::{Conn, Result, now};

/// How long the log is kept: a month.
pub const KEPT: i64 = 30 * 24 * 60 * 60 * 1000;

/// One event as the log keeps it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Logged {
    pub session: String,
    pub agent: String,
    pub seq: i64,
    pub at: i64,
    /// `prompt`, `tool`, `turn_end` or `compacted`.
    pub kind: String,
    pub call: Option<String>,
    pub tool: Option<String>,
    pub input: Option<String>,
    /// `ok` or `failed`.
    pub ended: Option<String>,
    pub size: Option<i64>,
    pub error: Option<String>,
    pub text: Option<String>,
}

/// An event to log, its text already clipped and stripped of secrets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewEvent<'a> {
    pub kind: &'a str,
    pub call: Option<&'a str>,
    pub tool: Option<&'a str>,
    pub input: Option<&'a str>,
    pub ended: Option<&'a str>,
    pub size: Option<i64>,
    pub error: Option<&'a str>,
    pub text: Option<&'a str>,
}

/// Logs an event in a session, now, after the ones before it: its place.
pub async fn log(conn: &mut Conn, session: &str, agent: &str, e: &NewEvent<'_>) -> Result<i64> {
    log_at(conn, session, agent, e, now()).await
}

/// Logs an event at a given time: for tests, and for what's logged late.
pub async fn log_at(
    conn: &mut Conn,
    session: &str,
    agent: &str,
    e: &NewEvent<'_>,
    at: i64,
) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into session_events
           (session, agent, seq, at, kind, call, tool, input, ended, size, error, text)
         values (?1, ?2,
           (select coalesce(max(seq), 0) + 1 from session_events where session = ?1),
           ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         returning seq",
    )
    .bind(session)
    .bind(agent)
    .bind(at)
    .bind(e.kind)
    .bind(e.call)
    .bind(e.tool)
    .bind(e.input)
    .bind(e.ended)
    .bind(e.size)
    .bind(e.error)
    .bind(e.text)
    .fetch_one(&mut *conn)
    .await?)
}

/// A session's events from a time, and before another when one's given,
/// in order.
pub async fn events(
    conn: &mut Conn,
    session: &str,
    from: i64,
    to: Option<i64>,
) -> Result<Vec<Logged>> {
    Ok(sqlx::query_as(
        "select session, agent, seq, at, kind, call, tool, input, ended, size, error, text
           from session_events
          where session = ?1 and at >= ?2 and (?3 is null or at < ?3)
          order by seq",
    )
    .bind(session)
    .bind(from)
    .bind(to)
    .fetch_all(&mut *conn)
    .await?)
}

/// When the person next wrote in a session after a time, if they have.
pub async fn next_prompt(conn: &mut Conn, session: &str, after: i64) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar(
        "select min(at) from session_events where session = ? and kind = 'prompt' and at > ?",
    )
    .bind(session)
    .bind(after)
    .fetch_one(&mut *conn)
    .await?)
}

/// Where a session's agent keeps its transcript, as its hook said.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Transcript {
    pub session: String,
    pub agent: String,
    pub path: String,
    pub read_to: Option<i64>,
}

/// Keeps where a session's transcript is, the latest the hook said.
pub async fn keep_transcript(
    conn: &mut Conn,
    session: &str,
    agent: &str,
    path: &str,
) -> Result<()> {
    sqlx::query(
        "insert into session_transcripts (session, agent, path, at) values (?, ?, ?, ?)
         on conflict (session) do update set path = excluded.path, at = excluded.at,
           agent = case when excluded.agent = '' then agent else excluded.agent end,
           read_to = case when excluded.path = path then read_to else null end",
    )
    .bind(session)
    .bind(agent)
    .bind(path)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn transcript(conn: &mut Conn, session: &str) -> Result<Option<Transcript>> {
    Ok(sqlx::query_as(
        "select session, agent, path, read_to from session_transcripts where session = ?",
    )
    .bind(session)
    .fetch_optional(&mut *conn)
    .await?)
}

/// Keeps that kelve read a session's transcript to a time, if that's
/// further than before.
pub async fn read_to(conn: &mut Conn, session: &str, at: i64) -> Result<()> {
    sqlx::query(
        "update session_transcripts set read_to = max(coalesce(read_to, 0), ?) where session = ?",
    )
    .bind(at)
    .bind(session)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A hand-over of the same work, by a session.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct WorkHandover {
    pub id: i64,
    pub session: String,
    pub at: i64,
}

/// The hand-overs of the work a hand-over is of, up to it, that a session
/// is known for: the same thing handed over again, or the hand-over alone.
pub async fn work_handovers(conn: &mut Conn, handover: i64) -> Result<Vec<WorkHandover>> {
    Ok(sqlx::query_as(
        "select h.id, h.session, h.at from handovers h, handovers this
          where this.id = ?1 and h.session != '' and h.id <= ?1
            and (h.id = ?1 or (this.opened is not null and h.opened = this.opened))
          order by h.at, h.id",
    )
    .bind(handover)
    .fetch_all(&mut *conn)
    .await?)
}

/// When a session last handed over other work before a time: where the
/// work after it starts.
pub async fn handed_over_before(
    conn: &mut Conn,
    session: &str,
    before: i64,
    work: &[i64],
) -> Result<Option<i64>> {
    let ids = serde_json::to_string(work).unwrap_or_else(|_| "[]".into());
    Ok(sqlx::query_scalar(
        "select max(at) from handovers
          where session = ? and at < ? and id not in (select value from json_each(?))",
    )
    .bind(session)
    .bind(before)
    .bind(ids)
    .fetch_one(&mut *conn)
    .await?)
}

/// Forgets what's older than a month.
pub async fn sweep(conn: &mut Conn) -> Result<()> {
    let before = now() - KEPT;
    sqlx::query("delete from session_events where at < ?")
        .bind(before)
        .execute(&mut *conn)
        .await?;
    sqlx::query("delete from session_transcripts where at < ?")
        .bind(before)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    #[tokio::test]
    async fn a_sessions_events_are_kept_in_order_and_read_back_by_time() {
        let pool = crate::memory().await.expect("opened");
        let mut conn = pool.acquire().await.expect("conn");
        let prompt = NewEvent {
            kind: "prompt",
            text: Some("Fix it"),
            ..NewEvent::default()
        };
        let tool = NewEvent {
            kind: "tool",
            call: Some("toolu_1"),
            tool: Some("Bash"),
            input: Some(r#"{"command":"cargo test"}"#),
            ended: Some("failed"),
            size: Some(12),
            error: Some("error: x"),
            ..NewEvent::default()
        };
        assert_eq!(
            log_at(&mut conn, "s", "claude", &prompt, 100)
                .await
                .expect("logged"),
            1
        );
        assert_eq!(
            log_at(&mut conn, "s", "claude", &tool, 200)
                .await
                .expect("logged"),
            2
        );
        assert_eq!(
            log_at(&mut conn, "t", "codex", &prompt, 150)
                .await
                .expect("logged"),
            1,
            "each session its own"
        );
        log_at(&mut conn, "s", "claude", &prompt, 300)
            .await
            .expect("logged");
        let all = events(&mut conn, "s", 0, None).await.expect("read");
        assert_eq!(all.iter().map(|e| e.seq).collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(all[1].call.as_deref(), Some("toolu_1"));
        assert_eq!(all[1].ended.as_deref(), Some("failed"));
        assert_eq!(all[1].size, Some(12));
        let some = events(&mut conn, "s", 150, Some(300)).await.expect("read");
        assert_eq!(some.len(), 1);
        assert_eq!(some[0].kind, "tool");
        assert_eq!(
            next_prompt(&mut conn, "s", 100).await.expect("read"),
            Some(300)
        );
        assert_eq!(next_prompt(&mut conn, "s", 300).await.expect("read"), None);
    }

    #[tokio::test]
    async fn a_transcripts_path_is_kept_and_where_it_was_read_to() {
        let pool = crate::memory().await.expect("opened");
        let mut conn = pool.acquire().await.expect("conn");
        assert_eq!(transcript(&mut conn, "s").await.expect("read"), None);
        keep_transcript(&mut conn, "s", "claude", "/t/s.jsonl")
            .await
            .expect("kept");
        read_to(&mut conn, "s", 500).await.expect("kept");
        read_to(&mut conn, "s", 400).await.expect("kept");
        let t = transcript(&mut conn, "s")
            .await
            .expect("read")
            .expect("there");
        assert_eq!(
            (t.path.as_str(), t.agent.as_str(), t.read_to),
            ("/t/s.jsonl", "claude", Some(500))
        );
        keep_transcript(&mut conn, "s", "", "/t/s.jsonl")
            .await
            .expect("kept");
        let t = transcript(&mut conn, "s")
            .await
            .expect("read")
            .expect("there");
        assert_eq!(
            (t.agent.as_str(), t.read_to),
            ("claude", Some(500)),
            "the same file"
        );
        keep_transcript(&mut conn, "s", "claude", "/t/other.jsonl")
            .await
            .expect("kept");
        let t = transcript(&mut conn, "s")
            .await
            .expect("read")
            .expect("there");
        assert_eq!(t.read_to, None, "another file is read from its start");
    }

    #[tokio::test]
    async fn what_is_older_than_a_month_is_swept() {
        let pool = crate::memory().await.expect("opened");
        let mut conn = pool.acquire().await.expect("conn");
        let e = NewEvent {
            kind: "prompt",
            ..NewEvent::default()
        };
        log_at(&mut conn, "old", "", &e, now() - KEPT - 1)
            .await
            .expect("logged");
        log(&mut conn, "new", "", &e).await.expect("logged");
        keep_transcript(&mut conn, "new", "", "/t/n.jsonl")
            .await
            .expect("kept");
        sweep(&mut conn).await.expect("swept");
        assert!(
            events(&mut conn, "old", 0, None)
                .await
                .expect("read")
                .is_empty()
        );
        assert_eq!(
            events(&mut conn, "new", 0, None).await.expect("read").len(),
            1
        );
        assert!(transcript(&mut conn, "new").await.expect("read").is_some());
    }
}
