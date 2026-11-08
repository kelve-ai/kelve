//! The day's sitting (`core::sitting`): when each choice waiting in a debrief
//! was first offered, reached and came back, and each day's sitting ended.

use crate::{Conn, Result, now};

/// A choice as the sitting keeps it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Kept {
    pub debrief: i64,
    pub key: String,
    pub first_day: String,
    pub reached_at: Option<i64>,
    pub reached_day: Option<String>,
    pub back_day: Option<String>,
}

/// What's kept of the choices of some debriefs.
pub async fn kept(conn: &mut Conn, debriefs: &[i64]) -> Result<Vec<Kept>> {
    if debriefs.is_empty() {
        return Ok(Vec::new());
    }
    let ids = serde_json::to_string(debriefs).unwrap_or_else(|_| "[]".into());
    Ok(sqlx::query_as(
        "select debrief, key, first_day, reached_at, reached_day, back_day from sitting_choices
          where debrief in (select value from json_each(?))",
    )
    .bind(ids)
    .fetch_all(&mut *conn)
    .await?)
}

/// A choice was offered on `day`, unless it was before.
pub async fn offered(conn: &mut Conn, debrief: i64, key: &str, day: &str) -> Result<()> {
    sqlx::query(
        "insert into sitting_choices (debrief, key, first_day) values (?, ?, ?)
         on conflict (debrief, key) do nothing",
    )
    .bind(debrief)
    .bind(key)
    .bind(day)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The person went past a choice in the sitting on `day`: the first time
/// counts.
pub async fn reached(conn: &mut Conn, debrief: i64, key: &str, day: &str) -> Result<()> {
    sqlx::query(
        "insert into sitting_choices (debrief, key, first_day, reached_at, reached_day)
         values (?1, ?2, ?3, ?4, ?3)
         on conflict (debrief, key) do update set
           reached_at = coalesce(reached_at, excluded.reached_at),
           reached_day = coalesce(reached_day, excluded.reached_day)",
    )
    .bind(debrief)
    .bind(key)
    .bind(day)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A faded choice came back on `day`: it never comes back again.
pub async fn came_back(conn: &mut Conn, debrief: i64, key: &str, day: &str) -> Result<()> {
    sqlx::query(
        "update sitting_choices set back_day = ? where debrief = ? and key = ? and back_day is null",
    )
    .bind(day)
    .bind(debrief)
    .bind(key)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The person ended a day's sitting, sending these debriefs.
pub async fn end(conn: &mut Conn, day: &str, sent: &[i64]) -> Result<()> {
    sqlx::query(
        "insert into sittings (day, ended_at, sent) values (?, ?, ?)
         on conflict (day) do update set ended_at = excluded.ended_at,
           sent = (select json_group_array(value) from (
             select value from json_each(sittings.sent)
             union select value from json_each(excluded.sent)))",
    )
    .bind(day)
    .bind(now())
    .bind(serde_json::to_string(sent).unwrap_or_else(|_| "[]".into()))
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The debriefs a day's sitting sent, once it's ended.
pub async fn ended(conn: &mut Conn, day: &str) -> Result<Option<Vec<i64>>> {
    let sent: Option<String> = sqlx::query_scalar("select sent from sittings where day = ?")
        .bind(day)
        .fetch_optional(&mut *conn)
        .await?;
    Ok(sent.map(|s| serde_json::from_str(&s).unwrap_or_default()))
}

/// Whether the person has sent a debrief yet: before, it's their first day.
pub async fn any_sent(conn: &mut Conn) -> Result<bool> {
    Ok(
        sqlx::query_scalar::<_, i64>("select count(*) from debriefs where state = 'sent'")
            .fetch_one(&mut *conn)
            .await?
            > 0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_choice_keeps_when_it_was_first_offered_reached_and_came_back() {
        let pool = crate::memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let id: i64 = sqlx::query_scalar(
            "insert into debriefs (root, made_at, updated_at) values ('/w', 1, 1) returning id",
        )
        .fetch_one(&mut *conn)
        .await
        .expect("a debrief");
        offered(&mut conn, id, "approach:A", "2026-11-05")
            .await
            .expect("offered");
        offered(&mut conn, id, "approach:A", "2026-11-08")
            .await
            .expect("again");
        came_back(&mut conn, id, "approach:A", "2026-11-08")
            .await
            .expect("back");
        came_back(&mut conn, id, "approach:A", "2026-11-09")
            .await
            .expect("not again");
        reached(&mut conn, id, "approach:A", "2026-11-08")
            .await
            .expect("reached");
        reached(&mut conn, id, "approach:B", "2026-11-08")
            .await
            .expect("reached");
        let k = kept(&mut conn, &[id]).await.expect("kept");
        let a = k.iter().find(|k| k.key == "approach:A").expect("A");
        assert_eq!(a.first_day, "2026-11-05");
        assert_eq!(a.back_day.as_deref(), Some("2026-11-08"));
        assert_eq!(a.reached_day.as_deref(), Some("2026-11-08"));
        assert_eq!(k.len(), 2);

        assert_eq!(ended(&mut conn, "2026-11-08").await.expect("read"), None);
        end(&mut conn, "2026-11-08", &[id]).await.expect("ended");
        end(&mut conn, "2026-11-08", &[id, 7]).await.expect("again");
        let mut sent = ended(&mut conn, "2026-11-08")
            .await
            .expect("read")
            .expect("ended");
        sent.sort_unstable();
        let mut want = vec![id, 7];
        want.sort_unstable();
        assert_eq!(sent, want, "each once");
        assert!(!any_sent(&mut conn).await.expect("read"));
    }
}
