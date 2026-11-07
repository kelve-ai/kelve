//! What the person's agent did as it worked, as kelve's hook saw it: each
//! moment in a session, the files it read or edited, and what's kept for an
//! agent that can't be given text at once.
//! Kept a day.

use crate::{Conn, Result, now};

/// The moment before this one in a session, if there was one in the last
/// day: when it was, and what it was.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Before {
    pub at: Option<i64>,
    /// `prompt`, `read`, `edit`, `ran`, `failed`, `next`, `opened` or `end`;
    /// empty when there was none, or for one kept before kinds were.
    pub what: String,
}

/// A moment in a session, now, of kind `what`, as `agent`'s hook saw it:
/// the one before it, if there was one in the last day.
pub async fn moment_now(conn: &mut Conn, session: &str, what: &str, agent: &str) -> Result<Before> {
    let at = now();
    let day_ago = at - 24 * 60 * 60 * 1000;
    let before: Option<(i64, String)> =
        sqlx::query_as("select at, what from moments where session = ?")
            .bind(session)
            .fetch_optional(&mut *conn)
            .await?;
    sqlx::query(
        "insert into moments (session, at, what, agent, prompt_at) values (?1, ?2, ?3, ?4, ?5)
         on conflict (session) do update set at = excluded.at, what = excluded.what,
           agent = case when excluded.agent = '' then agent else excluded.agent end,
           prompt_at = coalesce(excluded.prompt_at, prompt_at)",
    )
    .bind(session)
    .bind(at)
    .bind(what)
    .bind(agent)
    .bind((what == "prompt").then_some(at))
    .execute(&mut *conn)
    .await?;
    sqlx::query("delete from moments where at < ?")
        .bind(day_ago)
        .execute(&mut *conn)
        .await?;
    Ok(match before {
        Some((at, what)) if at >= day_ago => Before { at: Some(at), what },
        _ => Before::default(),
    })
}

/// A session as kelve's hook last saw it, within the last day.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Session {
    pub session: String,
    /// The agent, as its hook names it: "claude".
    pub agent: String,
    /// Its last moment's kind.
    pub what: String,
    /// When that was.
    pub at: i64,
    /// When the person last wrote in it, if its hook saw them.
    pub prompt_at: Option<i64>,
}

/// Every session kelve's hook saw in the last day, the latest first.
pub async fn sessions(conn: &mut Conn) -> Result<Vec<Session>> {
    Ok(sqlx::query_as(
        "select session, agent, what, at, prompt_at from moments order by at desc, session",
    )
    .fetch_all(&mut *conn)
    .await?)
}

/// Keeps that the agent read or edited a file in a session.
pub async fn touch(
    conn: &mut Conn,
    session: &str,
    root: &str,
    path: &str,
    edited: bool,
) -> Result<()> {
    let at = now();
    sqlx::query(
        "insert into touched (session, root, path, edited, at, edited_at) values (?, ?, ?, ?, ?, ?)
         on conflict (session, root, path) do update set at = excluded.at,
           edited = max(edited, excluded.edited),
           edited_at = coalesce(excluded.edited_at, edited_at)",
    )
    .bind(session)
    .bind(root)
    .bind(path)
    .bind(edited)
    .bind(at)
    .bind(edited.then_some(at))
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The deepest folder the agent's hook saw it work in that holds `dir`, or
/// is it, with folders told apart however the system writes them.
pub async fn touched_root_of(conn: &mut Conn, dir: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar(
        "select root from touched where root = ?1
            or replace(?1, ?2, '/') like replace(replace(replace(replace(root, ?2, '/'), '\\', '\\\\'), '%', '\\%'), '_', '\\_') || '/%' escape '\\'
          order by length(root) desc limit 1",
    )
    .bind(dir)
    .bind(std::path::MAIN_SEPARATOR_STR)
    .fetch_optional(&mut *conn)
    .await?)
}

/// The folders the agent's hook saw it work in, the latest first.
pub async fn roots_lately(conn: &mut Conn, most: i64) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "select root from touched group by root order by max(at) desc, root limit ?",
    )
    .bind(most)
    .fetch_all(&mut *conn)
    .await?)
}

/// When the agent last edited a file in a session, and in which folder.
pub async fn last_edit(conn: &mut Conn, session: &str) -> Result<Option<(String, i64)>> {
    Ok(sqlx::query_as(
        "select root, edited_at from touched where session = ? and edited_at is not null
          order by edited_at desc limit 1",
    )
    .bind(session)
    .fetch_optional(&mut *conn)
    .await?)
}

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
        sqlx::query_scalar("select text from held_for_agent where session = ? order by id")
            .bind(session)
            .fetch_all(&mut *conn)
            .await?;
    sqlx::query("delete from held_for_agent where session = ?")
        .bind(session)
        .execute(&mut *conn)
        .await?;
    Ok(texts)
}

/// How long what the hook saw is kept: a day.
pub async fn sweep(conn: &mut Conn) -> Result<()> {
    const DAY: i64 = 24 * 60 * 60 * 1000;
    let at = now();
    for table in ["touched", "held_for_agent"] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "delete from {table} where at < ?"
        )))
        .bind(at - DAY)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}
