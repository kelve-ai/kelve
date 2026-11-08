//! Today, replayed: how many debriefs a store's handovers would have made
//! with the rules for fewer debriefs. Run by hand, against a copy of a
//! person's store, never the store itself, as
//! `KELVE_REPLAY_DB=/path/to/copy.db cargo test -p kelve-server --test replay -- --ignored --nocapture`.
//! Each handover's change is read as it was kept then, file by file, so
//! what's covered is by patch and by line; the repository each folder is in
//! is read from git. A debrief the person sent is sent here when they sent
//! theirs.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use kelve_core::covered::{self, Covered, FilePatch, Patches};
use kelve_core::due::{self, DebriefsWhen};
use kelve_server::agent_loop::debrief::{WORKING_DAY, due_files, new_part};
use kelve_store::handovers::HandedFile;

#[derive(Debug)]
struct Replayed {
    id: usize,
    repo: String,
    branch: String,
    made: i64,
    sent: Option<i64>,
    handovers: Vec<i64>,
    covered: Covered,
    said: Vec<String>,
    follows: Option<usize>,
}

/// A file's change as kept, as its patch.
fn patch_of(f: &HandedFile) -> FilePatch {
    let hunks: Vec<serde_json::Value> = serde_json::from_str(&f.hunks).unwrap_or_default();
    let mut added = Vec::new();
    let mut removed = Vec::new();
    for l in hunks
        .iter()
        .flat_map(|h| h["lines"].as_array().cloned().unwrap_or_default())
    {
        let text = l["text"].as_str().unwrap_or_default().to_string();
        match l["kind"].as_str() {
            Some("added") => added.push(text),
            Some("removed") => removed.push(text),
            _ => {}
        }
    }
    if f.skip.is_some() {
        added.push(format!("{} {:?}", f.status, f.skip));
    }
    FilePatch::new(&f.path, added, removed)
}

#[tokio::test]
#[ignore = "run by hand, against a copy of a store"]
async fn today_replayed() {
    let Ok(path) = std::env::var("KELVE_REPLAY_DB") else {
        return;
    };
    let pool = sqlx::SqlitePool::connect(&format!("sqlite://{path}?mode=ro"))
        .await
        .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    let since: i64 = std::env::var("KELVE_REPLAY_SINCE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    type Row = (
        i64,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        i64,
        Option<i64>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "select id, root, branch, change, title, said, session, due_why, at, debrief
           from handovers order by id",
    )
    .fetch_all(&mut *conn)
    .await
    .unwrap();
    // When the person sent each debrief, by the latest handover it was of.
    let sent: HashMap<i64, i64> = sqlx::query_as::<_, (i64, i64)>(
        "select handover, sent_at from debriefs where state = 'sent' and handover is not null",
    )
    .fetch_all(&mut *conn)
    .await
    .unwrap()
    .into_iter()
    .collect();
    let mut repos: HashMap<String, String> = HashMap::new();
    let mut made: Vec<Replayed> = Vec::new();
    let mut lines = Vec::new();
    for (id, root, branch, _change, title, said, session, due_why, at, _) in rows {
        let files: Vec<HandedFile> = sqlx::query_as(
            "select path, status, moved_from, skip, added, removed, hunks, text
               from handover_files where handover = ? order by path",
        )
        .bind(id)
        .fetch_all(&mut *conn)
        .await
        .unwrap();
        let repo = repos
            .entry(root.clone())
            .or_insert_with(|| {
                kelve_engine::git::repository(Path::new(&root)).unwrap_or(root.clone())
            })
            .clone();
        // Debriefs the person sent by now are sent.
        for d in &mut made {
            if d.sent.is_none()
                && let Some(s) = d.handovers.iter().filter_map(|h| sent.get(h)).min()
                && *s <= at
            {
                d.sent = Some(*s);
            }
        }
        let day = at - WORKING_DAY;
        let open = made.iter().rposition(|d| {
            d.repo == repo && d.branch == branch && d.sent.is_none() && d.made >= day
        });
        let sent_one = made.iter().rposition(|d| {
            d.repo == repo && d.branch == branch && d.sent.is_some_and(|s| s >= day)
        });
        let mut all = Covered::default();
        let mut others = Covered::default();
        for (i, d) in made.iter().enumerate().filter(|(_, d)| d.repo == repo) {
            all.join(&d.covered);
            if Some(i) != open {
                others.join(&d.covered);
            }
        }
        let p = Patches {
            repo: repo.clone(),
            uncommitted: files.iter().map(patch_of).collect(),
            ..Default::default()
        };
        let new_all = covered::new_in(&p, &all);
        let (_, fresh) = new_part(&files, &new_all);
        let ours: Vec<usize> = open.into_iter().chain(sent_one).collect();
        let said_again = ours.iter().any(|&i| {
            made[i]
                .said
                .iter()
                .any(|s| s.trim() == said.trim() && !s.is_empty())
        });
        let messages: Vec<String> = if session.is_empty() {
            Vec::new()
        } else {
            sqlx::query_scalar(
                "select text from messages where session = ? and at <= ? order by at",
            )
            .bind(&session)
            .bind(at)
            .fetch_all(&mut *conn)
            .await
            .unwrap()
        };
        let asked = due_why == "You asked for one.";
        let decided = due::due(
            &due_files(&fresh),
            &due::Handover {
                said: if said_again {
                    String::new()
                } else {
                    format!("{title} {said}")
                },
                messages,
                covered: !new_all.all(),
                uncommitted: true,
                ..Default::default()
            },
            if asked {
                DebriefsWhen::Every
            } else {
                DebriefsWhen::WorthOne
            },
        );
        let covers = Covered::of(&p);
        let what = if !decided.due {
            if let Some(i) = open.or(sent_one).filter(|_| !files.is_empty()) {
                made[i].covered.join(&covers);
                made[i].handovers.push(id);
                format!("part of #{}, not written again", made[i].id)
            } else {
                "a quiet line".to_string()
            }
        } else if let Some(i) = open {
            made[i].covered.join(&covers);
            made[i].handovers.push(id);
            made[i].said.push(said.clone());
            format!("brings #{} up to date", made[i].id)
        } else {
            let n = made.len() + 1;
            made.push(Replayed {
                id: n,
                repo: repo.clone(),
                branch: branch.clone(),
                made: at,
                sent: None,
                handovers: vec![id],
                covered: covers,
                said: vec![said.clone()],
                follows: sent_one.map(|i| made[i].id),
            });
            match sent_one {
                Some(i) => format!("new debrief #{n}, since they read #{}", made[i].id),
                None => format!("new debrief #{n}"),
            }
        };
        if at >= since {
            lines.push(format!(
                "{id:>3} {:<55} {:<18} {:>3}/{:<3} {:<40} {}",
                root.trim_start_matches("/Users/nathanclark/projects/"),
                branch,
                fresh.len(),
                files.len(),
                what,
                decided.reason
            ));
        }
    }
    println!("handover  folder  branch  new files/handed  what  why");
    for l in &lines {
        println!("{l}");
    }
    let today: Vec<&Replayed> = made.iter().filter(|d| d.made >= since).collect();
    let mut by: BTreeMap<(String, String), usize> = BTreeMap::new();
    for d in &today {
        *by.entry((d.repo.clone(), d.branch.clone())).or_default() += 1;
    }
    println!(
        "\n{} handovers since then made {} debriefs, {} of them after one the person had read.",
        lines.len(),
        today.len(),
        today.iter().filter(|d| d.follows.is_some()).count()
    );
    for d in today {
        println!(
            "  #{} {} {} ({} handovers)",
            d.id,
            d.repo.trim_start_matches("/Users/nathanclark/projects/"),
            d.branch,
            d.handovers.len()
        );
    }
}
