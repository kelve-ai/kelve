//! Teaching a skill a choice at a time: each choice's sheet, where it goes,
//! and what came of it, added or put off for the day.

use crate::{Conn, Result, now};

/// A choice's sheet: what goes into the skill, and where.
#[derive(Debug, Clone, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct Sheet {
    pub debrief: i64,
    pub key: String,
    pub markdown: String,
    pub section: String,
    pub heading: String,
}

/// The sheets of some debriefs.
pub async fn sheets(conn: &mut Conn, debriefs: &[i64]) -> Result<Vec<Sheet>> {
    if debriefs.is_empty() {
        return Ok(Vec::new());
    }
    let ids = serde_json::to_string(debriefs).unwrap_or_else(|_| "[]".into());
    Ok(sqlx::query_as(
        "select debrief, key, markdown, section, heading from notebook
          where debrief in (select value from json_each(?))",
    )
    .bind(ids)
    .fetch_all(&mut *conn)
    .await?)
}

/// Keeps a choice's sheet. Its title is the choice's, as the debrief's
/// notebook keeps it; an empty sheet with nothing chosen is kept as nothing.
pub async fn keep_sheet(conn: &mut Conn, title: &str, sheet: &Sheet) -> Result<()> {
    if sheet.markdown.trim().is_empty()
        && sheet.section.is_empty()
        && sheet.heading.trim().is_empty()
    {
        sqlx::query("delete from notebook where debrief = ? and key = ?")
            .bind(sheet.debrief)
            .bind(&sheet.key)
            .execute(&mut *conn)
            .await?;
        return Ok(());
    }
    sqlx::query(
        "insert into notebook (debrief, key, title, markdown, section, heading, updated_at)
         values (?, ?, ?, ?, ?, ?, ?)
         on conflict (debrief, key) do update set
           title = excluded.title, markdown = excluded.markdown, section = excluded.section,
           heading = excluded.heading, updated_at = excluded.updated_at",
    )
    .bind(sheet.debrief)
    .bind(&sheet.key)
    .bind(title)
    .bind(&sheet.markdown)
    .bind(&sheet.section)
    .bind(&sheet.heading)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// What came of a choice.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Done {
    pub debrief: i64,
    pub key: String,
    pub skill: String,
    /// `added` or `later`.
    pub how: String,
    pub edit: Option<i64>,
    pub at: i64,
    pub day: String,
}

/// What came of the choices of some debriefs.
pub async fn done(conn: &mut Conn, debriefs: &[i64]) -> Result<Vec<Done>> {
    if debriefs.is_empty() {
        return Ok(Vec::new());
    }
    let ids = serde_json::to_string(debriefs).unwrap_or_else(|_| "[]".into());
    Ok(sqlx::query_as(
        "select debrief, key, skill, how, edit, at, day from taught_choices
          where debrief in (select value from json_each(?))",
    )
    .bind(ids)
    .fetch_all(&mut *conn)
    .await?)
}

/// Every choice added since a time, the latest first: home's timeline.
pub async fn added_since(conn: &mut Conn, since: i64) -> Result<Vec<Done>> {
    Ok(sqlx::query_as(
        "select debrief, key, skill, how, edit, at, day from taught_choices
          where how = 'added' and at >= ? order by at desc",
    )
    .bind(since)
    .fetch_all(&mut *conn)
    .await?)
}

/// The first choice the person added to a skill, still there: their first
/// answer.
pub async fn first_added(conn: &mut Conn) -> Result<Option<Done>> {
    Ok(sqlx::query_as(
        "select debrief, key, skill, how, edit, at, day from taught_choices
          where how = 'added' order by at, rowid limit 1",
    )
    .fetch_optional(&mut *conn)
    .await?)
}

/// Says what came of a choice: added to a skill, with its edit, or put off.
pub async fn decide(
    conn: &mut Conn,
    debrief: i64,
    key: &str,
    skill: &str,
    how: &str,
    edit: Option<i64>,
    day: &str,
) -> Result<()> {
    sqlx::query(
        "insert into taught_choices (debrief, key, skill, how, edit, at, day) values (?, ?, ?, ?, ?, ?, ?)
         on conflict (debrief, key) do update set
           skill = excluded.skill, how = excluded.how, edit = excluded.edit, at = excluded.at, day = excluded.day",
    )
    .bind(debrief)
    .bind(key)
    .bind(skill)
    .bind(how)
    .bind(edit)
    .bind(now())
    .bind(day)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Forgets what came of the choice an edit added, as the edit is undone: the
/// choice waits again. The choice it was, by its debrief and key.
pub async fn undo(conn: &mut Conn, edit: i64) -> Result<Option<(i64, String)>> {
    Ok(
        sqlx::query_as("delete from taught_choices where edit = ? returning debrief, key")
            .bind(edit)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_sheet_and_what_came_of_it_are_kept() {
        let pool = crate::memory().await.expect("a store");
        let mut conn = pool.acquire().await.unwrap();
        let debrief: i64 = sqlx::query_scalar(
            "insert into debriefs (root, session, state, made_at, updated_at) values ('/p', 's', 'ready', 1, 1) returning id",
        )
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        let sheet = Sheet {
            debrief,
            key: "approach:By hand".into(),
            markdown: "Use std's `Mutex`.".into(),
            section: "watch".into(),
            heading: "Locks in async code".into(),
        };
        keep_sheet(&mut conn, "By hand", &sheet).await.unwrap();
        assert_eq!(
            sheets(&mut conn, &[debrief]).await.unwrap(),
            vec![sheet.clone()]
        );
        decide(
            &mut conn,
            debrief,
            &sheet.key,
            "rust",
            "added",
            Some(7),
            "2026-11-09",
        )
        .await
        .unwrap();
        let d = done(&mut conn, &[debrief]).await.unwrap();
        assert_eq!((d[0].how.as_str(), d[0].edit), ("added", Some(7)));
        assert_eq!(added_since(&mut conn, 0).await.unwrap().len(), 1);
        assert_eq!(
            first_added(&mut conn).await.unwrap().map(|d| d.skill),
            Some("rust".to_string())
        );
        assert_eq!(
            undo(&mut conn, 7).await.unwrap(),
            Some((debrief, sheet.key.clone()))
        );
        assert!(done(&mut conn, &[debrief]).await.unwrap().is_empty());
        keep_sheet(
            &mut conn,
            "By hand",
            &Sheet {
                debrief,
                key: sheet.key.clone(),
                ..Sheet::default()
            },
        )
        .await
        .unwrap();
        assert!(sheets(&mut conn, &[debrief]).await.unwrap().is_empty());
    }
}
