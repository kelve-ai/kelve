//! What's kept for an agent that can't be given text at the moment
//! (Antigravity), until its next call to its model. Kept a day.

use crate::{Conn, Result, now};

/// Keeps what kelve has for an agent until it next calls its model.
pub async fn hold_for(conn: &mut Conn, session: &str, text: &str) -> Result<()> {
    sqlx::query("insert into held_for_agent (session, text, at) values (?, ?, ?)")
        .bind(session)
        .bind(text)
        .bind(now())
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// What was kept for an agent, oldest first, now given: kept no longer.
pub async fn take_held(conn: &mut Conn, session: &str) -> Result<Vec<String>> {
    let texts: Vec<String> =
        sqlx::query_scalar("select text from held_for_agent where session = ? order by id")
            .bind(session)
            .fetch_all(&mut *conn)
            .await?;
    sqlx::query("delete from held_for_agent where session = ?")
        .bind(session)
        .execute(&mut *conn)
        .await?;
    Ok(texts)
}

/// How long what's kept for an agent is kept: a day.
pub async fn sweep(conn: &mut Conn) -> Result<()> {
    const DAY: i64 = 24 * 60 * 60 * 1000;
    sqlx::query("delete from held_for_agent where at < ?")
        .bind(now() - DAY)
        .execute(&mut *conn)
        .await?;
    Ok(())
}
