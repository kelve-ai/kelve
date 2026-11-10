//! One question under a part (board PartHintsAsk). On the question page, as
//! an answer becomes a part, kelve's own checks find it left hanging, too
//! short, or about code and naming nothing to use or do, and ask the one
//! question that would make it hold; on the skills page, a check found a part changed
//! nothing, or wasn't followed. Either way the person's agent drafts the
//! answer, a small `question` job for the jobs session, and writes the
//! question too when kelve's checks have none. The question is kelve's,
//! never saved; the answer stays as the part's next paragraph, and nothing
//! rewrites the part. One question a part, ever.

use kelve_core::fence::fence_with;
use kelve_core::instructions::QUESTION;
use kelve_core::questions::Reason;
use kelve_core::skills::{self, Skill};
use kelve_core::views::{AnsweredView, CheckVerdict, PartAskView, PartCheck, ServerEvent};
use kelve_store::questions::{self as store, NewPartQuestion, PartQuestion};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::agent::{self, Ask, Priority, Resume};
use crate::agent_loop::files;
use crate::error::{ApiError, ApiResult};
use crate::pipeline::{self, Then};
use crate::skills_sync::dir_of;
use crate::state::Shared;
use crate::v2jobs;

/// The most words in a drafted answer, outside code, and lines of code.
const MOST_DRAFT_WORDS: usize = 80;
const MOST_DRAFT_CODE: usize = 12;
/// The most words in a question the agent asks.
const MOST_QUESTION_WORDS: usize = 25;

/// A question to ask under a part.
#[derive(Debug)]
pub struct Asking<'a> {
    pub skill: &'a str,
    pub root: &'a str,
    pub heading: &'a str,
    pub reason: Reason,
    /// kelve's question; none, and the agent asks it.
    pub question: Option<&'a str>,
    /// On the question page: the question whose answer the part is.
    pub debrief: Option<i64>,
    pub key: Option<&'a str>,
}

fn ask_key(id: i64) -> String {
    format!("question:{id}")
}

/// A question, as the page shows it, while it's asked.
async fn view_of(app: &Shared, q: &PartQuestion) -> ApiResult<Option<PartAskView>> {
    if q.state != "asked" && q.state != "drafted" {
        return Ok(None);
    }
    let drafting = {
        let mut conn = app.db.acquire().await?;
        kelve_store::asks::by_key(&mut conn, &ask_key(q.id))
            .await?
            .is_some_and(|a| a.state == "taken")
    };
    Ok(Some(PartAskView {
        id: q.id,
        question: q.question.clone(),
        draft: Some(q.draft.clone()).filter(|d| q.state == "drafted" && !d.trim().is_empty()),
        drafting,
    }))
}

/// Asks one question under a part, once, and keeps the agent's job to
/// draft its answer: the question, while it's asked, or none when the part
/// had its question already.
pub async fn ask(app: &Shared, a: &Asking<'_>) -> ApiResult<Option<PartAskView>> {
    let (id, new) = {
        let mut conn = app.db.acquire().await?;
        store::ask_part(
            &mut conn,
            &NewPartQuestion {
                skill: a.skill,
                root: a.root,
                part: &skills::normalise(a.heading),
                heading: a.heading,
                reason: a.reason.name(),
                question: a.question.unwrap_or_default(),
                debrief: a.debrief,
                key: a.key,
            },
        )
        .await?
    };
    if new {
        if let Err(e) = v2jobs::queue(
            app,
            v2jobs::QUESTION,
            &id.to_string(),
            json!({ "question": id }),
        )
        .await
        {
            tracing::warn!(error = %e, "couldn't ask for a draft under a part");
        }
        app.wake.notify_one();
    }
    let q = {
        let mut conn = app.db.acquire().await?;
        store::part_question(&mut conn, id).await?
    };
    match q {
        Some(q) => view_of(app, &q).await,
        None => Ok(None),
    }
}

/// The question under a part, while it's asked.
pub async fn of_part(
    app: &Shared,
    skill: &str,
    root: &str,
    heading: &str,
) -> ApiResult<Option<PartAskView>> {
    let q = {
        let mut conn = app.db.acquire().await?;
        store::of_part(&mut conn, skill, root, &skills::normalise(heading)).await?
    };
    match q {
        Some(q) => view_of(app, &q).await,
        None => Ok(None),
    }
}

/// On the skills page: the question under a part a check found changed
/// nothing, or that wasn't followed, asked the first time it's seen. A part
/// the person kept anyway is theirs as it is, and one that made things
/// worse wasn't missed: it has its verdict, and no question.
pub async fn for_checked(
    app: &Shared,
    skill: &str,
    root: &str,
    heading: &str,
    check: PartCheck,
    verdict: Option<CheckVerdict>,
    kept: bool,
) -> ApiResult<Option<PartAskView>> {
    if verdict == Some(CheckVerdict::Worse) {
        return of_part(app, skill, root, heading).await;
    }
    let (reason, question) = match check {
        PartCheck::NoDifference if !kept => {
            // A part about code with no example in it: kelve asks for one.
            let body = files::one(app, root, skill)
                .and_then(|d| Skill::parse(&d.text).part(heading))
                .map(|p| p.body)
                .unwrap_or_default();
            match kelve_core::questions::of_part(heading, &body, skill) {
                Some((Reason::Example | Reason::Vague, _)) => {
                    (Reason::Example, Reason::Example.asked().to_string())
                }
                _ => (Reason::Nothing, Reason::Nothing.asked().to_string()),
            }
        }
        PartCheck::Failed => (Reason::Missed, Reason::Missed.asked().to_string()),
        _ => return of_part(app, skill, root, heading).await,
    };
    ask(
        app,
        &Asking {
            skill,
            root,
            heading,
            reason,
            question: Some(&question),
            debrief: None,
            key: None,
        },
    )
    .await
}

/// The answer's shape.
fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "draft": { "type": "string", "description": "The answer, in markdown, as the part's next paragraph: a sentence or two, or a short block of code." },
            "question": { "type": "string", "description": "Only when you weren't given one: the one question, ending with a question mark." },
        },
        "required": ["draft"],
    })
}

/// Whether the agent's draft, and its question when it asked one, are
/// sound: why not, in a sentence it can act on.
pub fn shape(material: &Value, value: &Value) -> Result<(), String> {
    let draft = value["draft"].as_str().unwrap_or_default().trim();
    if draft.is_empty() {
        return Err("Hand in draft: the answer, as the part's next paragraph.".into());
    }
    if kelve_core::redact::redact(draft) != draft {
        return Err("The draft seems to hold a secret. Take it out, and hand it in again.".into());
    }
    if draft.lines().any(|l| l.trim_start().starts_with('#')) && !draft.contains("```") {
        return Err("The draft is the part's next paragraph: no headings.".into());
    }
    let code = draft
        .lines()
        .filter(|l| !l.trim_start().starts_with("```"))
        .count();
    let words = kelve_core::md::words(draft);
    if draft.contains("```") && code > MOST_DRAFT_CODE + 4 {
        return Err(format!(
            "The draft's code is {code} lines, and the most is {MOST_DRAFT_CODE}. Keep the example to what shows the rule."
        ));
    }
    if !draft.contains("```") && words > MOST_DRAFT_WORDS {
        return Err(format!(
            "The draft is {words} words, and the most is {MOST_DRAFT_WORDS}. Say it in a sentence or two."
        ));
    }
    if material["question"].is_null() {
        let q = value["question"].as_str().unwrap_or_default().trim();
        if !q.ends_with('?') || kelve_core::md::words(q) < 4 {
            return Err("You weren't given a question: hand in question too, the one question whose answer would make the part hold, ending with a question mark.".into());
        }
        if kelve_core::md::words(q) > MOST_QUESTION_WORDS {
            return Err(format!(
                "The question is {} words, and the most is {MOST_QUESTION_WORDS}. Ask it in a line.",
                kelve_core::md::words(q)
            ));
        }
    }
    Ok(())
}

/// The part's skill text, and the part, as its file has them now.
fn part_of(app: &Shared, q: &PartQuestion) -> Option<(String, skills::Part)> {
    let disk = files::one(app, &q.root, &q.skill)?;
    let part = Skill::parse(&disk.text).part(&q.heading)?;
    Some((disk.text, part))
}

/// What a check found of the part, for the agent asking about it.
async fn found_of(app: &Shared, q: &PartQuestion) -> ApiResult<String> {
    let Some(id) = files::sync(app, &q.root, &q.skill).await? else {
        return Ok(String::new());
    };
    let mut conn = app.db.acquire().await?;
    let Some(row) = kelve_store::skills::parts(&mut conn, id, false)
        .await?
        .into_iter()
        .find(|r| r.key == q.part)
    else {
        return Ok(String::new());
    };
    let mut found: Vec<String> = row.note.into_iter().collect();
    for (notes, _) in kelve_store::checking::failures(&mut conn, row.id).await? {
        if !notes.trim().is_empty() && !found.contains(&notes) {
            found.push(notes);
        }
    }
    Ok(found.join("\n"))
}

/// The pipeline job: asks the agent to draft the answer under a part, and
/// keeps its draft once it's handed in.
pub async fn job(app: &Shared, payload: &Value) -> pipeline::Result<Then> {
    let Some(id) = payload["question"].as_i64() else {
        return Ok(Then::Done);
    };
    let q = {
        let mut conn = app.db.acquire().await?;
        store::part_question(&mut conn, id).await?
    };
    let Some(q) = q.filter(|q| q.state == "asked") else {
        return Ok(Then::Done);
    };
    let Some((text, part)) = part_of(app, &q) else {
        let mut conn = app.db.acquire().await?;
        store::settle(&mut conn, id, "dismissed").await?;
        return Ok(Then::Done);
    };
    let reason = Reason::of(&q.reason).unwrap_or(Reason::Example);
    let found = found_of(app, &q).await.map_err(crate::agent_loop::fail)?;
    let mut material = json!({
        "skill": fence_with("skill", &[("name", &q.skill)], &text),
        "part": fence_with("part", &[], &part.markdown),
        "why": reason.why(),
        "question": Value::Null,
    });
    // From what a check found, the agent asks a sharper question than
    // kelve's own.
    if !reason.agent_asks() {
        material["question"] = json!(q.question);
    }
    if !found.is_empty() {
        material["found"] = json!(fence_with("found", &[], &found));
    }
    let asked = agent::ask(
        app,
        &ask_key(id),
        Ask {
            kind: QUESTION,
            about: format!(
                "A question under “{}”",
                kelve_core::text::clip(&q.heading, 80)
            ),
            opened: None,
            material,
            schema: schema(),
            priority: Priority::Now,
            follows: None,
        },
        Resume::job(v2jobs::QUESTION, id.to_string(), payload.clone()),
    )
    .await?;
    let Some(answer) = asked else {
        return Ok(Then::Done);
    };
    let draft = answer.value["draft"].as_str().unwrap_or_default().trim();
    let question = answer.value["question"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && reason.agent_asks());
    let mut conn = app.db.acquire().await?;
    store::drafted(&mut conn, id, question, &kelve_core::redact::redact(draft)).await?;
    drop(conn);
    app.publish(ServerEvent::Skills);
    Ok(Then::Done)
}

/// The question, as the page names it, and the answer when there is one.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerIn {
    pub id: i64,
    #[serde(default)]
    pub answer: String,
}

async fn asked(app: &Shared, id: i64) -> ApiResult<PartQuestion> {
    let mut conn = app.db.acquire().await?;
    store::part_question(&mut conn, id)
        .await?
        .filter(|q| q.state == "asked" || q.state == "drafted")
        .ok_or_else(|| ApiError::not_found("That question isn’t asked any more. Reload the page."))
}

/// What the one question under a part is about, for research the person
/// asks as they answer it: the part as its skill has it now, and kelve's
/// question.
pub(crate) async fn about(app: &Shared, id: i64) -> ApiResult<String> {
    let q = asked(app, id).await?;
    let part = part_of(app, &q)
        .map(|(_, p)| p)
        .ok_or_else(|| ApiError::not_found("That part isn’t in the skill any more."))?;
    Ok(format!(
        "### {}\n- from: a part of the person's {} skill\n- ask: {}\n\n{}",
        part.heading, q.skill, q.question, part.body
    ))
}

/// Takes the agent's job off its list: the question is settled.
async fn let_go(app: &Shared, id: i64) -> ApiResult<()> {
    let mut conn = app.db.acquire().await?;
    if let Some(job) = kelve_store::asks::by_key(&mut conn, &ask_key(id))
        .await?
        .filter(|a| a.state == "waiting" || a.state == "taken")
    {
        kelve_store::asks::drop(&mut conn, job.id).await?;
    }
    drop(conn);
    app.publish(ServerEvent::Asks);
    Ok(())
}

/// On the question page, the part's question settled, its check starts; on
/// the skills page, the skill's Check is there again. The part as it
/// stands.
async fn settled(app: &Shared, q: &PartQuestion) -> ApiResult<AnsweredView> {
    let held = if q.debrief.is_some() {
        crate::teach::start_check(app, &q.root, &q.skill, &q.heading).await
    } else {
        None
    };
    let mut view = crate::teach::answered(app, &q.root, &q.skill, &q.heading).await?;
    view.held = held;
    Ok(view)
}

/// The person answered the question under a part: the answer is the
/// part's next paragraph, as they wrote it or took it.
pub async fn answer(app: &Shared, a: &AnswerIn) -> ApiResult<AnsweredView> {
    let q = asked(app, a.id).await?;
    let words = crate::teach::answer_text(&a.answer)?;
    let disk = files::one(app, &q.root, &q.skill)
        .ok_or_else(|| ApiError::not_found("That skill isn’t there any more."))?;
    let mut parsed = Skill::parse(&disk.text);
    let part = parsed
        .part(&q.heading)
        .ok_or_else(|| ApiError::not_found("That part isn’t in the skill any more."))?;
    let body = if part.body.trim().is_empty() {
        words
    } else {
        format!("{}\n\n{}", part.body.trim_end(), words.trim())
    };
    parsed
        .replace_part(&part.heading, &part.heading, &body)
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    // Held to the skill's limit, as every addition is: the question waits.
    if parsed.lines() > skills::MOST_LINES {
        return Err(ApiError::conflict(format!(
            "That would take the {} skill past {} lines, so kelve left it as it is. Shorten your answer, or take out a part that makes no difference, then answer again.",
            q.skill,
            skills::MOST_LINES
        )));
    }
    crate::skills_home::write(&dir_of(app, &q.root), &q.skill, &parsed.write())
        .map_err(ApiError::internal)?;
    crate::skills_sync::sync_skill(app, &q.root, &q.skill).await?;
    {
        let mut conn = app.db.acquire().await?;
        store::settle(&mut conn, q.id, "answered").await?;
    }
    let_go(app, q.id).await?;
    app.publish(ServerEvent::Skills);
    settled(app, &q).await
}

/// The person let the question go with Esc: the part is as they wrote it.
pub async fn dismiss(app: &Shared, id: i64) -> ApiResult<AnsweredView> {
    let q = asked(app, id).await?;
    {
        let mut conn = app.db.acquire().await?;
        store::settle(&mut conn, q.id, "dismissed").await?;
    }
    let_go(app, q.id).await?;
    app.publish(ServerEvent::Skills);
    settled(app, &q).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_is_a_paragraph_or_a_short_example_and_a_question_is_asked_when_kelve_had_none() {
        let given = json!({ "question": "What does it look like in code?" });
        let none = json!({ "question": null });
        assert!(
            shape(
                &given,
                &json!({ "draft": "```rust\nfor e in WalkDir::new(&root).max_depth(3) {}\n```" })
            )
            .is_ok()
        );
        assert!(shape(&given, &json!({ "draft": "" })).is_err());
        assert!(shape(&given, &json!({ "draft": "## A heading\n\nNo." })).is_err());
        assert!(shape(&given, &json!({ "draft": "word ".repeat(90) })).is_err());
        let long = format!("```rust\n{}```", "let a = 1;\n".repeat(20));
        assert!(shape(&given, &json!({ "draft": long })).is_err());
        assert!(shape(&none, &json!({ "draft": "Only past the first level." })).is_err());
        assert!(
            shape(
                &none,
                &json!({ "draft": "Only past the first level.", "question": "This changed nothing one level deep. When should it apply?" })
            )
            .is_ok()
        );
    }
}
