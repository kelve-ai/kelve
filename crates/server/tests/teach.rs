//! The one-question loop, as the person uses it (boards LoopHandOver,
//! LoopGoDeeper, PartHintsAsk): the hand-over asks the one question that
//! matters most, what the person corrected first; an answer becomes a part
//! of the right skill under the agent's heading, as written, making the
//! skill when it's the first, and its check is asked for by itself; one more
//! comes from any pile, never counted; a question let go twice, or that a
//! part already covers, drops out; what's added can be taken back; kelve
//! asks one question under a part its checks find wanting, and the answer is
//! the part's next paragraph; and what came of checks is told once, at the
//! next hand-over.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::extract::State;
use kelve_core::views::{HomeAskKind, QuestionFrom};
use kelve_server::api::debriefs as api;
use kelve_server::auth::Me;
use kelve_server::state::Shared;
use kelve_server::teach::{self, AnswerIn, Named, NextIn};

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

### Walk folders with walkdir
- from: what you said
- lines: src/retry.rs 3
- ask: How should I walk a folder?
- draft: With `walkdir` and a `max_depth`, never a function that calls itself over `read_dir`.
- heading: Walk folders with walkdir
- section: Watch out for

I listed the folder with [a function that calls itself](src/retry.rs:3). You stopped me and said to use `walkdir`.
";

const PROGRESS: &str = "---
kelve: debrief/1
title: Show progress while downloading
---

## What it did

fetch now [draws a bar](src/progress.rs:1-5) as it downloads.

## How it went about it

### Show the bar only when someone is watching
- lines: src/progress.rs 1-5
- ask: When should a command show progress?
- draft: Only when a person is watching: never into a file, and never with quiet.
- heading: Progress only for people
- section: How you like it

With `--quiet`, or [into a file](src/progress.rs:1-5), there's no bar.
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
fn fetch() -> String {
    let root = std::env::temp_dir()
        .join(format!("kelve-teach-{}", std::process::id()))
        .join("fetch");
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("src/retry.rs"),
        "fn retry() {\n    for _ in 0..3 {\n        walk(dir);\n    }\n}\n",
    )
    .unwrap();
    std::fs::write(root.join("src/progress.rs"), "fn bar() {\n    draw();\n}\n").unwrap();
    root.to_string_lossy().into_owned()
}

fn skill_file(app: &Shared, name: &str) -> Option<String> {
    std::fs::read_to_string(app.config.skills_dir.join(name).join("SKILL.md")).ok()
}

fn named(debrief: i64, key: &str) -> Named {
    Named {
        debrief,
        key: key.to_string(),
    }
}

fn answer(debrief: i64, key: &str, words: &str) -> AnswerIn {
    AnswerIn {
        debrief,
        key: key.to_string(),
        answer: words.to_string(),
    }
}

#[tokio::test]
async fn the_hand_over_asks_one_question_and_its_answer_becomes_a_part() {
    let app = common::kelve(None).await;
    let retry = written(&app, &fetch(), "Retry failed downloads", RETRY, 60_000).await;
    let progress = written(
        &app,
        &fetch(),
        "Show progress while downloading",
        PROGRESS,
        1_000,
    )
    .await;

    // The hand-over's question is about what the person corrected, though
    // the agent wrote it second, drafted from their words.
    let page = teach::handed_over(&app, retry).await.unwrap();
    assert_eq!(page.work.as_deref(), Some("Retry failed downloads"));
    assert!(!page.writing);
    let q = page.question.expect("one question");
    assert_eq!(q.question, "How should I walk a folder?");
    assert_eq!(q.from, QuestionFrom::Corrected);
    assert_eq!(q.heading, "Walk folders with walkdir");
    assert!(q.draft.starts_with("With `walkdir`"), "{}", q.draft);
    assert!(q.context.contains("You stopped me"), "{}", q.context);
    assert_eq!((q.skill.name.as_str(), q.skill.new), ("rust", true));
    assert_eq!(q.project, "fetch");

    // Home offers going deeper, never counting.
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    let next = home.next.clone().unwrap();
    assert_eq!(next.kind, HomeAskKind::Teach);
    assert_eq!(next.title, "Teach Rust");
    assert_eq!(next.to.as_deref(), Some("teach/rust"));
    assert!(
        !next.sub.chars().any(|c| c.is_ascii_digit()),
        "{}",
        next.sub
    );

    // Nothing written is said plainly.
    let empty = teach::answer(&app, &answer(retry, &q.key, "  "))
        .await
        .unwrap_err();
    assert!(empty.message.contains("Tab"), "{}", empty.message);

    // Answered: the skill is made, the agent's heading over the answer as
    // written, and its check is asked for by itself: here there's no past
    // work to check it on, and it says so.
    let words = "Use `walkdir` with a `max_depth`. A function that calls itself over `read_dir` is for nested data only.";
    let part = teach::answer(&app, &answer(retry, &q.key, words))
        .await
        .unwrap();
    assert_eq!(part.heading, "Walk folders with walkdir");
    assert_eq!(part.body, words);
    assert_eq!(part.file, "rust/SKILL.md");
    assert!(part.ask.is_none());
    assert!(
        part.held
            .as_deref()
            .is_some_and(|h| h.contains("past work")),
        "{:?}",
        part.held
    );
    let file = skill_file(&app, "rust").unwrap();
    assert!(file.contains("## Watch out for"), "{file}");
    assert!(
        file.contains(&format!("### Walk folders with walkdir\n{words}")),
        "{file}"
    );
    assert!(kelve_core::skills::check(&file).is_empty(), "{file}");

    // Its check found too little past work to go on: the question page says
    // so in the skills page's words, never "0 of 0".
    {
        let mut conn = app.db.acquire().await.unwrap();
        let skill = kelve_store::skills::by_name(&mut conn, "", "rust")
            .await
            .unwrap()
            .unwrap();
        let row = kelve_store::skills::parts(&mut conn, skill.id, false)
            .await
            .unwrap()
            .remove(0);
        kelve_store::checking::decided(
            &mut conn,
            &kelve_store::checking::Decided {
                id: 0,
                part: row.id,
                batch: 1,
                body_hash: row.body_hash.clone(),
                verdict: "not_enough".into(),
                line: "None of your past work so far touches what the part is about.".into(),
                used: None,
                partial: None,
                tasks: 0,
                at: 0,
            },
        )
        .await
        .unwrap();
    }
    let again = teach::answered(&app, "", "rust", "Walk folders with walkdir")
        .await
        .unwrap();
    let verdict = again.verdict.expect("its verdict");
    assert_eq!(verdict.words, "Not enough yet");
    assert!(again.progress.is_none());
    // Home: the part added once, headed as it's written; no check on the
    // timeline, as nothing was redone; and the work opens its question.
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    let lines: Vec<_> = home.days.iter().flat_map(|d| &d.items).collect();
    assert_eq!(
        lines
            .iter()
            .filter(|i| i.title == "Added to Rust: Walk folders with walkdir")
            .count(),
        1,
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|i| i.title.starts_with("Checked")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|i| i.to.as_deref() == Some(format!("q/{retry}").as_str())),
        "{lines:?}"
    );
    // The same again is said plainly.
    let twice = teach::answer(&app, &answer(retry, &q.key, "Again"))
        .await
        .unwrap_err();
    assert!(twice.message.contains("isn’t waiting"), "{}", twice.message);

    // One more: the next most worth teaching, from any pile, not a
    // follow-on: the larger choice, newer, first.
    let more = teach::next(
        &app,
        &NextIn {
            skill: None,
            not: vec![named(retry, &q.key)],
        },
    )
    .await
    .unwrap()
    .question
    .expect("one more");
    assert_eq!(more.question, "When should a command show progress?");
    assert_eq!(more.debrief, progress);
    // At the hand-over again, the work's own question is the one left.
    let left = teach::handed_over(&app, retry)
        .await
        .unwrap()
        .question
        .unwrap();
    assert_eq!(
        left.question,
        "When should a retry be a loop by hand, and when a crate?"
    );

    // Let go twice, it drops out.
    teach::skip(&app, &named(progress, &more.key))
        .await
        .unwrap();
    assert!(
        teach::next(
            &app,
            &NextIn {
                skill: None,
                not: vec![]
            }
        )
        .await
        .unwrap()
        .question
        .is_some_and(|x| x.key == more.key || x.debrief == retry)
    );
    teach::skip(&app, &named(progress, &more.key))
        .await
        .unwrap();
    let after = teach::waiting(&app).await.unwrap();
    assert_eq!(after.len(), 1);
    assert_eq!(
        after[0].first,
        "When should a retry be a loop by hand, and when a crate?"
    );

    // Taken back: the skill as it was, and the question waits again.
    let edit = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::teach::added_since(&mut conn, 0).await.unwrap()[0]
            .edit
            .unwrap()
    };
    teach::undo(&app, edit).await.unwrap();
    assert_eq!(
        teach::handed_over(&app, retry)
            .await
            .unwrap()
            .question
            .unwrap()
            .key,
        q.key
    );
    assert!(skill_file(&app, "rust").is_none_or(|f| !f.contains("Walk folders with walkdir")));
}

#[tokio::test]
async fn a_question_a_part_already_covers_drops_out() {
    let app = common::kelve(None).await;
    kelve_server::skills_home::write(
        &app.config.skills_dir,
        "rust",
        "---\nname: rust\ndescription: Use when writing Rust.\n---\n\n# Rust\n\n## Watch out for\n\n### Walk folders with walkdir\nNever by hand.\n",
    )
    .unwrap();
    let retry = written(&app, &fetch(), "Retry failed downloads", RETRY, 1_000).await;
    let q = teach::handed_over(&app, retry)
        .await
        .unwrap()
        .question
        .unwrap();
    assert_eq!(
        q.question,
        "When should a retry be a loop by hand, and when a crate?"
    );
    assert!(!q.skill.new);
}

#[tokio::test]
async fn while_the_agent_writes_the_page_says_so_and_after_nothing_worth_asking_it_asks_nothing() {
    let app = common::kelve(None).await;
    let id = {
        let mut conn = app.db.acquire().await.unwrap();
        sqlx::query_scalar::<_, i64>(
            "insert into debriefs (root, title, state, made_at, updated_at) values (?, 'A rename', 'writing', 0, 0) returning id",
        )
        .bind(fetch())
        .fetch_one(&mut *conn)
        .await
        .unwrap()
    };
    let page = teach::handed_over(&app, id).await.unwrap();
    assert!(page.writing && page.question.is_none());
    let quiet = "---\nkelve: debrief/1\ntitle: A rename\n---\n\n## What it did\n\nThe list's rows [are called items now](src/a.rs:1-2), everywhere they're used.\n";
    let mut conn = app.db.acquire().await.unwrap();
    kelve_store::debriefs::written(&mut conn, id, "A rename", "small", quiet)
        .await
        .unwrap();
    drop(conn);
    let page = teach::handed_over(&app, id).await.unwrap();
    assert!(!page.writing && page.question.is_none());
}

#[tokio::test]
async fn kelve_asks_one_question_under_a_part_its_checks_find_wanting() {
    let app = common::kelve(None).await;
    let retry = written(&app, &fetch(), "Retry failed downloads", RETRY, 1_000).await;
    let q = teach::handed_over(&app, retry)
        .await
        .unwrap()
        .question
        .unwrap();
    // Too short to act on: kelve asks when it applies, and the agent is
    // asked to draft it; the check waits for it.
    let part = teach::answer(&app, &answer(retry, &q.key, "Use walkdir."))
        .await
        .unwrap();
    let ask = part.ask.expect("one question under it");
    assert_eq!(
        ask.question,
        "When does it apply? A part that says when, and why, usually changes what your agent does."
    );
    assert!(ask.draft.is_none());
    assert!(part.held.is_none());
    common::jobs(&app).await;
    let job = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::asks::by_key(&mut conn, &format!("question:{}", ask.id))
            .await
            .unwrap()
            .expect("a job to draft it")
    };
    assert_eq!(job.kind, "question");
    // A `?` line under it asks the agent, about the part as it is now.
    let looked = kelve_server::agent_loop::research::ask_for(
        &app,
        &serde_json::from_value(serde_json::json!({
            "part": ask.id, "question": "? Does walkdir follow links?", "written": "? Does walkdir follow links?",
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(looked.question, "Does walkdir follow links?");
    common::jobs(&app).await;
    let research = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::asks::by_key(&mut conn, &format!("research:{}", looked.id))
            .await
            .unwrap()
            .expect("a job to look into it")
    };
    let material: serde_json::Value = serde_json::from_str(&research.material).unwrap();
    let about = material["decision"].as_str().unwrap();
    assert!(
        about.contains("Use walkdir.") && about.contains("When does it apply?"),
        "{about}"
    );
    assert!(
        material["written"].is_null(),
        "only the `?` line was written"
    );
    // The answer is the part's next paragraph, without its `?` lines;
    // nothing rewrites the part, and it's never asked again.
    let after = kelve_server::under_part::answer(
        &app,
        &kelve_server::under_part::AnswerIn {
            id: ask.id,
            answer: "? Does walkdir follow links?\n```rust\nfor e in WalkDir::new(&root).max_depth(3) {}\n```".into(),
        },
    )
    .await
    .unwrap();
    assert!(after.ask.is_none());
    assert!(
        after.body.starts_with("Use walkdir.\n\n```rust"),
        "{}",
        after.body
    );
    assert!(
        after.body.ends_with("max_depth(3) {}\n```"),
        "{}",
        after.body
    );
    // The check is asked for once it's settled: no past work here.
    assert!(after.held.is_some());
    let gone = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::asks::by_key(&mut conn, &job.key)
            .await
            .unwrap()
            .unwrap()
    };
    assert_eq!(gone.state, "dropped");
}

#[tokio::test]
async fn what_came_of_checks_is_told_once_at_the_next_hand_over() {
    let app = common::kelve(None).await;
    kelve_server::skills_home::write(
        &app.config.skills_dir,
        "rust",
        "---\nname: rust\ndescription: Use when writing Rust.\n---\n\n# Rust\n\n## Watch out for\n\n### Walk folders with walkdir\nNever by hand.\n",
    )
    .unwrap();
    kelve_server::skills_sync::sync(&app).await.unwrap();
    assert_eq!(kelve_server::results::tell(&app).await.unwrap(), None);
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    {
        let mut conn = app.db.acquire().await.unwrap();
        sqlx::query("update parts set state = 'works', note = 'With it, your agent walked folders with walkdir on 3 past tasks', checked_at = ?")
            .bind(kelve_store::now())
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    assert_eq!(
        kelve_server::results::tell(&app).await.unwrap().as_deref(),
        Some(
            "Your “Walk folders with walkdir” part: changes what your agent does. With it, your agent walked folders with walkdir on 3 past tasks."
        )
    );
    assert_eq!(kelve_server::results::tell(&app).await.unwrap(), None);
}
