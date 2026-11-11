//! From the person's answer to the rules their agent is given
//! (docs/persona.md). `take` keeps the answer as they gave it, with what it
//! was about, and keeps an `expand` job for kelve's own model: it writes
//! each rule the answer holds, with when it's given, its group, its
//! triggers and its situations, or says the answer says the same as a rule
//! the persona has, and a check that shows a rule is about to be broken,
//! kept only when it's proven on the work (`core::expand::check_of`).
//! kelve's guard (`core::expand::check`) refuses a
//! specific the person didn't say, a reason they didn't give, or a trigger
//! that doesn't match their work; what fails goes back to the model once,
//! with why, and then the answer is kept as a plain rule of their own words
//! (`plain`), so nothing they said is lost. The answer stays beside every
//! rule it made or strengthened (`persona_rests`).
//!
//! A rule the person writes or changes themselves is theirs, word for word:
//! it's given at once, and kelve's model writes only how it's found
//! (`again`). Bringing their existing answers over (`bring`) puts each part
//! of their skills through `take`, once.

use kelve_core::expand::{self as core, Known, Line, Work};
use kelve_core::persona::{About, Expansion, Origin, Record, Scope, Whose};
use kelve_core::views::{PersonaBroughtView, ServerEvent};
use kelve_store::persona as store;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::agent::{self, Ask, Priority, Resume};
use crate::error::{ApiError, ApiResult};
use crate::pipeline::{self, Then};
use crate::state::Shared;
use crate::v2jobs;

/// The decision in the log an answer was about: its number there, what the
/// agent decided, and the paths it didn't take.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionIn {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub did: String,
    #[serde(default)]
    pub not_taken: Vec<String>,
}

/// The person's answer, as they gave it, and what it was about.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerIn {
    /// Their answer, as given.
    pub said: String,
    /// The question it answered, if there was one.
    #[serde(default)]
    pub question: Option<String>,
    /// The decision it was about, if it was one.
    #[serde(default)]
    pub decision: Option<DecisionIn>,
    /// The work handed over it was about.
    #[serde(default)]
    pub handover: Option<i64>,
    /// The repository's root, absolute; empty for none.
    #[serde(default)]
    pub root: String,
    /// The files involved, from the root.
    #[serde(default)]
    pub files: Vec<String>,
    /// A few lines of the change.
    #[serde(default)]
    pub change: String,
    /// Commands the agent ran, and the tools it used, where the trace shows
    /// them: what triggers may match besides the text.
    #[serde(default)]
    pub commands: Vec<String>,
    #[serde(default)]
    pub tools: Vec<String>,
}

/// The most of the change kept with an answer, in characters.
const MOST_CHANGE: usize = 1_500;
/// The most of an answer kept, in characters.
const MOST_SAID: usize = 4_000;

fn tidy(text: &str, most: usize) -> String {
    kelve_core::text::clip(kelve_core::redact::redact(text).trim(), most)
}

impl AnswerIn {
    fn work(&self) -> Work {
        let d = self.decision.clone().unwrap_or_default();
        Work {
            said: tidy(&self.said, MOST_SAID),
            question: tidy(self.question.as_deref().unwrap_or_default(), 600),
            did: tidy(&d.did, 600),
            not_taken: d.not_taken.iter().map(|n| tidy(n, 300)).take(6).collect(),
            change: tidy(&self.change, MOST_CHANGE),
            root: self.root.trim().trim_end_matches('/').to_string(),
            files: self.files.iter().take(40).cloned().collect(),
            commands: self
                .commands
                .iter()
                .map(|c| tidy(c, 300))
                .take(20)
                .collect(),
            tools: self.tools.iter().take(20).cloned().collect(),
            rule: None,
        }
    }
}

/// Takes the person's answer: keeps it as given, in the persona that's on,
/// and keeps the job that writes it down as rules.
pub async fn take(app: &Shared, answer: AnswerIn) -> ApiResult<()> {
    take_as(app, &answer, None).await.map(|_| ())
}

/// Takes an answer; one brought over from somewhere (`brought`) is taken
/// once. Its input's id, or None when it was brought already.
async fn take_as(app: &Shared, answer: &AnswerIn, brought: Option<&str>) -> ApiResult<Option<i64>> {
    let work = answer.work();
    if work.said.is_empty() {
        return Err(ApiError::bad_request("Write your answer, then send it."));
    }
    let json = serde_json::to_string(&work).unwrap_or_default();
    let id = {
        let mut conn = app.db.acquire().await?;
        let persona = store::current(&mut conn).await?;
        store::input(
            &mut conn,
            &store::NewInput {
                persona,
                said: &work.said,
                work: &json,
                handover: answer.handover,
                decision: answer.decision.as_ref().and_then(|d| d.id),
                rule: None,
                brought,
            },
        )
        .await?
    };
    if let Some(id) = id {
        queue(app, id).await?;
        app.publish(ServerEvent::Persona);
    }
    Ok(id)
}

/// The person wrote or changed a rule, in their words: kept as the input
/// it rests on, and kelve's model writes how it's found again, for the
/// work the rule first came from.
pub async fn again(app: &Shared, record: i64, words: &str) -> ApiResult<()> {
    let id = {
        let mut conn = app.db.acquire().await?;
        let Some((persona, _)) = store::one(&mut conn, record).await? else {
            return Ok(());
        };
        let first = store::inputs_of(&mut conn, record)
            .await?
            .into_iter()
            .next();
        let mut work: Work = first
            .as_ref()
            .and_then(|i| serde_json::from_str(&i.work).ok())
            .unwrap_or_default();
        work.said = words.to_string();
        work.rule = Some(words.to_string());
        let json = serde_json::to_string(&work).unwrap_or_default();
        let id = store::input(
            &mut conn,
            &store::NewInput {
                persona,
                said: words,
                work: &json,
                handover: first.as_ref().and_then(|i| i.handover),
                decision: first.as_ref().and_then(|i| i.decision),
                rule: Some(record),
                brought: None,
            },
        )
        .await?;
        if let Some(id) = id {
            store::rest(&mut conn, record, id).await?;
        }
        id
    };
    if let Some(id) = id {
        queue(app, id).await?;
    }
    Ok(())
}

async fn queue(app: &Shared, input: i64) -> ApiResult<()> {
    v2jobs::queue(
        app,
        v2jobs::EXPAND,
        &input.to_string(),
        json!({ "input": input }),
    )
    .await?;
    Ok(())
}

/// Whether an answer from kelve's model is in shape and passes the guard,
/// read against the material it was given.
pub fn shape(material: &Value, value: &Value) -> Result<(), String> {
    core::check(material, value).map(|_| ())
}

/// Where a rule from an answer applies: where the answer was given.
fn scope_of(work: &Work) -> Scope {
    if work.root.is_empty() {
        Scope::Everywhere
    } else {
        Scope::Repository {
            root: work.root.clone(),
        }
    }
}

/// When a rule with nothing to find it by but its words is given: at the
/// start of each session in its scope, and at a message that matches it.
pub fn start_when(scope: &Scope) -> String {
    match scope {
        Scope::Repository { root } => format!(
            "At the start of each session in {}, and when what you ask matches it.",
            root.trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or(root)
        ),
        Scope::Files { pattern } => {
            format!("When your agent works on {pattern}, and when what you ask matches it.")
        }
        Scope::Everywhere => {
            "At the start of each session, and when what you ask matches it.".into()
        }
    }
}

fn about_of(work: &Work) -> About {
    About {
        question: work.question.clone(),
        did: work.did.clone(),
        change: work.change.clone(),
        not_taken: work.not_taken.clone(),
        root: work.root.clone(),
        files: work.files.clone(),
    }
}

/// The pipeline job: keeps the `expand` job for an answer, or, once kelve's
/// model has answered, keeps the rules it wrote.
pub async fn job(app: &Shared, payload: &Value) -> pipeline::Result<Then> {
    let Some(id) = payload["input"].as_i64() else {
        return Ok(Then::Done);
    };
    let input = {
        let mut conn = app.db.acquire().await?;
        store::get_input(&mut conn, id).await?
    };
    let Some(input) = input.filter(|i| i.state == "waiting") else {
        return Ok(Then::Done);
    };
    let work: Work = serde_json::from_str(&input.work).unwrap_or_default();
    let (groups, known) = {
        let mut conn = app.db.acquire().await?;
        let groups = store::groups(&mut conn, input.persona).await?;
        let known: Vec<Known> = match work.rule {
            Some(_) => Vec::new(),
            None => store::active_in(&mut conn, input.persona)
                .await?
                .into_iter()
                .take(core::MOST_KNOWN)
                .map(|r| Known {
                    id: r.id,
                    rule: r.rule,
                    group: r.group,
                })
                .collect(),
        };
        (groups, known)
    };
    let answer = agent::ask(
        app,
        &format!("expand:{id}"),
        Ask {
            kind: kelve_core::instructions::EXPAND,
            about: "Writing down your answer".into(),
            opened: None,
            material: core::material(&work, &groups, &known),
            schema: core::schema(),
            priority: Priority::Rest,
            follows: None,
        },
        Resume::job(
            v2jobs::EXPAND,
            format!("{}:{id}", v2jobs::EXPAND),
            json!({ "input": id }),
        ),
    )
    .await?;
    let Some(answer) = answer else {
        return Ok(Then::Done);
    };
    match core::check(&answer.material, &answer.value) {
        Ok(lines) => keep_lines(app, &input, &work, &lines).await?,
        Err(_) => plain(app, id).await.map_err(crate::agent_loop::fail)?,
    }
    app.publish(ServerEvent::Persona);
    Ok(Then::Done)
}

/// Keeps what kelve's model wrote of an answer: each new rule, kelve's
/// words, resting on the answer; each rule it says the same as, now
/// resting on it too; or, for the person's own rule, how it's found. With
/// nothing kept, the person's words, plainly.
async fn keep_lines(
    app: &Shared,
    input: &store::Input,
    work: &Work,
    lines: &[Line],
) -> pipeline::Result<()> {
    let mut tx = app.db.begin().await?;
    let mut kept = 0;
    if let Some(record) = input.rule {
        if let Some(l) = lines.iter().find(|l| l.same.is_none()) {
            let check = l.check.as_ref().and_then(|c| core::check_of(work, c));
            store::found(
                &mut tx,
                record,
                l.when.trim(),
                l.group.trim(),
                &l.triggers,
                &trimmed(&l.situations),
                check.as_ref(),
            )
            .await?;
            kept += 1;
        }
    } else {
        for l in lines {
            if let Some(same) = l.same {
                let theirs = store::one(&mut tx, same).await?.is_some_and(|(p, r)| {
                    p == input.persona && r.state == kelve_core::persona::State::Active
                });
                if theirs {
                    store::rest(&mut tx, same, input.id).await?;
                    kept += 1;
                }
                continue;
            }
            let r = Record {
                said: work.said.clone(),
                about: about_of(work),
                rule: l.rule.split_whitespace().collect::<Vec<_>>().join(" "),
                why: l.why.trim().to_string(),
                example: l.example.trim().to_string(),
                scope: scope_of(work),
                triggers: l.triggers.clone(),
                check: l.check.as_ref().and_then(|c| core::check_of(work, c)),
                situations: trimmed(&l.situations),
                origin: Origin {
                    handover: input.handover,
                    decision: input.decision,
                    at: 0,
                },
                group: l.group.trim().to_string(),
                when: l.when.trim().to_string(),
                whose: Whose::Kelve,
                expansion: Expansion::Done,
                ..Record::default()
            };
            let new = store::keep(&mut tx, input.persona, &r).await?;
            store::rest(&mut tx, new, input.id).await?;
            kept += 1;
        }
    }
    if kept == 0 {
        tx.rollback().await?;
        return plain(app, input.id).await.map_err(crate::agent_loop::fail);
    }
    store::input_done(&mut tx, input.id, "kept").await?;
    tx.commit().await?;
    Ok(())
}

fn trimmed(list: &[String]) -> Vec<String> {
    list.iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// What kelve's model wrote of an answer didn't pass, twice: the answer is
/// kept as a plain rule made only of the person's words. For a rule of
/// theirs being found again, it stays as it was, found by its words.
pub async fn plain(app: &Shared, input: i64) -> ApiResult<()> {
    let mut tx = app.db.begin().await?;
    let Some(i) = store::get_input(&mut tx, input)
        .await?
        .filter(|i| i.state == "waiting")
    else {
        return Ok(());
    };
    match i.rule {
        Some(record) => store::expansion(&mut tx, record, Expansion::Plain).await?,
        None => {
            let work: Work = serde_json::from_str(&i.work).unwrap_or_default();
            let scope = scope_of(&work);
            let r = Record {
                said: i.said.clone(),
                about: about_of(&work),
                rule: core::plain(&i.said),
                when: start_when(&scope),
                scope,
                origin: Origin {
                    handover: i.handover,
                    decision: i.decision,
                    at: 0,
                },
                whose: Whose::Person,
                expansion: Expansion::Plain,
                ..Record::default()
            };
            let new = store::keep(&mut tx, i.persona, &r).await?;
            store::rest(&mut tx, new, i.id).await?;
        }
    }
    store::input_done(&mut tx, i.id, "plain").await?;
    tx.commit().await?;
    tracing::info!(input, "kept an answer in the person's own words");
    app.publish(ServerEvent::Persona);
    Ok(())
}

/// An `expand` job was put aside: what its model wrote didn't pass twice.
pub async fn put_aside(app: &Shared, payload: &Value) {
    let Some(input) = payload["input"].as_i64() else {
        return;
    };
    if let Err(e) = plain(app, input).await {
        tracing::warn!(error = %e.message, "couldn't keep an answer in the person's own words");
    }
}

// ---------------------------------------------------------------- bringing answers over

/// Brings the person's existing answers over: each part of their skills,
/// their own words, with what it answered where kelve knows, goes through
/// `take` as an answer, once. How many it took, and how many were brought
/// before.
pub async fn bring(app: &Shared) -> ApiResult<PersonaBroughtView> {
    crate::skills_sync::sync(app)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let skills = {
        let mut conn = app.db.acquire().await?;
        kelve_store::skills::all(&mut conn, "made").await?
    };
    let (mut took, mut already) = (0, 0);
    for skill in skills {
        let dir = crate::skills_sync::dir_of(app, &skill.root);
        let text = match crate::skills_home::read(&dir, &skill.name) {
            Ok(Some(t)) => t,
            Ok(None) => continue,
            Err(e) => {
                tracing::warn!(error = %e, "couldn't read a skill to bring it over");
                continue;
            }
        };
        for part in kelve_core::skills::Skill::parse(&text).parts() {
            let said = format!("{}\n\n{}", part.heading.trim(), part.body.trim());
            let said = said.trim();
            if said.is_empty() {
                continue;
            }
            let what = format!("part:{}:{}:{}", skill.root, skill.name, part.key);
            let decided = {
                let mut conn = app.db.acquire().await?;
                if store::brought(&mut conn, &what).await? {
                    already += 1;
                    continue;
                }
                store::decided_of_part(&mut conn, &part.heading).await?
            };
            let (did, handover) = decided.unwrap_or_default();
            let answer = AnswerIn {
                said: said.to_string(),
                decision: (!did.is_empty()).then(|| DecisionIn {
                    did,
                    ..DecisionIn::default()
                }),
                handover,
                root: skill.root.clone(),
                ..AnswerIn::default()
            };
            match take_as(app, &answer, Some(&what)).await? {
                Some(_) => took += 1,
                None => already += 1,
            }
        }
    }
    Ok(PersonaBroughtView { took, already })
}
