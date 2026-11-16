//! The sandbox's tree, for the person on this browser: listing it, making
//! a folder, renaming, moving and putting things in order, deleting what's
//! theirs, importing task files into a folder, and exporting a folder as a
//! zip of its task files, folders kept (`core::tree`, `server::sandbox`).
//! kelve's own tasks can be moved and renamed, never deleted.

use axum::Json;
use axum::extract::{Path as UrlPath, State};
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use kelve_core::tree::{
    self, Import, Imported, Moved, NewFolder, Node, NotImported, Renamed, SandboxView,
};
use kelve_core::views::ServerEvent;
use kelve_store::sandbox as store;

use crate::auth::Me;
use crate::error::{ApiError, ApiResult};
use crate::sandbox;
use crate::state::Shared;

async fn view(app: &Shared, nodes: &[Node]) -> ApiResult<SandboxView> {
    let tasks = sandbox::tasks(app, nodes).await?;
    Ok(SandboxView {
        tree: tree::shown(nodes, &|id| tasks.get(id).map(|t| t.title.clone())),
    })
}

/// The task file format, as "See the format" shows it: kelve's first task,
/// and the moments.
pub async fn format(_me: Me) -> Json<tree::TaskFormat> {
    let c = crate::content::get();
    let first = c.tasks.first().and_then(|t| c.files.get(&t.id));
    Json(tree::TaskFormat::of(first))
}

pub async fn list(State(app): State<Shared>, _me: Me) -> ApiResult<Json<SandboxView>> {
    let nodes = sandbox::tree(&app).await?;
    Ok(Json(view(&app, &nodes).await?))
}

/// Makes a folder, last in the one it goes in.
pub async fn new_folder(
    State(app): State<Shared>,
    _me: Me,
    Json(ask): Json<NewFolder>,
) -> ApiResult<Json<SandboxView>> {
    let name = named(&ask.name)?;
    sandbox::tree(&app).await?;
    {
        let _one = app.arranging.lock().await;
        let mut conn = app.db.acquire().await?;
        let nodes = store::nodes(&mut conn).await?;
        let parent = folder(&nodes, ask.inside)?;
        if parent.is_some_and(|p| tree::path(&nodes, p).len() + 1 >= tree::DEEPEST) {
            return Err(ApiError::bad_request(
                "That's as deep as folders go. Make it further up.",
            ));
        }
        let place = tree::next_place(&nodes, parent);
        store::add_folder(&mut conn, parent, place, &name, None).await?;
    }
    changed(&app).await
}

/// Renames a folder or a task: kelve's own too.
pub async fn rename(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Json(ask): Json<Renamed>,
) -> ApiResult<Json<SandboxView>> {
    let name = named(&ask.name)?;
    sandbox::tree(&app).await?;
    {
        let _one = app.arranging.lock().await;
        let mut conn = app.db.acquire().await?;
        if !store::rename(&mut conn, id, &name).await? {
            return Err(gone());
        }
    }
    changed(&app).await
}

/// Moves a folder or a task, and puts what's around it in order.
pub async fn move_to(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
    Json(ask): Json<Moved>,
) -> ApiResult<Json<SandboxView>> {
    sandbox::tree(&app).await?;
    {
        let _one = app.arranging.lock().await;
        let mut tx = app.db.begin().await?;
        let nodes = store::nodes(&mut tx).await?;
        let changes = tree::moved(&nodes, id, ask.to, ask.at).map_err(ApiError::bad_request)?;
        for (n, parent, place) in changes {
            store::place(&mut tx, n, parent, place).await?;
        }
        tx.commit().await?;
    }
    changed(&app).await
}

/// Deletes a folder or a task of the person's own, and everything in it,
/// with their flows. kelve's own stay: a folder holding any is refused.
pub async fn delete(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
) -> ApiResult<Json<SandboxView>> {
    sandbox::tree(&app).await?;
    {
        let _one = app.arranging.lock().await;
        let mut tx = app.db.begin().await?;
        let nodes = store::nodes(&mut tx).await?;
        let (ids, tasks) = tree::removal(&nodes, id).map_err(ApiError::bad_request)?;
        store::remove(&mut tx, &ids, &tasks).await?;
        tx.commit().await?;
    }
    changed(&app).await
}

/// Imports task files into a folder, their folders kept. A task file of
/// the same name in the same folder, one of the person's own, takes its
/// place; anything else comes in beside what's there. A file that isn't a
/// task kelve can take comes back with what's wrong, on its line.
pub async fn import(
    State(app): State<Shared>,
    _me: Me,
    Json(ask): Json<Import>,
) -> ApiResult<Json<Imported>> {
    if ask.files.len() > tree::MOST_FILES {
        return Err(ApiError::bad_request(format!(
            "That's more than {} files. Import a folder at a time.",
            tree::MOST_FILES
        )));
    }
    let plan = tree::plan(&ask.files);
    sandbox::tree(&app).await?;
    let mut added = Vec::new();
    {
        let _one = app.arranging.lock().await;
        let mut tx = app.db.begin().await?;
        let mut nodes = store::nodes(&mut tx).await?;
        let into = folder(&nodes, ask.into)?;
        for t in &plan.tasks {
            // Its folders, made where they aren't there.
            let mut at = into;
            for name in &t.folder {
                if at.is_some_and(|p| tree::path(&nodes, p).len() + 1 >= tree::DEEPEST) {
                    break;
                }
                let there = nodes
                    .iter()
                    .find(|n| n.parent == at && n.folder() && n.name == *name)
                    .map(|n| n.id);
                at = Some(match there {
                    Some(id) => id,
                    None => {
                        let place = tree::next_place(&nodes, at);
                        let id = store::add_folder(&mut tx, at, place, name, None).await?;
                        nodes.push(Node {
                            id,
                            parent: at,
                            place,
                            name: name.clone(),
                            task: None,
                            builtin: None,
                        });
                        id
                    }
                });
            }
            let text = t.file.text();
            let same = nodes.iter().find(|n| {
                n.parent == at && n.name == t.name && n.task.as_deref().is_some_and(tree::own)
            });
            match same.and_then(|n| n.task.clone()) {
                Some(task) => {
                    store::put_own(&mut tx, &task, &text).await?;
                    added.push(task);
                }
                None => {
                    let place = tree::next_place(&nodes, at);
                    let task = store::add_own(&mut tx, at, place, &t.name, &text).await?;
                    nodes.push(Node {
                        id: -1,
                        parent: at,
                        place,
                        name: t.name.clone(),
                        task: Some(task.clone()),
                        builtin: None,
                    });
                    added.push(task);
                }
            }
        }
        tx.commit().await?;
    }
    if !added.is_empty() {
        app.publish(ServerEvent::Sandbox);
    }
    let nodes = sandbox::tree(&app).await?;
    Ok(Json(Imported {
        added,
        problems: plan
            .problems
            .into_iter()
            .map(|(file, problem)| NotImported { file, problem })
            .collect(),
        sandbox: view(&app, &nodes).await?,
    }))
}

/// A folder as a zip of its task files, its folders kept, or a task alone
/// as its file. `0` is the whole sandbox.
pub async fn export(
    State(app): State<Shared>,
    _me: Me,
    UrlPath(id): UrlPath<i64>,
) -> ApiResult<Response> {
    let nodes = sandbox::tree(&app).await?;
    let from = (id != 0).then_some(id);
    let node = match from {
        Some(id) => Some(nodes.iter().find(|n| n.id == id).ok_or_else(gone)?),
        None => None,
    };
    let mut texts = std::collections::BTreeMap::new();
    for n in &nodes {
        if let Some(t) = &n.task
            && let Some(text) = sandbox::file_of(&app, t).await?
        {
            texts.insert(t.clone(), text);
        }
    }
    let files = tree::export(&nodes, from, &|t| texts.get(t).cloned());
    let name = node
        .and_then(|n| tree::name(&n.name))
        .unwrap_or_else(|| "Sandbox".to_string());
    let (body, kind, file) = match node {
        Some(n) if !n.folder() => {
            let body = files.into_iter().next().map(|(_, t)| t).unwrap_or_default();
            (
                body.into_bytes(),
                "application/json",
                format!("{name}.json"),
            )
        }
        _ => {
            let entries: Vec<(String, Vec<u8>)> = files
                .into_iter()
                .map(|(p, t)| (p, t.into_bytes()))
                .collect();
            (
                kelve_core::zip::zip(&entries),
                "application/zip",
                format!("{name}.zip"),
            )
        }
    };
    let mut response = body.into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    if let Ok(v) = HeaderValue::from_str(&disposition(&file)) {
        headers.insert(header::CONTENT_DISPOSITION, v);
    }
    Ok(response)
}

/// An attachment's name, as browsers read it: plain where it can be, and
/// in UTF-8 as well.
fn disposition(file: &str) -> String {
    let plain: String = file
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && c != '"' && c != '\\' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut encoded = String::new();
    for b in file.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            encoded.push(char::from(b));
        } else {
            encoded.push_str(&format!("%{b:02X}"));
        }
    }
    format!("attachment; filename=\"{plain}\"; filename*=UTF-8''{encoded}")
}

/// A name, made safe, or why it can't be one.
fn named(raw: &str) -> ApiResult<String> {
    tree::name(raw).ok_or_else(|| ApiError::bad_request("Give it a name: a few words will do."))
}

/// A folder, by its id: none for the top.
fn folder(nodes: &[Node], id: Option<i64>) -> ApiResult<Option<i64>> {
    match id {
        None => Ok(None),
        Some(id) => match nodes.iter().find(|n| n.id == id) {
            Some(n) if n.folder() => Ok(Some(id)),
            Some(_) => Err(ApiError::bad_request("A task can only go into a folder.")),
            None => Err(gone()),
        },
    }
}

fn gone() -> ApiError {
    ApiError::not_found("That isn't in the sandbox any more. Reload it and try again.")
}

/// The tree changed: other tabs hear, and this one gets it as it is now.
async fn changed(app: &Shared) -> ApiResult<Json<SandboxView>> {
    app.publish(ServerEvent::Sandbox);
    let nodes = sandbox::tree(app).await?;
    Ok(Json(view(app, &nodes).await?))
}
