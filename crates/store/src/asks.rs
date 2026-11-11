//! The work kelve asks the person's agent to do: added once by key, taken
//! by the agent one at a time, the most wanted first, and answered. A job
//! the agent took and never answered goes back after a while; one answered
//! wrongly twice is put aside. One kelve takes off the list, as a check
//! that's stopped or a question forgotten, is put aside too, and stays so.
//! An agent may choose its job, by kind or number, and set one aside that it
//! can't do properly: it waits again, but not for that agent's session.
//! A job of a kind kelve's own model does (`own_kinds`) is never the
//! agent's: only `take_own` takes it.

use crate::{Conn, Result, now};

/// How long the agent may hold a job before it's offered again: as long
/// as a big file takes, and no longer, so a job a stopped agent held comes
/// back soon. An answer handed in after still counts.
const LEASE_MS: i64 = 10 * 60 * 1000;

/// How long a job's runs may go without a word from the agent before
/// they're offered again, from when the agent ran a check's runs (`compare`,
/// before kelve started them itself); and how long a check's part stays
/// held back from what's sent with nothing heard of its check
/// (`server::skill_checks::held`): a run is stopped at 40 minutes
/// (`core::skills::runs::TIMEOUT_S`), and each run's start and end renews it.
pub const QUIET_MS: i64 = 90 * 60 * 1000;

/// How long an agent may hold a check before it says a run started: long
/// enough to prepare the runs, which copies the project. Held longer without
/// a word, it was set aside, and it's offered again.
pub const START_MS: i64 = 10 * 60 * 1000;

/// When a job taken at or before this, as `?1`, `?2` and `?3` bind the
/// leases `LEASE_MS`, `QUIET_MS` and `START_MS` back from now, has lapsed.
const LAPSED: &str = "taken_at < case when kind not in ('compare', 'judge') then ?1
                                      when runs_started = 0 then ?3 else ?2 end";

/// Answers that weren't in the shape asked for, before a job is put aside.
pub const MOST_TRIES: i64 = 2;

/// How long an answered job is kept once it's taken up, in case the work
/// that asked for it runs again.
const KEEP_MS: i64 = 24 * 60 * 60 * 1000;

/// How long a job taken off the list is kept, so asking for it again
/// doesn't put it back: a month.
const KEEP_OFF_MS: i64 = 30 * KEEP_MS;

/// How long a debrief asked for as work is handed over is left for the agent
/// that handed it over, which is told to write it at once, while it
/// remembers why: an agent doing kelve's jobs as they come doesn't take it
/// meanwhile. One still waiting after is anyone's, to write afterwards. The
/// agent's account, the lighter debrief asked for when kelve's own model
/// finds the rest, is only ever the agent's that did the work: a debrief's
/// kind takes it too, and one doing jobs as they come never does; after
/// this long kelve finds the decisions without it.
pub const DEBRIEF_HELD_MS: i64 = 5 * 60 * 1000;

/// How long a job an agent set aside is kept from that agent's session, and
/// from agents doing jobs as they come: it waits for another, or to be
/// chosen by its number.
pub const ASIDE_MS: i64 = 60 * 60 * 1000;

/// A job for the agent, as it's added.
#[derive(Debug, Clone, PartialEq)]
pub struct New {
    pub key: String,
    pub kind: String,
    pub about: String,
    pub opened: Option<i64>,
    pub material: String,
    pub schema: String,
    pub resume_kind: String,
    pub resume_key: Option<String>,
    pub resume_payload: String,
    pub priority: i64,
    /// The key of the job this one finishes: it goes where that one was.
    pub follows: Option<String>,
}

/// A job for the agent, as it's kept.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct Ask {
    pub id: i64,
    pub key: String,
    pub kind: String,
    pub about: String,
    pub opened: Option<i64>,
    pub material: String,
    pub schema: String,
    pub resume_kind: String,
    pub resume_key: Option<String>,
    pub resume_payload: String,
    pub priority: i64,
    pub state: String,
    pub answer: Option<String>,
    pub model: Option<String>,
    pub agent: Option<String>,
    pub tries: i64,
    pub last_error: Option<String>,
    pub created_at: i64,
    /// When it was taken off the list: put aside for good.
    pub taken_off_at: Option<i64>,
    /// Where it goes on the list: the id of the job it finishes.
    pub place: Option<i64>,
    /// Why the agent that last set it aside couldn't do it properly.
    pub aside_why: Option<String>,
    /// Who took it last: its session, or its name.
    pub taken_by: Option<String>,
    /// When the agent took it, or last said how far it's got.
    pub taken_at: Option<i64>,
    /// Runs the agent said it started, and finished: a check's.
    pub runs_started: i64,
    pub runs_done: i64,
    /// When the agent last said how far it's got, if ever.
    pub heard_at: Option<i64>,
}

const COLUMNS: &str = "id, key, kind, about, opened, material, schema, resume_kind, \
    resume_key, resume_payload, priority, state, answer, model, agent, tries, last_error, created_at, \
    taken_off_at, place, aside_why, taken_by, taken_at, runs_started, runs_done, heard_at";

/// The order jobs are taken in: what the person said to do next, since
/// they last opened something, first; then everything for what was opened
/// last; then the most wanted, by where each goes. Checks come after the
/// rest as wanted: they're slow, and learning from what the person
/// corrected is quick and changes the skill they check.
const ORDER: &str = "priority >= 0,
    coalesce(opened = (select id from opened order by opened_at desc, id desc limit 1), 0) desc,
    priority, kind = 'compare', coalesce(place, id), id";

/// Adds a job, unless one is kept under its key: a job put aside is asked
/// for afresh, but for one taken off the list, which stays put
/// aside; and one waiting moves up when it's now wanted sooner. A job
/// two things need, as a file both read, is for the one that asked last,
/// so it goes with what was opened last, and its answer carries on for it:
/// checking the file's ideas next is for it too. A job that finishes
/// another goes where that one was, as soon as it was wanted.
/// Whether it's new.
pub async fn add(conn: &mut Conn, new: &New) -> Result<bool> {
    let done = sqlx::query(
        "insert into asks (key, kind, about, opened, material, schema, resume_kind,
                           resume_key, resume_payload, priority, place)
         values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9,
                 min(?10, coalesce((select priority from asks where key = ?11), ?10)),
                 (select coalesce(place, id) from asks where key = ?11))
         on conflict (key) do update set
           state = case when asks.state = 'dropped' and asks.taken_off_at is null then 'waiting' else asks.state end,
           tries = case when asks.state = 'dropped' and asks.taken_off_at is null then 0 else asks.tries end,
           material = case when asks.state in ('waiting', 'dropped') then excluded.material else asks.material end,
           priority = min(asks.priority, excluded.priority),
           opened = coalesce(excluded.opened, asks.opened),
           resume_kind = case when excluded.opened is not null then excluded.resume_kind else asks.resume_kind end,
           resume_key = case when excluded.opened is not null then excluded.resume_key else asks.resume_key end,
           resume_payload = case when excluded.opened is not null then excluded.resume_payload else asks.resume_payload end",
    )
    .bind(&new.key)
    .bind(&new.kind)
    .bind(&new.about)
    .bind(new.opened)
    .bind(&new.material)
    .bind(&new.schema)
    .bind(&new.resume_kind)
    .bind(&new.resume_key)
    .bind(&new.resume_payload)
    .bind(new.priority)
    .bind(&new.follows)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() > 0 && done.last_insert_rowid() > 0)
}

/// A job by its key.
pub async fn by_key(conn: &mut Conn, key: &str) -> Result<Option<Ask>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select {COLUMNS} from asks where key = ?1"
    )))
    .bind(key)
    .fetch_optional(&mut *conn)
    .await?)
}

/// A job by its id.
pub async fn get(conn: &mut Conn, id: i64) -> Result<Option<Ask>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select {COLUMNS} from asks where id = ?1"
    )))
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?)
}

/// Takes the next job for the agent: the most wanted, oldest first, a job
/// that finishes another where that one was. A job held too long without an
/// answer is offered again.
pub async fn take(conn: &mut Conn, agent: &str) -> Result<Option<Ask>> {
    take_for(
        conn,
        &Taker {
            agent,
            ..Taker::default()
        },
        After::default(),
    )
    .await
}

/// The job an agent just answered, by the key its answer resumes: its next
/// job is the same file's.
#[derive(Clone, Copy, Debug, Default)]
pub struct After<'a> {
    pub resume_key: Option<&'a str>,
}

/// Who takes a job, and which they choose.
#[derive(Clone, Copy, Debug, Default)]
pub struct Taker<'a> {
    /// The agent, as it names itself.
    pub agent: &'a str,
    /// Its session, when it says: a job it set aside isn't given it again
    /// for a while (`ASIDE_MS`). Else its name stands for it.
    pub session: Option<&'a str>,
    /// Only the jobs for one thing handed over, by its number.
    pub only: Option<i64>,
    /// Doing jobs as they come, for work it didn't do.
    pub as_they_come: bool,
    /// Only jobs of one kind: `learn`, say.
    pub kind: Option<&'a str>,
    /// One job, by its number: taken if it's waiting, whatever was set
    /// aside or held.
    pub job: Option<i64>,
}

impl Taker<'_> {
    /// Who set a job aside, as it's kept: the session, or the agent.
    fn who(&self) -> &str {
        self.session.unwrap_or(self.agent)
    }
}

/// Takes the next job, as `take` does. After a job it answered, the next job
/// for the same file comes first, so one agent takes a piece
/// of work straight on (Nathan, 29 October). An agent asked to do what's
/// waiting for one thing handed over, by its number, takes only its jobs;
/// one that chose a kind, only that kind; one that chose a job by its
/// number, only that one. One doing them as they come leaves a debrief just
/// asked for to the agent that handed the work over (`DEBRIEF_HELD_MS`).
/// A job the session set aside lately isn't given it unless it chooses it.
pub async fn take_for(conn: &mut Conn, taker: &Taker<'_>, after: After<'_>) -> Result<Option<Ask>> {
    let now = now();
    let_go_of_lapsed(conn).await?;
    // A job's file, as its resume key ends: `:12:src/retry.rs`.
    let same = "coalesce(coalesce(substr(resume_key, instr(resume_key, ':')), '') = ?3, 0)";
    let order = ORDER.replacen(
        "priority >= 0,",
        &format!("priority >= 0, not ({same}),"),
        1,
    );
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "update asks set state = 'taken', taken_at = ?1, agent = ?2, taken_by = ?9, runs_started = 0, runs_done = 0
          where id = (select id from asks where state = 'waiting'
                         and kind not in (select kind from own_kinds)
                         and (?4 is null or opened = ?4)
                         and (?7 is null or kind = ?7 or (?7 = 'debrief' and kind = 'account'))
                         and (?8 is null or id = ?8)
                         and (?8 is not null or not (
                               (?5 and ((kind = 'debrief' and created_at > ?6) or kind = 'account'))
                               or coalesce(aside_by = ?9 and aside_at > ?10, 0)))
                       order by {order} limit 1)
          returning {COLUMNS}"
    )))
    .bind(now)
    .bind(taker.agent)
    .bind(after.resume_key.and_then(file_of))
    .bind(taker.only)
    .bind(taker.as_they_come)
    .bind(now - DEBRIEF_HELD_MS)
    .bind(taker.kind)
    .bind(taker.job)
    .bind(taker.who())
    .bind(now - ASIDE_MS)
    .fetch_optional(&mut *conn)
    .await?)
}

/// Sets a job aside, as one the agent can't do properly, saying why: it
/// waits again, for another agent, or to be chosen by its number, and isn't
/// given the session that set it aside for a while (`ASIDE_MS`). Whether it
/// was waiting or taken, to set aside.
pub async fn set_aside(conn: &mut Conn, id: i64, taker: &Taker<'_>, why: &str) -> Result<bool> {
    let done = sqlx::query(
        "update asks set state = 'waiting', taken_at = null, aside_by = ?2, aside_at = ?3, aside_why = ?4
          where id = ?1 and state in ('waiting', 'taken')",
    )
    .bind(id)
    .bind(taker.who())
    .bind(now())
    .bind(why)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// A job a session took or set aside, and what came of it.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct Taken {
    pub id: i64,
    pub kind: String,
    pub about: String,
    /// `taken` while it has it; else `answered`, `waiting` or `dropped`.
    pub state: String,
    /// It set it aside, and why.
    pub set_aside: bool,
    pub why: Option<String>,
    /// When it was taken, for one it has; else when it came to what it did.
    pub at: i64,
    /// For a check's runs: how many it has, and how many the agent said
    /// finished.
    pub runs: i64,
    pub runs_done: i64,
}

/// The jobs a session, as `Taker::session` names it, took or set aside
/// since `since`, the latest first: the one it has now, those it handed in,
/// set aside, or answered wrongly till they were put aside.
pub async fn taken_by(conn: &mut Conn, session: &str, since: i64) -> Result<Vec<Taken>> {
    Ok(sqlx::query_as(
        "select id, kind, about, state, set_aside, why, at, runs, runs_done from (
           select id, kind, about, state, runs_done,
                  coalesce(json_array_length(material, '$.runs'), 0) as runs,
                  coalesce(aside_by = ?1 and state != 'answered' and not (state = 'taken' and taken_by = ?1), 0) as set_aside,
                  case when aside_by = ?1 and state != 'answered' then aside_why
                       when state = 'dropped' then last_error end as why,
                  case when state = 'taken' and taken_by = ?1 then taken_at
                       when state = 'answered' and taken_by = ?1 then answered_at
                       when aside_by = ?1 then aside_at
                       else coalesce(taken_at, created_at) end as at
             from asks
            where (taken_by = ?1 and (state in ('taken', 'answered')
                                      or (state = 'dropped' and taken_off_at is null)))
               or aside_by = ?1)
          where at >= ?2
          order by at desc, id desc",
    )
    .bind(session)
    .bind(since)
    .fetch_all(&mut *conn)
    .await?)
}

/// How many jobs wait, by kind, the most first: what an agent can choose from.
pub async fn waiting_by_kind(conn: &mut Conn) -> Result<Vec<(String, i64)>> {
    Ok(sqlx::query_as(
        "select kind, count(*) from asks where state = 'waiting'
            and kind not in (select kind from own_kinds)
          group by kind order by count(*) desc, kind",
    )
    .fetch_all(&mut *conn)
    .await?)
}

/// The file a job is for, as its resume key ends: `:12:src/retry.rs`. None
/// for a job about no file.
pub fn file_of(resume_key: &str) -> Option<&str> {
    let at = resume_key.find(':')?;
    let rest = &resume_key[at..];
    (rest.matches(':').count() >= 2).then_some(rest)
}

/// Keeps the agent's answer to a job.
/// Adds what a call for a job cost, in tokens, to what it's cost so far.
pub async fn cost(conn: &mut Conn, id: i64, tokens_in: i64, tokens_out: i64) -> Result<()> {
    sqlx::query(
        "update asks set tokens_in = tokens_in + ?2, tokens_out = tokens_out + ?3 where id = ?1",
    )
    .bind(id)
    .bind(tokens_in)
    .bind(tokens_out)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// What the jobs whose keys start with any of these cost, in tokens, in
/// and out.
pub async fn cost_of(conn: &mut Conn, prefixes: &[String]) -> Result<(i64, i64)> {
    let mut total = (0, 0);
    for p in prefixes {
        let (a, b): (i64, i64) = sqlx::query_as(
            "select coalesce(sum(tokens_in), 0), coalesce(sum(tokens_out), 0) from asks
              where substr(key, 1, length(?1)) = ?1",
        )
        .bind(p)
        .fetch_one(&mut *conn)
        .await?;
        total = (total.0 + a, total.1 + b);
    }
    Ok(total)
}

pub async fn answer(
    conn: &mut Conn,
    id: i64,
    answer: &str,
    model: Option<&str>,
    agent: &str,
) -> Result<()> {
    sqlx::query(
        "update asks set state = 'answered', answer = ?2, model = ?3, agent = ?4,
                answered_at = ?5, last_error = null
          where id = ?1",
    )
    .bind(id)
    .bind(answer)
    .bind(model)
    .bind(agent)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Says an answer wasn't in the shape asked for. The job stays with the
/// agent that handed it in, to fix, so no other takes it meanwhile and
/// its fixed answer still finds it open; after `MOST_TRIES` it's put
/// aside. Whether it was put aside.
pub async fn wrong(conn: &mut Conn, id: i64, why: &str) -> Result<bool> {
    let tries: i64 = sqlx::query_scalar(
        "update asks set tries = tries + 1, last_error = ?2,
                state = case when tries + 1 >= ?3 then 'dropped' else 'taken' end,
                taken_at = case when tries + 1 >= ?3 then null else ?4 end
          where id = ?1
          returning tries",
    )
    .bind(id)
    .bind(why)
    .bind(MOST_TRIES)
    .bind(now())
    .fetch_one(&mut *conn)
    .await?;
    Ok(tries >= MOST_TRIES)
}

/// Puts a job aside: it's taken off the list, as a check that's stopped.
/// Asked for again, it stays aside. Whether it was on the list.
pub async fn drop(conn: &mut Conn, id: i64) -> Result<bool> {
    let done = sqlx::query(
        "update asks set state = 'dropped', taken_off_at = ?2, taken_at = null
          where id = ?1 and state in ('waiting', 'taken')",
    )
    .bind(id)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Moves some jobs to the front of the list: the person said do these next.
pub async fn first(conn: &mut Conn, ids: &[i64]) -> Result<()> {
    let least: i64 = sqlx::query_scalar(
        "select coalesce(min(priority), 0) from asks where state in ('waiting', 'taken')",
    )
    .fetch_one(&mut *conn)
    .await?;
    for id in ids {
        sqlx::query(
            "update asks set priority = ?2 where id = ?1 and state in ('waiting', 'taken')",
        )
        .bind(id)
        .bind(least - 1)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Lets go of the jobs an agent took and hasn't answered in time: it
/// stopped, so they wait for an agent again, and aren't being done. A check
/// is let go once it's said nothing for `QUIET_MS`, or, before it said a
/// run started, for `START_MS`. A debrief whose job is
/// let go isn't being written any more.
pub async fn let_go_of_lapsed(conn: &mut Conn) -> Result<()> {
    let now = now();
    let gone = sqlx::query(sqlx::AssertSqlSafe(format!(
        "update asks set state = 'waiting', taken_at = null where state = 'taken' and {LAPSED}"
    )))
    .bind(now - LEASE_MS)
    .bind(now - QUIET_MS)
    .bind(now - START_MS)
    .execute(&mut *conn)
    .await?;
    if gone.rows_affected() > 0 {
        sqlx::query(
            "update debriefs set state = 'waiting' where state = 'writing'
               and id in (select json_extract(resume_payload, '$.debrief') from asks
                           where kind in ('debrief', 'account') and state = 'waiting')",
        )
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Lets go of every Do next: something new was opened, and comes first.
pub async fn let_go_of_first(conn: &mut Conn) -> Result<()> {
    sqlx::query(
        "update asks set priority = 0 where priority < 0 and state in ('waiting', 'taken')",
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Every job not yet answered, the most wanted first.
pub async fn open(conn: &mut Conn) -> Result<Vec<Ask>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select {COLUMNS} from asks where state in ('waiting', 'taken') order by {ORDER}"
    )))
    .fetch_all(&mut *conn)
    .await?)
}

/// How many jobs wait for the agent to take them: never kelve's own model's
/// (`own_kinds`).
pub async fn waiting(conn: &mut Conn) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "select count(*) from asks where state = 'waiting'
               and kind not in (select kind from own_kinds)",
    )
    .fetch_one(&mut *conn)
    .await?)
}

/// How many jobs wait for an agent doing them as they come: all but a
/// debrief just asked for, which is left to the agent that handed the work
/// over (`DEBRIEF_HELD_MS`), and one an agent set aside lately, which the
/// session doing them would set aside again (`ASIDE_MS`). A job held too
/// long without an answer counts, as it's offered again.
pub async fn waiting_as_they_come(conn: &mut Conn) -> Result<i64> {
    let now = now();
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select count(*) from asks
          where (state = 'waiting' or (state = 'taken' and {LAPSED}))
            and kind not in (select kind from own_kinds)
            and not ((kind = 'debrief' and created_at > ?4) or kind = 'account')
            and not coalesce(aside_at > ?5, 0)"
    )))
    .bind(now - LEASE_MS)
    .bind(now - QUIET_MS)
    .bind(now - START_MS)
    .bind(now - DEBRIEF_HELD_MS)
    .bind(now - ASIDE_MS)
    .fetch_one(&mut *conn)
    .await?)
}

/// The jobs a jobs session would take, as `waiting_as_they_come` counts
/// them, by kind: how many different things (a check is a job for each
/// past task, all about one part), and the oldest one's `about`: what the
/// line telling the person to start one says waits. The kind with the
/// oldest job first.
pub async fn waiting_said(conn: &mut Conn) -> Result<Vec<(String, i64, String)>> {
    let now = now();
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select kind, count(distinct about), (select about from asks b where b.kind = a.kind
                                   and (b.state = 'waiting' or b.state = 'taken')
                                 order by b.created_at, b.id limit 1)
           from asks a
          where (state = 'waiting' or (state = 'taken' and {LAPSED}))
            and kind not in (select kind from own_kinds)
            and not ((kind = 'debrief' and created_at > ?4) or kind = 'account')
            and not coalesce(aside_at > ?5, 0)
          group by kind order by min(created_at), kind"
    )))
    .bind(now - LEASE_MS)
    .bind(now - QUIET_MS)
    .bind(now - START_MS)
    .bind(now - DEBRIEF_HELD_MS)
    .bind(now - ASIDE_MS)
    .fetch_all(&mut *conn)
    .await?)
}

/// Takes the next job for kelve's own model, of a kind it does
/// (`own_kinds`), as `take_for` orders them. A job it held too long is
/// offered again, as an agent's is.
pub async fn take_own(conn: &mut Conn, name: &str) -> Result<Option<Ask>> {
    let_go_of_lapsed(conn).await?;
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "update asks set state = 'taken', taken_at = ?1, agent = ?2, taken_by = ?2, runs_started = 0, runs_done = 0
          where id = (select id from asks where state = 'waiting'
                         and kind in (select kind from own_kinds)
                       order by {ORDER} limit 1)
          returning {COLUMNS}"
    )))
    .bind(now())
    .bind(name)
    .fetch_optional(&mut *conn)
    .await?)
}

/// How many jobs wait for kelve's own model, or it has in hand.
pub async fn waiting_own(conn: &mut Conn) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "select count(*) from asks where state in ('waiting', 'taken')
           and kind in (select kind from own_kinds)",
    )
    .fetch_one(&mut *conn)
    .await?)
}

/// Lets go of a job kelve's own model took and couldn't do now: it waits
/// again, as it was.
pub async fn release(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query(
        "update asks set state = 'waiting', taken_at = null where id = ?1 and state = 'taken'",
    )
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Forgets answers taken up long enough ago, and jobs put aside: those
/// taken off the list after a month.
pub async fn sweep(conn: &mut Conn) -> Result<()> {
    sqlx::query(
        "delete from asks where state in ('answered', 'dropped')
            and (case when taken_off_at is null then coalesce(answered_at, created_at) < ?1
                      else taken_off_at < ?2 end)",
    )
    .bind(now() - KEEP_MS)
    .bind(now() - KEEP_OFF_MS)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Says an agent was here, and the model and plan it said it runs on:
/// whether it's the first time it was.
pub async fn seen(
    conn: &mut Conn,
    name: &str,
    model: Option<&str>,
    plan: Option<&str>,
) -> Result<bool> {
    let now = now();
    let before: Option<i64> = sqlx::query_scalar("select 1 from agents where name = ?")
        .bind(name)
        .fetch_optional(&mut *conn)
        .await?;
    sqlx::query(
        "insert into agents (name, model, plan, first_seen_at, last_seen_at) values (?1, ?2, ?3, ?4, ?4)
         on conflict (name) do update set
           model = coalesce(excluded.model, agents.model),
           plan = coalesce(excluded.plan, agents.plan),
           last_seen_at = excluded.last_seen_at",
    )
    .bind(name)
    .bind(model)
    .bind(plan)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    Ok(before.is_none())
}

/// An agent that has done kelve's work.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct Agent {
    pub name: String,
    pub model: Option<String>,
    pub plan: Option<String>,
    pub first_seen_at: i64,
    pub last_seen_at: i64,
}

/// The agent seen most lately, if any.
pub async fn latest_agent(conn: &mut Conn) -> Result<Option<Agent>> {
    Ok(sqlx::query_as(
        "select name, model, plan, first_seen_at, last_seen_at from agents order by last_seen_at desc limit 1",
    )
    .fetch_optional(&mut *conn)
    .await?)
}

/// When the job taken last, and not yet answered, was taken: an agent
/// working on it calls kelve again only when it hands it in.
pub async fn latest_taken(conn: &mut Conn) -> Result<Option<i64>> {
    Ok(
        sqlx::query_scalar("select max(taken_at) from asks where state = 'taken'")
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// The agents seen since a time, in milliseconds, the latest first.
pub async fn agents_since(conn: &mut Conn, since: i64) -> Result<Vec<Agent>> {
    Ok(sqlx::query_as(
        "select name, model, plan, first_seen_at, last_seen_at from agents
          where last_seen_at >= ?1 order by last_seen_at desc",
    )
    .bind(since)
    .fetch_all(&mut *conn)
    .await?)
}

/// An agent by name.
pub async fn agent(conn: &mut Conn, name: &str) -> Result<Option<Agent>> {
    Ok(sqlx::query_as(
        "select name, model, plan, first_seen_at, last_seen_at from agents where name = ?1",
    )
    .bind(name)
    .fetch_optional(&mut *conn)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claude() -> Taker<'static> {
        Taker {
            agent: "claude-code",
            ..Taker::default()
        }
    }

    fn as_they_come() -> Taker<'static> {
        Taker {
            as_they_come: true,
            ..claude()
        }
    }

    fn new(key: &str, priority: i64) -> New {
        New {
            key: key.into(),
            kind: "read".into(),
            about: format!("Reading {key}"),
            opened: Some(1),
            material: "{}".into(),
            schema: "{}".into(),
            resume_kind: "read.file".into(),
            resume_key: Some(format!("read.file:{key}")),
            resume_payload: "{}".into(),
            priority,
            follows: None,
        }
    }

    #[tokio::test]
    async fn the_agent_that_answered_a_file_takes_its_next_job_first() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        // Two files waiting, a.rs first; then b.rs's check, behind them.
        add(&mut conn, &new("12:a.rs", 2)).await.unwrap();
        let mut check = new("12:b.rs:check", 2);
        check.kind = "choose".into();
        check.resume_key = Some("read.file:12:b.rs".into());
        add(&mut conn, &check).await.unwrap();
        // Any agent takes a.rs first; the one that just answered b.rs is
        // given b.rs's check, straight on.
        let after = After {
            resume_key: Some("read.file:12:b.rs"),
        };
        let next = take_for(&mut conn, &claude(), after)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(next.key, "12:b.rs:check");
        assert_eq!(file_of("job.kind:12"), None);
        let next = take_for(&mut conn, &claude(), After::default())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(next.key, "12:a.rs");
    }

    #[tokio::test]
    async fn the_agent_takes_the_most_wanted_first_and_answers_once() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        add(&mut conn, &new("a.rs", 2)).await.unwrap();
        add(&mut conn, &new("b.rs", 1)).await.unwrap();
        // Asked again, it's one job, and moves up.
        add(&mut conn, &new("a.rs", 0)).await.unwrap();
        assert_eq!(waiting(&mut conn).await.unwrap(), 2);
        let first = take(&mut conn, "claude-code").await.unwrap().unwrap();
        assert_eq!(first.key, "a.rs");
        let second = take(&mut conn, "claude-code").await.unwrap().unwrap();
        assert_eq!(second.key, "b.rs");
        assert!(take(&mut conn, "claude-code").await.unwrap().is_none());
        answer(
            &mut conn,
            first.id,
            "{\"x\":1}",
            Some("claude-opus"),
            "claude-code",
        )
        .await
        .unwrap();
        let got = by_key(&mut conn, "a.rs").await.unwrap().unwrap();
        assert_eq!(got.state, "answered");
        assert_eq!(got.model.as_deref(), Some("claude-opus"));
        // In the wrong shape, it stays with the agent fixing it: no other
        // takes it meanwhile. Twice, it's put aside; asked for again, it's back.
        assert!(!wrong(&mut conn, second.id, "no").await.unwrap());
        assert_eq!(
            by_key(&mut conn, "b.rs").await.unwrap().unwrap().state,
            "taken"
        );
        assert!(take(&mut conn, "claude-code").await.unwrap().is_none());
        assert!(wrong(&mut conn, second.id, "no").await.unwrap());
        assert_eq!(waiting(&mut conn).await.unwrap(), 0);
        add(&mut conn, &new("b.rs", 2)).await.unwrap();
        assert_eq!(waiting(&mut conn).await.unwrap(), 1);
    }

    #[tokio::test]
    async fn what_was_opened_last_comes_first_after_any_do_next_said_since() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let older = crate::reader::open(&mut conn, "folder", "/a", "", "", "A")
            .await
            .unwrap();
        let latest = crate::reader::open(&mut conn, "folder", "/b", "", "", "B")
            .await
            .unwrap();
        let of = |key: &str, opened: i64, priority: i64| New {
            opened: Some(opened),
            ..new(key, priority)
        };
        add(&mut conn, &of("older, now", older, 0)).await.unwrap();
        add(&mut conn, &of("latest, the rest", latest, 2))
            .await
            .unwrap();
        add(&mut conn, &of("older, asked first", older, 2))
            .await
            .unwrap();
        let asked = by_key(&mut conn, "older, asked first")
            .await
            .unwrap()
            .unwrap();
        first(&mut conn, &[asked.id]).await.unwrap();
        let order: Vec<String> = open(&mut conn)
            .await
            .unwrap()
            .into_iter()
            .map(|a| a.key)
            .collect();
        assert_eq!(
            order,
            ["older, asked first", "latest, the rest", "older, now"]
        );
        // Something new opened: the Do next said before it no longer jumps ahead.
        let newest = crate::reader::open(&mut conn, "folder", "/c", "", "", "C")
            .await
            .unwrap();
        let_go_of_first(&mut conn).await.unwrap();
        add(&mut conn, &of("newest", newest, 2)).await.unwrap();
        let keys = |asks: Vec<Ask>| asks.into_iter().map(|a| a.key).collect::<Vec<_>>();
        assert_eq!(keys(open(&mut conn).await.unwrap())[0], "newest");
        // Said after it, Do next still does.
        first(&mut conn, &[asked.id]).await.unwrap();
        assert_eq!(
            keys(open(&mut conn).await.unwrap())[0],
            "older, asked first"
        );
    }

    #[tokio::test]
    async fn a_job_that_finishes_another_goes_where_that_one_was() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        add(&mut conn, &new("debrief a", 0)).await.unwrap();
        add(&mut conn, &new("learn", 0)).await.unwrap();
        let debrief = take(&mut conn, "claude-code").await.unwrap().unwrap();
        answer(&mut conn, debrief.id, "{}", None, "claude-code")
            .await
            .unwrap();
        // What follows the debrief, asked for after the learning, still comes first.
        let research = New {
            kind: "research".into(),
            follows: Some("debrief a".into()),
            ..new("research a", 0)
        };
        add(&mut conn, &research).await.unwrap();
        let next = take(&mut conn, "claude-code").await.unwrap().unwrap();
        assert_eq!(next.key, "research a");
    }

    #[tokio::test]
    async fn what_is_taken_off_stays_off() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        add(&mut conn, &new("a.rs", 2)).await.unwrap();
        let a = by_key(&mut conn, "a.rs").await.unwrap().unwrap();
        assert!(drop(&mut conn, a.id).await.unwrap());
        assert!(!drop(&mut conn, a.id).await.unwrap(), "already off");
        // Asked for again by the work: it stays off.
        add(&mut conn, &new("a.rs", 0)).await.unwrap();
        assert_eq!(
            by_key(&mut conn, "a.rs").await.unwrap().unwrap().state,
            "dropped"
        );
        assert!(take(&mut conn, "claude-code").await.unwrap().is_none());
        // Kept a day, as what's answered is, it's still off.
        sweep(&mut conn).await.unwrap();
        assert!(by_key(&mut conn, "a.rs").await.unwrap().is_some());
        // One put aside after wrong answers comes back when asked for again.
        add(&mut conn, &new("b.rs", 2)).await.unwrap();
        let b = take(&mut conn, "claude-code").await.unwrap().unwrap();
        assert!(!wrong(&mut conn, b.id, "no").await.unwrap());
        assert!(wrong(&mut conn, b.id, "no").await.unwrap());
        add(&mut conn, &new("b.rs", 2)).await.unwrap();
        assert_eq!(
            by_key(&mut conn, "b.rs").await.unwrap().unwrap().state,
            "waiting"
        );
        assert_eq!(
            take(&mut conn, "claude-code").await.unwrap().unwrap().key,
            "b.rs"
        );
    }

    #[tokio::test]
    async fn agents_are_remembered_with_their_models() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        assert!(seen(&mut conn, "codex", Some("gpt-6"), None).await.unwrap());
        assert!(!seen(&mut conn, "codex", None, Some("plus")).await.unwrap());
        let a = agent(&mut conn, "codex").await.unwrap().unwrap();
        assert_eq!(a.model.as_deref(), Some("gpt-6"));
        assert_eq!(a.plan.as_deref(), Some("plus"));
        assert_eq!(
            latest_agent(&mut conn).await.unwrap().unwrap().name,
            "codex"
        );
        // Every agent seen lately, the latest first.
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        seen(&mut conn, "claude-code", None, None).await.unwrap();
        let names: Vec<String> = agents_since(&mut conn, 0)
            .await
            .unwrap()
            .into_iter()
            .map(|a| a.name)
            .collect();
        assert_eq!(names, ["claude-code", "codex"]);
        assert!(
            agents_since(&mut conn, now() + 1_000)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn an_agent_doing_jobs_as_they_come_leaves_a_debrief_just_asked_for() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let mut debrief = new("debrief:1:1", 0);
        debrief.kind = "debrief".into();
        add(&mut conn, &debrief).await.unwrap();
        add(&mut conn, &new("research:1", 2)).await.unwrap();
        // The debrief comes first, but not to the agent doing jobs as they
        // come: only the research counts for it, and it takes that.
        assert_eq!(waiting_as_they_come(&mut conn).await.unwrap(), 1);
        let taken = take_for(&mut conn, &as_they_come(), After::default())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(taken.key, "research:1");
        assert_eq!(waiting_as_they_come(&mut conn).await.unwrap(), 0);
        assert!(
            take_for(&mut conn, &as_they_come(), After::default())
                .await
                .unwrap()
                .is_none()
        );
        // Still waiting after a while, it's anyone's.
        sqlx::query("update asks set created_at = created_at - ?1 where key = 'debrief:1:1'")
            .bind(DEBRIEF_HELD_MS + 1)
            .execute(&mut *conn)
            .await
            .unwrap();
        assert_eq!(waiting_as_they_come(&mut conn).await.unwrap(), 1);
        let taken = take_for(&mut conn, &as_they_come(), After::default())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(taken.key, "debrief:1:1");
    }

    #[tokio::test]
    async fn the_agent_that_handed_work_over_takes_its_debrief_at_once() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let mut debrief = new("debrief:1:1", 0);
        debrief.kind = "debrief".into();
        add(&mut conn, &debrief).await.unwrap();
        let taken = take_for(
            &mut conn,
            &Taker {
                only: Some(1),
                ..claude()
            },
            After::default(),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(taken.key, "debrief:1:1");
    }

    #[tokio::test]
    async fn learning_comes_before_checks_and_an_agent_chooses_by_kind_or_number() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let of = |key: &str, kind: &str| New {
            kind: kind.into(),
            opened: None,
            ..new(key, 2)
        };
        // A check asked for first, then learning: learning comes first.
        add(&mut conn, &of("check", "compare")).await.unwrap();
        add(&mut conn, &of("learn", "learn")).await.unwrap();
        add(&mut conn, &of("research", "research")).await.unwrap();
        let keys: Vec<String> = open(&mut conn)
            .await
            .unwrap()
            .into_iter()
            .map(|a| a.key)
            .collect();
        assert_eq!(keys, ["learn", "research", "check"]);
        assert_eq!(
            waiting_by_kind(&mut conn).await.unwrap(),
            [
                ("compare".to_string(), 1),
                ("learn".to_string(), 1),
                ("research".to_string(), 1)
            ]
        );
        // By kind: the check, though it comes last.
        let check = Taker {
            kind: Some("compare"),
            ..claude()
        };
        let taken = take_for(&mut conn, &check, After::default()).await.unwrap();
        assert_eq!(taken.unwrap().key, "check");
        assert!(
            take_for(&mut conn, &check, After::default())
                .await
                .unwrap()
                .is_none(),
            "no other check waits"
        );
        // By number: the research, ahead of the learning.
        let research = by_key(&mut conn, "research").await.unwrap().unwrap();
        let chosen = Taker {
            job: Some(research.id),
            ..claude()
        };
        let taken = take_for(&mut conn, &chosen, After::default())
            .await
            .unwrap();
        assert_eq!(taken.unwrap().key, "research");
        assert!(
            take_for(&mut conn, &chosen, After::default())
                .await
                .unwrap()
                .is_none(),
            "taken already"
        );
    }

    #[tokio::test]
    async fn a_job_set_aside_waits_for_another_session_and_keeps_its_material() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let made = New {
            material: r#"{"part":"<part>Exit 1</part>"}"#.into(),
            opened: None,
            ..new("check", 2)
        };
        add(&mut conn, &made).await.unwrap();
        let one = Taker {
            session: Some("one"),
            ..claude()
        };
        let two = Taker {
            session: Some("two"),
            ..claude()
        };
        let taken = take_for(&mut conn, &one, After::default())
            .await
            .unwrap()
            .unwrap();
        assert!(
            set_aside(&mut conn, taken.id, &one, "It needs a build I can't run.")
                .await
                .unwrap()
        );
        // Waiting again, but not for the session that set it aside, nor for
        // an agent doing jobs as they come.
        assert_eq!(waiting(&mut conn).await.unwrap(), 1);
        assert_eq!(waiting_as_they_come(&mut conn).await.unwrap(), 0);
        assert!(
            take_for(&mut conn, &one, After::default())
                .await
                .unwrap()
                .is_none()
        );
        // Another session takes it, as it was made, with why.
        let again = take_for(&mut conn, &two, After::default())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(again.material, made.material);
        assert_eq!(
            again.aside_why.as_deref(),
            Some("It needs a build I can't run.")
        );
        // Set aside again, the first may still choose it by its number.
        set_aside(&mut conn, again.id, &two, "Same.").await.unwrap();
        let chosen = Taker {
            job: Some(again.id),
            ..one
        };
        assert!(
            take_for(&mut conn, &chosen, After::default())
                .await
                .unwrap()
                .is_some()
        );
        // Answered, it can't be set aside.
        answer(&mut conn, again.id, "{}", None, "claude-code")
            .await
            .unwrap();
        assert!(!set_aside(&mut conn, again.id, &one, "Late.").await.unwrap());
    }
}
