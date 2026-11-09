//! A first debrief of work the agent did before kelve: found from git's own
//! files in the folder it opened kelve from, and in those Claude Code's own
//! list of projects names, as the latest commits, a few minutes' reading,
//! never a whole branch; the first question started by kelve itself, on the
//! latest in a language it can score (`first_run`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::Path;

use chrono::Utc;
use kelve_engine::git::Which;
use kelve_server::earlier;

fn git(dir: &Path, args: &[&str]) {
    git_at(dir, args, None);
}

/// Git, with its commits made at a time (seconds since 1970).
fn git_at(dir: &Path, args: &[&str], at: Option<i64>) {
    let mut command = std::process::Command::new("git");
    if let Some(at) = at {
        let date = format!("@{at} +0000");
        command
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date);
    }
    let ran = command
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

    // The latest commits, as one piece: the typo with it, as it's small.
    let found = earlier::in_folder(&dir, now());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].title, "Retry failed downloads");
    assert_eq!(found[0].project, "fetch");
    assert!(matches!(found[0].which, Which::Against(_)));
    assert_eq!(found[0].sub(), "The latest 2 commits, 2 files");

    // What isn't committed comes first, as the latest.
    std::fs::write(dir.join("progress.rs"), lines(25, "progress")).unwrap();
    git(&dir, &["add", "progress.rs"]);
    let found = earlier::in_folder(&dir, now());
    assert_eq!(found[0].which, Which::Uncommitted);
    assert_eq!(found[0].sub(), "Not committed yet, 1 file");
    assert_eq!(found.len(), 2);
}

#[test]
fn work_on_a_branch_is_its_latest_commits_never_the_whole_branch() {
    let dir = fetch();
    git(&dir, &["checkout", "-q", "-b", "retry"]);
    std::fs::write(dir.join("big.rs"), lines(500, "big")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "A big start"]);
    std::fs::write(dir.join("retry.rs"), lines(15, "retry")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Retry, first go"]);
    std::fs::write(dir.join("wait.rs"), lines(15, "wait")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Retry with a growing wait"]);

    // The two latest: with the big one too, it's more than a bite.
    let found = earlier::in_folder(&dir, now());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_ne!(found[0].which, Which::Against("main".into()));
    assert_eq!(found[0].title, "Retry with a growing wait");
    assert_eq!(found[0].sub(), "The latest 2 commits, 2 files");

    // The latest commit alone, however big, when it's all there is to it.
    std::fs::write(dir.join("huge.rs"), lines(600, "huge")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "A huge one"]);
    let found = earlier::in_folder(&dir, now());
    assert!(matches!(found[0].which, Which::Commit(_)), "{found:?}");
    assert_eq!(found[0].sub(), "The latest commit, 1 file");
}

#[test]
fn nothing_is_found_outside_a_repository_or_in_one_with_nothing_big() {
    let plain = common::folder(&[("notes.md", &lines(40, "note"))]);
    assert!(earlier::in_folder(&plain, now()).is_empty());
    assert!(earlier::in_folder(&fetch(), now()).is_empty());
}

/// fetch, with two commits since its start: the latest, "Add a --quiet flag".
fn fetch_worked() -> std::path::PathBuf {
    let dir = fetch();
    std::fs::write(dir.join("retry.rs"), lines(30, "retry")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Retry failed downloads"]);
    std::fs::write(dir.join("quiet.rs"), lines(25, "quiet")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Add a --quiet flag"]);
    dir
}

#[tokio::test]
async fn opening_kelve_starts_the_first_question_on_the_latest_work_kelve_can_score() {
    let dir = fetch_worked();
    let app = common::kelve(None).await;

    // Before the person opens kelve from where the agent works, there's no
    // first run to speak of.
    assert!(kelve_server::first_run::view(&app).await.unwrap().is_none());

    // "Open kelve", from a folder in the project: nothing to pick first.
    // The first question starts, on the latest work, and its skill is the
    // work's language.
    let (text, opened) = earlier::offer(&app, &dir.join(".").display().to_string())
        .await
        .unwrap();
    assert!(
        text.contains("kelve has started their first question"),
        "{text}"
    );
    assert!(text.contains("“Add a --quiet flag”"), "{text}");
    assert!(text.contains("the latest 2 commits"), "{text}");
    assert!(text.contains("their latest Rust work"), "{text}");
    assert!(text.contains("next_job with for: "), "{text}");
    assert!(opened.is_some());
    assert_eq!(app.settings().first_skill.as_deref(), Some("rust"));

    // The page says which work, and where the answer goes.
    let first = kelve_server::first_run::view(&app).await.unwrap().unwrap();
    assert!(first.debrief.is_some());
    assert_eq!(first.skill.as_deref(), Some("Rust"));
    let work = first.work.unwrap();
    assert_eq!(work.lead, "Your latest 2 commits,");
    assert_eq!(work.title, "Add a --quiet flag");
    assert_eq!(work.tail, ", just now.");
    assert!(!first.answered);
    // Home opens it, as its top line.
    let home = kelve_server::home::view(&app).await.unwrap();
    let next = home.next.unwrap();
    assert_eq!(next.kind, kelve_core::views::HomeAskKind::FirstRun);
    assert_eq!(next.to.as_deref(), Some("first-run"));
    assert!(next.sub.ends_with("It goes into Rust."), "{}", next.sub);
    assert!(home.first_run.is_some());

    let job = kelve_server::agent::next(&app, &common::caller())
        .await
        .unwrap()
        .expect("the first question's job");
    assert!(job.about.contains("Add a --quiet flag"), "{}", job.about);
    // Only once.
    assert_eq!(
        earlier::offer(&app, &dir.display().to_string())
            .await
            .unwrap(),
        (String::new(), None)
    );
}

#[tokio::test]
async fn when_the_latest_commit_isnt_one_kelve_can_score_the_latest_that_is_is_asked_about() {
    // fetch, in Rust, two days ago; then shell scripts, an hour ago.
    let fetch = fetch();
    std::fs::write(fetch.join("retry.rs"), lines(30, "retry")).unwrap();
    git(&fetch, &["add", "."]);
    git_at(
        &fetch,
        &["commit", "-qm", "Retry failed downloads"],
        Some(hours_ago(48)),
    );
    let base = common::folder(&[("dots/README.md", "# Dots\n")]);
    let dots = base.join("dots");
    git(&dots, &["init", "-q", "-b", "main"]);
    git(&dots, &["add", "."]);
    git_at(&dots, &["commit", "-qm", "Start"], Some(hours_ago(72)));
    std::fs::write(dots.join("setup.sh"), lines(40, "echo")).unwrap();
    git(&dots, &["add", "."]);
    git_at(
        &dots,
        &["commit", "-qm", "Set up the shell"],
        Some(hours_ago(1)),
    );

    let app = common::kelve(None).await;
    claude_worked(&app.config.claude_dir, &fetch);
    let (text, opened) = earlier::offer(&app, &dots.display().to_string())
        .await
        .unwrap();
    assert!(opened.is_some(), "{text}");
    assert!(text.contains("“Retry failed downloads”"), "{text}");
    let work = kelve_server::first_run::view(&app)
        .await
        .unwrap()
        .unwrap()
        .work
        .unwrap();
    assert_eq!(work.lead, "From your latest Rust work,");
    assert_eq!(work.title, "Retry failed downloads");
    assert!(
        work.tail
            .ends_with("Your latest commit, in shell, isn’t one kelve can score."),
        "{}",
        work.tail
    );
}

#[tokio::test]
async fn when_none_of_the_recent_work_can_be_scored_kelve_says_so_and_waits_for_some_that_can() {
    let base = common::folder(&[("dots/README.md", "# Dots\n")]);
    let dots = base.join("dots");
    git(&dots, &["init", "-q", "-b", "main"]);
    git(&dots, &["add", "."]);
    git(&dots, &["commit", "-qm", "Start"]);
    std::fs::write(dots.join("setup.sh"), lines(40, "echo")).unwrap();
    git(&dots, &["add", "."]);
    git(&dots, &["commit", "-qm", "Set up the shell"]);

    let app = common::kelve(None).await;
    let (text, opened) = earlier::offer(&app, &dots.display().to_string())
        .await
        .unwrap();
    assert_eq!(opened, None);
    assert!(
        text.contains("None of their recent work is in Rust, Python or TypeScript"),
        "{text}"
    );
    assert_eq!(app.settings().first_skill, None);
    let first = kelve_server::first_run::view(&app).await.unwrap().unwrap();
    let none = first.none.unwrap();
    assert_eq!(none.title, "Hand over some Rust, Python or TypeScript");
    assert!(
        none.lines[0].contains("Your recent work is in shell"),
        "{:?}",
        none.lines
    );
    let home = kelve_server::home::view(&app).await.unwrap();
    let next = home.next.unwrap();
    assert_eq!(next.id, "first:none");
    assert_eq!(next.go, None, "nothing to open");

    // Work handed over later in a language kelve can't score leaves the
    // first run as it was; the next in one it can is its first question.
    let handed = |title: &'static str, path: &'static str| {
        let app = app.clone();
        async move {
            let mut conn = app.db.acquire().await.unwrap();
            let file = kelve_store::handovers::HandedFile {
                path: path.into(),
                status: "added".into(),
                moved_from: None,
                skip: None,
                added: 40,
                removed: 0,
                hunks: "[]".into(),
                text: None,
            };
            let h = kelve_store::handovers::add(
                &mut conn,
                &kelve_store::handovers::NewHandover {
                    opened: None,
                    root: "/w/ledger",
                    branch: "main",
                    base: "main",
                    change: "uncommitted",
                    head: "",
                    uncommitted: true,
                    agent: "claude-code",
                    session: title,
                    title,
                    said: "",
                    cut: false,
                },
                &[file],
            )
            .await
            .unwrap();
            kelve_store::debriefs::for_handover(&mut conn, h, "/w/ledger", title)
                .await
                .unwrap()
        }
    };
    handed("Set up the prompt", "prompt.sh").await;
    let first = kelve_server::first_run::view(&app).await.unwrap().unwrap();
    assert!(first.none.is_some() && first.debrief.is_none(), "{first:?}");
    let rust = handed("Settle after reserving", "src/ledger.rs").await;
    let first = kelve_server::first_run::view(&app).await.unwrap().unwrap();
    assert_eq!(first.debrief, Some(rust));
    assert_eq!(first.skill.as_deref(), Some("Rust"));
    assert!(first.none.is_none());
    assert_eq!(app.settings().first_skill.as_deref(), Some("rust"));
}

#[tokio::test]
async fn with_nothing_found_the_agent_is_told_nothing() {
    let dir = fetch();
    let app = common::kelve(None).await;
    assert_eq!(
        earlier::offer(&app, &dir.display().to_string())
            .await
            .unwrap(),
        (String::new(), None)
    );
}

/// A folder's path as Claude Code names its folder for it.
fn claude_name(dir: &Path) -> String {
    dir.display()
        .to_string()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// Claude Code's folder for a project, with a transcript in it that kelve
/// never reads.
fn claude_worked(claude_dir: &Path, dir: &Path) -> std::path::PathBuf {
    let it = claude_dir.join("projects").join(claude_name(dir));
    std::fs::create_dir_all(&it).unwrap();
    std::fs::write(it.join("a1.jsonl"), "{\"not\": \"read\"}\n").unwrap();
    it
}

/// Seconds since 1970, `hours` ago.
fn hours_ago(hours: i64) -> i64 {
    Utc::now().timestamp() - hours * 3600
}

#[test]
fn a_project_in_claude_codes_list_is_found_as_the_folder_it_names() {
    let base = common::folder(&[
        ("my-app/README.md", "# App\n"),
        ("my/notes.md", "Not this one\n"),
        ("my-app/.claude/worktrees/bold_pine/README.md", "# App\n"),
    ]);
    let app = base.join("my-app");
    assert_eq!(
        earlier::claude_folder(&claude_name(&app)),
        Some(app.clone())
    );
    let worktree = app.join(".claude/worktrees/bold_pine");
    assert_eq!(
        earlier::claude_folder(&claude_name(&worktree)),
        Some(worktree)
    );
    assert_eq!(
        earlier::claude_folder(&claude_name(&base.join("gone"))),
        None
    );
    assert_eq!(earlier::claude_folder("not-a-path"), None);
}

#[test]
fn claude_codes_projects_are_taken_latest_first_and_only_where_theres_a_repository() {
    let older = fetch();
    let newer = fetch();
    let plain = common::folder(&[("notes.md", "Notes\n")]);
    let claude = common::folder(&[(".keep", "")]);
    let at = |hours: i64| {
        std::time::SystemTime::now() - std::time::Duration::from_secs(hours as u64 * 3600)
    };
    for (dir, hours) in [(&older, 48), (&newer, 2), (&plain, 1)] {
        let it = claude.join("projects").join(claude_name(dir));
        std::fs::create_dir_all(&it).unwrap();
        std::fs::File::open(&it)
            .unwrap()
            .set_modified(at(hours))
            .unwrap();
    }
    // One that's gone since.
    std::fs::create_dir_all(claude.join("projects/-nowhere-at-all")).unwrap();

    assert_eq!(
        earlier::claude_worked_in(&claude, 5),
        vec![newer.clone(), older]
    );
    assert_eq!(earlier::claude_worked_in(&claude, 1), vec![newer]);
    assert!(earlier::claude_worked_in(&common::folder(&[(".keep", "")]), 5).is_empty());
}

#[tokio::test]
async fn the_latest_work_wherever_claude_code_worked_is_asked_about() {
    // fetch: a commit two days ago.
    let fetch = fetch();
    std::fs::write(fetch.join("retry.rs"), lines(30, "retry")).unwrap();
    git(&fetch, &["add", "."]);
    git_at(
        &fetch,
        &["commit", "-qm", "Retry failed downloads"],
        Some(hours_ago(48)),
    );

    // sorter: a branch in a worktree of its own, an hour ago.
    let base = common::folder(&[("sorter/README.md", "# Sorter\n")]);
    let sorter = base.join("sorter");
    git(&sorter, &["init", "-q", "-b", "main"]);
    git(&sorter, &["add", "."]);
    git_at(&sorter, &["commit", "-qm", "Start"], Some(hours_ago(72)));
    let worktree = base.join("calm-oak");
    git(
        &sorter,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "by-size",
            &worktree.display().to_string(),
        ],
    );
    std::fs::write(worktree.join("size.rs"), lines(30, "size")).unwrap();
    git(&worktree, &["add", "."]);
    git_at(
        &worktree,
        &["commit", "-qm", "Sort by size"],
        Some(hours_ago(1)),
    );

    let app = common::kelve(None).await;
    let claude = app.config.claude_dir.clone();
    claude_worked(&claude, &fetch);
    claude_worked(&claude, &worktree);
    claude_worked(&claude, &base.join("gone"));

    // "Open kelve" from fetch: the first question starts, on the latest,
    // where it was, named for its project rather than its worktree.
    let (text, _) = earlier::offer(&app, &fetch.display().to_string())
        .await
        .unwrap();
    assert!(text.contains("“Sort by size”"), "{text}");
    assert!(text.contains("their latest Rust work, in sorter"), "{text}");
}

/// A repository at `dir`, with one commit made `days` ago, and its index as
/// old: git touches it as it commits, whatever the date.
fn repo_worked(dir: &Path, days: i64) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("lib.rs"), lines(30, "fn")).unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["add", "."]);
    let at = Utc::now().timestamp() - days * 24 * 60 * 60;
    git_at(dir, &["commit", "-qm", "Work"], Some(at));
    let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(at.max(0) as u64);
    std::fs::File::options()
        .write(true)
        .open(dir.join(".git/index"))
        .unwrap()
        .set_modified(when)
        .unwrap();
}

#[test]
fn work_in_a_repository_beside_one_kelve_knows_is_found_if_it_was_lately() {
    let top = std::env::temp_dir().join(format!("kelve-near-{}", uuid::Uuid::now_v7().simple()));
    let projects = top.join("projects");
    // The one kelve knows, where a session began.
    let known = projects.join("public");
    repo_worked(&known, 20);
    // Beside it, worked in yesterday; and inside a folder of projects, today.
    repo_worked(&projects.join("infra"), 1);
    repo_worked(&projects.join("v2/kelve"), 0);
    // Too old, too deep, and hidden: none of these.
    repo_worked(&projects.join("old"), 30);
    repo_worked(&projects.join("a/b/deep"), 0);
    repo_worked(&projects.join(".hidden"), 0);
    let fortnight = Utc::now().timestamp_millis() - 14 * 24 * 60 * 60 * 1000;
    let known = std::fs::canonicalize(&known).unwrap();
    let found = earlier::near(std::slice::from_ref(&known), fortnight, 5);
    let names: Vec<String> = found
        .iter()
        .map(|p| {
            p.strip_prefix(std::fs::canonicalize(&projects).unwrap())
                .unwrap()
                .display()
                .to_string()
        })
        .collect();
    assert_eq!(names, ["v2/kelve", "infra"], "the latest first: {found:?}");
    let _ = std::fs::remove_dir_all(&top);
}
