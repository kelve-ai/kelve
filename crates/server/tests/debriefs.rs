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
    AnswerState, DebriefLineKind, DebriefState, DecisionStatus, FirstSkillIn, HomeAskKind,
    HomeState, SendKind, TimelineKind,
};
use kelve_server::api::agent::{OpenIn, open};
use kelve_server::api::debriefs::{
    self as api, FindIn, ForgetIn, IdeaIn, LookIn, NameIn, PathIn, ReachIn, TeachIn,
};
use kelve_server::auth::{Agent, Me};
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

async fn jobs(app: &Shared) -> Vec<(String, String)> {
    let mut conn = app.db.acquire().await.unwrap();
    sqlx::query_as("select kind, key from jobs where kind like 'v2.%' order by id")
        .fetch_all(&mut *conn)
        .await
        .unwrap()
}

#[tokio::test]
async fn home_offers_the_example_until_its_been_opened() {
    let app = common::kelve(None).await;
    // Someone new picks what their agent gets better at first, on home.
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(home.next.as_ref().map(|n| n.kind), Some(HomeAskKind::Pick));
    assert!(home.pick.as_ref().is_some_and(|p| !p.kinds.is_empty()));
    kelve_server::your_agent::choose_first(
        &app,
        FirstSkillIn {
            work: "rust".into(),
        },
    )
    .await
    .unwrap();
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert!(home.pick.is_none());
    assert_eq!(home.next.map(|n| n.id).as_deref(), Some("example"));

    let opened = serde_json::from_value(json!({ "hintSeen": "example" })).unwrap();
    let _ = kelve_server::api::settings::post(State(app.clone()), Me, Json(opened))
        .await
        .unwrap();
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(home.state, HomeState::Empty, "still new here");
    assert!(home.next.is_none(), "nothing to do yet");
}

#[tokio::test]
async fn home_starts_empty_then_asks_for_the_debrief_in_the_agents_words() {
    let app = common::kelve(None).await;
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(home.state, HomeState::Empty);
    assert_eq!(home.status, "New here");
    assert_eq!(
        home.next.as_ref().map(|n| n.title.as_str()),
        Some("What should I get better at first?")
    );
    // Put off, it asks again in a week: the example is next.
    let home = api::later(
        State(app.clone()),
        Me,
        Json(api::LaterIn {
            ask: "pick-first".into(),
        }),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(
        home.next.as_ref().map(|n| n.title.as_str()),
        Some("Try the example")
    );
    assert!(home.days.is_empty());

    let (dir, h) = handed_over(&app).await;
    // Handed over with nothing to teach: it adds to no pile, so home has
    // nothing to show of it.
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(home.state, HomeState::Normal);
    assert!(home.next.is_none(), "nothing to do: no next line");
    assert_eq!(home.status, "All set");
    assert!(home.days.is_empty(), "{:?}", home.days);

    let id = written(&app, h, &dir).await;
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(home.status, "Waiting for you");
    let next = home.next.clone().unwrap();
    // Its choices teach the skill for its kind of work, a skill they haven't got yet.
    assert_eq!(next.kind, HomeAskKind::Teach);
    assert_eq!(next.title, "Start your Rust skill");
    assert!(
        next.sub.ends_with("What you answer becomes the skill."),
        "{}",
        next.sub
    );
    assert_eq!(next.to.as_deref(), Some("teach/rust"));
    assert_eq!(home.teach[0].skill.name, "rust");
    let next_teach = next.clone();
    // On the timeline, what it added to the pile, not a debrief to open.
    let line = &home.days[0].items[0];
    assert_eq!(line.kind, TimelineKind::Pile);
    assert_eq!(line.title, "Started a pile for a new skill: Rust");
    assert_eq!(line.to.as_deref(), Some("teach/rust"));
    assert!(
        home.days.iter().flat_map(|d| &d.items).all(|i| !matches!(
            i.kind,
            TimelineKind::Debrief | TimelineKind::Small | TimelineKind::Done
        )),
        "no debriefs on home"
    );
    let _ = id;

    // The person asks for more: their agent is at work, with a clock.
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
    // settings now: home says so first.
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(home.state, HomeState::Attention);
    let next = home.next.unwrap();
    assert_eq!(next.title, "Put kelve’s hook back");
    assert_eq!(
        next.sub,
        "It’s gone from Claude Code’s settings, so I can’t send you debriefs."
    );
    assert_eq!(next.alt, "Not now");
    // Not now: asked again tomorrow.
    let home = api::later(
        State(app.clone()),
        Me,
        Json(api::LaterIn { ask: "hook".into() }),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(home.state, HomeState::Working);
    assert!(home.working_since.is_some());
    // While it works, teaching the skill is still the next thing.
    assert_eq!(
        home.next.as_ref().map(|n| n.id.clone()),
        Some(next_teach.id.clone())
    );
    // Put off: nothing else is next, until something new comes. What to get
    // better at first was put off at the start, for a week.
    let home = api::later(
        State(app.clone()),
        Me,
        Json(api::LaterIn { ask: next_teach.id }),
    )
    .await
    .unwrap()
    .0;
    assert!(home.next.is_none(), "{:?}", home.next);
    let _ = id;
}

#[tokio::test]
async fn home_is_all_set_while_jobs_wait_for_the_agent_and_waits_when_it_waits_on_you() {
    let app = common::kelve(None).await;
    let (dir, h) = handed_over(&app).await;
    // The debrief waits for the agent to write it: the person can tell it to
    // start, but nothing waits on them.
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
    assert_eq!(
        home.next.as_ref().map(|n| n.kind),
        Some(HomeAskKind::Jobs),
        "{home:?}"
    );
    assert_eq!(home.status, "All set");
    // Written: now it waits on the person.
    written(&app, h, &dir).await;
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(
        home.next.as_ref().map(|n| n.kind),
        Some(HomeAskKind::Teach),
        "{home:?}"
    );
    assert_eq!(home.status, "Waiting for you");
}

#[tokio::test]
async fn a_debrief_reads_from_its_markdown_and_the_change_handed_over() {
    let app = common::kelve(None).await;
    let (dir, h) = handed_over(&app).await;
    let id = written(&app, h, &dir).await;
    let v = api::one(State(app.clone()), Me, UrlPath(id))
        .await
        .unwrap()
        .0;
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
async fn the_person_goes_through_each_choice_and_sends_it() {
    let app = common::kelve(None).await;
    let (dir, h) = handed_over(&app).await;
    let id = written(&app, h, &dir).await;

    // How far they've got is kept, and never goes back.
    let reach = |reached: u32| {
        api::reach(
            State(app.clone()),
            Me,
            UrlPath(id),
            Json(ReachIn { reached }),
        )
    };
    assert_eq!(reach(2).await.unwrap().0.reached, 2);
    assert_eq!(reach(1).await.unwrap().0.reached, 2);

    // Look into it: research waits for the agent.
    let v = api::look_into(
        State(app.clone()),
        Me,
        UrlPath(id),
        Json(LookIn {
            n: 3,
            question: "Should fetch retry 429 too?".into(),
        }),
    )
    .await
    .unwrap()
    .0;
    let d = &v.approach[2];
    assert_eq!(d.status, DecisionStatus::Researching);
    assert_eq!(d.question, "Should fetch retry 429 too?");
    assert_eq!(d.research.as_ref().unwrap().state, AnswerState::Asked);
    assert!(
        api::look_into(
            State(app.clone()),
            Me,
            UrlPath(id),
            Json(LookIn {
                n: 3,
                question: " ".into()
            })
        )
        .await
        .is_err(),
        "a question is needed"
    );
    // Home says what waits for the agent, once teaching is put off.
    let teach = api::home(State(app.clone()), Me)
        .await
        .unwrap()
        .0
        .next
        .unwrap();
    assert_eq!(teach.kind, HomeAskKind::Teach);
    let home = api::later(State(app.clone()), Me, Json(api::LaterIn { ask: teach.id }))
        .await
        .unwrap()
        .0;
    let next = home.next.unwrap();
    assert_eq!(next.kind, HomeAskKind::Jobs);
    assert_eq!(
        next.sub,
        "Next time I work, I’ll look into your question. To start now, tell me: Do kelve’s jobs."
    );

    // Explain: once for the same code.
    let v = api::explain(
        State(app.clone()),
        Me,
        UrlPath(id),
        Json(IdeaIn {
            idea: "Jitter".into(),
        }),
    )
    .await
    .unwrap()
    .0;
    let jitter = v.ideas.iter().find(|i| i.name == "Jitter").unwrap();
    assert_eq!(
        jitter.explanation.as_ref().unwrap().state,
        AnswerState::Asked
    );
    let _ = api::explain(
        State(app.clone()),
        Me,
        UrlPath(id),
        Json(IdeaIn {
            idea: "jitter".into(),
        }),
    )
    .await
    .unwrap();
    // I know this: in marks.md, so it's new to them nowhere.
    let v = api::know(
        State(app.clone()),
        Me,
        UrlPath(id),
        Json(IdeaIn {
            idea: "Exponential backoff".into(),
        }),
    )
    .await
    .unwrap()
    .0;
    assert!(!v.ideas[0].new_to_you);
    assert!(kelve_server::spec::read(&app).contains(&"Exponential backoff".to_string()));

    let kinds: Vec<String> = jobs(&app).await.into_iter().map(|(k, _)| k).collect();
    assert_eq!(kinds, ["v2.research", "v2.explain"]);

    // A draft keeps itself, and goes nowhere until it's taught.
    let key = "approach:Write the wait by hand".to_string();
    let teach = |words: &str, taught: bool| {
        api::teach(
            State(app.clone()),
            Me,
            UrlPath(id),
            Json(TeachIn {
                key: key.clone(),
                words: words.to_string(),
                taught,
                target: None,
            }),
        )
    };
    let v = teach("Prefer a crate when", false).await.unwrap().0;
    assert_eq!(
        v.approach[3].teaching.as_ref().unwrap().words,
        "Prefer a crate when"
    );
    assert!(
        v.on_send
            .iter()
            .any(|l| l.text.starts_with("You started teaching me"))
    );
    assert!(
        teach(" ", true).await.is_err(),
        "there's nothing to teach yet"
    );
    let v = teach("Prefer a crate when it's small.", true)
        .await
        .unwrap()
        .0;
    assert!(v.approach[3].teaching.as_ref().unwrap().taught);

    // What happens when it's sent.
    let lines: Vec<(SendKind, &str)> = v
        .on_send
        .iter()
        .map(|l| (l.kind, l.text.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            (
                SendKind::NewSkill,
                "What you taught me goes into a new Rust skill, next time I work."
            ),
            (
                SendKind::Research,
                "I’ll look into 1 thing next time I work. You don’t have to wait: home will tell you when it’s ready."
            ),
        ]
    );

    let v = api::send(State(app.clone()), Me, UrlPath(id))
        .await
        .unwrap()
        .0;
    assert_eq!(v.state, DebriefState::Sent);
    assert!(v.sent_at.is_some());
    // What it taught, before the agent puts it in a skill: nothing to check yet.
    assert_eq!(v.became.len(), 1);
    assert_eq!(v.became[0].heading, "Prefer a crate when it's small.");
    assert!(!v.became[0].placed);
    assert_eq!(v.check, None);
    assert_eq!(v.on_send[0].action.as_deref(), Some("See your skills"));
    assert_eq!(v.on_send[1].action.as_deref(), Some("Open the debrief"));
    let keys: Vec<String> = jobs(&app).await.into_iter().map(|(_, k)| k).collect();
    assert!(keys.contains(&format!("v2.learn:debrief:{id}")), "{keys:?}");

    // Sent, it can't change.
    assert!(teach("Something else.", true).await.is_err());
    // On home, it's done, and with work behind it, your agent asks what to get better at first.
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    // What waits for the agent first, then what to get better at first.
    let jobs_next = home.next.unwrap();
    assert_eq!(jobs_next.kind, HomeAskKind::Jobs);
    let home = api::later(
        State(app.clone()),
        Me,
        Json(api::LaterIn { ask: jobs_next.id }),
    )
    .await
    .unwrap()
    .0;
    let next = home.next.unwrap();
    assert_eq!(next.kind, HomeAskKind::Pick);
    assert!(home.pick.is_some());
    assert_eq!(home.status, "Waiting for you", "a question put to them");
    assert!(
        home.days
            .iter()
            .flat_map(|d| &d.items)
            .all(|i| i.kind != TimelineKind::Done)
    );
    // Not now: the ask holds off for a week, not until the next handover.
    let home = api::later(State(app.clone()), Me, Json(api::LaterIn { ask: next.id }))
        .await
        .unwrap()
        .0;
    assert!(home.next.is_none_or(|n| n.kind != HomeAskKind::Pick));
    assert!(
        app.settings().first_later
            > chrono::Utc::now().timestamp_millis() + 6 * 24 * 60 * 60 * 1000
    );
    assert!(
        !app.settings().put_off.iter().any(|p| p == "pick-first"),
        "kept by its date, not in the list"
    );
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
    let v = api::one(State(app.clone()), Me, UrlPath(id))
        .await
        .unwrap()
        .0;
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
        "Ask me again to write up Retry failed downloads"
    );
    assert_eq!(next.id, format!("again:{id}"));
    let v = api::one(State(app.clone()), Me, UrlPath(id))
        .await
        .unwrap()
        .0;
    assert_eq!(v.state, DebriefState::Failed);
    assert_eq!(v.problems, ["The debrief has no title."]);
    let v = api::again(State(app.clone()), Me, UrlPath(id))
        .await
        .unwrap()
        .0;
    assert_eq!(v.state, DebriefState::Waiting);
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    assert_eq!(home.state, HomeState::Normal);
    let sub = home.next.map(|n| n.sub).unwrap_or_default();
    assert!(
        sub.contains("I’ll write up Retry failed downloads."),
        "{sub}"
    );
}

#[tokio::test]
async fn one_kind_of_work_first_home_says_where_it_stands_and_a_debrief_can_be_asked_for_more() {
    use kelve_core::views::{FirstSkillIn, PathStage};
    use kelve_server::your_agent;
    let app = common::kelve(None).await;
    // Only a kind of work can be chosen.
    let bad = your_agent::choose_first(
        &app,
        FirstSkillIn {
            work: "everywhere".into(),
        },
    )
    .await;
    assert!(bad.is_err());
    let choice = your_agent::first_choice(&app).await.unwrap();
    assert_eq!(choice.current, None);
    assert_eq!(choice.kinds[0].name, "rust");
    assert!(choice.kinds[0].verified);

    let chosen = your_agent::choose_first(
        &app,
        FirstSkillIn {
            work: "rust".into(),
        },
    )
    .await
    .unwrap();
    assert_eq!(chosen.current.as_deref(), Some("rust"));

    // Nothing taught: it says so, in its own words, and says nothing of models.
    let opened = serde_json::from_value(json!({ "hintSeen": "example" })).unwrap();
    let _ = kelve_server::api::settings::post(State(app.clone()), Me, Json(opened))
        .await
        .unwrap();
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    let first = home.first_skill.clone().unwrap();
    assert_eq!(first.stage, PathStage::Teach);
    assert_eq!(first.label, "Rust");
    assert_eq!(first.done, 0);
    let meter = home.meter.unwrap_or_default();
    assert_eq!(
        meter,
        "Nothing taught yet. Teach me about Rust in a debrief."
    );
    assert!(!meter.contains("model"));

    // A debrief with nothing to teach can be asked what else it chose, once.
    let (dir, h) = handed_over(&app).await;
    let id = written(&app, h, &dir).await;
    let shown = api::one(State(app.clone()), Me, UrlPath(id))
        .await
        .unwrap()
        .0;
    assert_eq!(shown.first_skill.unwrap().work, "rust");
    assert!(!shown.asked_how);
    let asked = api::ask_how(State(app.clone()), Me, UrlPath(id))
        .await
        .unwrap()
        .0;
    assert!(asked.asked_how);
    assert_eq!(asked.state, DebriefState::Waiting);
    // While it's written again, what was there stays, to carry on with.
    assert!(!asked.did.is_empty());
    let mut conn = app.db.acquire().await.unwrap();
    assert!(
        !kelve_store::debriefs::ask_how(&mut conn, id).await.unwrap(),
        "asked once"
    );
}

#[tokio::test]
async fn never_mind_calls_off_what_the_agent_was_asked_to_look_into() {
    let app = common::kelve(None).await;
    let (dir, h) = handed_over(&app).await;
    let id = written(&app, h, &dir).await;
    let look = |question: &str| {
        Json(LookIn {
            n: 3,
            question: question.into(),
        })
    };
    let v = api::look_into(
        State(app.clone()),
        Me,
        UrlPath(id),
        look("Should 429 retry?"),
    )
    .await
    .unwrap()
    .0;
    let asked = &v.approach[2].questions[0];
    assert_eq!(asked.state, AnswerState::Asked);
    let v = api::forget_question(
        State(app.clone()),
        Me,
        UrlPath(id),
        Json(ForgetIn {
            n: 3,
            research: asked.id,
        }),
    )
    .await
    .unwrap()
    .0;
    assert!(
        v.approach[2].questions.is_empty(),
        "it's gone from the page"
    );
    let home = api::home(State(app.clone()), Me).await.unwrap().0;
    let sub = home.next.map(|n| n.sub).unwrap_or_default();
    assert!(!sub.contains("look into"), "nothing waits: {sub}");

    // Asked again, it's a new question: kept and asked afresh.
    let v = api::look_into(
        State(app.clone()),
        Me,
        UrlPath(id),
        look("Should 503 retry?"),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(v.approach[2].questions[0].question, "Should 503 retry?");
    assert_eq!(v.approach[2].questions[0].state, AnswerState::Asked);
}

#[tokio::test]
async fn a_notebook_keeps_what_you_write_asks_many_things_and_sends_none_of_it() {
    let app = common::kelve(None).await;
    let (dir, h) = handed_over(&app).await;
    let id = written(&app, h, &dir).await;
    let v = api::one(State(app.clone()), Me, UrlPath(id))
        .await
        .unwrap()
        .0;
    // In the example debrief here there may be no choices: what's kept needs one.
    if let Some((n, title)) = v.approach.first().map(|a| (a.n, a.title.clone())) {
        let secret = "I wonder about this. Say-only-to-me-note-7f3";
        kelve_server::debriefs::keep_notes(&app, id, &title, secret, &[])
            .await
            .unwrap();
        let again = api::one(State(app.clone()), Me, UrlPath(id))
            .await
            .unwrap()
            .0;
        assert_eq!(again.approach[0].notes, secret);
        // Two questions, each kept, each with its own job; one can go.
        for q in ["First question?", "Second question?"] {
            let _ = api::look_into(
                State(app.clone()),
                Me,
                UrlPath(id),
                Json(LookIn {
                    n,
                    question: q.into(),
                }),
            )
            .await
            .unwrap();
        }
        let asked = api::one(State(app.clone()), Me, UrlPath(id))
            .await
            .unwrap()
            .0;
        let qs = &asked.approach[0].questions;
        assert_eq!(qs.len(), 2);
        assert_eq!(qs[0].question, "First question?");
        kelve_server::debriefs::forget_question(&app, id, n, qs[0].id)
            .await
            .unwrap();
        let left = api::one(State(app.clone()), Me, UrlPath(id))
            .await
            .unwrap()
            .0;
        assert_eq!(left.approach[0].questions.len(), 1);
        // What it found goes into the page once: placed, it's text of theirs, and never put back.
        let q = left.approach[0].questions[0].id;
        kelve_server::debriefs::keep_notes(&app, id, &title, secret, &[q])
            .await
            .unwrap();
        let waiting = api::one(State(app.clone()), Me, UrlPath(id))
            .await
            .unwrap()
            .0;
        assert!(
            !waiting.approach[0].questions[0].placed,
            "only what's back can be placed"
        );
        {
            let mut conn = app.db.acquire().await.unwrap();
            sqlx::query("update research set state = 'ready', answer = 'Yes.' where id = ?")
                .bind(q)
                .execute(&mut *conn)
                .await
                .unwrap();
        }
        kelve_server::debriefs::keep_notes(&app, id, &title, secret, &[q, 999_999])
            .await
            .unwrap();
        let placed = api::one(State(app.clone()), Me, UrlPath(id))
            .await
            .unwrap()
            .0;
        assert!(placed.approach[0].questions[0].placed);
        // Nothing written is nothing kept.
        kelve_server::debriefs::keep_notes(&app, id, &title, "  ", &[])
            .await
            .unwrap();
        let gone = api::one(State(app.clone()), Me, UrlPath(id))
            .await
            .unwrap()
            .0;
        assert!(gone.approach[0].notes.trim().is_empty());
        // No job's material holds what they wrote.
        let mut conn = app.db.acquire().await.unwrap();
        let held: i64 =
            sqlx::query_scalar("select count(*) from asks where material like '%Say-only-to-me%'")
                .fetch_one(&mut *conn)
                .await
                .unwrap();
        assert_eq!(held, 0);
    }
}
