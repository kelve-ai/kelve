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
        .any(|(state, _)| matches!(state.as_str(), "waiting" | "running" | "judging"))
    {
        return Ok(None);
    }
    Ok(Some(rows.into_iter().filter_map(|(_, v)| v).collect()))
}

/// How far a part's latest check has got: its tasks done, of how many.
pub async fn progress(conn: &mut Conn, part: i64) -> Result<(i64, i64)> {
    Ok(sqlx::query_as(
        "select coalesce(sum(state not in ('waiting', 'running', 'judging')), 0), count(*) from checks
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
          where p.skill = ?1 and c.state in ('waiting', 'running', 'judging')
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
            where p.skill = ?1 and c.state in ('waiting', 'running', 'judging')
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
          where p.skill = ? and c.state in ('waiting', 'running', 'judging') order by c.id",
    )
    .bind(skill)
    .fetch_all(&mut *conn)
    .await?)
}

/// A check in a part's batch, with what its runs showed
/// (research/checks-design-round-two.md).
#[derive(Debug, Clone, Default, PartialEq, sqlx::FromRow)]
pub struct Ran {
    pub id: i64,
    pub part: i64,
    pub task: i64,
    pub batch: i64,
    /// `screen` or `pair`, or `first` from before.
    pub kind: String,
    /// `waiting`, `running`, `judging`, `done`, `failed` or `stopped`.
    pub state: String,
    /// What it showed, once done.
    pub verdict: Option<String>,
    pub already: Option<bool>,
    pub agent: Option<String>,
    pub with_run: Option<String>,
    pub without_run: Option<String>,
    pub with_followed: Option<bool>,
    pub without_followed: Option<bool>,
    pub with_broke: Option<bool>,
    pub without_broke: Option<bool>,
    pub with_tokens: Option<i64>,
    pub without_tokens: Option<i64>,
    pub with_loaded: Option<bool>,
    pub without_loaded: Option<bool>,
    pub with_diff: Option<String>,
    pub without_diff: Option<String>,
    pub judge_first: Option<String>,
    pub judge_second: Option<String>,
}

const RAN: &str = "select id, part, task, batch, kind, state, verdict, already, agent, with_run,
     without_run, with_followed, without_followed, with_broke, without_broke, with_tokens,
     without_tokens, with_loaded, without_loaded, with_diff, without_diff, judge_first,
     judge_second from checks";

/// Asks for a check in a part's batch: a `screen` or a `pair`, with whether
/// the code at the task's start already does what the part says. Its id.
pub async fn ask_run(
    conn: &mut Conn,
    part: i64,
    task: i64,
    batch: i64,
    kind: &str,
    already: Option<bool>,
) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into checks (part, task, batch, kind, already, asked_at)
         values (?, ?, ?, ?, ?, ?) returning id",
    )
    .bind(part)
    .bind(task)
    .bind(batch)
    .bind(kind)
    .bind(already)
    .bind(now())
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn ran(conn: &mut Conn, id: i64) -> Result<Option<Ran>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{RAN} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// The checks in a part's batch, the earliest first, those stopped left out.
pub async fn batch(conn: &mut Conn, part: i64, batch: i64) -> Result<Vec<Ran>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{RAN} where part = ? and batch = ? and state != 'stopped' order by id"
    )))
    .bind(part)
    .bind(batch)
    .fetch_all(&mut *conn)
    .await?)
}

/// Names a check's runs, once: the run with the part, when there is one,
/// and the run without it. Asking again keeps the first names.
pub async fn name_runs(conn: &mut Conn, id: i64, with: Option<&str>, without: &str) -> Result<()> {
    sqlx::query(
        "update checks set with_run = ?, without_run = ?
          where id = ? and with_run is null and without_run is null",
    )
    .bind(with)
    .bind(without)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A check's runs were prepared, for an agent: it's running.
pub async fn prepared(conn: &mut Conn, id: i64, agent: &str) -> Result<()> {
    sqlx::query(
        "update checks set agent = ?,
                state = case when state = 'waiting' then 'running' else state end
          where id = ?",
    )
    .bind(agent)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// What one run of a check showed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunRead {
    pub followed: Option<bool>,
    pub broke: bool,
    pub tokens: Option<i64>,
    pub loaded: Option<bool>,
    pub diff: String,
}

/// Keeps what a check's run showed: `with` for the run with the part.
pub async fn run_read(conn: &mut Conn, id: i64, with: bool, r: &RunRead) -> Result<()> {
    let sql = if with {
        "update checks set with_followed = ?, with_broke = ?, with_tokens = ?, with_loaded = ?,
                with_diff = ? where id = ?"
    } else {
        "update checks set without_followed = ?, without_broke = ?, without_tokens = ?,
                without_loaded = ?, without_diff = ? where id = ?"
    };
    sqlx::query(sql)
        .bind(r.followed)
        .bind(r.broke)
        .bind(r.tokens)
        .bind(r.loaded)
        .bind(&r.diff)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The runs are read, and a blind judge is asked about them.
pub async fn judging(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query(
        "update checks set state = 'judging' where id = ? and state in ('waiting', 'running')",
    )
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// What the blind judge answered: `first` with the run with the part as A,
/// `second` with it as B.
pub async fn judge_said(conn: &mut Conn, id: i64, first: bool, does: &str) -> Result<()> {
    let sql = if first {
        "update checks set judge_first = ? where id = ?"
    } else {
        "update checks set judge_second = ? where id = ?"
    };
    sqlx::query(sql)
        .bind(does)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Whether each run did what the part says, as the judge said it, both
/// orders agreeing.
pub async fn followed(
    conn: &mut Conn,
    id: i64,
    with: Option<bool>,
    without: Option<bool>,
) -> Result<()> {
    sqlx::query("update checks set with_followed = ?, without_followed = ? where id = ?")
        .bind(with)
        .bind(without)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// What a check showed: it's done.
pub async fn showed(conn: &mut Conn, id: i64, shown: &str) -> Result<()> {
    sqlx::query(
        "update checks set state = 'done', verdict = ?, done_at = ?
          where id = ? and state in ('waiting', 'running', 'judging')",
    )
    .bind(shown)
    .bind(now())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Runs of the agent checks took since a time: one for each screen and
/// two for each pair asked for, those stopped before they were done left
/// out; and for a check still going, at least `reserve`, the most it can
/// take, so the week's runs it may need are kept for it.
pub async fn runs_since(conn: &mut Conn, since: i64, reserve: i64) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "select coalesce(sum(r), 0) from (
           select case when p.state = 'running' and p.batch = c.batch
                       then max(sum(case c.kind when 'screen' then 1 else 2 end), ?2)
                       else sum(case c.kind when 'screen' then 1 else 2 end) end as r
             from checks c join parts p on p.id = c.part
            where c.asked_at >= ?1 and c.state != 'stopped'
            group by c.part, c.batch
           union all
           select ?2 from parts p
            where p.state = 'running' and p.batch >= ?1
              and not exists (select 1 from checks c
                               where c.part = p.id and c.batch = p.batch and c.state != 'stopped')
         )",
    )
    .bind(since)
    .bind(reserve)
    .fetch_one(&mut *conn)
    .await?)
}

/// What one of a part's checks decided.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Decided {
    pub id: i64,
    pub part: i64,
    pub batch: i64,
    pub body_hash: String,
    pub verdict: String,
    pub line: String,
    pub used: Option<String>,
    pub partial: Option<String>,
    pub tasks: i64,
    pub at: i64,
}

const DECIDED: &str = "select id, part, batch, body_hash, verdict, line, used, partial, tasks, at from check_verdicts";

/// Keeps what a part's check decided.
pub async fn decided(conn: &mut Conn, d: &Decided) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into check_verdicts (part, batch, body_hash, verdict, line, used, partial, tasks, at)
         values (?, ?, ?, ?, ?, ?, ?, ?, ?) returning id",
    )
    .bind(d.part)
    .bind(d.batch)
    .bind(&d.body_hash)
    .bind(&d.verdict)
    .bind(&d.line)
    .bind(&d.used)
    .bind(&d.partial)
    .bind(d.tasks)
    .bind(now())
    .fetch_one(&mut *conn)
    .await?)
}

/// The latest a part's checks decided, at the text it has now.
pub async fn latest_decided(
    conn: &mut Conn,
    part: i64,
    body_hash: &str,
) -> Result<Option<Decided>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{DECIDED} where part = ? and body_hash = ? order by at desc, id desc limit 1"
    )))
    .bind(part)
    .bind(body_hash)
    .fetch_optional(&mut *conn)
    .await?)
}

/// Every decision of a part's checks at the text it has now.
pub async fn all_decided(conn: &mut Conn, part: i64, body_hash: &str) -> Result<Vec<Decided>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{DECIDED} where part = ? and body_hash = ? order by at, id"
    )))
    .bind(part)
    .bind(body_hash)
    .fetch_all(&mut *conn)
    .await?)
}

/// The latest check decided, of any part still in a skill: what home and
/// the hand-over tell.
pub async fn latest_of_all(conn: &mut Conn) -> Result<Option<Decided>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{DECIDED} where part in (select id from parts where removed_at is null)
                    and body_hash = (select body_hash from parts where id = part)
          order by at desc, id desc limit 1"
    )))
    .fetch_optional(&mut *conn)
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
