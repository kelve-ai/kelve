//! A first debrief of work the agent did before kelve: found from git's own
//! files in the folder it opened kelve from, offered through the agent the
//! first time the person opens kelve, suggested on home, and asked for from
//! there.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::Path;

use chrono::Utc;
use kelve_core::views::HomeAskKind;
use kelve_engine::git::Which;
use kelve_server::earlier;

fn git(dir: &Path, args: &[&str]) {
    let ran = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "maintenance.auto=false",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

/// A file of `n` lines: enough, past 20, to have choices in it.
fn lines(n: usize, word: &str) -> String {
    (0..n).map(|i| format!("{word} {i}\n")).collect()
}

/// A repository called fetch, on main, with a first commit.
fn fetch() -> std::path::PathBuf {
    let dir = common::folder(&[("fetch/README.md", "# Fetch\n")]).join("fetch");
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    dir
}

fn now() -> i64 {
    Utc::now().timestamp_millis()
}

#[test]
fn the_latest_work_big_enough_is_found_and_a_typo_isnt() {
    let dir = fetch();
    std::fs::write(dir.join("README.md"), "# Fetch, a downloader\n").unwrap();
    git(&dir, &["commit", "-qam", "Fix a typo"]);
    std::fs::write(dir.join("retry.rs"), lines(30, "retry")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Retry failed downloads"]);

    let found = earlier::in_folder(&dir, now());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].title, "Retry failed downloads");
    assert_eq!(found[0].project, "fetch");
    assert!(matches!(found[0].which, Which::Commit(_)));
    assert_eq!(found[0].sub(), "A commit, 1 file");

    // What isn't committed comes first, as the latest.
    std::fs::write(dir.join("progress.rs"), lines(25, "progress")).unwrap();
    git(&dir, &["add", "progress.rs"]);
    let found = earlier::in_folder(&dir, now());
    assert_eq!(found[0].which, Which::Uncommitted);
    assert_eq!(found[0].sub(), "Not committed yet, 1 file");
    assert_eq!(found.len(), 2);
}

#[test]
fn work_on_a_branch_is_the_branch_against_its_base() {
    let dir = fetch();
    git(&dir, &["checkout", "-q", "-b", "retry"]);
    std::fs::write(dir.join("retry.rs"), lines(15, "retry")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Retry, first go"]);
    std::fs::write(dir.join("wait.rs"), lines(15, "wait")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Retry with a growing wait"]);

    let found = earlier::in_folder(&dir, now());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].which, Which::Against("main".into()));
    assert_eq!(found[0].title, "Retry with a growing wait");
    assert_eq!(found[0].sub(), "The retry branch, 2 files");
}

#[test]
fn nothing_is_found_outside_a_repository_or_in_one_with_nothing_big() {
    let plain = common::folder(&[("notes.md", &lines(40, "note"))]);
    assert!(earlier::in_folder(&plain, now()).is_empty());
    assert!(earlier::in_folder(&fetch(), now()).is_empty());
}

#[tokio::test]
async fn the_agent_offers_it_once_and_home_suggests_it_until_then_lists_the_rest() {
    let dir = fetch();
    std::fs::write(dir.join("retry.rs"), lines(30, "retry")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Retry failed downloads"]);
    std::fs::write(dir.join("quiet.rs"), lines(25, "quiet")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Add a --quiet flag"]);
    let app = common::kelve(None).await;

    // Before the person opens kelve from where the agent works, home knows
    // no folder: the example, as before.
    let home = kelve_server::home::view(&app).await.unwrap();
    assert_eq!(home.next.as_ref().unwrap().id, "example");
    assert!(home.earlier.is_empty());

    // "Open kelve", from a folder in the project: the agent's told what to
    // offer, and how to show it if they say yes.
    let text = earlier::offer(&app, &dir.join(".").display().to_string())
        .await
        .unwrap();
    assert!(text.contains("“Add a --quiet flag”"), "{text}");
    assert!(text.contains("debrief: true"), "{text}");
    assert!(text.contains("what: change"), "{text}");
    assert!(text.contains(&format!("path: {}", dir.display())), "{text}");
    assert!(text.contains("commit: "), "{text}");
    // Only once.
    assert_eq!(
        earlier::offer(&app, &dir.display().to_string())
            .await
            .unwrap(),
        ""
    );

    // Home says what was asked, while it waits, and lists the rest.
    let home = kelve_server::home::view(&app).await.unwrap();
    let next = home.next.clone().unwrap();
    assert_eq!(next.kind, HomeAskKind::Earlier);
    assert_eq!(next.title, "Say yes where you talk to me");
    assert!(
        next.sub
            .contains("“Add a --quiet flag”, the latest work in fetch"),
        "{}",
        next.sub
    );
    assert_eq!(home.earlier.len(), 2);
    assert_eq!(home.earlier[1].title, "Retry failed downloads");

    // Put off, home suggests the latest itself, then the example.
    kelve_server::home::put_off(&app, &next.id).await.unwrap();
    let home = kelve_server::home::view(&app).await.unwrap();
    let next = home.next.clone().unwrap();
    assert_eq!(next.title, "Debrief the latest work in fetch");
    assert!(
        next.sub.starts_with("“Add a --quiet flag”, today."),
        "{}",
        next.sub
    );
    kelve_server::home::put_off(&app, &next.id).await.unwrap();
    let home = kelve_server::home::view(&app).await.unwrap();
    assert_eq!(home.next.unwrap().id, "example");

    // Picked from home: a debrief asked for, which the agent writes as its
    // next job, and no more earlier work offered.
    let id = earlier::ask(&app, &home.earlier[1].key).await.unwrap();
    assert!(id > 0);
    let home = kelve_server::home::view(&app).await.unwrap();
    assert!(home.earlier.is_empty());
    assert_eq!(home.next.unwrap().kind, HomeAskKind::Jobs);
    let job = kelve_server::agent::next(&app, &common::caller())
        .await
        .unwrap()
        .expect("the debrief's job");
    assert!(
        job.about.contains("Retry failed downloads"),
        "{}",
        job.about
    );
    assert!(job.instructions.contains("you wrote this afterwards"));

    // While the agent writes it, the example fills the wait.
    let moment: kelve_server::moment::MomentIn = serde_json::from_value(serde_json::json!({
        "what": "prompt", "session": "s1", "cwd": dir.display().to_string(), "agent": "claude"
    }))
    .unwrap();
    let _ = kelve_server::moment::moment(
        axum::extract::State(app.clone()),
        kelve_server::auth::Agent,
        axum::Json(moment),
    )
    .await
    .unwrap();
    let home = kelve_server::home::view(&app).await.unwrap();
    let next = home.next.unwrap();
    assert_eq!(next.id, "example");
    assert_eq!(next.title, "While I write, try the example");
}

#[tokio::test]
async fn work_in_a_folder_kelve_doesnt_know_isnt_asked_for() {
    let dir = fetch();
    std::fs::write(dir.join("retry.rs"), lines(30, "retry")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Retry failed downloads"]);
    let app = common::kelve(None).await;
    let key = earlier::in_folder(&dir, now())[0].key();
    let e = earlier::ask(&app, &key).await.unwrap_err();
    assert!(
        e.message.contains("doesn't know that folder"),
        "{}",
        e.message
    );
}

#[tokio::test]
async fn with_nothing_found_the_agent_says_what_it_said_before_and_home_says_why() {
    let dir = fetch();
    let app = common::kelve(None).await;
    assert_eq!(
        earlier::offer(&app, &dir.display().to_string())
            .await
            .unwrap(),
        ""
    );
    let home = kelve_server::home::view(&app).await.unwrap();
    let next = home.next.unwrap();
    assert_eq!(next.id, "example");
    assert!(
        next.sub.starts_with("There’s no recent work of mine"),
        "{}",
        next.sub
    );
}
