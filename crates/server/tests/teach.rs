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
    let app = common::kelve_checking().await;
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
                checked_with: None,
                model: None,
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
async fn a_part_that_names_nothing_is_asked_what_exactly_and_can_be_let_go() {
    let app = common::kelve(None).await;
    let retry = written(&app, &fetch(), "Retry failed downloads", RETRY, 1_000).await;
    let q = teach::handed_over(&app, retry)
        .await
        .unwrap()
        .question
        .unwrap();
    // In the Rust skill, a part that names nothing to use or do: kelve asks
    // what exactly, as the answer becomes a part, and the check waits.
    let part = teach::answer(
        &app,
        &answer(
            retry,
            &q.key,
            "Handle failures carefully, and keep the waiting simple and easy to follow.",
        ),
    )
    .await
    .unwrap();
    let ask = part.ask.expect("one question under it");
    assert_eq!(
        ask.question,
        "What exactly should your agent use, or do? A part that names it usually changes what your agent does."
    );
    assert!(part.held.is_none());
    // A nudge, never a gate: let go, the part stands as written, and its
    // check is asked for.
    let after = kelve_server::under_part::dismiss(&app, ask.id)
        .await
        .unwrap();
    assert!(after.ask.is_none());
    assert_eq!(
        after.body,
        "Handle failures carefully, and keep the waiting simple and easy to follow."
    );
    assert!(after.held.is_some());
}

#[tokio::test]
async fn an_answer_under_a_part_is_held_to_the_skills_length() {
    let app = common::kelve(None).await;
    let retry = written(&app, &fetch(), "Retry failed downloads", RETRY, 1_000).await;
    let q = teach::handed_over(&app, retry)
        .await
        .unwrap()
        .question
        .unwrap();
    let part = teach::answer(&app, &answer(retry, &q.key, "Use walkdir."))
        .await
        .unwrap();
    let ask = part.ask.expect("one question under it");
    let before = skill_file(&app, "rust").unwrap();
    // A list, so the answer's lines are kept as lines: past 150 in all.
    let long: String = (1..=160).map(|n| format!("- step {n}\n")).collect();
    let refused = kelve_server::under_part::answer(
        &app,
        &kelve_server::under_part::AnswerIn {
            id: ask.id,
            answer: long,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(
        refused.message,
        "That would take the rust skill past 150 lines, so kelve left it as it is. Shorten your answer, or take out a part that makes no difference, then answer again."
    );
    assert_eq!(skill_file(&app, "rust").unwrap(), before);
    // The question waits, and a short answer goes in.
    let after = kelve_server::under_part::answer(
        &app,
        &kelve_server::under_part::AnswerIn {
            id: ask.id,
            answer: "When a walk goes more than one level down.".into(),
        },
    )
    .await
    .unwrap();
    assert!(after.body.ends_with("more than one level down."));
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

/// Work in two languages, as Nathan's first run had it: the agent put the
/// TypeScript choice first, though the Rust one is about more lines.
const TWO: &str = "---
kelve: debrief/1
title: Motion that never hides, and only real dangling endings asked
---

## What it did

Pages [show their content](web/home.css:1-2) even when their motion doesn't run, and only a part that [really ends mid-sentence](src/learn.rs:1-20) is asked what comes after it.

## How it went about it

### Make entry motion move content, never hide it
- lines: web/home.css 1-2
- skill: typescript
- ask: Should an entry animation ever start with the content hidden?
- draft: No. Content is visible by default, and the motion only moves it in.
- heading: Motion never hides content
- section: Watch out for

Home's top line [started at opacity 0](web/home.css:1-2).

### Flag only words that can't end a sentence
- lines: src/learn.rs 1-20
- skill: rust
- ask: When a check looks for something wrong in text, how do you keep it from flagging what's fine?
- draft: Keep the list to what's clearly wrong, and test it on sentences that should pass.
- heading: Test text checks on what should pass
- section: How you like it

The list of [words a part can't end on](src/learn.rs:1-20) had 22 words.
";

/// The same, with the first choice in a kind with no verified benchmark.
const CSS_FIRST: &str = "---
kelve: debrief/1
title: Motion that never hides, and only real dangling endings asked
---

## What it did

Pages [show their content](web/home.css:1-2), and only a part that [really ends mid-sentence](src/learn.rs:1-20) is asked.

## How it went about it

### Make entry motion move content, never hide it
- lines: web/home.css 1-2
- skill: css
- about: Use when writing CSS.
- ask: Should an entry animation ever start with the content hidden?
- draft: No. Content is visible by default, and the motion only moves it in.
- heading: Motion never hides content
- section: Watch out for

Home's top line [started at opacity 0](web/home.css:1-2).

### Flag only words that can't end a sentence
- lines: src/learn.rs 1-20
- skill: rust
- ask: When a check looks for something wrong in text, how do you keep it from flagging what's fine?
- draft: Keep the list to what's clearly wrong, and test it on sentences that should pass.
- heading: Test text checks on what should pass
- section: How you like it

The list of [words a part can't end on](src/learn.rs:1-20) had 22 words.
";

/// The project the two-language work is in.
fn kelve_project() -> String {
    let root = std::env::temp_dir()
        .join(format!("kelve-teach-{}", std::process::id()))
        .join("kelve");
    std::fs::create_dir_all(root.join("web")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("web/home.css"),
        ".hm-next { animation: hm-pop; }
",
    )
    .unwrap();
    std::fs::write(
        root.join("src/learn.rs"),
        "const ENDS: &[&str] = &[];
"
        .repeat(20),
    )
    .unwrap();
    root.to_string_lossy().into_owned()
}

/// A first run on a debrief, as kelve began it: the first skill the work's
/// kind.
async fn first_run(app: &Shared, debrief: i64, work: &str) {
    app.update_settings(|s| {
        s.first_skill = Some(work.to_string());
        s.first_run = Some(kelve_server::first_run::Kept {
            debrief: Some(debrief),
            skill: Some(work.to_string()),
            title: "Motion that never hides".into(),
            project: "kelve".into(),
            at: kelve_store::now(),
            commits: 1,
            ..Default::default()
        });
        Ok(())
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn the_hand_over_asks_the_agents_first_question_though_another_ranks_higher() {
    let app = common::kelve(None).await;
    let id = written(&app, &kelve_project(), "Motion", TWO, 1_000).await;
    // Ranked, the Rust question comes first: it's about more lines.
    let ranked = teach::next(
        &app,
        &NextIn {
            skill: None,
            not: vec![],
        },
    )
    .await
    .unwrap()
    .question
    .unwrap();
    assert_eq!(ranked.skill.name, "rust");
    // At the hand-over, the agent's own first is asked.
    let q = teach::handed_over(&app, id)
        .await
        .unwrap()
        .question
        .unwrap();
    assert_eq!(
        q.question,
        "Should an entry animation ever start with the content hidden?"
    );
    assert_eq!(q.skill.name, "typescript");
    // No first run: nothing is said of a first skill.
    assert!(!q.first_skill);
    // Let go, the work's own next is asked.
    teach::skip(&app, &named(id, &q.key)).await.unwrap();
    teach::skip(&app, &named(id, &q.key)).await.unwrap();
    let left = teach::handed_over(&app, id)
        .await
        .unwrap()
        .question
        .unwrap();
    assert_eq!(left.skill.name, "rust");
}

#[tokio::test]
async fn on_the_first_run_the_question_and_the_first_skill_agree() {
    let app = common::kelve(None).await;
    // The work's language was Rust, but the agent's first question is in
    // TypeScript: that's the question, and the first skill.
    let id = written(&app, &kelve_project(), "Motion", TWO, 1_000).await;
    first_run(&app, id, "rust").await;
    let q = teach::handed_over(&app, id)
        .await
        .unwrap()
        .question
        .unwrap();
    assert_eq!(q.skill.name, "typescript");
    assert!(q.first_skill, "the page says where it goes");
    assert_eq!(app.settings().first_skill.as_deref(), Some("typescript"));
    // The line on home and on the page say the same skill.
    let first = kelve_server::first_run::view(&app).await.unwrap().unwrap();
    assert_eq!(first.skill.as_deref(), Some("TypeScript"));
    let home = kelve_server::home::view(&app).await.unwrap();
    let next = home.next.unwrap();
    assert!(
        next.sub.ends_with("It goes into TypeScript."),
        "{}",
        next.sub
    );

    // Let go once: home stops offering the first question. One more is the
    // Rust question, and it says it goes into Rust, as answering it makes
    // Rust the first skill.
    teach::skip(&app, &named(id, &q.key)).await.unwrap();
    assert!(
        kelve_server::first_run::view(&app)
            .await
            .unwrap()
            .unwrap()
            .answered
    );
    let home = kelve_server::home::view(&app).await.unwrap();
    assert!(home.first_run.is_none());
    assert!(
        home.next
            .is_none_or(|n| n.kind != kelve_core::views::HomeAskKind::FirstRun)
    );
    let more = teach::next(
        &app,
        &NextIn {
            skill: None,
            not: vec![named(id, &q.key)],
        },
    )
    .await
    .unwrap()
    .question
    .unwrap();
    assert_eq!(more.skill.name, "rust");
    assert!(more.first_skill);
    let words = "Keep the list to what's clearly wrong, and test it with `assert!` on sentences that should pass.";
    teach::answer(&app, &answer(id, &more.key, words))
        .await
        .unwrap();
    // After the first answer: the first skill is the one it went into, and
    // the first run is over, so its question isn't asked again on its own.
    assert_eq!(app.settings().first_skill.as_deref(), Some("rust"));
    let first = kelve_server::first_run::view(&app).await.unwrap().unwrap();
    assert!(first.answered);
    assert_eq!(first.skill.as_deref(), Some("Rust"));
    let again = teach::handed_over(&app, id)
        .await
        .unwrap()
        .question
        .unwrap();
    assert_eq!(again.skill.name, "typescript");
    assert!(!again.first_skill, "the first skill is settled");
}

#[tokio::test]
async fn on_the_first_run_a_first_question_with_no_verified_benchmark_gives_way_to_one_with() {
    let app = common::kelve(None).await;
    let id = written(&app, &kelve_project(), "Motion", CSS_FIRST, 1_000).await;
    first_run(&app, id, "typescript").await;
    let q = teach::handed_over(&app, id)
        .await
        .unwrap()
        .question
        .unwrap();
    assert_eq!(q.skill.name, "rust");
    assert!(q.first_skill);
    assert_eq!(app.settings().first_skill.as_deref(), Some("rust"));
    // Once the first run is over, the hand-over asks the agent's first.
    teach::answer(
        &app,
        &answer(
            id,
            &q.key,
            "Test a text check with `assert!` on sentences that should pass.",
        ),
    )
    .await
    .unwrap();
    let after = teach::handed_over(&app, id)
        .await
        .unwrap()
        .question
        .unwrap();
    assert_eq!(after.skill.name, "css");
    assert!(!after.first_skill);
    // Counted, numbers only: a question asked, answered in the person's own
    // words, and the part it made.
    teach::seen(&app, &named(id, &after.key)).await.unwrap();
    teach::skip(&app, &named(id, &after.key)).await.unwrap();
    let week = kelve_server::counts::monday(app.config.today());
    let counts = kelve_server::counts::report(&app, week)
        .await
        .unwrap()
        .counts;
    assert_eq!(counts.get("answers.own"), Some(&1), "{counts:?}");
    assert_eq!(counts.get("parts.made"), Some(&1), "{counts:?}");
    assert_eq!(counts.get("questions.asked"), Some(&1), "{counts:?}");
    assert_eq!(counts.get("questions.letgo"), Some(&1), "{counts:?}");
    assert!(
        counts
            .keys()
            .all(|k| kelve_server::counts::KINDS.contains(&k.as_str()))
    );
}

#[tokio::test]
async fn with_no_question_in_a_verified_kind_the_first_skill_stays_the_works() {
    let app = common::kelve(None).await;
    let only_css = CSS_FIRST
        .split("\n### Flag only")
        .next()
        .unwrap()
        .to_string();
    let id = written(&app, &kelve_project(), "Motion", &only_css, 1_000).await;
    first_run(&app, id, "typescript").await;
    let q = teach::handed_over(&app, id)
        .await
        .unwrap()
        .question
        .unwrap();
    assert_eq!(q.skill.name, "css");
    // Nothing on the page says it goes into a first skill it doesn't.
    assert!(!q.first_skill);
    assert_eq!(app.settings().first_skill.as_deref(), Some("typescript"));
}

#[tokio::test]
async fn a_first_skill_with_no_parts_follows_the_first_answer_at_start_up() {
    let app = common::kelve(None).await;
    let id = written(&app, &kelve_project(), "Motion", TWO, 1_000).await;
    // As a store from before: the first skill TypeScript, and the first
    // answer in Rust.
    let rust = teach::next(
        &app,
        &NextIn {
            skill: None,
            not: vec![],
        },
    )
    .await
    .unwrap()
    .question
    .unwrap();
    teach::answer(
        &app,
        &answer(
            id,
            &rust.key,
            "Test a text check with `assert!` on sentences that should pass.",
        ),
    )
    .await
    .unwrap();
    first_run(&app, id, "typescript").await;
    assert!(
        !kelve_server::first_run::view(&app)
            .await
            .unwrap()
            .unwrap()
            .answered
    );
    kelve_server::first_run::repair(&app).await.unwrap();
    assert_eq!(app.settings().first_skill.as_deref(), Some("rust"));
    assert!(
        kelve_server::first_run::view(&app)
            .await
            .unwrap()
            .unwrap()
            .answered
    );
    // Once it has parts, it stays.
    first_run(&app, id, "rust").await;
    kelve_server::first_run::repair(&app).await.unwrap();
    assert_eq!(app.settings().first_skill.as_deref(), Some("rust"));
}

#[tokio::test]
async fn a_first_answer_in_a_kind_with_no_verified_benchmark_leaves_the_first_skill() {
    let app = common::kelve(None).await;
    let id = written(&app, &kelve_project(), "Motion", CSS_FIRST, 1_000).await;
    let css = teach::next(
        &app,
        &NextIn {
            skill: Some("css".into()),
            not: vec![],
        },
    )
    .await
    .unwrap()
    .question
    .unwrap();
    teach::answer(
        &app,
        &answer(
            id,
            &css.key,
            "Content is visible by default, and the motion only moves it in.",
        ),
    )
    .await
    .unwrap();
    first_run(&app, id, "typescript").await;
    kelve_server::first_run::repair(&app).await.unwrap();
    assert_eq!(app.settings().first_skill.as_deref(), Some("typescript"));
}
