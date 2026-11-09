//! What the skills page needs of the store beside `skills` and `checks`
//! (docs/skills.md): the projects whose skills kelve reads, checks started
//! together, how close each run came to what the person kept, and how far
//! the agent says a check has got.

use crate::checks::PastTask;
use crate::{Conn, Result, now};

/// Every project kelve knows of: those opened in it, those past work was
/// done in, and those whose skills it keeps. Absolute, each once.
pub async fn known_roots(conn: &mut Conn) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "select root from opened where root != ''
         union select root from past_tasks where root != ''
         union select root from skills where root != ''
         order by 1",
    )
    .fetch_all(&mut *conn)
    .await?)
}

/// The past tasks a check redoes, whose kept work is known, the newest
/// first: those in `root` first, when it's given.
pub async fn tasks_for(conn: &mut Conn, root: Option<&str>, most: i64) -> Result<Vec<PastTask>> {
    Ok(sqlx::query_as(
        "select id, request, root, start, kept, handover, debrief, at from past_tasks
          where kept is not null
          order by root = ? desc, at desc, id desc limit ?",
    )
    .bind(root.unwrap_or(""))
    .bind(most)
    .fetch_all(&mut *conn)
    .await?)
}

/// How many past tasks there are to redo.
pub async fn tasks_known(conn: &mut Conn) -> Result<i64> {
    Ok(
        sqlx::query_scalar("select count(*) from past_tasks where kept is not null")
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// The person started a check of a part on a past task, with others in
/// `batch`: its id.
pub async fn ask_in(conn: &mut Conn, part: i64, task: i64, batch: i64) -> Result<i64> {
    ask_kind(conn, part, task, batch, "pair").await
}

/// A check of a kind: `pair`, or `first`, one run with the part on the
/// work it was taught from.
pub async fn ask_kind(
    conn: &mut Conn,
    part: i64,
    task: i64,
    batch: i64,
    kind: &str,
) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into checks (part, task, batch, kind, asked_at) values (?, ?, ?, ?, ?) returning id",
    )
    .bind(part)
    .bind(task)
    .bind(batch)
    .bind(kind)
    .bind(now())
    .fetch_one(&mut *conn)
    .await?)
}

/// The batch a part's latest check started in, if any.
pub async fn latest_batch(conn: &mut Conn, part: i64) -> Result<Option<i64>> {
    Ok(
        sqlx::query_scalar("select max(batch) from checks where part = ?")
            .bind(part)
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// The past tasks a part has been checked on, ever: not to redo for it.
pub async fn tasks_tried(conn: &mut Conn, part: i64) -> Result<Vec<i64>> {
    Ok(
        sqlx::query_scalar(
            "select distinct task from checks where part = ? and state != 'stopped'",
        )
        .bind(part)
        .fetch_all(&mut *conn)
        .await?,
    )
}

/// How close each run of a check came to what the person kept.
pub async fn check_close(conn: &mut Conn, id: i64, with: f64, without: f64) -> Result<()> {
    sqlx::query("update checks set with_close = ?, without_close = ? where id = ?")
        .bind(with.clamp(0.0, 1.0))
        .bind(without.clamp(0.0, 1.0))
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The verdicts of a part's latest check, once every task in it is done:
/// none while any is still waiting or running.
pub async fn latest_verdicts(conn: &mut Conn, part: i64) -> Result<Option<Vec<String>>> {
    let rows: Vec<(String, Option<String>)> = sqlx::query_as(
        "select state, verdict from checks
          where part = ?1 and batch = (select max(batch) from checks where part = ?1)
            and state != 'stopped'
          order by id",
    )
    .bind(part)
    .fetch_all(&mut *conn)
    .await?;
    if rows
        .iter()
        .any(|(state, _)| state == "waiting" || state == "running")
    {
        return Ok(None);
    }
    Ok(Some(rows.into_iter().filter_map(|(_, v)| v).collect()))
}

/// How far a part's latest check has got: its tasks done, of how many.
pub async fn progress(conn: &mut Conn, part: i64) -> Result<(i64, i64)> {
    Ok(sqlx::query_as(
        "select coalesce(sum(state not in ('waiting', 'running')), 0), count(*) from checks
          where part = ?1 and batch = (select max(batch) from checks where part = ?1)
            and state != 'stopped'",
    )
    .bind(part)
    .fetch_one(&mut *conn)
    .await?)
}

/// What the latest check of a part found when it failed: each task's notes
/// and the clearer wording the agent gave, the earliest first.
pub async fn failures(conn: &mut Conn, part: i64) -> Result<Vec<(String, Option<String>)>> {
    Ok(sqlx::query_as(
        "select coalesce(notes, ''), wording from checks
          where part = ?1 and verdict = 'failed'
            and batch = (select max(batch) from checks where part = ?1)
          order by id",
    )
    .bind(part)
    .fetch_all(&mut *conn)
    .await?)
}

/// The parts of a skill an agent is checking right now: those with a check
/// not done whose job (`compare:check:<id>`, in `server::skill_checks`) an
/// agent has handed in, or holds and says it's running, or took a moment
/// ago. A check asked for and not taken, or taken and set aside, is only
/// waiting.
pub async fn being_done(conn: &mut Conn, skill: i64) -> Result<Vec<i64>> {
    Ok(sqlx::query_scalar(
        "select distinct c.part from checks c
           join parts p on p.id = c.part
           join asks a on a.key = 'compare:check:' || c.id
          where p.skill = ?1 and c.state in ('waiting', 'running')
            and (a.state = 'answered'
                 or (a.state = 'taken' and (a.runs_started > 0 or a.taken_at >= ?2)))",
    )
    .bind(skill)
    .bind(now() - crate::asks::START_MS)
    .fetch_all(&mut *conn)
    .await?)
}

/// A check in a skill's running batch, with its agent's job as it stands.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct CheckJobRow {
    pub part: i64,
    /// `pair` or `first`.
    pub kind: String,
    /// The check's state: `waiting`, `running`, `done` or `failed`.
    pub state: String,
    /// Its job's state, when there's a job: `waiting`, `taken`, `answered`
    /// or `dropped`.
    pub job: Option<String>,
    pub runs_started: i64,
    pub runs_done: i64,
    pub taken_at: Option<i64>,
    pub heard_at: Option<i64>,
}

/// Every check in a skill's latest batch still running, with its job:
/// none when no check of the skill is running.
pub async fn jobs_for(conn: &mut Conn, skill: i64) -> Result<Vec<CheckJobRow>> {
    Ok(sqlx::query_as(
        "with b as (
           select max(c.batch) as batch from checks c join parts p on p.id = c.part
            where p.skill = ?1 and c.state in ('waiting', 'running')
         )
         select c.part, c.kind, c.state, a.state as job,
                coalesce(a.runs_started, 0) as runs_started, coalesce(a.runs_done, 0) as runs_done,
                a.taken_at, a.heard_at
           from checks c join parts p on p.id = c.part join b on c.batch = b.batch
           left join asks a on a.key = 'compare:check:' || c.id
          where p.skill = ?1 and c.state != 'stopped'
          order by c.id",
    )
    .bind(skill)
    .fetch_all(&mut *conn)
    .await?)
}

/// The checks of a skill's parts still waiting or running, by id.
pub async fn open_checks(conn: &mut Conn, skill: i64) -> Result<Vec<(i64, i64)>> {
    Ok(sqlx::query_as(
        "select c.id, c.part from checks c join parts p on p.id = c.part
          where p.skill = ? and c.state in ('waiting', 'running') order by c.id",
    )
    .bind(skill)
    .fetch_all(&mut *conn)
    .await?)
}

/// The person no longer keeps a part that made no difference: Undo.
pub async fn unkeep(conn: &mut Conn, part: i64) -> Result<()> {
    sqlx::query("update parts set kept = 0 where id = ?")
        .bind(part)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use crate::checks::{self, NewTask};
    use crate::memory;
    use crate::skills::{self, NewSkill, SeenPart};

    #[tokio::test]
    async fn a_check_runs_until_every_task_in_it_is_done() {
        let pool = memory().await.expect("store");
        let mut conn = pool.acquire().await.expect("conn");
        let skill = skills::add(
            &mut conn,
            &NewSkill {
                name: "rust",
                kind: "like",
                work: "rust",
                ..Default::default()
            },
        )
        .await
        .expect("skill");
        let ids = skills::seen(
            &mut conn,
            skill,
            &[SeenPart {
                key: "one",
                heading: "One",
                section: "like",
                body_hash: "h",
            }],
        )
        .await
        .expect("parts");
        let task = |root| NewTask {
            request: "Add a flag",
            root,
            start: "abc",
            kept: Some("def"),
            ..Default::default()
        };
        let a = checks::add_task(&mut conn, &task("/elsewhere"))
            .await
            .expect("task");
        let b = checks::add_task(&mut conn, &task("/here"))
            .await
            .expect("task");
        let tasks = tasks_for(&mut conn, Some("/here"), 2).await.expect("tasks");
        assert_eq!(tasks.iter().map(|t| t.id).collect::<Vec<_>>(), [b, a]);
        assert_eq!(tasks_known(&mut conn).await.expect("count"), 2);

        let one = ask_in(&mut conn, ids[0], a, 7).await.expect("check");
        let two = ask_in(&mut conn, ids[0], b, 7).await.expect("check");
        let states = |rows: Vec<CheckJobRow>| rows.into_iter().map(|r| r.state).collect::<Vec<_>>();
        assert_eq!(
            states(jobs_for(&mut conn, skill).await.expect("running")),
            ["waiting", "waiting"]
        );
        assert_eq!(latest_verdicts(&mut conn, ids[0]).await.expect("v"), None);
        checks::check_done(&mut conn, one, "works", "Why.", None)
            .await
            .expect("done");
        assert_eq!(
            states(jobs_for(&mut conn, skill).await.expect("running")),
            ["done", "waiting"]
        );
        checks::check_done(
            &mut conn,
            two,
            "failed",
            "Not followed.",
            Some("### Better"),
        )
        .await
        .expect("done");
        assert!(
            jobs_for(&mut conn, skill)
                .await
                .expect("running")
                .is_empty()
        );
        assert_eq!(
            latest_verdicts(&mut conn, ids[0]).await.expect("v"),
            Some(vec!["works".to_string(), "failed".to_string()])
        );
        assert_eq!(
            failures(&mut conn, ids[0]).await.expect("failures"),
            vec![("Not followed.".to_string(), Some("### Better".to_string()))]
        );
    }
}
