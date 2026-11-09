//! The one-question loop: each question kelve asks from a skill's pile, as
//! the person met it; the one question under a part; and what came of
//! checks, told once at the next hand-over.

use crate::{Conn, Result, now};

/// A question as the person met it: when it was last shown, and how often
/// they let it go.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Met {
    pub debrief: i64,
    pub key: String,
    pub seen_at: Option<i64>,
    pub skipped: i64,
}

/// How the person met the questions of some debriefs.
pub async fn met(conn: &mut Conn, debriefs: &[i64]) -> Result<Vec<Met>> {
    if debriefs.is_empty() {
        return Ok(Vec::new());
    }
    let ids = serde_json::to_string(debriefs).unwrap_or_else(|_| "[]".into());
    Ok(sqlx::query_as(
        "select debrief, key, seen_at, skipped from questions
          where debrief in (select value from json_each(?))",
    )
    .bind(ids)
    .fetch_all(&mut *conn)
    .await?)
}

/// A question was shown.
pub async fn seen(conn: &mut Conn, debrief: i64, key: &str) -> Result<()> {
    sqlx::query(
        "insert into questions (debrief, key, seen_at) values (?, ?, ?)
         on conflict (debrief, key) do update set seen_at = excluded.seen_at",
    )
    .bind(debrief)
    .bind(key)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A question was let go with Esc.
pub async fn skip(conn: &mut Conn, debrief: i64, key: &str) -> Result<()> {
    sqlx::query(
        "insert into questions (debrief, key, seen_at, skipped) values (?, ?, ?, 1)
         on conflict (debrief, key) do update set seen_at = excluded.seen_at, skipped = skipped + 1",
    )
    .bind(debrief)
    .bind(key)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// One question under a part.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PartQuestion {
    pub id: i64,
    pub skill: String,
    pub root: String,
    pub part: String,
    pub heading: String,
    pub reason: String,
    pub question: String,
    pub draft: String,
    /// `asked`, `drafted`, `answered` or `dismissed`.
    pub state: String,
    pub debrief: Option<i64>,
    pub key: Option<String>,
    pub made_at: i64,
    pub settled_at: Option<i64>,
}

const PART_QUESTION: &str = "select id, skill, root, part, heading, reason, question, draft, state,
     debrief, key, made_at, settled_at from part_questions";

/// A question to ask under a part.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewPartQuestion<'a> {
    pub skill: &'a str,
    pub root: &'a str,
    pub part: &'a str,
    pub heading: &'a str,
    pub reason: &'a str,
    pub question: &'a str,
    pub debrief: Option<i64>,
    pub key: Option<&'a str>,
}

/// Asks one question under a part, once: the one asked before, if there
/// was one, stays as it was. Its id, and whether it's new.
pub async fn ask_part(conn: &mut Conn, q: &NewPartQuestion<'_>) -> Result<(i64, bool)> {
    let made: Option<i64> = sqlx::query_scalar(
        "insert into part_questions (skill, root, part, heading, reason, question, debrief, key, made_at)
         values (?, ?, ?, ?, ?, ?, ?, ?, ?)
         on conflict (skill, root, part) do nothing returning id",
    )
    .bind(q.skill)
    .bind(q.root)
    .bind(q.part)
    .bind(q.heading)
    .bind(q.reason)
    .bind(q.question)
    .bind(q.debrief)
    .bind(q.key)
    .bind(now())
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(id) = made {
        return Ok((id, true));
    }
    let id: i64 = sqlx::query_scalar(
        "select id from part_questions where skill = ? and root = ? and part = ?",
    )
    .bind(q.skill)
    .bind(q.root)
    .bind(q.part)
    .fetch_one(&mut *conn)
    .await?;
    Ok((id, false))
}

pub async fn part_question(conn: &mut Conn, id: i64) -> Result<Option<PartQuestion>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{PART_QUESTION} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// The question under a part, asked or settled, by the part.
pub async fn of_part(
    conn: &mut Conn,
    skill: &str,
    root: &str,
    part: &str,
) -> Result<Option<PartQuestion>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PART_QUESTION} where skill = ? and root = ? and part = ?"
    )))
    .bind(skill)
    .bind(root)
    .bind(part)
    .fetch_optional(&mut *conn)
    .await?)
}

/// Every question under a skill's parts.
pub async fn of_skill(conn: &mut Conn, skill: &str, root: &str) -> Result<Vec<PartQuestion>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PART_QUESTION} where skill = ? and root = ? order by id"
    )))
    .bind(skill)
    .bind(root)
    .fetch_all(&mut *conn)
    .await?)
}

/// The agent drafted its answer, and its question when kelve had none.
pub async fn drafted(conn: &mut Conn, id: i64, question: Option<&str>, draft: &str) -> Result<()> {
    sqlx::query(
        "update part_questions set draft = ?, question = coalesce(?, question), state = 'drafted'
          where id = ? and state in ('asked', 'drafted')",
    )
    .bind(draft)
    .bind(question)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The person answered it, or let it go: it's never asked again.
pub async fn settle(conn: &mut Conn, id: i64, state: &str) -> Result<()> {
    sqlx::query("update part_questions set state = ?, settled_at = ? where id = ?")
        .bind(state)
        .bind(now())
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// A part's check that settled: its skill, where, and what it found.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Checked {
    pub skill: String,
    pub root: String,
    pub heading: String,
    /// `works`, `no_difference` or `failed`.
    pub state: String,
    pub note: Option<String>,
    pub checked_at: i64,
    /// What its latest check decided at the text it has now, in the six
    /// verdicts, when it did.
    pub verdict: Option<String>,
}

/// Every part's check that settled since a time, the latest first.
pub async fn checked_since(conn: &mut Conn, since: i64) -> Result<Vec<Checked>> {
    Ok(sqlx::query_as(
        "select s.name as skill, s.root, p.heading, p.state, p.note, p.checked_at,
                (select v.verdict from check_verdicts v where v.part = p.id and v.body_hash = p.body_hash
                  order by v.at desc, v.id desc limit 1) as verdict
           from parts p
           join skills s on s.id = p.skill
          where p.checked_at > ? and p.state in ('works', 'no_difference', 'failed')
            and p.removed_at is null
          order by p.checked_at desc, p.id desc",
    )
    .bind(since)
    .fetch_all(&mut *conn)
    .await?)
}

/// When something was last told: what came of checks, at the hand-over.
pub async fn told_at(conn: &mut Conn, what: &str) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar("select at from told where what = ?")
        .bind(what)
        .fetch_optional(&mut *conn)
        .await?)
}

/// It was told now.
pub async fn tell(conn: &mut Conn, what: &str, at: i64) -> Result<()> {
    sqlx::query(
        "insert into told (what, at) values (?, ?) on conflict (what) do update set at = excluded.at",
    )
    .bind(what)
    .bind(at)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    #[tokio::test]
    async fn a_question_is_seen_and_let_go_and_a_part_is_asked_once() {
        let pool = crate::memory().await.expect("store");
        let mut conn = pool.acquire().await.expect("conn");
        sqlx::query("insert into debriefs (id, root, made_at, updated_at) values (1, '/w', 0, 0)")
            .execute(&mut *conn)
            .await
            .expect("a debrief");
        seen(&mut conn, 1, "approach:a").await.expect("seen");
        skip(&mut conn, 1, "approach:a").await.expect("skip");
        skip(&mut conn, 1, "approach:b").await.expect("skip");
        let mut m = met(&mut conn, &[1]).await.expect("met");
        m.sort_by(|a, b| a.key.cmp(&b.key));
        assert_eq!((m[0].skipped, m[1].skipped), (1, 1));
        assert!(m[0].seen_at.is_some());

        let q = NewPartQuestion {
            skill: "rust",
            part: "walk folders",
            heading: "Walk folders",
            reason: "example",
            question: "What does it look like in code?",
            ..Default::default()
        };
        let (id, new) = ask_part(&mut conn, &q).await.expect("asked");
        assert!(new);
        assert_eq!(ask_part(&mut conn, &q).await.expect("again"), (id, false));
        drafted(&mut conn, id, None, "```rust\nWalkDir::new(root)\n```")
            .await
            .expect("drafted");
        settle(&mut conn, id, "answered").await.expect("settled");
        // Drafted again after it's answered: it stays answered.
        drafted(&mut conn, id, None, "late").await.expect("late");
        let got = part_question(&mut conn, id)
            .await
            .expect("get")
            .expect("there");
        assert_eq!(
            (got.state.as_str(), got.draft.as_str()),
            ("answered", "```rust\nWalkDir::new(root)\n```")
        );

        assert_eq!(told_at(&mut conn, "results").await.expect("told"), None);
        tell(&mut conn, "results", 5).await.expect("tell");
        assert_eq!(told_at(&mut conn, "results").await.expect("told"), Some(5));
    }
}
