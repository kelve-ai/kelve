//! The sandbox as the person arranges it: its tree of folders and tasks,
//! kept in the store and brought up to date with kelve's own tasks each
//! time it's read (`core::tree`), and every task in it, kelve's or the
//! person's own, as the rest of kelve takes one. One change at a time
//! (`App::arranging`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use kelve_core::task::{Task, TaskFile, read_file};
use kelve_core::tree::{self, Add, Node};
use kelve_store::sandbox as store;

use crate::content;
use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// The tree, with every task of kelve's in it, where kelve made it, and
/// nothing that's gone.
pub async fn tree(app: &Shared) -> ApiResult<Vec<Node>> {
    let _one = app.arranging.lock().await;
    let mut tx = app.db.begin().await?;
    let nodes = store::nodes(&mut tx).await?;
    let adds = tree::to_add(&nodes, content::get());
    let own: BTreeSet<String> = store::owns(&mut tx)
        .await?
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let gone = tree::gone(&nodes, content::get(), &own);
    if adds.is_empty() && gone.is_empty() {
        tx.commit().await?;
        return Ok(nodes);
    }
    let mut folders: BTreeMap<String, i64> = nodes
        .iter()
        .filter_map(|n| Some((n.builtin.clone()?, n.id)))
        .collect();
    let mut places: BTreeMap<Option<i64>, i64> = BTreeMap::new();
    let mut place = |parent: Option<i64>| {
        let p = places
            .entry(parent)
            .or_insert_with(|| tree::next_place(&nodes, parent));
        *p += 1;
        *p - 1
    };
    for add in adds {
        match add {
            Add::Folder { path, parent, name } => {
                let parent = parent.and_then(|p| folders.get(&p).copied());
                let id =
                    store::add_folder(&mut tx, parent, place(parent), &name, Some(&path)).await?;
                folders.insert(path, id);
            }
            Add::Task { task, folder, name } => {
                let parent = folders.get(&folder).copied();
                store::add_task(&mut tx, parent, place(parent), &name, &task).await?;
            }
        }
    }
    store::remove(&mut tx, &gone, &[]).await?;
    let nodes = store::nodes(&mut tx).await?;
    tx.commit().await?;
    Ok(nodes)
}

/// A task, kelve's or the person's own, by its id, with the folders it's
/// in now. None for one there isn't.
pub async fn task(app: &Shared, id: &str) -> ApiResult<Option<Arc<Task>>> {
    let nodes = tree(app).await?;
    let folder = tree::of_task(&nodes, id).map_or(Vec::new(), |n| tree::path(&nodes, n.id));
    if let Some(t) = content::get().task(id) {
        let mut t = t.clone();
        if !folder.is_empty() {
            t.folder = folder;
        }
        return Ok(Some(Arc::new(t)));
    }
    if !tree::own(id) {
        return Ok(None);
    }
    let mut conn = app.db.acquire().await?;
    let Some(text) = store::own(&mut conn, id).await? else {
        return Ok(None);
    };
    Ok(own_task(id, &text, &folder).map(Arc::new))
}

/// A task of the person's own, from its file as kept.
fn own_task(id: &str, text: &str, folder: &[String]) -> Option<Task> {
    let file: TaskFile = read_file(text).file?;
    Some(file.task(id, &format!("{id}.json"), folder))
}

/// A task, by its id, or that there's no such task, in words.
pub async fn made(app: &Shared, id: &str) -> ApiResult<Arc<Task>> {
    task(app, id)
        .await?
        .ok_or_else(|| ApiError::not_found("There's no such task. Choose one from the sandbox."))
}

/// Every task in the tree, by its id: kelve's, and the person's own.
pub async fn tasks(app: &Shared, nodes: &[Node]) -> ApiResult<BTreeMap<String, Task>> {
    let mut out: BTreeMap<String, Task> = content::get()
        .tasks
        .iter()
        .map(|t| (t.id.clone(), t.clone()))
        .collect();
    let mut conn = app.db.acquire().await?;
    for (id, text) in store::owns(&mut conn).await? {
        let folder = tree::of_task(nodes, &id).map_or(Vec::new(), |n| tree::path(nodes, n.id));
        if let Some(t) = own_task(&id, &text, &folder) {
            out.insert(id, t);
        }
    }
    Ok(out)
}

/// A task's file, as kelve writes it: kelve's own as it's built in, the
/// person's as they imported it, secrets out.
pub async fn file_of(app: &Shared, id: &str) -> ApiResult<Option<String>> {
    if let Some(f) = content::get().files.get(id) {
        return Ok(Some(f.text()));
    }
    if !tree::own(id) {
        return Ok(None);
    }
    let mut conn = app.db.acquire().await?;
    Ok(store::own(&mut conn, id).await?)
}
