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
    skill_in(kelve().await, text).await
}

/// That skill, in a kelve made some other way.
async fn skill_in(app: common::Checking, text: &str) -> common::Checking {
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
        Json(CheckIn {
            keys: vec![key],
            model: None,
        }),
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
    /// The model it was told to use: empty when it was told none.
    model: String,
    /// What it was started with, by name, and the key it had.
    env: Vec<String>,
    key: String,
    /// The agent it was started as: `claude` or `codex`.
    agent: String,
    /// What kelve's hook was to give it, from the run's folder, where it
    /// had kelve's hook and the part was given that way.
    hook: Option<Value>,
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
    /// The model each judge was told to use.
    judge_models: Vec<String>,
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
        } else if name.starts_with("judge-") || name.starts_with("told-") {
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
                model: read("model.txt"),
                env: read("env.txt").lines().map(str::to_string).collect(),
                key: read("key.txt"),
                agent: read("agent.txt"),
                hook: serde_json::from_str(&read("hook.json")).ok(),
            });
        } else if name.starts_with("judge-") {
            judges.push(std::fs::read_to_string(e.path()).unwrap());
        } else if name.starts_with("told-") {
            seen.judge_models
                .push(std::fs::read_to_string(e.path()).unwrap());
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
        Json(CheckIn { keys, model: None }),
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

/// What the person is told when Claude Code's command line isn't signed in.
const SIGN_IN_FIRST: &str = "Claude Code’s command line isn’t signed in on this computer. Run `claude` in a terminal and sign in, then check again.";

/// What a check waits for, as the skills page, home's line and Settings
/// each say it: the same, or nothing.
async fn needs_said(app: &Shared) -> [Option<String>; 3] {
    let said = |n: Option<kelve_core::views::CheckNeeds>| {
        n.map(|n| format!("{} {} `{}` {}", n.what, n.lead, n.command, n.after))
    };
    [
        said(one(app).await.running.and_then(|r| r.needs)),
        said(kelve_server::skill_checks::waits_for(app).await.unwrap()),
        said(
            kelve_server::your_agent::settings(app)
                .await
                .unwrap()
                .check_needs,
        ),
    ]
}

/// How many times the stand-in was asked whether it's signed in.
fn asked(app: &Shared) -> usize {
    std::fs::read_to_string(log(app).join("asked"))
        .map(|t| t.lines().count())
        .unwrap_or(0)
}

async fn check_rows(app: &Shared) -> Vec<(String, Option<String>)> {
    let mut conn = app.db.acquire().await.unwrap();
    sqlx::query_as("select state, notes from checks order by id")
        .fetch_all(&mut *conn)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_check_waits_while_the_agents_command_line_isnt_signed_in_and_carries_on_once_it_is() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    // Claude Code's command line isn't signed in: it says so when asked.
    std::fs::write(log(&app).join("signed-out"), "").unwrap();
    check(&app, "Errors are one enum").await.unwrap();
    // Asked before the check started: every page says what to do at once.
    assert_eq!(asked(&app), 1);
    assert_eq!(
        needs_said(&app).await,
        [(); 3].map(|()| Some(SIGN_IN_FIRST.to_string()))
    );
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    // Its signal is done, and no run started: the check waits, not stopped
    // and not counted.
    assert_eq!(seen.kinds, ["signal"]);
    assert!(seen.runs.is_empty(), "{:?}", seen.runs);
    assert!(check_rows(&app).await.is_empty());
    let view = one(&app).await;
    assert_eq!(part(&view, "Errors are one enum").check, PartCheck::Waiting);
    let run = view.running.clone().unwrap();
    assert_eq!((run.stage, run.done, run.runs), (CheckStage::Waiting, 0, 0));
    assert_eq!(
        run.needs.map(|n| n.command),
        Some("claude".to_string()),
        "the command to copy"
    );
    // Never a token: that's only for runs that must run apart.
    assert!(
        !kelve_server::skill_checks::asks_for_token(&app)
            .await
            .unwrap()
    );
    // What's found is kept a while: kelve's own steps don't ask again.
    common::jobs(&app).await;
    assert_eq!(asked(&app), 1);
    // Still not signed in when they press Check again: asked at once, and
    // it goes on waiting.
    check(&app, "Errors are one enum").await.unwrap();
    assert_eq!(asked(&app), 2);
    assert!(needs_said(&app).await[0].is_some());

    // Signed in, they press Check again: it carries on, to its verdict.
    std::fs::remove_file(log(&app).join("signed-out")).unwrap();
    check(&app, "Errors are one enum").await.unwrap();
    assert_eq!(asked(&app), 3);
    assert_eq!(needs_said(&app).await, [None, None, None]);
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    assert_eq!(seen.checks, ["pair", "pair", "pair", "pair"]);
    assert_eq!(
        part(&one(&app).await, "Errors are one enum")
            .verdict
            .as_ref()
            .map(|v| v.verdict),
        Some(CheckVerdict::Changes)
    );
    // Found signed in, it isn't asked again before each run.
    assert_eq!(asked(&app), 3);
}

#[tokio::test]
async fn a_run_that_says_its_agent_isnt_signed_in_makes_the_check_wait_and_asks_for_no_token() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    check(&app, "Errors are one enum").await.unwrap();
    // Asked, it says it's signed in; its first run says it isn't, as an
    // agent with no way to be asked would.
    checks(&app, the_enum(), "signed-out", "enum").await;
    // The check waits, saying what to do: its runs set aside, not counted,
    // and nothing more started.
    assert_eq!(
        needs_said(&app).await,
        [(); 3].map(|()| Some(SIGN_IN_FIRST.to_string()))
    );
    assert_eq!(
        check_rows(&app).await,
        [("stopped".to_string(), Some("signed out".to_string()))]
    );
    let view = one(&app).await;
    let errors = part(&view, "Errors are one enum");
    assert_eq!(errors.check, PartCheck::Waiting);
    assert!(errors.verdict.is_none());
    assert_eq!(
        view.running.as_ref().map(|r| (r.stage, r.done, r.runs)),
        Some((CheckStage::Waiting, 0, 0))
    );
    assert!(
        !kelve_server::skill_checks::asks_for_token(&app)
            .await
            .unwrap()
    );
    // Nothing of its runs is left behind.
    let left: Vec<String> = std::fs::read_dir(kelve_server::check_runs::dir(&app))
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("r-"))
                .collect()
        })
        .unwrap_or_default();
    assert!(left.is_empty(), "{left:?}");
    // Signed in, they press Check again: the same task is tried again, and
    // the check goes on to its verdict.
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    assert_eq!(seen.checks, ["pair", "pair", "pair", "pair"]);
    assert_eq!(needs_said(&app).await, [None, None, None]);
    assert_eq!(
        part(&one(&app).await, "Errors are one enum")
            .verdict
            .as_ref()
            .map(|v| v.verdict),
        Some(CheckVerdict::Changes)
    );
    assert!(sent_now(&app).await.contains("### Errors are one enum"));
    assert!(linked(&app).contains("### Errors are one enum"));
}

/// kelve as an agent's session starts it: that session's address for its
/// model, its ids and its switches, beside who the person is.
fn started_in_a_session() -> kelve_server::config::StartedWith {
    let mut all = kelve_server::config::StartedWith::now().0;
    all.retain(|(n, _)| !n.starts_with("CLAUDE") && !n.starts_with("ANTHROPIC"));
    for (name, value) in [
        ("ANTHROPIC_BASE_URL", "http://127.0.0.1:1/a-session"),
        ("ANTHROPIC_API_KEY", "a-session's-key"),
        ("OPENAI_API_KEY", "a-session's-key"),
        ("CLAUDECODE", "1"),
        ("CLAUDE_CODE_ENTRYPOINT", "claude-desktop"),
        ("CLAUDE_CODE_SESSION_ID", "s-1"),
        ("CLAUDE_AGENT_SDK_VERSION", "0.3.0"),
        ("CODEX_THREAD_ID", "t-1"),
        ("KELVE_TEST_SESSION", "an agent's"),
    ] {
        all.push((name.into(), value.into()));
    }
    kelve_server::config::StartedWith(all)
}

#[tokio::test]
async fn a_kelve_started_in_an_agents_session_starts_runs_with_the_login_shells_environment() {
    // Their profile: the key they sign in with, their own address for the
    // model, and something of their own.
    let app = common::kelve_checking_with(|c| {
        c.started_with = started_in_a_session();
        c.shell = Some(common::login_shell(
            &c.data.join("shell"),
            "echo 'Welcome back'\nexport OPENAI_API_KEY=sk-test-theirs ANTHROPIC_BASE_URL=https://their.example KELVE_TEST_PROFILE=theirs",
        ));
    })
    .await;
    let app = skill_in(app, RUST).await;
    past_tasks(&app, 6).await;
    check(&app, "Errors are one enum").await.unwrap();
    // Nothing in code can say, so a blind judge runs too.
    let seen = checks(&app, Value::Null, "follows", "enum").await;
    assert!(seen.runs.len() >= 2, "{:?}", seen.runs.len());
    assert!(seen.judged >= 2);
    for run in &seen.runs {
        let has = |name: &str| run.env.iter().any(|n| n == name);
        // The login shell's: who they are, their PATH, and their profile's
        // own, the key they sign in with among it.
        for theirs in [
            "HOME",
            "PATH",
            "KELVE_TEST_PROFILE",
            "OPENAI_API_KEY",
            "ANTHROPIC_BASE_URL",
        ] {
            assert!(has(theirs), "{theirs} in {:?}", run.env);
        }
        assert_eq!(run.key, "sk-test-theirs");
        // Nothing of the session kelve was started in, nor of this test's
        // own process, which is what kelve really was started with.
        for never in [
            "CLAUDECODE",
            "CLAUDE_CODE_ENTRYPOINT",
            "CLAUDE_CODE_SESSION_ID",
            "CLAUDE_AGENT_SDK_VERSION",
            "CODEX_THREAD_ID",
            "ANTHROPIC_API_KEY",
            "KELVE_TEST_SESSION",
            "CARGO_MANIFEST_DIR",
            "CARGO_PKG_NAME",
        ] {
            assert!(!has(never), "{never} in {:?}", run.env);
        }
    }
    assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_some());
}

#[tokio::test]
async fn with_no_login_shell_to_ask_a_run_starts_with_who_the_person_is_and_little_else() {
    let app = common::kelve_checking_with(|c| c.started_with = started_in_a_session()).await;
    let app = skill_in(app, RUST).await;
    past_tasks(&app, 6).await;
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    assert!(!seen.runs.is_empty());
    for run in &seen.runs {
        // What a run's own script sets aside, it's started with only this.
        let mut env: Vec<&str> = run
            .env
            .iter()
            .map(String::as_str)
            .filter(|n| {
                !matches!(
                    *n,
                    "PWD"
                        | "OLDPWD"
                        | "SHLVL"
                        | "_"
                        | "TMPDIR"
                        | "CLAUDE_CODE_DISABLE_AUTO_MEMORY"
                        | "KELVE_CHECK_RUN"
                ) && !n.starts_with("LC_")
                    && !n.starts_with("__")
            })
            .collect();
        env.retain(|n| {
            ![
                "SSH_AUTH_SOCK",
                "XDG_RUNTIME_DIR",
                "DBUS_SESSION_BUS_ADDRESS",
                "DISPLAY",
                "WAYLAND_DISPLAY",
            ]
            .contains(n)
        });
        let mut most = vec!["HOME", "LANG", "LOGNAME", "PATH", "SHELL", "USER"];
        most.retain(|n| env.contains(n) || matches!(*n, "HOME" | "PATH" | "LANG"));
        assert_eq!(env, most, "{:?}", run.env);
        assert_eq!(run.key, "");
    }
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
    going_as(app, runs, "slow").await
}

/// That, with the stand-in as `mode` says: `stubborn` won't end when it's
/// asked to, so its runs take a few seconds to stop.
async fn going_as(app: &Shared, runs: usize, mode: &str) -> Vec<PathBuf> {
    for e in std::fs::read_dir(log(app)).unwrap().flatten() {
        if e.file_name().to_string_lossy().starts_with("run-") {
            std::fs::remove_dir_all(e.path()).unwrap();
        }
    }
    std::fs::write(log(app).join("mode"), mode).unwrap();
    check(app, "Errors are one enum").await.unwrap();
    common::jobs(app).await;
    // Its signal, the first time the part is checked at its text.
    if let Some(job) = agent::next(app, &caller()).await.unwrap() {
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
    }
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
/// What the skills page and home's line say of the check, now.
async fn said_now(app: &Shared) -> (Option<CheckStage>, Option<(String, bool)>) {
    let stage = one(app).await.running.map(|r| r.stage);
    let line = kelve_server::skill_checks::checking(app)
        .await
        .unwrap()
        .map(|c| (c.about, c.stopping));
    (stage, line)
}

/// Stops a check as `stop` does, and watches what's said till it's done:
/// stopping from the moment it's asked till its runs' processes are gone,
/// never comparing, and no stopped run counted as done.
async fn watch_it_stop<F>(app: &Shared, recs: &[PathBuf], stop: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    assert_eq!(said_now(app).await.0, Some(CheckStage::Checking));
    let stopping = tokio::spawn(stop);
    let mut seen = Vec::new();
    for _ in 0..2000 {
        if stopping.is_finished() {
            break;
        }
        let (stage, line) = said_now(app).await;
        // Whatever the stage, the runs that were stopped aren't done.
        let done: i64 = {
            let mut conn = app.db.acquire().await.unwrap();
            sqlx::query_scalar("select coalesce(sum(runs_done), 0) from checks")
                .fetch_one(&mut *conn)
                .await
                .unwrap()
        };
        assert_eq!(done, 0, "a stopped run counted as done");
        seen.push((stage, line, recs.iter().any(|r| alive(r))));
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    stopping.await.unwrap();
    // From the moment it was asked: stopping, on the skills page and on
    // home's line, for as long as a run's process was still there.
    let first = seen
        .iter()
        .position(|(stage, _, _)| *stage == Some(CheckStage::Stopping))
        .unwrap_or_else(|| panic!("it never said it was stopping: {seen:?}"));
    for (stage, line, alive) in &seen[first..] {
        assert_ne!(*stage, Some(CheckStage::Comparing), "{seen:?}");
        if *alive {
            assert_eq!(*stage, Some(CheckStage::Stopping), "{seen:?}");
            assert_eq!(
                line.as_ref(),
                Some(&("Stopping the runs".to_string(), true)),
                "{seen:?}"
            );
        }
    }
    assert!(
        seen[..first]
            .iter()
            .all(|(stage, _, _)| *stage == Some(CheckStage::Checking)),
        "{seen:?}"
    );
    // Stopped: its runs are gone, and nothing says it's going.
    assert!(recs.iter().all(|r| !alive(r)));
    runs_ended(app).await;
    assert_eq!(said_now(app).await, (None, None));
    assert_eq!(
        part(&one(app).await, "Errors are one enum").check,
        PartCheck::NotChecked
    );
    let states: Vec<String> = check_rows(app).await.into_iter().map(|(s, _)| s).collect();
    assert!(states.iter().all(|s| s == "stopped"), "{states:?}");
}

#[tokio::test]
async fn a_stopped_check_says_its_stopping_till_its_runs_are_gone_and_never_that_its_comparing() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    // Stop the check, on the skills page.
    let recs = going_as(&app, 2, "stubborn").await;
    let (a, skill) = (app.clone(), rust_skill(&app).await);
    watch_it_stop(&app, &recs, async move {
        kelve_server::skill_checks::stop(&a, &skill).await.unwrap();
    })
    .await;
    // Checks turned off in Settings, mid-run.
    let recs = going_as(&app, 2, "stubborn").await;
    let a = app.clone();
    watch_it_stop(&app, &recs, async move {
        kelve_server::your_agent::set_settings(
            &a,
            kelve_core::views::AgentSettingsIn {
                check_runs: Some(false),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    })
    .await;
    // The yes taken back by `kelve setup --remove`: the file gone, then
    // kelve told.
    kelve_server::check_runner::allow(&app.config.data, Some(kelve_core::hook::Agent::Claude))
        .unwrap();
    let recs = going_as(&app, 2, "stubborn").await;
    kelve_server::check_runner::allow(&app.config.data, None).unwrap();
    let a = app.clone();
    watch_it_stop(&app, &recs, async move {
        let _ = kelve_server::api::agent::hook_changed(State(a), kelve_server::auth::Agent).await;
    })
    .await;
}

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

/// The models the stand-in was told, run by run, and judge by judge.
fn models_told(seen: &Seen) -> (Vec<&str>, Vec<&str>) {
    (
        seen.runs.iter().map(|r| r.model.as_str()).collect(),
        seen.judge_models.iter().map(String::as_str).collect(),
    )
}

async fn check_with(app: &Shared, model: &str) -> Result<kelve_core::views::AgentSettings, String> {
    kelve_server::your_agent::set_settings(
        app,
        kelve_core::views::AgentSettingsIn {
            check_model: Some(model.into()),
            ..Default::default()
        },
    )
    .await
    .map_err(|e| e.message)
}

#[tokio::test]
async fn a_checks_runs_and_its_judge_use_the_model_chosen_and_its_verdict_says_which() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    // Sonnet unless they choose: not whatever their agent uses, which may
    // be its dearest.
    let settings = kelve_server::your_agent::settings(&app).await.unwrap();
    assert_eq!(settings.check_model, "claude-sonnet-5-5");
    let offered: Vec<(&str, &str)> = settings
        .check_models
        .iter()
        .map(|m| (m.value.as_str(), m.label.as_str()))
        .collect();
    assert_eq!(
        offered,
        [
            ("claude-sonnet-5-5", "Sonnet 5.5"),
            ("claude-opus-5-5", "Opus 5.5"),
            ("own", "The model my agent uses"),
        ]
    );
    // Nothing in code can say here, so each pair is judged too: every run,
    // both of each pair, and every judge on the one model.
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, Value::Null, "follows", "enum").await;
    let (runs, judges) = models_told(&seen);
    assert_eq!(runs.len(), 8);
    assert!(runs.iter().all(|m| *m == "claude-sonnet-5-5"), "{runs:?}");
    assert_eq!(judges.len(), 8);
    assert!(
        judges.iter().all(|m| *m == "claude-sonnet-5-5"),
        "{judges:?}"
    );
    assert!(
        seen.runs
            .iter()
            .all(|r| r.spec["model"] == "claude-sonnet-5-5")
    );
    let verdict = |view: &SkillView| part(view, "Errors are one enum").verdict.clone().unwrap();
    assert_eq!(
        verdict(&one(&app).await).checked_with.as_deref(),
        Some("Checked with Claude Code on Sonnet 5.5")
    );

    // Checked again on another: the latest is what shows.
    assert_eq!(
        check_with(&app, "claude-opus-5-5")
            .await
            .unwrap()
            .check_model,
        "claude-opus-5-5"
    );
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    let (runs, _) = models_told(&seen);
    assert!(
        !runs.is_empty() && runs.iter().all(|m| *m == "claude-opus-5-5"),
        "{runs:?}"
    );
    assert_eq!(
        verdict(&one(&app).await).checked_with.as_deref(),
        Some("Checked with Claude Code on Opus 5.5")
    );

    // The model their agent uses: a run is told none, and the verdict
    // names the one the agent itself says it ran on.
    assert_eq!(check_with(&app, "own").await.unwrap().check_model, "own");
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    let (runs, _) = models_told(&seen);
    assert!(
        !runs.is_empty() && runs.iter().all(|m| m.is_empty()),
        "{runs:?}"
    );
    assert!(seen.runs.iter().all(|r| r.spec.get("model").is_none()));
    assert_eq!(
        verdict(&one(&app).await).checked_with.as_deref(),
        Some("Checked with Claude Code on Fable 5.2")
    );
    assert_eq!(
        rust_track(&app).await.line,
        "1 part holds on Fable 5.2. 2 more for a verified score."
    );

    // One kelve doesn't offer is turned away, and nothing changes.
    assert_eq!(
        check_with(&app, "gpt-5.5").await.unwrap_err(),
        "kelve can’t check with that model. Choose one of those listed."
    );
    assert_eq!(app.settings().check_model, "own");
}

async fn check_on(app: &Shared, heading: &str, model: &str) -> Result<(), String> {
    let key = part(&one(app).await, heading).key.clone();
    skills::check(
        State(app.clone()),
        Me,
        UrlPath("rust".into()),
        Json(CheckIn {
            keys: vec![key],
            model: Some(model.into()),
        }),
    )
    .await
    .map(|_| ())
    .map_err(|e| e.message)
}

/// Rust's track, as home and Your agent draw it.
async fn rust_track(app: &Shared) -> kelve_core::views::SkillTrack {
    kelve_server::your_agent::tracks(app)
        .await
        .unwrap()
        .into_iter()
        .find(|t| t.skill == "rust")
        .unwrap()
}

async fn holds_on(app: &Shared, model: &str) -> kelve_core::views::HoldsOn {
    kelve_server::your_agent::holds_on(app, kelve_core::skills::WorkKind::Rust, model)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_part_holds_on_the_model_it_was_checked_with_and_the_track_says_which() {
    let app = with_rust().await;
    past_tasks(&app, 6).await;
    const SONNET: &str = "claude-sonnet-5-5";
    const OPUS: &str = "claude-opus-5-5";
    // Nothing holds yet, on any model.
    let track = rust_track(&app).await;
    assert_eq!((track.holds, track.model.clone()), (0, None));
    assert_eq!(track.line, "None hold yet. 3 for a verified score.");

    check(&app, "Errors are one enum").await.unwrap();
    checks(&app, the_enum(), "follows", "enum").await;
    let errors = part(&one(&app).await, "Errors are one enum").clone();
    assert_eq!(errors.check, PartCheck::Works);
    // It holds on the model it was checked with, and the track says so.
    let track = rust_track(&app).await;
    assert_eq!(
        (
            track.holds,
            track.model.as_deref(),
            track.model_name.as_deref()
        ),
        (1, Some(SONNET), Some("Sonnet 5.5"))
    );
    assert_eq!(
        track.line,
        "1 part holds on Sonnet 5.5. 2 more for a verified score."
    );

    // What the step before a verified run asks: on Sonnet, one part holds,
    // and the rest are still to check.
    let on = holds_on(&app, SONNET).await;
    assert_eq!(
        (on.holds, on.needs, on.ready, on.model_name.as_str()),
        (1, 3, false, "Sonnet 5.5")
    );
    assert_eq!(on.skill.as_deref(), Some("rust"));
    let to_check: Vec<&str> = on.to_check.iter().map(|p| p.heading.as_str()).collect();
    assert_eq!(
        to_check,
        [
            "Bad arguments exit 1, the tool's own failures exit 2",
            "Never unwrap outside tests"
        ]
    );
    // On Opus none holds yet: every part is still to check there.
    let on = holds_on(&app, OPUS).await;
    assert_eq!((on.holds, on.model_name.as_str()), (0, "Opus 5.5"));
    assert_eq!(on.to_check.len(), 3);
    assert_eq!(on.to_check[0].key, errors.key);

    // One action checks them on the model a score will use: Check, with
    // that model, whatever Settings names. Its runs are told it.
    check_on(&app, "Errors are one enum", OPUS).await.unwrap();
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    assert!(!seen.runs.is_empty());
    assert!(seen.runs.iter().all(|r| r.model == OPUS), "{:?}", seen.runs);
    assert_eq!(app.settings().check_model, "");
    let errors = part(&one(&app).await, "Errors are one enum").clone();
    assert_eq!(
        errors.verdict.unwrap().checked_with.as_deref(),
        Some("Checked with Claude Code on Opus 5.5")
    );
    // Now it holds on both, each on its own; every part that holds on a
    // model counts towards the three there.
    assert_eq!(holds_on(&app, OPUS).await.holds, 1);
    assert_eq!(holds_on(&app, SONNET).await.holds, 1);
    // A model kelve.ai offers and kelve keeps no name for is said as its ID
    // reads; one that's no model's ID is turned away.
    assert_eq!(
        holds_on(&app, "claude-sonnet-5-6").await.model_name,
        "Sonnet 5.6"
    );
    assert_eq!(
        check_on(&app, "Errors are one enum", "a model; rm -rf")
            .await
            .unwrap_err(),
        "kelve can’t check with that model. Choose one of those listed."
    );
}

/// A kelve set up with Codex for its checks, started in an agent's session,
/// with a login shell whose profile has the key they sign in with.
async fn with_codex() -> common::Checking {
    let app = common::kelve_checking_as(kelve_core::hook::Agent::Codex, |c| {
        c.started_with = started_in_a_session();
        c.shell = Some(common::login_shell(
            &c.data.join("shell"),
            "export OPENAI_API_KEY=sk-test-theirs KELVE_TEST_PROFILE=theirs",
        ));
    })
    .await;
    skill_in(app, RUST).await
}

#[tokio::test]
async fn an_agent_of_another_family_is_checked_the_same_way_in_its_own_words_and_models() {
    let app = with_codex().await;
    past_tasks(&app, 6).await;
    // Settings offers Codex's own models, its balanced one unless they
    // choose, never another maker's names.
    let settings = kelve_server::your_agent::settings(&app).await.unwrap();
    assert_eq!(settings.check_runs.as_deref(), Some("Codex"));
    assert_eq!(settings.check_model, "gpt-6.1-sol");
    let offered: Vec<&str> = settings
        .check_models
        .iter()
        .map(|m| m.label.as_str())
        .collect();
    assert_eq!(
        offered,
        ["GPT-6.1 Sol", "GPT-6 Astra", "The model my agent uses"]
    );

    // Its command line isn't signed in: asked its own way, `codex login
    // status`, and said in its own words, with its own command.
    std::fs::write(log(&app).join("signed-out"), "").unwrap();
    check(&app, "Errors are one enum").await.unwrap();
    assert_eq!(asked(&app), 1);
    const CODEX_FIRST: &str = "Codex’s command line isn’t signed in on this computer. Run `codex login` in a terminal and sign in, then check again.";
    assert_eq!(
        needs_said(&app).await,
        [(); 3].map(|()| Some(CODEX_FIRST.to_string()))
    );
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    assert!(seen.runs.is_empty());
    assert!(check_rows(&app).await.is_empty());

    // Signed in, Check again: its runs start as Codex's own command, in
    // its own project skills folder, on its own model, with the login
    // shell's environment and nothing of the session kelve started in.
    std::fs::remove_file(log(&app).join("signed-out")).unwrap();
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    assert_eq!(seen.checks, ["pair", "pair", "pair", "pair"]);
    assert_eq!(needs_said(&app).await, [None, None, None]);
    for run in &seen.runs {
        assert_eq!(run.agent, "codex");
        assert_eq!(run.model, "gpt-6.1-sol");
        assert_eq!(run.spec["agent"], "codex");
        let has = |name: &str| run.env.iter().any(|n| n == name);
        assert!(has("KELVE_TEST_PROFILE") && has("OPENAI_API_KEY"));
        assert_eq!(run.key, "sk-test-theirs");
        for never in ["CLAUDECODE", "CODEX_THREAD_ID", "ANTHROPIC_BASE_URL"] {
            assert!(!has(never), "{never} in {:?}", run.env);
        }
    }
    // Only the run with the part had it, where Codex reads a project's
    // skills.
    let pairs = seen.pairs(&named(&app).await);
    assert_eq!(pairs.len(), 4);
    for (with, without) in &pairs {
        assert_eq!(
            with.project,
            ["rust-errors-are-one-enum-with-a-message-for-each"]
        );
        assert!(without.project.is_empty(), "{:?}", without.project);
    }
    let view = one(&app).await;
    let verdict = part(&view, "Errors are one enum").verdict.clone().unwrap();
    assert_eq!(verdict.verdict, CheckVerdict::Changes);
    assert_eq!(
        verdict.checked_with.as_deref(),
        Some("Checked with Codex on GPT-6.1 Sol")
    );
    // It holds on that model, by its own name.
    assert_eq!(
        rust_track(&app).await.line,
        "1 part holds on GPT-6.1 Sol. 2 more for a verified score."
    );

    // A run of it that says it isn't signed in, though it said it was when
    // asked, makes the check wait the same way.
    check(&app, "Errors are one enum").await.unwrap();
    checks(&app, the_enum(), "signed-out", "enum").await;
    assert_eq!(needs_said(&app).await[0].as_deref(), Some(CODEX_FIRST));

    // They set kelve up with Claude Code instead: its checks are Claude
    // Code's from then on, its models and its words, with nothing kept of
    // what kelve found of Codex.
    kelve_server::check_runner::allow(&app.config.data, Some(kelve_core::hook::Agent::Claude))
        .unwrap();
    let settings = kelve_server::your_agent::settings(&app).await.unwrap();
    assert_eq!(settings.check_runs.as_deref(), Some("Claude Code"));
    assert_eq!(settings.check_model, "claude-sonnet-5-5");
    assert_eq!(settings.check_needs, None);
    assert_eq!(
        settings.check_models[0].label, "Sonnet 5.5",
        "{:?}",
        settings.check_models
    );
    check(&app, "Errors are one enum").await.unwrap();
    let seen = checks(&app, the_enum(), "follows", "enum").await;
    assert!(!seen.runs.is_empty());
    assert!(
        seen.runs
            .iter()
            .all(|r| r.agent == "claude" && r.model == "claude-sonnet-5-5"),
        "{:?}",
        seen.runs
    );
}

#[tokio::test]
async fn a_stopped_check_of_another_agent_says_its_stopping_too() {
    let app = with_codex().await;
    past_tasks(&app, 6).await;
    let recs = going_as(&app, 2, "stubborn").await;
    let (a, skill) = (app.clone(), rust_skill(&app).await);
    watch_it_stop(&app, &recs, async move {
        kelve_server::skill_checks::stop(&a, &skill).await.unwrap();
    })
    .await;
}

/// Each family's agent, with kelve's hook in its own settings, as the
/// person installed it: a check's run with the part gets it from kelve's
/// hook, as their own sessions get their skills, never as a skill of its
/// own in the copy; the run without gets the same hook, saying nothing; and
/// the verdict says the hook gave it, never that it loaded.
#[tokio::test]
async fn with_kelves_hook_a_run_gets_the_part_the_way_a_session_does_in_either_family() {
    for agent in [
        kelve_core::hook::Agent::Claude,
        kelve_core::hook::Agent::Codex,
    ] {
        let app = match agent {
            kelve_core::hook::Agent::Codex => with_codex().await,
            _ => with_rust().await,
        };
        kelve_server::hooks::set(agent, true, &app.config.agents_home, &app.config.claude_dir)
            .unwrap();
        past_tasks(&app, 6).await;
        check(&app, "Errors are one enum").await.unwrap();
        let seen = checks(&app, the_enum(), "follows", "enum").await;
        assert_eq!(
            seen.checks,
            ["pair", "pair", "pair", "pair"],
            "{}",
            agent.name()
        );
        let pairs = seen.pairs(&named(&app).await);
        assert_eq!(pairs.len(), 4);
        for (with, without) in &pairs {
            // Nothing in either copy's skills folder; the same hook, the
            // part only in what it gives the run with it.
            assert!(with.project.is_empty() && without.project.is_empty());
            let given = with.hook.as_ref().expect("the hook's file");
            let text = given["text"].as_str().unwrap();
            assert_eq!(given["kind"], "rust");
            assert!(text.starts_with("kelve: the person's own skills"), "{text}");
            assert!(
                text.contains("# Rust\n\n## How you like it\n\n### Errors are one enum"),
                "{text}"
            );
            assert!(!text.contains("Never unwrap"), "the part alone: {text}");
            assert_eq!(
                without.hook.as_ref().expect("the same hook")["text"],
                "",
                "{}",
                agent.name()
            );
            assert_eq!(with.personal, without.personal);
        }
        let mut conn = app.db.acquire().await.unwrap();
        let routes: Vec<Option<String>> = sqlx::query_scalar("select route from checks")
            .fetch_all(&mut *conn)
            .await
            .unwrap();
        drop(conn);
        assert!(
            routes.iter().all(|r| r.as_deref() == Some("hook")),
            "{routes:?}"
        );
        let v = part(&one(&app).await, "Errors are one enum")
            .verdict
            .clone()
            .unwrap();
        assert_eq!(v.verdict, CheckVerdict::Changes);
        assert_eq!(
            v.used.as_deref(),
            Some("kelve’s hook gave it the part in every run with it (4).")
        );
    }
}
