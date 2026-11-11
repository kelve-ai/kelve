//! The person's personas and their records (`core::persona`), what each
//! session of their agent was given of them, and finding records by the
//! words of what the person asks (SQLite's FTS5). Private: nothing here
//! leaves the person's computer.

use kelve_core::persona::{
    Expansion, Given, Kind, Origin, Record, Scope, State, Triggers, Used, Whose,
};

use crate::{Conn, Result, now};

/// A persona, as it's kept.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Persona {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub on: bool,
    pub made: i64,
}

/// A record's row.
#[derive(Debug, Clone, sqlx::FromRow)]
struct Row {
    id: i64,
    persona: i64,
    said: String,
    about: String,
    rule: String,
    why: String,
    example: String,
    scope: String,
    triggers: String,
    situations: String,
    state: String,
    superseded_by: Option<i64>,
    state_at: Option<i64>,
    handover: Option<i64>,
    sent: i64,
    said_again: i64,
    last_sent: Option<i64>,
    made: i64,
    group: String,
    given_when: String,
    whose: String,
    expansion: String,
    decision: Option<i64>,
}

/// A record's columns, as `Row` reads them.
macro_rules! columns {
    () => {
        "id, persona, said, about, rule, why, example, scope, triggers, situations,
         state, superseded_by, state_at, handover, sent, said_again, last_sent, made,
         \"group\", given_when, whose, expansion, decision"
    };
}

impl Row {
    fn record(self) -> (i64, Record) {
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
        (
            self.persona,
            Record {
                id: self.id,
                said: self.said,
                about: serde_json::from_str(&self.about).unwrap_or_default(),
                rule: self.rule,
                why: self.why,
                example: self.example,
                scope: serde_json::from_str(&self.scope).unwrap_or_default(),
                triggers: serde_json::from_str(&self.triggers).unwrap_or_default(),
                situations: serde_json::from_str(&self.situations).unwrap_or_default(),
                state,
                used: Used {
                    sent: self.sent,
                    said_again: self.said_again,
                    last: self.last_sent,
                },
                origin: Origin {
                    handover: self.handover,
                    decision: self.decision,
                    at: self.made,
                },
                group: self.group,
                when: self.given_when,
                whose: Whose::parse(&self.whose),
                expansion: Expansion::parse(&self.expansion),
            },
        )
    }
}

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// The person's personas, the first made first.
pub async fn personas(conn: &mut Conn) -> Result<Vec<Persona>> {
    Ok(
        sqlx::query_as(r#"select id, name, kind, "on" as "on", made from personas order by id"#)
            .fetch_all(&mut *conn)
            .await?,
    )
}

/// Makes a persona.
pub async fn make(conn: &mut Conn, name: &str, kind: Kind, on: bool) -> Result<i64> {
    Ok(sqlx::query_scalar(
        r#"insert into personas (name, kind, "on", made) values (?, ?, ?, ?) returning id"#,
    )
    .bind(name)
    .bind(kind.name())
    .bind(on)
    .bind(now())
    .fetch_one(&mut *conn)
    .await?)
}

/// The person's work persona: the first, made, on, when there's none.
pub async fn work(conn: &mut Conn) -> Result<i64> {
    let had: Option<i64> =
        sqlx::query_scalar("select id from personas where kind = 'work' order by id limit 1")
            .fetch_optional(&mut *conn)
            .await?;
    match had {
        Some(id) => Ok(id),
        None => make(conn, "Work", Kind::Work, true).await,
    }
}

/// Turns a persona on or off.
pub async fn turn(conn: &mut Conn, persona: i64, on: bool) -> Result<()> {
    sqlx::query(r#"update personas set "on" = ? where id = ?"#)
        .bind(on)
        .bind(persona)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Keeps a record in a persona, active: its id.
pub async fn keep(conn: &mut Conn, persona: i64, r: &Record) -> Result<i64> {
    Ok(sqlx::query_scalar(
        r#"insert into persona_records
           (persona, said, about, rule, why, example, scope, triggers, situations, handover, made,
            "group", given_when, whose, expansion, decision)
         values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         returning id"#,
    )
    .bind(persona)
    .bind(&r.said)
    .bind(json(&r.about))
    .bind(&r.rule)
    .bind(&r.why)
    .bind(&r.example)
    .bind(json(&r.scope))
    .bind(json(&r.triggers))
    .bind(json(&r.situations))
    .bind(r.origin.handover)
    .bind(now())
    .bind(&r.group)
    .bind(&r.when)
    .bind(r.whose.name())
    .bind(r.expansion.name())
    .bind(r.origin.decision)
    .fetch_one(&mut *conn)
    .await?)
}

/// One record, with its persona.
pub async fn one(conn: &mut Conn, id: i64) -> Result<Option<(i64, Record)>> {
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

/// A persona's records, every state, the newest first.
pub async fn records(conn: &mut Conn, persona: i64) -> Result<Vec<Record>> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        columns!(),
        " from persona_records where persona = ? order by id desc"
    ))
    .bind(persona)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(|r| r.record().1).collect())
}

/// The active records of every persona that's on and the person's own:
/// never a placebo's.
pub async fn live(conn: &mut Conn) -> Result<Vec<Record>> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        columns!(),
        r#" from persona_records
            where state = 'active'
              and persona in (select id from personas where "on" = 1 and kind != 'placebo')
            order by id desc"#
    ))
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(|r| r.record().1).collect())
}

/// Whether a persona of the person's is on and has an active record: then
/// the hook gives records, not skills.
pub async fn is_on(conn: &mut Conn) -> Result<bool> {
    Ok(sqlx::query_scalar(
        r#"select exists (select 1 from persona_records
            where state = 'active'
              and persona in (select id from personas where "on" = 1 and kind != 'placebo'))"#,
    )
    .fetch_one(&mut *conn)
    .await?)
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
             and r.persona in (select id from personas where "on" = 1 and kind != 'placebo')
           order by bm25(persona_text)"#,
    )
    .bind(query)
    .fetch_all(&mut *conn)
    .await?)
}

/// Keeps that a session was given a record at a moment, in the repository
/// at `root` when it was in one, and counts it as sent.
pub async fn give(
    conn: &mut Conn,
    session: &str,
    record: i64,
    moment: &str,
    root: Option<&str>,
) -> Result<()> {
    let at = now();
    sqlx::query(
        "insert into persona_given (session, record, moment, at, root) values (?, ?, ?, ?, ?)",
    )
    .bind(session)
    .bind(record)
    .bind(moment)
    .bind(at)
    .bind(root.filter(|r| !r.is_empty()))
    .execute(&mut *conn)
    .await?;
    sqlx::query("update persona_records set sent = sent + 1, last_sent = ? where id = ?")
        .bind(at)
        .bind(record)
        .execute(&mut *conn)
        .await?;
    Ok(())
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

/// What a session was given since its last compaction.
pub async fn given(conn: &mut Conn, session: &str) -> Result<Vec<Given>> {
    let rows: Vec<(i64, String)> = sqlx::query_as(
        "select record, moment from persona_given
          where session = ?1 and record is not null
            and at >= coalesce((select max(at) from persona_given
                                 where session = ?1 and record is null), 0)",
    )
    .bind(session)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(record, moment)| Given {
            record,
            whole: matches!(moment.as_str(), "prompt" | "tool"),
        })
        .collect())
}

/// Every record a session was given, compactions or not.
pub async fn given_in(conn: &mut Conn, session: &str) -> Result<Vec<Record>> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        columns!(),
        " from persona_records
          where id in (select record from persona_given where session = ? and record is not null)
          order by id"
    ))
    .bind(session)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(|r| r.record().1).collect())
}

/// Counts that the person had to say a record again.
pub async fn said_again(conn: &mut Conn, record: i64) -> Result<()> {
    sqlx::query("update persona_records set said_again = said_again + 1 where id = ?")
        .bind(record)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Retires an active record: it's kept, and never given again.
pub async fn retire(conn: &mut Conn, record: i64) -> Result<bool> {
    let done = sqlx::query(
        "update persona_records set state = 'retired', state_at = ? where id = ? and state = 'active'",
    )
    .bind(now())
    .bind(record)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// The person's rewording of an active record: a new record with their
/// rule, in their words, the old one superseded by it, kept as it was. The
/// new one rests on what the old one did, and is found as the old one was
/// until kelve's model writes how it's found again (`waiting`). The new
/// one's id, or None when the record isn't active.
pub async fn reword(conn: &mut Conn, record: i64, rule: &str) -> Result<Option<i64>> {
    let Some((persona, mut r)) = one(conn, record).await? else {
        return Ok(None);
    };
    if r.state != State::Active {
        return Ok(None);
    }
    r.rule = rule.to_string();
    r.whose = Whose::Person;
    r.expansion = Expansion::Waiting;
    let new = keep(conn, persona, &r).await?;
    sqlx::query("insert or ignore into persona_rests (record, input) select ?, input from persona_rests where record = ?")
        .bind(new)
        .bind(record)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "update persona_records set state = 'superseded', superseded_by = ?, state_at = ? where id = ?",
    )
    .bind(new)
    .bind(now())
    .bind(record)
    .execute(&mut *conn)
    .await?;
    Ok(Some(new))
}

/// Widens or narrows where a record applies.
pub async fn set_scope(conn: &mut Conn, record: i64, scope: &Scope) -> Result<bool> {
    let done = sqlx::query("update persona_records set scope = ? where id = ?")
        .bind(json(scope))
        .bind(record)
        .execute(&mut *conn)
        .await?;
    Ok(done.rows_affected() == 1)
}

// ---------------------------------------------------------------- personas

/// The persona records are kept in now: the person's own that's on, else
/// their work persona, made the first time.
pub async fn current(conn: &mut Conn) -> Result<i64> {
    let on: Option<i64> = sqlx::query_scalar(
        r#"select id from personas where "on" = 1 and kind != 'placebo' order by id limit 1"#,
    )
    .fetch_optional(&mut *conn)
    .await?;
    match on {
        Some(id) => Ok(id),
        None => work(conn).await,
    }
}

/// Turns one of the person's personas on, and their others off: one is on
/// at a time. A placebo is never theirs to turn on. Whether it was there.
pub async fn only_on(conn: &mut Conn, persona: i64) -> Result<bool> {
    let done = sqlx::query(
        r#"update personas set "on" = (id = ?1) where kind != 'placebo'
            and exists (select 1 from personas where id = ?1 and kind != 'placebo')"#,
    )
    .bind(persona)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Renames a persona. Whether it was there.
pub async fn rename(conn: &mut Conn, persona: i64, name: &str) -> Result<bool> {
    let done = sqlx::query("update personas set name = ? where id = ? and kind != 'placebo'")
        .bind(name)
        .bind(persona)
        .execute(&mut *conn)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// The repositories a persona's records were given in, the latest first.
pub async fn given_where(conn: &mut Conn, persona: i64) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "select g.root from persona_given g join persona_records r on r.id = g.record
          where r.persona = ? and g.root is not null
          group by g.root order by max(g.at) desc",
    )
    .bind(persona)
    .fetch_all(&mut *conn)
    .await?)
}

/// The repository the person's agent was last given a record in.
pub async fn last_root(conn: &mut Conn) -> Result<Option<String>> {
    Ok(sqlx::query_scalar(
        "select root from persona_given where root is not null order by at desc limit 1",
    )
    .fetch_optional(&mut *conn)
    .await?)
}

/// How many active records a persona has.
pub async fn active_count(conn: &mut Conn, persona: i64) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "select count(*) from persona_records where persona = ? and state = 'active'",
    )
    .bind(persona)
    .fetch_one(&mut *conn)
    .await?)
}

/// The groups a persona's active records are under, the most used first.
pub async fn groups(conn: &mut Conn, persona: i64) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        r#"select "group" from persona_records
            where persona = ? and state = 'active' and "group" != ''
            group by "group" order by count(*) desc, min(id)"#,
    )
    .bind(persona)
    .fetch_all(&mut *conn)
    .await?)
}

/// A persona's active records, the newest first.
pub async fn active_in(conn: &mut Conn, persona: i64) -> Result<Vec<Record>> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        columns!(),
        " from persona_records where persona = ? and state = 'active' order by id desc"
    ))
    .bind(persona)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(|r| r.record().1).collect())
}

/// Writes how an active record is found and grouped again, from kelve's
/// model, its rule and reason untouched. Whether it was still active.
pub async fn found(
    conn: &mut Conn,
    record: i64,
    when: &str,
    group: &str,
    triggers: &Triggers,
    situations: &[String],
) -> Result<bool> {
    let done = sqlx::query(
        r#"update persona_records set given_when = ?, "group" = ?, triggers = ?, situations = ?,
                expansion = 'done'
          where id = ? and state = 'active'"#,
    )
    .bind(when)
    .bind(group)
    .bind(json(triggers))
    .bind(json(&situations))
    .bind(record)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Marks how far kelve's model has got with a record.
pub async fn expansion(conn: &mut Conn, record: i64, e: Expansion) -> Result<()> {
    sqlx::query("update persona_records set expansion = ? where id = ?")
        .bind(e.name())
        .bind(record)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------- inputs

/// One of the person's answers, corrections or own lines, as kept.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Input {
    pub id: i64,
    pub persona: i64,
    pub said: String,
    /// What it was about, as JSON (`core::expand::Work`).
    pub work: String,
    pub handover: Option<i64>,
    pub decision: Option<i64>,
    /// The rule the person wrote or changed, when it's one.
    pub rule: Option<i64>,
    /// `waiting`, `kept` or `plain`.
    pub state: String,
    pub brought: Option<String>,
    pub made: i64,
    pub done: Option<i64>,
}

const INPUT: &str = "id, persona, said, work, handover, decision, rule, state, brought, made, done";

/// An input to keep.
#[derive(Debug, Clone, Default)]
pub struct NewInput<'a> {
    pub persona: i64,
    pub said: &'a str,
    pub work: &'a str,
    pub handover: Option<i64>,
    pub decision: Option<i64>,
    pub rule: Option<i64>,
    pub brought: Option<&'a str>,
}

/// Keeps an input, waiting for kelve's model: its id, or None when what it
/// was brought from was brought already.
pub async fn input(conn: &mut Conn, i: &NewInput<'_>) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar(
        "insert into persona_inputs (persona, said, work, handover, decision, rule, brought, made)
         values (?, ?, ?, ?, ?, ?, ?, ?)
         on conflict (brought) do nothing
         returning id",
    )
    .bind(i.persona)
    .bind(i.said)
    .bind(i.work)
    .bind(i.handover)
    .bind(i.decision)
    .bind(i.rule)
    .bind(i.brought)
    .bind(now())
    .fetch_optional(&mut *conn)
    .await?)
}

/// One input.
pub async fn get_input(conn: &mut Conn, id: i64) -> Result<Option<Input>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select {INPUT} from persona_inputs where id = ?"
    )))
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?)
}

/// Says what came of an input: `kept` or `plain`.
pub async fn input_done(conn: &mut Conn, id: i64, state: &str) -> Result<()> {
    sqlx::query("update persona_inputs set state = ?, done = ? where id = ?")
        .bind(state)
        .bind(now())
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Keeps that a record rests on an input.
pub async fn rest(conn: &mut Conn, record: i64, input: i64) -> Result<()> {
    sqlx::query("insert or ignore into persona_rests (record, input) values (?, ?)")
        .bind(record)
        .bind(input)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The inputs a record rests on, the first first.
pub async fn inputs_of(conn: &mut Conn, record: i64) -> Result<Vec<Input>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select {INPUT} from persona_inputs
          where id in (select input from persona_rests where record = ?) order by id"
    )))
    .bind(record)
    .fetch_all(&mut *conn)
    .await?)
}

/// A persona's answers still waiting for kelve's model, that aren't a
/// rule of the person's being found again.
pub async fn inputs_waiting(conn: &mut Conn, persona: i64) -> Result<Vec<Input>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select {INPUT} from persona_inputs
          where persona = ? and state = 'waiting' and rule is null order by id"
    )))
    .bind(persona)
    .fetch_all(&mut *conn)
    .await?)
}

/// Whether something was brought over already.
pub async fn brought(conn: &mut Conn, what: &str) -> Result<bool> {
    Ok(
        sqlx::query_scalar("select exists (select 1 from persona_inputs where brought = ?)")
            .bind(what)
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// What the agent decided, and the work handed over, that the person's
/// answer under this part's heading was about, when their answer to a
/// debrief's question became the part (`notebook`).
pub async fn decided_of_part(
    conn: &mut Conn,
    heading: &str,
) -> Result<Option<(String, Option<i64>)>> {
    Ok(sqlx::query_as(
        "select n.title, d.handover from notebook n join debriefs d on d.id = n.debrief
          where n.heading = ? and n.title != '' order by n.updated_at desc limit 1",
    )
    .bind(heading)
    .fetch_optional(&mut *conn)
    .await?)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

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
        assert!(!is_on(&mut conn).await.unwrap(), "no persona yet");
        let work = work(&mut conn).await.unwrap();
        assert_eq!(super::work(&mut conn).await.unwrap(), work, "made once");
        let a = keep(
            &mut conn,
            work,
            &record(
                "They run cargo add for a dependency.",
                "Adding a dependency to a Rust crate",
            ),
        )
        .await
        .unwrap();
        let b = keep(
            &mut conn,
            work,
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
        // Reworded: a new record, the old kept, superseded; found by its
        // new words only.
        let c = reword(
            &mut conn,
            a,
            "They add crates with cargo add, never by hand.",
        )
        .await
        .unwrap()
        .unwrap();
        let (_, old) = one(&mut conn, a).await.unwrap().unwrap();
        assert!(matches!(old.state, State::Superseded { by, .. } if by == c));
        assert_eq!(old.rule, "They run cargo add for a dependency.");
        assert_eq!(reword(&mut conn, a, "x").await.unwrap(), None);
        assert_eq!(search(&mut conn, "crates by hand").await.unwrap(), [c]);
        // Retired, never live; a placebo's or one turned off, never live.
        assert!(retire(&mut conn, b).await.unwrap());
        assert!(!retire(&mut conn, b).await.unwrap());
        let live: Vec<i64> = super::live(&mut conn)
            .await
            .unwrap()
            .iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(live, [c]);
        let placebo = make(&mut conn, "Someone else", Kind::Placebo, true)
            .await
            .unwrap();
        keep(
            &mut conn,
            placebo,
            &record("Placebo rule.", "Writing tests"),
        )
        .await
        .unwrap();
        assert_eq!(super::live(&mut conn).await.unwrap().len(), 1);
        assert!(search(&mut conn, "placebo tests").await.unwrap().is_empty());
        turn(&mut conn, work, false).await.unwrap();
        assert!(!is_on(&mut conn).await.unwrap());
        assert!(super::live(&mut conn).await.unwrap().is_empty());
        assert_eq!(records(&mut conn, work).await.unwrap().len(), 3);
        assert_eq!(personas(&mut conn).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn what_a_session_was_given_is_counted_and_forgotten_after_compaction() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let work = work(&mut conn).await.unwrap();
        let a = keep(&mut conn, work, &record("A.", "a")).await.unwrap();
        give(&mut conn, "s", a, "start", Some("/w/ledger"))
            .await
            .unwrap();
        give(&mut conn, "s", a, "prompt", None).await.unwrap();
        assert_eq!(
            given(&mut conn, "s").await.unwrap(),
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
        assert!(given(&mut conn, "t").await.unwrap().is_empty());
        let (_, r) = one(&mut conn, a).await.unwrap().unwrap();
        assert_eq!(r.used.sent, 2);
        assert!(r.used.last.is_some());
        tokio::time::sleep(std::time::Duration::from_millis(3)).await;
        compacted(&mut conn, "s").await.unwrap();
        assert!(given(&mut conn, "s").await.unwrap().is_empty());
        assert_eq!(given_in(&mut conn, "s").await.unwrap().len(), 1);
        said_again(&mut conn, a).await.unwrap();
        let (_, r) = one(&mut conn, a).await.unwrap().unwrap();
        assert_eq!(r.used.said_again, 1);
        assert!(set_scope(&mut conn, a, &Scope::Everywhere).await.unwrap());
        assert_eq!(
            one(&mut conn, a).await.unwrap().unwrap().1.scope,
            Scope::Everywhere
        );
    }
}
