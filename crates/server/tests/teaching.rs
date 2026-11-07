//! Teaching is safe by construction: a part kelve writes into a skill and
//! one reread from the skills page are the same part, so what a part's
//! checks found survives a second part being placed, a reread, and a hand
//! that moves the blank lines; and two of kelve's jobs adding to the same
//! skill at once both land.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use kelve_server::agent_loop::files;
use kelve_server::skills_sync;
use kelve_server::state::Shared;
use kelve_store::candidates::{self, NewCandidate};
use kelve_store::skills as kept;

const RUST: &str = "---
name: rust
description: How Sam wants Rust written. Use when reading, writing or reviewing Rust.
---

# Rust

Rust that fails clearly and reads plainly, in any project.

## How you like it

### Errors are one enum, with a message for each
A string passed around loses what went wrong.
";

/// A part the learn job placed, proposed, as `agent_loop::learn` keeps it.
async fn proposed(app: &Shared, skill: i64, heading: &str, body: &str) -> i64 {
    let mut conn = app.db.acquire().await.unwrap();
    let id = candidates::add(
        &mut conn,
        &NewCandidate {
            skill: Some(skill),
            work: "rust",
            section: "like",
            heading,
            body: &files::part_markdown(heading, body),
            part: None,
            relation: "new",
            debrief: None,
        },
    )
    .await
    .unwrap();
    sqlx::query("update candidates set state = 'proposed' where id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await
        .unwrap();
    id
}

async fn parts(app: &Shared, skill: i64) -> Vec<kept::Part> {
    let mut conn = app.db.acquire().await.unwrap();
    kept::parts(&mut conn, skill, false).await.unwrap()
}

#[tokio::test]
async fn a_parts_checks_survive_a_second_part_a_reread_and_moved_blank_lines() {
    let app = common::kelve(None).await;
    kelve_server::skills_home::write(&app.config.skills_dir, "rust", RUST).unwrap();
    // The skills page reads it, and its first part is checked.
    let skill = skills_sync::sync_skill(&app, "", "rust")
        .await
        .unwrap()
        .unwrap();
    let first = parts(&app, skill).await;
    assert_eq!(first.len(), 1);
    {
        let mut conn = app.db.acquire().await.unwrap();
        kept::checked(
            &mut conn,
            first[0].id,
            "works",
            Some("Better on 1 of 1 past task."),
            None,
        )
        .await
        .unwrap();
        kept::keep_anyway(&mut conn, first[0].id).await.unwrap();
    }

    // The learn job places a second part.
    let taught = proposed(
        &app,
        skill,
        "Bad arguments exit 1, the tool's own failures exit 2",
        "So scripts can tell a wrong call from a broken tool.",
    )
    .await;
    files::apply(&app, taught).await.unwrap().expect("an edit");
    let after = parts(&app, skill).await;
    assert_eq!(after.len(), 2);
    assert_eq!(after[0].id, first[0].id);
    assert_eq!(after[0].state, "works", "placing a part changed another");
    assert_eq!(
        after[0].note.as_deref(),
        Some("Better on 1 of 1 past task.")
    );
    assert!(after[0].kept);

    // The skills page rereads the file.
    skills_sync::sync_skill(&app, "", "rust").await.unwrap();
    let reread = parts(&app, skill).await;
    assert_eq!(
        reread[0].state, "works",
        "rereading the file changed a part"
    );
    assert!(reread[0].checked_at.is_some());
    assert!(reread[0].kept);

    // A hand moves the blank lines and a tool writes Windows line endings:
    // the words are the same, so the parts are.
    let path = app.config.skills_dir.join("rust/SKILL.md");
    let text = std::fs::read_to_string(&path).unwrap();
    let moved = text
        .replace("each\nA string", "each\n\n\nA string")
        .replace('\n', "\r\n");
    std::fs::write(&path, moved).unwrap();
    skills_sync::sync_skill(&app, "", "rust").await.unwrap();
    let spaced = parts(&app, skill).await;
    assert_eq!(spaced.len(), 2);
    assert_eq!(spaced[0].state, "works", "whitespace changed a part");
    assert_eq!(spaced[0].body_hash, first[0].body_hash);
    assert!(spaced[0].kept);

    // A word changes: that part, and only that part, is to be checked again.
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        text.replace("loses what went wrong", "loses why it went wrong"),
    )
    .unwrap();
    skills_sync::sync_skill(&app, "", "rust").await.unwrap();
    let changed = parts(&app, skill).await;
    assert_eq!(changed[0].state, "unchecked");
    assert_eq!(
        changed[0].note.as_deref(),
        Some("Better on 1 of 1 past task."),
        "what its last check found stays"
    );
    assert!(!changed[0].kept);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_parts_placed_at_once_both_land() {
    let app = common::kelve(None).await;
    kelve_server::skills_home::write(&app.config.skills_dir, "rust", RUST).unwrap();
    let skill = skills_sync::sync_skill(&app, "", "rust")
        .await
        .unwrap()
        .unwrap();
    // Two pipeline workers, each with a learn job's answer for the same
    // skill, on threads of their own; a few times over, as a race is.
    for round in 1..=4 {
        let a = proposed(
            &app,
            skill,
            &format!("Give up after {round} tries"),
            "A call that will never pass fails at once.",
        )
        .await;
        let b = proposed(
            &app,
            skill,
            &format!("Never unwrap outside tests, round {round}"),
            "Return the error instead, so the caller can say what to do.",
        )
        .await;
        let (first, second) = {
            let (one, two) = (app.clone(), app.clone());
            tokio::join!(
                tokio::spawn(async move { files::apply(&one, a).await }),
                tokio::spawn(async move { files::apply(&two, b).await })
            )
        };
        first.unwrap().unwrap().expect("an edit");
        second.unwrap().unwrap().expect("an edit");
        let rust = std::fs::read_to_string(app.config.skills_dir.join("rust/SKILL.md")).unwrap();
        assert!(
            rust.contains(&format!("### Give up after {round} tries")),
            "{rust}"
        );
        assert!(
            rust.contains(&format!("### Never unwrap outside tests, round {round}")),
            "{rust}"
        );
        assert_eq!(parts(&app, skill).await.len(), 1 + 2 * round);
        assert!(kelve_core::skills::check(&rust).is_empty(), "{rust}");
    }
}
