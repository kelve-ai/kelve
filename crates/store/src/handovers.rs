//! What the person's agent handed over, as it showed its work in kelve: the
//! change as kelve read it then, kept to compare with what's committed
//! later (`server::handover`). And what the person said to the agent as it
//! worked, as its hook saw each message, kept a week.

use sqlx::Connection;

use crate::{Conn, Result, now};

/// A handover, as kept.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Handover {
    pub id: i64,
    pub opened: Option<i64>,
    pub root: String,
    pub branch: String,
    pub base: String,
    pub change: String,
    pub head: String,
    pub uncommitted: bool,
    pub agent: String,
    pub session: String,
    pub title: String,
    pub said: String,
    pub files: i64,
    pub added: i64,
    pub removed: i64,
    /// More was handed over than kelve kept.
    pub cut: bool,
    pub at: i64,
    pub compared_at: Option<i64>,
}

/// A handover to keep.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewHandover<'a> {
    pub opened: Option<i64>,
    pub root: &'a str,
    pub branch: &'a str,
    pub base: &'a str,
    pub change: &'a str,
    pub head: &'a str,
    pub uncommitted: bool,
    pub agent: &'a str,
    pub session: &'a str,
    pub title: &'a str,
    pub said: &'a str,
    pub cut: bool,
}

/// A file handed over: its status, its hunks as JSON, and its text, secrets
/// masked, when it wasn't too big to keep.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct HandedFile {
    pub path: String,
    /// `added`, `modified` or `deleted`.
    pub status: String,
    pub moved_from: Option<String>,
    pub skip: Option<String>,
    pub added: i64,
    pub removed: i64,
    pub hunks: String,
    pub text: Option<String>,
}

const HANDOVER: &str = "select id, opened, root, branch, base, change, head, uncommitted, agent,
     session, title, said, files, added, removed, cut, at, compared_at from handovers";

/// Keeps a handover and its files, all or none: its id.
pub async fn add(conn: &mut Conn, h: &NewHandover<'_>, files: &[HandedFile]) -> Result<i64> {
    let mut tx = conn.begin_with("begin immediate").await?;
    let id = add_in(&mut tx, h, files).await?;
    tx.commit().await?;
    Ok(id)
}

async fn add_in(conn: &mut Conn, h: &NewHandover<'_>, files: &[HandedFile]) -> Result<i64> {
    let added: i64 = files.iter().map(|f| f.added).sum();
    let removed: i64 = files.iter().map(|f| f.removed).sum();
    let id: i64 = sqlx::query_scalar(
        "insert into handovers (opened, root, branch, base, change, head, uncommitted, agent,
           session, title, said, files, added, removed, cut, at)
         values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         returning id",
    )
    .bind(h.opened)
    .bind(h.root)
    .bind(h.branch)
    .bind(h.base)
    .bind(h.change)
    .bind(h.head)
    .bind(h.uncommitted)
    .bind(h.agent)
    .bind(h.session)
    .bind(h.title)
    .bind(h.said)
    .bind(i64::try_from(files.len()).unwrap_or(i64::MAX))
    .bind(added)
    .bind(removed)
    .bind(h.cut)
    .bind(now())
    .fetch_one(&mut *conn)
    .await?;
    for f in files {
        sqlx::query(
            "insert into handover_files (handover, path, status, moved_from, skip, added, removed, hunks, text)
             values (?, ?, ?, ?, ?, ?, ?, ?, ?)
             on conflict (handover, path) do nothing",
        )
        .bind(id)
        .bind(&f.path)
        .bind(&f.status)
        .bind(&f.moved_from)
        .bind(&f.skip)
        .bind(f.added)
        .bind(f.removed)
        .bind(&f.hunks)
        .bind(&f.text)
        .execute(&mut *conn)
        .await?;
    }
    Ok(id)
}

pub async fn get(conn: &mut Conn, id: i64) -> Result<Option<Handover>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{HANDOVER} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// The latest handover kept for something opened, and the debrief of it,
/// when there is one.
pub async fn latest_for(conn: &mut Conn, opened: i64) -> Result<Option<(i64, Option<i64>)>> {
    Ok(sqlx::query_as(
        "select h.id, (select d.id from debriefs d where d.handover = h.id order by d.id desc limit 1)
           from handovers h where h.opened = ? order by h.id desc limit 1",
    )
    .bind(opened)
    .fetch_optional(&mut *conn)
    .await?)
}

/// The files of a handover, by path.
pub async fn files(conn: &mut Conn, id: i64) -> Result<Vec<HandedFile>> {
    Ok(sqlx::query_as(
        "select path, status, moved_from, skip, added, removed, hunks, text
           from handover_files where handover = ? order by path",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?)
}

/// The files of a handover as a debrief reads them: only what no other
/// debrief had covered, as `new_part` kept it. A file none of which is new
/// is left out; one only partly new has only its new hunks.
pub async fn new_files(conn: &mut Conn, id: i64) -> Result<Vec<HandedFile>> {
    Ok(sqlx::query_as(
        "select path, status, moved_from, skip, coalesce(new_added, added) as added,
                coalesce(new_removed, removed) as removed, coalesce(new_hunks, hunks) as hunks, text
           from handover_files where handover = ? and seen = 0 order by path",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?)
}

/// How much of a file handed over is new.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewPart {
    /// All of it.
    Whole,
    /// Only these hunks, as JSON, with their counts.
    Hunks {
        hunks: String,
        added: i64,
        removed: i64,
    },
    /// None of it.
    Seen,
}

/// Keeps how much of each file of a handover is new, by path: files not
/// named are wholly new.
pub async fn new_part(conn: &mut Conn, id: i64, parts: &[(String, NewPart)]) -> Result<()> {
    let mut tx = conn.begin_with("begin immediate").await?;
    sqlx::query(
        "update handover_files set seen = 0, new_hunks = null, new_added = null, new_removed = null
          where handover = ?",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    for (path, part) in parts {
        let (seen, hunks, added, removed) = match part {
            NewPart::Whole => continue,
            NewPart::Seen => (true, None, None, None),
            NewPart::Hunks {
                hunks,
                added,
                removed,
            } => (false, Some(hunks.as_str()), Some(*added), Some(*removed)),
        };
        sqlx::query(
            "update handover_files set seen = ?, new_hunks = ?, new_added = ?, new_removed = ?
              where handover = ? and path = ?",
        )
        .bind(seen)
        .bind(hunks)
        .bind(added)
        .bind(removed)
        .bind(id)
        .bind(path)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// The repository a handover is in, as all its worktrees share it.
pub async fn set_repo(conn: &mut Conn, id: i64, repo: &str) -> Result<()> {
    sqlx::query("update handovers set repo = ? where id = ?")
        .bind(repo)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The latest handover in a repository since a time: what a commit there
/// is compared with.
pub async fn latest_in(conn: &mut Conn, root: &str, since: i64) -> Result<Option<Handover>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{HANDOVER} where root = ? and at >= ? order by at desc, id desc limit 1"
    )))
    .bind(root)
    .bind(since)
    .fetch_optional(&mut *conn)
    .await?)
}

/// The hook saw the agent open something in kelve, in its session: the
/// handovers made as it opened it, not yet of a session, are that
/// session's.
pub async fn of_session(conn: &mut Conn, opened: i64, session: &str) -> Result<u64> {
    let done = sqlx::query("update handovers set session = ? where opened = ? and session = ''")
        .bind(session)
        .bind(opened)
        .execute(&mut *conn)
        .await?;
    Ok(done.rows_affected())
}

/// The files any agent's session edited since a time, as its hook saw it
/// write them: work that's an agent's, whichever session, not the person's.
pub async fn edited_by_agents_since(conn: &mut Conn, since: i64) -> Result<Vec<(String, String)>> {
    Ok(
        sqlx::query_as("select root, path from touched where edited_at >= ? order by edited_at")
            .bind(since)
            .fetch_all(&mut *conn)
            .await?,
    )
}

/// When each agent session but `except` worked in each folder lately, as
/// its hook saw it read, edit or hand over there: the first and the last it
/// did.
pub async fn agents_at_work(
    conn: &mut Conn,
    since: i64,
    except: &str,
) -> Result<Vec<(String, i64, i64)>> {
    Ok(sqlx::query_as(
        "select root, min(first), max(last) from (
            select session, root, min(at) as first, max(max(at), coalesce(max(edited_at), 0)) as last
              from touched where at >= ?1 and session != ?2 group by session, root
            union all
            select session, root, min(at), max(at) from handovers
             where session != '' and session != ?2 and at >= ?1 group by session, root
         ) group by session, root",
    )
    .bind(since)
    .bind(except)
    .fetch_all(&mut *conn)
    .await?)
}

/// Each later handover's folder and the commit it handed over at: what was
/// committed up to it was an agent's work, handed over, not the person's.
pub async fn heads_after(conn: &mut Conn, id: i64, since: i64) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query_as(
        "select root, head from handovers where id != ?1 and at > ?2 and head != '' order by at",
    )
    .bind(id)
    .bind(since)
    .fetch_all(&mut *conn)
    .await?)
}

/// A commit was compared with a handover, now.
pub async fn compared(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query("update handovers set compared_at = ? where id = ?")
        .bind(now())
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Lets go of the text and the hunks of the files of handovers from before
/// a time, once their debrief is sent, or there is none: what a debrief
/// shows of its change, and what the person's later commits are compared
/// with, are both done with by then. The handover itself stays, with what a
/// debrief or a past task says of it. How many files were emptied.
pub async fn sweep_texts(conn: &mut Conn, before: i64) -> Result<u64> {
    let done = sqlx::query(
        "update handover_files set text = null, hunks = '[]'
          where (text is not null or hunks != '[]')
            and handover in (select h.id from handovers h where h.at < ?
                               and not exists (select 1 from debriefs d
                                                where d.handover = h.id and d.state != 'sent'))",
    )
    .bind(before)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected())
}

/// Lets go of handovers from before a time, and their files, but those a
/// debrief or a past task is of.
pub async fn sweep(conn: &mut Conn, before: i64) -> Result<u64> {
    let done = sqlx::query(
        "delete from handovers where at < ?
           and id not in (select handover from debriefs where handover is not null)
           and id not in (select handover from past_tasks where handover is not null)",
    )
    .bind(before)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected())
}

/// The longest message kept, in characters.
pub const MESSAGE: usize = 2_000;

/// A message the person sent their agent.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Message {
    pub id: i64,
    pub session: String,
    pub agent: String,
    pub root: String,
    pub text: String,
    pub at: i64,
}

/// Keeps a message the person sent their agent: short, secrets stripped.
/// Its id, or none for an empty one.
pub async fn keep_message(
    conn: &mut Conn,
    session: &str,
    agent: &str,
    root: &str,
    text: &str,
) -> Result<Option<i64>> {
    let text = kelve_core::text::clip(kelve_core::redact::redact(text).trim(), MESSAGE);
    if text.is_empty() {
        return Ok(None);
    }
    Ok(Some(
        sqlx::query_scalar(
            "insert into messages (session, agent, root, text, at) values (?, ?, ?, ?, ?)
             returning id",
        )
        .bind(session)
        .bind(agent)
        .bind(root)
        .bind(text)
        .bind(now())
        .fetch_one(&mut *conn)
        .await?,
    ))
}

/// The messages of a session since a time, the earliest first.
pub async fn messages(conn: &mut Conn, session: &str, since: i64) -> Result<Vec<Message>> {
    Ok(sqlx::query_as(
        "select id, session, agent, root, text, at from messages
          where session = ? and at >= ? order by at, id",
    )
    .bind(session)
    .bind(since)
    .fetch_all(&mut *conn)
    .await?)
}

/// Lets go of messages from before a time.
pub async fn sweep_messages(conn: &mut Conn, before: i64) -> Result<u64> {
    let done = sqlx::query("delete from messages where at < ?")
        .bind(before)
        .execute(&mut *conn)
        .await?;
    Ok(done.rows_affected())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
}
