//! The sandbox, as it's kept: the person's flow for each task as last typed,
//! the agent's own for a task it wrote alone, and what was learnt from each
//! flow. Private: nothing here leaves
//! the person's computer.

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

/// Keeps what kelve's model learnt from a flow of a task.
pub async fn learnt(conn: &mut Conn, task: &str, flow: &str, learnt: &Value) -> Result<()> {
    sqlx::query(
        "insert into learnt (task, flow, learnt, at) values (?, ?, ?, ?)
         on conflict (task, flow) do update set learnt = excluded.learnt, at = excluded.at",
    )
    .bind(task)
    .bind(flow)
    .bind(learnt.to_string())
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// What was learnt from this very flow of a task, if it was learnt from:
/// the same flow teaches the same again.
pub async fn learnt_from(conn: &mut Conn, task: &str, flow: &str) -> Result<Option<Value>> {
    let learnt: Option<String> =
        sqlx::query_scalar("select learnt from learnt where task = ? and flow = ?")
            .bind(task)
            .bind(flow)
            .fetch_optional(&mut *conn)
            .await?;
    Ok(learnt.and_then(|l| serde_json::from_str(&l).ok()))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn flows_and_what_they_taught_are_kept() {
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
        // What a flow taught is kept by the flow.
        assert_eq!(
            learnt_from(&mut conn, "a-late-fee", "y").await.unwrap(),
            None
        );
        learnt(&mut conn, "a-late-fee", "y", &json!({ "lines": [] }))
            .await
            .unwrap();
        learnt(&mut conn, "a-late-fee", "y", &json!({ "lines": [1] }))
            .await
            .unwrap();
        assert_eq!(
            learnt_from(&mut conn, "a-late-fee", "y").await.unwrap(),
            Some(json!({ "lines": [1] }))
        );
        assert_eq!(
            learnt_from(&mut conn, "a-late-fee", "x").await.unwrap(),
            None
        );
    }
}
