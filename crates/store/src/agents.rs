//! The agents that have called kelve, with the model and plan each said it
//! runs on, for who's asking (`/api/me`).

use crate::{Conn, Result, now};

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

/// An agent that has called kelve.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct Agent {
    pub name: String,
    pub model: Option<String>,
    pub plan: Option<String>,
    pub first_seen_at: i64,
    pub last_seen_at: i64,
}

/// The agent seen most lately, if any.
pub async fn latest(conn: &mut Conn) -> Result<Option<Agent>> {
    Ok(sqlx::query_as(
        "select name, model, plan, first_seen_at, last_seen_at from agents order by last_seen_at desc limit 1",
    )
    .fetch_optional(&mut *conn)
    .await?)
}

/// The agents seen since a time, in milliseconds, the latest first.
pub async fn since(conn: &mut Conn, since: i64) -> Result<Vec<Agent>> {
    Ok(sqlx::query_as(
        "select name, model, plan, first_seen_at, last_seen_at from agents
          where last_seen_at >= ?1 order by last_seen_at desc",
    )
    .bind(since)
    .fetch_all(&mut *conn)
    .await?)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[tokio::test]
    async fn agents_are_remembered_with_their_models() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        assert!(seen(&mut conn, "codex", Some("gpt-6"), None).await.unwrap());
        assert!(!seen(&mut conn, "codex", None, Some("plus")).await.unwrap());
        let a = latest(&mut conn).await.unwrap().unwrap();
        assert_eq!(a.name, "codex");
        assert_eq!(a.model.as_deref(), Some("gpt-6"));
        assert_eq!(a.plan.as_deref(), Some("plus"));
        // Every agent seen lately, the latest first.
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        seen(&mut conn, "claude-code", None, None).await.unwrap();
        let names: Vec<String> = since(&mut conn, 0)
            .await
            .unwrap()
            .into_iter()
            .map(|a| a.name)
            .collect();
        assert_eq!(names, ["claude-code", "codex"]);
        assert!(since(&mut conn, now() + 1_000).await.unwrap().is_empty());
    }
}
