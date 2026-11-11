//! The agent loop's own queries (docs/skills.md): whether a handover was
//! worth a debrief, the debrief of a piece of work, the commit last compared
//! with a handover, evidence the learn job has had, skills given to a
//! session through the hook, changes kelve made to skill files, and the
//! past task each piece of work becomes.

use crate::checks::{self, NewTask, PastTask};
use crate::{Conn, Result, now};

/// A piece of work, as debriefs roll it up: the repository it's in, as all
/// its worktrees share it, the branch, and from when work there joins the
/// debrief not yet sent, within a working day.
#[derive(Debug, Clone, Copy, Default)]
pub struct Work<'a> {
    pub root: &'a str,
    /// The repository's git folder, or '' when it isn't known: then the
    /// same folder.
    pub repo: &'a str,
    pub branch: &'a str,
    pub session: &'a str,
    pub since: i64,
    /// A handover that's more of a debrief's work only when it changes a
    /// file that work changed: one commit, or only what isn't committed.
    /// None for a branch handed over whole, which is always its branch's
    /// work going on.
    pub shares: Option<i64>,
}

/// The debrief of the work a handover is part of, when there is one.
pub async fn debrief_of_handover(conn: &mut Conn, handover: i64) -> Result<Option<i64>> {
    Ok(
        sqlx::query_scalar("select id from debriefs where handover = ? order by id desc limit 1")
            .bind(handover)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// The session a debrief's work was done in, once the hook says.
pub async fn debrief_session(conn: &mut Conn, debrief: i64, session: &str) -> Result<()> {
    sqlx::query("update debriefs set session = ? where id = ? and session = ''")
        .bind(session)
        .bind(debrief)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The debrief failed its checks for good: home says so, with Ask it again.
pub async fn debrief_failed(conn: &mut Conn, debrief: i64, why: &str) -> Result<()> {
    sqlx::query(
        "update debriefs set state = 'failed', last_error = ?, updated_at = ? where id = ? and state != 'sent'",
    )
    .bind(why)
    .bind(now())
    .bind(debrief)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// When the session last had a debrief sent: its next piece of work began
/// after.
pub async fn last_sent(conn: &mut Conn, session: &str) -> Result<Option<i64>> {
    Ok(
        sqlx::query_scalar(
            "select max(sent_at) from debriefs where session = ? and state = 'sent'",
        )
        .bind(session)
        .fetch_one(&mut *conn)
        .await?,
    )
}

/// The commit last compared with a handover, now.
pub async fn compared_head(conn: &mut Conn, handover: i64, head: &str) -> Result<()> {
    sqlx::query("update handovers set compared_head = ?, compared_at = ? where id = ?")
        .bind(head)
        .bind(now())
        .bind(handover)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The commit last compared with a handover, '' for none.
pub async fn compared_of(conn: &mut Conn, handover: i64) -> Result<String> {
    Ok(
        sqlx::query_scalar("select compared_head from handovers where id = ?")
            .bind(handover)
            .fetch_optional(&mut *conn)
            .await?
            .unwrap_or_default(),
    )
}

/// The learn job had this evidence.
pub async fn learned(conn: &mut Conn, ids: &[i64]) -> Result<()> {
    let at = now();
    for id in ids {
        sqlx::query("update evidence set learned_at = ? where id = ?")
            .bind(at)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// Gives a skill to a session: whether it's the first time.
pub async fn give(conn: &mut Conn, session: &str, skill: &str) -> Result<bool> {
    let done = sqlx::query(
        "insert into skills_given (session, skill, at) values (?, ?, ?)
         on conflict (session, skill) do nothing",
    )
    .bind(session)
    .bind(skill)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Whether a session has had a skill.
pub async fn given(conn: &mut Conn, session: &str, skill: &str) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "select exists(select 1 from skills_given where session = ? and skill = ?)",
    )
    .bind(session)
    .bind(skill)
    .fetch_one(&mut *conn)
    .await?)
}

/// A change kelve made to a skill's file.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct SkillEdit {
    pub id: i64,
    pub skill: Option<i64>,
    pub candidate: Option<i64>,
    pub root: String,
    pub name: String,
    /// `new` or `replaced`.
    pub relation: String,
    pub heading: String,
    pub old_heading: Option<String>,
    pub old_body: Option<String>,
    pub before: String,
    pub after: String,
    pub at: i64,
    pub undone_at: Option<i64>,
}

const EDIT: &str =
    "select id, skill, candidate, root, name, relation, heading, old_heading, old_body,
     before, after, at, undone_at from skill_edits";

pub async fn edit(conn: &mut Conn, id: i64) -> Result<Option<SkillEdit>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{EDIT} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// The latest changes kelve made to skills, the newest first.
pub async fn edits(conn: &mut Conn, most: i64) -> Result<Vec<SkillEdit>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{EDIT} order by at desc, id desc limit ?"
    )))
    .bind(most)
    .fetch_all(&mut *conn)
    .await?)
}

/// A change undone: whether it was there to undo.
pub async fn undone(conn: &mut Conn, id: i64) -> Result<bool> {
    let done =
        sqlx::query("update skill_edits set undone_at = ? where id = ? and undone_at is null")
            .bind(now())
            .bind(id)
            .execute(&mut *conn)
            .await?;
    Ok(done.rows_affected() > 0)
}

/// The past task a piece of work is, by its debrief, when it's kept.
pub async fn task_of(conn: &mut Conn, debrief: i64) -> Result<Option<PastTask>> {
    let id: Option<i64> =
        sqlx::query_scalar("select id from past_tasks where debrief = ? order by id desc limit 1")
            .bind(debrief)
            .fetch_optional(&mut *conn)
            .await?;
    match id {
        Some(id) => checks::task(conn, id).await,
        None => Ok(None),
    }
}

/// Keeps a piece of work as a past task, or brings it up to date: the
/// latest handover, what the person kept when it's known, and their
/// request when there is one. Where it started stays as it was first
/// kept. Its id.
pub async fn keep_task(conn: &mut Conn, t: &NewTask<'_>) -> Result<i64> {
    let Some(debrief) = t.debrief else {
        return checks::add_task(conn, t).await;
    };
    match task_of(conn, debrief).await? {
        Some(task) => {
            let request = kelve_core::text::clip(
                kelve_core::redact::redact(t.request).trim(),
                checks::REQUEST,
            );
            sqlx::query(
                "update past_tasks set handover = coalesce(?, handover),
                   kept = coalesce(?, kept),
                   request = case when ? = '' then request else ? end
                 where id = ?",
            )
            .bind(t.handover)
            .bind(t.kept)
            .bind(&request)
            .bind(&request)
            .bind(task.id)
            .execute(&mut *conn)
            .await?;
            Ok(task.id)
        }
        None => checks::add_task(conn, t).await,
    }
}

/// What the person kept of the work handed over: the commit it's in. A
/// later commit moves it only when the person changed the work's own files
/// in it (`edited`): one that's only other work leaves it where it was, so
/// a past task's reference is never someone else's change.
pub async fn kept_at(conn: &mut Conn, handover: i64, kept: &str, edited: bool) -> Result<u64> {
    let done =
        sqlx::query("update past_tasks set kept = ? where handover = ? and (kept is null or ?)")
            .bind(kept)
            .bind(handover)
            .bind(edited)
            .execute(&mut *conn)
            .await?;
    Ok(done.rows_affected())
}

/// The latest research asked on a decision that isn't answered yet.
pub async fn research_waiting(conn: &mut Conn, decision: i64) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar(
        "select id from research where decision = ? and state in ('waiting', 'running', 'failed')
          order by id desc limit 1",
    )
    .bind(decision)
    .fetch_optional(&mut *conn)
    .await?)
}

/// A research's row, by its id.
pub async fn research(conn: &mut Conn, id: i64) -> Result<Option<crate::debriefs::Research>> {
    Ok(sqlx::query_as(
        "select id, decision, state, question, answer, asked_at, answered_at, placed_at from research where id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?)
}

/// An explanation's row, by its id.
pub async fn explanation(conn: &mut Conn, id: i64) -> Result<Option<crate::debriefs::Explanation>> {
    Ok(sqlx::query_as(
        "select id, debrief, idea, key, print, state, answer, asked_at, answered_at
           from explanations where id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?)
}

/// The branch a handover was read on, when it didn't say.
pub async fn set_branch(conn: &mut Conn, handover: i64, branch: &str) -> Result<()> {
    sqlx::query("update handovers set branch = ? where id = ? and branch = ''")
        .bind(branch)
        .bind(handover)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    use crate::memory;

    #[tokio::test]
    async fn a_skill_is_given_to_a_session_once() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        assert!(give(&mut conn, "s", "|rust").await.expect("given"));
        assert!(!give(&mut conn, "s", "|rust").await.expect("again"));
        assert!(
            give(&mut conn, "t", "|rust")
                .await
                .expect("another session")
        );
        assert!(given(&mut conn, "s", "|rust").await.expect("asked"));
    }
}
