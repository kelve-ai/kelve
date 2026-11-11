//! The agent loop (docs/skills.md): what kelve does with the person's agent
//! as it works, so what the person knows becomes skills their agents use.
//!
//! - As the agent hands work over, kelve decides whether it's worth a
//!   debrief, and asks for one at once, while the agent remembers why
//!   (`debrief`). One piece of work has one debrief till it's sent.
//! - As they answer a question, the person can ask their agent something
//!   with a `?` line (`research`); and an idea can be explained (`explain`).
//! - What the person corrects while the agent works, what they change after
//!   it hands over, and what they send from a debrief, become parts of
//!   their skills (`learn`), written into the files in place, and undone
//!   if they ask (`files`).
//! - What they change after a handover is seen however they commit it,
//!   lazily, as kelve next hears from the agent or the person (`after`).
//! - Skills reach the agent through the hook, each once a session
//!   (`deliver`), and through each agent's own skills folder (`links`).
//!
//! Nothing here leaves the person's computer.

pub mod after;
pub mod debrief;
pub mod deliver;
pub mod explain;
pub mod files;
pub mod learn;
pub mod links;
pub mod research;

use kelve_store::asks;
use serde_json::Value;

use crate::error::ApiError;
use crate::pipeline::Failed;
use crate::state::Shared;

/// A pipeline job's failure, from an API error.
pub(crate) fn fail(e: ApiError) -> Failed {
    Failed::Other(e.message)
}

/// The agent took one of the loop's jobs: what it's for is being written.
pub async fn taken(app: &Shared, row: &asks::Ask) {
    let payload: Value = serde_json::from_str(&row.resume_payload).unwrap_or_default();
    let Ok(mut conn) = app.db.acquire().await else {
        return;
    };
    let done = match row.kind.as_str() {
        kelve_core::instructions::DEBRIEF | kelve_core::instructions::ACCOUNT => {
            match payload["debrief"].as_i64() {
                Some(id) => kelve_store::debriefs::writing(&mut conn, id).await,
                None => Ok(()),
            }
        }
        kelve_core::instructions::RESEARCH => match payload["research"].as_i64() {
            Some(id) => kelve_store::debriefs::research_state(&mut conn, id, "running").await,
            None => Ok(()),
        },
        kelve_core::instructions::EXPLAIN => match payload["explanation"].as_i64() {
            Some(id) => kelve_store::debriefs::explain_state(&mut conn, id, "running").await,
            None => Ok(()),
        },
        _ => Ok(()),
    };
    if let Err(e) = done {
        tracing::warn!(error = %e, kind = %row.kind, "couldn't keep that the agent took a job");
    }
    // The debrief, research or explanation shows it's being written.
    if matches!(
        row.kind.as_str(),
        kelve_core::instructions::DEBRIEF
            | kelve_core::instructions::ACCOUNT
            | kelve_core::instructions::RESEARCH
            | kelve_core::instructions::EXPLAIN
    ) {
        app.publish(kelve_core::views::ServerEvent::Debriefs);
    }
}

/// The agent set one of the loop's jobs aside: what it's for isn't being
/// written, and waits for an agent again.
pub async fn set_aside(app: &Shared, row: &asks::Ask) {
    let payload: Value = serde_json::from_str(&row.resume_payload).unwrap_or_default();
    let Ok(mut conn) = app.db.acquire().await else {
        return;
    };
    let done = match row.kind.as_str() {
        kelve_core::instructions::DEBRIEF | kelve_core::instructions::ACCOUNT => {
            match payload["debrief"].as_i64() {
                Some(id) => kelve_store::debriefs::not_writing(&mut conn, id).await,
                None => Ok(()),
            }
        }
        kelve_core::instructions::RESEARCH => match payload["research"].as_i64() {
            Some(id) => kelve_store::debriefs::research_state(&mut conn, id, "waiting").await,
            None => Ok(()),
        },
        kelve_core::instructions::EXPLAIN => match payload["explanation"].as_i64() {
            Some(id) => kelve_store::debriefs::explain_state(&mut conn, id, "waiting").await,
            None => Ok(()),
        },
        _ => Ok(()),
    };
    if let Err(e) = done {
        tracing::warn!(error = %e, kind = %row.kind, "couldn't keep that the agent set a job aside");
    }
    drop(conn);
    app.publish(kelve_core::views::ServerEvent::Debriefs);
}

/// The agent's answer to one of the loop's jobs wasn't in its shape: kept
/// for the person to see, and, once it's put aside, failed, so home offers
/// to ask again.
pub async fn wrong(app: &Shared, row: &asks::Ask, why: &str, put_aside: bool) {
    let payload: Value = serde_json::from_str(&row.resume_payload).unwrap_or_default();
    // One of a comparison's jobs on kelve's model: its run doesn't count,
    // or the comparison stops, saying so.
    if put_aside && row.resume_kind == crate::v2jobs::COMPARE {
        crate::compare::failed(app, &payload).await;
        return;
    }
    match row.kind.as_str() {
        // The agent's account, put aside: the log is found without it.
        kelve_core::instructions::ACCOUNT if put_aside => {
            crate::decisions::without_account(app, &payload).await;
        }
        // kelve's model couldn't find the decisions: the log stopped, and
        // can be asked for again.
        kelve_core::instructions::DECISIONS if put_aside => {
            crate::decisions::failed(app, &payload, why).await;
        }
        _ => {}
    }
    let Ok(mut conn) = app.db.acquire().await else {
        return;
    };
    let done = match row.kind.as_str() {
        kelve_core::instructions::DEBRIEF => match payload["debrief"].as_i64() {
            Some(id) => {
                let kept = kelve_store::debriefs::wrong(&mut conn, id, why).await;
                match (kept, put_aside) {
                    (Ok(_), true) => {
                        kelve_store::agent_loop::debrief_failed(&mut conn, id, why).await
                    }
                    (Ok(_), false) => {
                        // Back with the agent, to fix while it has it.
                        kelve_store::debriefs::writing(&mut conn, id).await
                    }
                    (Err(e), _) => Err(e),
                }
            }
            None => Ok(()),
        },
        kelve_core::instructions::RESEARCH if put_aside => match payload["research"].as_i64() {
            Some(id) => kelve_store::debriefs::research_state(&mut conn, id, "failed").await,
            None => Ok(()),
        },

        kelve_core::instructions::EXPLAIN if put_aside => match payload["explanation"].as_i64() {
            Some(id) => kelve_store::debriefs::explain_state(&mut conn, id, "failed").await,
            None => Ok(()),
        },
        _ => Ok(()),
    };
    if let Err(e) = done {
        tracing::warn!(error = %e, kind = %row.kind, "couldn't keep that an answer was wrong");
    }
    drop(conn);
    app.publish(kelve_core::views::ServerEvent::Debriefs);
    app.publish(kelve_core::views::ServerEvent::Asks);
}

/// How long a folder's repository is remembered: a moment's worth of tool
/// calls asks for it again and again, and repositories don't move.
const REPO_REMEMBERED: std::time::Duration = std::time::Duration::from_secs(10);

/// The repositories folders were lately found in, by folder.
static REPOS: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, (String, std::time::Instant)>>,
> = std::sync::LazyLock::new(Default::default);

/// The repository a folder is in, as kelve names roots, or the folder:
/// looked up once in a while, and remembered between.
pub(crate) async fn repo_of(dir: &str) -> String {
    if let Ok(repos) = REPOS.lock()
        && let Some((root, at)) = repos.get(dir)
        && at.elapsed() < REPO_REMEMBERED
    {
        return root.clone();
    }
    let at = std::path::PathBuf::from(dir);
    let root = tokio::task::spawn_blocking(move || kelve_engine::git::root_of(&at))
        .await
        .ok()
        .flatten()
        .map_or_else(|| dir.to_string(), |r| r.display().to_string());
    if let Ok(mut repos) = REPOS.lock() {
        if repos.len() >= 256 {
            repos.clear();
        }
        repos.insert(dir.to_string(), (root.clone(), std::time::Instant::now()));
    }
    root
}
