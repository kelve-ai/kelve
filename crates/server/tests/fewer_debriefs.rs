//! Fewer debriefs, each worth reading: a handover is debriefed only for what
//! no debrief has covered, by commit and by patch, so merging branches
//! already debriefed, or handing over against a far base, adds nothing new;
//! work on one branch, from any session, rolls up into one debrief within a
//! working day; after it's sent, only new work with something to teach goes
//! after it, as "Since you read it"; and other agents' commits are never
//! taken for the person's edits. With real git repositories, in temporary
//! folders.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::{Path, PathBuf};

use axum::Json;
use axum::extract::State;
use kelve_server::agent::{self, Caller};
use kelve_server::api::agent::{OpenIn, Opened, open};
use kelve_server::auth::Agent;
use kelve_server::moment::{MomentIn, moment};
use kelve_server::state::Shared;
use serde_json::json;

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

async fn at(app: &Shared, m: MomentIn) -> String {
    moment(State(app.clone()), Agent, Json(m))
        .await
        .unwrap()
        .0
        .text
}

/// New code of its own, `name`'s: thirty lines.
fn code(name: &str) -> String {
    (0..30)
        .map(|n| format!("pub fn {name}_{n}() -> u32 {{ {n} }}\n"))
        .collect()
}

/// A repository on `v2`, branched from `main`, with a ledger.
fn repo() -> PathBuf {
    let dir = common::folder(&[
        ("src/lib.rs", "pub mod ledger;\n"),
        ("src/ledger.rs", "pub fn reserve() {}\n"),
        ("README.md", "# Ledger\n"),
    ]);
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    git(&dir, &["checkout", "-q", "-b", "v2"]);
    dir
}

/// A worktree of `dir` on a new branch from `v2`, beside it.
fn worktree(dir: &Path, branch: &str) -> PathBuf {
    let tree = dir.with_extension(branch);
    git(
        dir,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            branch,
            tree.to_str().unwrap(),
            "v2",
        ],
    );
    std::fs::canonicalize(tree).unwrap()
}

/// Writes a file in a folder and commits it there.
fn commit(dir: &Path, path: &str, text: &str, message: &str) {
    let at = dir.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-qm", message]);
}

/// The agent hands its work over in `dir`, against `base`, in `session`.
async fn hand_over(app: &Shared, dir: &Path, base: &str, said: &str, session: &str) -> Opened {
    let asked: OpenIn = serde_json::from_value(json!({
        "what": "worktree",
        "path": dir.display().to_string(),
        "base": base,
        "title": "Ledger work",
        "said": said,
        "agent": "stand-in-agent",
    }))
    .unwrap();
    let opened = open(State(app.clone()), Agent, Json(asked))
        .await
        .unwrap()
        .0;
    // Its hook says whose it was.
    at(
        app,
        MomentIn {
            what: "opened".into(),
            session: session.into(),
            cwd: dir.display().to_string(),
            opened: Some(opened.id),
            ..MomentIn::default()
        },
    )
    .await;
    opened
}

fn handed(o: &Opened) -> &kelve_server::agent_loop::debrief::Handed {
    o.debrief.as_ref().expect("a handover")
}

async fn debriefs(app: &Shared) -> Vec<(i64, String, Option<i64>)> {
    let mut conn = app.db.acquire().await.unwrap();
    sqlx::query_as("select id, state, follows from debriefs order by id")
        .fetch_all(&mut *conn)
        .await
        .unwrap()
}

/// The debrief job waiting for what was opened: its change, as material.
async fn change_in_job(app: &Shared, o: &Opened) -> String {
    common::jobs(app).await;
    let caller = Caller {
        only: Some(o.id),
        ..common::caller()
    };
    loop {
        let job = agent::next(app, &caller).await.unwrap().expect("a job");
        if job.kind == "debrief" {
            return job.material["change"].as_str().unwrap().to_string();
        }
        common::put_aside(app, job.job).await;
    }
}

/// A debrief, written and sent, as the person sends it.
async fn send(app: &Shared, id: i64) {
    let mut conn = app.db.acquire().await.unwrap();
    kelve_store::debriefs::written(&mut conn, id, "Ledger work", "small", "x")
        .await
        .unwrap();
    assert!(kelve_store::debriefs::sent(&mut conn, id).await.unwrap());
}

#[tokio::test]
async fn merging_branches_already_debriefed_makes_no_new_debrief_and_a_far_base_only_whats_new() {
    let dir = repo();
    let app = common::kelve(None).await;
    // Two worktrees, each debriefed.
    let a = worktree(&dir, "a");
    commit(
        &a,
        "src/audit.rs",
        &code("audit"),
        "audit: every entry, kept",
    );
    let first = hand_over(
        &app,
        &a,
        "v2",
        "Kept every entry, rather than the latest.",
        "s1",
    )
    .await;
    assert!(handed(&first).due, "{}", handed(&first).reason);
    let b = worktree(&dir, "b");
    commit(
        &b,
        "src/budget.rs",
        &code("budget"),
        "budget: a limit a month",
    );
    let second = hand_over(&app, &b, "v2", "A limit a month, rather than a week.", "s2").await;
    assert!(handed(&second).due, "{}", handed(&second).reason);
    assert_eq!(debriefs(&app).await.len(), 2, "apart, on their branches");

    // Merged into v2, one as a merge and one picked, then handed over
    // against main: it's all in a debrief already.
    git(&dir, &["merge", "-q", "--no-ff", "--no-edit", "a"]);
    git(&dir, &["cherry-pick", "b"]);
    let merged = hand_over(&app, &dir, "main", "Merged a and b into v2.", "s3").await;
    let h = handed(&merged);
    assert!(!h.due);
    assert_eq!(h.reason, "It's all in a debrief already.");
    assert_eq!(h.debrief, None);
    assert_eq!(debriefs(&app).await.len(), 2, "no double");

    // Work of v2's own beside them: only that is debriefed.
    commit(
        &dir,
        "src/closing.rs",
        &code("closing"),
        "closing: the month's books",
    );
    let more = hand_over(
        &app,
        &dir,
        "main",
        "Closes the books, I chose monthly.",
        "s3",
    )
    .await;
    assert!(handed(&more).due, "{}", handed(&more).reason);
    let change = change_in_job(&app, &more).await;
    assert!(change.contains("--- src/closing.rs"), "{change}");
    assert!(!change.contains("src/audit.rs"), "debriefed already");
    assert!(!change.contains("src/budget.rs"), "debriefed already");
    assert_eq!(debriefs(&app).await.len(), 3);
    for d in [&dir, &a, &b] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[tokio::test]
async fn three_sessions_on_one_branch_make_one_debrief_and_other_branches_stay_apart() {
    let dir = repo();
    let app = common::kelve(None).await;
    commit(&dir, "src/audit.rs", &code("audit"), "audit");
    let one = hand_over(&app, &dir, "main", "Kept every entry, I chose.", "s1").await;
    let id = handed(&one).debrief.expect("a debrief");
    commit(&dir, "src/budget.rs", &code("budget"), "budget");
    let two = hand_over(&app, &dir, "main", "A limit a month, I chose.", "s2").await;
    assert_eq!(handed(&two).debrief, Some(id));
    assert!(handed(&two).again, "brought up to date");
    commit(&dir, "src/closing.rs", &code("closing"), "closing");
    let three = hand_over(&app, &dir, "main", "Monthly, rather than weekly.", "s3").await;
    assert_eq!(handed(&three).debrief, Some(id));
    assert_eq!(debriefs(&app).await.len(), 1);
    // Brought up to date, it's of all three.
    let change = change_in_job(&app, &three).await;
    for f in ["src/audit.rs", "src/budget.rs", "src/closing.rs"] {
        assert!(change.contains(&format!("--- {f}")), "{f}: {change}");
    }
    // More with nothing to teach is covered by it, and doesn't write it again.
    std::fs::write(dir.join("README.md"), "# Ledger\n\nIt keeps the books.\n").unwrap();
    let quiet = hand_over(&app, &dir, "main", "Said what it does.", "s3").await;
    assert!(!handed(&quiet).due, "{}", handed(&quiet).reason);
    assert_eq!(handed(&quiet).debrief, Some(id));
    // The same repository on another branch is another piece of work.
    let other = worktree(&dir, "other");
    commit(&other, "src/tax.rs", &code("tax"), "tax");
    let apart = hand_over(&app, &other, "v2", "Tax by country, I chose.", "s1").await;
    assert_ne!(handed(&apart).debrief, Some(id));
    assert_eq!(debriefs(&app).await.len(), 2);
    for d in [&dir, &other] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[tokio::test]
async fn after_a_debrief_is_sent_only_new_work_to_teach_goes_after_it() {
    let dir = repo();
    let app = common::kelve(None).await;
    // Not committed yet, then debriefed and sent.
    std::fs::write(dir.join("src/audit.rs"), code("audit")).unwrap();
    let first = hand_over(&app, &dir, "main", "Kept every entry, I chose.", "s1").await;
    let id = handed(&first).debrief.expect("a debrief");
    send(&app, id).await;

    // Committed as it was: nothing new.
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "audit"]);
    let again = hand_over(&app, &dir, "main", "Committed it.", "s1").await;
    assert!(!handed(&again).due);
    assert_eq!(handed(&again).reason, "It's all in a debrief already.");
    // A tidy-up with nothing to teach: nothing new appears.
    commit(&dir, "README.md", "# Ledger\n\nAudits.\n", "readme");
    let tidy = hand_over(&app, &dir, "main", "Said so in the README.", "s1").await;
    assert!(!handed(&tidy).due, "{}", handed(&tidy).reason);
    assert_eq!(debriefs(&app).await.len(), 1);

    // New code with a choice in it: after the one they read.
    commit(&dir, "src/budget.rs", &code("budget"), "budget");
    let more = hand_over(
        &app,
        &dir,
        "main",
        "A limit a month, rather than a week.",
        "s1",
    )
    .await;
    let next = handed(&more).debrief.expect("what's new since");
    assert_ne!(next, id);
    assert!(
        handed(&more)
            .reason
            .starts_with("It's new since they read its debrief."),
        "{}",
        handed(&more).reason
    );
    let all = debriefs(&app).await;
    assert_eq!(all.len(), 2);
    assert_eq!(all[1].2, Some(id), "it follows the one they read");
    let change = change_in_job(&app, &more).await;
    assert!(change.contains("--- src/budget.rs"), "{change}");
    assert!(!change.contains("src/audit.rs"), "{change}");
    let view = kelve_server::debriefs::view(&app, next).await.unwrap();
    assert_eq!(view.follows.unwrap().id, id.to_string());
    assert_eq!(view.files, 1);
    let read = kelve_server::debriefs::view(&app, id).await.unwrap();
    assert_eq!(read.since.unwrap().id, next.to_string());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn merges_screenshots_and_generated_files_are_never_due() {
    let dir = repo();
    let app = common::kelve(None).await;
    commit(
        &dir,
        "web/e2e/looks/screenshots/home-dark.png",
        "not really a png",
        "looks",
    );
    commit(&dir, "web/src/api/gen/DebriefView.ts", &code("gen"), "gen");
    commit(&dir, "Cargo.lock", "[[package]]\nname = \"a\"\n", "lock");
    let opened = hand_over(&app, &dir, "main", "Retook the screenshots.", "s1").await;
    let h = handed(&opened);
    assert!(!h.due, "{}", h.reason);
    assert_eq!(h.debrief, None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The work handed over in session `s`, in a repository of its own: its
/// handover.
async fn handed_over(app: &Shared) -> (PathBuf, i64) {
    let dir = repo();
    commit(
        &dir,
        "src/audit.rs",
        "pub fn audit() { keep(); }\n",
        "audit",
    );
    commit(
        &dir,
        "src/budget.rs",
        "pub fn budget() { limit(); }\n",
        "budget",
    );
    hand_over(app, &dir, "main", "Audits and budgets.", "s").await;
    let mut conn = app.db.acquire().await.unwrap();
    let id = kelve_store::handovers::latest_in(&mut conn, &dir.display().to_string(), 0)
        .await
        .unwrap()
        .unwrap()
        .id;
    (dir, id)
}

async fn edits(app: &Shared, handover: i64) -> Vec<String> {
    let mut conn = app.db.acquire().await.unwrap();
    kelve_store::candidates::edits_after(&mut conn, handover)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.path)
        .collect()
}

fn moment_in(what: &str, session: &str, dir: &Path, file: Option<&str>) -> MomentIn {
    MomentIn {
        what: what.into(),
        session: session.into(),
        cwd: dir.display().to_string(),
        file: file.map(|f| dir.join(f).display().to_string()),
        ..MomentIn::default()
    }
}

#[tokio::test]
async fn another_agents_commits_are_never_the_persons_edits() {
    let app = common::kelve(None).await;
    let (dir, handover) = handed_over(&app).await;
    // Another session works in the same repository: it edits one file, and
    // what it commits with it is its own too.
    std::fs::write(dir.join("src/audit.rs"), "pub fn audit() { keep_all(); }\n").unwrap();
    at(&app, moment_in("edit", "t", &dir, Some("src/audit.rs"))).await;
    std::fs::write(dir.join("src/budget.rs"), "pub fn budget() { cap(); }\n").unwrap();
    git(&dir, &["commit", "-qam", "Another session's tidy-up"]);
    at(&app, moment_in("prompt", "t", &dir, None)).await;
    assert!(edits(&app, handover).await.is_empty(), "not the person's");
    // Seen as another agent's hook saw it commit, the same.
    let (dir2, handover2) = handed_over(&app).await;
    std::fs::write(dir2.join("src/budget.rs"), "pub fn budget() { cap(); }\n").unwrap();
    git(&dir2, &["commit", "-qam", "Another session's commit"]);
    let mut ran = moment_in("ran", "u", &dir2, None);
    ran.command = Some("git commit -qam tidy".into());
    ran.handover = kelve_core::hook::handing_over("git commit -qam tidy");
    at(&app, ran).await;
    assert!(edits(&app, handover2).await.is_empty(), "not the person's");
    for d in [&dir, &dir2] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[tokio::test]
async fn the_persons_own_commit_is_still_learned_from() {
    let app = common::kelve(None).await;
    let (dir, handover) = handed_over(&app).await;
    // No other agent at work there: the person's own edit, committed in
    // their terminal, seen the next time kelve hears from the agent.
    std::fs::write(
        dir.join("src/budget.rs"),
        "pub fn budget() { limit_monthly(); }\n",
    )
    .unwrap();
    git(&dir, &["commit", "-qam", "Monthly"]);
    at(&app, moment_in("prompt", "s", &dir, None)).await;
    assert_eq!(edits(&app, handover).await, vec!["src/budget.rs"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The agent hands over only its latest commit in `dir`, in `session`.
async fn hand_over_commit(app: &Shared, dir: &Path, said: &str, session: &str) -> Opened {
    let head = String::from_utf8(
        std::process::Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(dir)
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    let asked: OpenIn = serde_json::from_value(json!({
        "what": "change",
        "path": dir.display().to_string(),
        "commit": head.trim(),
        "title": "One commit",
        "said": said,
        "agent": "stand-in-agent",
    }))
    .unwrap();
    let opened = open(State(app.clone()), Agent, Json(asked))
        .await
        .unwrap()
        .0;
    at(
        app,
        MomentIn {
            what: "opened".into(),
            session: session.into(),
            cwd: dir.display().to_string(),
            opened: Some(opened.id),
            ..MomentIn::default()
        },
    )
    .await;
    opened
}

#[tokio::test]
async fn a_debrief_brought_up_to_date_by_one_commit_keeps_the_earlier_work() {
    let dir = repo();
    let app = common::kelve(None).await;
    commit(&dir, "src/audit.rs", &code("audit"), "audit");
    let one = hand_over(&app, &dir, "main", "Kept every entry, I chose.", "s1").await;
    let id = handed(&one).debrief.expect("a debrief");
    // The same session hands over only its latest commit, which goes on in
    // a file the earlier work changed: more on the same work.
    std::fs::write(dir.join("src/budget.rs"), code("budget")).unwrap();
    commit(
        &dir,
        "src/audit.rs",
        &format!("{}{}", code("audit"), code("audited")),
        "budget",
    );
    let two = hand_over_commit(&app, &dir, "A limit a month, I chose.", "s1").await;
    assert_eq!(handed(&two).debrief, Some(id));
    assert!(handed(&two).again, "brought up to date");
    // The earlier work's files still show, and what it says of them can stay.
    for f in ["src/audit.rs", "src/budget.rs"] {
        let file = kelve_server::debriefs::diff(&app, id, f).await.unwrap();
        assert!(
            file.lines.iter().any(|l| l
                .text
                .contains(f.trim_start_matches("src/").trim_end_matches(".rs"))),
            "{f}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn one_commit_in_other_files_is_its_own_piece_of_work_and_a_trivial_one_asks_nothing() {
    let dir = repo();
    let app = common::kelve(None).await;
    commit(&dir, "src/audit.rs", &code("audit"), "audit");
    let one = hand_over(&app, &dir, "main", "Kept every entry, I chose.", "s1").await;
    let id = handed(&one).debrief.expect("a debrief");

    // A small fix elsewhere on the same branch, with nothing to teach,
    // handed over as its one commit: it asks nothing, and the earlier
    // debrief isn't touched, nor said to cover it.
    commit(
        &dir,
        "README.md",
        "# Ledger\n\nIt keeps the books.\n",
        "readme",
    );
    let quiet = hand_over_commit(&app, &dir, "Said what it does.", "s1").await;
    assert!(!handed(&quiet).due, "{}", handed(&quiet).reason);
    assert_eq!(handed(&quiet).debrief, None);
    assert!(!handed(&quiet).again);

    // Another commit, in other files, with a choice in it: a debrief of its
    // own, never the earlier one brought up to date.
    commit(&dir, "src/budget.rs", &code("budget"), "budget");
    let two = hand_over_commit(&app, &dir, "A limit a month, I chose.", "s1").await;
    let own = handed(&two).debrief.expect("its own debrief");
    assert!(handed(&two).due);
    assert_ne!(own, id);
    assert!(!handed(&two).again, "a new piece of work");
    // It's of its commit alone, and the earlier one of its own work alone.
    let change = change_in_job(&app, &two).await;
    assert!(change.contains("--- src/budget.rs"), "{change}");
    assert!(!change.contains("--- src/audit.rs"), "{change}");
    assert!(!change.contains("--- README.md"), "{change}");
    assert!(
        kelve_server::debriefs::diff(&app, id, "src/budget.rs")
            .await
            .is_err(),
        "the earlier debrief isn't of the later commit"
    );

    // The branch handed over again is its work going on: the latest
    // debrief not yet sent is brought up to date, and each keeps its own.
    commit(&dir, "src/closing.rs", &code("closing"), "closing");
    let three = hand_over(&app, &dir, "main", "Monthly, rather than weekly.", "s1").await;
    assert_eq!(handed(&three).debrief, Some(own));
    assert!(handed(&three).again);
    assert_eq!(debriefs(&app).await.len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_past_task_asks_for_what_its_commits_did_not_what_was_said_after() {
    let dir = repo();
    let app = common::kelve(None).await;
    commit(
        &dir,
        "src/audit.rs",
        &code("audit"),
        "audit: keep every entry\n\nNothing is ever deleted from the ledger.",
    );
    // Said after the work was committed: about something else.
    let mut said = moment_in("prompt", "s1", &dir, None);
    said.prompt = Some("open kelve and tell me what you think of it".into());
    at(&app, said).await;
    let one = hand_over(&app, &dir, "main", "Kept every entry, I chose.", "s1").await;
    let id = handed(&one).debrief.expect("a debrief");
    let task = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::checks::task_of_debrief(&mut conn, id)
            .await
            .unwrap()
            .expect("a past task")
    };
    assert!(
        task.request.contains("audit: keep every entry") && !task.request.contains("open kelve"),
        "{}",
        task.request
    );
    let _ = std::fs::remove_dir_all(&dir);
}
