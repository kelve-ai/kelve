//! Work shown as it's done: kelve's hook has the agent show its work as its
//! turn ends, when it edited files since it last handed it over, once for
//! each piece of work; never when it commits, pushes or opens a pull
//! request.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::Path;

use axum::Json;
use axum::extract::State;
use kelve_core::hook::{Agent, Handover, moment};
use kelve_server::auth::Agent as AgentCaller;
use kelve_server::handoff::done;
use kelve_server::moment::{MomentIn, moment as server_moment};
use serde_json::json;

/// The work a command hands over, as kelve's hook reads it after Claude
/// Code ran it in `cwd`.
fn handed(cwd: &str, command: &str) -> Option<Handover> {
    let event = json!({ "session_id": "s", "cwd": cwd, "tool_name": "Bash", "tool_input": { "command": command }, "tool_response": { "stdout": "", "stderr": "" } });
    moment(Agent::Claude, "PostToolUse", &event)?.handover
}

fn git(dir: &Path, args: &[&str], date: Option<&str>) {
    let mut cmd = std::process::Command::new("git");
    cmd.args([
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
    .env("GIT_CONFIG_NOSYSTEM", "1");
    if let Some(d) = date {
        cmd.env("GIT_COMMITTER_DATE", d).env("GIT_AUTHOR_DATE", d);
    }
    let ran = cmd.output().unwrap();
    assert!(
        ran.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

#[tokio::test]
async fn a_commit_never_asks_for_a_hand_over() {
    let main = common::folder(&[("src/retry.rs", "pub fn again() {}\n")]);
    git(&main, &["init", "-q", "-b", "main"], None);
    git(&main, &["add", "."], None);
    git(&main, &["commit", "-q", "-m", "Start"], None);
    let wt = main.with_file_name(format!(
        "{}-fix",
        main.file_name().unwrap().to_string_lossy()
    ));
    // Beside it, by a path from it: git can't make folders under Windows's
    // `\\?\` form of a path.
    let beside = format!("../{}", wt.file_name().unwrap().to_string_lossy());
    git(
        &main,
        &["worktree", "add", "-q", "-b", "fix", &beside],
        None,
    );
    std::fs::write(wt.join("src/retry.rs"), "pub fn again() { wait(); }\n").unwrap();
    git(&wt, &["commit", "-qam", "Wait between tries"], None);
    let app = common::kelve(None).await;
    let wt_s = wt.display().to_string();
    let main_s = main.display().to_string();

    // Committed, pushed and put up for review, not handed over: kelve's
    // hook says nothing of handing over. That's said once, as the turn
    // ends, for work with something new.
    for command in [
        "git -c user.name='Ada Lovelace' commit -qam 'Wait between tries' && git log -1",
        "git push -u origin fix 2>&1 | tail -3; echo pushed",
        "gh pr create --head fix --fill",
    ] {
        let handover = handed(&wt_s, command).or_else(|| handed(&main_s, command));
        assert!(handover.is_some(), "{command}");
        let out = server_moment(
            State(app.clone()),
            AgentCaller,
            Json(MomentIn {
                what: "ran".into(),
                session: "s".into(),
                cwd: wt_s.clone(),
                handover,
                ..MomentIn::default()
            }),
        )
        .await
        .unwrap()
        .0;
        assert!(
            !out.text.contains("hand your work over"),
            "{command}: {}",
            out.text
        );
    }
    // Not handing anything over: nothing.
    assert_eq!(handed(&wt_s, "cargo test"), None);

    let _ = std::fs::remove_dir_all(&wt);
    let _ = std::fs::remove_dir_all(&main);
}

#[tokio::test]
async fn finished_work_is_asked_for_once_a_piece_and_the_same_thing_is_brought_up_to_date() {
    let dir = common::folder(&[("src/retry.rs", "pub fn again() {}\n")]);
    git(&dir, &["init", "-q", "-b", "main"], None);
    git(&dir, &["add", "."], None);
    git(&dir, &["commit", "-q", "-m", "Start"], None);
    git(&dir, &["checkout", "-q", "-b", "fix"], None);
    let app = common::kelve(None).await;
    let dir_s = dir.display().to_string();
    let edit = |s: &'static str| {
        let (app, dir_s) = (app.clone(), dir_s.clone());
        async move {
            let mut conn = app.db.acquire().await.unwrap();
            kelve_store::moments::touch(&mut conn, s, &dir_s, "src/retry.rs", true)
                .await
                .unwrap();
        }
    };

    // A turn that only read gives nothing to show.
    {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::moments::touch(&mut conn, "s", &dir_s, "src/retry.rs", false)
            .await
            .unwrap();
    }
    assert_eq!(done(&app, "s").await.unwrap(), "");

    // It edits, and its turn ends: it's asked to hand the work over if it's
    // finished, the same thing each time, and asked once.
    std::fs::write(dir.join("src/retry.rs"), "pub fn again() { wait(); }\n").unwrap();
    edit("s").await;
    let said = done(&app, "s").await.unwrap();
    assert!(
        said.contains("If you've finished what the person asked"),
        "{said}"
    );
    assert!(said.contains("hand_over tool, once: the branch it'll merge into as base"));
    assert!(said.contains("If you haven't finished, say so in a line"));
    assert_eq!(done(&app, "s").await.unwrap(), "", "once");
    // It said it isn't finished, and works on: more edits, more turns, and
    // nothing more till it hands this work over.
    for _ in 0..3 {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        edit("s").await;
        assert_eq!(
            done(&app, "s").await.unwrap(),
            "",
            "once for the piece of work"
        );
    }

    // It hands it over, then commits: nothing new since, so it isn't asked
    // again.
    {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::reader::open(&mut conn, "change", &dir_s, "", "since main", "Retries")
            .await
            .unwrap();
    }
    git(&dir, &["commit", "-qam", "Wait between tries"], None);
    assert_eq!(done(&app, "s").await.unwrap(), "", "nothing new since");

    // Edited again after it was handed over: a new piece of work, asked
    // about once, handed over as the same thing.
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    std::fs::write(
        dir.join("src/retry.rs"),
        "pub fn again() { wait(); cap(); }\n",
    )
    .unwrap();
    edit("s").await;
    assert!(
        done(&app, "s")
            .await
            .unwrap()
            .contains("brings the same work up to date")
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn later_edits_elsewhere_dont_bring_the_reminder_back() {
    // One session works in two folders: its own, and another worktree a
    // subagent of it edits in.
    let dirs: Vec<_> = (0..2)
        .map(|_| {
            let dir = common::folder(&[("src/retry.rs", "pub fn again() {}\n")]);
            git(&dir, &["init", "-q", "-b", "main"], None);
            git(&dir, &["add", "."], None);
            git(&dir, &["commit", "-q", "-m", "Start"], None);
            dir
        })
        .collect();
    let (own, other) = (dirs[0].display().to_string(), dirs[1].display().to_string());
    let app = common::kelve(None).await;
    let edit = |root: &str| {
        let (app, root) = (app.clone(), root.to_string());
        async move {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            let mut conn = app.db.acquire().await.unwrap();
            kelve_store::moments::touch(&mut conn, "many", &root, "src/retry.rs", true)
                .await
                .unwrap();
        }
    };
    let asked = "If you haven't finished, say so in a line";

    // It edits its own folder, and is asked once.
    edit(&own).await;
    assert!(done(&app, "many").await.unwrap().contains(asked));
    assert_eq!(done(&app, "many").await.unwrap(), "");

    // Its subagent edits the other worktree: another piece of work, asked
    // about once.
    edit(&other).await;
    assert!(done(&app, "many").await.unwrap().contains(asked));

    // Back and forth, turn after turn: neither is asked about again.
    for _ in 0..3 {
        for root in [&own, &other] {
            edit(root).await;
            assert_eq!(done(&app, "many").await.unwrap(), "", "{root}");
        }
    }

    // It hands its own folder's work over, and edits there again: a new
    // piece of work, asked about once. The other's is still the same piece.
    {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::reader::open(&mut conn, "change", &own, "", "since main", "Retries")
            .await
            .unwrap();
    }
    edit(&other).await;
    assert_eq!(done(&app, "many").await.unwrap(), "");
    edit(&own).await;
    assert!(done(&app, "many").await.unwrap().contains(asked));
    edit(&other).await;
    assert_eq!(done(&app, "many").await.unwrap(), "");
    edit(&own).await;
    assert_eq!(done(&app, "many").await.unwrap(), "");

    for dir in dirs {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[tokio::test]
async fn work_outside_a_repository_has_nothing_to_hand_over() {
    use axum::Json;
    use axum::extract::State;
    use kelve_server::api::agent::{OpenIn, open};
    use kelve_server::auth::Agent;

    let dir = common::folder(&[
        ("notes/plan.md", "# Plan\n"),
        ("src/retry.py", "def again(): pass\n"),
    ]);
    let dir = std::fs::canonicalize(&dir).unwrap();
    let dir_s = dir.display().to_string();
    let app = common::kelve(None).await;
    {
        // A folder the hook met the agent in, outside any repository.
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::moments::touch(&mut conn, "t", &dir_s, "src/retry.py", true)
            .await
            .unwrap();
    }

    // Its turn ends: it isn't told to hand anything over.
    assert_eq!(done(&app, "t").await.unwrap(), "");

    // Asked to, kelve takes neither its files nor the folder.
    for asked in [
        json!({ "what": "files", "paths": [dir.join("src/retry.py").display().to_string()], "agent": "stand-in-agent" }),
        json!({ "what": "worktree", "path": dir_s, "agent": "stand-in-agent" }),
    ] {
        let asked: OpenIn = serde_json::from_value(asked).unwrap();
        assert!(open(State(app.clone()), Agent, Json(asked)).await.is_err());
    }
    let opened = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::reader::lately(&mut conn, 5).await.unwrap()
    };
    assert!(opened.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn what_another_agent_writes_around_a_worktree_isnt_this_ones_work() {
    use axum::Json;
    use axum::extract::State;
    use kelve_server::auth::Agent;
    use kelve_server::moment::MomentIn;

    let main = common::folder(&[("README.md", "# Ledger\n")]);
    let main = std::fs::canonicalize(&main).unwrap();
    git(&main, &["init", "-q", "-b", "main"], None);
    git(&main, &["add", "."], None);
    git(&main, &["commit", "-q", "-m", "Start"], None);
    // A worktree inside the project, as agents' apps make them.
    git(
        &main,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "fix",
            ".claude/worktrees/fix",
        ],
        None,
    );
    let wt = main.join(".claude/worktrees/fix");
    let (main_s, wt_s) = (main.display().to_string(), wt.display().to_string());
    let app = common::kelve(None).await;
    {
        // Work was handed over from the whole project.
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::reader::open(&mut conn, "change", &main_s, "", "uncommitted", "main")
            .await
            .unwrap();
    }
    let say = |what: &str, command: &str| {
        let m = MomentIn {
            what: what.into(),
            session: "w".into(),
            cwd: wt_s.clone(),
            command: Some(command.into()),
            ..MomentIn::default()
        };
        let app = app.clone();
        async move {
            kelve_server::moment::moment(State(app), Agent, Json(m))
                .await
                .unwrap()
                .0
                .text
        }
    };
    let pause = || tokio::time::sleep(std::time::Duration::from_millis(20));

    // Another agent edits the project's README while this one, in the
    // worktree, runs a command: it isn't this agent's, so nothing to hand over.
    say("prompt", "").await;
    pause().await;
    std::fs::write(main.join("README.md"), "# Ledger\n\nRetries.\n").unwrap();
    say("ran", "cargo test").await;
    assert_eq!(say("end", "").await, "");

    // What it writes in its own worktree is.
    pause().await;
    std::fs::write(wt.join("README.md"), "# Ledger\n\nWaits between tries.\n").unwrap();
    say("ran", "cat > README.md <<'EOF'").await;
    let said = say("end", "").await;
    assert!(said.contains("hand your work over now"), "{said}");

    let _ = std::fs::remove_dir_all(&main);
}
