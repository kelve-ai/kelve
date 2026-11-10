//! Whether kelve can do anything yet, stopping it, and deleting everything.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kelve_core::views::{Me as MeView, ServerEvent};

use crate::auth::{Me, Who};
use crate::error::ApiResult;
use crate::state::Shared;

/// How long ago an agent may have last asked kelve for something to be
/// among those settings show.
const LATELY_MS: i64 = 30 * 24 * 60 * 60 * 1000;

pub async fn me(State(app): State<Shared>, _me: Me) -> ApiResult<Json<MeView>> {
    let mut conn = app.db.acquire().await?;
    let seen = |a: kelve_store::asks::Agent| kelve_core::views::AgentSeen {
        name: a.name,
        model: a.model,
        plan: a.plan,
        last_seen_at: kelve_core::Timestamp(kelve_store::at(a.last_seen_at)),
    };
    let agent = kelve_store::asks::latest_agent(&mut conn).await?;
    let agents = kelve_store::asks::agents_since(&mut conn, kelve_store::now() - LATELY_MS).await?;
    Ok(Json(MeView {
        agent: agent.map(seen),
        agents: agents.into_iter().map(seen).collect(),
        found: found_agents(),
    }))
}

/// Whether an agent is doing kelve's jobs as they come (`kelve wait`), for
/// the lines that say how what's asked gets started.
pub async fn as_they_come(State(app): State<Shared>, _me: Me) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "here": app.jobs_session_here() }))
}

/// kelve's jobs session: whether one is active, which agent and model, since
/// when and when last heard from; the job it's doing, and those it did today
/// with what came of each; and how many wait for it.
pub async fn jobs_session(
    State(app): State<Shared>,
    _me: Me,
) -> ApiResult<Json<kelve_core::views::JobsSession>> {
    use kelve_core::views::{JobCame, JobDone, JobsSession};
    let active = app.jobs_session_here();
    let latest = app.jobs_session_latest();
    let midnight = app
        .config
        .today()
        .and_hms_opt(0, 0, 0)
        .and_then(|d| d.and_local_timezone(app.config.offset).single())
        .map_or(0, |d| d.timestamp_millis());
    let mut conn = app.db.acquire().await?;
    let waiting = kelve_store::asks::waiting_as_they_come(&mut conn).await?;
    let waits = (waiting > 0).then_some(()).and(waits_said(
        &kelve_store::asks::waiting_said(&mut conn).await?,
    ));
    let taken = match &latest {
        Some(s) => kelve_store::asks::taken_by(&mut conn, &s.key, midnight).await?,
        None => Vec::new(),
    };
    drop(conn);
    let at = |ms: i64| kelve_core::Timestamp(kelve_store::at(ms));
    let mut now = None;
    let mut today = Vec::new();
    for t in taken {
        let came = match (t.set_aside, t.state.as_str()) {
            (true, _) => JobCame::SetAside,
            (false, "taken") => JobCame::Doing,
            (false, "answered") => JobCame::Done,
            _ => JobCame::NotTaken,
        };
        let done = JobDone {
            job: t.id,
            kind: t.kind,
            about: t.about,
            at: at(t.at),
            came,
            why: t.why,
            progress: (came == JobCame::Doing && t.runs > 0).then(|| {
                kelve_core::views::CheckProgress {
                    done: u32::try_from(t.runs_done.min(t.runs)).unwrap_or(0),
                    of: u32::try_from(t.runs).unwrap_or(0),
                }
            }),
        };
        if came == JobCame::Doing {
            if active && now.is_none() {
                now = Some(done);
            }
        } else {
            today.push(done);
        }
    }
    let folder = latest.as_ref().and_then(|s| {
        std::path::Path::new(&s.folder)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
    });
    Ok(Json(JobsSession {
        active,
        agent: latest.as_ref().map(|s| s.agent.clone()),
        // As people name it: "Opus 5.5", not its ID.
        model: latest
            .as_ref()
            .and_then(|s| s.model.as_deref())
            .map(kelve_core::hosted::model_said),
        folder,
        since: latest.as_ref().map(|s| at(s.since)),
        last_seen: latest.as_ref().map(|s| at(s.seen_at)),
        now,
        today,
        check_sign_in: crate::skill_checks::asks_for_token(&app).await?,
        check_needs: crate::skill_checks::waits_for(&app).await?,
        waiting,
        waits,
        checking: crate::skill_checks::checking(&app).await?,
    }))
}

/// What waits for a jobs session, in the words of the line that says how to
/// start one: the kind waiting longest. "your “Walk folders with walkdir”
/// part waits to be checked".
pub fn waits_said(kinds: &[(String, i64, String)]) -> Option<String> {
    let (kind, n, about) = kinds.first()?;
    let one = *n == 1;
    // A part's heading, as a check's `about` quotes it.
    let quoted = about
        .split_once('“')
        .and_then(|(_, rest)| rest.split_once('”'))
        .map(|(q, _)| q.trim())
        .filter(|q| !q.is_empty());
    Some(match (kind.as_str(), quoted) {
        // What shows a part in code, which its check waits for.
        ("signal", Some(h)) if one => format!("your “{h}” part waits to be checked"),
        ("signal", _) if one => "your part waits to be checked".into(),
        ("signal", _) => "your parts wait to be checked".into(),
        ("debrief", _) => "the question on your work waits to be written".into(),
        ("learn", _) => "what you taught waits to go into your skills".into(),
        ("research", _) => "what you asked waits to be looked into".into(),
        ("explain", _) => "what you asked waits to be explained".into(),
        ("draw", _) => "your agent’s drawing waits".into(),
        _ if one => "a job waits".into(),
        _ => "its jobs wait".into(),
    })
}

/// The coding agents installed here: each command kelve knows, found on
/// the PATH. Nothing is run.
fn found_agents() -> Vec<kelve_core::views::AgentKind> {
    use kelve_core::views::AgentKind;
    let Some(path) = std::env::var_os("PATH") else {
        return Vec::new();
    };
    let dirs: Vec<std::path::PathBuf> = std::env::split_paths(&path).collect();
    let on_path = |name: &str| {
        dirs.iter().any(|d| {
            let f = d.join(name);
            f.is_file()
                || d.join(format!("{name}.exe")).is_file()
                || d.join(format!("{name}.cmd")).is_file()
        })
    };
    [
        (AgentKind::ClaudeCode, "claude"),
        (AgentKind::Codex, "codex"),
        (AgentKind::Cursor, "cursor-agent"),
        (AgentKind::Gemini, "gemini"),
    ]
    .into_iter()
    .filter(|(_, command)| on_path(command))
    .map(|(kind, _)| kind)
    .collect()
}

/// Stops kelve, as `kelve stop` asks: requests in flight finish first.
pub async fn stop(State(app): State<Shared>, _who: Who) -> StatusCode {
    tracing::info!("stopping, as asked");
    app.stop();
    StatusCode::ACCEPTED
}

/// Deletes everything kelve keeps: settings, keys, skills' evidence,
/// debriefs, what they said they know, and work in hand. Skills are the
/// person's own files, and stay. It can't be undone; the settings page says so.
pub async fn everything(State(app): State<Shared>, _me: Me) -> ApiResult<StatusCode> {
    let mut tx = app.db.begin().await?;
    kelve_store::delete_everything(&mut tx).await?;
    tx.commit().await?;
    if let Err(e) = std::fs::remove_file(crate::spec::path(&app))
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(error = %e, "couldn't delete what the person said they know");
    }
    app.reload().await?;
    app.publish(ServerEvent::Settings);
    tracing::info!("deleted everything, as asked");
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::waits_said;

    #[test]
    fn what_waits_is_said_by_its_kind() {
        let k = |kind: &str, n, about: &str| vec![(kind.to_string(), n, about.to_string())];
        assert_eq!(waits_said(&[]), None);
        assert_eq!(
            waits_said(&k(
                "signal",
                1,
                "What shows “Walk folders with walkdir” in code"
            ))
            .as_deref(),
            Some("your “Walk folders with walkdir” part waits to be checked")
        );
        assert_eq!(
            waits_said(&k("signal", 3, "What shows “A” in code")).as_deref(),
            Some("your parts wait to be checked")
        );
        assert_eq!(
            waits_said(&k("research", 1, "Looking into retries")).as_deref(),
            Some("what you asked waits to be looked into")
        );
    }
}
