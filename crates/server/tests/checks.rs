//! Checking a part on the person's past work, as rebuilt in round two
//! (research/checks-design-round-two.md): a signal from the jobs session,
//! runs kelve prepares in its own folder and starts itself, each inside its
//! agent's sandbox, with the person's yes at setup, the verdict in code, the
//! blind judge, harm guards, and a part that changed nothing twice no longer
//! sent. The person's agent is a stand-in on the runs' PATH, never a real
//! one: a script that does what their own agent would, reading their skills
//! from its skills folder, where kelve links them, and the project's from
//! the run's copy, and writes a change and a transcript. While a part is
//! checked, neither run reads it from the person's skills; only the run with
//! it reads it, in its copy.

// The stand-in is a shell script standing in for Claude Code, whose sandbox
// doesn't run on Windows: there kelve starts none of its runs
// (`core::skills::runs::runnable`, tested in core).
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::{Path, PathBuf};

use axum::Json;
use axum::extract::{Path as UrlPath, State};
use kelve_core::views::{CheckStage, CheckVerdict, PartCheck, SkillView};
use kelve_server::agent::{self, Caller, HandedIn};
use kelve_server::api::skills::{self, CheckIn};
use kelve_server::auth::Me;
use kelve_server::state::Shared;
use kelve_store::checks::{self as past, NewTask};
use serde_json::{Value, json};

const RUST: &str = "---
name: rust
description: How Sam wants Rust written. Use when reading, writing or reviewing Rust.
---

# Rust

Rust that fails clearly and reads plainly, in any project.

## How you like it

### Errors are one enum, with a message for each
A string passed around loses what went wrong.

### Bad arguments exit 1, the tool's own failures exit 2
So scripts can tell \"you called it wrong\" from \"it broke\".

## Watch out for

### Never unwrap outside tests
Return the error instead.
";

fn git(dir: &Path, args: &[&str]) -> String {
    let ran = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}");
    String::from_utf8_lossy(&ran.stdout).trim().to_string()
}

fn log(app: &Shared) -> PathBuf {
    common::stand_in_log(app)
}

async fn kelve() -> common::Checking {
    common::kelve_checking().await
}

async fn with_rust() -> common::Checking {
    with_skill(RUST).await
}

/// A kelve with the Rust skill, whose parts are checked as each test asks:
/// checks run by themselves for new and changed parts, so the others are
/// taken as checked at their text already.
async fn with_skill(text: &str) -> common::Checking {
    let app = kelve().await;
    app.update_settings(|s| {
        s.checks = kelve_core::views::ChecksWhen::Never;
        Ok(())
    })
    .await
    .unwrap();
    kelve_server::skills_home::write(&app.config.skills_dir, "rust", text).unwrap();
    // The person's skills in their agent's own skills folder, as setup links them.
    kelve_server::agent_loop::links::link(
        kelve_core::hook::Agent::Claude,
        &app.config.agents_home,
        &app.config.claude_dir,
        &app.config.skills_dir,
    )
    .unwrap();
    one(&app).await;
    let mut conn = app.db.acquire().await.unwrap();
    sqlx::query("update parts set tried = body_hash")
        .execute(&mut *conn)
        .await
        .unwrap();
    drop(conn);
    app.update_settings(|s| {
        s.checks = kelve_core::views::ChecksWhen::WhenFree;
        Ok(())
    })
    .await
    .unwrap();
    app
}

/// `n` past tasks in one project, each making one file's errors an enum,
/// as the person kept it: the repo.
async fn past_tasks(app: &Shared, n: usize) -> std::path::PathBuf {
    let root = common::folder(&[("README.md", "fetch\n")]);
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "start"]);
    for i in 0..n {
        let file = format!("src/fetch_{i}.rs");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(
            root.join(&file),
            "pub fn fetch() -> Result<String, String> { todo!() }\n",
        )
        .unwrap();
        git(&root, &["add", "."]);
        git(&root, &["commit", "-q", "-m", &format!("fetch {i}")]);
        let start = git(&root, &["rev-parse", "HEAD"]);
        std::fs::write(
            root.join(&file),
            "pub enum FetchError { Timeout }\npub fn fetch() -> Result<String, FetchError> { todo!() }\n",
        )
        .unwrap();
        git(
            &root,
            &[
                "commit",
                "-q",
                "-am",
                &format!("errors {i}\n\nOne enum, FetchError."),
            ],
        );
        let kept = git(&root, &["rev-parse", "HEAD"]);
        let mut conn = app.db.acquire().await.unwrap();
        past::add_task(
            &mut conn,
            &NewTask {
                request: &format!("Make fetch {i}'s errors say what went wrong."),
                root: root.to_str().unwrap(),
                start: &start,
                kept: Some(&kept),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    }
    root
}

async fn one(app: &Shared) -> SkillView {
    skills::one(State(app.clone()), Me, UrlPath("rust".into()))
        .await
        .unwrap()
        .0
}

fn part<'a>(view: &'a SkillView, heading: &str) -> &'a kelve_core::views::SkillPartView {
    view.sections
        .iter()
        .flat_map(|s| s.parts.iter())
        .find(|p| p.heading.starts_with(heading))
        .unwrap()
}

async fn check(app: &Shared, heading: &str) -> Result<(), String> {
    let key = part(&one(app).await, heading).key.clone();
    skills::check(
        State(app.clone()),
        Me,
        UrlPath("rust".into()),
        Json(CheckIn { keys: vec![key] }),
    )
    .await
    .map(|_| ())
    .map_err(|e| e.message)
}

fn caller() -> Caller {
    Caller {
        agent: "claude".into(),
        ..Default::default()
    }
}

/// One run, as the stand-in noted it: the person's own skills as it read
/// them, the skills it read from its copy of the project, by name, the spec
/// kelve wrote beside it, and what it was asked.
#[derive(Debug, Clone, Default)]
struct RunSeen {
    run: String,
    personal: String,
    project: Vec<String>,
    spec: Value,
    prompt: String,
    git: bool,
}

/// What came of kelve's checks: the jobs the jobs session was given, the
/// checks kelve ran by kind, each run the stand-in did, and how many times
/// it judged.
#[derive(Debug, Default)]
struct Seen {
    kinds: Vec<String>,
    checks: Vec<String>,
    runs: Vec<RunSeen>,
    judged: usize,
    judge_prompts: Vec<String>,
}

impl Seen {
    /// Each pair's runs, with the part then without, check by check.
    fn pairs(&self, checks: &[(Option<String>, Option<String>)]) -> Vec<(RunSeen, RunSeen)> {
        let by = |name: &Option<String>| {
            name.as_ref()
                .and_then(|n| self.runs.iter().find(|r| &r.run == n))
                .cloned()
        };
        checks
            .iter()
            .filter_map(|(w, wo)| Some((by(w)?, by(wo)?)))
            .collect()
    }
}

/// Waits for kelve's check runs to end, at most a minute.
async fn runs_ended(app: &Shared) {
    for _ in 0..3000 {
        if !app.runner.any() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("kelve's check runs never ended");
}

/// Waits till kelve's folder for runs is gone: with no part being checked,
/// kelve keeps nothing of its runs, no base, build or cloned cache.
async fn cleared(app: &Shared) {
    let runs = kelve_server::check_runs::dir(app);
    for _ in 0..500 {
        if !runs.exists() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!(
        "kelve left its runs: {:?}",
        std::fs::read_dir(&runs).map(|d| d.count())
    );
}

/// Does kelve's checks as they come: kelve's own background work and the
/// runs it starts, with the stand-in agent as `mode` and the judge as
/// `judge` says, and the jobs session's jobs, the signal it's told and a
/// drafted answer to any question, until there are none.
async fn checks(app: &Shared, signal: Value, mode: &str, judge: &str) -> Seen {
    for e in std::fs::read_dir(log(app)).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("run-") {
            std::fs::remove_dir_all(e.path()).unwrap();
        } else if name.starts_with("judge-") {
            std::fs::remove_file(e.path()).unwrap();
        }
    }
    std::fs::write(log(app).join("mode"), mode).unwrap();
    std::fs::write(log(app).join("judge"), judge).unwrap();
    let mut seen = Seen::default();
    let mut idle = 0;
    for _ in 0..400 {
        common::jobs(app).await;
        let going = app.runner.any();
        runs_ended(app).await;
        let Some(job) = agent::next(app, &caller()).await.unwrap() else {
            if going {
                idle = 0;
                continue;
            }
            idle += 1;
            if idle < 3 {
                continue;
            }
            return finish(app, seen).await;
        };
        idle = 0;
        seen.kinds.push(job.kind.clone());
        let answer = match job.kind.as_str() {
            "signal" => json!({ "signal": signal, "why": "The enum is what the part asks for." }),
            // The one question under a part a check found changed nothing,
            // or that wasn't followed: its answer drafted.
            "question" => {
                json!({ "draft": "Only where the error reaches someone who reads it." })
            }
            other => panic!("a job kelve didn't ask for: {other}"),
        };
        let handed = agent::hand_in(app, &caller(), job.job, answer)
            .await
            .unwrap();
        assert_eq!(handed, HandedIn::Yes, "{}", job.about);
    }
    panic!("the checks never ended");
}

/// What the stand-in noted, and the checks kelve ran.
async fn finish(app: &Shared, mut seen: Seen) -> Seen {
    let mut conn = app.db.acquire().await.unwrap();
    seen.checks = sqlx::query_scalar("select kind from checks where state = 'done' order by id")
        .fetch_all(&mut *conn)
        .await
        .unwrap();
    drop(conn);
    let mut runs = Vec::new();
    let mut judges = Vec::new();
    for e in std::fs::read_dir(log(app)).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if let Some(run) = name.strip_prefix("run-") {
            let read = |f: &str| std::fs::read_to_string(e.path().join(f)).unwrap_or_default();
            runs.push(RunSeen {
                run: run.to_string(),
                personal: read("personal.txt"),
                project: read("project.txt").lines().map(str::to_string).collect(),
                spec: serde_json::from_str(&read("spec.json")).unwrap_or(Value::Null),
                prompt: read("prompt.txt"),
                git: !read("git.txt").is_empty(),
            });
        } else if name.starts_with("judge-") {
            judges.push(std::fs::read_to_string(e.path()).unwrap());
        }
    }
    runs.sort_by(|a, b| a.run.cmp(&b.run));
    seen.runs = runs;
    seen.judged = judges.len();
    seen.judge_prompts = judges;
    seen
}

/// Each check's runs, by name, the earliest first: with the part, then
/// without.
async fn named(app: &Shared) -> Vec<(Option<String>, Option<String>)> {
    let mut conn = app.db.acquire().await.unwrap();
    sqlx::query_as("select with_run, without_run from checks order by id")
        .fetch_all(&mut *conn)
        .await
        .unwrap()
}

/// Home's top line for what a check found: what comes before it is put off,
/// as opening it would.
async fn home_result(app: &Shared) -> kelve_core::views::HomeNext {
    for _ in 0..10 {
        let next = kelve_server::home::view(app)
            .await
            .unwrap()
            .next
            .expect("a top line");
        if next.id.starts_with("result:") {
            return next;
        }
        kelve_server::home::put_off(app, &next.id).await.unwrap();
    }
    panic!("home never told what the check found")
}

fn the_enum() -> Value {
    json!({ "kind": "adds", "pattern": "pub enum \\w*Error", "files": [".rs"] })
}

#[tokio::test]
async fn a_part_that_changes_what_the_agent_does_is_found_on_four_relevant_tasks_and_stops() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    check(&app, "Errors are one enum").await.unwrap();
    assert_eq!(
        part(&one(&app).await, "Errors are one enum").check,
        PartCheck::Waiting
    );
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    // The jobs session gives the signal; kelve runs a pair at a time,
    // stopping at four wins: not all six tasks.
    assert_eq!(seen.kinds, ["signal"]);
    assert_eq!(seen.checks, ["pair", "pair", "pair", "pair"]);

    let view = one(&app).await;
    let errors = part(&view, "Errors are one enum");
    assert_eq!(errors.check, PartCheck::Works);
    let v = errors.verdict.clone().unwrap();
    assert_eq!(v.verdict, CheckVerdict::Changes);
    assert_eq!(v.words, "Changes what your agent does");
    assert_eq!(
        v.line,
        "Your agent did it with the part and not without it, on 4 of 4 past tasks."
    );
    assert_eq!(
        v.used.as_deref(),
        Some("It loaded the skill in every run with it (4).")
    );
    assert_eq!(v.partial, None);
    assert!(errors.sent);
    assert!(errors.id.is_some(), "home links to it by its number");
    assert_eq!(view.running, None);
    // kelve said as each run started and ended.
    let mut conn = app.db.acquire().await.unwrap();
    let went: Vec<(i64, i64)> = sqlx::query_as("select runs_started, runs_done from checks")
        .fetch_all(&mut *conn)
        .await
        .unwrap();
    drop(conn);
    assert!(went.iter().all(|w| *w == (2, 2)), "{went:?}");

    // With the verdict in and no part being checked, kelve's folder for
    // runs is gone, every base with it; and it was in the test's own data.
    let runs = kelve_server::check_runs::dir(&app);
    assert!(!runs.exists());
    assert_eq!(runs, app.config.data.join("runs"));

    // Every run was prepared in kelve's own folder, the copy at the task's
    // start made a repository of one commit, started by kelve from its own
    // script inside Claude Code's own sandbox, and taken away once read.
    assert_eq!(seen.runs.len(), 8);
    for r in &seen.runs {
        let spec = &r.spec;
        let folder = spec["folder"].as_str().unwrap();
        assert!(folder.starts_with(runs.to_str().unwrap()));
        assert!(!Path::new(folder).exists(), "taken away");
        assert_eq!(spec["command"], format!("{folder}/run.sh"));
        assert_eq!(spec["sandbox"]["by"], "Claude Code’s sandbox");
        assert_eq!(spec["isolation"]["repo"], "single-commit");
        assert!(r.git, "its copy is a repository");
        // The person's own agent as it is: no temporary home, nothing carried.
        assert_eq!(spec["isolation"]["agent"], "yours");
        assert!(spec.get("home").is_none());
        assert!(r.prompt.starts_with("Make fetch "), "{}", r.prompt);
    }
    // While it was checked, neither run read the part in the person's own
    // skills, which kept their other parts; only the run with it read it,
    // in its copy, as a skill of its own.
    for r in &seen.runs {
        assert!(
            !r.personal.contains("### Errors are one enum"),
            "{}",
            r.personal
        );
        assert!(r.personal.contains("### Never unwrap"), "{}", r.personal);
    }
    let named_part = "rust-errors-are-one-enum-with-a-message-for-each".to_string();
    let pairs = seen.pairs(&named(&app).await);
    assert_eq!(pairs.len(), 4);
    for (with, without) in &pairs {
        assert_eq!(with.project, std::slice::from_ref(&named_part));
        assert!(without.project.is_empty());
        assert_eq!(with.personal, without.personal);
    }
    // Put back once it's decided: in the hook, the skills tool and the
    // folder the agent reads.
    assert!(sent_now(&app).await.contains("### Errors are one enum"));
    assert!(linked(&app).contains("### Errors are one enum"));

    // Home gets the result.
    let next = home_result(&app).await;
    assert_eq!(next.title, "Changes what your agent does");
    assert_eq!(next.kind, kelve_core::views::HomeAskKind::Held);
    assert_eq!(
        next.sub,
        "Your “Errors are one enum, with a message for each” part: your agent did it with the part and not without it, on 4 of 4 past tasks."
    );
}

#[tokio::test]
async fn a_part_the_agent_already_follows_ends_early_and_twice_is_no_longer_sent() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, the_enum(), "always", "enum").await;
    // Without the part it did it on two tasks: no more runs.
    assert_eq!(seen.kinds, ["signal"]);
    assert_eq!(seen.checks, ["pair", "pair"]);
    let view = one(&app).await;
    let errors = part(&view, "Errors are one enum");
    assert_eq!(
        errors.verdict.as_ref().map(|v| v.verdict),
        Some(CheckVerdict::AlreadyDoes)
    );
    assert_eq!(errors.check, PartCheck::NoDifference);
    assert!(errors.sent, "once isn't enough to stop sending it");
    // Under it, one question, whose answer the agent is asked to draft.
    let ask = errors.ask.clone().expect("one question under it");
    assert!(ask.draft.is_none());

    // Checked again, the same: it's no longer sent, but stays in the skill.
    {
        let mut conn = app.db.acquire().await.unwrap();
        sqlx::query("update parts set state = 'unchecked' where heading like 'Errors%'")
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, the_enum(), "always", "enum").await;
    assert!(
        !seen.kinds.contains(&"signal".to_string()),
        "the signal is kept for the text"
    );
    // Checked again, though it was sent: held back while it was checked.
    assert!(!seen.runs.is_empty());
    assert!(
        seen.runs
            .iter()
            .all(|r| !r.personal.contains("### Errors are one enum"))
    );
    let view = one(&app).await;
    let errors = part(&view, "Errors are one enum");
    assert!(!errors.sent);
    assert!(
        view.markdown.contains("### Errors are one enum"),
        "still in the skill"
    );
    let on_disk = kelve_server::agent_loop::files::all(&app, None)
        .into_iter()
        .find(|s| s.name == "rust")
        .unwrap();
    let mut conn = app.db.acquire().await.unwrap();
    let sent = kelve_server::agent_loop::deliver::as_sent(&mut conn, &on_disk)
        .await
        .unwrap();
    assert!(!sent.contains("Errors are one enum"));
    assert!(sent.contains("### Never unwrap"));
    drop(conn);
    // Nor through kelve's skills tool, nor in the skills folders agents read.
    let whole = told(&app).await;
    assert!(!whole.contains("Errors are one enum"), "{whole}");
    assert!(whole.contains("### Never unwrap"));
    let linked =
        std::fs::read_to_string(app.config.skills_dir.join(".sent/rust/SKILL.md")).unwrap();
    assert!(!linked.contains("Errors are one enum"));

    // Rewritten, it's sent again, and checkable afresh.
    let rewritten = RUST.replace(
        "A string passed around loses what went wrong.",
        "Callers can match on it.",
    );
    kelve_server::skills_home::write(&app.config.skills_dir, "rust", &rewritten).unwrap();
    let errors = part(&one(&app).await, "Errors are one enum").clone();
    assert!(errors.sent);
    assert_eq!(errors.verdict, None);
}

/// The person's Rust skill as it's sent to their agent now, through the
/// hook.
async fn sent_now(app: &Shared) -> String {
    let on_disk = kelve_server::agent_loop::files::all(app, None)
        .into_iter()
        .find(|s| s.name == "rust")
        .unwrap();
    let mut conn = app.db.acquire().await.unwrap();
    kelve_server::agent_loop::deliver::as_sent(&mut conn, &on_disk)
        .await
        .unwrap()
}

/// The person's Rust skill as their agent reads it in its own skills
/// folder.
fn linked(app: &Shared) -> String {
    std::fs::read_to_string(app.config.claude_dir.join("skills/rust/SKILL.md")).unwrap()
}

/// The person's Rust skill as kelve's skills tool gives it.
async fn told(app: &Shared) -> String {
    let told = kelve_server::api::agent_loop::skills(
        State(app.clone()),
        kelve_server::auth::Agent,
        axum::extract::Query::try_from_uri(&"http://kelve/?name=rust".parse().unwrap()).unwrap(),
    )
    .await
    .unwrap()
    .0;
    told[0].markdown.clone().unwrap()
}

#[tokio::test]
async fn a_part_is_held_back_while_its_checked_and_put_back_if_the_check_lapses_or_stops() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    assert!(linked(&app).contains("### Errors are one enum"));
    check(&app, "Errors are one enum").await.unwrap();
    common::jobs(&app).await;
    // Being checked: out of the hook, the skills tool and the agent's own
    // folder, while the rest of the skill stays.
    for text in [sent_now(&app).await, told(&app).await, linked(&app)] {
        assert!(!text.contains("### Errors are one enum"), "{text}");
        assert!(text.contains("### Never unwrap"), "{text}");
    }
    // The check lapses: nothing of it taken up for longer than a job may
    // go quiet. It's put back as kelve next looks, or as it restarts.
    let old = kelve_store::now() - 2 * kelve_store::asks::QUIET_MS;
    {
        let mut conn = app.db.acquire().await.unwrap();
        sqlx::query("update parts set batch = ? where state = 'running'")
            .bind(old)
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    assert!(sent_now(&app).await.contains("### Errors are one enum"));
    kelve_server::skill_checks::check_job(&app, &json!({ "held": true }))
        .await
        .unwrap();
    assert!(linked(&app).contains("### Errors are one enum"));
    // An agent takes it up again: held back again.
    let job = agent::next(&app, &caller()).await.unwrap().unwrap();
    assert_eq!(job.kind, "signal");
    assert!(!sent_now(&app).await.contains("### Errors are one enum"));
    kelve_server::skill_checks::check_job(&app, &json!({ "held": true }))
        .await
        .unwrap();
    assert!(!linked(&app).contains("### Errors are one enum"));
    // Stopped: put back at once.
    let view = one(&app).await;
    assert!(view.running.is_some());
    let skill = {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::skills::by_name(&mut conn, "", "rust")
            .await
            .unwrap()
            .unwrap()
    };
    kelve_server::skill_checks::stop(&app, &skill)
        .await
        .unwrap();
    assert!(sent_now(&app).await.contains("### Errors are one enum"));
    assert!(linked(&app).contains("### Errors are one enum"));
}

#[tokio::test]
async fn two_parts_of_one_skill_checked_at_once_are_each_held_back_from_both_runs_of_the_other() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    let view = one(&app).await;
    let keys: Vec<String> = ["Errors are one enum", "Bad arguments exit 1"]
        .iter()
        .map(|h| part(&view, h).key.clone())
        .collect();
    skills::check(
        State(app.clone()),
        Me,
        UrlPath("rust".into()),
        Json(CheckIn { keys }),
    )
    .await
    .map(|_| ())
    .unwrap();
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    let pairs = seen.pairs(&named(&app).await);
    assert!(pairs.len() >= 4);
    // Each pair's two runs read the same of the person's own skills, the
    // other part's check or not; neither read the part its check was of,
    // which only the run with it read, alone, in its copy.
    for (i, (with, without)) in pairs.iter().enumerate() {
        assert_eq!(with.personal, without.personal, "pair {i}");
        assert!(without.project.is_empty(), "pair {i}");
        assert_eq!(with.project.len(), 1, "pair {i}");
        let heading = if with.project[0].starts_with("rust-bad-arguments") {
            "### Bad arguments exit 1"
        } else {
            "### Errors are one enum"
        };
        assert!(
            !with.personal.contains(heading),
            "pair {i}: {}",
            with.personal
        );
        assert!(with.personal.contains("### Never unwrap"));
    }
    // While both were being checked, neither was in the person's skills.
    assert!(
        !pairs[0].0.personal.contains("### Errors are one enum")
            && !pairs[0].0.personal.contains("### Bad arguments exit 1")
    );
    assert!(pairs.iter().any(|(w, _)| {
        w.project
            .iter()
            .any(|n| n.starts_with("rust-bad-arguments"))
    }));
    // Both decided, both put back.
    let view = one(&app).await;
    assert!(part(&view, "Errors are one enum").verdict.is_some());
    assert!(part(&view, "Bad arguments exit 1").verdict.is_some());
    let sent = sent_now(&app).await;
    assert!(sent.contains("### Errors are one enum") && sent.contains("### Bad arguments exit 1"));
    let linked = linked(&app);
    assert!(
        linked.contains("### Errors are one enum") && linked.contains("### Bad arguments exit 1")
    );
}

#[tokio::test]
async fn an_own_copy_of_the_part_kelve_cant_hold_back_runs_apart_said_plainly() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    // The person's Claude Code has a skill of its own with the part in it.
    let mine = app.config.claude_dir.join("skills/mine");
    std::fs::create_dir_all(&mine).unwrap();
    std::fs::write(
        mine.join("SKILL.md"),
        RUST.replace("name: rust", "name: mine"),
    )
    .unwrap();
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    assert!(!seen.runs.is_empty());
    for r in &seen.runs {
        assert_eq!(r.spec["isolation"]["agent"], "a temporary home");
        assert!(
            r.spec["isolation"]["why"]
                .as_str()
                .unwrap()
                .contains("has its own copy of this part"),
            "{}",
            r.spec
        );
        assert!(r.spec["home"].as_str().is_some());
    }
    // Neither run's home had the part; the run with it had it in its copy.
    assert!(
        seen.runs
            .iter()
            .all(|r| !r.personal.contains("### Errors are one enum")
                && r.personal.contains("### Never unwrap"))
    );
    let v = part(&one(&app).await, "Errors are one enum")
        .verdict
        .clone()
        .unwrap();
    assert_eq!(v.verdict, CheckVerdict::Changes);
    assert!(
        v.partial.as_deref().is_some_and(|p| p.starts_with(
            "Its runs used a temporary home: your Claude Code has its own copy of this part"
        )),
        "{:?}",
        v.partial
    );
}

#[tokio::test]
async fn a_run_that_cant_sign_in_on_the_persons_own_agent_stops_the_check_and_asks_for_no_token() {
    let app = with_rust().await;
    past_tasks(&app, 2).await;
    check(&app, "Errors are one enum").await.unwrap();
    checks(&app, the_enum(), "signed-out", "enum").await;
    let errors = part(&one(&app).await, "Errors are one enum").clone();
    assert_eq!(errors.check, PartCheck::NotChecked);
    assert_eq!(
        errors.hint,
        "Claude Code couldn’t sign in for this check’s runs. Sign it in, then check again."
    );
    assert!(
        !kelve_server::skill_checks::asks_for_token(&app)
            .await
            .unwrap()
    );
    assert!(sent_now(&app).await.contains("### Errors are one enum"));
    assert!(linked(&app).contains("### Errors are one enum"));
}

#[tokio::test]
async fn a_sandbox_that_cant_start_stops_the_check_and_says_what_to_set_up() {
    let app = with_rust().await;
    past_tasks(&app, 2).await;
    check(&app, "Errors are one enum").await.unwrap();
    checks(&app, the_enum(), "no-sandbox", "enum").await;
    let errors = part(&one(&app).await, "Errors are one enum").clone();
    assert_eq!(errors.check, PartCheck::NotChecked);
    assert_eq!(
        errors.hint,
        "Claude Code couldn’t start its sandbox for this check’s runs, and kelve never runs them without one. On Linux it needs bubblewrap and socat. Set it up, then check again."
    );
    assert!(errors.verdict.is_none());
    assert!(sent_now(&app).await.contains("### Errors are one enum"));
    // Nothing of its runs is left: the whole folder for runs goes.
    cleared(&app).await;
}

/// Commits a person made before kelve, in a project kelve knows: each the
/// work of making one file's errors an enum, its subject saying so, and how.
fn history(n: usize) -> std::path::PathBuf {
    let root = common::folder(&[("README.md", "fetch\n")]);
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "start"]);
    for i in 0..n {
        let file = format!("src/fetch_{i}.rs");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(
            root.join(&file),
            "pub fn fetch() -> Result<String, String> { todo!() }\n",
        )
        .unwrap();
        git(&root, &["add", "."]);
        git(&root, &["commit", "-q", "-m", &format!("fetch {i}")]);
        std::fs::write(
            root.join(&file),
            "pub enum FetchError { Timeout }\npub fn fetch() -> Result<String, FetchError> { todo!() }\n",
        )
        .unwrap();
        git(
            &root,
            &[
                "commit",
                "-q",
                "-am",
                &format!(
                    "fetch {i}: say what went wrong when it fails, with a FetchError enum\n\nOne enum."
                ),
            ],
        );
    }
    root
}

#[tokio::test]
async fn a_new_persons_first_part_is_checked_on_their_git_history_on_day_one() {
    let app = with_rust().await;
    // Nothing handed over yet: only the folder their agent first opened.
    let root = history(5);
    app.update_settings(|s| {
        s.first_folder = Some(root.display().to_string());
        Ok(())
    })
    .await
    .unwrap();
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    assert_eq!(seen.kinds, ["signal"]);
    assert_eq!(seen.checks, ["pair", "pair", "pair", "pair"]);
    // Each task asks what its commit asked, never how, from the commit's
    // parent, kept as the commit.
    assert!(
        seen.runs
            .iter()
            .all(|r| r.prompt.starts_with("fetch ") && !r.prompt.contains("FetchError")),
        "{:?}",
        seen.runs.iter().map(|r| &r.prompt).collect::<Vec<_>>()
    );
    let request = std::fs::read_to_string(Path::new(
        seen.runs[0].spec["task"]["request"].as_str().unwrap(),
    ));
    assert!(request.is_err(), "the run's folder is taken away once read");
    let mut conn = app.db.acquire().await.unwrap();
    let asked: Vec<(String, String, Option<String>)> =
        sqlx::query_as("select request, start, kept from past_tasks order by id desc")
            .fetch_all(&mut *conn)
            .await
            .unwrap();
    drop(conn);
    assert_eq!(
        asked.len(),
        5,
        "the five commits, and nothing that isn't a task"
    );
    assert_eq!(asked[0].0, "fetch 0: say what went wrong when it fails");
    assert_eq!(
        asked[0].2.as_deref(),
        Some(git(&root, &["rev-parse", "HEAD~8"]).as_str())
    );
    let errors = part(&one(&app).await, "Errors are one enum").clone();
    assert_eq!(
        errors.verdict.as_ref().map(|v| v.verdict),
        Some(CheckVerdict::Changes)
    );
    assert_eq!(
        errors.verdict.map(|v| v.line).as_deref(),
        Some("Your agent did it with the part and not without it, on 4 of 4 past tasks.")
    );
    // Read again, the same commits aren't kept twice.
    assert_eq!(
        kelve_server::skill_checks::from_history(&app)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn without_a_signal_a_blind_judge_reads_both_ways_round() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    check(&app, "Errors are one enum").await.unwrap();
    // The judge, a fresh session kelve starts, sees A and B only, and says
    // which made errors an enum.
    let seen = checks(&app, Value::Null, "follows", "enum").await;
    // No screen without a signal; each pair judged in both orders.
    assert_eq!(seen.checks, ["pair", "pair", "pair", "pair"]);
    assert_eq!(seen.judged, 8);
    for prompt in &seen.judge_prompts {
        assert!(
            !prompt.contains("with the part") && !prompt.contains("without"),
            "blind"
        );
        assert!(prompt.contains("Change A:") && prompt.contains("Change B:"));
    }
    assert_eq!(
        part(&one(&app).await, "Errors are one enum")
            .verdict
            .as_ref()
            .map(|v| v.verdict),
        Some(CheckVerdict::Changes)
    );
}

#[tokio::test]
async fn a_judge_that_only_ever_picks_the_first_says_nothing() {
    let app = with_rust().await;
    past_tasks(&app, 2).await;
    check(&app, "Errors are one enum").await.unwrap();
    let _ = checks(&app, Value::Null, "follows", "first").await;
    let errors = part(&one(&app).await, "Errors are one enum").clone();
    let v = errors.verdict.unwrap();
    assert_eq!(v.verdict, CheckVerdict::NotEnough);
    assert!(
        v.line.starts_with("None of your past work so far"),
        "{}",
        v.line
    );
    // Not enough yet keeps the part, and it can be checked again.
    assert_eq!(errors.check, PartCheck::NotChecked);
    assert!(errors.sent);
}

#[tokio::test]
async fn too_few_relevant_tasks_is_not_enough_yet() {
    let app = with_rust().await;
    past_tasks(&app, 2).await;
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    assert_eq!(seen.checks, ["pair", "pair"]);
    let v = part(&one(&app).await, "Errors are one enum")
        .verdict
        .clone()
        .unwrap();
    assert_eq!(v.verdict, CheckVerdict::NotEnough);
    assert_eq!(
        v.line,
        "Different with the part on 2 of 2 past tasks so far, and it takes 4. It’s tried again as you work."
    );
    // Home says so quietly, as a finding, in the verdict's own words.
    let next = home_result(&app).await;
    assert_eq!(next.title, "Not enough yet");
    assert_eq!(next.kind, kelve_core::views::HomeAskKind::Flat);
    assert!(next.squares.is_empty());
    assert_eq!(
        next.sub,
        "Your “Errors are one enum, with a message for each” part: different with the part on 2 of 2 past tasks so far, and it takes 4. It’s tried again as you work."
    );
}

#[tokio::test]
async fn a_part_that_breaks_the_tests_makes_things_worse() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    check(&app, "Errors are one enum").await.unwrap();
    // With the part, its last step finds the project's tests fail.
    let seen = checks(&app, the_enum(), "breaks", "enum").await;
    assert_eq!(seen.checks.len(), 2, "two tasks show it");
    let errors = part(&one(&app).await, "Errors are one enum").clone();
    assert_eq!(errors.verdict.map(|v| v.verdict), Some(CheckVerdict::Worse));
    assert_eq!(errors.check, PartCheck::Failed);
}

#[tokio::test]
async fn a_part_cut_off_mid_sentence_cant_be_checked() {
    let app = with_rust().await;
    past_tasks(&app, 1).await;
    let cut = RUST.replace("Return the error instead.", "Return the error, because");
    kelve_server::skills_home::write(&app.config.skills_dir, "rust", &cut).unwrap();
    let view = one(&app).await;
    let never = part(&view, "Never unwrap");
    assert_eq!(
        never.uncheckable.as_deref(),
        Some("It ends mid-sentence. Finish it, and it can be checked.")
    );
    assert!(
        view.offer
            .parts
            .iter()
            .all(|p| !p.heading.starts_with("Never"))
    );
    assert_eq!(
        check(&app, "Never unwrap").await.unwrap_err(),
        "“Never unwrap outside tests” can’t be checked yet. It ends mid-sentence. Finish it, and it can be checked."
    );
}

/// Starts a part's check with the stand-in taking its time, and waits till
/// kelve has both runs of its first pair going: their records, each with
/// the run's own process id.
async fn going(app: &Shared, runs: usize) -> Vec<PathBuf> {
    std::fs::write(log(app).join("mode"), "slow").unwrap();
    check(app, "Errors are one enum").await.unwrap();
    common::jobs(app).await;
    let job = agent::next(app, &caller()).await.unwrap().unwrap();
    assert_eq!(job.kind, "signal");
    agent::hand_in(
        app,
        &caller(),
        job.job,
        json!({ "signal": the_enum(), "why": "x" }),
    )
    .await
    .unwrap();
    common::jobs(app).await;
    for _ in 0..1500 {
        let recs: Vec<PathBuf> = std::fs::read_dir(log(app))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.join("pid").is_file())
            .collect();
        if recs.len() >= runs {
            return recs;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("kelve never started the runs");
}

/// Whether a process is still there.
fn alive(rec: &Path) -> bool {
    let pid = std::fs::read_to_string(rec.join("pid")).unwrap();
    std::process::Command::new("kill")
        .args(["-0", pid.trim()])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success()
}

async fn gone(recs: &[PathBuf]) {
    for _ in 0..500 {
        if recs.iter().all(|r| !alive(r)) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("the runs are still going");
}

async fn rust_skill(app: &Shared) -> kelve_store::skills::Skill {
    let mut conn = app.db.acquire().await.unwrap();
    kelve_store::skills::by_name(&mut conn, "", "rust")
        .await
        .unwrap()
        .unwrap()
}

#[cfg(unix)]
#[tokio::test]
async fn kelve_says_how_far_its_runs_have_got_and_stopping_ends_them() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    let recs = going(&app, 2).await;
    assert!(recs.iter().all(|r| alive(r)));
    // Both runs of the pair going at once: kelve is checking, and says how
    // far it's got, on the skills page and home's jobs line.
    let view = one(&app).await;
    assert_eq!(
        part(&view, "Errors are one enum").check,
        PartCheck::Checking
    );
    let run = view.running.unwrap();
    assert_eq!(
        (run.stage, run.done, run.runs, run.agent),
        (CheckStage::Checking, 0, 2, true)
    );
    // While it goes, its task's base is kept, whatever is swept.
    kelve_server::skill_checks::sweep(&app).await;
    let bases = |app: &Shared| {
        std::fs::read_dir(kelve_server::check_runs::dir(app))
            .map(|d| {
                d.flatten()
                    .filter(|e| e.file_name().to_string_lossy().starts_with("b-"))
                    .count()
            })
            .unwrap_or(0)
    };
    assert_eq!(bases(&app), 1);
    let line = kelve_server::skill_checks::checking(&app)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        line.about,
        "Checking “Errors are one enum, with a message for each” on past work"
    );
    assert_eq!((line.progress.done, line.progress.of), (0, 2));
    // Stopped: its runs end, group and all, their folders go, and the part
    // is put back.
    kelve_server::skill_checks::stop(&app, &rust_skill(&app).await)
        .await
        .unwrap();
    gone(&recs).await;
    runs_ended(&app).await;
    // Nothing of its runs is left: the whole folder for runs goes, the
    // task's base with it.
    cleared(&app).await;
    let errors = part(&one(&app).await, "Errors are one enum").clone();
    assert_eq!(errors.check, PartCheck::NotChecked);
    assert!(errors.verdict.is_none());
    assert!(sent_now(&app).await.contains("### Errors are one enum"));
    assert!(
        kelve_server::skill_checks::checking(&app)
            .await
            .unwrap()
            .is_none()
    );
}

#[cfg(unix)]
#[tokio::test]
async fn kelve_stopping_ends_its_runs() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    let recs = going(&app, 2).await;
    app.stop();
    gone(&recs).await;
    runs_ended(&app).await;
}

#[tokio::test]
async fn setup_taking_the_yes_back_stops_the_checks_going() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    let recs = going(&app, 2).await;
    // As `kelve setup --remove` does: the yes gone, then kelve told.
    kelve_server::check_runner::allow(&app.config.data, None).unwrap();
    let _ =
        kelve_server::api::agent::hook_changed(State(app.clone()), kelve_server::auth::Agent).await;
    gone(&recs).await;
    runs_ended(&app).await;
    assert_eq!(
        part(&one(&app).await, "Errors are one enum").check,
        PartCheck::NotChecked
    );
}

#[tokio::test]
async fn without_the_persons_yes_kelve_starts_no_runs_and_says_how_to_let_it() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    kelve_server::check_runner::allow(&app.config.data, None).unwrap();
    assert_eq!(
        check(&app, "Errors are one enum").await.unwrap_err(),
        kelve_server::skill_checks::NOT_STARTED
    );
    let view = one(&app).await;
    assert!(view.offer.parts.is_empty());
    assert_eq!(
        view.offer.held.as_deref(),
        Some(kelve_server::skill_checks::NOT_STARTED)
    );
    // Checks that run by themselves don't start either.
    {
        let mut conn = app.db.acquire().await.unwrap();
        sqlx::query("update parts set tried = null")
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    assert_eq!(kelve_server::skill_checks::auto(&app).await.unwrap(), 0);
    let settings = kelve_server::your_agent::settings(&app).await.unwrap();
    assert_eq!(settings.check_runs, None);

    // Let in Settings, it starts the agent setup named, here Claude Code.
    let on = kelve_server::your_agent::set_settings(
        &app,
        kelve_core::views::AgentSettingsIn {
            check_runs: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(on.check_runs.as_deref(), Some("Claude Code"));
    assert_eq!(on.check_runs_cant, None);
    let recs = going(&app, 2).await;
    // Turned off again, the check going stops, its runs with it.
    let off = kelve_server::your_agent::set_settings(
        &app,
        kelve_core::views::AgentSettingsIn {
            check_runs: Some(false),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(off.check_runs, None);
    gone(&recs).await;
    runs_ended(&app).await;
    assert_eq!(
        part(&one(&app).await, "Errors are one enum").check,
        PartCheck::NotChecked
    );
    assert_eq!(kelve_server::check_runner::allowed(&app.config.data), None);
}

#[tokio::test]
async fn a_checks_runs_never_count_as_the_persons_work() {
    let app = with_rust().await;
    past_tasks(&app, 1).await;
    let recs = going(&app, 1).await;
    let spec: Value =
        serde_json::from_str(&std::fs::read_to_string(recs[0].join("spec.json")).unwrap()).unwrap();
    let work = spec["work"].as_str().unwrap().to_string();
    // The run's hook sees it edit a run's file: kelve keeps nothing, and
    // asks for no hand-over.
    let moment = kelve_server::moment::MomentIn {
        session: "jobs".into(),
        what: "edit".into(),
        cwd: work.clone(),
        file: Some(format!("{work}/src/errors.rs")),
        agent: Some("claude".into()),
        ..Default::default()
    };
    let out =
        kelve_server::moment::moment(State(app.clone()), kelve_server::auth::Agent, Json(moment))
            .await
            .unwrap();
    assert_eq!(out.0.text, "");
    let mut conn = app.db.acquire().await.unwrap();
    assert_eq!(
        kelve_store::moments::last_edit(&mut conn, "jobs")
            .await
            .unwrap(),
        None
    );
    drop(conn);
    assert_eq!(kelve_server::handoff::done(&app, "jobs").await.unwrap(), "");
    // The run is the person's own agent, kelve's tools and all: from its
    // folder, it takes none of kelve's jobs, and can't hand work over.
    let from_run = Caller {
        path: Some(work.clone()),
        ..caller()
    };
    assert!(agent::next(&app, &from_run).await.unwrap().is_none());
    let handed: kelve_server::api::agent::OpenIn = serde_json::from_value(json!({
        "what": "worktree", "path": work, "base": "main", "agent": "claude",
    }))
    .unwrap();
    let refused =
        kelve_server::api::agent::open(State(app.clone()), kelve_server::auth::Agent, Json(handed))
            .await
            .unwrap_err();
    assert!(
        refused.message.contains("a check's run"),
        "{}",
        refused.message
    );
    kelve_server::skill_checks::stop(&app, &rust_skill(&app).await)
        .await
        .unwrap();
    runs_ended(&app).await;
}

#[tokio::test]
async fn an_agent_kelve_cant_run_headless_says_which_can() {
    let app = with_rust().await;
    past_tasks(&app, 1).await;
    kelve_server::check_runner::allow(&app.config.data, Some(kelve_core::hook::Agent::Kiro))
        .unwrap();
    let no = check(&app, "Errors are one enum").await.unwrap_err();
    assert!(no.contains("claude, codex, gemini"), "{no}");
    let settings = kelve_server::your_agent::settings(&app).await.unwrap();
    assert_eq!(settings.check_runs.as_deref(), Some("Kiro"));
    assert!(settings.check_runs_cant.is_some());
}

/// Makes past task `task` the one a part was taught from: a debrief's
/// choice, kept as the part's evidence.
async fn taught_from(app: &Shared, heading: &str, task: i64) {
    let _ = one(app).await;
    let mut conn = app.db.acquire().await.unwrap();
    let skill = kelve_store::skills::by_name(&mut conn, "", "rust")
        .await
        .unwrap()
        .unwrap();
    let part = kelve_store::skills::parts(&mut conn, skill.id, false)
        .await
        .unwrap()
        .into_iter()
        .find(|p| p.heading.starts_with(heading))
        .unwrap();
    let debrief: i64 = sqlx::query_scalar(
        "insert into debriefs (title, made_at, updated_at) values ('Errors', 1, 1) returning id",
    )
    .fetch_one(&mut *conn)
    .await
    .unwrap_or_else(|_| panic!("a debrief"));
    let decision: i64 = sqlx::query_scalar(
        "insert into decisions (debrief, number, title, origin) values (?, 1, 'Errors are strings', 'own') returning id",
    )
    .bind(debrief)
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    sqlx::query("insert into evidence (kind, decision, part, text, at) values ('decision', ?, ?, 'Errors as strings', 1)")
        .bind(decision)
        .bind(part.id)
        .execute(&mut *conn)
        .await
        .unwrap();
    sqlx::query("update past_tasks set debrief = ? where id = ?")
        .bind(debrief)
        .bind(task)
        .execute(&mut *conn)
        .await
        .unwrap();
}

#[tokio::test]
async fn the_screen_on_the_work_the_part_came_from_ends_it_when_the_code_already_does_it() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    // Task 2 started after task 1's enum was kept: the code there already
    // has one, and an agent extending it copies it.
    taught_from(&app, "Errors are one enum", 2).await;
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, the_enum(), "always", "enum").await;
    // One run without the part, on the work it came from, and it's settled.
    assert_eq!(seen.kinds, ["signal"]);
    assert_eq!(seen.checks, ["screen"]);
    assert_eq!(seen.runs.len(), 1, "the screen is one run");
    let v = part(&one(&app).await, "Errors are one enum")
        .verdict
        .clone()
        .unwrap();
    assert_eq!(v.verdict, CheckVerdict::AlreadyDoes);
    assert_eq!(
        v.line,
        "Your code already does this, and without the part your agent did it too, on the work the part came from."
    );
    // The origin screens only: no pair ran on it.
    let mut conn = app.db.acquire().await.unwrap();
    let kinds: Vec<(String, i64)> = sqlx::query_as("select kind, task from checks order by id")
        .fetch_all(&mut *conn)
        .await
        .unwrap();
    assert_eq!(kinds, [("screen".to_string(), 2)]);
}

#[tokio::test]
async fn the_origin_task_screens_but_never_decides() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    taught_from(&app, "Errors are one enum", 1).await;
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    // The screen, then four held-out tasks.
    assert_eq!(seen.checks, ["screen", "pair", "pair", "pair", "pair"]);
    let mut conn = app.db.acquire().await.unwrap();
    let rows: Vec<(String, i64, Option<String>)> =
        sqlx::query_as("select kind, task, verdict from checks order by id")
            .fetch_all(&mut *conn)
            .await
            .unwrap();
    assert_eq!(
        rows[0],
        ("screen".to_string(), 1, Some("didnt".to_string()))
    );
    assert!(
        rows[1..]
            .iter()
            .all(|(k, t, v)| k == "pair" && *t != 1 && v.as_deref() == Some("win"))
    );
    drop(conn);
    assert_eq!(
        part(&one(&app).await, "Errors are one enum")
            .verdict
            .as_ref()
            .map(|v| v.verdict),
        Some(CheckVerdict::Changes)
    );
}
