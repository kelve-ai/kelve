//! Background work: one row a job, claimed in one statement so workers
//! never take the same one, retried with a growing wait, and debounced by
//! key: one waiting job per key, its time moved on by each new request. A
//! job of kelve's model's can wait for a key (`for_key`): it isn't taken
//! until one is given (`key_given`).

use chrono::{DateTime, Utc};

use crate::{Conn, Result, ms, now};

/// How long a claimed job may run before another worker may take it.
const LEASE_MS: i64 = 15 * 60 * 1000;

/// The most times a job is tried before it's given up.
pub const MAX_ATTEMPTS: i64 = 6;

/// How long a job that gave up is kept, for anyone looking.
const KEEP_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub id: i64,
    pub kind: String,
    pub key: Option<String>,
    pub payload: serde_json::Value,
    pub attempts: i64,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    kind: String,
    key: Option<String>,
    payload: String,
    attempts: i64,
}

impl From<Row> for Job {
    fn from(r: Row) -> Self {
        Job {
            id: r.id,
            kind: r.kind,
            key: r.key,
            payload: serde_json::from_str(&r.payload).unwrap_or(serde_json::Value::Null),
            attempts: r.attempts,
        }
    }
}

/// Adds a job to run at `run_at`. With a key, a job already waiting under
/// it is moved to the new time instead (and given the new payload), so a
/// burst of requests makes one job. One running now runs again once it's
/// done.
pub async fn add(
    conn: &mut Conn,
    kind: &str,
    key: Option<&str>,
    payload: &serde_json::Value,
    run_at: DateTime<Utc>,
) -> Result<()> {
    sqlx::query(
        "insert into jobs (kind, key, payload, run_at) values (?1, ?2, ?3, ?4)
         on conflict (key) do update set
           payload = excluded.payload,
           run_at = case when jobs.locked_at is null then excluded.run_at else jobs.run_at end,
           again_at = case when jobs.locked_at is null then null else excluded.run_at end,
           attempts = case when jobs.locked_at is null then 0 else jobs.attempts end,
           last_error = case when jobs.locked_at is null then null else jobs.last_error end",
    )
    .bind(kind)
    .bind(key)
    .bind(payload.to_string())
    .bind(ms(run_at))
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Adds a job with a key only if none is waiting under it: the earlier
/// time stands. One under it that gave up is asked for afresh, so work a
/// blip stopped, the network gone for a while, starts again when it's next
/// asked for.
pub async fn add_once(
    conn: &mut Conn,
    kind: &str,
    key: &str,
    payload: &serde_json::Value,
    run_at: DateTime<Utc>,
) -> Result<()> {
    sqlx::query(
        "insert into jobs (kind, key, payload, run_at) values (?1, ?2, ?3, ?4)
         on conflict (key) do update set
           payload = excluded.payload, run_at = excluded.run_at, attempts = 0, last_error = null
         where jobs.attempts >= ?5 and jobs.locked_at is null",
    )
    .bind(kind)
    .bind(key)
    .bind(payload.to_string())
    .bind(ms(run_at))
    .bind(MAX_ATTEMPTS)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Claims the next job that's due, if any.
pub async fn claim(conn: &mut Conn) -> Result<Option<Job>> {
    let t = now();
    let row = sqlx::query_as::<_, Row>(
        "update jobs set locked_at = ?1, attempts = attempts + 1
         where id = (
           select id from jobs
           where run_at <= ?1
             and for_key = 0
             and (locked_at is null or locked_at < ?1 - ?2)
             and attempts < ?3
           order by run_at
           limit 1)
         returning id, kind, key, payload, attempts",
    )
    .bind(t)
    .bind(LEASE_MS)
    .bind(MAX_ATTEMPTS)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row.map(Job::from))
}

/// The job is done: it goes, unless it was asked for again while it ran.
pub async fn done(conn: &mut Conn, id: i64) -> Result<()> {
    // Deleted first: asked for again between the two, it's either gone,
    // and added afresh, or it's let go below. The other way round, it was
    // neither, and stayed taken until its lease ran out.
    sqlx::query("delete from jobs where id = ? and again_at is null and locked_at is not null")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "update jobs set run_at = again_at, again_at = null, locked_at = null, attempts = 0,
                         last_error = null
         where id = ? and again_at is not null",
    )
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The wait before trying again after `attempts` tries: e^attempts
/// seconds, at most about six hours.
fn backoff_ms(attempts: i64) -> i64 {
    let secs = (attempts.clamp(0, 10) as f64).exp();
    (secs * 1000.0) as i64
}

/// The job failed: tried again after a wait that grows with each attempt.
pub async fn failed(conn: &mut Conn, id: i64, error: &str) -> Result<()> {
    let attempts: Option<i64> = sqlx::query_scalar("select attempts from jobs where id = ?")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
    let Some(attempts) = attempts else {
        return Ok(());
    };
    sqlx::query("update jobs set locked_at = null, last_error = ?, run_at = ? where id = ?")
        .bind(error)
        .bind(now() + backoff_ms(attempts))
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Puts a job off until later, without counting it as a try: for work that
/// waits on the day's spending, or goes on in rounds. It went well, so
/// what failed before is forgotten.
pub async fn later(conn: &mut Conn, id: i64, run_at: DateTime<Utc>) -> Result<()> {
    sqlx::query(
        "update jobs set locked_at = null, attempts = 0, last_error = null,
                         run_at = min(?1, coalesce(again_at, ?1)), again_at = null
         where id = ?2",
    )
    .bind(ms(run_at))
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Adds a job of kelve's model's that waits for a key: under its key, one
/// waiting in place of any before, taken once a key is given.
pub async fn add_for_key(
    conn: &mut Conn,
    kind: &str,
    key: &str,
    payload: &serde_json::Value,
) -> Result<()> {
    sqlx::query(
        "insert into jobs (kind, key, payload, run_at, for_key) values (?1, ?2, ?3, ?4, 1)
         on conflict (key) do update set
           kind = excluded.kind, payload = excluded.payload, run_at = excluded.run_at,
           for_key = 1, attempts = 0, last_error = null
         where jobs.locked_at is null",
    )
    .bind(kind)
    .bind(key)
    .bind(payload.to_string())
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A job that found no key when it ran: it waits for one, not counted as a
/// try.
pub async fn wait_for_key(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query(
        "update jobs set locked_at = null, for_key = 1, again_at = null,
                         attempts = max(attempts - 1, 0)
          where id = ?",
    )
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A key was given: what waited for one is due now. How many.
pub async fn key_given(conn: &mut Conn) -> Result<u64> {
    let done = sqlx::query("update jobs set for_key = 0, run_at = ? where for_key = 1")
        .bind(now())
        .execute(&mut *conn)
        .await?;
    Ok(done.rows_affected())
}

/// How many jobs wait for a key.
pub async fn waiting_for_key(conn: &mut Conn) -> Result<i64> {
    Ok(
        sqlx::query_scalar("select count(*) from jobs where for_key = 1")
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// When the next job is due, for a worker deciding how long to sleep.
pub async fn next_due(conn: &mut Conn) -> Result<Option<DateTime<Utc>>> {
    let t: Option<i64> = sqlx::query_scalar(
        "select min(run_at) from jobs where locked_at is null and for_key = 0 and attempts < ?",
    )
    .bind(MAX_ATTEMPTS)
    .fetch_one(&mut *conn)
    .await?;
    Ok(t.map(crate::at))
}

pub async fn release_all(conn: &mut Conn) -> Result<()> {
    sqlx::query(
        "update jobs set locked_at = null, run_at = min(run_at, ?), again_at = null,
                         attempts = max(attempts - 1, 0)
          where locked_at is not null",
    )
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Jobs that gave up: kept for a day for anyone looking, then swept.
pub async fn sweep(conn: &mut Conn) -> Result<()> {
    sqlx::query("delete from jobs where attempts >= ? and coalesce(locked_at, run_at) < ?")
        .bind(MAX_ATTEMPTS)
        .bind(now() - KEEP_MS)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use crate::memory;

    #[test]
    fn the_wait_grows_and_stops_growing() {
        assert_eq!(backoff_ms(0), 1000);
        assert!(backoff_ms(3) > backoff_ms(2));
        assert_eq!(backoff_ms(20), backoff_ms(10));
    }

    #[tokio::test]
    async fn a_key_makes_one_job_and_a_failure_waits() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let later = Utc::now() + chrono::Duration::hours(1);
        add(
            &mut conn,
            "test",
            Some("k"),
            &serde_json::json!({"n": 1}),
            later,
        )
        .await
        .expect("added");
        add(
            &mut conn,
            "test",
            Some("k"),
            &serde_json::json!({"n": 2}),
            Utc::now() - chrono::Duration::seconds(1),
        )
        .await
        .expect("moved on");
        let count: i64 = sqlx::query_scalar("select count(*) from jobs")
            .fetch_one(&mut *conn)
            .await
            .expect("counted");
        assert_eq!(count, 1);
        let job = claim(&mut conn).await.expect("claimed").expect("due");
        assert_eq!(job.payload["n"], 2);
        assert!(
            claim(&mut conn).await.expect("claimed").is_none(),
            "taken once"
        );
        failed(&mut conn, job.id, "the model was busy")
            .await
            .expect("failed");
        let run_at: i64 = sqlx::query_scalar("select run_at from jobs where id = ?")
            .bind(job.id)
            .fetch_one(&mut *conn)
            .await
            .expect("read");
        assert!(run_at > now(), "it waits before trying again");
        assert!(next_due(&mut conn).await.expect("read").is_some());
    }

    #[tokio::test]
    async fn waiting_for_tomorrow_isnt_a_try() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        add(
            &mut conn,
            "test",
            None,
            &serde_json::json!({}),
            Utc::now() - chrono::Duration::seconds(1),
        )
        .await
        .expect("added");
        let job = claim(&mut conn).await.expect("claimed").expect("due");
        later(&mut conn, job.id, Utc::now() + chrono::Duration::hours(1))
            .await
            .expect("put off");
        let attempts: i64 = sqlx::query_scalar("select attempts from jobs where id = ?")
            .bind(job.id)
            .fetch_one(&mut *conn)
            .await
            .expect("read");
        assert_eq!(attempts, 0);
        sweep(&mut conn).await.expect("swept");
    }

    #[tokio::test]
    async fn a_job_waiting_for_a_key_runs_once_one_is_given() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let json = serde_json::json!({ "task": "a-late-fee" });
        add_for_key(&mut conn, "learn", "learn:a-late-fee", &json)
            .await
            .expect("added");
        add_for_key(&mut conn, "learn", "learn:a-late-fee", &json)
            .await
            .expect("once");
        assert_eq!(waiting_for_key(&mut conn).await.expect("read"), 1);
        assert!(claim(&mut conn).await.expect("read").is_none(), "it waits");
        assert!(next_due(&mut conn).await.expect("read").is_none());
        assert_eq!(key_given(&mut conn).await.expect("given"), 1);
        let job = claim(&mut conn).await.expect("claimed").expect("due");
        assert_eq!(job.kind, "learn");
        // Run with no key after all: it waits again, not counted.
        wait_for_key(&mut conn, job.id).await.expect("waits");
        assert!(claim(&mut conn).await.expect("read").is_none());
        key_given(&mut conn).await.expect("given");
        let again = claim(&mut conn).await.expect("claimed").expect("due");
        assert_eq!(again.attempts, 1);
    }

    #[tokio::test]
    async fn what_a_stopped_kelve_was_running_runs_again_at_once() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        add(
            &mut conn,
            "test",
            Some("k"),
            &serde_json::json!({}),
            Utc::now(),
        )
        .await
        .expect("added");
        claim(&mut conn).await.expect("claimed").expect("due");
        assert!(claim(&mut conn).await.expect("read").is_none(), "held");
        release_all(&mut conn).await.expect("released");
        let again = claim(&mut conn).await.expect("claimed").expect("due again");
        assert_eq!(again.attempts, 1, "not counted as a try");
    }

    #[tokio::test]
    async fn a_job_asked_for_again_as_it_finishes_is_never_left_taken() {
        // A store on disk, with connections of its own, as kelve's: the job
        // is finished on one while the agent's answer asks for it again on
        // another.
        let path = std::env::temp_dir()
            .join(format!("kelve-test-{}", uuid::Uuid::now_v7().simple()))
            .join("kelve.db");
        let pool = crate::open(&path).await.expect("a store");
        crate::migrate(&pool).await.expect("migrated");
        let json = serde_json::json!({});
        let past = Utc::now() - chrono::Duration::seconds(1);
        for _ in 0..200 {
            let mut one = pool.acquire().await.expect("a connection");
            let mut two = pool.acquire().await.expect("another");
            add(&mut one, "relate", Some("k"), &json, past)
                .await
                .expect("added");
            let job = claim(&mut one).await.expect("claimed").expect("due");
            let (finished, asked) = tokio::join!(
                done(&mut one, job.id),
                add(&mut two, "relate", Some("k"), &json, past)
            );
            finished.expect("done");
            asked.expect("asked again");
            let taken: i64 =
                sqlx::query_scalar("select count(*) from jobs where locked_at is not null")
                    .fetch_one(&mut *one)
                    .await
                    .expect("counted");
            assert_eq!(taken, 0, "the job was left taken");
            sqlx::query("delete from jobs")
                .execute(&mut *one)
                .await
                .expect("cleared");
        }
        drop(pool);
        let _ = std::fs::remove_dir_all(path.parent().expect("its folder"));
    }
}
