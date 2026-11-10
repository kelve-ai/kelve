//! The person's skills, and each one's parts, as kelve keeps them beside the
//! files (docs/skills.md): what kind each skill is, and what each part's
//! checks found. The files are the source of truth for the words; a part is
//! known by its normalised heading, so an edited heading is a new part.

use crate::{Conn, Result, now};

/// A skill, as kelve keeps it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Skill {
    pub id: i64,
    /// Its folder name.
    pub name: String,
    /// `like`, `do` or `project`.
    pub kind: String,
    /// For a `like` skill, the kind of work it's for; '' for the others.
    pub work: String,
    /// The project it's in, for a `project` skill; '' for the person's own.
    pub root: String,
    /// `made`, `suggested` or `not_now`.
    pub state: String,
    /// A suggestion's draft in full, and why it's suggested.
    pub draft: Option<String>,
    pub why: Option<String>,
    pub made_at: i64,
    pub updated_at: i64,
}

/// A skill to keep: one the person has, or one suggested.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewSkill<'a> {
    pub name: &'a str,
    pub kind: &'a str,
    pub work: &'a str,
    pub root: &'a str,
    /// For a suggestion: its draft and why. None for a skill the person has.
    pub suggested: Option<(&'a str, &'a str)>,
}

const SKILL: &str =
    "select id, name, kind, work, root, state, draft, why, made_at, updated_at from skills";

/// Keeps a skill, by its folder and project: its id. A skill kept already
/// keeps its id, and is brought up to date. One the person has stays theirs
/// though it's suggested again.
pub async fn add(conn: &mut Conn, skill: &NewSkill<'_>) -> Result<i64> {
    let (state, draft, why) = match skill.suggested {
        Some((draft, why)) => ("suggested", Some(draft), Some(why)),
        None => ("made", None, None),
    };
    let at = now();
    Ok(sqlx::query_scalar(
        "insert into skills (name, kind, work, root, state, draft, why, made_at, updated_at)
         values (?, ?, ?, ?, ?, ?, ?, ?, ?)
         on conflict (root, name) do update set
           kind = excluded.kind, work = excluded.work, updated_at = excluded.updated_at,
           state = case when skills.state = 'made' then 'made' else excluded.state end,
           draft = case when skills.state = 'made' and excluded.state != 'made' then skills.draft else excluded.draft end,
           why = case when skills.state = 'made' and excluded.state != 'made' then skills.why else excluded.why end
         returning id",
    )
    .bind(skill.name)
    .bind(skill.kind)
    .bind(skill.work)
    .bind(skill.root)
    .bind(state)
    .bind(draft)
    .bind(why)
    .bind(at)
    .bind(at)
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn get(conn: &mut Conn, id: i64) -> Result<Option<Skill>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{SKILL} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// A skill by its folder name, in a project or ('') the person's own.
pub async fn by_name(conn: &mut Conn, root: &str, name: &str) -> Result<Option<Skill>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SKILL} where root = ? and name = ?"
    )))
    .bind(root)
    .bind(name)
    .fetch_optional(&mut *conn)
    .await?)
}

/// Every skill in a state, by name: `made` for the skills page's own
/// groups, `suggested` for its suggestions.
pub async fn all(conn: &mut Conn, state: &str) -> Result<Vec<Skill>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SKILL} where state = ? order by kind, name"
    )))
    .bind(state)
    .fetch_all(&mut *conn)
    .await?)
}

/// Forgets what checks found of a skill's parts, for a skill that's never
/// checked: no check, no verdict, no signal, each part as it was before any
/// check of it. How many parts had something to forget.
pub async fn forget_checks(conn: &mut Conn, skill: i64) -> Result<u64> {
    use sqlx::Connection;
    let mut tx = conn.begin_with("begin immediate").await?;
    sqlx::query("delete from check_verdicts where part in (select id from parts where skill = ?)")
        .bind(skill)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from checks where part in (select id from parts where skill = ?)")
        .bind(skill)
        .execute(&mut *tx)
        .await?;
    let changed = sqlx::query(
        "update parts set state = 'unchecked', checked_at = null, note = null, wording = null,
                kept = 0, tried = null, batch = null, signal = null, signal_for = null
          where skill = ? and (state != 'unchecked' or checked_at is not null or note is not null
                or wording is not null or kept != 0 or tried is not null or batch is not null
                or signal is not null or signal_for is not null)",
    )
    .bind(skill)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    Ok(changed)
}

/// The person's `like` skill for a kind of work, when they have one.
pub async fn like_for(conn: &mut Conn, work: &str) -> Result<Option<Skill>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SKILL} where kind = 'like' and work = ? and root = '' and state = 'made'
          order by id limit 1"
    )))
    .bind(work)
    .fetch_optional(&mut *conn)
    .await?)
}

/// Makes a suggested skill the person's, or turns it down (`not_now`).
pub async fn set_state(conn: &mut Conn, id: i64, state: &str) -> Result<bool> {
    let done = sqlx::query(
        "update skills set state = ?, updated_at = ?,
           draft = case when ? = 'made' then null else draft end
         where id = ?",
    )
    .bind(state)
    .bind(now())
    .bind(state)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Forgets a skill, and with it its parts and what their checks found.
pub async fn forget(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query("delete from skills where id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// A part of a skill, as kelve keeps it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Part {
    pub id: i64,
    pub skill: i64,
    /// Its heading, normalised: what it's known by.
    pub key: String,
    pub heading: String,
    /// `like`, `steps`, `watch`, or ''.
    pub section: String,
    pub body_hash: String,
    /// `unchecked`, `running`, `works`, `no_difference` or `failed`.
    pub state: String,
    pub checked_at: Option<i64>,
    pub note: Option<String>,
    pub wording: Option<String>,
    /// The person kept it though it made no difference.
    pub kept: bool,
    pub seen_at: i64,
    pub removed_at: Option<i64>,
    /// The hash of the text its check was last started for.
    pub tried: Option<String>,
    /// Its signal, as JSON (`core::skills::signal`), `{}` when nothing in
    /// code can show it, and the hash of the text it was proposed for.
    pub signal: Option<String>,
    pub signal_for: Option<String>,
    /// The batch its check is in now, when one has started.
    pub batch: Option<i64>,
    /// The model that check was asked for on, by its ID, when it was asked
    /// for on one of its own: none for the model Settings names.
    pub check_model: Option<String>,
}

/// A part as it's read from the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenPart<'a> {
    pub key: &'a str,
    pub heading: &'a str,
    pub section: &'a str,
    pub body_hash: &'a str,
}

const PART: &str = "select id, skill, key, heading, section, body_hash, state, checked_at, note,
     wording, kept, seen_at, removed_at, tried, signal, signal_for, batch, check_model from parts";

/// The parts of a skill as its file reads now: each kept, by its key, with
/// its id; one whose words changed is to be checked again, and one no
/// longer in the file is kept as removed, with what its checks found. The
/// hash is of the words alone (`core::skills::part_hash`), so whitespace
/// moving changes nothing here; and one of another length was written by
/// an older kelve, which hashed differently, so it isn't a change either.
pub async fn seen(conn: &mut Conn, skill: i64, parts: &[SeenPart<'_>]) -> Result<Vec<i64>> {
    let at = now();
    let mut ids = Vec::with_capacity(parts.len());
    for p in parts {
        let id: i64 = sqlx::query_scalar(
            "insert into parts (skill, key, heading, section, body_hash, seen_at)
             values (?, ?, ?, ?, ?, ?)
             on conflict (skill, key) do update set
               heading = excluded.heading, section = excluded.section,
               seen_at = excluded.seen_at, removed_at = null,
               state = case when parts.body_hash != excluded.body_hash and parts.state != 'running'
                            and length(parts.body_hash) = length(excluded.body_hash)
                            then 'unchecked' else parts.state end,
               kept = case when parts.body_hash != excluded.body_hash
                           and length(parts.body_hash) = length(excluded.body_hash)
                           then 0 else parts.kept end,
               body_hash = excluded.body_hash
             returning id",
        )
        .bind(skill)
        .bind(p.key)
        .bind(p.heading)
        .bind(p.section)
        .bind(p.body_hash)
        .bind(at)
        .fetch_one(&mut *conn)
        .await?;
        ids.push(id);
    }
    let keys: Vec<&str> = parts.iter().map(|p| p.key).collect();
    let gone: Vec<(i64, String)> =
        sqlx::query_as("select id, key from parts where skill = ? and removed_at is null")
            .bind(skill)
            .fetch_all(&mut *conn)
            .await?;
    for (id, key) in gone {
        if !keys.contains(&key.as_str()) {
            remove(conn, id).await?;
        }
    }
    Ok(ids)
}

/// A skill's parts, in the order they were first seen; those removed only
/// when asked.
pub async fn parts(conn: &mut Conn, skill: i64, removed_too: bool) -> Result<Vec<Part>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PART} where skill = ? and (? or removed_at is null) order by id"
    )))
    .bind(skill)
    .bind(removed_too)
    .fetch_all(&mut *conn)
    .await?)
}

pub async fn part(conn: &mut Conn, id: i64) -> Result<Option<Part>> {
    Ok(
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{PART} where id = ?")))
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// What a part's check found: its state, a line on what happened, and the
/// clearer wording the agent suggested, if it did.
pub async fn checked(
    conn: &mut Conn,
    id: i64,
    state: &str,
    note: Option<&str>,
    wording: Option<&str>,
) -> Result<()> {
    let at = (state != "running" && state != "unchecked").then(now);
    sqlx::query(
        "update parts set state = ?, checked_at = coalesce(?, checked_at),
           note = coalesce(?, note), wording = ?
         where id = ?",
    )
    .bind(state)
    .bind(at)
    .bind(note)
    .bind(wording)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A debrief said the agent followed a part in a piece of real work, or
/// didn't: kept once per part and debrief, as the debrief last said.
pub async fn record_held(
    conn: &mut Conn,
    part: i64,
    debrief: i64,
    followed: bool,
    how: &str,
) -> Result<()> {
    sqlx::query(
        "insert into part_held (part, debrief, followed, how, at) values (?, ?, ?, ?, ?)
         on conflict (part, debrief) do update set followed = excluded.followed, how = excluded.how",
    )
    .bind(part)
    .bind(debrief)
    .bind(followed)
    .bind(how)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// How often each part of a skill held in real work, and how often it
/// didn't: by part id.
pub async fn held_counts(conn: &mut Conn, skill: i64) -> Result<Vec<(i64, i64, i64)>> {
    Ok(sqlx::query_as(
        "select p.id, coalesce(sum(h.followed), 0), coalesce(sum(not h.followed), 0)
           from parts p join part_held h on h.part = p.id
          where p.skill = ? group by p.id",
    )
    .bind(skill)
    .fetch_all(&mut *conn)
    .await?)
}

/// The files of the work each part of a skill held in, by part id: the
/// handovers of past tasks its check found it changed, and of real work
/// where the agent followed it. What a verified run reads the kind of work
/// a part held on from.
pub async fn held_in(conn: &mut Conn, skill: i64) -> Result<Vec<(i64, i64, String)>> {
    Ok(sqlx::query_as(
        "select distinct w.part, f.handover, f.path
           from (select c.part as part, t.handover as handover
                   from checks c join past_tasks t on t.id = c.task
                   join parts p on p.id = c.part
                  where p.skill = ? and c.verdict = 'works' and t.handover is not null
                 union
                 select h.part, d.handover
                   from part_held h join debriefs d on d.id = h.debrief
                   join parts p on p.id = h.part
                  where p.skill = ? and h.followed = 1 and d.handover is not null) w
           join handover_files f on f.handover = w.handover
          order by w.part, f.handover, f.path",
    )
    .bind(skill)
    .bind(skill)
    .fetch_all(&mut *conn)
    .await?)
}

/// What each part of a skill did in real work lately, by part id: how often
/// it was followed since a time, and whether the latest piece of work that
/// tested it followed it, with that work's title.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Followed {
    pub part: i64,
    pub since: i64,
    pub last_followed: bool,
    pub last_title: String,
}

pub async fn followed(conn: &mut Conn, skill: i64, since: i64) -> Result<Vec<Followed>> {
    Ok(sqlx::query_as(
        "select p.id as part,
                coalesce(sum(case when h.followed = 1 and h.at >= ? then 1 else 0 end), 0) as since,
                (select l.followed from part_held l where l.part = p.id
                  order by l.at desc, l.rowid desc limit 1) = 1 as last_followed,
                coalesce((select d.title from part_held l join debriefs d on d.id = l.debrief
                  where l.part = p.id order by l.at desc, l.rowid desc limit 1), '') as last_title
           from parts p join part_held h on h.part = p.id
          where p.skill = ? and p.removed_at is null group by p.id",
    )
    .bind(since)
    .bind(skill)
    .fetch_all(&mut *conn)
    .await?)
}

/// Each time a part the person taught was followed in real work since a
/// time, the latest first: the skill's name, the part's heading, and the
/// work's title.
pub async fn followed_since(conn: &mut Conn, since: i64) -> Result<Vec<(String, String, String)>> {
    Ok(sqlx::query_as(
        "select s.name, p.heading, d.title
           from part_held h join parts p on p.id = h.part
           join skills s on s.id = p.skill join debriefs d on d.id = h.debrief
          where h.followed = 1 and h.at >= ? and p.removed_at is null and s.state = 'made'
          order by h.at desc, h.rowid desc",
    )
    .bind(since)
    .fetch_all(&mut *conn)
    .await?)
}

/// A part's check started, for its text as it is: when checks run by
/// themselves, it isn't started again till the text changes.
pub async fn tried(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query("update parts set tried = body_hash where id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// A part's signal, for the text it was proposed for: `{}` when nothing
/// in code can show it.
pub async fn set_signal(conn: &mut Conn, id: i64, signal: &str, body_hash: &str) -> Result<()> {
    sqlx::query("update parts set signal = ?, signal_for = ? where id = ?")
        .bind(signal)
        .bind(body_hash)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// A part's check starts a batch, on a model of its own when it was asked
/// for on one.
pub async fn in_batch(conn: &mut Conn, id: i64, batch: i64, model: Option<&str>) -> Result<()> {
    sqlx::query("update parts set batch = ?, check_model = ? where id = ?")
        .bind(batch)
        .bind(model)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The person keeps a part that made no difference.
pub async fn keep_anyway(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query("update parts set kept = 1 where id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// A part gone from its skill.
pub async fn remove(conn: &mut Conn, id: i64) -> Result<()> {
    sqlx::query("update parts set removed_at = ? where id = ? and removed_at is null")
        .bind(now())
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use crate::memory;

    fn seen_part<'a>(key: &'a str, hash: &'a str) -> SeenPart<'a> {
        SeenPart {
            key,
            heading: key,
            section: "like",
            body_hash: hash,
        }
    }

    #[tokio::test]
    async fn a_skill_is_kept_once_and_a_suggestion_never_takes_one_over() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let rust = NewSkill {
            name: "rust",
            kind: "like",
            work: "rust",
            ..NewSkill::default()
        };
        let id = add(&mut conn, &rust).await.expect("kept");
        assert_eq!(add(&mut conn, &rust).await.expect("again"), id);
        let suggested = NewSkill {
            suggested: Some(("---\nname: rust\n---", "It came up twice.")),
            ..rust.clone()
        };
        assert_eq!(add(&mut conn, &suggested).await.expect("suggested"), id);
        let s = get(&mut conn, id).await.expect("read").expect("there");
        assert_eq!((s.state.as_str(), s.draft), ("made", None));
        assert_eq!(
            like_for(&mut conn, "rust")
                .await
                .expect("read")
                .map(|s| s.id),
            Some(id)
        );

        let retry = NewSkill {
            name: "retry-network-calls",
            kind: "do",
            suggested: Some(("---\nname: retry-network-calls\n---", "Twice now.")),
            ..NewSkill::default()
        };
        let other = add(&mut conn, &retry).await.expect("suggested");
        let listed: Vec<i64> = all(&mut conn, "suggested")
            .await
            .expect("listed")
            .iter()
            .map(|s| s.id)
            .collect();
        assert_eq!(listed, vec![other]);
        assert!(set_state(&mut conn, other, "made").await.expect("made"));
        let made = get(&mut conn, other).await.expect("read").expect("there");
        assert_eq!((made.state.as_str(), made.draft), ("made", None));
        assert_eq!(all(&mut conn, "made").await.expect("listed").len(), 2);
        assert!(
            by_name(&mut conn, "", "rust")
                .await
                .expect("read")
                .is_some()
        );
        assert!(
            by_name(&mut conn, "/w", "rust")
                .await
                .expect("read")
                .is_none(),
            "a project's skills are its own"
        );
        forget(&mut conn, other).await.expect("forgotten");
        assert!(get(&mut conn, other).await.expect("read").is_none());
    }

    #[tokio::test]
    async fn parts_are_known_by_heading_and_checked_again_when_changed() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let skill = add(
            &mut conn,
            &NewSkill {
                name: "rust",
                kind: "like",
                work: "rust",
                ..NewSkill::default()
            },
        )
        .await
        .expect("kept");
        let ids = seen(
            &mut conn,
            skill,
            &[
                seen_part("errors are one enum", "a"),
                seen_part("exit 1", "b"),
            ],
        )
        .await
        .expect("seen");
        checked(&mut conn, ids[0], "works", Some("Changed 3 of 4."), None)
            .await
            .expect("checked");
        checked(
            &mut conn,
            ids[1],
            "no_difference",
            Some("It did it anyway."),
            None,
        )
        .await
        .expect("checked");
        keep_anyway(&mut conn, ids[1]).await.expect("kept");

        // The first unchanged, the second reworded, a third added.
        let again = seen(
            &mut conn,
            skill,
            &[
                seen_part("errors are one enum", "a"),
                seen_part("exit 1", "c"),
                seen_part("fix clippy warnings", "d"),
            ],
        )
        .await
        .expect("seen");
        assert_eq!(&again[..2], &ids[..]);
        let first = part(&mut conn, ids[0]).await.expect("read").expect("there");
        assert_eq!(first.state, "works");
        assert!(first.checked_at.is_some());
        let second = part(&mut conn, ids[1]).await.expect("read").expect("there");
        assert_eq!((second.state.as_str(), second.kept), ("unchecked", false));
        assert_eq!(second.note.as_deref(), Some("It did it anyway."));

        // One taken out of the file.
        seen(
            &mut conn,
            skill,
            &[
                seen_part("errors are one enum", "a"),
                seen_part("exit 1", "c"),
            ],
        )
        .await
        .expect("seen");
        assert_eq!(parts(&mut conn, skill, false).await.expect("read").len(), 2);
        let all = parts(&mut conn, skill, true).await.expect("read");
        assert_eq!(all.len(), 3);
        assert!(all[2].removed_at.is_some());
        // Back in the file: a part again, not a new one.
        let back = seen(&mut conn, skill, &[seen_part("fix clippy warnings", "d")])
            .await
            .expect("seen");
        assert_eq!(back, vec![all[2].id]);
        assert_eq!(parts(&mut conn, skill, false).await.expect("read").len(), 1);

        forget(&mut conn, skill).await.expect("forgotten");
        assert!(part(&mut conn, ids[0]).await.expect("read").is_none());
    }

    #[tokio::test]
    async fn a_hash_of_another_length_is_an_older_kelves_and_changes_nothing() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let skill = add(
            &mut conn,
            &NewSkill {
                name: "rust",
                kind: "like",
                work: "rust",
                ..NewSkill::default()
            },
        )
        .await
        .expect("kept");
        // Hashed by an older kelve, sixteen characters, and checked.
        let ids = seen(&mut conn, skill, &[seen_part("exit 1", "0123456789abcdef")])
            .await
            .expect("seen");
        checked(&mut conn, ids[0], "works", Some("Changed 3 of 4."), None)
            .await
            .expect("checked");
        keep_anyway(&mut conn, ids[0]).await.expect("kept");
        // Hashed by this one: the words aren't known to have changed.
        seen(
            &mut conn,
            skill,
            &[seen_part("exit 1", "0123456789abcdef0123")],
        )
        .await
        .expect("seen");
        let p = part(&mut conn, ids[0]).await.expect("read").expect("there");
        assert_eq!((p.state.as_str(), p.kept), ("works", true));
        assert_eq!(p.body_hash, "0123456789abcdef0123");
        // The same length and different: the words changed.
        seen(
            &mut conn,
            skill,
            &[seen_part("exit 1", "fedcba9876543210fedc")],
        )
        .await
        .expect("seen");
        let p = part(&mut conn, ids[0]).await.expect("read").expect("there");
        assert_eq!((p.state.as_str(), p.kept), ("unchecked", false));
    }
}
