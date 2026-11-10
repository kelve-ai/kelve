//! How you work, the skill kept as `everywhere`: its questions wait behind
//! every other skill's, on home and in One more; an answer into it is never
//! checked, and every part of it is always sent; it has no track; a store
//! from when it was Everywhere, and checked, is put right as kelve starts.
//! And home's tracks, which open a skill's questions when it has some, or
//! the skill.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::extract::State;
use kelve_core::views::{HomeAskKind, PartCheck};
use kelve_server::api::debriefs as api;
use kelve_server::auth::Me;
use kelve_server::state::Shared;
use kelve_server::teach::{self, AnswerIn, NextIn};

/// Work with a choice in Rust, the agent's own.
const RETRY: &str = "---
kelve: debrief/1
title: Retry failed downloads
---

## What it did

When a download fails, fetch [tries again](src/retry.rs:1-4), waiting longer each time.

## How it went about it

### Write the waiting by hand, with no retry crate
- lines: src/retry.rs 1-4
- ask: When should a retry be a loop by hand, and when a crate?
- draft: By hand while it's a few lines and a fixed number of tries.
- heading: Retries by hand or from a crate
- section: How you like it

I wrote the retry [by hand](src/retry.rs:1-4): it's a few lines, and adds no dependency.
";

/// Work the person corrected, about how to work itself.
const ASKED: &str = "---
kelve: debrief/1
title: Tidy the retry module
---

## What it did

The retry module [is tidied](src/retry.rs:1-4).

## How it went about it

### Rewrite the module without asking
- from: what you said
- lines: src/retry.rs 1-4
- skill: everywhere
- ask: When should I stop and ask before changing more than I was asked to?
- draft: Ask before changing anything I didn't ask for, however small it looks.
- heading: Ask before going further
- section: How you like it

I [rewrote the module](src/retry.rs:1-4) while I was there. You stopped me and said to ask first.
";

/// A debrief the agent wrote, ready to read, in `root`, written `ago`
/// milliseconds ago: its id.
async fn written(app: &Shared, root: &str, title: &str, markdown: &str, ago: i64) -> i64 {
    let mut conn = app.db.acquire().await.unwrap();
    let at = kelve_store::now() - ago;
    let id: i64 = sqlx::query_scalar(
        "insert into debriefs (root, made_at, updated_at) values (?, ?, ?) returning id",
    )
    .bind(root)
    .bind(at)
    .bind(at)
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    kelve_store::debriefs::written(&mut conn, id, title, "small", markdown)
        .await
        .unwrap();
    sqlx::query("update debriefs set updated_at = ?, made_at = ? where id = ?")
        .bind(at)
        .bind(at)
        .bind(id)
        .execute(&mut *conn)
        .await
        .unwrap();
    id
}

/// The project the work is in, with the lines the questions are about.
fn fetch(name: &str) -> String {
    let root = std::env::temp_dir()
        .join(format!("kelve-how-{}-{name}", std::process::id()))
        .join("fetch");
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("src/retry.rs"),
        "fn retry() {\n    for _ in 0..3 {\n        walk(dir);\n    }\n}\n",
    )
    .unwrap();
    root.to_string_lossy().into_owned()
}

fn skill_file(app: &Shared, name: &str) -> Option<String> {
    std::fs::read_to_string(app.config.skills_dir.join(name).join("SKILL.md")).ok()
}

async fn home(app: &Shared) -> kelve_core::views::HomeView {
    api::home(State(app.clone()), Me).await.unwrap().0
}

async fn how_you_work(app: &Shared) -> kelve_store::skills::Skill {
    let mut conn = app.db.acquire().await.unwrap();
    kelve_store::skills::by_name(&mut conn, "", "everywhere")
        .await
        .unwrap()
        .expect("the skill")
}

#[tokio::test]
async fn its_questions_wait_behind_other_skills_and_its_parts_are_never_checked() {
    let app = common::kelve_checking().await;
    let root = fetch("loop");
    // The agent's own choice, in Rust, first; then, newer, what the person
    // corrected about how to work.
    let retry = written(&app, &root, "Retry failed downloads", RETRY, 60_000).await;
    let asked = written(&app, &root, "Tidy the retry module", ASKED, 1_000).await;

    // Its own hand-over asks it, as How you work.
    let page = teach::handed_over(&app, asked).await.unwrap();
    let q = page.question.expect("its question");
    assert_eq!(q.skill.name, "everywhere");
    assert_eq!(q.skill.title, "How you work");

    // Home's top line is the skill that can be scored, though the other is
    // a correction, and newer; and One more, from any pile, is too.
    let top = home(&app).await.next.expect("a top line");
    assert_eq!(top.kind, HomeAskKind::Teach);
    assert_eq!(top.title, "Teach Rust");
    assert_eq!(top.to.as_deref(), Some("teach/rust"));
    let more = teach::next(
        &app,
        &NextIn {
            skill: None,
            not: Vec::new(),
        },
    )
    .await
    .unwrap()
    .question
    .expect("one more");
    assert_eq!(more.skill.name, "rust");

    // Rust's answered: its skill is made, with its track, which opens the
    // skill now nothing waits to be asked in it.
    teach::answer(
        &app,
        &AnswerIn {
            debrief: retry,
            key: more.key.clone(),
            answer: "By hand while it's a few lines, with `for` and a fixed number of tries."
                .into(),
        },
    )
    .await
    .unwrap();
    let now = home(&app).await;
    assert_eq!(
        now.tracks.iter().map(|t| &t.skill).collect::<Vec<_>>(),
        ["rust"]
    );
    assert_eq!(now.track_to, ["skills/rust"]);

    // Only then is How you work's the top line, in its own words, and
    // reachable by going deeper in it.
    let top = now.next.expect("a top line");
    assert_eq!(top.title, "Teach your agent how you work");
    assert_eq!(top.sub, "Questions from what you corrected, best first.");
    assert_eq!(top.go.as_deref(), Some("Open its questions"));
    assert_eq!(top.to.as_deref(), Some("teach/everywhere"));
    let deeper = teach::next(
        &app,
        &NextIn {
            skill: Some("everywhere".into()),
            not: Vec::new(),
        },
    )
    .await
    .unwrap();
    assert_eq!(deeper.pile.as_deref(), Some("How you work"));
    assert_eq!(
        deeper.question.as_ref().map(|q| q.key.as_str()),
        Some(q.key.as_str())
    );

    // Answered: a part of How you work, on disk as `everywhere`, which
    // agents load always. No check starts, and nothing says one would.
    let words = "Ask before changing anything I didn't ask for, however small it looks to you.";
    let part = teach::answer(
        &app,
        &AnswerIn {
            debrief: asked,
            key: q.key.clone(),
            answer: words.into(),
        },
    )
    .await
    .unwrap();
    assert_eq!(part.skill.title, "How you work");
    assert_eq!(part.file, "everywhere/SKILL.md");
    assert_eq!(part.check, PartCheck::NotChecked);
    assert_eq!(part.held, None);
    assert!(part.verdict.is_none() && part.run.is_none());
    let file = skill_file(&app, "everywhere").unwrap();
    assert!(file.contains("\nname: everywhere\n"), "{file}");
    assert!(
        file.contains("\ndescription: Use always, in any project.\n"),
        "{file}"
    );
    assert!(file.contains("\n# How you work\n"), "{file}");
    assert!(file.contains(words), "{file}");

    // Nothing offers a check of it, starts one, or takes one up unasked.
    let skill = how_you_work(&app).await;
    let offer = kelve_server::skill_checks::offer(&app, &skill)
        .await
        .unwrap();
    assert!(offer.parts.is_empty() && offer.held.is_none(), "{offer:?}");
    assert!(
        kelve_server::skill_checks::start(&app, &skill, &[], None)
            .await
            .is_err()
    );
    kelve_server::skill_checks::auto(&app).await.unwrap();
    let mut conn = app.db.acquire().await.unwrap();
    let parts = kelve_store::skills::parts(&mut conn, skill.id, false)
        .await
        .unwrap();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].state, "unchecked");
    assert!(
        kelve_server::skill_checks::held(&mut conn, skill.id)
            .await
            .unwrap()
            .is_empty(),
        "never held back"
    );
    assert!(
        kelve_server::skill_checks::sent(&mut conn, &parts[0])
            .await
            .unwrap()
    );
    drop(conn);

    // It has no track, on home or on Your agent, and the timeline names it
    // as people read it.
    let now = home(&app).await;
    assert_eq!(now.tracks.len(), 1);
    assert!(now.also.is_empty(), "{:?}", now.also);
    assert!(
        kelve_server::your_agent::tracks(&app)
            .await
            .unwrap()
            .iter()
            .all(|t| t.skill != "everywhere")
    );
    let lines: Vec<_> = now.days.iter().flat_map(|d| &d.items).collect();
    assert!(
        lines
            .iter()
            .any(|i| i.title == "Added to How you work: Ask before going further"),
        "{lines:?}"
    );
    let _ = std::fs::remove_dir_all(std::path::Path::new(&root).parent().unwrap());
}

#[tokio::test]
async fn a_track_opens_its_skills_questions_while_one_waits() {
    let app = common::kelve(None).await;
    let root = fetch("tracks");
    // Rust is the first skill, before anything's taught in it: its track
    // opens its questions, where the page says none waits.
    kelve_server::first_run::chose(&app, "rust").await.unwrap();
    let now = home(&app).await;
    assert_eq!(now.tracks.len(), 1);
    assert_eq!(now.track_to, ["teach/rust"]);
    // A question waits in it: the same.
    written(&app, &root, "Retry failed downloads", RETRY, 1_000).await;
    assert_eq!(home(&app).await.track_to, ["teach/rust"]);
    let _ = std::fs::remove_dir_all(std::path::Path::new(&root).parent().unwrap());
}

#[tokio::test]
async fn a_store_from_when_it_was_everywhere_and_checked_is_put_right() {
    let app = common::kelve(None).await;
    // As an older kelve left it: titled Everywhere, a part checked twice
    // and found to change nothing, so no longer sent.
    let old = "---\nname: everywhere\ndescription: Use always, in any project.\n---\n\n# Everywhere\n\nWhat holds in every kind of work.\n\n## How you like it\n\n### Ask before going further\nAsk before changing anything I didn't ask for.\n";
    kelve_server::skills_home::write(&app.config.skills_dir, "everywhere", old).unwrap();
    kelve_server::skills_sync::sync_skill(&app, "", "everywhere")
        .await
        .unwrap();
    let skill = how_you_work(&app).await;
    {
        let mut conn = app.db.acquire().await.unwrap();
        let row = kelve_store::skills::parts(&mut conn, skill.id, false)
            .await
            .unwrap()
            .remove(0);
        for batch in [1, 2] {
            kelve_store::checking::decided(
                &mut conn,
                &kelve_store::checking::Decided {
                    id: 0,
                    part: row.id,
                    batch,
                    body_hash: row.body_hash.clone(),
                    verdict: "already_does".into(),
                    line: "Your agent asked first anyway.".into(),
                    used: None,
                    partial: None,
                    checked_with: None,
                    model: None,
                    tasks: 2,
                    at: batch,
                },
            )
            .await
            .unwrap();
        }
        kelve_store::skills::checked(&mut conn, row.id, "no_difference", Some("Nothing"), None)
            .await
            .unwrap();
        assert!(
            !kelve_server::skill_checks::sent(&mut conn, &row)
                .await
                .unwrap()
        );
    }

    kelve_server::how_you_work::settle(&app).await.unwrap();

    // Its title is How you work; its name, its description and its part
    // are as they were.
    let file = skill_file(&app, "everywhere").unwrap();
    assert_eq!(file, old.replace("# Everywhere", "# How you work"));
    // What checks found is forgotten: the part is sent again, with no
    // verdict and no state.
    let mut conn = app.db.acquire().await.unwrap();
    let row = kelve_store::skills::parts(&mut conn, skill.id, false)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(row.state, "unchecked");
    assert!(row.checked_at.is_none() && row.note.is_none());
    assert!(
        kelve_server::skill_checks::sent(&mut conn, &row)
            .await
            .unwrap()
    );
    assert!(
        kelve_server::skill_checks::verdict_of(&mut conn, &row)
            .await
            .unwrap()
            .is_none()
    );
    drop(conn);
    // Once it's right, starting again changes nothing; and a title the
    // person gave it stays theirs.
    kelve_server::how_you_work::settle(&app).await.unwrap();
    assert_eq!(skill_file(&app, "everywhere").unwrap(), file);
    let theirs = file.replace("# How you work", "# My ways");
    kelve_server::skills_home::write(&app.config.skills_dir, "everywhere", &theirs).unwrap();
    kelve_server::how_you_work::settle(&app).await.unwrap();
    assert_eq!(skill_file(&app, "everywhere").unwrap(), theirs);
}
