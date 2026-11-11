//! Debriefs (docs/skills.md): one for each piece of work, written by the
//! person's agent as one markdown file; the decisions in each and the
//! person's call on them; research asked on a decision; and explanations of
//! the ideas the work rests on.

use crate::{Conn, Result, now};

/// A debrief, as kept.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Debrief {
    pub id: i64,
    pub handover: Option<i64>,
    pub root: String,
    pub session: String,
    /// `waiting`, `writing`, `ready`, `sent` or `failed`.
    pub state: String,
    pub title: String,
    /// `small` or `large`, '' till it's written.
    pub size: String,
    pub markdown: Option<String>,
    pub tries: i64,
    pub last_error: Option<String>,
    pub made_at: i64,
    pub updated_at: i64,
    pub sent_at: Option<i64>,
    /// The person asked what else their agent chose.
    pub asked_how: bool,
    /// How far the person has gone through it, one thing at a time.
    pub reached: i64,
    /// The debrief the person read of this work, when this is what's new
    /// since.
    pub follows: Option<i64>,
    /// Its decisions are found by kelve's own model, as a decision log,
    /// rather than written by the agent as a debrief (`log`).
    pub found: bool,
}

const DEBRIEF: &str = "select id, handover, root, session, state, title, size, markdown, tries,
     last_error, made_at, updated_at, sent_at, asked_how, reached, follows, found from debriefs";

/// How far the person has got through a debrief: it never goes back.
pub async fn reach(conn: &mut Conn, id: i64, reached: i64) -> Result<()> {
    sqlx::query("update debriefs set reached = max(reached, ?) where id = ?")
        .bind(reached)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The debrief for a handover's piece of work: the one not yet sent for the
/// same session and repository, brought up to the latest handover, or a new
/// one. Its id.
pub async fn for_handover(
    conn: &mut Conn,
    handover: i64,
    root: &str,
    session: &str,
) -> Result<i64> {
    let at = now();
    if !session.is_empty() {
        let open: Option<i64> = sqlx::query_scalar(
            "select id from debriefs where session = ? and root = ? and state != 'sent'
              order by made_at desc limit 1",
        )
        .bind(session)
        .bind(root)
        .fetch_optional(&mut *conn)
        .await?;
        if let Some(id) = open {
            sqlx::query(
                "update debriefs set handover = ?, updated_at = ?,
                   state = case when state = 'ready' or state = 'failed' then 'waiting' else state end,
                   tries = 0, last_error = null, asked_how = 0, reached = 0
                 where id = ?",
            )
            .bind(handover)
            .bind(at)
            .bind(id)
            .execute(&mut *conn)
            .await?;
            cover(conn, handover, id).await?;
            return Ok(id);
        }
    }
    let id: i64 = sqlx::query_scalar(
        "insert into debriefs (handover, root, session, made_at, updated_at) values (?, ?, ?, ?, ?)
         returning id",
    )
    .bind(handover)
    .bind(root)
    .bind(session)
    .bind(at)
    .bind(at)
    .fetch_one(&mut *conn)
    .await?;
    cover(conn, handover, id).await?;
    Ok(id)
}

/// Keeps that `debrief` covers `handover`, so the handover is never taken
/// for a small change once a debrief has been asked for its work.
async fn cover(conn: &mut Conn, handover: i64, debrief: i64) -> Result<()> {
    sqlx::query("update handovers set debrief = ? where id = ?")
        .bind(debrief)
        .bind(handover)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn get(conn: &mut Conn, id: i64) -> Result<Option<Debrief>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{DEBRIEF} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// The latest debriefs, the newest first: what home lists.
pub async fn latest(conn: &mut Conn, most: i64) -> Result<Vec<Debrief>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{DEBRIEF} order by updated_at desc, id desc limit ?"
    )))
    .bind(most)
    .fetch_all(&mut *conn)
    .await?)
}

/// The agent took the debrief's job: it's being written.
pub async fn writing(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query(
        "update debriefs set state = 'writing', updated_at = ? where id = ? and state in ('waiting', 'failed')",
    )
    .bind(now())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The agent set the debrief's job aside: it isn't being written, and waits.
pub async fn not_writing(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query(
        "update debriefs set state = 'waiting', updated_at = ? where id = ? and state = 'writing'",
    )
    .bind(now())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The agent's debrief passed kelve's checks: kept, ready to read.
pub async fn written(
    conn: &mut Conn,
    id: i64,
    title: &str,
    size: &str,
    markdown: &str,
) -> Result<()> {
    sqlx::query(
        "update debriefs set state = 'ready', title = ?, size = ?, markdown = ?,
           tries = tries + 1, last_error = null, updated_at = ?
         where id = ?",
    )
    .bind(title)
    .bind(size)
    .bind(markdown)
    .bind(now())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The agent's debrief failed a check: what was wrong, kept for it to fix
/// once; failed after `MOST_TRIES`. Its state now.
pub async fn wrong(conn: &mut Conn, id: i64, why: &str) -> Result<String> {
    Ok(sqlx::query_scalar(
        "update debriefs set tries = tries + 1, last_error = ?, updated_at = ?,
           state = case when tries + 1 >= ? then 'failed' else 'waiting' end
         where id = ? returning state",
    )
    .bind(why)
    .bind(now())
    .bind(MOST_TRIES)
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?
    .unwrap_or_default())
}

/// How many times the agent writes a debrief before home says it failed.
pub const MOST_TRIES: i64 = 2;

/// The person sent the debrief to their agent.
pub async fn sent(conn: &mut Conn, id: i64) -> Result<bool> {
    let at = now();
    let done = sqlx::query(
        "update debriefs set state = 'sent', sent_at = ?, updated_at = ? where id = ? and state = 'ready'",
    )
    .bind(at)
    .bind(at)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// A decision in a debrief, and the person's call on it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Decision {
    pub id: i64,
    pub debrief: i64,
    pub number: i64,
    pub title: String,
    /// `own`, `said` or `edit`.
    pub origin: String,
    /// Its lines in the change, as JSON.
    pub lines: String,
    pub part: String,
    /// `agree`, `change` or `look`, once the person chose.
    pub choice: Option<String>,
    pub note: Option<String>,
    pub every_time: bool,
    pub skill: Option<i64>,
    pub chosen_at: Option<i64>,
    /// The kind of work its lines are, and how many lines it's about: what
    /// ranks it in the day's sitting.
    pub kind: String,
    pub size: i64,
}

const DECISION: &str = "select id, debrief, number, title, origin, lines, part, choice, note,
     every_time, skill, chosen_at, kind, size from decisions";

/// A debrief's decisions, by number.
pub async fn decisions(conn: &mut Conn, debrief: i64) -> Result<Vec<Decision>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{DECISION} where debrief = ? order by number"
    )))
    .bind(debrief)
    .fetch_all(&mut *conn)
    .await?)
}

pub async fn decision(conn: &mut Conn, id: i64) -> Result<Option<Decision>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{DECISION} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// The person's call on a decision: `agree`, `change` (with a note to
/// their agent) or `look`; and whether they want it this way every time,
/// in which skill.
pub async fn choose(
    conn: &mut Conn,
    id: i64,
    choice: &str,
    note: Option<&str>,
    every_time: Option<i64>,
) -> Result<bool> {
    let done = sqlx::query(
        "update decisions set choice = ?, note = ?, every_time = ?, skill = ?, chosen_at = ?
         where id = ?",
    )
    .bind(choice)
    .bind(note)
    .bind(every_time.is_some())
    .bind(every_time)
    .bind(now())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// What the person is teaching their agent from one place in a debrief.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Teaching {
    pub key: String,
    pub words: String,
    pub taught: bool,
    pub target: String,
    /// The part it became, once the agent placed it.
    pub candidate: Option<i64>,
}

/// What the person is teaching from a debrief.
pub async fn teachings(conn: &mut Conn, debrief: i64) -> Result<Vec<Teaching>> {
    Ok(sqlx::query_as(
        "select key, words, taught, target, candidate from teachings where debrief = ?
         order by updated_at, key",
    )
    .bind(debrief)
    .fetch_all(&mut *conn)
    .await?)
}

/// Keeps what the person is teaching from one place, as it stands now.
pub async fn teach(conn: &mut Conn, debrief: i64, t: &Teaching) -> Result<()> {
    sqlx::query(
        "insert into teachings (debrief, key, words, taught, target, updated_at)
         values (?, ?, ?, ?, ?, ?)
         on conflict (debrief, key) do update set words = excluded.words,
           taught = excluded.taught, target = excluded.target,
           updated_at = excluded.updated_at",
    )
    .bind(debrief)
    .bind(&t.key)
    .bind(&t.words)
    .bind(t.taught)
    .bind(&t.target)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Research asked on a decision, or as the person answers a question.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Research {
    pub id: i64,
    /// The decision it's on; none for research asked as the person answers
    /// (`ResearchAt`).
    pub decision: Option<i64>,
    /// `waiting`, `running`, `ready` or `failed`.
    pub state: String,
    pub question: String,
    pub answer: Option<String>,
    pub asked_at: i64,
    pub answered_at: Option<i64>,
    /// When its answer was put in the person's page, as text of theirs to
    /// keep, change or delete.
    pub placed_at: Option<i64>,
}

/// Where research is asked as the person answers: on a question kelve
/// asked, by its debrief and key, or on the one question under a part, by
/// its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResearchAt<'a> {
    Question { debrief: i64, key: &'a str },
    Part(i64),
}

impl ResearchAt<'_> {}

/// The research on a decision, the latest first.
pub async fn research(conn: &mut Conn, decision: i64) -> Result<Vec<Research>> {
    Ok(sqlx::query_as(
        "select id, decision, state, question, answer, asked_at, answered_at, placed_at from research
          where decision = ? order by asked_at desc, id desc",
    )
    .bind(decision)
    .fetch_all(&mut *conn)
    .await?)
}

/// What the person has written about one choice.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Note {
    pub debrief: i64,
    pub key: String,
    pub title: String,
    pub markdown: String,
    pub updated_at: i64,
}

/// What they've written in a debrief.
pub async fn notes(conn: &mut Conn, debrief: i64) -> Result<Vec<Note>> {
    Ok(sqlx::query_as(
        "select debrief, key, title, markdown, updated_at from notebook where debrief = ?",
    )
    .bind(debrief)
    .fetch_all(&mut *conn)
    .await?)
}

/// An explanation of an idea.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Explanation {
    pub id: i64,
    pub debrief: Option<i64>,
    pub idea: String,
    pub key: String,
    pub print: String,
    /// `waiting`, `running`, `ready` or `failed`.
    pub state: String,
    pub answer: Option<String>,
    pub asked_at: i64,
    pub answered_at: Option<i64>,
}

const EXPLANATION: &str = "select id, debrief, idea, key, print, state, answer, asked_at,
     answered_at from explanations";

/// An idea's name as explanations are kept by: in lower case, its spaces
/// one.
pub fn idea_key(idea: &str) -> String {
    idea.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The explanation of an idea for some lines, when there's one.
pub async fn explained(conn: &mut Conn, idea: &str, print: &str) -> Result<Option<Explanation>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{EXPLANATION} where key = ? and print = ?"
    )))
    .bind(idea_key(idea))
    .bind(print)
    .fetch_optional(&mut *conn)
    .await?)
}

/// The explanations asked from a debrief.
pub async fn explanations(conn: &mut Conn, debrief: i64) -> Result<Vec<Explanation>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{EXPLANATION} where debrief = ? order by id"
    )))
    .bind(debrief)
    .fetch_all(&mut *conn)
    .await?)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use crate::handovers::{self, NewHandover};
    use crate::memory;

    async fn handover(conn: &mut Conn, session: &str) -> i64 {
        handovers::add(
            conn,
            &NewHandover {
                root: "/w",
                change: "since main",
                session,
                ..NewHandover::default()
            },
            &[],
        )
        .await
        .expect("kept")
    }

    #[tokio::test]
    async fn one_piece_of_work_has_one_debrief_until_its_sent() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let first = handover(&mut conn, "s").await;
        let id = for_handover(&mut conn, first, "/w", "s")
            .await
            .expect("made");
        writing(&mut conn, id).await.expect("taken");
        assert_eq!(
            wrong(&mut conn, id, "Line 4 isn't in the change.")
                .await
                .expect("kept"),
            "waiting"
        );
        written(
            &mut conn,
            id,
            "Retry downloads",
            "small",
            "## What it did\n",
        )
        .await
        .expect("kept");
        let d = get(&mut conn, id).await.expect("read").expect("there");
        assert_eq!(
            (d.state.as_str(), d.tries, d.last_error),
            ("ready", 2, None)
        );

        // More asked of the same work: the same debrief, brought up to date.
        let second = handover(&mut conn, "s").await;
        assert_eq!(
            for_handover(&mut conn, second, "/w", "s")
                .await
                .expect("found"),
            id
        );
        let d = get(&mut conn, id).await.expect("read").expect("there");
        assert_eq!((d.state.as_str(), d.handover), ("waiting", Some(second)));
        assert!(
            !sent(&mut conn, id).await.expect("asked"),
            "only once ready"
        );
        written(
            &mut conn,
            id,
            "Retry downloads",
            "small",
            "## What it did\n",
        )
        .await
        .expect("kept");
        assert!(sent(&mut conn, id).await.expect("sent"));

        // Sent: the next piece of work gets its own.
        let third = handover(&mut conn, "s").await;
        let next = for_handover(&mut conn, third, "/w", "s")
            .await
            .expect("made");
        assert_ne!(next, id);
        assert_eq!(
            latest(&mut conn, 10)
                .await
                .expect("listed")
                .first()
                .map(|d| d.id),
            Some(next)
        );
        assert_eq!(wrong(&mut conn, next, "a").await.expect("kept"), "waiting");
        assert_eq!(wrong(&mut conn, next, "b").await.expect("kept"), "failed");
    }
}
