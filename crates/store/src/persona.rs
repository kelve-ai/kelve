//! The person's persona: its name, its character as they wrote it, its
//! look, and what each session of their agent was given of it, for the
//! stage and for the log. Its lines
//! are in `lines`. Private: nothing here leaves the person's computer.

use kelve_core::character::Look;
use kelve_core::persona::{CHARACTER, Had, Past, Way};

use crate::{Conn, Result, now};

/// The persona as it's kept: its name, its character as written and when,
/// and its look, as drawn from what they described.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Persona {
    pub name: String,
    pub character: String,
    pub character_at: Option<i64>,
    pub look_described: String,
    pub look: Option<Look>,
}

/// The persona's row: its name, character and when, and its look and what
/// was described.
type Row = (String, String, Option<i64>, String, Option<String>);

/// The persona, with the name it starts with until it's given another.
pub async fn get(conn: &mut Conn) -> Result<Persona> {
    let row: Option<Row> = sqlx::query_as(
        "select name, character, character_at, look_described, look from persona where id = 1",
    )
    .fetch_optional(&mut *conn)
    .await?;
    Ok(match row {
        Some((name, character, character_at, look_described, look)) => Persona {
            name,
            character,
            character_at,
            look_described,
            look: look.and_then(|l| serde_json::from_str(&l).ok()),
        },
        None => Persona {
            name: kelve_core::character::NAME.into(),
            ..Persona::default()
        },
    })
}

async fn row(conn: &mut Conn) -> Result<()> {
    sqlx::query("insert into persona (id) values (1) on conflict (id) do nothing")
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Keeps the name they gave it.
pub async fn set_name(conn: &mut Conn, name: &str) -> Result<()> {
    row(conn).await?;
    sqlx::query("update persona set name = ? where id = 1")
        .bind(name)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Keeps the character as they wrote it.
pub async fn set_character(conn: &mut Conn, text: &str) -> Result<()> {
    row(conn).await?;
    sqlx::query("update persona set character = ?, character_at = ? where id = 1")
        .bind(text)
        .bind(now())
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Keeps a look, and what they described: none for the look it starts
/// with.
pub async fn set_look(conn: &mut Conn, described: &str, look: Option<&Look>) -> Result<()> {
    row(conn).await?;
    sqlx::query("update persona set look_described = ?, look = ?, look_at = ? where id = 1")
        .bind(described)
        .bind(look.map(|l| serde_json::to_string(l).unwrap_or_default()))
        .bind(now())
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Whether there's anything to give: an active line, or a character.
pub async fn is_on(conn: &mut Conn) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "select exists (select 1 from lines where state = 'active')
             or exists (select 1 from persona where character != '')",
    )
    .fetch_one(&mut *conn)
    .await?)
}

/// Keeps that a session was given a line, or the character (line 0), at a
/// moment, in the repository at `root` when it was in one, after `calls`
/// tool calls and at the call named; and counts a line as given.
pub async fn give(
    conn: &mut Conn,
    session: &str,
    line: i64,
    moment: &str,
    root: Option<&str>,
    calls: i64,
    call: Option<&str>,
) -> Result<()> {
    let at = now();
    let (line, moment) = if line == CHARACTER {
        (None, "character")
    } else {
        (Some(line), moment)
    };
    sqlx::query(
        "insert into given (session, line, moment, at, root, calls, call)
         values (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(session)
    .bind(line)
    .bind(moment)
    .bind(at)
    .bind(root.filter(|r| !r.is_empty()))
    .bind(calls)
    .bind(call)
    .execute(&mut *conn)
    .await?;
    if let Some(line) = line {
        sqlx::query("update lines set given = given + 1, last_given = ? where id = ?")
            .bind(at)
            .bind(line)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// Keeps that kelve first saw a session now, when it hasn't been given
/// anything: a line made after is new to it.
pub async fn began(conn: &mut Conn, session: &str) -> Result<()> {
    sqlx::query("insert into given (session, line, moment, at) values (?, null, 'began', ?)")
        .bind(session)
        .bind(now())
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// What a session has had of the persona, as the stage reads it: each line
/// it was given, and the character, how, at which tool call, and whether
/// since its last compaction; how many tool calls its log has; and when
/// kelve first saw it, from its log or what it was given.
pub async fn past(conn: &mut Conn, session: &str) -> Result<Past> {
    let rows: Vec<(Option<i64>, String, i64, Option<String>)> = sqlx::query_as(
        "select line, moment, calls, call from given where session = ? order by at, rowid",
    )
    .bind(session)
    .fetch_all(&mut *conn)
    .await?;
    let mut past = Past::default();
    for (line, moment, calls, call) in rows {
        let had = |line, way| Had {
            line,
            way,
            calls,
            call: call.clone(),
            fresh: true,
        };
        match line {
            Some(line) => past
                .had
                .push(had(line, Way::parse(&moment).unwrap_or(Way::Start))),
            None if moment == "character" => past.had.push(had(CHARACTER, Way::Start)),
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
                              union all select at from given where session = ?1)",
    )
    .bind(session)
    .fetch_one(&mut *conn)
    .await?;
    Ok(past)
}

/// What a session was given, as the log shows it: each line, or the
/// character (`CHARACTER`), at which moment, when, after how many of its
/// tool calls and at which call, in order.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Gave {
    pub line: i64,
    pub moment: String,
    pub at: i64,
    pub calls: i64,
    pub call: Option<String>,
}

pub async fn given_to(conn: &mut Conn, session: &str) -> Result<Vec<Gave>> {
    Ok(sqlx::query_as(
        "select coalesce(line, 0) as line, moment, at, calls, call from given
          where session = ? and (line is not null or moment = 'character')
          order by at, rowid",
    )
    .bind(session)
    .fetch_all(&mut *conn)
    .await?)
}

/// Keeps that a session's agent compacted its conversation: what it was
/// given before is forgotten.
pub async fn compacted(conn: &mut Conn, session: &str) -> Result<()> {
    sqlx::query("insert into given (session, line, moment, at) values (?, null, 'compacted', ?)")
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
    use kelve_core::line::{Line, Parts};
    use kelve_core::persona::Given;

    #[tokio::test]
    async fn the_persona_starts_as_dot_and_keeps_its_character_and_look() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let p = get(&mut conn).await.unwrap();
        assert_eq!((p.name.as_str(), p.character.as_str()), ("Dot", ""));
        assert!(!is_on(&mut conn).await.unwrap());
        set_character(&mut conn, "voice: dry").await.unwrap();
        assert!(
            is_on(&mut conn).await.unwrap(),
            "a character alone is given"
        );
        let look = Look {
            rows: vec![".".repeat(11); 11],
            colours: vec!["#000000".into(); 3],
            eye_row: 4,
            eye_columns: vec![3, 7],
        };
        set_look(&mut conn, "a small red robot", Some(&look))
            .await
            .unwrap();
        set_name(&mut conn, "Pip").await.unwrap();
        let p = get(&mut conn).await.unwrap();
        assert_eq!(p.name, "Pip");
        assert_eq!(p.character, "voice: dry");
        assert!(p.character_at.is_some());
        assert_eq!(p.look, Some(look));
        assert_eq!(p.look_described, "a small red robot");
        set_look(&mut conn, "", None).await.unwrap();
        assert_eq!(get(&mut conn).await.unwrap().look, None, "put back");
    }

    #[tokio::test]
    async fn what_a_session_was_given_is_counted_and_forgotten_after_compaction() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let a = crate::lines::keep(
            &mut conn,
            &Line::new(&Parts {
                when: "a".into(),
                act: "b".into(),
                rather: "c".into(),
                ..Parts::default()
            }),
        )
        .await
        .unwrap();
        assert_eq!(past(&mut conn, "s").await.unwrap(), Past::default());
        began(&mut conn, "s").await.unwrap();
        give(&mut conn, "s", CHARACTER, "start", Some("/w"), 0, None)
            .await
            .unwrap();
        give(&mut conn, "s", a, "start", Some("/w/ledger"), 0, None)
            .await
            .unwrap();
        give(&mut conn, "s", a, "prompt", None, 4, Some("t4"))
            .await
            .unwrap();
        let gave = given_to(&mut conn, "s").await.unwrap();
        assert_eq!(
            gave.iter()
                .map(|g| (g.line, g.moment.as_str(), g.call.as_deref()))
                .collect::<Vec<_>>(),
            [
                (CHARACTER, "character", None),
                (a, "start", None),
                (a, "prompt", Some("t4"))
            ],
            "what it was given, without when kelve first saw it"
        );
        let p = past(&mut conn, "s").await.unwrap();
        assert!(p.since.is_some());
        assert_eq!(
            p.had
                .iter()
                .map(|h| (h.line, h.way, h.calls, h.call.as_deref()))
                .collect::<Vec<_>>(),
            [
                (CHARACTER, Way::Start, 0, None),
                (a, Way::Start, 0, None),
                (a, Way::Prompt, 4, Some("t4"))
            ]
        );
        assert!(p.given().contains(&Given {
            line: a,
            whole: true
        }));
        let l = crate::lines::one(&mut conn, a).await.unwrap().unwrap();
        assert_eq!(l.used.given, 2);
        assert!(l.used.last.is_some());
        tokio::time::sleep(std::time::Duration::from_millis(3)).await;
        compacted(&mut conn, "s").await.unwrap();
        assert!(past(&mut conn, "s").await.unwrap().given().is_empty());
    }
}
