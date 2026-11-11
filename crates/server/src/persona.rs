//! The person's persona, as kelve keeps it and gives it (docs/persona.md):
//! the records made from their answers, kept here (`keep`); and the stage,
//! which gives them to their agent through kelve's hook at the moments they
//! apply (`at_moment`), chosen and said by `core::persona`, as a run given
//! a set of records is (`check_runs::give_records`). While a persona of
//! theirs is on and has an active record (`is_on`), the hook gives records
//! and no longer gives skills; everything else it does carries on. When
//! the person corrects their agent in a session that was given a record,
//! and says that record again, it's counted (`said_again`). Private: a
//! persona is never written to a file and never goes to the shared graph.

use std::collections::HashSet;

use kelve_core::hook::Agent;
use kelve_core::persona::{self, Moment, Record, Scope, State, When};
use kelve_core::views::{PersonaRecordView, PersonaView};
use kelve_store::persona as store;

use crate::error::{ApiError, ApiResult};
use crate::moment::MomentIn;
use crate::state::Shared;

/// Keeps records in a persona, the person's work persona when none is
/// named, made the first time a record is kept: their ids. For the stream
/// that makes records from the person's answers.
pub async fn keep(app: &Shared, persona: Option<i64>, records: &[Record]) -> ApiResult<Vec<i64>> {
    let mut tx = app.db.begin().await?;
    let persona = match persona {
        Some(p) => p,
        None => store::work(&mut tx).await?,
    };
    let mut ids = Vec::new();
    for r in records {
        ids.push(store::keep(&mut tx, persona, r).await?);
    }
    tx.commit().await?;
    Ok(ids)
}

/// The active records of the person's personas that are on, that could
/// apply to work in `cwd`'s repository.
pub async fn active(app: &Shared, cwd: &str) -> ApiResult<Vec<Record>> {
    let root = crate::agent_loop::repo_of(cwd).await;
    let mut conn = app.db.acquire().await?;
    Ok(store::live(&mut conn)
        .await?
        .into_iter()
        .filter(|r| r.scope.in_scope(&root))
        .collect())
}

/// Whether a persona of the person's is on and has an active record: then
/// kelve's hook gives records, and no longer gives skills.
pub async fn is_on(app: &Shared) -> ApiResult<bool> {
    let mut conn = app.db.acquire().await?;
    Ok(store::is_on(&mut conn).await?)
}

/// What the stage gives the session at a moment, and keeps that it did:
/// nothing at a moment it says nothing at. At the person's message, the
/// records SQLite's text search finds are those chosen from.
pub async fn at_moment(
    app: &Shared,
    session: &str,
    m: &MomentIn,
    agent: Option<Agent>,
) -> ApiResult<String> {
    let before = agent.is_some_and(|a| a.before_tool().is_some());
    let Some(when) = When::of(&m.what, before) else {
        return Ok(String::new());
    };
    let starts = agent.is_some_and(|a| a.on_start().is_some());
    let root = crate::agent_loop::repo_of(&m.cwd).await;
    let mut conn = app.db.acquire().await?;
    if when == When::Compacted {
        store::compacted(&mut conn, session).await?;
    }
    let mut records = store::live(&mut conn).await?;
    if when == When::Prompt {
        let found: HashSet<i64> = store::search(&mut conn, m.prompt.as_deref().unwrap_or_default())
            .await?
            .into_iter()
            .collect();
        // Without a start of its own, the session's lines come now: every
        // record could be one of them.
        if starts {
            records.retain(|r| found.contains(&r.id));
        }
    }
    let given = store::given(&mut conn, session).await?;
    let at = Moment {
        when,
        root: &root,
        file: m.file.as_deref(),
        tool: m.tool.as_deref(),
        command: m.command.as_deref(),
        asked: m.prompt.as_deref(),
    };
    let (text, gave) = persona::stage(&at, &records, &given, starts);
    for (record, how) in gave {
        store::give(&mut conn, session, record, how.name()).await?;
    }
    Ok(text)
}

/// The person corrected their agent: each record their session was given
/// that what they said says again is counted, for them to see it isn't
/// working.
pub async fn said_again(app: &Shared, session: &str, said: &str) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    for r in store::given_in(&mut conn, session).await? {
        if persona::said_again(&r, said) {
            store::said_again(&mut conn, r.id).await?;
        }
    }
    Ok(())
}

/// Records as a run is given them: a repository's are the run's copy's,
/// where the run works, and one not kept is numbered, so the hook can say
/// each once. Nothing else changes.
pub fn for_run(records: &[Record], work: &str) -> Vec<Record> {
    records
        .iter()
        .zip(1..)
        .map(|(r, n)| {
            let mut r = r.clone();
            if r.id == 0 {
                r.id = -n;
            }
            if let Scope::Repository { .. } = r.scope {
                r.scope = Scope::Repository {
                    root: work.to_string(),
                };
            }
            r
        })
        .collect()
}

// ---------------------------------------------------------------- the reader's

fn view(r: Record) -> PersonaRecordView {
    PersonaRecordView {
        id: r.id,
        said: r.said,
        about: r.about,
        rule: r.rule,
        why: r.why,
        example: r.example,
        scope: r.scope,
        situations: r.situations,
        state: r.state,
        handover: r.origin.handover,
        made: kelve_store::at(r.origin.at).into(),
        sent: r.used.sent,
        said_again: r.used.said_again,
        last_sent: r.used.last.map(|t| kelve_store::at(t).into()),
    }
}

/// The person's work persona, with every record, the newest first.
pub async fn page(app: &Shared) -> ApiResult<PersonaView> {
    let mut conn = app.db.acquire().await?;
    let work = store::personas(&mut conn)
        .await?
        .into_iter()
        .find(|p| p.kind == persona::Kind::Work.name());
    let Some(work) = work else {
        return Ok(PersonaView {
            id: None,
            name: "Work".into(),
            kind: persona::Kind::Work,
            on: true,
            records: Vec::new(),
        });
    };
    let records = store::records(&mut conn, work.id).await?;
    Ok(PersonaView {
        id: Some(work.id),
        name: work.name,
        kind: persona::Kind::Work,
        on: work.on,
        records: records.into_iter().map(view).collect(),
    })
}

/// One of the person's own records: never a placebo's.
async fn theirs(conn: &mut kelve_store::Conn, id: i64) -> ApiResult<Record> {
    let not_found =
        || ApiError::not_found("There's no such decision. Reload the page and try again.");
    let (persona, r) = store::one(conn, id).await?.ok_or_else(not_found)?;
    let placebo = store::personas(conn)
        .await?
        .into_iter()
        .any(|p| p.id == persona && p.kind == persona::Kind::Placebo.name());
    if placebo {
        return Err(not_found());
    }
    Ok(r)
}

/// The most a rule may be, in characters: one sentence.
const MOST_RULE: usize = 400;

/// The person rewords a record's rule: a new record, the old one kept,
/// superseded by it. The new one.
pub async fn reword(app: &Shared, id: i64, rule: &str) -> ApiResult<PersonaRecordView> {
    let rule = rule.split_whitespace().collect::<Vec<_>>().join(" ");
    if rule.is_empty() {
        return Err(ApiError::bad_request(
            "Write the decision in a sentence, then save it.",
        ));
    }
    if rule.chars().count() > MOST_RULE {
        return Err(ApiError::bad_request(format!(
            "Keep the decision to one sentence, under {MOST_RULE} characters."
        )));
    }
    let mut tx = app.db.begin().await?;
    theirs(&mut tx, id).await?;
    let new = store::reword(&mut tx, id, &rule).await?.ok_or_else(|| {
        ApiError::conflict("That decision was already changed. Reload the page to see it as it is.")
    })?;
    let (_, r) = store::one(&mut tx, new)
        .await?
        .ok_or_else(|| ApiError::internal("a reworded record wasn't there"))?;
    tx.commit().await?;
    Ok(view(r))
}

/// The person retires a record: it's kept, and never given again.
pub async fn retire(app: &Shared, id: i64) -> ApiResult<PersonaRecordView> {
    let mut tx = app.db.begin().await?;
    let r = theirs(&mut tx, id).await?;
    if r.state != State::Active {
        return Err(ApiError::conflict(
            "That decision was already changed. Reload the page to see it as it is.",
        ));
    }
    store::retire(&mut tx, id).await?;
    let (_, r) = store::one(&mut tx, id)
        .await?
        .ok_or_else(|| ApiError::internal("a retired record wasn't there"))?;
    tx.commit().await?;
    Ok(view(r))
}

/// The person widens or narrows where a record applies.
pub async fn set_scope(app: &Shared, id: i64, scope: Scope) -> ApiResult<PersonaRecordView> {
    let scope = match scope {
        Scope::Everywhere => Scope::Everywhere,
        Scope::Repository { root } => {
            let root = root.trim().trim_end_matches('/').to_string();
            if !root.starts_with('/') && root.chars().nth(1) != Some(':') {
                return Err(ApiError::bad_request(
                    "Choose the repository by its folder, from the top of the disk.",
                ));
            }
            Scope::Repository { root }
        }
        Scope::Files { pattern } => {
            let pattern = pattern.trim().to_string();
            if pattern.is_empty() || pattern.chars().count() > 200 {
                return Err(ApiError::bad_request(
                    "Say which files, as a pattern such as *.rs, then save it.",
                ));
            }
            Scope::Files { pattern }
        }
    };
    let mut tx = app.db.begin().await?;
    theirs(&mut tx, id).await?;
    store::set_scope(&mut tx, id, &scope).await?;
    let (_, r) = store::one(&mut tx, id)
        .await?
        .ok_or_else(|| ApiError::internal("a record wasn't there"))?;
    tx.commit().await?;
    Ok(view(r))
}
