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
