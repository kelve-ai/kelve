//! The persona's lines (`core::line::Line`): kept, replaced, merged and
//! removed, never overwritten; given counts; and finding them by the words
//! of what the person asks (SQLite's FTS5). Private: nothing here leaves
//! the person's computer.

use kelve_core::line::{Line, Origin, Parts, State, Triggers, Used};
use kelve_core::matching::Owner;
use kelve_core::moments::Moment;

use crate::{Conn, Result, now};

/// A line's row.
#[derive(Debug, Clone, sqlx::FromRow)]
struct Row {
    id: i64,
    cue: String,
    act: String,
    rather: String,
    unless: String,
    reason: String,
    sentence: String,
    said: String,
    #[sqlx(rename = "trait")]
    trait_: String,
    area: String,
    origin: String,
    last: String,
    triggers: String,
    situations: String,
    moments: String,
    state: String,
    replaced_by: Option<i64>,
    state_at: Option<i64>,
    given: i64,
    last_given: Option<i64>,
    made: i64,
}

/// A line's columns, as `Row` reads them.
macro_rules! columns {
    () => {
        "id, cue, act, rather, unless, reason, sentence, said, trait, area, origin, last,
         triggers, situations, moments, state, replaced_by, state_at, given, last_given, made"
    };
}

impl Row {
    fn line(self) -> Line {
        let state = match self.state.as_str() {
            "replaced" => State::Replaced {
                by: self.replaced_by.unwrap_or_default(),
                at: self.state_at.unwrap_or_default(),
            },
            "removed" => State::Removed {
                at: self.state_at.unwrap_or_default(),
            },
            _ => State::Active,
        };
        Line {
            id: self.id,
            parts: Parts {
                when: self.cue,
                act: self.act,
                rather: self.rather,
                unless: self.unless,
                reason: self.reason,
            },
            sentence: self.sentence,
            said: serde_json::from_str(&self.said).unwrap_or_default(),
            trait_: self.trait_,
            area: self.area,
            origin: serde_json::from_str::<Origin>(&self.origin).unwrap_or_default(),
            last: self.last,
            triggers: serde_json::from_str::<Triggers>(&self.triggers).unwrap_or_default(),
            situations: serde_json::from_str(&self.situations).unwrap_or_default(),
            moments: serde_json::from_str(&self.moments).unwrap_or_default(),
            state,
            used: Used {
                given: self.given,
                last: self.last_given,
            },
            made: self.made,
        }
    }
}

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// Keeps a line, active, its sentence written from its parts, with its
/// sentence and situations to match on (`examples`): its id.
pub async fn keep(conn: &mut Conn, l: &Line) -> Result<i64> {
    let parts = l.parts.tidy();
    let id: i64 = sqlx::query_scalar(
        "insert into lines
           (cue, act, rather, unless, reason, sentence, said, trait, area, origin, last,
            triggers, situations, moments, made)
         values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         returning id",
    )
    .bind(&parts.when)
    .bind(&parts.act)
    .bind(&parts.rather)
    .bind(&parts.unless)
    .bind(&parts.reason)
    .bind(parts.sentence())
    .bind(json(&l.said))
    .bind(&l.trait_)
    .bind(&l.area)
    .bind(json(&l.origin))
    .bind(&l.last)
    .bind(json(&l.triggers))
    .bind(json(&l.situations))
    .bind(json(&l.moments))
    .bind(now())
    .fetch_one(&mut *conn)
    .await?;
    let sentence = parts.sentence();
    matched_on(conn, id, &sentence, &l.situations).await?;
    Ok(id)
}

/// Keeps a line's sentence and situations as what it's matched on by
/// meaning (`examples::situations`).
async fn matched_on(conn: &mut Conn, id: i64, sentence: &str, situations: &[String]) -> Result<()> {
    let texts: Vec<&str> = situations
        .iter()
        .map(String::as_str)
        .chain([sentence])
        .collect();
    crate::examples::situations(conn, &Owner::Line(id), &texts).await
}

/// Sets the moments a line is given at, and what finds it before a tool,
/// written from them (`core::moments::triggers`).
pub async fn at_moments(conn: &mut Conn, id: i64, moments: &[Moment]) -> Result<()> {
    sqlx::query("update lines set moments = ?, triggers = ? where id = ?")
        .bind(json(&moments))
        .bind(json(&kelve_core::moments::triggers(moments)))
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Keeps a line in place of another, in one go: the old one is kept,
/// marked replaced by the new. The new one's id.
pub async fn replace(conn: &mut Conn, old: i64, l: &Line) -> Result<i64> {
    let id = keep(conn, l).await?;
    sqlx::query(
        "update lines set state = 'replaced', replaced_by = ?, state_at = ?
          where id = ? and state = 'active'",
    )
    .bind(id)
    .bind(now())
    .bind(old)
    .execute(&mut *conn)
    .await?;
    Ok(id)
}

/// A line found to say the same again: it gains the new words, each once.
pub async fn merge(conn: &mut Conn, id: i64, said: &[String]) -> Result<()> {
    let Some(line) = one(conn, id).await? else {
        return Ok(());
    };
    let mut all = line.said;
    for s in said {
        if !s.trim().is_empty() && !all.contains(s) {
            all.push(s.clone());
        }
    }
    sqlx::query("update lines set said = ? where id = ?")
        .bind(json(&all))
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Takes a line out: kept, marked removed, never given again. Whether it
/// was active.
pub async fn remove(conn: &mut Conn, id: i64) -> Result<bool> {
    let done = sqlx::query(
        "update lines set state = 'removed', state_at = ? where id = ? and state = 'active'",
    )
    .bind(now())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Keeps a line's situations: plain sentences of when it comes up, which
/// it's matched on by meaning too, with its sentence.
pub async fn situations(conn: &mut Conn, id: i64, situations: &[String]) -> Result<()> {
    sqlx::query("update lines set situations = ? where id = ?")
        .bind(json(&situations))
        .bind(id)
        .execute(&mut *conn)
        .await?;
    if let Some(l) = one(conn, id).await? {
        matched_on(conn, id, &l.sentence, situations).await?;
    }
    Ok(())
}

/// The active lines with no moments written to match them on, the oldest
/// first: lines kept before kelve wrote them, which are matched on their
/// situations and sentence until they have them.
pub async fn without_examples(conn: &mut Conn) -> Result<Vec<i64>> {
    Ok(sqlx::query_scalar(
        "select l.id from lines l
          where l.state = 'active'
            and not exists (select 1 from examples e
                             where e.owner = 'line/' || l.id and e.kind = 'fires')
          order by l.id",
    )
    .fetch_all(&mut *conn)
    .await?)
}

/// Keeps that what the person said instead, under line `seq` of a
/// session, made this line or was found to say the same as it.
pub async fn instead(conn: &mut Conn, session: &str, seq: i64, id: i64) -> Result<()> {
    sqlx::query(
        "insert into instead (session, seq, line, at) values (?, ?, ?, ?)
         on conflict do nothing",
    )
    .bind(session)
    .bind(seq)
    .bind(id)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The active lines what the person said instead under a session's lines
/// made, or said again, by the session's line, in the order they were said.
pub async fn instead_in(conn: &mut Conn, session: &str) -> Result<Vec<(i64, Line)>> {
    let rows: Vec<(i64, i64)> = sqlx::query_as(
        "select i.seq, i.line from instead i join lines l on l.id = i.line
          where i.session = ? and l.state = 'active' order by i.at, i.line",
    )
    .bind(session)
    .fetch_all(&mut *conn)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for (seq, id) in rows {
        if let Some(l) = one(conn, id).await? {
            out.push((seq, l));
        }
    }
    Ok(out)
}

/// One line.
pub async fn one(conn: &mut Conn, id: i64) -> Result<Option<Line>> {
    let row: Option<Row> =
        sqlx::query_as(concat!("select ", columns!(), " from lines where id = ?"))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?;
    Ok(row.map(Row::line))
}

/// The active lines, the newest first.
pub async fn live(conn: &mut Conn) -> Result<Vec<Line>> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        columns!(),
        " from lines where state = 'active' order by id desc"
    ))
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(Row::line).collect())
}

/// Every line, active or not, the newest first.
pub async fn all(conn: &mut Conn) -> Result<Vec<Line>> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select ",
        columns!(),
        " from lines order by id desc"
    ))
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(Row::line).collect())
}

/// Whether the persona has an active line.
pub async fn any(conn: &mut Conn) -> Result<bool> {
    Ok(
        sqlx::query_scalar("select exists (select 1 from lines where state = 'active')")
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// Counts lines as given, now.
pub async fn counted(conn: &mut Conn, ids: &[i64]) -> Result<()> {
    let at = now();
    for id in ids {
        sqlx::query("update lines set given = given + 1, last_given = ? where id = ?")
            .bind(at)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// The live lines whose sentence, situations or reason share a word with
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
        r#"select lines_text.rowid from lines_text
            join lines l on l.id = lines_text.rowid
           where lines_text match ?
             and l.state = 'active'
           order by bm25(lines_text)"#,
    )
    .bind(query)
    .fetch_all(&mut *conn)
    .await?)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn line(when: &str, situation: &str) -> Line {
        let mut l = Line::new(&Parts {
            when: when.into(),
            act: "do it the way they like".into(),
            rather: "the usual way".into(),
            unless: String::new(),
            reason: "the lockfile drifted".into(),
        });
        l.said = vec!["always cargo add".into()];
        l.situations = vec![situation.into()];
        l.area = "coding".into();
        l.origin = Origin::Task {
            task: "a-late-fee".into(),
            lines: vec![3],
        };
        l
    }

    #[tokio::test]
    async fn fts5_is_compiled_in_and_finds_lines_by_their_words() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let fts5: bool = sqlx::query_scalar("select sqlite_compileoption_used('ENABLE_FTS5')")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
        assert!(fts5);
        assert!(!any(&mut conn).await.unwrap(), "no lines yet");
        let a = keep(
            &mut conn,
            &line(
                "you add a dependency",
                "Adding a dependency to a Rust crate",
            ),
        )
        .await
        .unwrap();
        let b = keep(
            &mut conn,
            &line("you write tests", "Writing tests for a module"),
        )
        .await
        .unwrap();
        assert!(any(&mut conn).await.unwrap());
        assert_eq!(
            search(&mut conn, "add the walkdir dependencies")
                .await
                .unwrap(),
            [a]
        );
        assert_eq!(search(&mut conn, "write a test").await.unwrap(), [b]);
        assert!(search(&mut conn, "\" OR * NEAR(").await.unwrap().is_empty());
        let got = one(&mut conn, a).await.unwrap().unwrap();
        assert_eq!(got.parts.when, "you add a dependency");
        assert_eq!(
            got.sentence,
            "When you add a dependency, do it the way they like, rather than the usual way."
        );
        assert_eq!(got.origin, line("x", "y").origin);
        assert_eq!(got.said, ["always cargo add"]);
        let ids: Vec<i64> = live(&mut conn)
            .await
            .unwrap()
            .iter()
            .map(|l| l.id)
            .collect();
        assert_eq!(ids, [b, a]);
        // Removed: never given, nor found, and kept.
        assert!(remove(&mut conn, b).await.unwrap());
        assert!(!remove(&mut conn, b).await.unwrap());
        assert_eq!(live(&mut conn).await.unwrap().len(), 1);
        assert!(search(&mut conn, "write a test").await.unwrap().is_empty());
        assert!(matches!(
            one(&mut conn, b).await.unwrap().unwrap().state,
            State::Removed { .. }
        ));
    }

    #[tokio::test]
    async fn replaced_lines_are_kept_and_merged_ones_gain_words() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let a = keep(&mut conn, &line("a test fails", "x")).await.unwrap();
        let b = replace(&mut conn, a, &line("a test fails after a change", "y"))
            .await
            .unwrap();
        let old = one(&mut conn, a).await.unwrap().unwrap();
        assert!(matches!(old.state, State::Replaced { by, .. } if by == b));
        assert_eq!(live(&mut conn).await.unwrap().len(), 1);
        assert_eq!(all(&mut conn).await.unwrap().len(), 2);
        merge(
            &mut conn,
            b,
            &["stop and tell Sam".into(), "always cargo add".into()],
        )
        .await
        .unwrap();
        assert_eq!(
            one(&mut conn, b).await.unwrap().unwrap().said,
            ["always cargo add", "stop and tell Sam"]
        );
        situations(&mut conn, b, &["The tests fail".into()])
            .await
            .unwrap();
        at_moments(&mut conn, b, &[Moment::TestFails { not_mine: true }])
            .await
            .unwrap();
        let got = one(&mut conn, b).await.unwrap().unwrap();
        assert_eq!(got.moments, [Moment::TestFails { not_mine: true }]);
        assert_eq!(
            got.triggers.files.first().map(String::as_str),
            Some("tests/**")
        );
        assert_eq!(search(&mut conn, "the tests fail").await.unwrap(), [b]);
        // Matched on its situations and sentence only, until it has moments
        // written for it.
        assert_eq!(without_examples(&mut conn).await.unwrap(), [b]);
        crate::examples::keep(
            &mut conn,
            &Owner::Line(b),
            &[crate::examples::Example {
                kind: kelve_core::matching::Kind::Fires,
                voice: "you".into(),
                text: "The tests went red.".into(),
            }],
        )
        .await
        .unwrap();
        assert!(without_examples(&mut conn).await.unwrap().is_empty());
    }
}
