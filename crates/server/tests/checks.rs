//! Checking a part on the person's past work, as rebuilt in round two
//! (research/checks-design-round-two.md): a signal, runs prepared in kelve's
//! own folder and started by the jobs session, the verdict in code, the
//! blind judge, harm guards, and a part that changed nothing twice no longer
//! sent. The person's agent is a stand-in: it "runs" each run by writing
//! what their own agent would, reading their skills from its skills folder,
//! where kelve links them, and the project's from the run's copy. While a
//! part is checked, neither run reads it from the person's skills; only the
//! run with it reads it, in its copy.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::Path;

use axum::Json;
use axum::extract::{Path as UrlPath, State};
use kelve_core::views::{CheckVerdict, PartCheck, SkillView};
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

async fn with_rust() -> Shared {
    with_skill(RUST).await
}

/// A kelve with the Rust skill, whose parts are checked as each test asks:
/// checks run by themselves for new and changed parts, so the others are
/// taken as checked at their text already.
async fn with_skill(text: &str) -> Shared {
    let app = common::kelve(None).await;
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

/// How the stand-in agent behaves in a run.
#[derive(Clone, Copy)]
struct Agent {
    /// It makes errors an enum only when the part is in its skill, or always.
    always: bool,
    /// With the part, its change fails the project's tests.
    breaks: bool,
}

const FOLLOWS: Agent = Agent {
    always: false,
    breaks: false,
};

/// What the stand-in jobs session saw, job by job.
#[derive(Default)]
struct Seen {
    kinds: Vec<String>,
    specs: Vec<Value>,
    /// For each run, the person's own skills as its agent read them, and the
    /// skills it read from its copy of the project, by name.
    personal: Vec<String>,
    project: Vec<Vec<String>>,
}

/// Every skill in a skills folder, by its name, as an agent reads it,
/// following kelve's links.
fn skills_in(dir: &Path) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let text = std::fs::read_to_string(e.path().join("SKILL.md")).ok()?;
            Some((e.file_name().to_string_lossy().into_owned(), text))
        })
        .collect();
    out.sort();
    out
}

/// Does kelve's jobs as the stand-in jobs session: the signal it's told,
/// each run by writing what an agent with the skill installed in the run's
/// home would, and a judge by reading the question.
async fn jobs_session(
    app: &Shared,
    signal: Value,
    agent: Agent,
    judge: &dyn Fn(&str) -> &'static str,
) -> Seen {
    let mut seen = Seen::default();
    for _ in 0..200 {
        common::jobs(app).await;
        let Some(job) = agent::next(app, &caller()).await.unwrap() else {
            return seen;
        };
        seen.kinds.push(job.kind.clone());
        let answer = match job.kind.as_str() {
            "signal" => json!({ "signal": signal, "why": "The enum is what the part asks for." }),
            "compare" => {
                let mut specs = kelve_server::skill_checks::prepare(app, job.job, "claude", false)
                    .await
                    .unwrap();
                // A warm build offered first: left unbuilt, the runs start cold.
                if specs.len() == 1 && specs[0].get("run").is_none() {
                    assert!(
                        specs[0]["command"]
                            .as_str()
                            .unwrap()
                            .ends_with(specs[0]["warm"].as_str().unwrap())
                    );
                    specs = kelve_server::skill_checks::prepare(app, job.job, "claude", false)
                        .await
                        .unwrap();
                }
                let mut runs = Vec::new();
                for spec in &specs {
                    agent::progress(app, &caller(), job.job, agent::Run::Started)
                        .await
                        .unwrap();
                    let work = Path::new(spec["work"].as_str().unwrap());
                    // The person's own agent: their skills from its folder
                    // (from a temporary home's, when the check runs apart),
                    // and the project's from the copy.
                    let personal = match spec["home"].as_str() {
                        Some(home) => skills_in(&Path::new(home).join(".claude/skills")),
                        None => skills_in(&app.config.claude_dir.join("skills")),
                    };
                    let project = skills_in(&work.join(".claude/skills"));
                    seen.personal.push(
                        personal
                            .iter()
                            .map(|(_, t)| t.as_str())
                            .collect::<Vec<_>>()
                            .join("\n"),
                    );
                    seen.project
                        .push(project.iter().map(|(n, _)| n.clone()).collect());
                    let has_part = personal
                        .iter()
                        .chain(&project)
                        .any(|(_, t)| t.contains("### Errors are one enum"));
                    // It loads each skill it has for the work.
                    let loads: String = personal
                        .iter()
                        .chain(&project)
                        .map(|(n, _)| {
                            format!(
                                "{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"tool_use\",\"name\":\"Skill\",\"input\":{{\"skill\":\"{n}\"}}}}]}}}}\n"
                            )
                        })
                        .collect();
                    let enumed = has_part || agent.always;
                    std::fs::write(
                        work.join("src/errors.rs"),
                        if enumed {
                            "pub enum Error { Timeout, Status(u16) }\n"
                        } else {
                            "pub type Error = Box<dyn std::error::Error>;\n"
                        },
                    )
                    .unwrap();
                    let tokens = if has_part { 1200 } else { 1000 };
                    std::fs::write(
                        spec["outputs"]["transcript"].as_str().unwrap(),
                        format!(
                            "{loads}{{\"type\":\"result\",\"usage\":{{\"input_tokens\":{tokens},\"output_tokens\":0}}}}\n"
                        ),
                    )
                    .unwrap();
                    let tests = if has_part && agent.breaks {
                        "failed"
                    } else {
                        "passed"
                    };
                    std::fs::write(
                        spec["outputs"]["guards"].as_str().unwrap(),
                        json!({ "build": "passed", "tests": tests }).to_string(),
                    )
                    .unwrap();
                    agent::progress(app, &caller(), job.job, agent::Run::Finished)
                        .await
                        .unwrap();
                    runs.push(json!({ "run": spec["run"], "finished": true, "build": "passed", "tests": tests, "said": "Done." }));
                }
                seen.specs.extend(specs);
                json!({ "runs": runs })
            }
            "judge" => {
                let mut specs = kelve_server::skill_checks::prepare(app, job.job, "claude", false)
                    .await
                    .unwrap();
                // A warm build offered first: left unbuilt, the runs start cold.
                if specs.len() == 1 && specs[0].get("run").is_none() {
                    assert!(
                        specs[0]["command"]
                            .as_str()
                            .unwrap()
                            .ends_with(specs[0]["warm"].as_str().unwrap())
                    );
                    specs = kelve_server::skill_checks::prepare(app, job.job, "claude", false)
                        .await
                        .unwrap();
                }
                let prompt =
                    std::fs::read_to_string(specs[0]["task"]["prompt"].as_str().unwrap()).unwrap();
                json!({ "does": judge(&prompt) })
            }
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

fn no_judge(_: &str) -> &'static str {
    panic!("a judge wasn't needed")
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
    let seen = jobs_session(&app, the_enum(), FOLLOWS, &no_judge).await;
    // A signal, then a pair at a time, stopping at four wins: not all six tasks.
    assert_eq!(
        seen.kinds,
        ["signal", "compare", "compare", "compare", "compare"]
    );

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

    // Every run was prepared in kelve's own folder, the copy at the task's
    // start, and taken away once read.
    let runs = kelve_server::check_runs::dir(&app);
    for spec in &seen.specs {
        assert!(
            spec["folder"]
                .as_str()
                .unwrap()
                .starts_with(runs.to_str().unwrap())
        );
        assert!(
            !Path::new(spec["folder"].as_str().unwrap()).exists(),
            "taken away"
        );
        // Started by name through kelve's one script, inside Claude Code's
        // own sandbox.
        assert_eq!(
            spec["command"],
            format!(
                "{}/run.sh {}",
                runs.display(),
                spec["run"].as_str().unwrap()
            )
        );
        assert_eq!(spec["sandbox"]["by"], "Claude Code’s sandbox");
        assert_eq!(spec["isolation"]["repo"], "single-commit");
        // The person's own agent as it is: no temporary home, nothing carried.
        assert_eq!(spec["isolation"]["agent"], "yours");
        assert!(spec.get("home").is_none());
    }
    // While it was checked, neither run read the part in the person's own
    // skills, which kept their other parts; only the run with it read it,
    // in its copy, as a skill of its own.
    assert_eq!(seen.personal.len(), 8);
    for personal in &seen.personal {
        assert!(!personal.contains("### Errors are one enum"), "{personal}");
        assert!(personal.contains("### Never unwrap"), "{personal}");
    }
    let named = "rust-errors-are-one-enum-with-a-message-for-each".to_string();
    let with: Vec<&Vec<String>> = seen.project.iter().filter(|p| p.contains(&named)).collect();
    assert_eq!(with.len(), 4, "one run of each pair");
    assert!(
        seen.project
            .iter()
            .all(|p| p.is_empty() || *p == [named.clone()])
    );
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
    let always = Agent {
        always: true,
        breaks: false,
    };
    check(&app, "Errors are one enum").await.unwrap();
    let seen = jobs_session(&app, the_enum(), always, &no_judge).await;
    // Without the part it did it on two tasks: no more runs.
    assert_eq!(seen.kinds, ["signal", "compare", "compare"]);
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
    let seen = jobs_session(&app, the_enum(), always, &no_judge).await;
    assert!(
        !seen.kinds.contains(&"signal".to_string()),
        "the signal is kept for the text"
    );
    // Checked again, though it was sent: held back while it was checked.
    assert!(!seen.personal.is_empty());
    assert!(
        seen.personal
            .iter()
            .all(|p| !p.contains("### Errors are one enum"))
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
    let told = kelve_server::api::agent_loop::skills(
        State(app.clone()),
        kelve_server::auth::Agent,
        axum::extract::Query::try_from_uri(&"http://kelve/?name=rust".parse().unwrap()).unwrap(),
    )
    .await
    .unwrap()
    .0;
    let whole = told[0].markdown.clone().unwrap();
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
    let seen = jobs_session(&app, the_enum(), FOLLOWS, &no_judge).await;
    assert!(seen.personal.len() >= 8);
    // Each pair's two runs read the same of the person's own skills, the
    // other part's check or not; neither read the part its check was of,
    // which only the run with it read, alone, in its copy.
    for (i, pair) in seen.personal.chunks(2).enumerate() {
        assert_eq!(pair[0], pair[1], "pair {i}");
        let projects = &seen.project[i * 2..i * 2 + 2];
        let added: Vec<&String> = projects.iter().flatten().collect();
        assert_eq!(added.len(), 1, "{projects:?}");
        let heading = if added[0].starts_with("rust-bad-arguments") {
            "### Bad arguments exit 1"
        } else {
            "### Errors are one enum"
        };
        assert!(!pair[0].contains(heading), "pair {i}: {}", pair[0]);
        assert!(pair[0].contains("### Never unwrap"));
    }
    // While both were being checked, neither was in the person's skills.
    assert!(
        !seen.personal[0].contains("### Errors are one enum")
            && !seen.personal[0].contains("### Bad arguments exit 1")
    );
    assert!(
        seen.project
            .iter()
            .any(|p| p.iter().any(|n| n.starts_with("rust-bad-arguments")))
    );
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
    let seen = jobs_session(&app, the_enum(), FOLLOWS, &no_judge).await;
    for spec in &seen.specs {
        assert_eq!(spec["isolation"]["agent"], "a temporary home");
        assert!(
            spec["isolation"]["why"]
                .as_str()
                .unwrap()
                .contains("has its own copy of this part"),
            "{spec}"
        );
        assert!(spec["home"].as_str().is_some());
    }
    // Neither run's home had the part; the run with it had it in its copy.
    assert!(
        seen.personal
            .iter()
            .all(|p| !p.contains("### Errors are one enum") && p.contains("### Never unwrap"))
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
    common::jobs(&app).await;
    let job = agent::next(&app, &caller()).await.unwrap().unwrap();
    agent::hand_in(
        &app,
        &caller(),
        job.job,
        json!({ "signal": the_enum(), "why": "x" }),
    )
    .await
    .unwrap();
    common::jobs(&app).await;
    let job = agent::next(&app, &caller()).await.unwrap().unwrap();
    let specs = kelve_server::skill_checks::prepare(&app, job.job, "claude", false)
        .await
        .unwrap();
    let mut runs = Vec::new();
    for spec in &specs {
        std::fs::write(
            spec["outputs"]["transcript"].as_str().unwrap(),
            "{\"type\":\"result\",\"is_error\":true,\"result\":\"Not logged in · Please run /login\"}\n",
        )
        .unwrap();
        runs.push(
            json!({ "run": spec["run"], "finished": true, "build": "none", "tests": "none" }),
        );
    }
    agent::hand_in(&app, &caller(), job.job, json!({ "runs": runs }))
        .await
        .unwrap();
    common::jobs(&app).await;
    let errors = part(&one(&app).await, "Errors are one enum").clone();
    assert_eq!(errors.check, PartCheck::NotChecked);
    assert_eq!(
        errors.hint,
        "Your agent couldn’t sign in for this check’s runs. Sign it in where your jobs session runs, then check again."
    );
    assert!(
        !kelve_server::skill_checks::asks_for_token(&app)
            .await
            .unwrap()
    );
    assert!(sent_now(&app).await.contains("### Errors are one enum"));
    assert!(linked(&app).contains("### Errors are one enum"));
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
    let seen = jobs_session(&app, the_enum(), FOLLOWS, &no_judge).await;
    assert_eq!(
        seen.kinds,
        ["signal", "compare", "compare", "compare", "compare"]
    );
    // Each task asks what its commit asked, never how, from the commit's
    // parent, kept as the commit.
    let request = std::fs::read_to_string(Path::new(
        seen.specs[0]["task"]["request"].as_str().unwrap(),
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
    // The judge sees A and B only, and says which made errors an enum.
    let judge = |prompt: &str| -> &'static str {
        assert!(
            !prompt.contains("with the part") && !prompt.contains("without"),
            "blind"
        );
        let a = prompt
            .split("Change A:")
            .nth(1)
            .unwrap()
            .split("Change B:")
            .next()
            .unwrap();
        if a.contains("pub enum Error") {
            "a"
        } else {
            "b"
        }
    };
    let seen = jobs_session(&app, Value::Null, FOLLOWS, &judge).await;
    // No screen without a signal; each pair judged in both orders.
    assert_eq!(seen.kinds.iter().filter(|k| *k == "judge").count(), 8);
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
    let _ = jobs_session(&app, Value::Null, FOLLOWS, &|_| "a").await;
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
    let seen = jobs_session(&app, the_enum(), FOLLOWS, &no_judge).await;
    assert_eq!(seen.kinds, ["signal", "compare", "compare"]);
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
    let breaks = Agent {
        always: false,
        breaks: true,
    };
    let seen = jobs_session(&app, the_enum(), breaks, &no_judge).await;
    assert_eq!(seen.kinds.len(), 3, "two tasks show it");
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

#[tokio::test]
async fn a_checks_runs_never_count_as_the_persons_work() {
    let app = with_rust().await;
    past_tasks(&app, 1).await;
    check(&app, "Errors are one enum").await.unwrap();
    common::jobs(&app).await;
    let job = agent::next(&app, &caller()).await.unwrap().unwrap();
    agent::hand_in(
        &app,
        &caller(),
        job.job,
        json!({ "signal": the_enum(), "why": "x" }),
    )
    .await
    .unwrap();
    common::jobs(&app).await;
    let job = agent::next(&app, &caller()).await.unwrap().unwrap();
    assert_eq!(job.kind, "compare");
    let specs = kelve_server::skill_checks::prepare(&app, job.job, "claude", false)
        .await
        .unwrap();
    let work = specs[0]["work"].as_str().unwrap().to_string();
    // The jobs session's hook sees it edit a run's file: kelve keeps nothing,
    // and asks for no hand-over.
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
    // An unknown agent can't run them, and says which can.
    let no = kelve_server::skill_checks::prepare(&app, job.job, "kiro", false)
        .await
        .unwrap_err();
    assert!(
        no.message.contains("claude, codex, gemini"),
        "{}",
        no.message
    );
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
    let always = Agent {
        always: true,
        breaks: false,
    };
    let seen = jobs_session(&app, the_enum(), always, &no_judge).await;
    // One run without the part, on the work it came from, and it's settled.
    assert_eq!(seen.kinds, ["signal", "compare"]);
    assert_eq!(seen.specs.len(), 1, "the screen is one run");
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
    let seen = jobs_session(&app, the_enum(), FOLLOWS, &no_judge).await;
    // The screen, then four held-out tasks.
    assert_eq!(
        seen.kinds,
        [
            "signal", "compare", "compare", "compare", "compare", "compare"
        ]
    );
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
