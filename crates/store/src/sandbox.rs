//! The sandbox as the person arranges it (`core::tree`): its folders and
//! tasks as rows of a tree, and the person's own tasks, each its file.
//! What a move, a deletion or an import does is worked out in `core`; this
//! keeps it. Private: nothing here leaves the person's computer.

use kelve_core::tree::{Node, OWN};

use crate::{Conn, Result, now};

type Row = (
    i64,
    Option<i64>,
    i64,
    String,
    Option<String>,
    Option<String>,
);

fn node(r: Row) -> Node {
    Node {
        id: r.0,
        parent: r.1,
        place: r.2,
        name: r.3,
        task: r.4,
        builtin: r.5,
    }
}

/// Every folder and task of the tree, in no order: `core::tree` puts them
/// in theirs.
pub async fn nodes(conn: &mut Conn) -> Result<Vec<Node>> {
    let rows: Vec<Row> =
        sqlx::query_as("select id, parent, place, name, task, builtin from sandbox")
            .fetch_all(&mut *conn)
            .await?;
    Ok(rows.into_iter().map(node).collect())
}

/// Adds a folder: its id.
pub async fn add_folder(
    conn: &mut Conn,
    parent: Option<i64>,
    place: i64,
    name: &str,
    builtin: Option<&str>,
) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into sandbox (parent, place, name, builtin) values (?, ?, ?, ?) returning id",
    )
    .bind(parent)
    .bind(place)
    .bind(name)
    .bind(builtin)
    .fetch_one(&mut *conn)
    .await?)
}

/// Adds one of kelve's tasks, by its id: its place's id.
pub async fn add_task(
    conn: &mut Conn,
    parent: Option<i64>,
    place: i64,
    name: &str,
    task: &str,
) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into sandbox (parent, place, name, task) values (?, ?, ?, ?) returning id",
    )
    .bind(parent)
    .bind(place)
    .bind(name)
    .bind(task)
    .fetch_one(&mut *conn)
    .await?)
}

/// Adds a task of the person's own, its file as kelve writes it: its id,
/// `own-<n>`, by its place's.
pub async fn add_own(
    conn: &mut Conn,
    parent: Option<i64>,
    place: i64,
    name: &str,
    file: &str,
) -> Result<String> {
    let id: i64 = sqlx::query_scalar(
        "insert into sandbox (parent, place, name) values (?, ?, ?) returning id",
    )
    .bind(parent)
    .bind(place)
    .bind(name)
    .fetch_one(&mut *conn)
    .await?;
    let task = format!("{OWN}{id}");
    sqlx::query("update sandbox set task = ? where id = ?")
        .bind(&task)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    put_own(conn, &task, file).await?;
    Ok(task)
}

/// Keeps a task of the person's own, its file as kelve writes it, in place
/// of what was there.
pub async fn put_own(conn: &mut Conn, task: &str, file: &str) -> Result<()> {
    sqlx::query(
        "insert into own_tasks (id, file, at) values (?, ?, ?)
         on conflict (id) do update set file = excluded.file, at = excluded.at",
    )
    .bind(task)
    .bind(file)
    .bind(now())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A task of the person's own: its file.
pub async fn own(conn: &mut Conn, task: &str) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("select file from own_tasks where id = ?")
            .bind(task)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

/// Every task of the person's own: its id and its file.
pub async fn owns(conn: &mut Conn) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query_as("select id, file from own_tasks order by id")
        .fetch_all(&mut *conn)
        .await?)
}

/// Renames a folder or a task.
pub async fn rename(conn: &mut Conn, id: i64, name: &str) -> Result<bool> {
    Ok(sqlx::query("update sandbox set name = ? where id = ?")
        .bind(name)
        .bind(id)
        .execute(&mut *conn)
        .await?
        .rows_affected()
        > 0)
}

/// Puts a folder or a task in a folder (none: the top), at a place.
pub async fn place(conn: &mut Conn, id: i64, parent: Option<i64>, place: i64) -> Result<()> {
    sqlx::query("update sandbox set parent = ?, place = ? where id = ?")
        .bind(parent)
        .bind(place)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Takes places out of the tree, and the person's own tasks among them,
/// with their flows and what was learnt from them. The lines learnt stay
/// theirs.
pub async fn remove(conn: &mut Conn, ids: &[i64], tasks: &[String]) -> Result<()> {
    for id in ids {
        sqlx::query("delete from sandbox where id = ?")
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    for t in tasks.iter().filter(|t| t.starts_with(OWN)) {
        for table in [
            "own_tasks where id",
            "flows where task",
            "learnt where task",
        ] {
            sqlx::query(sqlx::AssertSqlSafe(format!("delete from {table} = ?")))
                .bind(t)
                .execute(&mut *conn)
                .await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[tokio::test]
    async fn the_tree_and_the_persons_own_tasks_are_kept() {
        let pool = crate::memory().await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        assert!(nodes(&mut conn).await.unwrap().is_empty());
        let start = add_folder(&mut conn, None, 0, "Start here", Some("Start here"))
            .await
            .unwrap();
        add_task(
            &mut conn,
            Some(start),
            0,
            "your-first-flow",
            "your-first-flow",
        )
        .await
        .unwrap();
        let mine = add_folder(&mut conn, None, 1, "Mine", None).await.unwrap();
        let own_id = add_own(&mut conn, Some(mine), 0, "a schema change", "{}")
            .await
            .unwrap();
        assert!(own_id.starts_with(OWN));
        assert_eq!(
            own(&mut conn, &own_id).await.unwrap().as_deref(),
            Some("{}")
        );
        put_own(&mut conn, &own_id, "{\"x\":1}").await.unwrap();
        assert_eq!(
            owns(&mut conn).await.unwrap(),
            [(own_id.clone(), "{\"x\":1}".to_string())]
        );
        // Renamed, and moved to the top.
        assert!(rename(&mut conn, mine, "Data").await.unwrap());
        assert!(!rename(&mut conn, 999, "x").await.unwrap());
        let n = nodes(&mut conn).await.unwrap();
        let task = n
            .iter()
            .find(|x| x.task.as_deref() == Some(own_id.as_str()))
            .unwrap();
        place(&mut conn, task.id, None, 5).await.unwrap();
        let n = nodes(&mut conn).await.unwrap();
        let task = n
            .iter()
            .find(|x| x.task.as_deref() == Some(own_id.as_str()))
            .unwrap();
        assert_eq!((task.parent, task.place), (None, 5));
        assert_eq!(n.iter().find(|x| x.id == mine).unwrap().name, "Data");
        // Deleted, with its flow; ids aren't used again.
        crate::flows::put(&mut conn, &own_id, crate::flows::Whose::You, "say: Done.")
            .await
            .unwrap();
        remove(&mut conn, &[task.id], std::slice::from_ref(&own_id))
            .await
            .unwrap();
        assert_eq!(own(&mut conn, &own_id).await.unwrap(), None);
        assert_eq!(
            crate::flows::get(&mut conn, &own_id, crate::flows::Whose::You)
                .await
                .unwrap(),
            None
        );
        let again = add_own(&mut conn, None, 0, "another", "{}").await.unwrap();
        assert_ne!(again, own_id);
        // A folder's things go with it.
        let f = add_folder(&mut conn, None, 2, "Gone", None).await.unwrap();
        add_folder(&mut conn, Some(f), 0, "Inner", None)
            .await
            .unwrap();
        remove(&mut conn, &[f], &[]).await.unwrap();
        let names: Vec<String> = nodes(&mut conn)
            .await
            .unwrap()
            .into_iter()
            .map(|n| n.name)
            .collect();
        assert!(!names.contains(&"Inner".to_string()), "{names:?}");
    }
}
