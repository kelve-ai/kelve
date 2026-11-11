//! The decision log (persona-loop-design.md, sections 2 and 3): a debrief
//! whose decisions kelve's own model found from the trace and the agent's
//! account, with the stages between them; the questions written from it,
//! kept on its decisions as a debrief's are; and the person's answers about
//! its decisions, kept as given until they're taken.

use crate::{Conn, Result, now};

/// Makes a debrief a decision log: its decisions are found by kelve's model.
pub async fn set_found(conn: &mut Conn, debrief: i64) -> Result<()> {
    sqlx::query("update debriefs set found = 1 where id = ?")
        .bind(debrief)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The piece of work a hand-over would join (`work_for`), if it would: its
/// log's id, how it stands, and the hand-over it was last brought up to.
pub async fn joining(conn: &mut Conn, handover: i64) -> Result<Option<(i64, String, i64)>> {
    Ok(sqlx::query_as(
        "select d.id, d.state, coalesce(d.handover, 0) from handovers h
           join handovers e on e.opened = h.opened and e.id != h.id
           join debriefs d on d.id = e.debrief
          where h.id = ? and h.opened is not null and d.found = 1 and d.state != 'sent'
            and d.windowed = 1
          order by d.id desc limit 1",
    )
    .bind(handover)
    .fetch_optional(&mut *conn)
    .await?)
}

/// A hand-over that brought nothing new is of its piece of work, which
/// stays as it was.
pub async fn attach(conn: &mut Conn, handover: i64, debrief: i64) -> Result<()> {
    sqlx::query("update handovers set debrief = ? where id = ?")
        .bind(debrief)
        .bind(handover)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The piece of work a hand-over is of, as a decision log: the one an
/// earlier hand-over of the same work made (the same folder and change, as
/// opened in kelve), brought up to this hand-over, or a new one. Work kelve
/// kept in an older way, as a debrief, never joins: it makes a new one. Its
/// id, and whether it's new. Bringing it up to date sets it waiting again,
/// with its tries forgotten.
pub async fn work_for(
    conn: &mut Conn,
    handover: i64,
    root: &str,
    session: &str,
) -> Result<(i64, bool)> {
    use sqlx::Connection;
    // Finding it and making one are one step, so two hand-overs of the
    // same work at once can't each make their own.
    let mut tx = conn.begin_with("begin immediate").await?;
    let at = now();
    let found: Option<i64> = sqlx::query_scalar(
        "select d.id from handovers h
           join handovers e on e.opened = h.opened and e.id != h.id
           join debriefs d on d.id = e.debrief
          where h.id = ? and h.opened is not null and d.found = 1 and d.state != 'sent'
            and d.windowed = 1
          order by d.id desc limit 1",
    )
    .bind(handover)
    .fetch_optional(&mut *tx)
    .await?;
    let (id, new) = match found {
        Some(id) => {
            // It only moves on: an earlier hand-over never takes a later one's place.
            sqlx::query(
                "update debriefs set handover = ?1, updated_at = ?2,
                   session = case when session = '' then ?3 else session end,
                   state = case when state in ('ready', 'failed') then 'waiting' else state end,
                   tries = 0, last_error = null
                 where id = ?4 and coalesce(handover, 0) < ?1",
            )
            .bind(handover)
            .bind(at)
            .bind(session)
            .bind(id)
            .execute(&mut *tx)
            .await?;
            (id, false)
        }
        None => {
            let id = sqlx::query_scalar(
                "insert into debriefs (handover, root, session, made_at, updated_at, found, windowed)
                 values (?, ?, ?, ?, ?, 1, 1) returning id",
            )
            .bind(handover)
            .bind(root)
            .bind(session)
            .bind(at)
            .bind(at)
            .fetch_one(&mut *tx)
            .await?;
            (id, true)
        }
    };
    sqlx::query("update handovers set debrief = ? where id = ?")
        .bind(id)
        .bind(handover)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((id, new))
}

/// The latest work handed over whose debrief is a decision log, by its
/// hand-over: what home shows while kelve's own model does its jobs.
pub async fn latest(conn: &mut Conn) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar(
        "select h.id from debriefs d join handovers h on h.id = d.handover
          where d.found = 1 order by h.id desc limit 1",
    )
    .fetch_optional(&mut *conn)
    .await?)
}

/// A stage of what the agent did, as kelve keeps it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Stage {
    pub id: i64,
    pub debrief: i64,
    pub segment: i64,
    pub number: i64,
    pub kind: String,
    pub summary: String,
    pub from_event: i64,
    pub to_event: i64,
    pub calls: i64,
    pub failed: i64,
    /// The subagent whose work it was, in a few words.
    pub by_agent: Option<String>,
}

/// A stage to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewStage<'a> {
    pub segment: i64,
    pub kind: &'a str,
    pub summary: &'a str,
    pub from: i64,
    pub to: i64,
    pub calls: i64,
    pub failed: i64,
    pub by_agent: Option<&'a str>,
}

/// A decision as kelve's model found it, to keep. Event lists and the like
/// are JSON.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewFound<'a> {
    pub number: i64,
    pub title: &'a str,
    /// `own` or `said`.
    pub origin: &'a str,
    pub lines: &'a str,
    pub over: &'a str,
    pub why: &'a str,
    pub why_source: &'a str,
    pub why_events: &'a str,
    pub decision_kind: &'a str,
    pub events: &'a str,
    pub seen: &'a str,
    pub after: Option<i64>,
    pub followed: &'a str,
    pub checked: &'a str,
    pub mismatches: &'a str,
    pub from_record: Option<i64>,
    pub segment: Option<i64>,
    pub place: Option<i64>,
    /// The subagent that made it, in a few words.
    pub by_agent: Option<&'a str>,
    /// What it did, as JSON.
    pub did: &'a str,
}

/// A decision of a log, with the person's call on it and its question.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Found {
    pub id: i64,
    pub debrief: i64,
    pub number: i64,
    pub title: String,
    pub origin: String,
    pub lines: String,
    pub over: String,
    pub why: String,
    pub why_source: String,
    pub why_events: String,
    pub decision_kind: String,
    pub events: String,
    pub seen: String,
    pub after: Option<i64>,
    pub followed: String,
    pub checked: String,
    pub mismatches: String,
    pub from_record: Option<i64>,
    pub segment: Option<i64>,
    pub place: Option<i64>,
    /// `agree` when the person said it was right, `change` when they
    /// corrected it, with their words in `note`.
    pub choice: Option<String>,
    pub note: Option<String>,
    pub chosen_at: Option<i64>,
    /// The question kelve's model wrote about it, '' for none; why it's
    /// worth asking; its place among the log's questions.
    pub question: String,
    pub question_worth: String,
    pub question_rank: Option<i64>,
    pub by_agent: Option<String>,
    pub did: String,
}

const FOUND: &str = "select id, debrief, number, title, origin, lines, over, why, why_source,
     why_events, decision_kind, events, seen, after, followed, checked, mismatches, from_record,
     segment, place, choice, note, chosen_at, question, question_worth, question_rank, by_agent,
     did
     from decisions";

/// Keeps a log as kelve's model found it, in one go: the debrief reads as
/// ready, with its title and the log's own facts; its stages are these; and
/// its decisions are these, by number. One with the same number and title
/// as before keeps the person's call on it and their answers; the rest are
/// new, and those no longer in it go. Every question is cleared: they're
/// written again from the log as it is now. The decisions' ids, in order.
pub async fn keep(
    conn: &mut Conn,
    debrief: i64,
    title: &str,
    log: &str,
    stages: &[NewStage<'_>],
    decisions: &[NewFound<'_>],
) -> Result<Vec<i64>> {
    sqlx::query(
        "update debriefs set state = 'ready', title = ?, log = ?, last_error = null, updated_at = ?
          where id = ?",
    )
    .bind(title)
    .bind(log)
    .bind(now())
    .bind(debrief)
    .execute(&mut *conn)
    .await?;
    sqlx::query("delete from decision_stages where debrief = ?")
        .bind(debrief)
        .execute(&mut *conn)
        .await?;
    for (i, s) in stages.iter().enumerate() {
        sqlx::query(
            "insert into decision_stages (debrief, segment, number, kind, summary, from_event,
               to_event, calls, failed, by_agent) values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(debrief)
        .bind(s.segment)
        .bind(i64::try_from(i + 1).unwrap_or(i64::MAX))
        .bind(s.kind)
        .bind(s.summary)
        .bind(s.from)
        .bind(s.to)
        .bind(s.calls)
        .bind(s.failed)
        .bind(s.by_agent)
        .execute(&mut *conn)
        .await?;
    }
    let before = crate::debriefs::decisions(conn, debrief).await?;
    for gone in before.iter().filter(|b| {
        !decisions
            .iter()
            .any(|d| d.number == b.number && d.title == b.title)
    }) {
        sqlx::query("delete from decisions where id = ?")
            .bind(gone.id)
            .execute(&mut *conn)
            .await?;
    }
    let mut ids = Vec::with_capacity(decisions.len());
    for d in decisions {
        let id: i64 = sqlx::query_scalar(
            "insert into decisions (debrief, number, title, origin, lines, over, why, why_source,
               why_events, decision_kind, events, seen, after, followed, checked, mismatches,
               from_record, segment, place, by_agent, did, question, question_worth,
               question_rank)
             values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '', '', null)
             on conflict (debrief, number) do update set
               origin = excluded.origin, lines = excluded.lines, over = excluded.over,
               why = excluded.why, why_source = excluded.why_source,
               why_events = excluded.why_events, decision_kind = excluded.decision_kind,
               events = excluded.events, seen = excluded.seen, after = excluded.after,
               followed = excluded.followed, checked = excluded.checked,
               mismatches = excluded.mismatches, from_record = excluded.from_record,
               segment = excluded.segment, place = excluded.place,
               by_agent = excluded.by_agent, did = excluded.did,
               question = '', question_worth = '', question_rank = null
             returning id",
        )
        .bind(debrief)
        .bind(d.number)
        .bind(d.title)
        .bind(d.origin)
        .bind(d.lines)
        .bind(d.over)
        .bind(d.why)
        .bind(d.why_source)
        .bind(d.why_events)
        .bind(d.decision_kind)
        .bind(d.events)
        .bind(d.seen)
        .bind(d.after)
        .bind(d.followed)
        .bind(d.checked)
        .bind(d.mismatches)
        .bind(d.from_record)
        .bind(d.segment)
        .bind(d.place)
        .bind(d.by_agent)
        .bind(d.did)
        .fetch_one(&mut *conn)
        .await?;
        ids.push(id);
    }
    Ok(ids)
}

/// The log's own facts, as kept with it: None until it's found.
pub async fn facts(conn: &mut Conn, debrief: i64) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar::<_, Option<String>>("select log from debriefs where id = ?")
            .bind(debrief)
            .fetch_optional(&mut *conn)
            .await?
            .flatten(),
    )
}

/// A log's stages, in order.
pub async fn stages(conn: &mut Conn, debrief: i64) -> Result<Vec<Stage>> {
    Ok(sqlx::query_as(
        "select id, debrief, segment, number, kind, summary, from_event, to_event, calls, failed,
                by_agent
           from decision_stages where debrief = ? order by number",
    )
    .bind(debrief)
    .fetch_all(&mut *conn)
    .await?)
}

/// A log's decisions, by number.
pub async fn decisions(conn: &mut Conn, debrief: i64) -> Result<Vec<Found>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{FOUND} where debrief = ? order by number"
    )))
    .bind(debrief)
    .fetch_all(&mut *conn)
    .await?)
}

/// One decision of a log.
pub async fn decision(conn: &mut Conn, id: i64) -> Result<Option<Found>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{FOUND} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// The questions written from a log, each on its decision: `(decision id,
/// question, why it's worth asking)`, the most worth asking first. Those
/// asked before are cleared.
pub async fn set_questions(
    conn: &mut Conn,
    debrief: i64,
    questions: &[(i64, &str, &str)],
) -> Result<()> {
    sqlx::query(
        "update decisions set question = '', question_worth = '', question_rank = null
          where debrief = ?",
    )
    .bind(debrief)
    .execute(&mut *conn)
    .await?;
    for (rank, (id, question, worth)) in questions.iter().enumerate() {
        sqlx::query(
            "update decisions set question = ?, question_worth = ?, question_rank = ?
              where id = ? and debrief = ?",
        )
        .bind(question)
        .bind(worth)
        .bind(i64::try_from(rank + 1).unwrap_or(i64::MAX))
        .bind(id)
        .bind(debrief)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// An answer about a decision on the log, as the person gave it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Answer {
    pub id: i64,
    pub decision: i64,
    /// The question it answers; None for a correction.
    pub question: Option<String>,
    pub answer: String,
    pub at: i64,
    pub taken_at: Option<i64>,
}

/// Keeps the person's correction of a decision, in their words: in place
/// of one not yet taken. Its id.
pub async fn correct(conn: &mut Conn, decision: i64, words: &str) -> Result<i64> {
    withdraw(conn, decision).await?;
    add(conn, decision, None, words).await
}

/// Takes back a correction of a decision that hasn't been taken yet: the
/// person said it was right after all.
pub async fn withdraw(conn: &mut Conn, decision: i64) -> Result<()> {
    sqlx::query(
        "delete from decision_answers where decision = ? and question is null and taken_at is null",
    )
    .bind(decision)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Keeps the person's answer to a question about a decision, as given.
pub async fn add(
    conn: &mut Conn,
    decision: i64,
    question: Option<&str>,
    answer: &str,
) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into decision_answers (decision, question, answer, at) values (?, ?, ?, ?)
         returning id",
    )
    .bind(decision)
    .bind(question)
    .bind(answer)
    .bind(now())
    .fetch_one(&mut *conn)
    .await?)
}

/// The answers not yet taken, the oldest first.
pub async fn waiting(conn: &mut Conn) -> Result<Vec<Answer>> {
    Ok(sqlx::query_as(
        "select id, decision, question, answer, at, taken_at from decision_answers
          where taken_at is null order by at, id",
    )
    .fetch_all(&mut *conn)
    .await?)
}

/// Puts an answer back to wait, when what took it couldn't keep it.
pub async fn give_back(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query("update decision_answers set taken_at = null where id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Marks an answer as taken: whether it was waiting.
pub async fn take(conn: &mut Conn, id: i64) -> Result<bool> {
    let done =
        sqlx::query("update decision_answers set taken_at = ? where id = ? and taken_at is null")
            .bind(now())
            .bind(id)
            .execute(&mut *conn)
            .await?;
    Ok(done.rows_affected() > 0)
}

/// The decisions of a log whose question the person has answered.
pub async fn answered(conn: &mut Conn, debrief: i64) -> Result<Vec<i64>> {
    Ok(sqlx::query_scalar(
        "select distinct a.decision from decision_answers a
           join decisions d on d.id = a.decision
          where d.debrief = ? and a.question is not null",
    )
    .bind(debrief)
    .fetch_all(&mut *conn)
    .await?)
}

/// Decisions found in the person's other recent work, the latest first:
/// what each chose and what it was about, for spotting what recurs.
pub async fn earlier(conn: &mut Conn, not: i64, most: i64) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query_as(
        "select d.title, d.decision_kind from decisions d join debriefs b on b.id = d.debrief
          where b.found = 1 and b.id != ? and b.state = 'ready'
          order by b.updated_at desc, d.number limit ?",
    )
    .bind(not)
    .bind(most)
    .fetch_all(&mut *conn)
    .await?)
}

/// The records the sessions were given, by id, with what each says, in the
/// order each was first given; a record given to more than one session,
/// once.
pub async fn given_records(conn: &mut Conn, sessions: &[String]) -> Result<Vec<(i64, String)>> {
    let mut out: Vec<(i64, String)> = Vec::new();
    for session in sessions {
        let rows: Vec<(i64, String)> = sqlx::query_as(
            "select g.record, r.rule from persona_given g
               join persona_records r on r.id = g.record
              where g.session = ?
              group by g.record order by min(g.at), min(g.rowid)",
        )
        .bind(session)
        .fetch_all(&mut *conn)
        .await?;
        for r in rows {
            if !out.iter().any(|(id, _)| *id == r.0) {
                out.push(r);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    async fn store() -> crate::Pool {
        crate::memory().await.unwrap()
    }

    async fn debrief(conn: &mut Conn) -> i64 {
        sqlx::query_scalar(
            "insert into debriefs (root, made_at, updated_at) values ('/w', 0, 0) returning id",
        )
        .fetch_one(&mut *conn)
        .await
        .unwrap()
    }

    fn found(number: i64, title: &str) -> NewFound<'_> {
        NewFound {
            number,
            title,
            origin: "own",
            lines: "[]",
            over: "[]",
            why: "",
            why_source: "none",
            why_events: "[]",
            decision_kind: "approach",
            events: "[3]",
            seen: "[]",
            followed: "[]",
            checked: "trace_only",
            mismatches: "[]",
            segment: Some(1),
            place: Some(3),
            ..NewFound::default()
        }
    }

    #[tokio::test]
    async fn the_latest_log_is_the_latest_work_handed_over_with_one() {
        let pool = store().await;
        let mut conn = pool.acquire().await.unwrap();
        assert_eq!(latest(&mut conn).await.unwrap(), None);
        let mut handovers = Vec::new();
        for _ in 0..2 {
            let d = debrief(&mut conn).await;
            let h: i64 = sqlx::query_scalar(
                "insert into handovers (root, change, at) values ('/w', 'uncommitted', 0) returning id",
            )
            .fetch_one(&mut *conn)
            .await
            .unwrap();
            sqlx::query("update debriefs set handover = ? where id = ?")
                .bind(h)
                .bind(d)
                .execute(&mut *conn)
                .await
                .unwrap();
            handovers.push((d, h));
        }
        // A debrief that isn't a log is never it.
        assert_eq!(latest(&mut conn).await.unwrap(), None);
        set_found(&mut conn, handovers[0].0).await.unwrap();
        assert_eq!(latest(&mut conn).await.unwrap(), Some(handovers[0].1));
        set_found(&mut conn, handovers[1].0).await.unwrap();
        assert_eq!(latest(&mut conn).await.unwrap(), Some(handovers[1].1));
    }

    #[tokio::test]
    async fn a_log_keeps_the_persons_calls_on_decisions_found_again() {
        let pool = store().await;
        let mut conn = pool.acquire().await.unwrap();
        let d = debrief(&mut conn).await;
        set_found(&mut conn, d).await.unwrap();
        let stage = NewStage {
            by_agent: None,
            segment: 1,
            kind: "looked",
            summary: "Read the routes",
            from: 1,
            to: 3,
            calls: 2,
            failed: 0,
        };
        let ids = keep(
            &mut conn,
            d,
            "CSV",
            "{}",
            std::slice::from_ref(&stage),
            &[found(1, "A"), found(2, "B")],
        )
        .await
        .unwrap();
        crate::debriefs::choose(&mut conn, ids[0], "change", Some("Use ISO"), None)
            .await
            .unwrap();
        correct(&mut conn, ids[0], "Use ISO").await.unwrap();
        set_questions(&mut conn, d, &[(ids[1], "Why B?", "either_way")])
            .await
            .unwrap();
        let again = keep(
            &mut conn,
            d,
            "CSV",
            "{}",
            &[stage],
            &[found(1, "A"), found(2, "C")],
        )
        .await
        .unwrap();
        assert_eq!(again[0], ids[0], "the same decision");
        let rows = decisions(&mut conn, d).await.unwrap();
        assert_eq!(rows[0].choice.as_deref(), Some("change"));
        assert_eq!(rows[1].title, "C");
        assert!(rows.iter().all(|r| r.question.is_empty()), "asked afresh");
        assert_eq!(stages(&mut conn, d).await.unwrap().len(), 1);
        let got = crate::debriefs::get(&mut conn, d).await.unwrap().unwrap();
        assert!(got.found && got.state == "ready");
        // The correction waits, once, till it's taken.
        correct(&mut conn, ids[0], "Use ISO 8601").await.unwrap();
        let waiting = waiting(&mut conn).await.unwrap();
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0].answer, "Use ISO 8601");
        assert!(take(&mut conn, waiting[0].id).await.unwrap());
        assert!(!take(&mut conn, waiting[0].id).await.unwrap());
        assert!(self::waiting(&mut conn).await.unwrap().is_empty());
        // Taken and given back, it waits again.
        give_back(&mut conn, waiting[0].id).await.unwrap();
        assert_eq!(self::waiting(&mut conn).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn the_records_a_session_was_given_are_its_rules_in_the_order_given() {
        use kelve_core::persona::Record;
        let pool = store().await;
        let mut conn = pool.acquire().await.unwrap();
        assert!(
            given_records(&mut conn, &["s".into()])
                .await
                .unwrap()
                .is_empty(),
            "nothing given yet"
        );
        let persona = crate::persona::work(&mut conn).await.unwrap();
        let rule = |rule: &str| Record {
            said: "always cargo add".into(),
            rule: rule.into(),
            ..Record::default()
        };
        let add = crate::persona::keep(&mut conn, persona, &rule("Add a crate with `cargo add`."))
            .await
            .unwrap();
        let ask =
            crate::persona::keep(&mut conn, persona, &rule("Ask before adding a dependency."))
                .await
                .unwrap();
        let other = crate::persona::keep(&mut conn, persona, &rule("Tests sit beside the code."))
            .await
            .unwrap();
        crate::persona::give(&mut conn, "s", ask, "start", Some("/w"), 0, None)
            .await
            .unwrap();
        crate::persona::give(&mut conn, "s", add, "tool", None, 0, None)
            .await
            .unwrap();
        // Given again after a compaction, and to another session: once.
        crate::persona::compacted(&mut conn, "s").await.unwrap();
        crate::persona::give(&mut conn, "s", ask, "start", Some("/w"), 0, None)
            .await
            .unwrap();
        crate::persona::give(&mut conn, "t", add, "start", None, 0, None)
            .await
            .unwrap();
        crate::persona::give(&mut conn, "u", other, "start", None, 0, None)
            .await
            .unwrap();
        assert_eq!(
            given_records(&mut conn, &["s".into(), "t".into()])
                .await
                .unwrap(),
            vec![
                (ask, "Ask before adding a dependency.".to_string()),
                (add, "Add a crate with `cargo add`.".to_string()),
            ]
        );
    }
}
