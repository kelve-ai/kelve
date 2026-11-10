//! The agent loop's routes (`agent_loop`): the person's skills for their
//! agent, by the `skills` tool, in case the hook didn't run; and, for the
//! person, undoing a change kelve made to a skill. Asking for a debrief,
//! research or an explanation is a debrief's route (`api::debriefs`).

use axum::Json;
use axum::extract::{Path as UrlPath, Query, State};
use serde::{Deserialize, Serialize};

use crate::agent_loop::{self, files};
use crate::auth::{Agent, Me};
use crate::error::{ApiError, ApiResult};
use crate::skills_sync::kind_word;
use crate::state::Shared;

#[derive(Debug, Deserialize)]
pub struct SkillsAt {
    /// The folder the agent works in: its project's skills come too.
    #[serde(default)]
    path: Option<String>,
    /// One skill, by its name.
    #[serde(default)]
    name: Option<String>,
}

/// A skill, as the agent is told of it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillFor {
    pub name: String,
    /// `like`, `do` or `project`.
    pub kind: &'static str,
    pub description: String,
    /// Where its `SKILL.md` is, as the person would write it.
    pub file: String,
    /// The whole skill, when one was asked for by name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub markdown: Option<String>,
}

/// The person's skills, and the project's the agent works in: each by name,
/// or one whole, with its secrets stripped.
pub async fn skills(
    State(app): State<Shared>,
    _agent: Agent,
    Query(at): Query<SkillsAt>,
) -> ApiResult<Json<Vec<SkillFor>>> {
    let root = match at.path.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) => Some(agent_loop::repo_of(p).await),
        None => None,
    };
    let all = files::all(&app, root.as_deref());
    let wanted = at.name.as_deref().map(str::trim).filter(|n| !n.is_empty());
    let mut found: Vec<SkillFor> = Vec::new();
    // A project's skill of the same name goes first: it's the more particular.
    for s in all
        .iter()
        .rev()
        .filter(|s| wanted.is_none_or(|n| n == s.name))
    {
        // Whole, as the hook sends it: without the parts no longer sent.
        let markdown = match wanted {
            Some(_) => {
                let mut conn = app.db.acquire().await?;
                Some(kelve_core::redact::redact(
                    &crate::agent_loop::deliver::as_sent(&mut conn, s).await?,
                ))
            }
            None => None,
        };
        found.push(SkillFor {
            name: s.name.clone(),
            kind: kind_word(s.kind()),
            description: kelve_core::redact::redact(&s.description()),
            file: crate::reader::shown(&s.path),
            markdown,
        });
        if wanted.is_some() {
            break;
        }
    }
    if let Some(name) = wanted
        && found.is_empty()
    {
        return Err(ApiError::not_found(format!(
            "The person has no skill called “{name}”. Call skills with no name to see theirs."
        )));
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Json(found))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    pub id: i64,
}

/// Undo: a change kelve made to a skill, taken back.
pub async fn undo(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(edit): UrlPath<i64>,
) -> ApiResult<Json<Asked>> {
    files::undo(&app, edit).await?;
    Ok(Json(Asked { id: edit }))
}
