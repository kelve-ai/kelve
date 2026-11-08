//! What each debrief covered (`core::covered`), by repository: the commits
//! it was of, each file's patch, and the lines those added and took out.

use std::collections::BTreeMap;

use kelve_core::covered::{Covered, Lines};
use sqlx::Connection;

use crate::{Conn, Result};

/// What the debriefs of a repository covered, all but `except`'s.
pub async fn of_repo(conn: &mut Conn, repo: &str, except: Option<i64>) -> Result<Covered> {
    let rows: Vec<(String, String, Option<String>)> = sqlx::query_as(
        "select kind, key, lines from debriefed where repo = ? and (? is null or debrief != ?)",
    )
    .bind(repo)
    .bind(except)
    .bind(except)
    .fetch_all(&mut *conn)
    .await?;
    let mut out = Covered::default();
    for (kind, key, lines) in rows {
        match kind.as_str() {
            "commit" => {
                out.commits.insert(key);
            }
            "patch" => {
                out.patches.insert(key);
            }
            _ => {
                let lines: Lines = lines
                    .and_then(|l| serde_json::from_str(&l).ok())
                    .unwrap_or_default();
                let mut one = Covered::default();
                one.lines.insert(key, lines);
                out.join(&one);
            }
        }
    }
    Ok(out)
}

/// What one debrief covered.
async fn of_debrief(conn: &mut Conn, debrief: i64) -> Result<BTreeMap<String, Lines>> {
    let rows: Vec<(String, Option<String>)> =
        sqlx::query_as("select key, lines from debriefed where debrief = ? and kind = 'lines'")
            .bind(debrief)
            .fetch_all(&mut *conn)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(k, l)| {
            (
                k,
                l.and_then(|l| serde_json::from_str(&l).ok())
                    .unwrap_or_default(),
            )
        })
        .collect())
}

/// A debrief covers this too, in its repository, beside what it covered.
pub async fn keep(conn: &mut Conn, debrief: i64, repo: &str, covered: &Covered) -> Result<()> {
    if repo.is_empty() || covered.is_empty() {
        return Ok(());
    }
    let mut lines = of_debrief(conn, debrief).await?;
    let mut tx = conn.begin_with("begin immediate").await?;
    for (kind, keys) in [("commit", &covered.commits), ("patch", &covered.patches)] {
        for key in keys {
            sqlx::query(
                "insert into debriefed (debrief, repo, kind, key) values (?, ?, ?, ?)
                 on conflict do nothing",
            )
            .bind(debrief)
            .bind(repo)
            .bind(kind)
            .bind(key)
            .execute(&mut *tx)
            .await?;
        }
    }
    for (path, more) in &covered.lines {
        let mut one = Covered::default();
        one.lines
            .insert(path.clone(), lines.remove(path).unwrap_or_default());
        let mut add = Covered::default();
        add.lines.insert(path.clone(), more.clone());
        one.join(&add);
        let json = serde_json::to_string(&one.lines[path]).unwrap_or_else(|_| "{}".into());
        sqlx::query(
            "insert into debriefed (debrief, repo, kind, key, lines) values (?, ?, 'lines', ?, ?)
             on conflict (debrief, kind, key) do update set lines = excluded.lines",
        )
        .bind(debrief)
        .bind(repo)
        .bind(path)
        .bind(json)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use crate::memory;
    use kelve_core::covered::{CommitPatch, FilePatch, Patches};

    #[tokio::test]
    async fn what_a_debrief_covered_is_kept_by_repository_and_joined() {
        let pool = memory().await.expect("a store");
        let mut conn = pool.acquire().await.expect("a connection");
        let at = crate::now();
        let mut ids = Vec::new();
        for _ in 0..2 {
            let id: i64 = sqlx::query_scalar(
                "insert into debriefs (root, made_at, updated_at) values ('/w', ?, ?) returning id",
            )
            .bind(at)
            .bind(at)
            .fetch_one(&mut *conn)
            .await
            .expect("a debrief");
            ids.push(id);
        }
        let patches = |line: &str| Patches {
            repo: "/w/.git".into(),
            commits: vec![CommitPatch {
                id: format!("c-{line}"),
                subject: String::new(),
                files: vec![FilePatch::new("a.rs", vec![line.into()], vec![])],
            }],
            ..Default::default()
        };
        keep(&mut conn, ids[0], "/w/.git", &Covered::of(&patches("one")))
            .await
            .expect("kept");
        keep(&mut conn, ids[0], "/w/.git", &Covered::of(&patches("two")))
            .await
            .expect("kept");
        keep(
            &mut conn,
            ids[1],
            "/w/.git",
            &Covered::of(&patches("three")),
        )
        .await
        .expect("kept");
        let all = of_repo(&mut conn, "/w/.git", None).await.expect("read");
        assert_eq!(all.commits.len(), 3);
        assert_eq!(all.lines["a.rs"].added.len(), 3);
        let others = of_repo(&mut conn, "/w/.git", Some(ids[1]))
            .await
            .expect("read");
        assert_eq!(others.commits.len(), 2);
        assert_eq!(
            others.lines["a.rs"].added.len(),
            2,
            "both of the first's, joined"
        );
        assert!(
            of_repo(&mut conn, "/x/.git", None)
                .await
                .expect("read")
                .is_empty()
        );
    }
}
