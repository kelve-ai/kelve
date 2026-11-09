//! The person's past work, and what's redone on it (docs/skills.md): skill
//! checks, each part redone with and without it on a past task.

use crate::{Conn, Result, now};

/// A past task: what the person asked, where it started, and what they kept.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PastTask {
    pub id: i64,
    pub request: String,
    pub root: String,
    pub start: String,
    pub kept: Option<String>,
    pub handover: Option<i64>,
    pub debrief: Option<i64>,
    pub at: i64,
}

/// A past task to keep.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewTask<'a> {
    pub request: &'a str,
    pub root: &'a str,
    pub start: &'a str,
    pub kept: Option<&'a str>,
    pub handover: Option<i64>,
    pub debrief: Option<i64>,
}

/// The longest request kept, in characters.
pub const REQUEST: usize = 4_000;

const TASK: &str = "select id, request, root, start, kept, handover, debrief, at from past_tasks";

/// Keeps a past task, its request short with secrets stripped: its id.
pub async fn add_task(conn: &mut Conn, t: &NewTask<'_>) -> Result<i64> {
    let request = kelve_core::text::clip(kelve_core::redact::redact(t.request).trim(), REQUEST);
    Ok(sqlx::query_scalar(
        "insert into past_tasks (request, root, start, kept, handover, debrief, at)
         values (?, ?, ?, ?, ?, ?, ?) returning id",
    )
    .bind(request)
    .bind(t.root)
    .bind(t.start)
    .bind(t.kept)
    .bind(t.handover)
    .bind(t.debrief)
    .bind(now())
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn task(conn: &mut Conn, id: i64) -> Result<Option<PastTask>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{TASK} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// The latest past tasks whose kept work is known, the newest first: what
/// checks and Fits you redo.
pub async fn tasks(conn: &mut Conn, most: i64) -> Result<Vec<PastTask>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{TASK} where kept is not null order by at desc, id desc limit ?"
    )))
    .bind(most)
    .fetch_all(&mut *conn)
    .await?)
}

/// The past task a debrief was the debrief of, when kelve kept one with
/// what the person kept.
pub async fn task_of_debrief(conn: &mut Conn, debrief: i64) -> Result<Option<PastTask>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{TASK} where debrief = ? and kept is not null order by id desc limit 1"
    )))
    .bind(debrief)
    .fetch_optional(&mut *conn)
    .await?)
}

/// What the person kept of a past task: a commit, or a tree.
pub async fn kept(conn: &mut Conn, id: i64, kept: &str) -> Result<()> {
    sqlx::query("update past_tasks set kept = ? where id = ?")
        .bind(kept)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// A part checked on a past task.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Check {
    pub id: i64,
    pub part: i64,
    pub task: i64,
    /// `waiting`, `running`, `done`, `failed` or `stopped`.
    pub state: String,
    /// Once done: `works`, `no_difference` or `failed`.
    pub verdict: Option<String>,
    pub notes: Option<String>,
    pub wording: Option<String>,
    /// `pair`: one run each way on a past task; `first`: one run with the
    /// part on the work it was taught from.
    pub kind: String,
    pub asked_at: i64,
    pub done_at: Option<i64>,
}

const CHECK: &str =
    "select id, part, task, state, verdict, notes, wording, kind, asked_at, done_at from checks";

/// The person started a check of a part on a past task: its id.
pub async fn ask_check(conn: &mut Conn, part: i64, task: i64) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into checks (part, task, asked_at) values (?, ?, ?) returning id",
    )
    .bind(part)
    .bind(task)
    .bind(now())
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn check(conn: &mut Conn, id: i64) -> Result<Option<Check>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{CHECK} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// A part's checks, the earliest first.
pub async fn checks_of(conn: &mut Conn, part: i64) -> Result<Vec<Check>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{CHECK} where part = ? order by asked_at, id"
    )))
    .bind(part)
    .fetch_all(&mut *conn)
    .await?)
}

/// The agent took a check: it's running.
pub async fn running(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query("update checks set state = 'running' where id = ? and state = 'waiting'")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// What a check found: its verdict, notes, and a clearer wording when the
/// part failed.
pub async fn check_done(
    conn: &mut Conn,
    id: i64,
    verdict: &str,
    notes: &str,
    wording: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "update checks set state = 'done', verdict = ?, notes = ?, wording = ?, done_at = ?
         where id = ? and state in ('waiting', 'running', 'judging')",
    )
    .bind(verdict)
    .bind(notes)
    .bind(wording)
    .bind(now())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A check that couldn't be done.
pub async fn check_failed(conn: &mut Conn, id: i64, notes: &str) -> Result<()> {
    sqlx::query(
        "update checks set state = 'failed', notes = ?, done_at = ? where id = ? and state in ('waiting', 'running', 'judging')",
    )
    .bind(notes)
    .bind(now())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The person stopped a part's checks: those not done. How many.
pub async fn stop(conn: &mut Conn, part: i64) -> Result<u64> {
    let done = sqlx::query(
        "update checks set state = 'stopped', done_at = ? where part = ? and state in ('waiting', 'running', 'judging')",
    )
    .bind(now())
    .bind(part)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use crate::memory;
    use crate::skills::{self, NewSkill, SeenPart};

    async fn a_part(conn: &mut Conn) -> i64 {
        let skill = skills::add(
            conn,
            &NewSkill {
                name: "rust",
                kind: "like",
                work: "rust",
                ..NewSkill::default()
            },
        )
        .await
        .expect("kept");
        skills::seen(
            conn,
            skill,
            &[SeenPart {
                key: "exit 1",
                heading: "Exit 1",
                section: "like",
                body_hash: "a",
            }],
        )
        .await
        .expect("seen")[0]
    }

    #[tokio::test]
    async fn a_part_is_checked_on_past_tasks_and_can_be_stopped() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let part = a_part(&mut conn).await;
        let t = add_task(
            &mut conn,
            &NewTask {
                request: "Add a --quiet flag. My key is ghp_abcdefghijklmnopqrstuvwxyz0123456789",
                root: "/w",
                start: "3f2a9c1",
                ..NewTask::default()
            },
        )
        .await
        .expect("kept");
        assert!(
            tasks(&mut conn, 10).await.expect("read").is_empty(),
            "not till what was kept is known"
        );
        kept(&mut conn, t, "9b8c7d6").await.expect("kept");
        let listed = tasks(&mut conn, 10).await.expect("read");
        assert_eq!(listed.len(), 1);
        assert!(
            !listed[0].request.contains("ghp_abc"),
            "{}",
            listed[0].request
        );

        let one = ask_check(&mut conn, part, t).await.expect("asked");
        let two = ask_check(&mut conn, part, t).await.expect("asked");
        running(&mut conn, one).await.expect("taken");
        check_done(
            &mut conn,
            one,
            "works",
            "It exited 1 only with the part.",
            None,
        )
        .await
        .expect("done");
        assert_eq!(stop(&mut conn, part).await.expect("stopped"), 1);
        let all = checks_of(&mut conn, part).await.expect("read");
        assert_eq!(all[0].verdict.as_deref(), Some("works"));
        assert_eq!(all[1].state, "stopped");
        check_done(&mut conn, two, "works", "", None)
            .await
            .expect("asked");
        assert_eq!(
            check(&mut conn, two)
                .await
                .expect("read")
                .expect("there")
                .state,
            "stopped",
            "a stopped check stays stopped"
        );
        let three = ask_check(&mut conn, part, t).await.expect("asked");
        check_failed(&mut conn, three, "The worktree couldn't be made.")
            .await
            .expect("failed");
        assert_eq!(
            check(&mut conn, three)
                .await
                .expect("read")
                .expect("there")
                .state,
            "failed"
        );
    }
}
