//! Home and the debrief, as the person uses them: the agent hands its work
//! over and writes the debrief; home asks the person to read it; they agree,
//! ask for a decision another way, have their agent look into one, ask for
//! an idea to be explained or say they know it, and send it, which keeps
//! asks their agent to learn. A
//! small change can be debriefed anyway, and a debrief that failed asked for
//! again. The change view shows each file whole, each decision beside its
//! lines.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::Path;

use axum::Json;
use axum::extract::{Path as UrlPath, Query, State};
use kelve_core::views::{
    DebriefLineKind, DebriefState, DecisionStatus, HomeAskKind, HomeState, TimelineKind,
};
use kelve_server::api::agent::{OpenIn, open};
use kelve_server::api::debriefs::{self as api, FindIn, NameIn, PathIn};
use kelve_server::auth::{Agent, Me};
use kelve_server::state::Shared;
use kelve_server::teach;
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

const RETRY: &str = "const MOST_TRIES: u32 = 5;

pub fn again(tries: u32) -> bool {
    tries < MOST_TRIES
}

pub fn wait(tries: u32) -> u64 {
    1 << tries
}
";

const DEBRIEF: &str = "---
kelve: debrief/1
title: Retry failed downloads
---

## What it did

When a download fails because the network dropped, fetch [tries again](src/retry.rs:1-5), up to 5 times.

## How it works

Every download asks `again()`, in `src/retry.rs`, whether to try once more.

## Decisions

### Stop after 5 tries
- from: its own call
- lines: src/retry.rs 1-5
- could have: a flag for how many
- rests on: Exponential backoff

Long enough to [ride out a short outage](src/retry.rs:1-5).

### Double the wait each time
- from: what you said
- lines: src/retry.rs 7-9
- rests on: Exponential backoff, Jitter

Doubling [gives a struggling server room](src/retry.rs:7-9) to recover.

### Fetch asks before it tries again
- from: its own call
- lines: src/fetch.rs 1

So a failure that won't pass [fails at once](src/fetch.rs:1).

## How it went about it

### Write the wait by hand
- lines: src/retry.rs 7-9
- could have: the backoff crate
- ask: When is a crate worth it, rather than a few lines by hand?
- draft: By hand while it fits on a screen; a crate once it needs more than a loop.
- way: the way it's done here
- way: the other way, next time
- heading: Write the wait by hand
- section: How you like it

No new dependency, for a [few lines](src/retry.rs:7-9) of [[exponential backoff]], which the project can write and read for itself.

## What it rests on

- **Exponential backoff:** waiting longer after each failure.
- **Jitter:** a little randomness added to a wait.
";

/// A repository with the agent's work on a branch, handed over in kelve:
/// the handover's id.
async fn handed_over(app: &Shared) -> (std::path::PathBuf, i64) {
    let dir = common::folder(&[
        ("src/fetch.rs", "pub fn fetch() {}\n"),
        ("README.md", "# Fetch\n"),
    ]);
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    git(&dir, &["checkout", "-q", "-b", "retry"]);
    std::fs::write(dir.join("src/retry.rs"), RETRY).unwrap();
    std::fs::write(dir.join("src/fetch.rs"), "pub fn fetch() { again(0); }\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Retry"]);
    // Debriefs only when the person asks: what's tested here is the person's
    // side, with the debrief written by hand (`written`).
    let mut settings = (*app.settings()).clone();
    settings.debriefs = kelve_core::due::DebriefsWhen::OnlyAsked;
    app.save_settings(settings).await.unwrap();
    let asked: OpenIn = serde_json::from_value(json!({
        "what": "worktree",
        "path": dir.display().to_string(),
        "base": "main",
        "title": "Retry failed downloads",
        "said": "Downloads retry.",
        "agent": "stand-in-agent",
    }))
    .unwrap();
    let _ = open(State(app.clone()), Agent, Json(asked)).await.unwrap();
    let mut conn = app.db.acquire().await.unwrap();
    let h = kelve_store::handovers::latest_in(&mut conn, &dir.display().to_string(), 0)
        .await
        .unwrap()
        .expect("handed over");
    (dir, h.id)
}

/// The agent's debrief of a handover, written and kept: its id.
async fn written(app: &Shared, handover: i64, root: &Path) -> i64 {
    let mut conn = app.db.acquire().await.unwrap();
    let id =
        kelve_store::debriefs::for_handover(&mut conn, handover, &root.display().to_string(), "s")
            .await
            .unwrap();
    kelve_store::debriefs::written(&mut conn, id, "Retry failed downloads", "small", DEBRIEF)
        .await
        .unwrap();
    id
}

#[tokio::test]
async fn someone_new_has_nothing_to_pick_on_home() {
    let app = common::kelve(None).await;
    // No first skill to pick, and no example: the first run starts from
    // their latest work, as their agent opens kelve (`earlier`).
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(home.state, HomeState::Empty);
    assert!(home.next.is_none(), "{:?}", home.next);
    assert!(home.first_run.is_none());
    assert!(home.tracks.is_empty());
    assert!(home.days.is_empty());
}

#[tokio::test]
async fn home_tells_what_there_is_and_opens_where_its_done() {
    let app = common::kelve(None).await;
    let (dir, h) = handed_over(&app).await;
    // Handed over with nothing to teach: home has nothing to show of it.
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(home.state, HomeState::Normal);
    assert!(home.next.is_none(), "nothing to tell: no top line");
    assert!(home.days.is_empty(), "{:?}", home.days);

    let id = written(&app, h, &dir).await;
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    let next = home.next.clone().unwrap();
    // Its questions teach the skill for its kind of work: ↵ opens them.
    assert_eq!(next.kind, HomeAskKind::Teach);
    assert_eq!(next.title, "Teach Rust");
    assert_eq!(next.sub, "Questions from your work, best first.");
    assert_eq!(next.go.as_deref(), Some("Open Rust’s questions"));
    assert_eq!(next.to.as_deref(), Some("teach/rust"));
    let next_teach = next.clone();
    // On the timeline, the work handed over, to open.
    let line = &home.days[0].items[0];
    assert_eq!(line.kind, TimelineKind::Pile);
    assert_eq!(line.title, "Handed over: Retry failed downloads");
    assert_eq!(line.to, Some(format!("q/{id}")));

    // The person asks for more: their agent is at work.
    {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::handovers::keep_message(
            &mut conn,
            "s",
            "claude",
            &dir.display().to_string(),
            "Retry 429 too.",
        )
        .await
        .unwrap();
    }
    // kelve's hook told it of that message, but isn't in the agent's
    // settings now: home says so first, and opens settings.
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(home.state, HomeState::Attention);
    let next = home.next.unwrap();
    assert_eq!(
        next.title,
        "kelve’s hook is gone from Claude Code’s settings"
    );
    assert_eq!(next.to.as_deref(), Some("settings/agent"));
    // Seen: asked again tomorrow.
    let home = api::later(
        State(app.clone()),
        Me,
        Json(api::LaterIn { ask: "hook".into() }),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(home.state, HomeState::Working);
    // While it works, teaching the skill is still the top line.
    assert_eq!(
        home.next.as_ref().map(|n| n.id.clone()),
        Some(next_teach.id.clone())
    );
    // Opened: nothing else to tell, until something new comes.
    let home = api::later(
        State(app.clone()),
        Me,
        Json(api::LaterIn { ask: next_teach.id }),
    )
    .await
    .unwrap()
    .0;
    assert!(home.next.is_none(), "{:?}", home.next);
}

#[tokio::test]
async fn while_the_agent_writes_home_tells_nothing_and_then_opens_its_questions() {
    let app = common::kelve(None).await;
    let (dir, h) = handed_over(&app).await;
    // The debrief waits for the agent to write it: the line under the
    // agent's name says what's doing kelve's jobs, so the top line is quiet.
    {
        let mut conn = app.db.acquire().await.unwrap();
        kelve_store::debriefs::for_handover(&mut conn, h, &dir.display().to_string(), "")
            .await
            .unwrap();
        // The agent's call to kelve was minutes ago, so it isn't working.
        sqlx::query("update agents set last_seen_at = last_seen_at - 3 * 60 * 1000")
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(home.state, HomeState::Normal);
    assert!(home.next.is_none(), "{home:?}");
    // Written: its questions are there to open.
    written(&app, h, &dir).await;
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(
        home.next.as_ref().map(|n| n.kind),
        Some(HomeAskKind::Teach),
        "{home:?}"
    );
}

#[tokio::test]
async fn a_debrief_reads_from_its_markdown_and_the_change_handed_over() {
    let app = common::kelve(None).await;
    let (dir, h) = handed_over(&app).await;
    let id = written(&app, h, &dir).await;
    let v = kelve_server::debriefs::view(&app, id).await.unwrap();
    assert_eq!(v.state, DebriefState::Ready);
    assert_eq!(v.title, "Retry failed downloads");
    assert_eq!(v.files, 2);
    assert!(v.did.starts_with("When a download fails"));
    // Calls written as decisions, as debriefs once were, are there to teach from too.
    assert_eq!(v.approach.len(), 4);
    let d = &v.approach[0];
    assert_eq!(d.title, "Stop after 5 tries");
    assert_eq!(d.place, "src/retry.rs, lines 1 to 5");
    assert_eq!(d.status, DecisionStatus::YourCall);
    assert_eq!(d.lang.as_deref(), Some("rust"));
    assert_eq!(d.code.len(), 5);
    assert!(d.code.iter().all(|l| l.kind == DebriefLineKind::Added));
    assert!(d.teaching.is_some(), "every call can be taught from");
    let a = &v.approach[3];
    assert_eq!(a.title, "Write the wait by hand");
    assert_eq!(a.n, 4);
    assert_eq!(
        a.ask.as_deref(),
        Some("When is a crate worth it, rather than a few lines by hand?")
    );
    let skill = &a.teaching.as_ref().unwrap().skill;
    assert_eq!((skill.title.as_str(), skill.new), ("Rust", true));
    assert_eq!(v.ideas.len(), 2);
    assert!(v.ideas.iter().all(|i| i.new_to_you));
    // Files by folder, those with decisions first.
    assert_eq!(v.folders[0].name, "src/");
    assert_eq!(v.folders[0].files[0].path, "src/fetch.rs");
    assert_eq!(v.folders[0].files[1].decisions, [1, 2, 4]);
    assert_eq!(
        v.on_send[0].text,
        "Nothing goes into your skills this time, and that’s fine."
    );

    // The change view: every file, whole, each decision beside its lines.
    let c = api::change(State(app.clone()), Me, UrlPath(id))
        .await
        .unwrap()
        .0;
    assert_eq!(c.folders.iter().map(|f| f.files.len()).sum::<usize>(), 2);
    let f = api::diff(
        State(app.clone()),
        Me,
        UrlPath(id),
        Query(PathIn {
            path: "src/fetch.rs".into(),
        }),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(f.kind, "changed");
    let kinds: Vec<DebriefLineKind> = f.lines.iter().map(|l| l.kind).collect();
    assert_eq!(kinds, [DebriefLineKind::Removed, DebriefLineKind::Added]);
    assert_eq!((f.notes[0].n, f.notes[0].at), (3, 2));
    let r = api::diff(
        State(app.clone()),
        Me,
        UrlPath(id),
        Query(PathIn {
            path: "src/retry.rs".into(),
        }),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(r.kind, "new");
    assert_eq!(
        r.notes.iter().map(|n| (n.n, n.at)).collect::<Vec<_>>(),
        [(1, 1), (2, 7), (4, 7)]
    );
    assert!(
        api::diff(
            State(app.clone()),
            Me,
            UrlPath(id),
            Query(PathIn {
                path: "nope".into()
            })
        )
        .await
        .is_err()
    );
}

#[tokio::test]
async fn beside_a_debrief_a_file_or_a_name_is_found_and_where_its_defined_and_used() {
    let app = common::kelve(None).await;
    let (dir, h) = handed_over(&app).await;
    let id = written(&app, h, &dir).await;
    // Later work doesn't change what was handed over.
    std::fs::write(dir.join("src/later.rs"), "pub fn again() {}\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Later"]);
    let name = |name: &str, path: &str| {
        Query(NameIn {
            name: name.into(),
            path: path.into(),
        })
    };
    let find = |q: &str| Query(FindIn { q: q.into() });
    let path = |p: &str| Query(PathIn { path: p.into() });

    // A few letters: the change's files, then names, then the rest.
    let f = api::find(State(app.clone()), Me, UrlPath(id), find("re"))
        .await
        .unwrap()
        .0;
    assert!(f.whole);
    assert_eq!(
        (f.found[0].path.as_str(), f.found[0].changed),
        ("src/retry.rs", true)
    );
    assert!(f.found.iter().any(|h| h.path == "README.md" && !h.changed));
    assert!(!f.found.iter().any(|h| h.path == "src/later.rs"));
    let n = api::find(State(app.clone()), Me, UrlPath(id), find("again"))
        .await
        .unwrap()
        .0;
    let again = n.found.iter().find(|h| h.name.is_some()).unwrap();
    assert_eq!(
        (
            again.name.as_deref(),
            again.kind.as_deref(),
            again.path.as_str(),
            again.line
        ),
        (Some("again"), Some("function"), "src/retry.rs", Some(3))
    );

    // Where it's defined, and every place it's used.
    let d = api::defined(
        State(app.clone()),
        Me,
        UrlPath(id),
        name("again", "src/fetch.rs"),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(d.places.len(), 1);
    assert_eq!(
        (d.places[0].path.as_str(), d.places[0].line),
        ("src/retry.rs", 3)
    );
    let u = api::used(
        State(app.clone()),
        Me,
        UrlPath(id),
        name("again", "src/fetch.rs"),
    )
    .await
    .unwrap()
    .0;
    let at: Vec<(&str, u32, bool)> = u
        .places
        .iter()
        .map(|p| (p.path.as_str(), p.line, p.defines.is_some()))
        .collect();
    assert_eq!(at, [("src/retry.rs", 3, true), ("src/fetch.rs", 1, false)]);
    let names = api::names(State(app.clone()), Me, UrlPath(id), path("src/fetch.rs"))
        .await
        .unwrap()
        .0;
    assert_eq!(names, ["again", "fetch"]);

    // A file the work didn't change opens as it was handed over.
    let readme = api::diff(State(app.clone()), Me, UrlPath(id), path("README.md"))
        .await
        .unwrap()
        .0;
    assert_eq!(readme.kind, "unchanged");
    assert!(readme.shown);
    assert_eq!(readme.lines.len(), 1);
    assert_eq!(readme.lines[0].kind, DebriefLineKind::Context);
    assert!(
        api::diff(State(app.clone()), Me, UrlPath(id), path("src/later.rs"))
            .await
            .is_err()
    );

    // The same for work handed over with no debrief.
    let hf = api::handover_find(State(app.clone()), Me, UrlPath(h), find("readme"))
        .await
        .unwrap()
        .0;
    assert_eq!(hf.found[0].path, "README.md");
}

#[tokio::test]
async fn a_small_change_can_be_debriefed_and_a_failed_one_asked_for_again() {
    let app = common::kelve(None).await;
    let (_, h) = handed_over(&app).await;
    let asked = api::debrief_it(State(app.clone()), Me, UrlPath(h))
        .await
        .unwrap()
        .0;
    let id: i64 = asked.id.parse().unwrap();
    let v = kelve_server::debriefs::view(&app, id).await.unwrap();
    assert_eq!(v.state, DebriefState::Waiting);
    assert_eq!(v.steps[0].text, "Waiting for your agent");
    assert_eq!(v.steps[1].text, "Reading the 2 files");
    // Asked of the agent at once, by the agent loop.
    {
        let mut conn = app.db.acquire().await.unwrap();
        let asked: Vec<(String, String)> =
            sqlx::query_as("select kind, state from asks where kind = 'debrief'")
                .fetch_all(&mut *conn)
                .await
                .unwrap();
        assert_eq!(asked, [("debrief".to_string(), "waiting".to_string())]);
    }
    // Asked twice, it's the same debrief.
    let twice = api::debrief_it(State(app.clone()), Me, UrlPath(h))
        .await
        .unwrap()
        .0;
    assert_eq!(twice.id, asked.id);

    // The agent got it wrong twice: home needs the person.
    {
        let mut conn = app.db.acquire().await.unwrap();
        for _ in 0..kelve_store::debriefs::MOST_TRIES {
            kelve_store::debriefs::wrong(&mut conn, id, "The debrief has no title.")
                .await
                .unwrap();
        }
    }
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(home.state, HomeState::Attention);
    let next = home.next.unwrap();
    assert_eq!(next.kind, HomeAskKind::Stalled);
    assert_eq!(
        next.title,
        "Your agent stopped before it asked about Retry failed downloads"
    );
    assert_eq!(next.id, format!("again:{id}"));
    assert_eq!(
        next.to,
        Some(format!("q/{id}")),
        "asked for again on its question's page"
    );
    let v = kelve_server::debriefs::view(&app, id).await.unwrap();
    assert_eq!(v.state, DebriefState::Failed);
    assert_eq!(v.problems, ["The debrief has no title."]);
    let page = teach::handed_over(&app, id).await.unwrap();
    assert!(page.stopped && !page.writing);
    let page = api::again(State(app.clone()), Me, UrlPath(id))
        .await
        .unwrap()
        .0;
    assert!(
        page.writing && !page.stopped,
        "its question is asked for again"
    );
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(home.state, HomeState::Normal);
    assert!(home.next.is_none(), "{:?}", home.next);
}
