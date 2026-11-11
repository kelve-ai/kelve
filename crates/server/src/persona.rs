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
use kelve_core::persona::{self, Expansion, Moment, Past, Record, Scope, State, When, Whose};
use kelve_core::views::{
    PersonaEditedView, PersonaInputView, PersonaMoment, PersonaRecordView, PersonaSummaryView,
    PersonaTriedView, PersonaTryIn, PersonaTryView, PersonaView, PersonasView, ServerEvent,
};
use kelve_store::persona as store;

use crate::error::{ApiError, ApiResult};
use crate::moment::MomentIn;
use crate::state::Shared;

/// Keeps records in a persona, the one that's on when none is named (the
/// person's work persona, made the first time a record is kept): their
/// ids. The person's answers come in through `expand::take`.
pub async fn keep(app: &Shared, persona: Option<i64>, records: &[Record]) -> ApiResult<Vec<i64>> {
    let mut tx = app.db.begin().await?;
    let persona = match persona {
        Some(p) => p,
        None => store::current(&mut tx).await?,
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
/// records SQLite's text search finds are those chosen whole from. Just
/// after a tool call that edited or ran something, first what came of it
/// for each rule it was about, held or broken (`persona::outcomes`). What
/// the call writes or runs is tested and dropped: never kept, never
/// logged.
pub async fn at_moment(
    app: &Shared,
    session: &str,
    m: &MomentIn,
    agent: Option<Agent>,
) -> ApiResult<String> {
    let before = agent.is_some_and(|a| a.before_tool().is_some());
    let done = matches!(m.what.as_str(), "read" | "edit" | "ran");
    let when = When::of(&m.what, before);
    if when.is_none() && !done {
        return Ok(String::new());
    }
    let starts = agent.is_some_and(|a| a.on_start().is_some());
    let root = crate::agent_loop::repo_of(&m.cwd).await;
    let mut conn = app.db.acquire().await?;
    if when == Some(When::Compacted) {
        store::compacted(&mut conn, session).await?;
    }
    let records = store::live(&mut conn).await?;
    let mut past = store::past(&mut conn, session).await?;
    if past.since.is_none() {
        store::began(&mut conn, session).await?;
        past.since = Some(kelve_store::now());
    }
    let found: Option<Vec<i64>> = match when {
        Some(When::Prompt) => {
            Some(store::search(&mut conn, m.prompt.as_deref().unwrap_or_default()).await?)
        }
        _ => None,
    };
    let call = m
        .call
        .as_deref()
        .or_else(|| m.step.as_ref().and_then(|s| s.call.as_deref()));
    let at = Moment {
        file: m.file.as_deref(),
        tool: m.tool.as_deref(),
        command: m.command.as_deref(),
        asked: m.prompt.as_deref(),
        writes: m.writes.as_ref(),
        done,
        call,
        found: found.as_deref(),
        now: kelve_store::now(),
        ..Moment::new(when.unwrap_or(When::Tool), &root)
    };
    if done {
        for o in persona::outcomes(&at, &records, &past) {
            store::outcome(&mut conn, session, &o, call).await?;
        }
    }
    if when.is_none() {
        return Ok(String::new());
    }
    let (text, gave) = persona::stage(&at, &records, &past, starts);
    for (record, way) in gave {
        store::give(
            &mut conn,
            session,
            record,
            way.name(),
            Some(&root),
            past.calls,
            call,
        )
        .await?;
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

fn input_view(i: store::Input) -> PersonaInputView {
    let work: kelve_core::expand::Work = serde_json::from_str(&i.work).unwrap_or_default();
    PersonaInputView {
        id: i.id,
        said: i.said,
        question: work.question,
        did: work.did,
        handover: i.handover,
        decision: i.decision,
        made: kelve_store::at(i.made).into(),
    }
}

fn view(r: Record, inputs: Vec<store::Input>) -> PersonaRecordView {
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
        group: r.group,
        when: r.when,
        whose: r.whose,
        expansion: r.expansion,
        decision: r.origin.decision,
        inputs: inputs.into_iter().map(input_view).collect(),
        held: Some(r.used.held),
        broken: Some(r.used.broken),
        not_working: r.used.not_working(),
    }
}

/// A record as the reader shows it, with the inputs it rests on.
async fn view_of(conn: &mut kelve_store::Conn, r: Record) -> ApiResult<PersonaRecordView> {
    let inputs = store::inputs_of(conn, r.id).await?;
    Ok(view(r, inputs))
}

/// One of the person's personas, with every record, the newest first, and
/// their answers still being written down: the one named, else the one
/// that's on, else the first of theirs.
pub async fn page(app: &Shared, persona: Option<i64>) -> ApiResult<PersonaView> {
    let mut conn = app.db.acquire().await?;
    let theirs: Vec<store::Persona> = store::personas(&mut conn)
        .await?
        .into_iter()
        .filter(|p| p.kind != persona::Kind::Placebo.name())
        .collect();
    let chosen = match persona {
        Some(id) => Some(theirs.iter().find(|p| p.id == id).ok_or_else(no_persona)?),
        None => theirs.iter().find(|p| p.on).or(theirs.first()),
    };
    let Some(p) = chosen else {
        return Ok(PersonaView {
            id: None,
            name: "Work".into(),
            kind: persona::Kind::Work,
            on: true,
            records: Vec::new(),
            waiting: Vec::new(),
        });
    };
    let mut records = Vec::new();
    for r in store::records(&mut conn, p.id).await? {
        records.push(view_of(&mut conn, r).await?);
    }
    let waiting = store::inputs_waiting(&mut conn, p.id)
        .await?
        .into_iter()
        .map(input_view)
        .collect();
    Ok(PersonaView {
        id: Some(p.id),
        name: p.name.clone(),
        kind: persona::Kind::parse(&p.kind).unwrap_or(persona::Kind::Work),
        on: p.on,
        records,
        waiting,
    })
}

fn no_persona() -> ApiError {
    ApiError::not_found("There's no such persona. Reload the page and try again.")
}

/// One of the person's own records: never a placebo's.
async fn theirs(conn: &mut kelve_store::Conn, id: i64) -> ApiResult<Record> {
    let not_found = || ApiError::not_found("There's no such rule. Reload the page and try again.");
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

/// A rule as the person wrote it: on one line, one sentence.
fn their_rule(rule: &str) -> ApiResult<String> {
    let rule = rule.split_whitespace().collect::<Vec<_>>().join(" ");
    if rule.is_empty() {
        return Err(ApiError::bad_request(
            "Write the rule in a sentence, then save it.",
        ));
    }
    let rule = kelve_core::redact::redact(&rule);
    if rule.chars().count() > MOST_RULE {
        return Err(ApiError::bad_request(format!(
            "Keep the rule to one sentence, under {MOST_RULE} characters."
        )));
    }
    Ok(rule)
}

/// What the person's agent is now told of a rule they changed or added,
/// and when, in a sentence: as it's found now, until kelve's model has
/// written how it's found from their words.
pub fn told(r: &Record, added: bool) -> String {
    let done = if added { "Added." } else { "Updated." };
    let when = r.when.trim().trim_end_matches('.');
    if when.is_empty() {
        let start = crate::expand::start_when(&r.scope);
        let start = start.trim_end_matches('.');
        let mut c = start.chars();
        let start = match c.next() {
            Some(f) => format!("{}{}", f.to_lowercase(), c.as_str()),
            None => String::new(),
        };
        return format!(
            "{done} Your agent is told this {start}, from its next session. kelve is working out when else to give it."
        );
    }
    let mut c = when.chars();
    let when = match c.next() {
        Some(f) => format!("{}{}", f.to_lowercase(), c.as_str()),
        None => String::new(),
    };
    format!("{done} Your agent is told this {when}, from its next session.")
}

/// The most a rule may be, in characters: one sentence.
const MOST_RULE: usize = kelve_core::expand::MOST_RULE;

/// The person changes a rule's words: a new record in their words, the old
/// one kept, superseded by it. Their agent is given the new words at once,
/// found as the old ones were, while kelve's model writes how they're found
/// again. The new one, and what the agent is told of it.
pub async fn reword(app: &Shared, id: i64, rule: &str) -> ApiResult<PersonaEditedView> {
    let rule = their_rule(rule)?;
    let mut tx = app.db.begin().await?;
    theirs(&mut tx, id).await?;
    let new = store::reword(&mut tx, id, &rule).await?.ok_or_else(|| {
        ApiError::conflict("That rule was already changed. Reload the page to see it as it is.")
    })?;
    tx.commit().await?;
    crate::expand::again(app, new, &rule).await?;
    edited(app, new, false).await
}

/// The person adds a rule in their own words, to the persona that's on, or
/// the one named: given at once, everywhere, while kelve's model works out
/// when else to give it and its group.
pub async fn add(app: &Shared, persona: Option<i64>, rule: &str) -> ApiResult<PersonaEditedView> {
    let rule = their_rule(rule)?;
    let mut tx = app.db.begin().await?;
    let persona = match persona {
        Some(p) => {
            let theirs = store::personas(&mut tx)
                .await?
                .into_iter()
                .any(|x| x.id == p && x.kind != persona::Kind::Placebo.name());
            if !theirs {
                return Err(no_persona());
            }
            p
        }
        None => store::current(&mut tx).await?,
    };
    let r = Record {
        said: rule.clone(),
        rule: rule.clone(),
        scope: Scope::Everywhere,
        whose: Whose::Person,
        expansion: Expansion::Waiting,
        ..Record::default()
    };
    let new = store::keep(&mut tx, persona, &r).await?;
    tx.commit().await?;
    crate::expand::again(app, new, &rule).await?;
    edited(app, new, true).await
}

async fn edited(app: &Shared, id: i64, added: bool) -> ApiResult<PersonaEditedView> {
    let mut conn = app.db.acquire().await?;
    let (_, r) = store::one(&mut conn, id)
        .await?
        .ok_or_else(|| ApiError::internal("a rule just kept wasn't there"))?;
    let told = told(&r, added);
    let record = view_of(&mut conn, r).await?;
    drop(conn);
    app.publish(ServerEvent::Persona);
    Ok(PersonaEditedView { record, told })
}

/// The person removes a rule: it's kept, retired, and never given again.
pub async fn retire(app: &Shared, id: i64) -> ApiResult<PersonaRecordView> {
    let mut tx = app.db.begin().await?;
    let r = theirs(&mut tx, id).await?;
    if r.state != State::Active {
        return Err(ApiError::conflict(
            "That rule was already changed. Reload the page to see it as it is.",
        ));
    }
    store::retire(&mut tx, id).await?;
    let (_, r) = store::one(&mut tx, id)
        .await?
        .ok_or_else(|| ApiError::internal("a retired record wasn't there"))?;
    let v = view_of(&mut tx, r).await?;
    tx.commit().await?;
    app.publish(ServerEvent::Persona);
    Ok(v)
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
    let v = view_of(&mut tx, r).await?;
    tx.commit().await?;
    app.publish(ServerEvent::Persona);
    Ok(v)
}

// ---------------------------------------------------------------- trying a moment

/// Trying a moment: the rules the person's agent would be given for a
/// situation they might ask about, a file it might use or a command it
/// might run, and at which moment, chosen by the stage's own code
/// (`core::persona::stage`) from the persona that's on; and how much of
/// the start's room their lines take. Nothing is kept, and nothing is
/// counted as sent.
pub async fn try_it(app: &Shared, t: PersonaTryIn) -> ApiResult<PersonaTryView> {
    let some = |o: &Option<String>| {
        o.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let (situation, file, command) = (some(&t.situation), some(&t.file), some(&t.command));
    if situation.is_none() && file.is_none() && command.is_none() {
        return Err(ApiError::bad_request(
            "Say what your agent might be asked, or name a file, to try it.",
        ));
    }
    let mut conn = app.db.acquire().await?;
    let root = match some(&t.root) {
        Some(r) => r.trim_end_matches('/').to_string(),
        None => store::last_root(&mut conn).await?.unwrap_or_default(),
    };
    let records = store::live(&mut conn).await?;
    let mut lines: Vec<PersonaTriedView> = Vec::new();
    // A rule given as a line at the start and whole later shows at the
    // later moment, which says more of why it's given.
    let tried =
        |gave: Vec<(i64, persona::Way)>, at: PersonaMoment, lines: &mut Vec<PersonaTriedView>| {
            for (id, _) in gave {
                match lines.iter_mut().find(|l| l.id == id) {
                    Some(l) => l.at = at,
                    None => {
                        if let Some(r) = records.iter().find(|r| r.id == id) {
                            lines.push(PersonaTriedView {
                                id,
                                rule: r.rule.clone(),
                                at,
                            });
                        }
                    }
                }
            }
        };
    let (start_text, start) = persona::stage(
        &moment(When::Start, &root, None, None, None),
        &records,
        &Past::default(),
        true,
    );
    tried(start, PersonaMoment::Start, &mut lines);
    if let Some(asked) = situation.as_deref() {
        let found: HashSet<i64> = store::search(&mut conn, asked).await?.into_iter().collect();
        let matched: Vec<Record> = records
            .iter()
            .filter(|r| found.contains(&r.id))
            .cloned()
            .collect();
        let (_, gave) = persona::stage(
            &moment(When::Prompt, &root, None, None, Some(asked)),
            &matched,
            &Past::default(),
            true,
        );
        tried(gave, PersonaMoment::Message, &mut lines);
    }
    if file.is_some() || command.is_some() {
        let (_, gave) = persona::stage(
            &moment(When::Tool, &root, file.as_deref(), command.as_deref(), None),
            &records,
            &Past::default(),
            true,
        );
        tried(gave, PersonaMoment::Tool, &mut lines);
    }
    #[allow(clippy::cast_possible_truncation)]
    Ok(PersonaTryView {
        root,
        lines,
        room_used: start_text.chars().count().min(u32::MAX as usize) as u32,
        room: persona::START_ROOM as u32,
    })
}

/// A moment to try, as the stage reads one: a command is the shell's.
fn moment<'a>(
    when: When,
    root: &'a str,
    file: Option<&'a str>,
    command: Option<&'a str>,
    asked: Option<&'a str>,
) -> Moment<'a> {
    Moment {
        file,
        tool: command.map(|_| "Bash"),
        command,
        asked,
        ..Moment::new(when, root)
    }
}

// ---------------------------------------------------------------- personas

fn their_name(name: &str) -> ApiResult<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > 60 {
        return Err(ApiError::bad_request(
            "Give it a name of a few words, under 60 characters.",
        ));
    }
    Ok(name)
}

/// The person's personas, with how many rules each has and where each has
/// been given: never a placebo.
pub async fn personas(app: &Shared) -> ApiResult<PersonasView> {
    let mut conn = app.db.acquire().await?;
    let mut out = Vec::new();
    for p in store::personas(&mut conn).await? {
        if p.kind == persona::Kind::Placebo.name() {
            continue;
        }
        out.push(PersonaSummaryView {
            id: p.id,
            rules: store::active_count(&mut conn, p.id).await?,
            given_in: store::given_where(&mut conn, p.id).await?,
            name: p.name,
            kind: persona::Kind::parse(&p.kind).unwrap_or(persona::Kind::Work),
            on: p.on,
        });
    }
    Ok(PersonasView { personas: out })
}

/// The person makes a persona, off, with no rules; their work persona is
/// made first, when they have none.
pub async fn make(app: &Shared, name: &str) -> ApiResult<PersonasView> {
    let name = their_name(name)?;
    {
        let mut tx = app.db.begin().await?;
        store::work(&mut tx).await?;
        store::make(&mut tx, &name, persona::Kind::Fun, false).await?;
        tx.commit().await?;
    }
    app.publish(ServerEvent::Persona);
    personas(app).await
}

/// The person renames one of their personas.
pub async fn rename(app: &Shared, id: i64, name: &str) -> ApiResult<PersonasView> {
    let name = their_name(name)?;
    {
        let mut conn = app.db.acquire().await?;
        if !store::rename(&mut conn, id, &name).await? {
            return Err(no_persona());
        }
    }
    app.publish(ServerEvent::Persona);
    personas(app).await
}

/// The person says which of their personas is on: that one, and no other.
pub async fn turn_on(app: &Shared, id: i64) -> ApiResult<PersonasView> {
    {
        let mut conn = app.db.acquire().await?;
        if !store::only_on(&mut conn, id).await? {
            return Err(no_persona());
        }
    }
    app.publish(ServerEvent::Persona);
    personas(app).await
}
