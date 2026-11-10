//! What the skills page needs of the store beside `skills` and `checks`
//! (docs/skills.md): the projects whose skills kelve reads, a part's check
//! as a batch of runs, what each showed and what the batch decided, and how
//! far kelve has got with a check's runs, which it starts itself.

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

/// How many past tasks there are to redo.
pub async fn tasks_known(conn: &mut Conn) -> Result<i64> {
    Ok(
        sqlx::query_scalar("select count(*) from past_tasks where kept is not null")
            .fetch_one(&mut *conn)
            .await?,
    )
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

/// The parts of a skill kelve is checking right now: those with a check not
/// done whose runs kelve has started. A check asked for and not started yet
/// is only waiting.
pub async fn being_done(conn: &mut Conn, skill: i64) -> Result<Vec<i64>> {
    Ok(sqlx::query_scalar(
        "select distinct c.part from checks c
           join parts p on p.id = c.part
          where p.skill = ?1 and c.state in ('waiting', 'running', 'judging')
            and c.started_at is not null",
    )
    .bind(skill)
    .fetch_all(&mut *conn)
    .await?)
}

/// The parts of a skill held back from the agent while they're checked:
/// each with a check going whose batch began, or whose runs kelve started
/// or ended, or whose signal an agent took, said something of, or handed
/// in, at `since` or after. A check nothing has touched since, as one whose
/// signal waits for a jobs session that's gone, holds nothing back till it
/// goes on.
pub async fn held_for_checks(conn: &mut Conn, skill: i64, since: i64) -> Result<Vec<i64>> {
    Ok(sqlx::query_scalar(
        "select p.id from parts p
          where p.skill = ?1 and p.state = 'running' and p.batch is not null
            and max(p.batch,
                    coalesce((select max(max(coalesce(c.started_at, 0), coalesce(c.heard_at, 0)))
                                from checks c
                               where c.part = p.id and c.batch = p.batch), 0),
                    coalesce((select max(max(coalesce(a.taken_at, 0), coalesce(a.heard_at, 0),
                                             coalesce(a.answered_at, 0)))
                                from asks a where a.key like 'signal:part:' || p.id || ':%'), 0)
                ) >= ?2
          order by p.id",
    )
    .bind(skill)
    .bind(since)
    .fetch_all(&mut *conn)
    .await?)
}

/// A check in a skill's running batch, with how far kelve has got with it.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct CheckJobRow {
    pub part: i64,
    /// `pair` or `first`.
    pub kind: String,
    /// The check's state: `waiting`, `running`, `done` or `failed`.
    pub state: String,
    /// `taken` once kelve has started on its runs; none before.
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
         select c.part, c.kind, c.state,
                case when c.started_at is not null then 'taken' end as job,
                c.runs_started, c.runs_done, c.started_at as taken_at, c.heard_at
           from checks c join parts p on p.id = c.part join b on c.batch = b.batch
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
    /// Why its runs ran in a temporary home, apart from the person's own
    /// agent, when they did.
    pub apart: Option<String>,
    /// The model its runs were told to use, by its ID: none for the model
    /// the agent uses itself, and till its runs are prepared.
    pub model: Option<String>,
    /// The model its runs said they used, as their agent reports it, where
    /// it does: what "the model the agent uses" was.
    pub reported: Option<String>,
    /// How its run with the part was given it: `hook` or `folder`; none
    /// till its runs are prepared, and for runs from before kelve chose,
    /// which were all `folder`.
    pub route: Option<String>,
}

const RAN: &str = "select id, part, task, batch, kind, state, verdict, already, agent, with_run,
     without_run, with_followed, without_followed, with_broke, without_broke, with_tokens,
     without_tokens, with_loaded, without_loaded, with_diff, without_diff, judge_first,
     judge_second, apart, model, reported, route from checks";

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

/// A check whose runs couldn't sign in: set aside, as stopped, so its task
/// is tried again once they can.
pub async fn signed_out(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query(
        "update checks set state = 'stopped', notes = 'signed out', done_at = ?
          where id = ? and state in ('waiting', 'running', 'judging')",
    )
    .bind(now())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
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

/// A check's runs were prepared, for an agent, on its own set-up or apart
/// from it, saying why, and on a model, when kelve tells it one: it's
/// running.
pub async fn prepared(
    conn: &mut Conn,
    id: i64,
    agent: &str,
    apart: Option<&str>,
    model: Option<&str>,
    route: &str,
) -> Result<()> {
    sqlx::query(
        "update checks set agent = ?, apart = ?, model = ?, route = ?,
                state = case when state = 'waiting' then 'running' else state end
          where id = ?",
    )
    .bind(agent)
    .bind(apart)
    .bind(model)
    .bind(route)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The model a check's runs used, as their agent reported it: kept, so a
/// check told no model says which its verdict holds on.
pub async fn ran_on(conn: &mut Conn, id: i64, model: &str) -> Result<()> {
    sqlx::query("update checks set reported = ? where id = ? and reported is null")
        .bind(model)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// kelve started on a check's runs: from nothing, as a check started again
/// after a restart is.
pub async fn started(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query(
        "update checks set started_at = ?1, heard_at = ?1, runs_started = 0, runs_done = 0
          where id = ?2",
    )
    .bind(now())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A run of a check started, or ran to its end: how far it's got. A run
/// that was stopped never counts as done.
pub async fn run_went(conn: &mut Conn, id: i64, ended: bool) -> Result<()> {
    let sql = if ended {
        "update checks set runs_done = runs_done + 1, heard_at = ? where id = ?"
    } else {
        "update checks set runs_started = runs_started + 1, heard_at = ? where id = ?"
    };
    sqlx::query(sql)
        .bind(now())
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// kelve is still at a check: its warm build or its judge.
pub async fn heard(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query("update checks set heard_at = ? where id = ?")
        .bind(now())
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// A check kelve has started on and not finished, with its part's heading,
/// its kind and how many of its runs are done: what the jobs line says
/// kelve is checking. The latest started.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Checking {
    pub id: i64,
    pub heading: String,
    pub kind: String,
    pub runs_done: i64,
}

pub async fn checking(conn: &mut Conn) -> Result<Option<Checking>> {
    Ok(sqlx::query_as(
        "select c.id, p.heading, c.kind, c.runs_done from checks c join parts p on p.id = c.part
          where c.state in ('waiting', 'running', 'judging') and c.started_at is not null
          order by c.started_at desc, c.id desc limit 1",
    )
    .fetch_optional(&mut *conn)
    .await?)
}

/// How many parts are being checked, their checks going or still to come.
pub async fn parts_running(conn: &mut Conn) -> Result<i64> {
    Ok(
        sqlx::query_scalar("select count(*) from parts where state = 'running'")
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// Every check not done, with its state: what kelve takes up again as it
/// starts.
pub async fn open(conn: &mut Conn) -> Result<Vec<(i64, String)>> {
    Ok(sqlx::query_as(
        "select id, state from checks where state in ('waiting', 'running', 'judging') order by id",
    )
    .fetch_all(&mut *conn)
    .await?)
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
    /// What it was checked with: the agent, and the model kelve told it.
    pub checked_with: Option<String>,
    /// That model, by its ID: the part holds on it, when it does. None for
    /// the model the agent uses itself, and from before kelve kept it.
    pub model: Option<String>,
    pub tasks: i64,
    pub at: i64,
}

const DECIDED: &str = "select id, part, batch, body_hash, verdict, line, used, partial, checked_with, model, tasks, at from check_verdicts";

/// How many checks have found a part changes what the agent does, ever.
pub async fn changes_found(conn: &mut Conn) -> Result<i64> {
    Ok(
        sqlx::query_scalar("select count(*) from check_verdicts where verdict = 'changes'")
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// Keeps what a part's check decided.
pub async fn decided(conn: &mut Conn, d: &Decided) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into check_verdicts (part, batch, body_hash, verdict, line, used, partial, checked_with, model, tasks, at)
         values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) returning id",
    )
    .bind(d.part)
    .bind(d.batch)
    .bind(&d.body_hash)
    .bind(&d.verdict)
    .bind(&d.line)
    .bind(&d.used)
    .bind(&d.partial)
    .bind(&d.checked_with)
    .bind(&d.model)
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
        assert_eq!(tasks_known(&mut conn).await.expect("count"), 2);

        let one = ask_run(&mut conn, ids[0], a, 7, "screen", Some(false))
            .await
            .expect("check");
        let two = ask_run(&mut conn, ids[0], b, 7, "pair", None)
            .await
            .expect("check");
        let states = |rows: Vec<CheckJobRow>| rows.into_iter().map(|r| r.state).collect::<Vec<_>>();
        assert_eq!(
            states(jobs_for(&mut conn, skill).await.expect("running")),
            ["waiting", "waiting"]
        );
        assert_eq!(progress(&mut conn, ids[0]).await.expect("progress"), (0, 2));
        showed(&mut conn, one, "didnt").await.expect("done");
        assert_eq!(
            states(jobs_for(&mut conn, skill).await.expect("running")),
            ["done", "waiting"]
        );
        // A run that couldn't sign in is set aside, and its task is free again.
        signed_out(&mut conn, two).await.expect("set aside");
        assert!(
            jobs_for(&mut conn, skill)
                .await
                .expect("running")
                .is_empty()
        );
        let left: Vec<String> = batch(&mut conn, ids[0], 7)
            .await
            .expect("batch")
            .into_iter()
            .map(|r| r.state)
            .collect();
        assert_eq!(left, ["done"]);
    }
}
