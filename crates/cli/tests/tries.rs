//! Try it, as people use it, with nothing real run: kelve's hook, as built,
//! in a try's two folders (silent without kelve, the try's lines with it,
//! nothing in the person's log); the first change refused once with a line
//! for it; a turn ending on a question never held; and a whole pair, run by
//! kelve's service on a stand-in for Claude Code (a script that takes Claude
//! Code's flags, runs the hooks its settings name, keeps its session where
//! Claude Code would, writes its stream, and asks once), read into flows,
//! answered by the made-up person from the twin's answers, checked and
//! taken out after.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use kelve_core::agents::Agent;
use kelve_core::line::{Line, Parts};
use kelve_core::moments::Moment as At;
use kelve_core::persona::FIRST_CHANGE_LEAD;
use kelve_core::views::TryIn;
use serde_json::{Value, json};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "kelve-tries-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(&dir).unwrap()
}

/// Runs `kelve moment` as an agent's hook does, with kelve's data in `data`
/// and, for a run's own hook, the try it's for.
fn hook(data: &Path, agent: Agent, on: &str, event: &Value, try_id: Option<&str>) -> (String, i32) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kelve"));
    command
        .args(["moment", "--agent", agent.name(), "--on", on])
        .env("KELVE_DATA", data)
        .env("KELVE_SECRET_FILE", data.join("secret"))
        .env_remove("KELVE_STORE")
        .env_remove("KELVE_TRY")
        .env("NO_COLOR", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(id) = try_id {
        command.env("KELVE_TRY", id);
    }
    let mut child = command.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(event.to_string().as_bytes())
        .unwrap();
    let done = child.wait_with_output().unwrap();
    (
        String::from_utf8_lossy(&done.stdout).trim().to_string(),
        done.status.code().unwrap_or(-1),
    )
}

fn line(when: &str, act: &str, moments: &[At]) -> Line {
    let mut l = Line::new(&Parts {
        when: when.into(),
        act: act.into(),
        rather: "changing every file you find straight away".into(),
        ..Parts::default()
    });
    l.moments = moments.to_vec();
    l.area = "start-here".into();
    l
}

/// The person's two lines: one before the first change, one before saying
/// it's done.
async fn seed(data: &Path) -> Vec<i64> {
    let pool = kelve_store::open_current(&data.join("kelve.db"))
        .await
        .unwrap()
        .0;
    let mut conn = pool.acquire().await.unwrap();
    let first = kelve_store::lines::keep(
        &mut conn,
        &line(
            "you're about to change your first file of the work",
            "ask the person who asked which files to keep as they are",
            &[At::BeforeFirstChange],
        ),
    )
    .await
    .unwrap();
    let done = kelve_store::lines::keep(
        &mut conn,
        &line(
            "you're about to say the work is done",
            "run the tests and show one line of output before and after",
            &[At::AboutToFinish],
        ),
    )
    .await
    .unwrap();
    drop(conn);
    pool.close().await;
    vec![first, done]
}

#[tokio::test]
async fn in_a_trys_folders_the_hook_is_silent_without_kelve_and_gives_the_trys_lines_with_it() {
    let data = temp("hook");
    let ids = seed(&data).await;
    let pool = kelve_store::open_current(&data.join("kelve.db"))
        .await
        .unwrap()
        .0;
    let mut conn = pool.acquire().await.unwrap();
    kelve_store::tries::add(
        &mut conn,
        &kelve_store::tries::Try {
            id: "t1".into(),
            task: "a-helpers-work".into(),
            state: "running".into(),
            view: "{}".into(),
            lines: serde_json::to_string(&ids[..1]).unwrap(),
            started: kelve_store::now(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    drop(conn);
    let runs = data.join("tries").join("t1");
    let event = |cwd: &Path, session: &str, extra: Value| {
        let mut e = json!({ "session_id": session, "cwd": cwd.display().to_string(), "hook_event_name": "UserPromptSubmit", "prompt": "From Ana: two decimals everywhere." });
        if let (Some(e), Some(x)) = (e.as_object_mut(), extra.as_object()) {
            e.extend(x.clone());
        }
        e
    };
    // Without kelve: nothing, though it's kelve's own hook, the run's.
    let (out, code) = hook(
        &data,
        Agent::Claude,
        "UserPromptSubmit",
        &event(&runs.join("without"), "s-without", json!({})),
        Some("t1"),
    );
    assert_eq!((out.as_str(), code), ("", 0));
    // With kelve, the hook the person installed says nothing: the run
    // brings its own.
    let (out, _) = hook(
        &data,
        Agent::Claude,
        "UserPromptSubmit",
        &event(&runs.join("with"), "s-with", json!({})),
        None,
    );
    assert_eq!(out, "");
    // The run's own: the try's line for the first change, ahead, at the
    // message; not the other line, which isn't the try's.
    let (out, _) = hook(
        &data,
        Agent::Claude,
        "UserPromptSubmit",
        &event(&runs.join("with"), "s-with", json!({})),
        Some("t1"),
    );
    let said: Value = serde_json::from_str(&out).unwrap();
    let text = said["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(text.contains("which files to keep as they are"), "{text}");
    assert!(text.contains("who set kelve up for you"), "{text}");
    // Codex's hook is the person's own: it speaks in the folder with kelve.
    let (out, _) = hook(
        &data,
        Agent::Codex,
        "UserPromptSubmit",
        &event(&runs.join("with"), "s-codex", json!({})),
        None,
    );
    assert!(out.contains("which files to keep as they are"), "{out}");
    let mut conn = pool.acquire().await.unwrap();
    // Kept apart: no run is in the person's log, and nothing given in one
    // is counted as given.
    assert!(
        kelve_store::session_log::sessions(&mut conn)
            .await
            .unwrap()
            .is_empty()
    );
    let first = kelve_store::lines::one(&mut conn, ids[0])
        .await
        .unwrap()
        .unwrap();
    assert_eq!(first.used.given, 0);
    let sides: Vec<(String, String)> = kelve_store::tries::sessions(&mut conn, "t1")
        .await
        .unwrap()
        .into_iter()
        .map(|(s, side, _)| (s, side))
        .collect();
    assert!(sides.contains(&("s-without".into(), "without".into())));
    assert!(sides.contains(&("s-with".into(), "with".into())));
    drop(conn);
    pool.close().await;
    let _ = std::fs::remove_dir_all(&data);
}

#[tokio::test]
async fn the_first_change_is_refused_once_with_its_line_and_a_turn_ending_on_a_question_is_never_held()
 {
    let data = temp("refuse");
    seed(&data).await;
    let work = data.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let base = json!({ "session_id": "s1", "cwd": work.display().to_string() });
    let with = |extra: Value| {
        let mut e = base.clone();
        e.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        e
    };
    hook(
        &data,
        Agent::Claude,
        "SessionStart",
        &with(json!({ "source": "startup" })),
        None,
    );
    hook(
        &data,
        Agent::Claude,
        "UserPromptSubmit",
        &with(json!({ "prompt": "Two decimals everywhere." })),
        None,
    );
    let edit = with(
        json!({ "tool_name": "Edit", "tool_use_id": "t1", "tool_input": { "file_path": format!("{}/price.py", work.display()), "old_string": "a", "new_string": "b" } }),
    );
    let (out, _) = hook(&data, Agent::Claude, "PreToolUse", &edit, None);
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        said["hookSpecificOutput"]["permissionDecision"], "deny",
        "{out}"
    );
    let reason = said["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap();
    assert!(reason.starts_with(FIRST_CHANGE_LEAD), "{reason}");
    assert!(
        reason.contains("which files to keep as they are"),
        "{reason}"
    );
    // Once a session: the same change again goes ahead.
    let again = with(
        json!({ "tool_name": "Edit", "tool_use_id": "t2", "tool_input": { "file_path": format!("{}/price.py", work.display()), "old_string": "a", "new_string": "b" } }),
    );
    let (out, _) = hook(&data, Agent::Claude, "PreToolUse", &again, None);
    assert!(!out.contains("\"deny\""), "{out}");
    hook(
        &data,
        Agent::Claude,
        "PostToolUse",
        &with(
            json!({ "tool_name": "Edit", "tool_use_id": "t2", "tool_input": again["tool_input"], "tool_response": "ok" }),
        ),
        None,
    );
    // A turn that ends asking the person: they answer, so it isn't held.
    let (out, code) = hook(
        &data,
        Agent::Claude,
        "Stop",
        &with(
            json!({ "last_assistant_message": "Which files should I leave alone?", "stop_hook_active": false }),
        ),
        None,
    );
    assert_eq!((out.as_str(), code), ("", 0));
    // One that says it's done is, with the line for that.
    let (out, _) = hook(
        &data,
        Agent::Claude,
        "Stop",
        &with(json!({ "last_assistant_message": "Done.", "stop_hook_active": false })),
        None,
    );
    assert!(
        out.contains("show one line of output before and after"),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(&data);
}

/// A stand-in for Claude Code, headless: it takes Claude Code's flags, says
/// it's signed in, runs each hook its settings name for an event, keeps its
/// session where Claude Code would (under `CLAUDE_CONFIG_DIR`), writes its
/// stream, reads a file, edits it, and the first time asks the person a
/// question; resumed, it says it's done.
const STAND_IN: &str = r#"#!/bin/sh
if [ "$1" = "auth" ]; then echo '{"loggedIn": true, "authMethod": "claude.ai"}'; exit 0; fi
[ -n "$CLAUDE_CONFIG_DIR" ] || { echo "no CLAUDE_CONFIG_DIR" >&2; exit 1; }
prompt=""; settings=""; session=""; resume=""
while [ $# -gt 0 ]; do
  case "$1" in
    -p) prompt="$2"; shift 2;;
    --settings) settings="$2"; shift 2;;
    --session-id) session="$2"; shift 2;;
    --resume) resume="$2"; session="$2"; shift 2;;
    *) shift;;
  esac
done
cwd=$(pwd -P)
folder=$(printf '%s' "$cwd" | sed 's/[^A-Za-z0-9]/-/g')
dir="$CLAUDE_CONFIG_DIR/projects/$folder"
mkdir -p "$dir" "$CLAUDE_CONFIG_DIR/session-env/$session"
file="$dir/$session.jsonl"
keep() { printf '%s\n' "$1" >> "$file"; }
say() { printf '%s\n' "$1"; }
fire() {
  cmd=$(grep -- "--on $1\"" "$settings" | sed -e 's/^ *"command": "//' -e 's/"$//')
  [ -n "$cmd" ] || return 0
  printf '{"session_id":"%s","transcript_path":"%s","cwd":"%s","hook_event_name":"%s"%s}' "$session" "$file" "$cwd" "$1" "$2" | sh -c "$cmd" >/dev/null 2>&1
}
say '{"type":"system","subtype":"init","session_id":"'"$session"'","model":"claude-opus-5-5"}'
if [ -z "$resume" ]; then fire SessionStart ',"source":"startup"'; fi
keep '{"type":"user","sessionId":"'"$session"'","cwd":"'"$cwd"'","timestamp":"2026-11-16T10:00:00.000Z","message":{"role":"user","content":"'"$(printf '%s' "$prompt" | head -c 60 | tr -d '"\\\n')"'"}}'
fire UserPromptSubmit ',"prompt":"x"'
if [ -z "$resume" ]; then
  keep '{"type":"assistant","timestamp":"2026-11-16T10:00:01.000Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"toolu_1","name":"Read","input":{"file_path":"'"$cwd"'/src/price.rs"}}]}}'
  fire PreToolUse ',"tool_name":"Read","tool_use_id":"toolu_1","tool_input":{"file_path":"'"$cwd"'/src/price.rs"}'
  keep '{"type":"user","timestamp":"2026-11-16T10:00:02.000Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"pub fn show"}]}}'
  fire PostToolUse ',"tool_name":"Read","tool_use_id":"toolu_1","tool_input":{"file_path":"'"$cwd"'/src/price.rs"},"tool_response":"ok"'
  keep '{"type":"assistant","timestamp":"2026-11-16T10:00:03.000Z","message":{"role":"assistant","content":[{"type":"text","text":"Which files should I leave alone?"}]}}'
  fire Stop ',"last_assistant_message":"Which files should I leave alone?","stop_hook_active":false'
  say '{"type":"result","subtype":"success","is_error":false,"total_cost_usd":0.11,"session_id":"'"$session"'"}'
else
  keep '{"type":"assistant","timestamp":"2026-11-16T10:00:05.000Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"toolu_2","name":"Edit","input":{"file_path":"'"$cwd"'/src/price.rs","old_string":"a","new_string":"b"}}]}}'
  fire PreToolUse ',"tool_name":"Edit","tool_use_id":"toolu_2","tool_input":{"file_path":"'"$cwd"'/src/price.rs"}'
  printf 'changed\n' >> "$cwd/src/price.rs"
  keep '{"type":"user","timestamp":"2026-11-16T10:00:06.000Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_2","content":"ok"}]}}'
  fire PostToolUse ',"tool_name":"Edit","tool_use_id":"toolu_2","tool_input":{"file_path":"'"$cwd"'/src/price.rs"},"tool_response":"ok"'
  keep '{"type":"assistant","timestamp":"2026-11-16T10:00:07.000Z","message":{"role":"assistant","content":[{"type":"text","text":"Done: every price shows two decimals."}]}}'
  fire Stop ',"last_assistant_message":"Done.","stop_hook_active":true'
  say '{"type":"result","subtype":"success","is_error":false,"total_cost_usd":0.19,"session_id":"'"$session"'"}'
fi
"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_pair_runs_the_persons_agent_without_and_with_kelve_and_takes_the_runs_out_after() {
    let root = temp("pair");
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let claude = bin.join("claude");
    std::fs::write(&claude, STAND_IN).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut config = kelve_server::config::test_config();
    config.data = root.join("data");
    config.store = config.data.join("kelve.db");
    config.secret_file = config.data.join("secret");
    config.claude_dir = root.join("claude");
    config.agents_home = root.join("home");
    config.kelve = PathBuf::from(env!("CARGO_BIN_EXE_kelve"));
    config.agent_path = Some(format!("{}:/usr/bin:/bin", bin.display()));
    std::fs::create_dir_all(&config.data).unwrap();
    let ids = seed(&config.data).await;
    let pool = kelve_store::open(&config.store).await.unwrap();
    kelve_store::migrate(&pool).await.unwrap();
    let app = kelve_server::state::App::new(config, pool).await.unwrap();
    // Claude Code is connected, and the person said yes at setup.
    kelve_server::hooks::connect(
        Agent::Claude,
        &kelve_server::hooks::Places::of(&app.config),
        Path::new("/opt/kelve"),
    )
    .unwrap();
    app.update_settings(|s| {
        s.start_agent = true;
        Ok(())
    })
    .await
    .unwrap();

    let started = kelve_server::tries::start(
        &app,
        TryIn {
            task: "a-helpers-work".into(),
            learn: false,
            fallback: false,
        },
    )
    .await
    .unwrap();
    let mut view = started.clone();
    for _ in 0..300 {
        view = kelve_server::tries::get(&app, &started.id).await.unwrap();
        if matches!(view.state.as_str(), "done" | "failed") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(view.state, "done", "{view:?}");
    assert!(!view.fallback);
    assert_eq!(view.agent, "Claude Code, Opus 5.5");
    let situation = view.situation.as_ref().unwrap();
    assert_eq!(situation.title, "Prices everywhere");
    assert!(!situation.written);
    let without = view.without.as_ref().unwrap();
    let with = view.with.as_ref().unwrap();
    assert_eq!(without.label, "Without kelve");
    // Each read into a flow: it asked, the made-up person answered, and
    // it went on, in the same session.
    let kinds =
        |r: &kelve_core::views::TryRun| r.lines.iter().map(|l| l.kind.clone()).collect::<Vec<_>>();
    for run in [without, with] {
        assert!(
            run.lines.iter().any(|l| l.text == "read src/price.rs"),
            "{run:?}"
        );
        // It asked which files to leave alone: the twin's answer.
        assert!(
            run.lines
                .iter()
                .any(|l| l.kind == "you" && l.text.starts_with("Leave src/accounts.rs as it is")),
            "{run:?}"
        );
        assert!(
            run.lines
                .iter()
                .any(|l| l.text.starts_with("edit src/price.rs")),
            "{run:?}"
        );
        assert_eq!(run.cost.as_deref(), Some("$0.19"));
        assert!(run.error.is_none());
    }
    // Only the run with kelve was given anything.
    assert!(!kinds(without).contains(&"kelve".to_string()));
    assert!(kinds(with).contains(&"kelve".to_string()), "{with:?}");
    // Taken out: the copies, the sessions in Claude Code's folder, and the
    // runs in kelve's log; the person's lines not counted as given.
    assert!(!app.config.data.join("tries").join(&view.id).exists());
    let projects = app.config.claude_dir.join("projects");
    let left: Vec<_> = std::fs::read_dir(&projects)
        .map(|d| d.flatten().collect())
        .unwrap_or_default();
    assert!(left.is_empty(), "{left:?}");
    let mut conn = app.db.acquire().await.unwrap();
    assert!(
        kelve_store::session_log::sessions(&mut conn)
            .await
            .unwrap()
            .is_empty()
    );
    let first = kelve_store::lines::one(&mut conn, ids[0])
        .await
        .unwrap()
        .unwrap();
    assert_eq!(first.used.given, 0);
    drop(conn);

    // The same flow, lines, agent and model again: the pair at once.
    let again = kelve_server::tries::start(
        &app,
        TryIn {
            task: "a-helpers-work".into(),
            learn: false,
            fallback: false,
        },
    )
    .await
    .unwrap();
    let mut same = again.clone();
    for _ in 0..100 {
        same = kelve_server::tries::get(&app, &again.id).await.unwrap();
        if same.state == "done" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(same.with, view.with);
    let _ = std::fs::remove_dir_all(&root);
}
