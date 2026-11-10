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

/// Keeps a commit from git history as a past task, unless one is kept of
/// the same work already, handed over or not: its request short with
/// secrets stripped, from its parent to it, at when it was made. Its id,
/// when it's new.
pub async fn add_commit_task(
    conn: &mut Conn,
    root: &str,
    parent: &str,
    commit: &str,
    request: &str,
    at: i64,
) -> Result<Option<i64>> {
    let request = kelve_core::text::clip(kelve_core::redact::redact(request).trim(), REQUEST);
    Ok(sqlx::query_scalar(
        "insert into past_tasks (request, root, start, kept, at)
         select ?1, ?2, ?3, ?4, ?5
          where not exists (select 1 from past_tasks where root = ?2 and kept = ?4)
         returning id",
    )
    .bind(request)
    .bind(root)
    .bind(parent)
    .bind(commit)
    .bind(at)
    .fetch_optional(&mut *conn)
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

/// The agent took a check: it's running.
pub async fn running(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query("update checks set state = 'running' where id = ? and state = 'waiting'")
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
    async fn a_commit_is_kept_as_a_past_task_once() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let one = add_commit_task(&mut conn, "/w", "a1", "b2", "Retry downloads", 5)
            .await
            .expect("kept");
        assert!(one.is_some());
        let again = add_commit_task(&mut conn, "/w", "a1", "b2", "Retry downloads", 5)
            .await
            .expect("read");
        assert_eq!(again, None, "once");
        let listed = tasks(&mut conn, 10).await.expect("read");
        assert_eq!(listed.len(), 1);
        assert_eq!(
            (
                listed[0].start.as_str(),
                listed[0].kept.as_deref(),
                listed[0].at
            ),
            ("a1", Some("b2"), 5)
        );
        assert_eq!(listed[0].handover, None);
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

        let one = crate::checking::ask_run(&mut conn, part, t, 1, "pair", None)
            .await
            .expect("asked");
        let two = crate::checking::ask_run(&mut conn, part, t, 1, "pair", None)
            .await
            .expect("asked");
        running(&mut conn, one).await.expect("taken");
        check_failed(&mut conn, one, "The runs didn't finish.")
            .await
            .expect("failed");
        assert_eq!(stop(&mut conn, part).await.expect("stopped"), 1);
        let state = |id| {
            let pool = pool.clone();
            async move {
                let mut conn = pool.acquire().await.expect("a connection");
                crate::checking::ran(&mut conn, id)
                    .await
                    .expect("read")
                    .expect("there")
                    .state
            }
        };
        drop(conn);
        assert_eq!(state(one).await, "failed");
        assert_eq!(state(two).await, "stopped", "a stopped check stays stopped");
    }
}
