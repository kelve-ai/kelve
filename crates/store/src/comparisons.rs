//! Comparisons (`core::compare`): a past task redone three ways, each run
//! and its decision log, the decisions paired for each pair of arms, and
//! the person's blind picks. Private: nothing here leaves the person's
//! computer.

use crate::{Conn, Result, now};

/// A comparison, as it's kept.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Comparison {
    pub id: i64,
    pub task: i64,
    pub persona: i64,
    pub records: String,
    pub placebo: Option<i64>,
    pub agent: String,
    pub model: Option<String>,
    pub state: String,
    pub said: Option<String>,
    pub nothing_first: bool,
    pub stand_in_first: bool,
    pub nothing_done: Option<i64>,
    pub stand_in_done: Option<i64>,
    pub made: i64,
}

const COMPARISON: &str = "select id, task, persona, records, placebo, agent, model, state, said,
     nothing_first, stand_in_first, nothing_done, stand_in_done, made from comparisons";

/// One of a comparison's runs, as it's kept.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Run {
    pub id: i64,
    pub comparison: i64,
    pub arm: String,
    pub repeat: i64,
    pub run: String,
    pub state: String,
    pub said: Option<String>,
    pub tokens: Option<i64>,
    pub turns: Option<i64>,
    pub model: Option<String>,
    pub given: String,
    pub trace: Option<String>,
    pub change: Option<String>,
    pub log: Option<String>,
    pub facts: Option<String>,
    pub ended: Option<i64>,
    /// The tool calls after which a rule it was given held, with the rule,
    /// as JSON.
    pub held: String,
}

const RUN: &str = "select id, comparison, arm, repeat, run, state, said, tokens, turns, model,
     given, trace, change, log, facts, ended, held from comparison_runs";

/// A comparison to make, with its runs, in the order they're kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct New<'a> {
    pub task: i64,
    pub persona: i64,
    pub records: &'a str,
    pub agent: &'a str,
    pub model: Option<&'a str>,
    pub nothing_first: bool,
    pub stand_in_first: bool,
    /// Each run's arm, repeat and folder name.
    pub runs: &'a [(&'a str, i64, String)],
}

/// Makes a comparison and its runs, all or none: its id.
pub async fn make(conn: &mut Conn, n: &New<'_>) -> Result<i64> {
    let id: i64 = sqlx::query_scalar(
        "insert into comparisons (task, persona, records, agent, model, nothing_first, stand_in_first, made)
         values (?, ?, ?, ?, ?, ?, ?, ?) returning id",
    )
    .bind(n.task)
    .bind(n.persona)
    .bind(n.records)
    .bind(n.agent)
    .bind(n.model)
    .bind(n.nothing_first)
    .bind(n.stand_in_first)
    .bind(now())
    .fetch_one(&mut *conn)
    .await?;
    for (arm, repeat, run) in n.runs {
        sqlx::query(
            "insert into comparison_runs (comparison, arm, repeat, run) values (?, ?, ?, ?)",
        )
        .bind(id)
        .bind(arm)
        .bind(repeat)
        .bind(run)
        .execute(&mut *conn)
        .await?;
    }
    Ok(id)
}

pub async fn get(conn: &mut Conn, id: i64) -> Result<Option<Comparison>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{COMPARISON} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// Every comparison, the newest first.
pub async fn all(conn: &mut Conn) -> Result<Vec<Comparison>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{COMPARISON} order by id desc"
    )))
    .fetch_all(&mut *conn)
    .await?)
}

/// The comparisons still going: not ready, finished or failed.
pub async fn going(conn: &mut Conn) -> Result<Vec<Comparison>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{COMPARISON} where state in ('making', 'running', 'reading', 'pairing') order by id"
    )))
    .fetch_all(&mut *conn)
    .await?)
}

/// Moves a comparison on, with why when it failed.
pub async fn set_state(conn: &mut Conn, id: i64, state: &str, said: Option<&str>) -> Result<()> {
    sqlx::query("update comparisons set state = ?, said = ? where id = ?")
        .bind(state)
        .bind(said)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The stand-in made for a comparison.
pub async fn set_placebo(conn: &mut Conn, id: i64, placebo: i64) -> Result<()> {
    sqlx::query("update comparisons set placebo = ? where id = ?")
        .bind(placebo)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The person finished picking for one pair of arms (`nothing` or
/// `stand-in`).
pub async fn done(conn: &mut Conn, id: i64, against: &str) -> Result<()> {
    let column = if against == "nothing" {
        "nothing_done"
    } else {
        "stand_in_done"
    };
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "update comparisons set {column} = coalesce({column}, ?) where id = ?"
    )))
    .bind(now())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A comparison's runs, in the order they're kept.
pub async fn runs(conn: &mut Conn, comparison: i64) -> Result<Vec<Run>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{RUN} where comparison = ? order by id"
    )))
    .bind(comparison)
    .fetch_all(&mut *conn)
    .await?)
}

pub async fn run(conn: &mut Conn, id: i64) -> Result<Option<Run>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{RUN} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// A run started, or was made ready to start again.
pub async fn run_state(conn: &mut Conn, id: i64, state: &str) -> Result<()> {
    sqlx::query("update comparison_runs set state = ? where id = ?")
        .bind(state)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// A run that doesn't count, and why, plainly.
pub async fn run_failed(conn: &mut Conn, id: i64, said: &str) -> Result<()> {
    sqlx::query("update comparison_runs set state = 'failed', said = ?, ended = ? where id = ?")
        .bind(said)
        .bind(now())
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// What kelve read of a run as it ended.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Read<'a> {
    pub tokens: Option<i64>,
    pub turns: Option<i64>,
    pub model: Option<&'a str>,
    pub given: &'a str,
    pub trace: &'a str,
    pub change: &'a str,
    pub held: &'a str,
}

/// A run ran to its end and was read.
pub async fn run_read(conn: &mut Conn, id: i64, r: &Read<'_>) -> Result<()> {
    sqlx::query(
        "update comparison_runs set state = 'done', tokens = ?, turns = ?, model = ?, given = ?,
            trace = ?, change = ?, held = ?, ended = ? where id = ?",
    )
    .bind(r.tokens)
    .bind(r.turns)
    .bind(r.model)
    .bind(r.given)
    .bind(r.trace)
    .bind(r.change)
    .bind(if r.held.is_empty() { "[]" } else { r.held })
    .bind(now())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A run's decision log, settled, and its facts.
pub async fn run_log(conn: &mut Conn, id: i64, log: &str, facts: &str) -> Result<()> {
    sqlx::query("update comparison_runs set log = ?, facts = ? where id = ?")
        .bind(log)
        .bind(facts)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// One pair, as it's kept.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Pair {
    pub id: i64,
    pub comparison: i64,
    pub against: String,
    pub place: i64,
    pub about: String,
    pub state: String,
    pub persona_run: Option<i64>,
    pub persona_decision: Option<i64>,
    pub other_run: Option<i64>,
    pub other_decision: Option<i64>,
    pub record: Option<i64>,
    /// The person's pick, when they made one.
    pub picked: Option<String>,
}

/// A pair to keep.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewPair<'a> {
    pub about: &'a str,
    pub state: &'a str,
    pub persona_run: Option<i64>,
    pub persona_decision: Option<i64>,
    pub other_run: Option<i64>,
    pub other_decision: Option<i64>,
    pub record: Option<i64>,
}

/// Keeps a pair of arms' pairs, in order, in place of any kept before.
pub async fn keep_pairs(
    conn: &mut Conn,
    comparison: i64,
    against: &str,
    pairs: &[NewPair<'_>],
) -> Result<()> {
    sqlx::query("delete from comparison_pairs where comparison = ? and against = ?")
        .bind(comparison)
        .bind(against)
        .execute(&mut *conn)
        .await?;
    for (place, p) in pairs.iter().enumerate() {
        sqlx::query(
            "insert into comparison_pairs
               (comparison, against, place, about, state, persona_run, persona_decision,
                other_run, other_decision, record)
             values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(comparison)
        .bind(against)
        .bind(i64::try_from(place).unwrap_or(i64::MAX))
        .bind(p.about)
        .bind(p.state)
        .bind(p.persona_run)
        .bind(p.persona_decision)
        .bind(p.other_run)
        .bind(p.other_decision)
        .bind(p.record)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

const PAIR: &str = "select p.id, p.comparison, p.against, p.place, p.about, p.state, p.persona_run,
     p.persona_decision, p.other_run, p.other_decision, p.record, k.picked
     from comparison_pairs p left join comparison_picks k on k.pair = p.id";

/// A pair of arms' pairs, in order, each with the person's pick.
pub async fn pairs(conn: &mut Conn, comparison: i64, against: &str) -> Result<Vec<Pair>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PAIR} where p.comparison = ? and p.against = ? order by p.place"
    )))
    .bind(comparison)
    .bind(against)
    .fetch_all(&mut *conn)
    .await?)
}

pub async fn pair(conn: &mut Conn, id: i64) -> Result<Option<Pair>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{PAIR} where p.id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// Keeps the person's pick at a pair, in place of one made before: a pick
/// for the other side against the pair's record.
pub async fn pick(conn: &mut Conn, pair: i64, picked: &str, record: Option<i64>) -> Result<()> {
    sqlx::query(
        "insert into comparison_picks (pair, picked, record, at) values (?, ?, ?, ?)
         on conflict (pair) do update set picked = excluded.picked, record = excluded.record, at = excluded.at",
    )
    .bind(pair)
    .bind(picked)
    .bind(record)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// How many times the person picked the side without their persona at a
/// difference a record caused.
pub async fn against(conn: &mut Conn, record: i64) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "select count(*) from comparison_picks where record = ? and picked = 'other'",
    )
    .bind(record)
    .fetch_one(&mut *conn)
    .await?)
}
