//! What the agent handed over, and what the person changed in it after: as
//! the agent shows its work in kelve, the change is kept as kelve read it;
//! when it commits later, what the person changed in the files handed over
//! is kept as evidence for their skills, and what the agent changed itself
//! isn't. And what the person says to the agent is kept, short.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::Path;

use axum::Json;
use axum::extract::State;
use kelve_server::api::agent::{OpenIn, open};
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

const RETRY: &str = "pub fn again(tries: u32) -> bool {
    tries < 5
}

pub fn wait(tries: u32) -> u64 {
    1 << tries
}
";

#[tokio::test]
async fn what_the_person_changed_after_handover_is_kept_and_the_agents_own_edits_arent() {
    let dir = common::folder(&[
        ("src/retry.rs", "pub fn again() {}\n"),
        ("src/fetch.rs", "pub fn fetch() {}\n"),
        ("README.md", "# Fetch\n"),
    ]);
    let dir_s = dir.display().to_string();
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    git(&dir, &["checkout", "-q", "-b", "retry"]);
    // The agent's work: one commit, and more not committed yet.
    std::fs::write(dir.join("src/retry.rs"), RETRY).unwrap();
    git(&dir, &["commit", "-qam", "Retry with a growing wait"]);
    std::fs::write(dir.join("src/fetch.rs"), "pub fn fetch() { again(0); }\n").unwrap();
    std::fs::write(
        dir.join(".env"),
        "TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123456789\n",
    )
    .unwrap();
    let app = common::kelve(None).await;

    // It shows its work: handed over, as kelve read it.
    let asked: OpenIn = serde_json::from_value(json!({
        "what": "worktree",
        "path": dir_s,
        "base": "main",
        "title": "Retry failed downloads",
        "said": "Downloads retry, waiting longer each time.",
        "agent": "stand-in-agent",
    }))
    .unwrap();
    let id = open(State(app.clone()), Agent, Json(asked))
        .await
        .unwrap()
        .0
        .id;
    let handover = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::handovers::latest_in(&mut conn, &dir_s, 0)
            .await
            .unwrap()
            .expect("handed over")
    };
    let head = {
        let out = std::process::Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(&dir)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    assert_eq!(handover.opened, Some(id));
    assert_eq!(
        (
            handover.branch.as_str(),
            handover.base.as_str(),
            handover.change.as_str()
        ),
        ("retry", "main", "since main")
    );
    assert_eq!(handover.head, head);
    assert!(handover.uncommitted);
    assert_eq!(
        (handover.agent.as_str(), handover.title.as_str()),
        ("stand-in-agent", "Retry failed downloads")
    );
    assert_eq!(handover.said, "Downloads retry, waiting longer each time.");
    assert!(handover.session.is_empty(), "till the hook says whose");
    let files = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::handovers::files(&mut conn, handover.id)
            .await
            .unwrap()
    };
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, vec![".env", "src/fetch.rs", "src/retry.rs"]);
    assert_eq!(files[0].skip.as_deref(), Some("secret"));
    assert_eq!(files[0].text, None, "a secret's file is never kept");
    assert_eq!(files[2].text.as_deref(), Some(RETRY));
    assert!(files[2].hunks.contains("tries < 5"), "{}", files[2].hunks);
    assert_eq!(files[2].status, "modified");

    // The hook sees it open it: the handover is its session's.
    let opened = MomentIn {
        what: "opened".into(),
        session: "s".into(),
        cwd: dir_s.clone(),
        opened: Some(id),
        ..MomentIn::default()
    };
    at(&app, opened).await;
    {
        let mut conn = app.db.acquire().await.unwrap();
        let h = kelve_store::handovers::get(&mut conn, handover.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(h.session, "s");
    }

    // The person corrects it: their message is kept, short.
    let said = MomentIn {
        what: "prompt".into(),
        session: "s".into(),
        cwd: dir_s.clone(),
        agent: Some("claude-code".into()),
        prompt: Some("Give up after 3 tries, not 5. Then commit it.".into()),
        ..MomentIn::default()
    };
    at(&app, said).await;
    {
        let mut conn = app.db.acquire().await.unwrap();
        let kept = kelve_store::handovers::messages(&mut conn, "s", 0)
            .await
            .unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].root, dir_s);
        assert!(kept[0].text.starts_with("Give up after 3 tries"));
    }

    // The person changes a line the agent wrote; the agent edits another
    // file itself; then it commits it all.
    std::fs::write(
        dir.join("src/retry.rs"),
        RETRY.replace("tries < 5", "tries < 3"),
    )
    .unwrap();
    std::fs::write(
        dir.join("src/fetch.rs"),
        "pub fn fetch() { again(0); wait(0); }\n",
    )
    .unwrap();
    let edit = MomentIn {
        what: "edit".into(),
        session: "s".into(),
        cwd: dir_s.clone(),
        file: Some(dir.join("src/fetch.rs").display().to_string()),
        ..MomentIn::default()
    };
    at(&app, edit).await;
    std::fs::remove_file(dir.join(".env")).unwrap();
    git(&dir, &["commit", "-qam", "Give up sooner"]);
    let commit = MomentIn {
        what: "ran".into(),
        session: "s".into(),
        cwd: dir_s.clone(),
        command: Some("git commit -qam".into()),
        ..MomentIn::default()
    };
    at(&app, commit).await;

    let (edits, h) = {
        let mut conn = app.db.acquire().await.unwrap();
        (
            kelve_store::candidates::edits_after(&mut conn, handover.id)
                .await
                .unwrap(),
            kelve_store::handovers::get(&mut conn, handover.id)
                .await
                .unwrap()
                .unwrap(),
        )
    };
    assert!(h.compared_at.is_some());
    let paths: Vec<&str> = edits.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(
        paths,
        vec!["src/retry.rs"],
        "the agent's own edit isn't the person's"
    );
    assert!(
        edits[0].text.contains("-    tries < 5"),
        "{}",
        edits[0].text
    );
    assert!(
        edits[0].text.contains("+    tries < 3"),
        "{}",
        edits[0].text
    );
    assert_eq!(edits[0].session, "s");
    assert_eq!(edits[0].kind, "edit");

    let _ = std::fs::remove_dir_all(&dir);
}

/// A repository with work handed over, and what's kept as the person's edits
/// so far, for the tests below.
async fn handed_over() -> (std::path::PathBuf, Shared, i64) {
    let dir = common::folder(&[
        ("src/lib.rs", "pub fn a() {}\n"),
        ("src/b.rs", "pub fn b() {}\n"),
    ]);
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    git(&dir, &["checkout", "-q", "-b", "work"]);
    std::fs::write(dir.join("src/lib.rs"), "pub fn a() { work(); }\n").unwrap();
    std::fs::write(dir.join("src/b.rs"), "pub fn b() { work(); }\n").unwrap();
    git(&dir, &["commit", "-qam", "The work"]);
    let app = common::kelve(None).await;
    let asked: OpenIn = serde_json::from_value(json!({
        "what": "worktree",
        "path": dir.display().to_string(),
        "base": "main",
        "title": "The work",
        "said": "It works.",
        "agent": "stand-in-agent",
    }))
    .unwrap();
    let _ = open(State(app.clone()), Agent, Json(asked)).await.unwrap();
    let handover = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::handovers::latest_in(&mut conn, &dir.display().to_string(), 0)
            .await
            .unwrap()
            .expect("handed over")
            .id
    };
    (dir, app, handover)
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

/// A moment in session `s`, in `dir`.
fn seen(what: &str, dir: &Path, command: Option<&str>) -> MomentIn {
    MomentIn {
        what: what.into(),
        session: "s".into(),
        cwd: dir.display().to_string(),
        command: command.map(str::to_string),
        handover: command.and_then(kelve_core::hook::handing_over),
        ..MomentIn::default()
    }
}

/// Long enough that a file written next is later than the moment before it.
async fn a_moment() {
    tokio::time::sleep(std::time::Duration::from_millis(30)).await;
}

#[tokio::test]
async fn what_an_agent_writes_and_commits_in_one_command_is_never_the_persons() {
    let (dir, app, handover) = handed_over().await;
    at(&app, seen("prompt", &dir, None)).await;
    a_moment().await;
    // By a script, so no edit shows, and committed with git's options first,
    // so it doesn't say "git commit" anywhere: what happened in a real session.
    std::fs::write(dir.join("src/lib.rs"), "pub fn a() { tidied(); }\n").unwrap();
    git(&dir, &["commit", "-qam", "Tidy"]);
    at(
        &app,
        seen(
            "ran",
            &dir,
            Some("python3 tidy.py && git -c user.name=Ada commit -qam Tidy"),
        ),
    )
    .await;
    assert_eq!(edits(&app, handover).await, Vec::<String>::new());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn what_the_person_changed_before_the_agent_committed_is_still_theirs() {
    let (dir, app, handover) = handed_over().await;
    // The person edits between turns, and the agent commits it with its own.
    std::fs::write(dir.join("src/lib.rs"), "pub fn a() { theirs(); }\n").unwrap();
    a_moment().await;
    at(&app, seen("prompt", &dir, None)).await;
    a_moment().await;
    std::fs::write(dir.join("src/b.rs"), "pub fn b() { its_own(); }\n").unwrap();
    git(&dir, &["commit", "-qam", "Both"]);
    at(&app, seen("ran", &dir, Some("git commit -qam Both"))).await;
    assert_eq!(edits(&app, handover).await, vec!["src/lib.rs".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn what_the_person_commits_in_their_own_terminal_is_theirs() {
    let (dir, app, handover) = handed_over().await;
    std::fs::write(dir.join("src/lib.rs"), "pub fn a() { theirs(); }\n").unwrap();
    git(&dir, &["commit", "-qam", "Mine"]);
    a_moment().await;
    // Seen as the person next writes to their agent, or as the agent runs
    // something that isn't a commit, that wrote nothing.
    at(&app, seen("prompt", &dir, None)).await;
    assert_eq!(edits(&app, handover).await, vec!["src/lib.rs".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_push_of_what_was_compared_keeps_nothing_twice() {
    let (dir, app, handover) = handed_over().await;
    std::fs::write(dir.join("src/lib.rs"), "pub fn a() { theirs(); }\n").unwrap();
    git(&dir, &["commit", "-qam", "Mine"]);
    a_moment().await;
    at(&app, seen("prompt", &dir, None)).await;
    at(&app, seen("ran", &dir, Some("git push origin work"))).await;
    assert_eq!(edits(&app, handover).await, vec!["src/lib.rs".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_commit_with_nothing_handed_over_or_nothing_changed_keeps_nothing() {
    let dir = common::folder(&[("src/lib.rs", "pub fn a() {}\n")]);
    let dir_s = dir.display().to_string();
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    let app = common::kelve(None).await;

    // Nothing handed over here.
    std::fs::write(dir.join("src/lib.rs"), "pub fn a() { b(); }\n").unwrap();
    git(&dir, &["commit", "-qam", "More"]);
    assert_eq!(
        kelve_server::handover::on_commit(&app, "s", &dir_s, None)
            .await
            .unwrap(),
        0
    );

    // Handed over uncommitted, then committed as it was: nothing changed.
    std::fs::write(dir.join("src/lib.rs"), "pub fn a() { c(); }\n").unwrap();
    let asked: OpenIn = serde_json::from_value(json!({
        "what": "change",
        "path": dir_s,
        "title": "Call c",
        "agent": "stand-in-agent",
    }))
    .unwrap();
    let _opened = open(State(app.clone()), Agent, Json(asked)).await.unwrap();
    let handover = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::handovers::latest_in(&mut conn, &dir_s, 0)
            .await
            .unwrap()
            .expect("handed over")
    };
    assert_eq!(
        (
            handover.change.as_str(),
            handover.uncommitted,
            handover.branch.as_str()
        ),
        // The branch, read from git, though the change's words don't say.
        ("uncommitted", true, "main")
    );
    git(&dir, &["commit", "-qam", "Call c"]);
    assert_eq!(
        kelve_server::handover::on_commit(&app, "s", &dir_s, None)
            .await
            .unwrap(),
        0
    );
    // Outside a repository: nothing to compare.
    let elsewhere = common::folder(&[("a.txt", "a\n")]);
    assert_eq!(
        kelve_server::handover::on_commit(&app, "s", &elsewhere.display().to_string(), None)
            .await
            .unwrap(),
        0
    );

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&elsewhere);
}

#[tokio::test]
async fn a_worktree_reads_as_one_change_since_its_base_committed_or_not() {
    let dir = common::folder(&[("src/ledger.rs", "pub fn reserve() {}\n")]);
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "first"]);
    git(&dir, &["checkout", "-q", "-b", "agent/retries"]);
    std::fs::write(dir.join("src/retry.rs"), "pub fn wait() {}\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "retry: wait between tries"]);
    std::fs::write(
        dir.join("src/ledger.rs"),
        "pub fn reserve() {}\npub fn settle() {}\n",
    )
    .unwrap();
    git(&dir, &["commit", "-q", "-am", "ledger: settle after"]);
    std::fs::write(dir.join("src/timeout.rs"), "pub fn timeout() {}\n").unwrap();
    // kelve's own folder, beside the work, isn't part of the change.
    std::fs::create_dir_all(dir.join(".kelve/skills/rust")).unwrap();
    std::fs::write(dir.join(".kelve/skills/rust/SKILL.md"), "# Rust\n").unwrap();
    let app = common::kelve(None).await;
    let id = kelve_server::api::reader::open_at(&app, &dir.display().to_string(), "since main")
        .await
        .unwrap();
    let open = kelve_server::reader::opened(&app, id).await.unwrap();
    let paths = || {
        let mut p: Vec<String> = kelve_server::reader::change(&open)
            .unwrap()
            .files
            .iter()
            .map(|f| f.path.clone())
            .collect();
        p.sort();
        p
    };

    // Everything since it left its base, committed or not, as one change.
    assert_eq!(paths(), ["src/ledger.rs", "src/retry.rs", "src/timeout.rs"]);
    // Read once, it's used again only while it holds: an edit, a file
    // added and a commit each show at once.
    let timeout = || {
        kelve_server::reader::change(&open)
            .unwrap()
            .files
            .iter()
            .find(|f| f.path == "src/timeout.rs")
            .and_then(|f| f.after.clone())
    };
    assert_eq!(timeout().as_deref(), Some("pub fn timeout() {}\n"));
    std::fs::write(
        dir.join("src/timeout.rs"),
        "pub fn timeout() {}\npub fn each() {}\n",
    )
    .unwrap();
    assert!(timeout().is_some_and(|t| t.contains("pub fn each()")));
    std::fs::write(dir.join("src/jitter.rs"), "pub fn jitter() {}\n").unwrap();
    assert_eq!(paths().len(), 4);
    git(&dir, &["add", "."]);
    git(
        &dir,
        &["commit", "-q", "-m", "retry: a timeout on each try"],
    );
    git(&dir, &["rm", "-q", "src/jitter.rs"]);
    git(&dir, &["commit", "-q", "-m", "retry: no jitter yet"]);
    assert_eq!(paths().len(), 3);
    // Outside a git repository there's no work to hand over.
    let elsewhere = common::folder(&[("notes/plan.md", "# Plan\n")]);
    let refused =
        kelve_server::api::reader::open_at(&app, &elsewhere.display().to_string(), "uncommitted")
            .await
            .unwrap_err();
    assert!(
        refused.message.contains("no work to hand over"),
        "{}",
        refused.message
    );

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&elsewhere);
}

#[tokio::test]
async fn a_file_whose_code_a_big_change_didnt_keep_is_read_again_for_its_debrief() {
    let dir = common::folder(&[
        ("src/lib.rs", "pub fn a() {}\n"),
        ("src/b.rs", "pub fn b() {}\n"),
    ]);
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    git(&dir, &["checkout", "-q", "-b", "work"]);
    std::fs::write(dir.join("src/lib.rs"), "pub fn a() { work(); }\n").unwrap();
    std::fs::write(dir.join("src/b.rs"), "pub fn b() {\n    work();\n}\n").unwrap();
    git(&dir, &["commit", "-qam", "The work"]);
    let app = common::kelve(None).await;
    let asked: OpenIn = serde_json::from_value(json!({
        "what": "worktree",
        "path": dir.display().to_string(),
        "base": "main",
        "title": "The work",
        "said": "It works.",
        "agent": "stand-in-agent",
        "debrief": true,
    }))
    .unwrap();
    let opened = open(State(app.clone()), Agent, Json(asked))
        .await
        .unwrap()
        .0;
    let debrief = opened
        .debrief
        .and_then(|d| d.debrief)
        .expect("a debrief asked for");
    // Past the room a handover has, a file is kept with no code.
    {
        let mut conn = app.db.acquire().await.unwrap();
        sqlx::query("update handover_files set text = null, hunks = '[]' where path = 'src/b.rs'")
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    let file = kelve_server::debriefs::diff(&app, debrief, "src/b.rs")
        .await
        .unwrap();
    let lines: Vec<(Option<u32>, &str)> = file
        .lines
        .iter()
        .filter(|l| l.kind != kelve_core::views::DebriefLineKind::Removed)
        .map(|l| (l.n, l.text.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            (Some(1), "pub fn b() {"),
            (Some(2), "    work();"),
            (Some(3), "}")
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn an_agent_doing_jobs_as_they_come_leaves_the_debrief_to_the_one_that_handed_over() {
    use kelve_server::api::agent::{NextIn, next, waiting};
    let dir = common::folder(&[("src/lib.rs", "pub fn a() {}\n")]);
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    git(&dir, &["checkout", "-q", "-b", "work"]);
    std::fs::write(dir.join("src/lib.rs"), "pub fn a() { work(); }\n").unwrap();
    git(&dir, &["commit", "-qam", "The work"]);
    let app = common::kelve(None).await;
    let asked: OpenIn = serde_json::from_value(json!({
        "what": "worktree",
        "path": dir.display().to_string(),
        "base": "main",
        "title": "The work",
        "said": "It works.",
        "agent": "stand-in-agent",
        "debrief": true,
    }))
    .unwrap();
    let opened = open(State(app.clone()), Agent, Json(asked))
        .await
        .unwrap()
        .0;
    while kelve_server::pipeline::run_once(&app)
        .await
        .unwrap()
        .is_some()
    {}
    let next_for = |caller: serde_json::Value| {
        let app = app.clone();
        async move {
            let asked: NextIn = serde_json::from_value(caller).unwrap();
            next(State(app), Agent, Json(asked)).await.unwrap().0
        }
    };
    // `kelve wait` isn't woken for it, and the agent waiting takes nothing.
    let count = waiting(
        State(app.clone()),
        Agent,
        axum::extract::Query(kelve_server::api::agent::WaiterIn {
            waiter: "w1".into(),
        }),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(count["waiting"], 0);
    let taken = next_for(json!({ "agent": "waiting-agent", "asTheyCome": true })).await;
    assert!(taken.is_none(), "{taken:?}");
    // The agent that handed it over takes it, as open told it to.
    let taken = next_for(json!({ "agent": "stand-in-agent", "for": opened.id })).await;
    let job = serde_json::to_value(taken).unwrap();
    assert_eq!(job["kind"], "debrief", "{job}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn an_agent_waiting_for_jobs_is_seen_and_the_page_hears_it_came() {
    let app = common::kelve(None).await;
    let mut events = app.events.subscribe();
    assert!(!app.waiter_here());
    let said = kelve_server::api::me::as_they_come(State(app.clone()), kelve_server::auth::Me)
        .await
        .unwrap()
        .0;
    assert_eq!(said["here"], false);
    // `kelve wait` asks whether jobs wait: it's there, and an open page hears.
    let _ = kelve_server::api::agent::waiting(
        State(app.clone()),
        Agent,
        axum::extract::Query(kelve_server::api::agent::WaiterIn {
            waiter: "w1".into(),
        }),
    )
    .await
    .unwrap();
    assert!(app.waiter_here());
    assert_eq!(
        events.try_recv().ok(),
        Some(kelve_core::views::ServerEvent::Agent)
    );
    let said = kelve_server::api::me::as_they_come(State(app.clone()), kelve_server::auth::Me)
        .await
        .unwrap()
        .0;
    assert_eq!(said["here"], true);
    // Asking again says nothing new.
    let _ = kelve_server::api::agent::waiting(
        State(app.clone()),
        Agent,
        axum::extract::Query(kelve_server::api::agent::WaiterIn {
            waiter: "w1".into(),
        }),
    )
    .await
    .unwrap();
    assert!(events.try_recv().is_err());
    // Another session's kelve wait is told one waits already, and isn't counted.
    let other = kelve_server::api::agent::waiting(
        State(app.clone()),
        Agent,
        axum::extract::Query(kelve_server::api::agent::WaiterIn {
            waiter: "w2".into(),
        }),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(other["another"], true);
}

#[tokio::test]
async fn a_session_doing_a_job_it_took_as_it_stopped_waiting_still_counts() {
    let app = common::kelve(None).await;
    let mut conn = app.db.acquire().await.unwrap();
    kelve_store::asks::add(
        &mut conn,
        &kelve_store::asks::New {
            key: "research:1".into(),
            kind: "research".into(),
            about: "Looking into a question".into(),
            opened: None,
            material: "{}".into(),
            schema: "{}".into(),
            resume_kind: String::new(),
            resume_key: None,
            resume_payload: "{}".into(),
            priority: 0,
            follows: None,
        },
    )
    .await
    .unwrap();
    drop(conn);
    // Nothing taken: only `kelve wait` asking says it's there.
    assert!(!kelve_server::api::me::doing_one(&app).await.unwrap());
    assert!(app.waiter_seen("w1"));
    assert!(!kelve_server::api::me::doing_one(&app).await.unwrap());
    // It takes the job, and `kelve wait` stops asking while it does it:
    // still there, so a question asked says "in a moment", not "next time".
    let mut conn = app.db.acquire().await.unwrap();
    assert!(
        kelve_store::asks::take(&mut conn, "claude-code")
            .await
            .unwrap()
            .is_some()
    );
    drop(conn);
    assert!(kelve_server::api::me::doing_one(&app).await.unwrap());
}

#[tokio::test]
async fn a_session_handing_over_is_told_to_wait_for_jobs_while_none_does() {
    let (dir, app, _) = handed_over().await;
    let hand_over = |agent: &str| {
        serde_json::from_value::<OpenIn>(json!({
            "what": "worktree",
            "path": dir.display().to_string(),
            "base": "main",
            "title": "The work",
            "said": "It works.",
            "agent": agent,
        }))
        .unwrap()
    };
    // Claude Code, with no session waiting: told to.
    let o = open(State(app.clone()), Agent, Json(hand_over("claude-code")))
        .await
        .unwrap()
        .0;
    assert!(o.wait);
    // An agent a finished background command doesn't wake: not.
    let o = open(State(app.clone()), Agent, Json(hand_over("codex")))
        .await
        .unwrap()
        .0;
    assert!(!o.wait);
    // Another session waits already: not.
    assert!(app.waiter_seen("elsewhere"));
    let o = open(State(app.clone()), Agent, Json(hand_over("claude-code")))
        .await
        .unwrap()
        .0;
    assert!(!o.wait);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn with_the_setting_off_no_session_is_told_to_wait() {
    let (dir, app, _) = handed_over().await;
    app.update_settings(|s| {
        s.jobs_in_sessions = false;
        Ok(())
    })
    .await
    .unwrap();
    let asked: OpenIn = serde_json::from_value(json!({
        "what": "worktree",
        "path": dir.display().to_string(),
        "base": "main",
        "title": "The work",
        "said": "It works.",
        "agent": "claude-code",
    }))
    .unwrap();
    let o = open(State(app.clone()), Agent, Json(asked))
        .await
        .unwrap()
        .0;
    assert!(!o.wait);
    let _ = std::fs::remove_dir_all(&dir);
}
