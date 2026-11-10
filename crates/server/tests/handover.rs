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
async fn an_agents_merge_of_work_done_elsewhere_is_never_the_persons() {
    let (dir, app, handover) = handed_over().await;
    // Another session's branch, from what was handed over, merged in after:
    // the merge, and what it brought, are other work, not the person's edits.
    git(&dir, &["checkout", "-q", "-b", "stream"]);
    std::fs::write(dir.join("src/b.rs"), "pub fn b() { from_a_stream(); }\n").unwrap();
    git(&dir, &["commit", "-qam", "A stream's work"]);
    git(&dir, &["checkout", "-q", "work"]);
    git(&dir, &["merge", "-q", "--no-ff", "--no-edit", "stream"]);
    a_moment().await;
    at(&app, seen("prompt", &dir, None)).await;
    assert!(edits(&app, handover).await.is_empty());
    // What the person then commits on the line they work on is still theirs.
    std::fs::write(dir.join("src/lib.rs"), "pub fn a() { theirs(); }\n").unwrap();
    git(&dir, &["commit", "-qam", "Mine"]);
    a_moment().await;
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
    // `kelve wait` isn't woken for it, and the jobs session takes nothing:
    // saying it's doing jobs as they come, or, as an older session's tools
    // can't, naming nothing it's doing them for.
    let count = waiting(
        State(app.clone()),
        Agent,
        axum::extract::Query(jobs_session("waiting-agent", "/w/jobs")),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(count["waiting"], 0);
    let taken = next_for(json!({ "agent": "waiting-agent", "asTheyCome": true })).await;
    assert!(taken.is_none(), "{taken:?}");
    let taken = next_for(json!({ "agent": "waiting-agent" })).await;
    assert!(taken.is_none(), "{taken:?}");
    // The agent that handed it over takes it, as open told it to.
    let taken = next_for(json!({ "agent": "stand-in-agent", "for": opened.id })).await;
    let job = serde_json::to_value(taken).unwrap();
    assert_eq!(job["kind"], "debrief", "{job}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Who `kelve wait` says is asking: an agent, in a folder.
fn jobs_session(agent: &str, folder: &str) -> kelve_server::api::agent::WaiterIn {
    kelve_server::api::agent::WaiterIn {
        agent: agent.into(),
        model: Some("stand-in-model".into()),
        folder: folder.into(),
        ..Default::default()
    }
}

/// A job kept for the agent, of a kind.
fn job_of(key: &str, kind: &str) -> kelve_store::asks::New {
    kelve_store::asks::New {
        key: key.into(),
        kind: kind.into(),
        about: format!("About {key}"),
        opened: None,
        material: "{}".into(),
        schema: "{}".into(),
        resume_kind: "none".into(),
        resume_key: None,
        resume_payload: "{}".into(),
        priority: 2,
        follows: None,
    }
}

#[tokio::test]
async fn kelves_jobs_session_is_seen_the_page_hears_it_came_and_a_newer_takes_its_place() {
    let app = common::kelve(None).await;
    let mut events = app.events.subscribe();
    assert!(!app.jobs_session_here());
    let said = kelve_server::api::me::as_they_come(State(app.clone()), kelve_server::auth::Me)
        .await
        .0;
    assert_eq!(said["here"], false);
    let ask = |agent: &str, folder: &str| {
        let app = app.clone();
        let who = jobs_session(agent, folder);
        async move {
            kelve_server::api::agent::waiting(State(app), Agent, axum::extract::Query(who))
                .await
                .unwrap()
                .0
        }
    };
    // `kelve wait` asks whether jobs wait: it's kelve's jobs session, and an
    // open page hears.
    ask("claude-code", "/w/one").await;
    assert!(app.jobs_session_here());
    assert_eq!(
        events.try_recv().ok(),
        Some(kelve_core::views::ServerEvent::Agent)
    );
    let said = kelve_server::api::me::as_they_come(State(app.clone()), kelve_server::auth::Me)
        .await
        .0;
    assert_eq!(said["here"], true);
    // Asking again, as each `kelve wait` ends and is run again, is the same
    // session, and says nothing new.
    ask("claude-code", "/w/one").await;
    assert!(events.try_recv().is_err());
    // A session the person starts later is kelve's jobs session now; the one
    // before is told so when it asks again.
    assert_ne!(ask("codex", "/w/two").await["another"], true);
    assert_eq!(ask("claude-code", "/w/one").await["another"], true);
    let session = app.jobs_session().unwrap();
    assert_eq!(
        (session.agent.as_str(), session.folder.as_str()),
        ("codex", "/w/two")
    );
}

#[tokio::test]
async fn the_jobs_session_shows_what_its_doing_and_what_it_did_today() {
    use kelve_server::agent::{self, Caller};
    let app = common::kelve(None).await;
    let view = |app: Shared| async move {
        kelve_server::api::me::jobs_session(State(app), kelve_server::auth::Me)
            .await
            .unwrap()
            .0
    };
    let none = view(app.clone()).await;
    assert!(!none.active && none.agent.is_none() && none.today.is_empty());
    {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::asks::add(
            &mut conn,
            &kelve_store::asks::New {
                priority: 3,
                ..job_of("check", "signal")
            },
        )
        .await
        .unwrap();
        kelve_store::asks::add(&mut conn, &job_of("learn", "learn"))
            .await
            .unwrap();
    }
    let _ = kelve_server::api::agent::waiting(
        State(app.clone()),
        Agent,
        axum::extract::Query(jobs_session("claude-code", "/w/kelve-jobs")),
    )
    .await
    .unwrap();
    // Learning comes before the check, wanted sooner, though asked for
    // after it. The session sets it aside, then takes the check.
    let caller = Caller {
        agent: "claude-code".into(),
        as_they_come: true,
        ..common::caller()
    };
    let learn = agent::next(&app, &caller).await.unwrap().unwrap();
    assert_eq!(learn.kind, "learn");
    let why = "It needs the person's words, which aren't here.";
    agent::set_aside(&app, &caller, learn.job, why)
        .await
        .unwrap();
    let check = agent::next(&app, &caller).await.unwrap().unwrap();
    assert_eq!(check.kind, "signal");
    let seen = view(app.clone()).await;
    assert!(seen.active);
    assert_eq!(seen.agent.as_deref(), Some("claude-code"));
    assert_eq!(seen.model.as_deref(), Some("stand-in-model"));
    assert_eq!(seen.folder.as_deref(), Some("kelve-jobs"));
    let now = seen.now.expect("doing the check");
    assert_eq!(
        (now.job, now.came),
        (check.job, kelve_core::views::JobCame::Doing)
    );
    assert_eq!(seen.today.len(), 1);
    assert_eq!(seen.today[0].came, kelve_core::views::JobCame::SetAside);
    assert_eq!(seen.today[0].why.as_deref(), Some(why));
    // Set aside, it waits for another agent, not this session, which is
    // told why.
    assert_eq!(seen.waiting, 0);
    let other = Caller {
        agent: "codex".into(),
        session: Some("another".into()),
        ..common::caller()
    };
    assert!(
        agent::set_aside(&app, &other, check.job, " ")
            .await
            .is_err(),
        "why is asked for"
    );
    let again = agent::next(&app, &other).await.unwrap().unwrap();
    assert_eq!(again.job, learn.job);
    assert_eq!(again.set_aside.as_deref(), Some(why));
    // A kind kelve has no job of is turned away.
    let lunch = Caller {
        kind: Some("lunch".into()),
        ..other
    };
    assert!(agent::next(&app, &lunch).await.is_err());
}

#[tokio::test]
async fn with_jobs_waiting_and_no_jobs_session_the_agent_handing_over_says_how_to_start_one_once_a_day()
 {
    let (dir, app, _) = handed_over().await;
    {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::asks::add(&mut conn, &job_of("learn", "learn"))
            .await
            .unwrap();
    }
    let hand_over = || {
        serde_json::from_value::<OpenIn>(json!({
            "what": "worktree",
            "path": dir.display().to_string(),
            "base": "main",
            "title": "The work",
            "said": "It works.",
            "agent": "claude-code",
        }))
        .unwrap()
    };
    let o = open(State(app.clone()), Agent, Json(hand_over()))
        .await
        .unwrap()
        .0;
    assert!(o.jobs_waiting.is_some_and(|n| n >= 1), "{o:?}");
    // Once a day.
    let o = open(State(app.clone()), Agent, Json(hand_over()))
        .await
        .unwrap()
        .0;
    assert_eq!(o.jobs_waiting, None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn with_a_jobs_session_doing_them_no_one_is_told_how_to_start_one() {
    let (dir, app, _) = handed_over().await;
    {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::asks::add(&mut conn, &job_of("learn", "learn"))
            .await
            .unwrap();
    }
    let _ = kelve_server::api::agent::waiting(
        State(app.clone()),
        Agent,
        axum::extract::Query(jobs_session("claude-code", "/w/jobs")),
    )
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
    assert_eq!(o.jobs_waiting, None);
    let _ = std::fs::remove_dir_all(&dir);
}
