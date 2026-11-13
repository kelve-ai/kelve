//! The session log: what kelve's hook saw in each of the person's agent's
//! sessions, in order (`core::hook::step`), and where each session's agent
//! keeps its own transcript. Kept a month.

use crate::{Conn, Result, now};

/// How long the log is kept: a month.
pub const KEPT: i64 = 30 * 24 * 60 * 60 * 1000;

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
    pub cwd: Option<&'a str>,
    pub subagent: Option<&'a str>,
}

/// The session the newest event was in, if any.
pub async fn newest(conn: &mut Conn) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("select session from session_events order by at desc, seq desc limit 1")
            .fetch_optional(&mut *conn)
            .await?,
    )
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
           (session, agent, seq, at, kind, call, tool, input, ended, size, error, text, cwd,
            subagent)
         values (?1, ?2,
           (select coalesce(max(seq), 0) + 1 from session_events where session = ?1),
           ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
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
    .bind(e.cwd)
    .bind(e.subagent)
    .fetch_one(&mut *conn)
    .await?)
}

/// An event as the log kept it.
#[derive(Debug, Clone, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct Logged {
    pub seq: i64,
    pub kind: String,
    pub tool: Option<String>,
    pub input: Option<String>,
    pub ended: Option<String>,
    pub error: Option<String>,
    pub text: Option<String>,
}

/// A session's events from `seq - before` to `seq + after`, in order.
pub async fn around(
    conn: &mut Conn,
    session: &str,
    seq: i64,
    before: i64,
    after: i64,
) -> Result<Vec<Logged>> {
    Ok(sqlx::query_as(
        "select seq, kind, tool, input, ended, error, text from session_events
          where session = ? and seq between ? and ? order by seq",
    )
    .bind(session)
    .bind(seq - before)
    .bind(seq + after)
    .fetch_all(&mut *conn)
    .await?)
}

/// Where the agent's turn began in a session, or a subagent's: the
/// person's last message, or the subagent's last start; the session's
/// start when there's been none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Turn {
    /// Its first event's place in the session.
    pub seq: i64,
    /// When, in milliseconds.
    pub at: i64,
}

/// Where the turn now going on began: the agent's own (`subagent` None),
/// from the person's last message; or a subagent's, from its last start.
pub async fn turn(conn: &mut Conn, session: &str, subagent: Option<&str>) -> Result<Turn> {
    let row: Option<(i64, i64)> = match subagent {
        None => {
            sqlx::query_as(
                "select seq, at from session_events where session = ? and kind = 'prompt'
                  order by seq desc limit 1",
            )
            .bind(session)
            .fetch_optional(&mut *conn)
            .await?
        }
        Some(id) => {
            sqlx::query_as(
                "select seq, at from session_events
                  where session = ? and kind = 'subagent' and subagent = ?
                  order by seq desc limit 1",
            )
            .bind(session)
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?
        }
    };
    Ok(row.map_or_else(Turn::default, |(seq, at)| Turn { seq, at }))
}

/// A session's events from a place on, in order, as `core::session` reads
/// them: the agent's own and all its subagents' (`subagent` None), or one
/// subagent's.
pub async fn from(
    conn: &mut Conn,
    session: &str,
    subagent: Option<&str>,
    seq: i64,
) -> Result<Vec<kelve_core::session::Event>> {
    type Row = (
        i64,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "select at, kind, call, tool, input, ended, text, cwd, subagent from session_events
          where session = ?1 and seq >= ?2 and (?3 is null or subagent = ?3)
          order by seq",
    )
    .bind(session)
    .bind(seq)
    .bind(subagent)
    .fetch_all(&mut *conn)
    .await?;
    use kelve_core::session::{Ended, Event, Kind};
    Ok(rows
        .into_iter()
        .map(
            |(at, kind, call, tool, input, ended, text, cwd, by)| Event {
                kind: Kind::parse(&kind),
                at: Some(at),
                call,
                tool,
                input,
                ended: ended.as_deref().and_then(Ended::parse),
                text,
                cwd,
                by,
                ..Event::default()
            },
        )
        .collect())
}

/// How many tool calls an agent has made in a session, from a place on:
/// the agent's own (`subagent` None), or a subagent's.
pub async fn calls(
    conn: &mut Conn,
    session: &str,
    subagent: Option<&str>,
    seq: i64,
) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "select count(*) from session_events
          where session = ?1 and seq >= ?2 and kind = 'tool'
            and (subagent = ?3 or (?3 is null and subagent is null))",
    )
    .bind(session)
    .bind(seq)
    .bind(subagent)
    .fetch_one(&mut *conn)
    .await?)
}

/// How many times a subagent has started in a session: more than once, and
/// it compacted its conversation.
pub async fn starts(conn: &mut Conn, session: &str, subagent: &str) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "select count(*) from session_events
          where session = ? and kind = 'subagent' and subagent = ?",
    )
    .bind(session)
    .bind(subagent)
    .fetch_one(&mut *conn)
    .await?)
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
           agent = case when excluded.agent = '' then agent else excluded.agent end",
    )
    .bind(session)
    .bind(agent)
    .bind(path)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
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

    /// A session's events as the log keeps them: each one's place, kind,
    /// call and how it ended.
    async fn kept(
        conn: &mut Conn,
        session: &str,
    ) -> Vec<(i64, String, Option<String>, Option<String>)> {
        sqlx::query_as(
            "select seq, kind, call, ended from session_events where session = ? order by seq",
        )
        .bind(session)
        .fetch_all(&mut *conn)
        .await
        .expect("read")
    }

    /// Where session `s`'s transcript is kept, and whose it is.
    async fn transcript(conn: &mut Conn) -> Option<(String, String)> {
        sqlx::query_as("select path, agent from session_transcripts where session = 's'")
            .fetch_optional(&mut *conn)
            .await
            .expect("read")
    }

    #[tokio::test]
    async fn a_sessions_events_are_kept_in_order() {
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
        log(&mut conn, "s", "claude", &prompt)
            .await
            .expect("logged");
        let all = kept(&mut conn, "s").await;
        assert_eq!(all.iter().map(|e| e.0).collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(
            all[1],
            (
                2,
                "tool".to_string(),
                Some("toolu_1".to_string()),
                Some("failed".to_string())
            )
        );
    }

    #[tokio::test]
    async fn a_transcripts_path_is_kept_and_whose_it_is() {
        let pool = crate::memory().await.expect("opened");
        let mut conn = pool.acquire().await.expect("conn");
        assert_eq!(transcript(&mut conn).await, None);
        keep_transcript(&mut conn, "s", "claude", "/t/s.jsonl")
            .await
            .expect("kept");
        keep_transcript(&mut conn, "s", "", "/t/other.jsonl")
            .await
            .expect("kept");
        assert_eq!(
            transcript(&mut conn).await,
            Some(("/t/other.jsonl".to_string(), "claude".to_string())),
            "the latest path, and the agent it was"
        );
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
        assert!(kept(&mut conn, "old").await.is_empty());
        assert_eq!(kept(&mut conn, "new").await.len(), 1);
    }
}
