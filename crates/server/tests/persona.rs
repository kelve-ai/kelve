//! The person's persona: records kept, given by kelve's hook at the moments
//! they apply in Claude Code's and Codex's terms, in place of skills while
//! it's on and nothing else changed; counted as sent and as said again;
//! read and changed by the person alone; and given to a run as a set.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::Path;
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::body::Body;
use axum::extract::State;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use kelve_core::hook::{Agent, moment};
use kelve_core::persona::{Record, Scope, State as RecordState, Triggers};
use kelve_server::auth::Agent as AgentCaller;
use kelve_server::moment::MomentIn;
use kelve_server::state::Shared;
use serde_json::{Value, json};
use tower::ServiceExt;

fn git(dir: &Path, args: &[&str]) {
    let ran = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "T")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "T")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}");
}

fn repo() -> std::path::PathBuf {
    let dir = common::folder(&[
        ("Cargo.toml", "[package]\nname = \"ledger\"\n"),
        ("src/lib.rs", "pub fn add() {}\n"),
        ("README.md", "# Ledger\n"),
    ]);
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    dir
}

/// The agent's event, as `kelve moment` passes it on, at kelve: what kelve
/// says back.
async fn hook(app: &Shared, agent: Agent, on: &str, event: Value) -> String {
    let Some(m) = moment(agent, on, &event) else {
        return String::new();
    };
    let m: MomentIn = serde_json::from_value(serde_json::to_value(&m).unwrap()).unwrap();
    let out = kelve_server::moment::moment(State(app.clone()), AgentCaller, Json(m))
        .await
        .unwrap()
        .0
        .text;
    tokio::time::sleep(std::time::Duration::from_millis(3)).await;
    out
}

fn cargo_add(root: &Path) -> Record {
    Record {
        said: "always cargo add".into(),
        rule: "When adding a dependency to a Rust crate, they run `cargo add` and don't edit Cargo.toml by hand.".into(),
        why: "The lockfile drifted when it was edited by hand".into(),
        example: "You added `walkdir = \"2\"` to Cargo.toml; they had you run `cargo add walkdir`.".into(),
        scope: Scope::Repository {
            root: root.display().to_string(),
        },
        triggers: Triggers {
            files: vec!["Cargo.toml".into()],
            tool: None,
            command: Some(r"^cargo\s+add\b".into()),
        },
        situations: vec!["Adding a dependency to a Rust crate".into()],
        ..Record::default()
    }
}

fn small_commits() -> Record {
    Record {
        said: "one change a commit".into(),
        rule: "Each commit holds one change, said in its message.".into(),
        situations: vec!["Committing work to git".into()],
        ..Record::default()
    }
}

async fn sent(app: &Shared, id: i64) -> (i64, i64) {
    let mut conn = app.db.acquire().await.unwrap();
    let (_, r) = kelve_store::persona::one(&mut conn, id)
        .await
        .unwrap()
        .unwrap();
    (r.used.sent, r.used.said_again)
}

#[tokio::test]
async fn the_stage_gives_records_at_each_moment_in_claude_codes_and_codexs_terms() {
    let dir = repo();
    let w = dir.display().to_string();
    let app = common::kelve(None).await;
    let ids = kelve_server::persona::keep(&app, None, &[cargo_add(&dir), small_commits()])
        .await
        .unwrap();
    let (add, commits) = (ids[0], ids[1]);
    assert_eq!(
        kelve_server::persona::active(&app, &w).await.unwrap().len(),
        2
    );
    assert_eq!(
        kelve_server::persona::active(&app, "/elsewhere")
            .await
            .unwrap()
            .len(),
        1,
        "only what applies everywhere, elsewhere"
    );

    for (agent, session) in [(Agent::Claude, "c"), (Agent::Codex, "x")] {
        let at = |more: Value| {
            let mut e = json!({ "session_id": session, "cwd": w });
            for (k, v) in more.as_object().unwrap() {
                e[k] = v.clone();
            }
            e
        };
        // The session starts: each record in scope as one line.
        let start = hook(
            &app,
            agent,
            "SessionStart",
            at(json!({ "source": "startup" })),
        )
        .await;
        assert!(start.starts_with("kelve: decisions the person"), "{start}");
        assert!(start.contains("- Each commit holds one change"), "{start}");
        assert!(start.contains("they run `cargo add`"), "{start}");
        assert!(!start.contains("Their words"), "the rule only: {start}");
        // The person's message: the record it matches, whole.
        let asked = hook(
            &app,
            agent,
            "UserPromptSubmit",
            at(json!({ "prompt": "Add walkdir as a dependency to the crate" })),
        )
        .await;
        assert!(
            asked.contains("Their reason: the lockfile drifted"),
            "{asked}"
        );
        assert!(
            asked.contains("Their words: \"always cargo add\"."),
            "{asked}"
        );
        assert!(!asked.contains("Each commit"), "{asked}");
        // Nothing matches: nothing.
        let other = hook(
            &app,
            agent,
            "UserPromptSubmit",
            at(json!({ "prompt": "Why is the README so short?" })),
        )
        .await;
        assert!(!other.contains("kelve: what the person"), "{other}");
        // Before its tool: given whole already, so not again.
        let edit = json!({ "tool_name": if agent == Agent::Codex { "Bash" } else { "Edit" },
            "tool_input": if agent == Agent::Codex { json!({ "command": "cargo add walkdir" }) }
                else { json!({ "file_path": dir.join("Cargo.toml").display().to_string() }) } });
        assert_eq!(hook(&app, agent, "PreToolUse", at(edit.clone())).await, "");
        // After compaction: the lines again, and the example at its tool.
        let compact = hook(
            &app,
            agent,
            "SessionStart",
            at(json!({ "source": "compact" })),
        )
        .await;
        assert!(compact.contains("they run `cargo add`"), "{compact}");
        let before = hook(&app, agent, "PreToolUse", at(edit)).await;
        assert!(
            before.contains("Last time: you added `walkdir = \"2\"` to Cargo.toml"),
            "{before}"
        );
        // Placed as each agent takes it before a tool.
        let shown = kelve_core::hook::reply(agent, "PreToolUse", &before).unwrap();
        let v: Value = serde_json::from_str(&shown).unwrap();
        assert_eq!(v["hookSpecificOutput"]["hookEventName"], "PreToolUse");
    }
    // Counted each time it was sent: a line and whole, twice, in each.
    assert_eq!(sent(&app, add).await, (8, 0));
    assert_eq!(sent(&app, commits).await, (4, 0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_persona_on_gives_records_not_skills_and_nothing_else_changes() {
    let dir = repo();
    let w = dir.display().to_string();
    let app = common::kelve(None).await;
    kelve_server::skills_home::write(
        &app.config.skills_dir,
        "everywhere",
        "---\nname: everywhere\ndescription: Use always.\n---\n\n# Everywhere\n\n## How you like it\n\n### Plain words\nShort sentences.\n",
    )
    .unwrap();
    let prompt =
        |session: &str, text: &str| json!({ "session_id": session, "cwd": w, "prompt": text });
    // No persona: as before, skills, and no start or before-a-tool text.
    assert_eq!(
        hook(
            &app,
            Agent::Claude,
            "SessionStart",
            json!({ "session_id": "a", "cwd": w, "source": "startup" })
        )
        .await,
        ""
    );
    let a = hook(
        &app,
        Agent::Claude,
        "UserPromptSubmit",
        prompt("a", "Add walkdir as a dependency to the crate"),
    )
    .await;
    assert!(a.contains("### Plain words"), "{a}");
    // A record kept: the work persona is made, on.
    let ids = kelve_server::persona::keep(&app, None, &[cargo_add(&dir)])
        .await
        .unwrap();
    assert!(kelve_server::persona::is_on(&app).await.unwrap());
    let b = hook(
        &app,
        Agent::Claude,
        "UserPromptSubmit",
        prompt("b", "Add walkdir as a dependency to the crate"),
    )
    .await;
    assert!(b.contains("they run `cargo add`"), "{b}");
    assert!(
        !b.contains("Plain words") && !b.contains("own skills"),
        "{b}"
    );
    let read = json!({ "session_id": "b", "cwd": w, "tool_name": "Read",
        "tool_input": { "file_path": dir.join("src/lib.rs").display().to_string() } });
    assert_eq!(
        hook(&app, Agent::Claude, "PostToolUse", read).await,
        "",
        "no skill for Rust either"
    );
    // The skill is untouched on disk.
    assert!(app.config.skills_dir.join("everywhere/SKILL.md").is_file());
    // Everything else carries on: the session log, and the correction
    // caught, and counted against the record it says again.
    let edit = json!({ "session_id": "b", "cwd": w, "tool_name": "Edit",
        "tool_input": { "file_path": dir.join("Cargo.toml").display().to_string() } });
    hook(&app, Agent::Claude, "PostToolUse", edit).await;
    hook(
        &app,
        Agent::Claude,
        "UserPromptSubmit",
        prompt(
            "b",
            "No, don't edit Cargo.toml by hand: use cargo add for the dependency",
        ),
    )
    .await;
    {
        let mut conn = app.db.acquire().await.unwrap();
        let log = kelve_store::session_log::events(&mut conn, "b", 0, None)
            .await
            .unwrap();
        assert!(
            log.iter().filter(|e| e.kind == "prompt").count() >= 2,
            "{log:?}"
        );
        let caught = kelve_store::candidates::unused(&mut conn, 0).await.unwrap();
        assert!(
            caught
                .iter()
                .any(|e| e.text.contains("don't edit Cargo.toml")),
            "{caught:?}"
        );
    }
    assert_eq!(sent(&app, ids[0]).await.1, 1, "said again");
    // A correction in a session never given it counts nothing.
    hook(
        &app,
        Agent::Claude,
        "UserPromptSubmit",
        prompt("z", "No, use cargo add for the dependency"),
    )
    .await;
    assert_eq!(sent(&app, ids[0]).await.1, 1);
    // Turned off: skills again, as before.
    {
        let mut conn = app.db.acquire().await.unwrap();
        let work = kelve_store::persona::work(&mut conn).await.unwrap();
        kelve_store::persona::turn(&mut conn, work, false)
            .await
            .unwrap();
    }
    let c = hook(
        &app,
        Agent::Claude,
        "UserPromptSubmit",
        prompt("c", "Add walkdir as a dependency to the crate"),
    )
    .await;
    assert!(
        c.contains("### Plain words") && !c.contains("cargo add"),
        "{c}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_run_is_given_a_set_of_records_never_the_persons_live_persona() {
    let dir = repo();
    let app = common::kelve(None).await;
    let place = kelve_server::check_runs::place(&app, &kelve_server::check_runs::name());
    std::fs::create_dir_all(&place.folder).unwrap();
    kelve_server::check_runs::give_records(&place, &[cargo_add(&dir), small_commits()]).unwrap();
    let pushed: kelve_core::skills::runs::Pushed =
        serde_json::from_str(&std::fs::read_to_string(place.pushed()).unwrap()).unwrap();
    let records = pushed.records.unwrap();
    assert_eq!(pushed.text, "");
    assert_eq!(
        records[0].scope,
        Scope::Repository {
            root: place.work.clone()
        },
        "the run's copy is its repository"
    );
    assert_eq!(records[1].scope, Scope::Everywhere);
    let ids: Vec<i64> = records.iter().map(|r| r.id).collect();
    assert_eq!(ids, [-1, -2], "each its own number");
    assert!(Path::new(&place.tmp()).is_dir());
    // The run with nothing.
    kelve_server::check_runs::give_records(&place, &[]).unwrap();
    let pushed: kelve_core::skills::runs::Pushed =
        serde_json::from_str(&std::fs::read_to_string(place.pushed()).unwrap()).unwrap();
    assert_eq!(pushed.records, Some(Vec::new()));
    // A moment inside a run never reaches the person's persona.
    kelve_server::persona::keep(&app, None, &[small_commits()])
        .await
        .unwrap();
    std::fs::create_dir_all(&place.work).unwrap();
    let inside = hook(
        &app,
        Agent::Claude,
        "SessionStart",
        json!({ "session_id": "r", "cwd": place.work, "source": "startup" }),
    )
    .await;
    assert_eq!(inside, "");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&place.folder);
}

struct Signed {
    app: Shared,
    router: axum::Router,
    cookie: String,
}

async fn signed_in() -> Signed {
    let config = kelve_server::config::test_config();
    let pool = kelve_store::open(&config.store).await.unwrap();
    kelve_store::migrate(&pool).await.unwrap();
    let app = kelve_server::state::App::new(config, pool).await.unwrap();
    let links: Arc<Mutex<Vec<String>>> = Arc::default();
    let keep = links.clone();
    app.set_hand_off(Arc::new(move |link: &str| {
        keep.lock().unwrap().push(link.to_string());
        false
    }));
    let router = kelve_server::router(app.clone());
    let mut s = Signed {
        app,
        router,
        cookie: String::new(),
    };
    let (status, _, _) = s.call("POST", "/api/signin-link", None, true).await;
    assert_eq!(status, StatusCode::OK);
    let link = links.lock().unwrap().last().cloned().unwrap();
    let path = link.trim_start_matches("http://localhost:4600").to_string();
    let (_, _, cookie) = s.call("GET", &path, None, false).await;
    s.cookie = cookie.expect("a session cookie");
    s
}

impl Signed {
    async fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        as_agent: bool,
    ) -> (StatusCode, Value, Option<String>) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, "localhost:4600")
            .header("sec-fetch-site", "same-origin");
        if as_agent {
            request = request.header(header::AUTHORIZATION, format!("Bearer {}", self.app.secret));
        } else if !self.cookie.is_empty() {
            request = request.header(header::COOKIE, &self.cookie);
        }
        let request = match body {
            Some(b) => request
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(b.to_string())),
            None => request.body(Body::empty()),
        }
        .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let cookie = response
            .headers()
            .get(header::SET_COOKIE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .map(str::to_string);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            cookie,
        )
    }

    async fn json(&self, method: &str, path: &str, body: Option<Value>) -> Value {
        let (status, value, _) = self.call(method, path, body, false).await;
        assert!(status.is_success(), "{method} {path}: {status} {value}");
        value
    }
}

#[tokio::test]
async fn the_person_reads_and_changes_their_records_and_their_agent_cant() {
    let k = signed_in().await;
    // Nothing kept yet: the work persona, empty.
    let empty = k.json("GET", "/api/persona", None).await;
    assert_eq!(empty["id"], Value::Null);
    assert_eq!(empty["records"], json!([]));
    let mut r = small_commits();
    r.origin.handover = Some(12);
    let ids = kelve_server::persona::keep(&k.app, None, &[r])
        .await
        .unwrap();
    let id = ids[0];
    {
        let mut conn = k.app.db.acquire().await.unwrap();
        kelve_store::persona::give(&mut conn, "s", id, "prompt", Some("/w/ledger"), 0, None)
            .await
            .unwrap();
    }
    let page = k.json("GET", "/api/persona", None).await;
    assert_eq!(page["kind"], "work");
    assert_eq!(page["on"], true);
    let one = &page["records"][0];
    assert_eq!(one["said"], "one change a commit");
    assert_eq!(one["handover"], 12);
    assert_eq!(one["sent"], 1);
    assert_eq!(one["saidAgain"], 0);
    assert_eq!(one["state"], json!({ "kind": "active" }));
    assert_eq!(one["scope"], json!({ "kind": "everywhere" }));
    assert!(one["lastSent"].is_string() && one["made"].is_string());

    // Reworded: a new record; the old one kept, superseded by it.
    let new = k
        .json(
            "POST",
            &format!("/api/persona/records/{id}/reword"),
            Some(json!({ "rule": "  One change a commit,\n said in the message.  " })),
        )
        .await;
    assert!(
        new["told"]
            .as_str()
            .unwrap()
            .starts_with("Updated. Your agent is told this"),
        "{new}"
    );
    let new = &new["record"];
    assert_eq!(new["rule"], "One change a commit, said in the message.");
    assert_eq!(new["said"], "one change a commit", "their words kept");
    assert_eq!(new["whose"], "person");
    let new_id = new["id"].as_i64().unwrap();
    let page = k.json("GET", "/api/persona", None).await;
    // The pipeline hasn't run: the new words wait for kelve's model.
    assert_eq!(page["records"].as_array().unwrap().len(), 2);
    assert_eq!(page["records"][0]["expansion"], "waiting");
    assert_eq!(page["records"][1]["state"]["kind"], "superseded");
    assert_eq!(page["records"][1]["state"]["by"], new_id);
    let (status, said, _) = k
        .call(
            "POST",
            &format!("/api/persona/records/{id}/reword"),
            Some(json!({ "rule": "Again" })),
            false,
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    let (status, _, _) = k
        .call(
            "POST",
            &format!("/api/persona/records/{new_id}/reword"),
            Some(json!({ "rule": "   " })),
            false,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Narrowed to a kind of file, then to a repository; a bad one refused.
    let narrowed = k
        .json(
            "POST",
            &format!("/api/persona/records/{new_id}/scope"),
            Some(json!({ "scope": { "kind": "files", "pattern": "*.rs" } })),
        )
        .await;
    assert_eq!(
        narrowed["scope"],
        json!({ "kind": "files", "pattern": "*.rs" })
    );
    let narrowed = k
        .json(
            "POST",
            &format!("/api/persona/records/{new_id}/scope"),
            Some(json!({ "scope": { "kind": "repository", "root": "/w/ledger/" } })),
        )
        .await;
    assert_eq!(narrowed["scope"]["root"], "/w/ledger");
    let (status, _, _) = k
        .call(
            "POST",
            &format!("/api/persona/records/{new_id}/scope"),
            Some(json!({ "scope": { "kind": "repository", "root": "ledger" } })),
            false,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Retired: kept, never given again.
    let retired = k
        .json(
            "POST",
            &format!("/api/persona/records/{new_id}/retire"),
            None,
        )
        .await;
    assert_eq!(retired["state"]["kind"], "retired");
    assert!(!kelve_server::persona::is_on(&k.app).await.unwrap());
    let (status, _, _) = k
        .call("POST", "/api/persona/records/999/retire", None, false)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // A placebo's records aren't the person's to change.
    let placebo_id = {
        let mut conn = k.app.db.acquire().await.unwrap();
        let p = kelve_store::persona::make(
            &mut conn,
            "Someone else",
            kelve_core::persona::Kind::Placebo,
            true,
        )
        .await
        .unwrap();
        kelve_store::persona::keep(&mut conn, p, &small_commits())
            .await
            .unwrap()
    };
    let (status, _, _) = k
        .call(
            "POST",
            &format!("/api/persona/records/{placebo_id}/retire"),
            None,
            false,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    {
        let mut conn = k.app.db.acquire().await.unwrap();
        let (_, r) = kelve_store::persona::one(&mut conn, placebo_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(r.state, RecordState::Active);
    }

    // Never the agent's, nor anyone not signed in.
    let (status, _, _) = k.call("GET", "/api/persona", None, true).await;
    assert!(status.is_client_error(), "{status}");
    let anon = Signed {
        app: k.app.clone(),
        router: k.router.clone(),
        cookie: String::new(),
    };
    let (status, _, _) = anon.call("GET", "/api/persona", None, false).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
