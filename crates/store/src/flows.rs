//! The sandbox, as it's kept: the person's flow for each task as last typed,
//! the agent's own for a task it wrote alone, each run that reached its
//! end and what was learnt from it, and what the agent says in each
//! episode. Private: nothing here leaves the person's computer.

use serde_json::Value;

use crate::{Conn, Result, now};

/// Whose flow: the person's, or the agent's own, written alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    You,
    Dot,
}

impl Whose {
    fn name(self) -> &'static str {
        match self {
            Whose::You => "you",
            Whose::Dot => "dot",
        }
    }
}

/// Keeps a flow for a task, as typed, in place of the last.
pub async fn put(conn: &mut Conn, task: &str, whose: Whose, text: &str) -> Result<()> {
    sqlx::query(
        "insert into flows (task, whose, text, at) values (?, ?, ?, ?)
         on conflict (task, whose) do update set text = excluded.text, at = excluded.at",
    )
    .bind(task)
    .bind(whose.name())
    .bind(text)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A task's flow, as last kept.
pub async fn get(conn: &mut Conn, task: &str, whose: Whose) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("select text from flows where task = ? and whose = ?")
            .bind(task)
            .bind(whose.name())
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// The person's flows, the latest first: how they word things.
pub async fn theirs(conn: &mut Conn) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar("select text from flows where whose = 'you' order by at desc")
            .fetch_all(&mut *conn)
            .await?,
    )
}

/// A run that reached its end.
#[derive(Clone, Debug, PartialEq)]
pub struct Finished {
    pub id: i64,
    pub task: String,
    pub flow: String,
    /// Its course and the run, as JSON (`core::world`).
    pub course: Value,
    pub run: Value,
    pub at: i64,
    /// When kelve's model learnt from it, and the partings, by number, it
    /// has still to learn from.
    pub learnt_at: Option<i64>,
    pub unlearnt: Vec<usize>,
}

type Row = (
    i64,
    String,
    String,
    String,
    String,
    i64,
    Option<i64>,
    String,
);

fn finished(r: Row) -> Finished {
    Finished {
        id: r.0,
        task: r.1,
        flow: r.2,
        course: serde_json::from_str(&r.3).unwrap_or(Value::Null),
        run: serde_json::from_str(&r.4).unwrap_or(Value::Null),
        at: r.5,
        learnt_at: r.6,
        unlearnt: serde_json::from_str(&r.7).unwrap_or_default(),
    }
}

/// Keeps a run that reached its end: its id.
pub async fn keep_run(
    conn: &mut Conn,
    task: &str,
    flow: &str,
    course: &Value,
    run: &Value,
) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into runs (task, flow, course, run, at) values (?, ?, ?, ?, ?) returning id",
    )
    .bind(task)
    .bind(flow)
    .bind(course.to_string())
    .bind(run.to_string())
    .bind(now())
    .fetch_one(&mut *conn)
    .await?)
}

/// The tasks with a run that reached its end.
pub async fn done_tasks(conn: &mut Conn) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar("select distinct task from runs order by task")
            .fetch_all(&mut *conn)
            .await?,
    )
}

/// A task's latest run that reached its end.
pub async fn latest_run(conn: &mut Conn, task: &str) -> Result<Option<Finished>> {
    let row: Option<Row> = sqlx::query_as(
        "select id, task, flow, course, run, at, learnt_at, unlearnt from runs
          where task = ? order by id desc limit 1",
    )
    .bind(task)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row.map(finished))
}

/// Keeps that kelve's model learnt from a run, and the partings it has
/// still to learn from: those whose lines failed its checks twice.
pub async fn learnt(conn: &mut Conn, run: i64, unlearnt: &[usize]) -> Result<()> {
    sqlx::query("update runs set learnt_at = ?, unlearnt = ? where id = ?")
        .bind(now())
        .bind(serde_json::to_string(unlearnt).unwrap_or_else(|_| "[]".into()))
        .bind(run)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Keeps what the agent says in an episode, for the character as it was.
pub async fn put_voice(
    conn: &mut Conn,
    episode: &str,
    lines: &Value,
    character_at: Option<i64>,
) -> Result<()> {
    sqlx::query(
        "insert into voices (episode, lines, character_at, at) values (?, ?, ?, ?)
         on conflict (episode) do update set
           lines = excluded.lines, character_at = excluded.character_at, at = excluded.at",
    )
    .bind(episode)
    .bind(lines.to_string())
    .bind(character_at)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// What the agent says in an episode, and the character it was for, when.
pub async fn voice(conn: &mut Conn, episode: &str) -> Result<Option<(Value, Option<i64>)>> {
    let row: Option<(String, Option<i64>)> =
        sqlx::query_as("select lines, character_at from voices where episode = ?")
            .bind(episode)
            .fetch_optional(&mut *conn)
            .await?;
    Ok(row.map(|(l, at)| (serde_json::from_str(&l).unwrap_or(Value::Null), at)))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn flows_runs_and_voices_are_kept() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        assert_eq!(
            get(&mut conn, "a-late-fee", Whose::You).await.unwrap(),
            None
        );
        put(&mut conn, "a-late-fee", Whose::You, "read terms.md")
            .await
            .unwrap();
        put(&mut conn, "a-late-fee", Whose::You, "read invoice.rs")
            .await
            .unwrap();
        put(&mut conn, "a-discount-code", Whose::Dot, "say: Done.")
            .await
            .unwrap();
        assert_eq!(
            get(&mut conn, "a-late-fee", Whose::You)
                .await
                .unwrap()
                .as_deref(),
            Some("read invoice.rs")
        );
        assert_eq!(theirs(&mut conn).await.unwrap(), ["read invoice.rs"]);
        assert!(latest_run(&mut conn, "a-late-fee").await.unwrap().is_none());
        let a = keep_run(
            &mut conn,
            "a-late-fee",
            "x",
            &json!({}),
            &json!({ "done": true }),
        )
        .await
        .unwrap();
        let b = keep_run(
            &mut conn,
            "a-late-fee",
            "y",
            &json!({ "stop": true }),
            &json!({}),
        )
        .await
        .unwrap();
        assert!(b > a);
        let got = latest_run(&mut conn, "a-late-fee").await.unwrap().unwrap();
        assert_eq!((got.id, got.flow.as_str(), got.learnt_at), (b, "y", None));
        assert_eq!(got.course, json!({ "stop": true }));
        learnt(&mut conn, b, &[3]).await.unwrap();
        let got = latest_run(&mut conn, "a-late-fee").await.unwrap().unwrap();
        assert!(got.learnt_at.is_some());
        assert_eq!(got.unlearnt, [3]);
        put_voice(
            &mut conn,
            "the-same-table",
            &json!({ "hello": "Right then." }),
            Some(4),
        )
        .await
        .unwrap();
        assert_eq!(
            voice(&mut conn, "the-same-table").await.unwrap(),
            Some((json!({ "hello": "Right then." }), Some(4)))
        );
    }
}
