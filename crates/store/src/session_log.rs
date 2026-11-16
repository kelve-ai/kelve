//! The session log: what kelve's hook saw in each of the person's agent's
//! sessions, in order (`core::hook::step`), and where each session's agent
//! keeps its own transcript; read back as the log lists sessions and shows
//! one. Kept a month.

use kelve_core::session::{Ended, Event, Kind};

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
    // Cursor's edit comes as a Read of the file, then the Write, under one
    // call id: one step, what came last saying what it was.
    if e.kind == "tool"
        && agent == "cursor"
        && e.tool == Some("Write")
        && let Some(call) = e.call
    {
        let same: Option<i64> = sqlx::query_scalar(
            "update session_events set tool = coalesce(?3, tool), input = coalesce(?4, input),
                    ended = coalesce(?5, ended), size = coalesce(?6, size), error = ?7
              where session = ?1 and call = ?2 and kind = 'tool' and tool = 'Read'
                and subagent is ?8
              returning seq",
        )
        .bind(session)
        .bind(call)
        .bind(e.tool)
        .bind(e.input)
        .bind(e.ended)
        .bind(e.size)
        .bind(e.error)
        .bind(e.subagent)
        .fetch_optional(&mut *conn)
        .await?;
        if let Some(seq) = same {
            return Ok(seq);
        }
    }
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

/// A session's own events, in order, as the log kept them: not its
/// subagents'.
pub async fn events(conn: &mut Conn, session: &str) -> Result<Vec<Event>> {
    type Row = (
        i64,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<i64>,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "select at, kind, call, tool, input, ended, size, error, text, cwd from session_events
          where session = ? and subagent is null order by seq",
    )
    .bind(session)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(at, kind, call, tool, input, ended, size, error, text, cwd)| Event {
                kind: Kind::parse(&kind),
                at: Some(at),
                call,
                tool,
                input,
                ended: ended.as_deref().and_then(Ended::parse),
                size,
                error,
                text,
                cwd,
                by: None,
            },
        )
        .collect())
}

/// A session as the log lists it: its agent, when it started and last did
/// something, what the person first asked, and how many times kelve
/// reminded it of their way.
#[derive(Debug, Clone, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct Summary {
    pub session: String,
    pub agent: String,
    pub first: i64,
    pub last: i64,
    pub asked: Option<String>,
    pub reminders: i64,
}

/// The sessions in the log, the latest first: never a run of Try it's. What was given at one
/// moment, to the agent or one of its subagents, at one tool call, is one
/// reminder; what a session starts with, and after it compacts, is one
/// (`server::sessions` groups them so too).
pub async fn sessions(conn: &mut Conn) -> Result<Vec<Summary>> {
    Ok(sqlx::query_as(
        "select e.session, max(e.agent) as agent, min(e.at) as first, max(e.at) as last,
                (select text from session_events p
                  where p.session = e.session and p.kind = 'prompt' and p.subagent is null
                    and trim(coalesce(p.text, '')) != ''
                  order by p.seq limit 1) as asked,
                (select count(*) from (select distinct moment, subagent, calls, coalesce(call, '')
                   from given g
                  where g.session = e.session
                    and (g.line is not null or g.form != ''))) as reminders
           from session_events e
          where e.session not in (select session from try_sessions)
          group by e.session
          order by first desc
          limit 500",
    )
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
        Option<String>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "select at, kind, call, tool, input, ended, error, text, cwd, subagent from session_events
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
            |(at, kind, call, tool, input, ended, error, text, cwd, by)| Event {
                kind: Kind::parse(&kind),
                at: Some(at),
                call,
                tool,
                input,
                ended: ended.as_deref().and_then(Ended::parse),
                error,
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

/// Where a session's transcript is, and whose it is, when the hook said.
pub async fn transcript(conn: &mut Conn, session: &str) -> Result<Option<(String, String)>> {
    Ok(
        sqlx::query_as("select path, agent from session_transcripts where session = ?")
            .bind(session)
            .fetch_optional(&mut *conn)
            .await?,
    )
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

/// A count that changes whenever another connection to the store commits
/// (SQLite's `data_version`): how kelve's service notices what kelve's
/// hook wrote with no server. Only the same connection's counts compare.
pub async fn data_version(conn: &mut Conn) -> Result<i64> {
    Ok(sqlx::query_scalar("pragma data_version")
        .fetch_one(&mut *conn)
        .await?)
}

/// Where the log has got to: the newest event kept, and the newest gift.
/// It changes when the hook keeps either.
pub async fn mark(conn: &mut Conn) -> Result<(i64, i64)> {
    Ok(sqlx::query_as(
        "select (select coalesce(max(rowid), 0) from session_events),
                (select coalesce(max(rowid), 0) from given)",
    )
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

    #[tokio::test]
    async fn a_tool_call_is_one_step_its_last_word_saying_what_it_was() {
        let pool = crate::memory().await.expect("opened");
        let mut conn = pool.acquire().await.expect("conn");
        let read = NewEvent {
            kind: "tool",
            call: Some("c1"),
            tool: Some("Read"),
            input: Some(r#"{"file_path":"/w/price.py"}"#),
            ended: Some("ok"),
            ..NewEvent::default()
        };
        let write = NewEvent {
            tool: Some("Write"),
            ..read
        };
        assert_eq!(
            log_at(&mut conn, "s", "cursor", &read, 1)
                .await
                .expect("logged"),
            1
        );
        assert_eq!(
            log_at(&mut conn, "s", "cursor", &write, 2)
                .await
                .expect("logged"),
            1
        );
        let events = events(&mut conn, "s").await.expect("read");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].tool.as_deref(), Some("Write"));
        // Another call is another step.
        let other = NewEvent {
            call: Some("c2"),
            ..read
        };
        assert_eq!(
            log_at(&mut conn, "s", "cursor", &other, 3)
                .await
                .expect("logged"),
            2
        );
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
        assert_eq!(transcript(&mut conn, "s").await.expect("read"), None);
        keep_transcript(&mut conn, "s", "claude", "/t/s.jsonl")
            .await
            .expect("kept");
        keep_transcript(&mut conn, "s", "", "/t/other.jsonl")
            .await
            .expect("kept");
        assert_eq!(
            transcript(&mut conn, "s").await.expect("read"),
            Some(("/t/other.jsonl".to_string(), "claude".to_string())),
            "the latest path, and the agent it was"
        );
    }

    #[tokio::test]
    async fn sessions_are_listed_the_latest_first_with_their_reminders() {
        let pool = crate::memory().await.expect("opened");
        let mut conn = pool.acquire().await.expect("conn");
        let said = |kind, text| NewEvent {
            kind,
            text,
            ..NewEvent::default()
        };
        log_at(&mut conn, "a", "claude", &said("prompt", Some("  ")), 100)
            .await
            .expect("logged");
        log_at(
            &mut conn,
            "a",
            "claude",
            &said("prompt", Some("Fix the export")),
            110,
        )
        .await
        .expect("logged");
        log_at(
            &mut conn,
            "a",
            "claude",
            &said("turn_end", Some("Done.")),
            400,
        )
        .await
        .expect("logged");
        log_at(&mut conn, "b", "codex", &said("prompt", None), 500)
            .await
            .expect("logged");
        // What the agent started with, and what a subagent did: two
        // reminders, each kept apart.
        for subagent in ["", "sub"] {
            let gift = crate::persona::Gift {
                session: "a",
                subagent,
                line: kelve_core::persona::CHARACTER,
                moment: kelve_core::moments::Moment::SessionStart,
                form: kelve_core::persona::Form::Core,
                root: None,
                calls: 0,
                call: None,
                counted: true,
            };
            crate::persona::give(&mut conn, &gift).await.expect("given");
        }
        crate::persona::began(&mut conn, "a").await.expect("began");
        let all = sessions(&mut conn).await.expect("listed");
        assert_eq!(
            all.iter().map(|s| s.session.as_str()).collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert_eq!(all[1].asked.as_deref(), Some("Fix the export"));
        assert_eq!((all[1].first, all[1].last, all[1].reminders), (100, 400, 2));
        assert_eq!(all[0].reminders, 0);
        let read = events(&mut conn, "a").await.expect("read");
        assert_eq!(read.len(), 3);
        assert_eq!(read[2].kind, Some(Kind::TurnEnd));
        assert_eq!(read[2].at, Some(400));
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
