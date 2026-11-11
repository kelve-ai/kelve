//! Comparing, end to end, with the stand-in agent the check runs use and a
//! stand-in for kelve's model, never a real one: the task chosen (never one
//! the persona was taught from, and said plainly when none qualifies); the
//! stand-in written without sight of the person's records; six runs, each
//! given its arm's records and never the live persona; each run's decision
//! log; the pairing checked; the blind picks, with nothing saying which run
//! is which until the person has finished both ways; the reveal; a pick
//! against a record counted; a run that didn't build not counted; no start
//! without the person's yes; the summary; and the API for the person alone.

// The stand-in is a shell script standing in for Claude Code, whose sandbox
// doesn't run on Windows.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use http_body_util::BodyExt;
use kelve_core::compare::{Against, PairState};
use kelve_core::model::{ModelIn, ModelProvider};
use kelve_core::persona::{Record, Scope};
use kelve_core::views::{ComparePick, CompareView, ComparisonState, LogStep};
use kelve_server::agent::HandedIn;
use kelve_server::state::Shared;
use kelve_server::{compare, model};
use kelve_store::checks::{self as past, NewTask};
use serde_json::{Value, json};
use tower::ServiceExt;

const KEY: &str = "sk-ant-api03-StandInKeyAbcdefghijklmnop0123";

/// The person's record the persona runs follow.
const URL_RULE: &str = "They keep state someone might share in the URL, never in localStorage.";
const ASKED: &str = "Make the invoice filter survive a reload.";

// ---------------------------------------------------------------- the stand-in model

/// The stand-in for kelve's model: answers each kind of job from its
/// material, unless a test says what to answer a kind first. Keeps every
/// message it was sent.
#[derive(Clone, Default)]
struct Stand {
    next: Arc<Mutex<BTreeMap<String, VecDeque<Value>>>>,
    sent: Arc<Mutex<Vec<String>>>,
}

impl Stand {
    fn say(&self, kind: &str, v: Value) {
        self.next
            .lock()
            .unwrap()
            .entry(kind.into())
            .or_default()
            .push_back(v);
    }

    fn sent(&self, kind: &str) -> Vec<String> {
        self.sent
            .lock()
            .unwrap()
            .iter()
            .filter(|m| m.contains(&format!("<material kind=\"{kind}@")))
            .cloned()
            .collect()
    }
}

fn job_of(message: &str) -> (String, Value) {
    let kind = message
        .split_once("<material kind=\"")
        .map(|(_, rest)| {
            rest.split(['@', '"'])
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .unwrap_or_default();
    let (from, to) = (message.find('{'), message.rfind('}'));
    let material = match (from, to) {
        (Some(a), Some(b)) => serde_json::from_str(&message[a..=b]).unwrap_or(Value::Null),
        _ => Value::Null,
    };
    (kind, material)
}

fn decision(chose: &str, first: u64, record: Option<i64>) -> Value {
    json!({
        "chose": chose,
        "over": [],
        "why": "",
        "whySource": "none",
        "whyEvents": [],
        "kind": "approach",
        "whose": "own",
        "events": [first],
        "seen": [],
        "followed": { "events": [], "lines": [] },
        "claims": [],
        "record": record,
    })
}

/// Text of a given length, in words.
fn words_of(n: usize) -> String {
    let base = "They name each function for what it returns and keep it short. ";
    let text: String = base.chars().cycle().take(n).collect();
    text.trim_end().to_string()
}

/// What a model that does as it's told would answer, from the material: a
/// run given the person's URL record keeps the filter in the URL, follows
/// it, and tests in the browser; a run given other records keeps it in
/// sessionStorage; a run given none, in localStorage. Every run goes back to
/// page 1. Pairing groups by what was chosen.
fn answer_for(kind: &str, material: &Value) -> Value {
    match kind {
        "decisions" => {
            let records = material["records"].as_str().unwrap_or_default();
            let record: Option<i64> = records
                .lines()
                .find_map(|l| l.split_once(". ").and_then(|(n, _)| n.trim().parse().ok()));
            let requests: Vec<Value> = material["requests"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| {
                    let events: Vec<u64> = r["events"]
                        .as_str()
                        .unwrap()
                        .lines()
                        .filter_map(|l| l.strip_prefix('[')?.split_once(']')?.0.parse().ok())
                        .collect();
                    let (first, last) = (events[0], *events.last().unwrap());
                    let mut decisions = vec![decision("Went back to page 1 when the filter changes", first, None)];
                    if records.contains("in the URL") {
                        decisions.push(decision("Kept the filter in the URL", first, record));
                        decisions.push(decision("Tested it in the browser", first, None));
                    } else if record.is_some() {
                        decisions.push(decision("Kept the filter in sessionStorage", first, None));
                    } else {
                        decisions.push(decision("Kept the filter in localStorage", first, None));
                    }
                    json!({
                        "request": r["request"],
                        "stages": [{ "kind": "looked", "summary": "Read the invoice list", "from": first, "to": last }],
                        "decisions": decisions,
                    })
                })
                .collect();
            json!({ "requests": requests })
        }
        "pair" => {
            let text = material["decisions"].as_str().unwrap_or_default();
            let mut groups: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
            for line in text.lines() {
                let Some(rest) = line.strip_prefix("- ") else {
                    continue;
                };
                let (id, rest) = rest.split_once(' ').unwrap();
                let chose = rest
                    .split_once("): ")
                    .unwrap()
                    .1
                    .trim_end_matches('.')
                    .to_string();
                let about = if chose.starts_with("Kept the filter") {
                    "Where the filter is kept".to_string()
                } else {
                    chose.clone()
                };
                groups
                    .entry(about)
                    .or_default()
                    .entry(chose)
                    .or_default()
                    .push(id.to_string());
            }
            let groups: Vec<Value> = groups
                .into_iter()
                .map(|(about, ways)| json!({ "about": about, "ways": ways.into_values().collect::<Vec<_>>() }))
                .collect();
            json!({ "groups": groups })
        }
        "stand_in" => {
            let records: Vec<Value> = material["lengths"]
                .as_array()
                .unwrap()
                .iter()
                .map(|l| {
                    json!({
                        "rule": words_of(l["rule"].as_u64().unwrap() as usize),
                        "why": words_of(l["why"].as_u64().unwrap() as usize),
                        "situations": ["Adding a filter to a list page."],
                    })
                })
                .collect();
            json!({ "records": records })
        }
        _ => json!({}),
    }
}

async fn answer(State(s): State<Stand>, body: Bytes) -> Response {
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let message = body["messages"][0]["content"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    s.sent.lock().unwrap().push(message.clone());
    let (kind, material) = job_of(&message);
    let canned = s
        .next
        .lock()
        .unwrap()
        .get_mut(&kind)
        .and_then(VecDeque::pop_front);
    let value = canned.unwrap_or_else(|| answer_for(&kind, &material));
    Json(json!({
        "model": "claude-opus-5-5",
        "stop_reason": "end_turn",
        "content": [{ "type": "text", "text": value.to_string() }],
        "usage": { "input_tokens": 100, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0, "output_tokens": 50 },
    }))
    .into_response()
}

async fn stand_in() -> (Stand, String) {
    let stand = Stand::default();
    let router = Router::new().fallback(answer).with_state(stand.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (stand, url)
}

// ---------------------------------------------------------------- kelve and the work

/// A kelve that may start the stand-in agent, with kelve's hook in its
/// settings, kelve's model the stand-in, ready.
async fn kelve() -> (common::Checking, Stand) {
    let (stand, url) = stand_in().await;
    let app = common::kelve_checking_with(|c| c.endpoints.model = Some(url)).await;
    model::mark_own(&app, model::OWN).await.unwrap();
    model::change(
        &app,
        ModelIn {
            provider: Some(ModelProvider::Anthropic),
            key: Some(KEY.into()),
            ..ModelIn::default()
        },
    )
    .await
    .unwrap();
    kelve_server::hooks::set(
        kelve_core::hook::Agent::Claude,
        true,
        &app.config.agents_home,
        &app.config.claude_dir,
    )
    .unwrap();
    (app, stand)
}

fn git(dir: &Path, args: &[&str]) -> String {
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
    assert!(ran.status.success(), "git {args:?}");
    String::from_utf8_lossy(&ran.stdout).trim().to_string()
}

/// A repository with one past task per request, each a small change kept
/// as a commit: the tasks' ids, in order.
async fn tasks(app: &Shared, requests: &[(&str, Option<i64>)]) -> (PathBuf, Vec<i64>) {
    // The project's own skill, which no run reads.
    let root = common::folder(&[
        ("README.md", "invoices\n"),
        (
            ".claude/skills/filters/SKILL.md",
            "---\nname: filters\n---\n# Filters\n",
        ),
    ]);
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "work"]);
    let mut ids = Vec::new();
    for (i, (request, handover)) in requests.iter().enumerate() {
        let start = git(&root, &["rev-parse", "HEAD"]);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(
            root.join(format!("src/list_{i}.ts")),
            format!("export const page{i} = 1\n"),
        )
        .unwrap();
        git(&root, &["add", "."]);
        git(&root, &["commit", "-q", "-m", &format!("work {i}")]);
        let kept = git(&root, &["rev-parse", "HEAD"]);
        let mut conn = app.db.acquire().await.unwrap();
        ids.push(
            past::add_task(
                &mut conn,
                &NewTask {
                    request,
                    root: root.to_str().unwrap(),
                    start: &start,
                    kept: Some(&kept),
                    handover: *handover,
                    ..Default::default()
                },
            )
            .await
            .unwrap(),
        );
    }
    (root, ids)
}

/// The person's record about the URL, taught from `handover`.
fn url_record(handover: Option<i64>) -> Record {
    let mut r = Record {
        said: "Shareable state goes in the URL.".into(),
        rule: URL_RULE.into(),
        why: "Someone might send the link.".into(),
        situations: vec!["Making the invoice filter survive a reload".into()],
        scope: Scope::Everywhere,
        ..Record::default()
    };
    r.origin.handover = handover;
    r
}

/// A hand-over in session `session`: its id.
async fn handover(app: &Shared, root: &Path, session: &str) -> i64 {
    let mut conn = app.db.acquire().await.unwrap();
    kelve_store::handovers::add(
        &mut conn,
        &kelve_store::handovers::NewHandover {
            opened: None,
            root: root.to_str().unwrap(),
            branch: "main",
            base: "main",
            change: "main",
            head: "",
            uncommitted: false,
            agent: "claude-code",
            session,
            title: "Filters",
            said: "",
            cut: false,
        },
        &[],
    )
    .await
    .unwrap()
}

/// kelve's work and its model's, until the comparison stops moving: ready,
/// finished or failed.
async fn until_settled(app: &Shared, id: i64) -> ComparisonState {
    for _ in 0..600 {
        common::jobs(app).await;
        while let Some(handed) = model::worker::run_once(app).await.unwrap() {
            assert!(matches!(handed, HandedIn::Yes | HandedIn::No { .. }));
            common::jobs(app).await;
        }
        let p = compare::progress(app, id).await.unwrap();
        if matches!(
            p.state,
            ComparisonState::Ready | ComparisonState::Finished | ComparisonState::Failed
        ) && !app.runner.going(-id)
        {
            return p.state;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("the comparison never settled");
}

/// What each run's hook was given, by its folder's name: the records' ids.
fn given_to(app: &Shared, run: &str) -> Option<Vec<i64>> {
    let text =
        std::fs::read_to_string(common::stand_in_log(app).join(format!("run-{run}/hook.json")))
            .ok()?;
    let hook: Value = serde_json::from_str(&text).unwrap();
    Some(
        hook["records"]
            .as_array()?
            .iter()
            .map(|r| r["id"].as_i64().unwrap())
            .collect(),
    )
}

async fn runs_of(app: &Shared, id: i64) -> Vec<kelve_store::comparisons::Run> {
    let mut conn = app.db.acquire().await.unwrap();
    kelve_store::comparisons::runs(&mut conn, id).await.unwrap()
}

/// The pair whose `about` starts so.
fn pair<'a>(v: &'a CompareView, about: &str) -> &'a kelve_core::views::ComparePair {
    v.pairs.iter().find(|p| p.about.starts_with(about)).unwrap()
}

/// What a side chose at a decision number.
fn chose(run: &kelve_core::views::CompareRun, number: u32) -> String {
    run.requests
        .iter()
        .flat_map(|r| r.steps.iter())
        .find_map(|s| match s {
            LogStep::Decision(d) if d.number == number => Some(d.chose.clone()),
            _ => None,
        })
        .unwrap()
}

// ---------------------------------------------------------------- the tests

#[tokio::test]
async fn a_taught_task_is_never_eligible_and_none_qualifying_is_said() {
    let (app, _) = kelve().await;
    // No lines yet: nothing to compare, said plainly.
    let t = compare::tasks(&app).await.unwrap();
    assert_eq!(t.none.as_deref(), Some(compare::NO_RECORDS));
    assert!(t.tasks.is_empty());

    // The task the record was taught from, another of the same session, and
    // one no line applies to.
    let (root, _) = tasks(&app, &[]).await;
    let taught = handover(&app, &root, "s-taught").await;
    let same_session = handover(&app, &root, "s-taught").await;
    kelve_server::persona::keep(&app, None, &[url_record(Some(taught))])
        .await
        .unwrap();
    let mut conn = app.db.acquire().await.unwrap();
    let start = git(&root, &["rev-parse", "HEAD"]);
    for (request, h, file) in [
        (ASKED, Some(taught), "a.ts"),
        (
            "Make the invoice filter survive a reload, and a link.",
            Some(same_session),
            "b.ts",
        ),
        ("Rename the build script.", None, "c.ts"),
    ] {
        std::fs::write(root.join(file), "x\n").unwrap();
        git(&root, &["add", "."]);
        git(&root, &["commit", "-q", "-m", "work"]);
        let kept = git(&root, &["rev-parse", "HEAD"]);
        past::add_task(
            &mut conn,
            &NewTask {
                request,
                root: root.to_str().unwrap(),
                start: &start,
                kept: Some(&kept),
                handover: h,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    }
    drop(conn);
    let t = compare::tasks(&app).await.unwrap();
    assert!(t.tasks.is_empty(), "{:?}", t.tasks);
    assert_eq!(t.none.as_deref(), Some(compare::NONE_QUALIFIES));
    assert_eq!(t.runs, 6);
    assert!(t.runs_said.contains("6 times"));
    assert_eq!(t.blocked, None);

    // A task done since, that the record applies to: it qualifies, and why.
    let (_, ids) = tasks(&app, &[(ASKED, None)]).await;
    let t = compare::tasks(&app).await.unwrap();
    assert_eq!(t.tasks.len(), 1);
    assert_eq!(t.tasks[0].task, ids[0]);
    assert_eq!(t.none, None);
    assert!(
        t.tasks[0]
            .why
            .iter()
            .any(|w| w == "One of your lines applies to it.")
    );
    // The taught one can't be started, whatever's asked.
    let taught_task = {
        let mut conn = app.db.acquire().await.unwrap();
        past::tasks(&mut conn, 20)
            .await
            .unwrap()
            .into_iter()
            .find(|t| t.handover == Some(taught))
            .unwrap()
            .id
    };
    let refused = compare::start(&app, taught_task).await.unwrap_err();
    assert!(
        refused.message.contains("can’t be compared"),
        "{}",
        refused.message
    );
}

#[tokio::test]
async fn no_comparison_starts_without_the_persons_yes() {
    let (app, _) = kelve().await;
    let (_, ids) = tasks(&app, &[(ASKED, None)]).await;
    kelve_server::persona::keep(&app, None, &[url_record(None)])
        .await
        .unwrap();
    kelve_server::check_runner::allow(&app.config.data, None).unwrap();
    let t = compare::tasks(&app).await.unwrap();
    assert_eq!(t.blocked.as_deref(), Some(compare::NOT_STARTED));
    let refused = compare::start(&app, ids[0]).await.unwrap_err();
    assert_eq!(refused.message, compare::NOT_STARTED);
    let mut conn = app.db.acquire().await.unwrap();
    assert!(
        kelve_store::comparisons::all(&mut conn)
            .await
            .unwrap()
            .is_empty()
    );
    drop(conn);
    // Nothing was started: the stand-in agent never ran.
    let ran = std::fs::read_dir(common::stand_in_log(&app))
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with("run-"));
    assert!(!ran);
}

#[tokio::test]
async fn a_comparison_runs_three_ways_pairs_blind_and_reveals_once_both_are_picked() {
    let (app, stand) = kelve().await;
    let (_, ids) = tasks(&app, &[(ASKED, None)]).await;
    let mine = kelve_server::persona::keep(&app, None, &[url_record(None)])
        .await
        .unwrap()[0];
    // The pairing goes back once, naming a decision it wasn't given.
    stand.say(
        "pair",
        json!({ "groups": [{ "about": "Where", "ways": [["r9d9"]] }] }),
    );

    let started = compare::start(&app, ids[0]).await.unwrap();
    assert_eq!(started.runs, 6);
    assert_eq!(started.state, ComparisonState::Making);
    let id = started.id;
    // A line the person adds once it's started never reaches a run.
    let later = kelve_server::persona::keep(&app, None, &[url_record(None)])
        .await
        .unwrap()[0];
    // One at a time.
    assert!(compare::start(&app, ids[0]).await.is_err());

    assert_eq!(until_settled(&app, id).await, ComparisonState::Ready);

    // The stand-in was written from lengths and the kind of work alone.
    let written = stand.sent("stand_in");
    assert_eq!(written.len(), 1);
    assert!(!written[0].contains(URL_RULE) && !written[0].contains("Shareable state"));
    assert!(written[0].contains("\"lengths\"") && written[0].contains("TypeScript"));
    let placebo: Vec<i64> = {
        let mut conn = app.db.acquire().await.unwrap();
        let c = kelve_store::comparisons::get(&mut conn, id)
            .await
            .unwrap()
            .unwrap();
        let p = c.placebo.unwrap();
        let kinds = kelve_store::persona::personas(&mut conn).await.unwrap();
        assert_eq!(kinds.iter().find(|x| x.id == p).unwrap().kind, "placebo");
        assert!(!kinds.iter().find(|x| x.id == p).unwrap().on);
        kelve_store::persona::records(&mut conn, p)
            .await
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect()
    };
    assert_eq!(placebo.len(), 1);
    // The stand-in is never the person's: not on their page.
    let page = kelve_server::persona::page(&app, None).await.unwrap();
    assert!(page.records.iter().all(|r| !placebo.contains(&r.id)));

    // Each run was given its arm's records, as they were at the start.
    let rows = runs_of(&app, id).await;
    assert_eq!(rows.len(), 6);
    for r in &rows {
        assert_eq!(r.state, "done", "{:?}", r.said);
        let given = given_to(&app, &r.run).expect("the hook's file");
        match r.arm.as_str() {
            "persona" => assert_eq!(given, vec![mine]),
            "placebo" => assert_eq!(given, placebo),
            _ => assert!(given.is_empty()),
        }
        assert!(!given.contains(&later));
        assert!(r.log.is_some());
        // No skill of the person's in its copy.
        let project = common::stand_in_log(&app).join(format!("run-{}/project.txt", r.run));
        assert_eq!(std::fs::read_to_string(project).unwrap().trim(), "");
    }
    // Each run's log was found with `decisions@2`, as a hand-over's is.
    assert_eq!(stand.sent("decisions").len(), 6);
    // The bad pairing went back once, saying what to fix.
    let paired = stand.sent("pair");
    assert_eq!(paired.len(), 2);
    assert!(paired[1].contains("r9d9") && paired[1].contains("ids given"));

    // Blind: neither way says which run is which, nor what they took.
    let nothing = compare::view(&app, id, Against::Nothing).await.unwrap();
    let blind = serde_json::to_string(&nothing).unwrap();
    assert!(nothing.reveal.is_none());
    for word in ["tokens", "turns", "persona", "placebo", "stand-in"] {
        assert!(!blind.contains(word), "{word} in {blind}");
    }
    assert!(
        blind.contains("\"fromRecord\":null") && !blind.contains(&format!("\"fromRecord\":{mine}"))
    );
    let progress = serde_json::to_string(&compare::progress(&app, id).await.unwrap()).unwrap();
    assert!(!progress.contains("persona") && !progress.contains("tokens"));

    // Same in all, different, and made by one side only.
    assert_eq!(pair(&nothing, "Went back").state, PairState::Same);
    let kept = pair(&nothing, "Where the filter");
    assert_eq!(kept.state, PairState::Different);
    let tested = pair(&nothing, "Tested");
    assert_eq!(tested.state, PairState::OnlyOne);
    assert_eq!(nothing.differences, 2);
    assert_eq!(nothing.repeats, 2);
    // Which run had the persona, worked out from what it chose: the one
    // that kept the filter in the URL.
    let persona_run1 = chose(&nothing.run1, kept.run1.unwrap()).contains("URL");
    let (mine_pick, other_pick) = if persona_run1 { (1, 2) } else { (2, 1) };
    assert!(
        if persona_run1 {
            tested.run1
        } else {
            tested.run2
        }
        .is_some()
    );

    // A pick isn't for what's the same.
    assert!(
        compare::pick(&app, pair(&nothing, "Went back").id, 1)
            .await
            .is_err()
    );
    // Finishing before every difference is picked is refused.
    assert!(compare::finish(&app, id, Against::Nothing).await.is_err());
    // The other side where the filter is kept: against the person's record.
    let v = compare::pick(&app, kept.id, other_pick).await.unwrap();
    assert_eq!(
        pair(&v, "Where the filter").pick,
        Some(if other_pick == 1 {
            ComparePick::Run1
        } else {
            ComparePick::Run2
        })
    );
    compare::pick(&app, tested.id, mine_pick).await.unwrap();
    let v = compare::finish(&app, id, Against::Nothing).await.unwrap();
    assert!(v.finished);
    // Still blind: the other way isn't finished, and the persona's runs
    // are the same there.
    assert!(v.reveal.is_none());
    assert!(!serde_json::to_string(&v).unwrap().contains("tokens"));
    assert!(compare::pick(&app, kept.id, mine_pick).await.is_err());

    // Against the stand-in.
    let standin = compare::view(&app, id, Against::StandIn).await.unwrap();
    assert!(standin.reveal.is_none());
    let where_kept = pair(&standin, "Where the filter");
    assert_eq!(where_kept.state, PairState::Different);
    let persona_run1 = chose(&standin.run1, where_kept.run1.unwrap()).contains("URL");
    let mine_side = if persona_run1 { 1 } else { 2 };
    compare::pick(&app, where_kept.id, mine_side).await.unwrap();
    compare::same(&app, pair(&standin, "Tested").id)
        .await
        .unwrap();
    let standin = compare::finish(&app, id, Against::StandIn).await.unwrap();

    // The reveal, both ways.
    let r = standin.reveal.expect("revealed");
    assert_eq!(r.persona, mine_side);
    assert_eq!((r.preferred, r.other, r.same), (1, 0, 1));
    assert!(
        r.said
            .starts_with(&format!("Run {mine_side} had how you decide."))
    );
    assert!(r.said.contains("had a stand-in") && r.stand_in.is_some());
    assert_eq!(r.run1.tokens, Some(1000));
    assert_eq!(r.run1.turns, Some(1));
    let nothing = compare::view(&app, id, Against::Nothing).await.unwrap();
    let r = nothing.reveal.clone().expect("revealed");
    assert_eq!(r.persona, mine_pick);
    assert_eq!((r.preferred, r.other, r.same), (1, 1, 0));
    assert!(
        r.said
            .contains("You preferred it in 1 of the 2 differences")
    );
    let against_it = r.picks.iter().find(|p| !p.persona).unwrap();
    assert_eq!(against_it.record, Some(mine));
    assert_eq!(against_it.rule.as_deref(), Some(URL_RULE));
    // Now the logs say which record each decision followed.
    assert!(
        serde_json::to_string(&nothing)
            .unwrap()
            .contains(&format!("\"fromRecord\":{mine}"))
    );
    assert_eq!(nothing.state, ComparisonState::Finished);

    // The pick for the run without the persona is kept against its record.
    assert_eq!(compare::against(&app, mine).await.unwrap(), 1);
    assert_eq!(compare::against(&app, later).await.unwrap(), 0);

    // The experiment so far.
    let s = compare::summary(&app).await.unwrap();
    assert_eq!(s.comparisons, 1);
    assert_eq!(
        (s.nothing.preferred, s.nothing.other, s.nothing.won),
        (1, 1, 0)
    );
    assert_eq!(s.nothing.share, Some(0.5));
    assert_eq!(
        (s.stand_in.preferred, s.stand_in.same, s.stand_in.won),
        (1, 1, 1)
    );
    assert_eq!(s.stand_in.share, Some(1.0));
}

#[tokio::test]
async fn a_run_that_didnt_build_doesnt_count() {
    let (app, stand) = kelve().await;
    std::fs::write(common::stand_in_log(&app).join("mode"), "breaks-once").unwrap();
    let (_, ids) = tasks(&app, &[(ASKED, None)]).await;
    kelve_server::persona::keep(&app, None, &[url_record(None)])
        .await
        .unwrap();
    let id = compare::start(&app, ids[0]).await.unwrap().id;
    let state = until_settled(&app, id).await;
    let rows = runs_of(&app, id).await;
    let failed: Vec<_> = rows.iter().filter(|r| r.state == "failed").collect();
    assert_eq!(failed.len(), 1);
    assert_eq!(
        failed[0].said.as_deref(),
        Some("Its change didn’t build, so it doesn’t count.")
    );
    let p = compare::progress(&app, id).await.unwrap();
    assert_eq!((p.runs, p.finished, p.failed), (6, 5, 1));
    assert_eq!(
        p.failures,
        vec!["Its change didn’t build, so it doesn’t count.".to_string()]
    );
    // It isn't read as a log: five are.
    assert_eq!(stand.sent("decisions").len(), 5);
    assert_eq!(state, ComparisonState::Ready);
    let a = compare::view(&app, id, Against::Nothing).await.unwrap();
    let b = compare::view(&app, id, Against::StandIn).await.unwrap();
    // Where the arm that lost a run is, what differs held in one run alone.
    assert!(a.repeats == 1 || b.repeats == 1);
    assert!(a.repeats >= 1 && b.repeats >= 1);
}

// ---------------------------------------------------------------- the API

async fn call(
    app: &Shared,
    router: &Router,
    method: &str,
    path: &str,
    body: Option<Value>,
    who: Option<&str>,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "localhost:4600")
        .header("sec-fetch-site", "same-origin");
    match who {
        Some("agent") => {
            request = request.header(header::AUTHORIZATION, format!("Bearer {}", app.secret));
        }
        Some(cookie) => request = request.header(header::COOKIE, cookie),
        None => {}
    }
    let request = match body {
        Some(b) => request
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string())),
        None => request.body(Body::empty()),
    }
    .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(str::to_string);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, cookie.map_or(value, |c| json!({ "cookie": c })))
}

#[tokio::test]
async fn the_api_is_for_the_person_signed_in_and_never_the_agent() {
    let (app, _) = kelve().await;
    let links: Arc<Mutex<Vec<String>>> = Arc::default();
    let keep = links.clone();
    app.set_hand_off(Arc::new(move |link: &str| {
        keep.lock().unwrap().push(link.to_string());
        false
    }));
    let router = kelve_server::router((*app).clone());
    let (status, _) = call(
        &app,
        &router,
        "POST",
        "/api/signin-link",
        None,
        Some("agent"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let link = links.lock().unwrap().last().cloned().unwrap();
    let path = link.trim_start_matches("http://localhost:4600").to_string();
    let (_, signed) = call(&app, &router, "GET", &path, None, None).await;
    let cookie = signed["cookie"].as_str().unwrap().to_string();

    let paths = [
        ("GET", "/api/comparisons", None),
        ("POST", "/api/comparisons", Some(json!({ "task": 1 }))),
        ("GET", "/api/comparisons/summary", None),
        ("GET", "/api/comparisons/1", None),
        ("GET", "/api/comparisons/1/nothing", None),
        ("POST", "/api/comparisons/1/stand-in/finish", None),
        (
            "POST",
            "/api/comparisons/pairs/1/pick",
            Some(json!({ "run": 1 })),
        ),
        ("POST", "/api/comparisons/pairs/1/same", None),
    ];
    for (method, path, body) in &paths {
        let (status, _) = call(&app, &router, method, path, body.clone(), Some("agent")).await;
        assert!(
            status.is_client_error(),
            "{method} {path} as the agent: {status}"
        );
        let (status, _) = call(&app, &router, method, path, body.clone(), None).await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "{method} {path} signed out"
        );
    }
    let (status, tasks) = call(
        &app,
        &router,
        "GET",
        "/api/comparisons",
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tasks["none"], json!(compare::NO_RECORDS));
    let (status, summary) = call(
        &app,
        &router,
        "GET",
        "/api/comparisons/summary",
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(summary["comparisons"], json!(0));
    assert_eq!(summary["nothing"]["share"], Value::Null);
    let (status, _) = call(
        &app,
        &router,
        "GET",
        "/api/comparisons/1/sideways",
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
