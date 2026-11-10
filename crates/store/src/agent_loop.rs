//! The agent loop's own queries (docs/skills.md): whether a handover was
//! worth a debrief, the debrief of a piece of work, the commit last compared
//! with a handover, evidence the learn job has had, skills given to a
//! session through the hook, changes kelve made to skill files, and the
//! past task each piece of work becomes.

use sqlx::Connection;

use crate::candidates::Evidence;
use crate::checks::{self, NewTask, PastTask};
use crate::{Conn, Result, now};

/// Whether a debrief was due for a handover, and why, in a sentence.
pub async fn set_due(conn: &mut Conn, handover: i64, due: bool, why: &str) -> Result<()> {
    sqlx::query("update handovers set due = ?, due_why = ? where id = ?")
        .bind(due)
        .bind(why)
        .bind(handover)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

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

/// A debrief `d` whose work changed a file the handover `?5` changes, when
/// one is given (`Work::shares`): its files as its debrief reads them.
macro_rules! shares_a_file {
    () => {
        "(?5 is null or exists (
          select 1 from handovers e
            join handover_files ef on ef.handover = e.id and ef.seen = 0
            join handover_files nf on nf.handover = ?5 and nf.path = ef.path
           where e.debrief = d.id))"
    };
}

/// The debrief not yet sent that a handover is more of.
const OPEN_FOR_WORK: &str = concat!(
    "select d.id from debriefs d join handovers h on h.id = d.handover
      where h.branch = ?2 and d.state != 'sent' and d.made_at >= ?3
        and (case when ?4 != '' and h.repo != '' then h.repo = ?4 else d.root = ?1 end)
        and ",
    shares_a_file!(),
    " order by d.made_at desc, d.id desc limit 1"
);

/// The debrief of a piece of work, brought up to the latest handover: the
/// one not yet sent for the same repository and branch, begun within the
/// working day, whichever session did the work, which one commit is more of
/// only when they share a file (`Work::shares`), or a new one, after
/// `follows` when it's what's new since the person read that. Its id, and
/// whether it's new. Bringing it up to date sets it waiting again, with its
/// tries forgotten.
pub async fn debrief_for_work(
    conn: &mut Conn,
    handover: i64,
    work: &Work<'_>,
    follows: Option<i64>,
) -> Result<(i64, bool)> {
    // Finding the open debrief and making one are one step, so two handovers
    // of the same work at once can't each make their own.
    let mut tx = conn.begin_with("begin immediate").await?;
    let found = debrief_for_work_in(&mut tx, handover, work, follows).await?;
    tx.commit().await?;
    Ok(found)
}

async fn debrief_for_work_in(
    conn: &mut Conn,
    handover: i64,
    work: &Work<'_>,
    follows: Option<i64>,
) -> Result<(i64, bool)> {
    let at = now();
    let (root, session) = (work.root, work.session);
    let open: Option<i64> = sqlx::query_scalar(OPEN_FOR_WORK)
        .bind(root)
        .bind(work.branch)
        .bind(work.since)
        .bind(work.repo)
        .bind(work.shares)
        .fetch_optional(&mut *conn)
        .await?;
    if let Some(id) = open {
        sqlx::query("update handovers set debrief = ? where id = ?")
            .bind(id)
            .bind(handover)
            .execute(&mut *conn)
            .await?;
        // It only moves on: an earlier handover of the same work is covered by
        // it already, and going back would bring back what was written of it.
        let at_now: Option<i64> = sqlx::query_scalar("select handover from debriefs where id = ?")
            .bind(id)
            .fetch_one(&mut *conn)
            .await?;
        if at_now.is_some_and(|h| h > handover) {
            return Ok((id, false));
        }
        sqlx::query(
            "update debriefs set handover = ?, updated_at = ?,
               session = case when session = '' then ? else session end,
               state = case when state in ('ready', 'failed') then 'waiting' else state end,
               tries = 0, last_error = null
             where id = ?",
        )
        .bind(handover)
        .bind(at)
        .bind(session)
        .bind(id)
        .execute(&mut *conn)
        .await?;
        return Ok((id, false));
    }
    let id = sqlx::query_scalar(
        "insert into debriefs (handover, root, session, made_at, updated_at, follows)
         values (?, ?, ?, ?, ?, ?) returning id",
    )
    .bind(handover)
    .bind(root)
    .bind(session)
    .bind(at)
    .bind(at)
    .bind(follows)
    .fetch_one(&mut *conn)
    .await?;
    sqlx::query("update handovers set debrief = ? where id = ?")
        .bind(id)
        .bind(handover)
        .execute(&mut *conn)
        .await?;
    Ok((id, true))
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

/// A debrief asked for again after it failed: waiting, its tries forgotten.
pub async fn debrief_again(conn: &mut Conn, debrief: i64) -> Result<bool> {
    let done = sqlx::query(
        "update debriefs set state = 'waiting', tries = 0, last_error = null, updated_at = ?
          where id = ? and state != 'sent'",
    )
    .bind(now())
    .bind(debrief)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() > 0)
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

const EVIDENCE_ROW: &str = "select id, kind, part, candidate, session, root, handover, path,
     decision, text, at from evidence";

/// Evidence of a kind the learn job hasn't had, the earliest first: for a
/// session's messages, or a handover's edits.
pub async fn unlearned(
    conn: &mut Conn,
    kind: &str,
    session: Option<&str>,
    handover: Option<i64>,
) -> Result<Vec<Evidence>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{EVIDENCE_ROW} where kind = ?1 and learned_at is null and candidate is null and part is null
           and (?2 is null or session = ?2) and (?3 is null or handover = ?3)
         order by at, id"
    )))
    .bind(kind)
    .bind(session)
    .bind(handover)
    .fetch_all(&mut *conn)
    .await?)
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

/// Evidence brought up to date, as an edit is when the person commits
/// again: the learn job has it afresh.
pub async fn unlearn(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query(
        "update evidence set learned_at = null where id = ? and candidate is null and part is null",
    )
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Evidence by its ids, in that order where it's there.
pub async fn evidence(conn: &mut Conn, ids: &[i64]) -> Result<Vec<Evidence>> {
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let e: Option<Evidence> =
            sqlx::query_as(sqlx::AssertSqlSafe(format!("{EVIDENCE_ROW} where id = ?")))
                .bind(id)
                .fetch_optional(&mut *conn)
                .await?;
        out.extend(e);
    }
    Ok(out)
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

/// What a session was given under a key's name, after `key` and `#`: the
/// parts of a skill it was given in part.
pub async fn given_under(conn: &mut Conn, session: &str, key: &str) -> Result<Vec<String>> {
    let prefix = format!("{key}#");
    let all: Vec<String> = sqlx::query_scalar(
        "select skill from skills_given where session = ? and substr(skill, 1, ?) = ?",
    )
    .bind(session)
    .bind(i64::try_from(prefix.chars().count()).unwrap_or(i64::MAX))
    .bind(&prefix)
    .fetch_all(&mut *conn)
    .await?;
    Ok(all
        .into_iter()
        .filter_map(|k| k.strip_prefix(&prefix).map(str::to_string))
        .collect())
}

/// Forgets what a session was given, but for what's said once a session
/// whatever happens (keys starting `held:`): its conversation was
/// compacted, so what it had is summarised away.
pub async fn forget_given(conn: &mut Conn, session: &str) -> Result<u64> {
    let done = sqlx::query(
        "delete from skills_given where session = ? and substr(skill, 1, 5) != 'held:'",
    )
    .bind(session)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected())
}

/// Forgets what sessions were given before a time: they've ended.
pub async fn sweep_given(conn: &mut Conn, before: i64) -> Result<u64> {
    let done = sqlx::query("delete from skills_given where at < ?")
        .bind(before)
        .execute(&mut *conn)
        .await?;
    Ok(done.rows_affected())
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

/// A change to keep.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewEdit<'a> {
    pub skill: Option<i64>,
    pub candidate: Option<i64>,
    pub root: &'a str,
    pub name: &'a str,
    pub relation: &'a str,
    pub heading: &'a str,
    pub old_heading: Option<&'a str>,
    pub old_body: Option<&'a str>,
    pub before: &'a str,
    pub after: &'a str,
}

const EDIT: &str =
    "select id, skill, candidate, root, name, relation, heading, old_heading, old_body,
     before, after, at, undone_at from skill_edits";

/// Keeps a change kelve made to a skill's file: its id.
pub async fn add_edit(conn: &mut Conn, e: &NewEdit<'_>) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into skill_edits (skill, candidate, root, name, relation, heading, old_heading,
                                  old_body, before, after, at)
         values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) returning id",
    )
    .bind(e.skill)
    .bind(e.candidate)
    .bind(e.root)
    .bind(e.name)
    .bind(e.relation)
    .bind(e.heading)
    .bind(e.old_heading)
    .bind(e.old_body)
    .bind(e.before)
    .bind(e.after)
    .bind(now())
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn edit(conn: &mut Conn, id: i64) -> Result<Option<SkillEdit>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{EDIT} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// The change a candidate made, when it made one and it isn't undone.
pub async fn edit_of(conn: &mut Conn, candidate: i64) -> Result<Option<SkillEdit>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{EDIT} where candidate = ? and undone_at is null order by id desc limit 1"
    )))
    .bind(candidate)
    .fetch_optional(&mut *conn)
    .await?)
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

/// Proposed candidates caught in a repository not yet shown in any
/// debrief: they go under For your skills in the next one there.
pub async fn unshown_in(conn: &mut Conn, root: &str) -> Result<Vec<i64>> {
    Ok(sqlx::query_scalar(
        "select distinct c.id from candidates c join evidence e on e.candidate = c.id
          where c.state = 'proposed' and c.debrief is null and e.root = ?
          order by c.id",
    )
    .bind(root)
    .fetch_all(&mut *conn)
    .await?)
}

/// The part a candidate goes after, by its heading as written.
pub async fn set_after(conn: &mut Conn, candidate: i64, after: Option<&str>) -> Result<()> {
    sqlx::query("update candidates set after_part = ? where id = ?")
        .bind(after)
        .bind(candidate)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The part a candidate goes after, when it says.
pub async fn after_of(conn: &mut Conn, candidate: i64) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("select after_part from candidates where id = ?")
            .bind(candidate)
            .fetch_optional(&mut *conn)
            .await?
            .flatten(),
    )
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

/// The debrief not yet sent of the work on a repository's branch, begun
/// within the working day, that a handover is more of, when there is one.
pub async fn open_debrief(conn: &mut Conn, work: &Work<'_>) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar(OPEN_FOR_WORK)
        .bind(work.root)
        .bind(work.branch)
        .bind(work.since)
        .bind(work.repo)
        .bind(work.shares)
        .fetch_optional(&mut *conn)
        .await?)
}

/// The debrief the person sent last of the work on a repository's branch
/// that a handover is more of, sent within the working day: what's new
/// since goes after it.
pub async fn sent_debrief(conn: &mut Conn, work: &Work<'_>) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar(concat!(
        "select d.id from debriefs d join handovers h on h.id = d.handover
          where h.branch = ?2 and d.state = 'sent' and d.sent_at >= ?3
            and (case when ?4 != '' and h.repo != '' then h.repo = ?4 else d.root = ?1 end)
            and ",
        shares_a_file!(),
        " order by d.sent_at desc, d.id desc limit 1"
    ))
    .bind(work.root)
    .bind(work.branch)
    .bind(work.since)
    .bind(work.repo)
    .bind(work.shares)
    .fetch_optional(&mut *conn)
    .await?)
}

/// What the agent said as it handed over the work debriefs are of, but
/// the handover `except`: a choice it names again isn't a new one.
pub async fn said_before(conn: &mut Conn, debriefs: &[i64], except: i64) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for d in debriefs {
        let said: Vec<String> = sqlx::query_scalar(
            "select said from handovers where debrief = ? and id != ? and said != ''",
        )
        .bind(d)
        .bind(except)
        .fetch_all(&mut *conn)
        .await?;
        out.extend(said);
    }
    Ok(out)
}

/// A handover is part of a debrief's work, which covers it, without the
/// debrief being written again: what's new in it had nothing to teach.
pub async fn part_of(conn: &mut Conn, handover: i64, debrief: i64) -> Result<()> {
    sqlx::query("update handovers set debrief = ? where id = ?")
        .bind(debrief)
        .bind(handover)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Shows a candidate in a debrief, under For your skills.
pub async fn show_in(conn: &mut Conn, candidate: i64, debrief: i64) -> Result<()> {
    sqlx::query("update candidates set debrief = ? where id = ?")
        .bind(debrief)
        .bind(candidate)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use crate::handovers::{self, NewHandover};
    use crate::memory;

    fn work<'a>(branch: &'a str, session: &'a str) -> Work<'a> {
        Work {
            root: "/w",
            branch,
            session,
            ..Default::default()
        }
    }

    async fn handover(conn: &mut Conn, branch: &str) -> i64 {
        handovers::add(
            conn,
            &NewHandover {
                root: "/w",
                branch,
                change: "since main",
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("handed over")
    }

    #[tokio::test]
    async fn a_debrief_never_goes_back_to_an_earlier_handover() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let first = handover(&mut conn, "fix").await;
        let later = handover(&mut conn, "fix").await;
        let (id, _) = debrief_for_work(&mut conn, first, &work("fix", ""), None)
            .await
            .expect("made");
        debrief_for_work(&mut conn, later, &work("fix", ""), None)
            .await
            .expect("moved on");
        crate::debriefs::written(&mut conn, id, "Now", "small", "the latest")
            .await
            .expect("written");
        // Asking for a debrief of the earlier one finds the same, as it stands.
        let (same, new) = debrief_for_work(&mut conn, first, &work("fix", ""), None)
            .await
            .expect("found");
        assert_eq!((same, new), (id, false));
        let d = crate::debriefs::get(&mut conn, id)
            .await
            .expect("read")
            .expect("there");
        assert_eq!(d.handover, Some(later));
        assert_eq!(
            (d.state.as_str(), d.markdown.as_deref()),
            ("ready", Some("the latest"))
        );
        assert_eq!(
            crate::home::debrief_of(&mut conn, first)
                .await
                .expect("read"),
            Some(id)
        );
    }

    #[tokio::test]
    async fn more_on_the_same_work_brings_its_debrief_up_to_date() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let first = handover(&mut conn, "fix").await;
        let (id, new) = debrief_for_work(&mut conn, first, &work("fix", ""), None)
            .await
            .expect("a debrief");
        assert!(new);
        let again = handover(&mut conn, "fix").await;
        let (same, new) = debrief_for_work(&mut conn, again, &work("fix", "s1"), None)
            .await
            .expect("the same");
        assert_eq!((same, new), (id, false));
        let other = handover(&mut conn, "other").await;
        let (another, _) = debrief_for_work(&mut conn, other, &work("other", "s1"), None)
            .await
            .expect("another");
        assert_ne!(another, id);
        // Once sent, the next piece of work gets its own.
        crate::debriefs::written(&mut conn, id, "Fix", "small", "x")
            .await
            .expect("written");
        assert!(crate::debriefs::sent(&mut conn, id).await.expect("sent"));
        let more = handover(&mut conn, "fix").await;
        let (next, new) = debrief_for_work(&mut conn, more, &work("fix", "s1"), None)
            .await
            .expect("next");
        assert!(new && next != id);
    }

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

    #[tokio::test]
    async fn parts_given_are_read_back_and_a_compaction_forgets_all_but_the_line_said_once() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        for key in ["|rust#no unwrap", "|rust#short names", "|rusty#x", "held:4"] {
            give(&mut conn, "s", key).await.expect("given");
        }
        give(&mut conn, "t", "|rust#other").await.expect("given");
        let mut parts = given_under(&mut conn, "s", "|rust").await.expect("read");
        parts.sort();
        assert_eq!(parts, vec!["no unwrap", "short names"]);
        assert_eq!(forget_given(&mut conn, "s").await.expect("forgot"), 3);
        assert!(
            given_under(&mut conn, "s", "|rust")
                .await
                .expect("read")
                .is_empty()
        );
        assert!(given(&mut conn, "s", "held:4").await.expect("asked"));
        assert_eq!(
            given_under(&mut conn, "t", "|rust").await.expect("read"),
            vec!["other"]
        );
    }
}
