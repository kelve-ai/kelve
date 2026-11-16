//! The person's persona: its name, its character as they wrote it, its
//! look, and what each session of their agent was given of it, for the
//! stage and for the log. Its lines
//! are in `lines`. Private: nothing here leaves the person's computer.

use kelve_core::character::{Compiled, Look};
use kelve_core::moments::Moment;
use kelve_core::persona::{CHARACTER, Form, Had, Past};

use crate::{Conn, Result, now};

/// The persona as it's kept: its name, its character as written and when,
/// and its look, as drawn from what they described.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Persona {
    pub name: String,
    pub character: String,
    pub character_at: Option<i64>,
    /// The character as kelve's model compiled it, from what they wrote.
    pub compiled: Option<Compiled>,
    pub look_described: String,
    pub look: Option<Look>,
}

/// The persona's row: its name, character and when, the character
/// compiled, and its look and what was described.
type Row = (
    String,
    String,
    Option<i64>,
    Option<String>,
    String,
    Option<String>,
);

/// The persona: with no name until the person gives it one.
pub async fn get(conn: &mut Conn) -> Result<Persona> {
    let row: Option<Row> = sqlx::query_as(
        "select name, character, character_at, compiled, look_described, look
           from persona where id = 1",
    )
    .fetch_optional(&mut *conn)
    .await?;
    Ok(match row {
        Some((name, character, character_at, compiled, look_described, look)) => Persona {
            name,
            character,
            character_at,
            compiled: compiled.and_then(|c| serde_json::from_str(&c).ok()),
            look_described,
            look: look.and_then(|l| serde_json::from_str(&l).ok()),
        },
        None => Persona::default(),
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

/// Keeps the character as kelve's model compiled it: none once they've
/// written nothing.
pub async fn set_compiled(conn: &mut Conn, compiled: Option<&Compiled>) -> Result<()> {
    row(conn).await?;
    sqlx::query("update persona set compiled = ?, compiled_at = ? where id = 1")
        .bind(compiled.map(|c| serde_json::to_string(c).unwrap_or_default()))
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

/// That an agent of a session, or one of its subagents, was given a line,
/// or a piece of the character (line 0), at a moment and in a form: in the
/// repository at `root` when it was in one, after `calls` of that agent's
/// tool calls, and at the call named.
#[derive(Clone, Copy, Debug)]
pub struct Gift<'a> {
    pub session: &'a str,
    /// The subagent, by the agent's id for it; empty for the agent itself.
    pub subagent: &'a str,
    pub line: i64,
    pub moment: Moment,
    pub form: Form,
    pub root: Option<&'a str>,
    pub calls: i64,
    pub call: Option<&'a str>,
    /// Counted as given to the person's agent: not in a run of Try it.
    pub counted: bool,
}

/// Keeps a gift, and counts a line as given.
pub async fn give(conn: &mut Conn, g: &Gift<'_>) -> Result<()> {
    let line = (g.line != CHARACTER).then_some(g.line);
    sqlx::query(
        "insert into given (session, subagent, line, moment, form, at, root, calls, call)
         values (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(g.session)
    .bind(g.subagent)
    .bind(line)
    .bind(g.moment.name())
    .bind(g.form.name())
    .bind(now())
    .bind(g.root.filter(|r| !r.is_empty()))
    .bind(g.calls)
    .bind(g.call)
    .execute(&mut *conn)
    .await?;
    if let Some(line) = line.filter(|_| g.counted) {
        crate::lines::counted(conn, &[line]).await?;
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

/// What an agent of a session (`subagent` empty), or one of its subagents,
/// has had of the persona, as the stage reads it: each line it was given,
/// and each piece of the character, at which moment, how, at which tool
/// call, and whether since its last compaction; how many tool calls the
/// session log has of it, all told and in the turn that began at `turn`;
/// the lines it was given between steps in that turn, and whether its end
/// was held; the lines the session's plans and questions were refused
/// with; and when kelve first saw the session.
pub async fn past(
    conn: &mut Conn,
    session: &str,
    subagent: &str,
    turn: crate::session_log::Turn,
) -> Result<Past> {
    /// A row of what was given: the line, at which moment, how, after how
    /// many calls, at which, and when.
    type Row = (Option<i64>, String, String, i64, Option<String>, i64);
    let rows: Vec<Row> = sqlx::query_as(
        "select line, moment, form, calls, call, at from given
          where session = ? and subagent = ? order by at, rowid",
    )
    .bind(session)
    .bind(subagent)
    .fetch_all(&mut *conn)
    .await?;
    let mut past = Past::default();
    for (line, moment, form, calls, call, at) in rows {
        if line.is_none() && moment == "compacted" {
            past.compacted();
            continue;
        }
        let (Some(moment), Some(form)) = (Moment::parse(&moment), Form::parse(&form)) else {
            continue;
        };
        let line = line.unwrap_or(CHARACTER);
        if at >= turn.at {
            match moment {
                Moment::BetweenSteps if line != CHARACTER => past.turn.steps += 1,
                Moment::AboutToFinish => past.turn.held = true,
                _ => {}
            }
        }
        past.had.push(Had {
            line,
            moment,
            form,
            calls,
            call,
            fresh: true,
        });
    }
    let by = (!subagent.is_empty()).then_some(subagent);
    past.calls = crate::session_log::calls(conn, session, by, 0).await?;
    past.turn.calls = crate::session_log::calls(conn, session, by, turn.seq).await?;
    past.refused = sqlx::query_scalar(
        "select distinct line from given
          where session = ? and (moment in ('plan', 'question') or form = 'refused') and line is not null",
    )
    .bind(session)
    .fetch_all(&mut *conn)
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

/// What a session was given, as the log shows it: each line, or a piece of
/// the character (`CHARACTER`), at which moment and in which form, to the
/// agent or which of its subagents (empty for the agent), when, after how
/// many of its tool calls and at which call, in order.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Gave {
    pub line: i64,
    pub moment: String,
    pub form: String,
    pub subagent: String,
    pub at: i64,
    pub calls: i64,
    pub call: Option<String>,
}

pub async fn given_to(conn: &mut Conn, session: &str) -> Result<Vec<Gave>> {
    Ok(sqlx::query_as(
        "select coalesce(line, 0) as line, moment, form, subagent, at, calls, call from given
          where session = ? and (line is not null or form != '')
          order by at, rowid",
    )
    .bind(session)
    .fetch_all(&mut *conn)
    .await?)
}

/// Keeps that an agent of a session (`subagent` empty), or one of its
/// subagents, compacted its conversation: what it was given before is
/// forgotten, and only by it.
pub async fn compacted(conn: &mut Conn, session: &str, subagent: &str) -> Result<()> {
    sqlx::query(
        "insert into given (session, subagent, line, moment, at) values (?, ?, null, 'compacted', ?)",
    )
    .bind(session)
    .bind(subagent)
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

    #[tokio::test]
    async fn the_persona_starts_with_no_name_and_keeps_its_character_and_look() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let p = get(&mut conn).await.unwrap();
        assert_eq!((p.name.as_str(), p.character.as_str()), ("", ""));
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
    async fn what_each_agent_was_given_is_counted_and_forgotten_after_its_compaction() {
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
        let turn = crate::session_log::Turn::default();
        assert_eq!(
            past(&mut conn, "s", "", turn).await.unwrap(),
            Past::default()
        );
        began(&mut conn, "s").await.unwrap();
        let tests = Moment::Run(kelve_core::command::Intent::Tests);
        let gift = |subagent, line, moment, form, calls, call| Gift {
            session: "s",
            subagent,
            line,
            moment,
            form,
            root: Some("/w"),
            calls,
            call,
            counted: true,
        };
        for g in [
            gift("", CHARACTER, Moment::SessionStart, Form::Core, 0, None),
            gift("", a, Moment::SessionStart, Form::Listed, 0, None),
            gift("", a, tests, Form::Whole, 4, Some("t4")),
            gift("sub", a, Moment::HandOff, Form::Listed, 0, None),
            gift("", a, Moment::Plan, Form::Whole, 5, None),
            gift(
                "",
                CHARACTER,
                Moment::AboutToFinish,
                Form::Key("always_says"),
                6,
                None,
            ),
        ] {
            give(&mut conn, &g).await.unwrap();
        }
        let p = past(&mut conn, "s", "", turn).await.unwrap();
        let gave = given_to(&mut conn, "s").await.unwrap();
        assert_eq!(
            gave.iter()
                .map(|g| (
                    g.line,
                    g.moment.as_str(),
                    g.form.as_str(),
                    g.subagent.as_str(),
                    g.call.as_deref()
                ))
                .collect::<Vec<_>>(),
            [
                (CHARACTER, "session_start", "core", "", None),
                (a, "session_start", "listed", "", None),
                (a, "run/tests", "whole", "", Some("t4")),
                (a, "hand_off", "listed", "sub", None),
                (a, "plan", "whole", "", None),
                (CHARACTER, "about_to_finish", "key/always_says", "", None),
            ],
            "what it was given, without when kelve first saw it"
        );
        assert!(p.since.is_some());
        assert_eq!(
            p.had
                .iter()
                .map(|h| (h.line, h.moment, h.form, h.calls, h.call.as_deref()))
                .collect::<Vec<_>>(),
            [
                (CHARACTER, Moment::SessionStart, Form::Core, 0, None),
                (a, Moment::SessionStart, Form::Listed, 0, None),
                (a, tests, Form::Whole, 4, Some("t4")),
                (a, Moment::Plan, Form::Whole, 5, None),
                (
                    CHARACTER,
                    Moment::AboutToFinish,
                    Form::Key("always_says"),
                    6,
                    None
                ),
            ]
        );
        assert_eq!(p.refused, [a]);
        assert!(p.turn.held, "its end was held");
        let l = crate::lines::one(&mut conn, a).await.unwrap().unwrap();
        assert_eq!(l.used.given, 4);
        assert!(l.used.last.is_some());
        // A subagent's compaction forgets only what it was given.
        let fresh = |p: &Past| p.had.iter().filter(|h| h.fresh).count();
        tokio::time::sleep(std::time::Duration::from_millis(3)).await;
        compacted(&mut conn, "s", "sub").await.unwrap();
        assert_eq!(fresh(&past(&mut conn, "s", "sub", turn).await.unwrap()), 0);
        assert_eq!(fresh(&past(&mut conn, "s", "", turn).await.unwrap()), 5);
        compacted(&mut conn, "s", "").await.unwrap();
        assert_eq!(fresh(&past(&mut conn, "s", "", turn).await.unwrap()), 0);
    }
}
