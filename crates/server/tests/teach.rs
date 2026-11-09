//! Teaching a skill a choice at a time, as the person uses it: every
//! piece of work's choices, gathered by the skill each goes in, the most
//! worth it first; a sheet goes into the skill as it's written, in the
//! section chosen, making the skill when it's the first; a choice put off
//! waits until tomorrow; what's added can be taken back, and the choice waits
//! again; and a choice can start a skill the person hasn't got yet. Home
//! offers the skill, and says what each piece of work gave it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::extract::State;
use kelve_core::skills::SectionKind;
use kelve_core::views::{HomeAskKind, TimelineKind};
use kelve_server::api::debriefs as api;
use kelve_server::auth::Me;
use kelve_server::state::Shared;
use kelve_server::teach::{self, ChoiceIn, SheetIn};

const RETRY: &str = "---
kelve: debrief/1
title: Retry failed downloads
---

## What it did

When a download fails, fetch [tries again](src/retry.rs:1-4), waiting longer each time.

## How it went about it

### Write the waiting by hand, with no retry crate
- lines: src/retry.rs 1-4
- could have: used the backoff crate
- ask: When is a crate worth it, rather than a few lines by hand?
- way: the way it's done here
- way: the other way, next time
- heading: Write the waiting by hand, with no retry crate
- section: How you like it

It's [a few lines](src/retry.rs:1-4), and it adds no dependency.

### Start from 200 milliseconds
- lines: src/retry.rs 3
- ask: How soon should something try again?
- way: the way it's done here
- way: the other way, next time
- heading: Start from milliseconds
- section: How you like it

[Short enough](src/retry.rs:3) that a blip is barely noticed.
";

const PROGRESS: &str = "---
kelve: debrief/1
title: Show progress while downloading
---

## What it did

fetch now [draws a bar](src/progress.rs:1-5) as it downloads.

## How it went about it

### Draw the bar by hand, with no progress crate
- lines: src/progress.rs 1-5
- could have: used indicatif
- ask: Is a progress crate worth it, rather than drawing the bar by hand?
- way: the way it's done here
- way: the other way, next time
- heading: Draw the bar by hand, with no progress crate
- section: How you like it

It's [five lines](src/progress.rs:1-5), and it adds no dependency.

### Show the bar only when someone is watching
- lines: src/main.rs 2-4
- ask: When should a command show progress?
- way: the way it's done here
- way: the other way, next time
- heading: Show the bar only when someone is watching
- section: How you like it

With `--quiet`, or [into a file](src/main.rs:2-4), there's no bar.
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
    sqlx::query("update debriefs set updated_at = ? where id = ?")
        .bind(at)
        .bind(id)
        .execute(&mut *conn)
        .await
        .unwrap();
    id
}

fn sheet(
    item: &kelve_core::views::TeachItem,
    markdown: &str,
    section: SectionKind,
    heading: &str,
) -> SheetIn {
    serde_json::from_value(serde_json::json!({
        "debrief": item.debrief,
        "key": item.key,
        "markdown": markdown,
        "section": section,
        "heading": heading,
    }))
    .unwrap()
}

fn skill_file(app: &Shared, name: &str) -> Option<String> {
    std::fs::read_to_string(app.config.skills_dir.join(name).join("SKILL.md")).ok()
}

#[tokio::test]
async fn every_piece_of_works_choices_teach_one_skill_a_choice_at_a_time() {
    let app = common::kelve(None).await;
    written(&app, "/w/fetch", "Retry failed downloads", RETRY, 60_000).await;
    let _progress = written(
        &app,
        "/w/fetch",
        "Show progress while downloading",
        PROGRESS,
        1_000,
    )
    .await;

    // Home offers the skill both pieces of work are in, which isn't made yet.
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    let next = home.next.clone().unwrap();
    assert_eq!(next.kind, HomeAskKind::Teach);
    assert_eq!(next.title, "Start your Rust skill");
    assert_eq!(next.to.as_deref(), Some("teach/rust"));
    assert_eq!(home.teach.len(), 1);
    assert_eq!(home.teach[0].count, 4);
    // What each piece of work added to the pile, on the timeline.
    let lines: Vec<_> = home
        .days
        .iter()
        .flat_map(|d| &d.items)
        .map(|i| (i.kind, i.title.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            (TimelineKind::Pile, "Started a pile for a new skill: Rust"),
            (TimelineKind::Pile, "Started a pile for a new skill: Rust")
        ]
    );

    // The page: every choice, the larger first, from both pieces of work.
    let v = teach::view(&app, "rust").await.unwrap();
    assert!(v.skill.new);
    assert_eq!(
        (v.title.as_str(), v.file.as_str()),
        ("Rust", "rust/SKILL.md")
    );
    // A kind of work's skill says only when it's used, whatever the agent said.
    assert_eq!(v.about, "Use when reading, writing or reviewing Rust.");
    assert_eq!(v.items.len(), 4);
    assert_eq!(v.works.len(), 2);
    assert_eq!((v.added, v.of), (0, 4));
    let first = v.items[0].clone();
    let c = first.choice.as_ref().unwrap();
    assert_eq!(c.ways.len(), 2);
    assert_eq!(first.section, SectionKind::HowYouLikeIt);
    assert_eq!(first.heading, c.heading.clone().unwrap());

    // What's written is kept as it's written, with where it goes.
    teach::keep_sheet(
        &app,
        "rust",
        &sheet(
            &first,
            "A loop by hand",
            SectionKind::WatchOutFor,
            "Crates or code by hand",
        ),
    )
    .await
    .unwrap();
    let again = teach::view(&app, "rust").await.unwrap();
    assert_eq!(again.items[0].sheet, "A loop by hand");
    assert_eq!(again.items[0].section, SectionKind::WatchOutFor);

    // Nothing on the sheet, or no heading, is said plainly.
    let empty = teach::add(
        &app,
        "rust",
        &sheet(&first, " ", SectionKind::WatchOutFor, "Crates"),
    )
    .await
    .unwrap_err();
    assert!(
        empty.message.contains("nothing on the sheet"),
        "{}",
        empty.message
    );
    let no_heading = teach::add(
        &app,
        "rust",
        &sheet(&first, "Words", SectionKind::WatchOutFor, " "),
    )
    .await
    .unwrap_err();
    assert!(
        no_heading.message.contains("heading"),
        "{}",
        no_heading.message
    );

    // Left hanging on "because": finished first.
    let hanging = teach::add(
        &app,
        "rust",
        &sheet(
            &first,
            "A loop by hand, because",
            SectionKind::WatchOutFor,
            "Crates or code by hand",
        ),
    )
    .await
    .unwrap_err();
    assert!(
        hanging.message.contains("ends on “because”"),
        "{}",
        hanging.message
    );

    // Added: the skill is made, with the sheet as it was written, questions
    // and all, in its section; the page turns.
    let words = "A loop by hand under a screenful, because a crate brings its own ideas.\n\n? Does Clippy catch it?\n\nYes, by default.";
    let v = teach::add(
        &app,
        "rust",
        &sheet(
            &first,
            words,
            SectionKind::WatchOutFor,
            "Crates or code by hand",
        ),
    )
    .await
    .unwrap();
    assert_eq!(v.items.len(), 3);
    assert_eq!((v.added, v.of), (1, 4));
    assert!(!v.skill.new);
    // The page says it was sent, and how its check stands: not checked yet.
    let sent = v.sent.clone().expect("the part sent");
    assert_eq!(sent.heading, "Crates or code by hand");
    assert_eq!(sent.check, kelve_core::views::PartCheck::NotChecked);
    assert!(sent.placed);
    // And it stays said as the page loads again.
    assert_eq!(
        teach::view(&app, "rust")
            .await
            .unwrap()
            .sent
            .map(|s| s.heading),
        Some("Crates or code by hand".to_string())
    );
    let file = skill_file(&app, "rust").unwrap();
    assert!(file.contains("## Watch out for"), "{file}");
    assert!(file.contains("### Crates or code by hand"), "{file}");
    assert!(
        file.contains("because a crate brings its own ideas.")
            && file.contains("Does Clippy catch it?")
            && !file.contains("? Does"),
        "{file}"
    );
    assert!(
        kelve_core::skills::check(&file).is_empty(),
        "{:?}",
        kelve_core::skills::check(&file)
    );
    // The sheet shows it among the skill's last parts.
    assert_eq!(
        v.parts.last().map(String::as_str),
        Some("Crates or code by hand")
    );
    // Taught in its own debrief, under the same key.
    let own = kelve_server::debriefs::view(&app, first.debrief)
        .await
        .unwrap();
    assert!(
        own.approach
            .iter()
            .any(|a| a.teaching.as_ref().is_some_and(|t| t.taught))
    );
    // The same heading again is said plainly.
    let twice = teach::add(
        &app,
        "rust",
        &sheet(
            &v.items[0],
            "Other words",
            SectionKind::WatchOutFor,
            "Crates or code by hand",
        ),
    )
    .await
    .unwrap_err();
    assert!(
        twice.message.contains("has a part called"),
        "{}",
        twice.message
    );

    // Put off: gone until tomorrow.
    let off = v.items[0].clone();
    let v = teach::later(
        &app,
        "rust",
        &ChoiceIn {
            debrief: off.debrief,
            key: off.key.clone(),
        },
    )
    .await
    .unwrap();
    assert_eq!(v.items.len(), 2);
    {
        let mut conn = app.db.acquire().await.unwrap();
        sqlx::query("update taught_choices set day = '2000-01-01' where how = 'later'")
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    assert_eq!(teach::view(&app, "rust").await.unwrap().items.len(), 3);

    // Taken back: the skill as it was, and the choice waits again.
    let edit = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::teach::added_since(&mut conn, 0).await.unwrap()[0]
            .edit
            .unwrap()
    };
    teach::undo(&app, edit).await.unwrap();
    assert_eq!(teach::view(&app, "rust").await.unwrap().items.len(), 4);
    assert!(skill_file(&app, "rust").is_none_or(|f| !f.contains("Crates or code by hand")));
}

#[tokio::test]
async fn a_choice_can_start_a_skill_the_person_hasnt_got() {
    let app = common::kelve(None).await;
    let tests = RETRY.replace(
        "- way: the way it's done here\n",
        "- skill: tests\n- about: Use when writing or changing tests: where they live and what they check.\n- way: the way it's done here\n",
    );
    written(&app, "/w/fetch", "Retry failed downloads", &tests, 1_000).await;
    let waiting = teach::waiting(&app).await.unwrap();
    let t = waiting
        .iter()
        .find(|w| w.skill.name == "tests")
        .expect("a Tests skill, suggested");
    assert!(t.skill.new);
    assert_eq!(t.skill.title, "Tests");
    let v = teach::view(&app, "tests").await.unwrap();
    assert_eq!(
        v.about,
        "Use when writing or changing tests: where they live and what they check."
    );
    let item = v.items[0].clone();
    teach::add(
        &app,
        "tests",
        &sheet(
            &item,
            "Beside the code, because they read as its examples.",
            SectionKind::HowYouLikeIt,
            "Where tests live",
        ),
    )
    .await
    .unwrap();
    let file = skill_file(&app, "tests").unwrap();
    assert!(
        file.contains("description: Use when writing or changing tests"),
        "{file}"
    );
    assert!(file.contains("### Where tests live"), "{file}");
}
