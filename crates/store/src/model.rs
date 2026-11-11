//! kelve's own model: what each call cost, and the kinds of job it does
//! (`server::model`).

use crate::{Conn, Result, now};

/// A call to kelve's model, as it's kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Used<'a> {
    pub kind: &'a str,
    pub provider: &'a str,
    pub model: &'a str,
    pub tokens_in: i64,
    pub tokens_out: i64,
    pub cached_in: i64,
}

/// Keeps what a call cost.
pub async fn used(conn: &mut Conn, used: &Used<'_>) -> Result<()> {
    sqlx::query(
        "insert into model_usage (at, kind, provider, model, tokens_in, tokens_out, cached_in)
         values (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )
    .bind(now())
    .bind(used.kind)
    .bind(used.provider)
    .bind(used.model)
    .bind(used.tokens_in)
    .bind(used.tokens_out)
    .bind(used.cached_in)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Tokens in and out since a time (ms).
pub async fn used_since(conn: &mut Conn, since: i64) -> Result<(i64, i64)> {
    Ok(sqlx::query_as(
        "select coalesce(sum(tokens_in), 0), coalesce(sum(tokens_out), 0)
           from model_usage where at >= ?1",
    )
    .bind(since)
    .fetch_one(&mut *conn)
    .await?)
}

/// Makes these the kinds of job kelve's own model does: the agent no
/// longer sees them.
pub async fn set_own_kinds(conn: &mut Conn, kinds: &[&str]) -> Result<()> {
    sqlx::query("delete from own_kinds")
        .execute(&mut *conn)
        .await?;
    for kind in kinds {
        sqlx::query("insert or ignore into own_kinds (kind) values (?1)")
            .bind(kind)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// The kinds of job kelve's own model does.
pub async fn own_kinds(conn: &mut Conn) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar("select kind from own_kinds order by kind")
            .fetch_all(&mut *conn)
            .await?,
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    #[tokio::test]
    async fn calls_add_up_from_when_asked() {
        let pool = crate::memory().await.expect("opened");
        let mut conn = pool.acquire().await.expect("conn");
        let call = Used {
            kind: "decisions@1",
            provider: "anthropic",
            model: "claude-opus-5-5",
            tokens_in: 1_000,
            tokens_out: 200,
            cached_in: 800,
        };
        used(&mut conn, &call).await.expect("kept");
        used(&mut conn, &call).await.expect("kept");
        assert_eq!(
            used_since(&mut conn, 0).await.expect("summed"),
            (2_000, 400)
        );
        assert_eq!(
            used_since(&mut conn, now() + 1_000).await.expect("summed"),
            (0, 0)
        );
        set_own_kinds(&mut conn, &["b", "a", "a"])
            .await
            .expect("set");
        assert_eq!(own_kinds(&mut conn).await.expect("read"), ["a", "b"]);
        set_own_kinds(&mut conn, &[]).await.expect("set");
        assert!(own_kinds(&mut conn).await.expect("read").is_empty());
    }
}
