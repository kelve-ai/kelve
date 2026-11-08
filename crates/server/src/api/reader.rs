//! Work the agent handed over, as the web app finds it: `#/o/<id>`, which
//! leads to its debrief, or to the change file by file while there's none.
//! Only the person reads it; kelve's command line can hand work over, and
//! learn whether a browser opened, nothing more.

use std::path::Path;

use axum::Json;
use axum::extract::{Path as UrlPath, State};
use kelve_core::views::{Opened, ServerEvent};

use crate::auth::Me;
use crate::error::{ApiError, ApiResult};
use crate::reader::{self, Open};
use crate::state::Shared;

/// Shows the person what was handed over, in a new browser tab, which
/// brings their browser to the front, so they see it at once; a tab they
/// have open on something else, perhaps another agent's work, stays where
/// it is (Nathan, 29 October). Work handed over doesn't come here if a tab's
/// open: that tab goes to it (`App::show_in_tab`; Nathan, 5 November). It's
/// signed in by a one-time link that goes to the person, never to whoever
/// asked. Whether they see it.
pub async fn show(app: &Shared, id: i64) -> ApiResult<bool> {
    let link = crate::auth::link_to(app, Some(id)).await?;
    Ok(app.hand_off(&link))
}

/// Opens a change in the repository a path is in, by its words:
/// `uncommitted`, `against main`, `since main` or `commit 3f2a9c1`. Its id.
pub async fn open_at(app: &Shared, path: &str, change: &str) -> ApiResult<i64> {
    let path = reader::unshown(path);
    if !path.is_absolute() {
        return Err(ApiError::bad_request(
            "Give kelve the whole path, from the root.",
        ));
    }
    let path = std::fs::canonicalize(&path).map_err(|_| {
        ApiError::not_found(format!("There's nothing at {}.", reader::shown(&path)))
    })?;
    let name = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| reader::shown(p))
    };
    let words = change.trim();
    let which = reader::which(words).ok_or_else(|| {
        ApiError::bad_request("Say which change: uncommitted, against a branch, or a commit.")
    })?;
    let start = if path.is_dir() {
        path.clone()
    } else {
        path.parent().map(Path::to_path_buf).unwrap_or_default()
    };
    let root = kelve_engine::git::root_of(&start).ok_or_else(|| {
        ApiError::bad_request(
            "That folder isn't in a git repository, so there's no work to hand over.",
        )
    })?;
    let title = match which {
        kelve_engine::git::Which::Uncommitted => "Uncommitted changes".to_string(),
        kelve_engine::git::Which::Against(ref base) => format!("{} against {base}", name(&root)),
        kelve_engine::git::Which::Commit(ref rev) => format!("Commit {rev}"),
        kelve_engine::git::Which::Since(ref base) => format!("{} since {base}", name(&root)),
    };
    let root_text = root.display().to_string();
    let id = {
        let mut conn = app.db.acquire().await?;
        let id =
            kelve_store::reader::open(&mut conn, "change", &root_text, "", words, &title).await?;
        // What was opened last comes first: Do next said before it no longer
        // jumps ahead of it, though Do next said after it still does.
        kelve_store::asks::let_go_of_first(&mut conn).await?;
        id
    };
    app.publish(ServerEvent::Opened);
    app.publish(ServerEvent::Asks);
    tracing::info!("opened a change");
    crate::counts::count(app, "opened.change").await;
    Ok(id)
}

/// Work handed over, by its id: where the web app shows it.
pub async fn one(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
) -> ApiResult<Json<Opened>> {
    let open = reader::opened(&app, id).await?;
    Ok(Json(view_of(&app, &open).await?))
}

/// What was handed over, with the handover kept for it and its debrief, if
/// there are: where the web app shows it, unless the debrief waits for the
/// evening.
async fn view_of(app: &Shared, open: &Open) -> ApiResult<Opened> {
    let mut view = open.view();
    if open.row.kind == "change" {
        let mut conn = app.db.acquire().await?;
        if let Some((handover, debrief)) =
            kelve_store::handovers::latest_for(&mut conn, open.row.id).await?
        {
            view.handover = Some(handover);
            view.debrief = debrief;
        }
        drop(conn);
        if view.debrief.is_some() {
            view.waits = crate::sitting::waits(app).await?;
        }
    }
    Ok(view)
}
