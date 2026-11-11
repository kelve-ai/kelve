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
    /// Where the agent was working, as its hook said; None before kelve
    /// kept it.
    pub cwd: Option<String>,
    /// The subagent it happened in, by the agent's id for it.
    pub subagent: Option<String>,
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
    pub cwd: Option<&'a str>,
    pub subagent: Option<&'a str>,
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

/// A session's events from a time, and before another when one's given,
/// in order.
pub async fn events(
    conn: &mut Conn,
    session: &str,
    from: i64,
    to: Option<i64>,
) -> Result<Vec<Logged>> {
    Ok(sqlx::query_as(
        "select session, agent, seq, at, kind, call, tool, input, ended, size, error, text, cwd,
                subagent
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

/// When a session last handed over anything before a time: where an older
/// kelve's log of it ended, for a session with nothing taken yet.
pub async fn handed_over_before(
    conn: &mut Conn,
    session: &str,
    before: i64,
) -> Result<Option<i64>> {
    Ok(
        sqlx::query_scalar("select max(at) from handovers where session = ? and at < ?")
            .bind(session)
            .bind(before)
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// When a session next handed over anything after a time, if it has.
pub async fn handed_over_after(conn: &mut Conn, session: &str, after: i64) -> Result<Option<i64>> {
    Ok(
        sqlx::query_scalar("select min(at) from handovers where session = ? and at > ?")
            .bind(session)
            .bind(after)
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// How far a session's events in a folder have been taken into a log: none
/// yet, before kelve kept it.
pub async fn taken(conn: &mut Conn, session: &str, root: &str) -> Result<Option<i64>> {
    Ok(
        sqlx::query_scalar("select taken_to from session_taken where session = ? and root = ?")
            .bind(session)
            .bind(root)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// Keeps that a session's events in a folder are taken to a time, if
/// that's further than before.
pub async fn take_to(conn: &mut Conn, session: &str, root: &str, to: i64) -> Result<()> {
    sqlx::query(
        "insert into session_taken (session, root, taken_to) values (?1, ?2, ?3)
         on conflict (session, root) do update set taken_to = max(taken_to, excluded.taken_to)",
    )
    .bind(session)
    .bind(root)
    .bind(to)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The other sessions that worked in a folder, or one inside it, before a
/// time, with something there not yet taken into a log: by the folder their
/// hook said they were in. Rows from before kelve kept that never count.
pub async fn sessions_in(
    conn: &mut Conn,
    root: &str,
    before: i64,
    not: &str,
) -> Result<Vec<String>> {
    let inside = format!("{}/%", root.trim_end_matches('/'));
    Ok(sqlx::query_scalar(
        "select e.session from session_events e
          where e.session != ?1 and e.session != '' and e.at < ?2
            and e.cwd is not null and (e.cwd = ?3 or e.cwd like ?4)
            and e.at >= coalesce(
              (select taken_to from session_taken t where t.session = e.session and t.root = ?3), 0)
          group by e.session order by min(e.at)",
    )
    .bind(not)
    .bind(before)
    .bind(root)
    .bind(inside)
    .fetch_all(&mut *conn)
    .await?)
}

/// Whether any session changed a file in a folder, by an edit tool, that
/// no log has taken yet: by where its hook said it was, or the file it
/// named.
pub async fn changed_untaken(conn: &mut Conn, root: &str) -> Result<bool> {
    let inside = format!("{}/%", root.trim_end_matches('/'));
    let named = format!("%{}/%", root.trim_end_matches('/'));
    let n: i64 = sqlx::query_scalar(
        "select count(*) from session_events e
          where e.kind = 'tool'
            and lower(e.tool) in ('edit', 'multiedit', 'write', 'notebookedit', 'apply_patch',
                                  'str_replace', 'replace', 'write_file', 'create')
            and ((e.cwd is not null and (e.cwd = ?1 or e.cwd like ?2)) or e.input like ?3)
            and e.at >= coalesce(
              (select taken_to from session_taken t where t.session = e.session and t.root = ?1),
              (select max(at) + 1 from handovers h where h.session = e.session),
              0)",
    )
    .bind(root)
    .bind(inside)
    .bind(named)
    .fetch_one(&mut *conn)
    .await?;
    Ok(n > 0)
}

/// The stretch of one session a hand-over took into its log: events from
/// `from_at` up to, not including, `to_at`.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Window {
    pub handover: i64,
    pub debrief: i64,
    pub session: String,
    pub root: String,
    pub from_at: i64,
    pub to_at: i64,
}

/// Keeps what a hand-over took: its windows, each session marked taken to
/// its window's end. With no window, a row that says it took nothing, so
/// it's never taken again.
pub async fn keep_windows(
    conn: &mut Conn,
    handover: i64,
    debrief: i64,
    root: &str,
    windows: &[(String, i64, i64)],
) -> Result<()> {
    if windows.is_empty() {
        sqlx::query(
            "insert or ignore into log_windows (handover, debrief, session, root, from_at, to_at)
             values (?, ?, '', ?, 0, 0)",
        )
        .bind(handover)
        .bind(debrief)
        .bind(root)
        .execute(&mut *conn)
        .await?;
    }
    for (session, from, to) in windows {
        sqlx::query(
            "insert or ignore into log_windows (handover, debrief, session, root, from_at, to_at)
             values (?, ?, ?, ?, ?, ?)",
        )
        .bind(handover)
        .bind(debrief)
        .bind(session)
        .bind(root)
        .bind(from)
        .bind(to)
        .execute(&mut *conn)
        .await?;
        take_to(conn, session, root, *to).await?;
    }
    Ok(())
}

/// Whether a hand-over has taken what it takes.
pub async fn has_windows(conn: &mut Conn, handover: i64) -> Result<bool> {
    Ok(
        sqlx::query_scalar::<_, i64>("select count(*) from log_windows where handover = ?")
            .bind(handover)
            .fetch_one(&mut *conn)
            .await?
            > 0,
    )
}

/// What every hand-over of a log took, in the order they were handed over,
/// each one's sessions in the order their windows start.
pub async fn windows(conn: &mut Conn, debrief: i64) -> Result<Vec<Window>> {
    Ok(sqlx::query_as(
        "select handover, debrief, session, root, from_at, to_at from log_windows
          where debrief = ? and session != '' order by handover, from_at, session",
    )
    .bind(debrief)
    .fetch_all(&mut *conn)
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
    sqlx::query("delete from session_taken where taken_to < ?")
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

    #[tokio::test]
    async fn what_a_session_did_in_a_folder_is_taken_once() {
        let pool = crate::memory().await.expect("opened");
        let mut conn = pool.acquire().await.expect("conn");
        let edit = NewEvent {
            kind: "tool",
            tool: Some("Edit"),
            input: Some(r#"{"file_path":"/w/app/a.rs"}"#),
            cwd: Some("/w/app"),
            ..NewEvent::default()
        };
        let elsewhere = NewEvent {
            cwd: Some("/w/other"),
            input: Some(r#"{"file_path":"/w/other/a.rs"}"#),
            ..edit.clone()
        };
        let old = NewEvent {
            kind: "prompt",
            ..NewEvent::default()
        };
        log_at(&mut conn, "a", "claude", &edit, 100)
            .await
            .expect("logged");
        log_at(&mut conn, "b", "claude", &elsewhere, 100)
            .await
            .expect("logged");
        log_at(&mut conn, "c", "claude", &old, 100)
            .await
            .expect("logged");
        assert_eq!(
            sessions_in(&mut conn, "/w/app", 1_000, "")
                .await
                .expect("read"),
            ["a"]
        );
        assert!(changed_untaken(&mut conn, "/w/app").await.expect("read"));
        let handover = || crate::handovers::NewHandover {
            root: "/w/app",
            ..crate::handovers::NewHandover::default()
        };
        let one = crate::handovers::add(&mut conn, &handover(), &[])
            .await
            .expect("kept");
        let two = crate::handovers::add(&mut conn, &handover(), &[])
            .await
            .expect("kept");
        // Taken: no more, until it does more there.
        keep_windows(&mut conn, one, 9, "/w/app", &[("a".into(), 0, 200)])
            .await
            .expect("kept");
        assert!(has_windows(&mut conn, one).await.expect("read"));
        assert_eq!(
            taken(&mut conn, "a", "/w/app").await.expect("read"),
            Some(200)
        );
        assert!(
            sessions_in(&mut conn, "/w/app", 1_000, "")
                .await
                .expect("read")
                .is_empty()
        );
        assert!(!changed_untaken(&mut conn, "/w/app").await.expect("read"));
        take_to(&mut conn, "a", "/w/app", 150).await.expect("kept");
        assert_eq!(
            taken(&mut conn, "a", "/w/app").await.expect("read"),
            Some(200),
            "never back"
        );
        log_at(&mut conn, "a", "claude", &edit, 300)
            .await
            .expect("logged");
        assert!(changed_untaken(&mut conn, "/w/app").await.expect("read"));
        // A hand-over that took nothing is kept as having taken.
        keep_windows(&mut conn, two, 9, "/w/app", &[])
            .await
            .expect("kept");
        assert!(has_windows(&mut conn, two).await.expect("read"));
        let w = windows(&mut conn, 9).await.expect("read");
        assert_eq!(w.len(), 1, "the empty one isn't a window");
        assert_eq!((w[0].from_at, w[0].to_at), (0, 200));
    }
}
