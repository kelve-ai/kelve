//! The person's persona: its records (`core::persona`), what each session
//! of their agent was given of them, and finding records by the words of
//! what the person asks (SQLite's FTS5). Private: nothing here leaves the
//! person's computer.

use kelve_core::persona::{Had, Past, Record, State, Used, Way};

use crate::{Conn, Result, now};

/// A record's row.
#[derive(Debug, Clone, sqlx::FromRow)]
struct Row {
    id: i64,
    said: String,
    rule: String,
    why: String,
    example: String,
    scope: String,
    triggers: String,
    situations: String,
    state: String,
    superseded_by: Option<i64>,
    state_at: Option<i64>,
    sent: i64,
    last_sent: Option<i64>,
    made: i64,
}

/// A record's columns, as `Row` reads them.
macro_rules! columns {
    () => {
        "id, said, rule, why, example, scope, triggers, situations, state, superseded_by,
         state_at, sent, last_sent, made"
    };
}

impl Row {
    fn record(self) -> Record {
        let state = match self.state.as_str() {
            "superseded" => State::Superseded {
                by: self.superseded_by.unwrap_or_default(),
                at: self.state_at.unwrap_or_default(),
            },
            "retired" => State::Retired {
                at: self.state_at.unwrap_or_default(),
            },
            _ => State::Active,
        };
        Record {
            id: self.id,
            said: self.said,
            rule: self.rule,
            why: self.why,
            example: self.example,
            scope: serde_json::from_str(&self.scope).unwrap_or_default(),
            triggers: serde_json::from_str(&self.triggers).unwrap_or_default(),
            situations: serde_json::from_str(&self.situations).unwrap_or_default(),
            state,
            used: Used {
                sent: self.sent,
                last: self.last_sent,
            },
            made: self.made,
        }
    }
}

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// Keeps a record, active: its id.
pub async fn keep(conn: &mut Conn, r: &Record) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into persona_records
           (said, rule, why, example, scope, triggers, situations, made)
         values (?, ?, ?, ?, ?, ?, ?, ?)
         returning id",
    )
    .bind(&r.said)
    .bind(&r.rule)
    .bind(&r.why)
    .bind(&r.example)
    .bind(json(&r.scope))
    .bind(json(&r.triggers))
    .bind(json(&r.situations))
    .bind(now())
    .fetch_one(&mut *conn)
    .await?)
}

/// One record.
pub async fn one(conn: &mut Conn, id: i64) -> Result<Option<Record>> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "select ",
        columns!(),
        " from persona_records where id = ?"
    ))
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row.map(Row::record))
}

/// The active records, the newest first.
pub async fn live(conn: &mut Conn) -> Result<Vec<Record>> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        columns!(),
        " from persona_records where state = 'active' order by id desc"
    ))
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(Row::record).collect())
}

/// Whether the persona has an active record: then the hook gives records.
pub async fn is_on(conn: &mut Conn) -> Result<bool> {
    Ok(
        sqlx::query_scalar("select exists (select 1 from persona_records where state = 'active')")
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// The live records whose rule, situations or reason share a word with
/// `text`, as SQLite's text search finds them, the best first: those the
/// floor is then applied to (`core::persona::choose`).
pub async fn search(conn: &mut Conn, text: &str) -> Result<Vec<i64>> {
    let words = kelve_core::persona::words(text);
    if words.is_empty() {
        return Ok(Vec::new());
    }
    // Each word as a prefix, quoted: what's asked is never the search's own
    // syntax.
    let query = words
        .iter()
        .map(|w| format!("\"{}\"*", w.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" OR ");
    Ok(sqlx::query_scalar(
        r#"select persona_text.rowid from persona_text
            join persona_records r on r.id = persona_text.rowid
           where persona_text match ?
             and r.state = 'active'
           order by bm25(persona_text)"#,
    )
    .bind(query)
    .fetch_all(&mut *conn)
    .await?)
}

/// Keeps that a session was given a record at a moment, in the repository
/// at `root` when it was in one, after `calls` tool calls and at the call
/// named, and counts it as sent.
pub async fn give(
    conn: &mut Conn,
    session: &str,
    record: i64,
    moment: &str,
    root: Option<&str>,
    calls: i64,
    call: Option<&str>,
) -> Result<()> {
    let at = now();
    sqlx::query(
        "insert into persona_given (session, record, moment, at, root, calls, call)
         values (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(session)
    .bind(record)
    .bind(moment)
    .bind(at)
    .bind(root.filter(|r| !r.is_empty()))
    .bind(calls)
    .bind(call)
    .execute(&mut *conn)
    .await?;
    sqlx::query("update persona_records set sent = sent + 1, last_sent = ? where id = ?")
        .bind(at)
        .bind(record)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Keeps that kelve first saw a session now, when it hasn't been given
/// anything: a rule made after is new to it.
pub async fn began(conn: &mut Conn, session: &str) -> Result<()> {
    sqlx::query(
        "insert into persona_given (session, record, moment, at) values (?, null, 'began', ?)",
    )
    .bind(session)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// What a session has had of the persona, as the stage reads it: each
/// record it was given, how, at which tool call, and whether since its last
/// compaction; how many tool calls its log has; and when kelve first saw
/// it, from its log or what it was given.
pub async fn past(conn: &mut Conn, session: &str) -> Result<Past> {
    let rows: Vec<(Option<i64>, String, i64, Option<String>)> = sqlx::query_as(
        "select record, moment, calls, call from persona_given
          where session = ? order by at, rowid",
    )
    .bind(session)
    .fetch_all(&mut *conn)
    .await?;
    let mut past = Past::default();
    for (record, moment, calls, call) in rows {
        match record {
            Some(record) => past.had.push(Had {
                record,
                way: Way::parse(&moment).unwrap_or(Way::Start),
                calls,
                call,
                fresh: true,
            }),
            None if moment == "compacted" => past.compacted(),
            None => {}
        }
    }
    past.calls = sqlx::query_scalar(
        "select count(*) from session_events where session = ? and kind = 'tool'",
    )
    .bind(session)
    .fetch_one(&mut *conn)
    .await?;
    past.since = sqlx::query_scalar(
        "select min(at) from (select at from session_events where session = ?1
                              union all select at from persona_given where session = ?1)",
    )
    .bind(session)
    .fetch_one(&mut *conn)
    .await?;
    Ok(past)
}

/// Keeps that a session's agent compacted its conversation: what it was
/// given before is forgotten.
pub async fn compacted(conn: &mut Conn, session: &str) -> Result<()> {
    sqlx::query(
        "insert into persona_given (session, record, moment, at) values (?, null, 'compacted', ?)",
    )
    .bind(session)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use kelve_core::persona::{Given, Scope};

    fn record(rule: &str, situation: &str) -> Record {
        Record {
            said: "always cargo add".into(),
            rule: rule.into(),
            why: "The lockfile drifted".into(),
            situations: vec![situation.into()],
            scope: Scope::Repository {
                root: "/w/ledger".into(),
            },
            ..Record::default()
        }
    }

    #[tokio::test]
    async fn fts5_is_compiled_in_and_finds_records_by_their_words() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let version: String = sqlx::query_scalar("select sqlite_version()")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
        let fts5: bool = sqlx::query_scalar("select sqlite_compileoption_used('ENABLE_FTS5')")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
        assert!(fts5, "SQLite {version} without FTS5");
        assert!(!is_on(&mut conn).await.unwrap(), "no records yet");
        let a = keep(
            &mut conn,
            &record(
                "They run cargo add for a dependency.",
                "Adding a dependency to a Rust crate",
            ),
        )
        .await
        .unwrap();
        let b = keep(
            &mut conn,
            &record("Tests sit beside the code.", "Writing tests for a module"),
        )
        .await
        .unwrap();
        assert!(is_on(&mut conn).await.unwrap());
        assert_eq!(
            search(&mut conn, "add the walkdir dependencies")
                .await
                .unwrap(),
            [a]
        );
        assert_eq!(search(&mut conn, "write a test").await.unwrap(), [b]);
        assert!(search(&mut conn, "\" OR * NEAR(").await.unwrap().is_empty());
        assert!(search(&mut conn, "").await.unwrap().is_empty());
        let live: Vec<i64> = live(&mut conn)
            .await
            .unwrap()
            .iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(live, [b, a]);
        // Retired, it's never given, nor found.
        sqlx::query("update persona_records set state = 'retired', state_at = 1 where id = ?")
            .bind(b)
            .execute(&mut *conn)
            .await
            .unwrap();
        assert_eq!(super::live(&mut conn).await.unwrap().len(), 1);
        assert!(search(&mut conn, "write a test").await.unwrap().is_empty());
        let retired = one(&mut conn, b).await.unwrap().unwrap();
        assert_eq!(retired.state, State::Retired { at: 1 });
    }

    #[tokio::test]
    async fn what_a_session_was_given_is_counted_and_forgotten_after_compaction() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let a = keep(&mut conn, &record("A.", "a")).await.unwrap();
        assert_eq!(past(&mut conn, "s").await.unwrap(), Past::default());
        began(&mut conn, "s").await.unwrap();
        give(&mut conn, "s", a, "start", Some("/w/ledger"), 0, None)
            .await
            .unwrap();
        give(&mut conn, "s", a, "prompt", None, 4, Some("t4"))
            .await
            .unwrap();
        let p = past(&mut conn, "s").await.unwrap();
        assert!(p.since.is_some());
        assert_eq!(
            p.had
                .iter()
                .map(|h| (h.way, h.calls, h.call.as_deref()))
                .collect::<Vec<_>>(),
            [(Way::Start, 0, None), (Way::Prompt, 4, Some("t4"))]
        );
        assert_eq!(
            p.given(),
            [
                Given {
                    record: a,
                    whole: false
                },
                Given {
                    record: a,
                    whole: true
                }
            ]
        );
        let r = one(&mut conn, a).await.unwrap().unwrap();
        assert_eq!(r.used.sent, 2);
        assert!(r.used.last.is_some());
        tokio::time::sleep(std::time::Duration::from_millis(3)).await;
        compacted(&mut conn, "s").await.unwrap();
        assert!(past(&mut conn, "s").await.unwrap().given().is_empty());
    }
}
