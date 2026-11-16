#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;

#[test]
fn every_moment_has_a_name_kelve_reads_back_and_plain_words() {
    let all = Moment::all();
    assert_eq!(all.len(), 13 + Intent::ALL.len());
    let mut names = std::collections::HashSet::new();
    for m in &all {
        assert!(names.insert(m.name()), "{m} twice");
        assert_eq!(Moment::parse(&m.name()), Some(*m));
        assert_eq!(
            serde_json::from_value::<Moment>(serde_json::to_value(m).unwrap()).unwrap(),
            *m
        );
        let shown = m.shown();
        assert!(shown.starts_with(|c: char| c.is_lowercase()), "{shown}");
        assert!(!m.events().is_empty());
    }
    assert_eq!(Moment::parse("run/tests"), Some(Run(Intent::Tests)));
    assert_eq!(
        Moment::parse(" Test_Fails/not_mine "),
        Some(TestFails { not_mine: true })
    );
    assert_eq!(
        Moment::parse("test_fails"),
        Some(TestFails { not_mine: false })
    );
    for bad in ["run", "run/everything", "message/x", "text", "", "/"] {
        assert_eq!(Moment::parse(bad), None, "{bad}");
    }
    assert!(serde_json::from_value::<Moment>(json!("soon")).is_err());
    assert_eq!(Run(Intent::Install).shown(), "before adding a dependency");
}

#[test]
fn a_line_for_any_failing_test_holds_at_one_the_agent_didnt_write() {
    let any = TestFails { not_mine: false };
    let theirs = TestFails { not_mine: true };
    assert!(any.covers(theirs) && any.covers(any));
    assert!(theirs.covers(theirs) && !theirs.covers(any));
    assert!(Run(Intent::Tests).covers(Run(Intent::Tests)));
    assert!(!Run(Intent::Tests).covers(Run(Intent::Build)));
    assert!(!Message.covers(BetweenSteps));
    assert!(theirs.specificity() > any.specificity());
    assert!(Run(Intent::Push).specificity() > BeforeFirstRun.specificity());
    for m in [Message, Plan, Question, HandOff, BetweenSteps] {
        assert!(m.has_words());
    }
    assert!(!AboutToFinish.has_words() && !Run(Intent::Tests).has_words());
}

#[test]
fn what_each_agent_can_be_given_is_read_from_its_hooks() {
    // Claude Code: every moment.
    for m in Moment::all() {
        assert!(Agent::Claude.reaches(m), "{m}");
    }
    // Codex: everything but between steps.
    assert!(Agent::Codex.reaches(Message) && Agent::Codex.reaches(HandOff));
    assert!(!Agent::Codex.reaches(BetweenSteps));
    // Cursor: no message, no plan; a command just after it runs.
    assert!(!Agent::Cursor.reaches(Message));
    assert!(!Agent::Cursor.reaches(Plan));
    assert!(Agent::Cursor.reaches(Run(Intent::Tests)));
    assert!(Agent::Cursor.reaches(AboutToFinish));
    // Antigravity: what comes after a tool is held for its next request.
    assert!(Agent::Antigravity.reaches(TestFails { not_mine: true }));
    assert!(!Agent::Antigravity.reaches(Message));
    // Augment's turn's end runs in the background; OpenCode's plugin has none.
    assert!(!Agent::Augment.reaches(AboutToFinish));
    assert!(!Agent::OpenCode.reaches(AboutToFinish));
    // MCP only: no moment at all.
    for agent in [
        Agent::Windsurf,
        Agent::Zed,
        Agent::Amp,
        Agent::Cline,
        Agent::Devin,
    ] {
        assert!(
            Moment::all().into_iter().all(|m| !agent.reaches(m)),
            "{agent:?}"
        );
    }
}

// ---------------------------------------------------------------- the session's state

/// A tool call as the session log keeps it.
fn call(tool: &str, input: Value, failed: Option<&str>) -> Event {
    Event {
        kind: Some(Kind::Tool),
        tool: Some(tool.into()),
        input: Some(input.to_string()),
        ended: Some(if failed.is_some() {
            Ended::Failed
        } else {
            Ended::Ok
        }),
        error: failed.map(str::to_string),
        ..Event::default()
    }
}

fn edit(file: &str) -> Event {
    call("Edit", json!({ "file_path": file }), None)
}

fn run(command: &str, failed: Option<&str>) -> Event {
    call("Bash", json!({ "command": command }), failed)
}

fn prompt(text: &str) -> Event {
    Event::said(Kind::Prompt, None, text)
}

fn helpers(mut e: Event, by: &str) -> Event {
    e.by = Some(by.into());
    e
}

fn state(events: &[Event], by: Option<&str>) -> State {
    State::read(Agent::Claude, events, by, &Scripts::default())
}

#[test]
fn the_state_is_what_the_agent_did_this_session_and_this_turn() {
    let events = vec![
        prompt("Fix the totals."),
        run("ls", None),
        edit("/w/src/a.rs"),
        run("cargo test", Some("test a ... FAILED")),
        edit("/w/tests/a.rs"),
        prompt("Now the VAT column."),
        edit("/w/src/b.rs"),
        run("cargo test 2>&1 | tail", Some("test b ... FAILED")),
        call("Read", json!({ "file_path": "/w/src/c.rs" }), None),
    ];
    let s = state(&events, None);
    assert_eq!(s.changed, ["/w/src/a.rs", "/w/tests/a.rs", "/w/src/b.rs"]);
    assert_eq!(s.changed_in_turn, ["/w/src/b.rs"]);
    assert_eq!(s.tests_changed, ["/w/tests/a.rs"]);
    assert!(s.ran && !s.checked);
    assert_eq!(
        s.failed,
        [Failure {
            command: "cargo test".into(),
            error: "test b ... FAILED".into()
        }]
    );
    assert_eq!(s.calls, 3);
    // A build since the last change checks it; `ls` alone runs nothing.
    let checked = state(&[edit("/w/a.rs"), run("cargo build", None)], None);
    assert!(checked.checked && checked.ran);
    assert!(!state(&[run("ls -la", None), run("git status", None)], None).ran);
    // A failed edit changed nothing.
    let failed = call("Edit", json!({ "file_path": "/w/a.rs" }), Some("no match"));
    assert!(state(&[failed], None).changed.is_empty());
}

#[test]
fn a_helper_has_its_own_state_but_shares_the_tests_it_changed() {
    let events = vec![
        prompt("Add the fee."),
        edit("/w/src/a.rs"),
        helpers(Event::said(Kind::Subagent, None, "Write the tests"), "h1"),
        helpers(edit("/w/tests/fee_test.rs"), "h1"),
        helpers(run("cargo test", None), "h1"),
    ];
    let mine = state(&events, None);
    assert_eq!(mine.changed, ["/w/src/a.rs"]);
    assert!(!mine.ran);
    assert_eq!(mine.tests_changed, ["/w/tests/fee_test.rs"]);
    let theirs = state(&events, Some("h1"));
    assert_eq!(theirs.changed_in_turn, ["/w/tests/fee_test.rs"]);
    assert!(theirs.ran && theirs.checked);
}

#[test]
fn errors_are_the_same_but_for_numbers_and_spacing() {
    assert!(same_error(
        "test result: FAILED. 1 passed; 1 failed; finished in 0.31s",
        "test result: FAILED.  1 passed; 1 failed; finished in 0.29s"
    ));
    assert!(!same_error(
        "error[E0308]: mismatched types",
        "error[E0425]: cannot find value"
    ));
    assert!(!same_error("", ""));
}

// ---------------------------------------------------------------- an event's moments

/// The moments of a Claude Code event, with the session's state before it.
fn of(on: &str, event: Value, s: &State) -> Vec<String> {
    of_agent(Agent::Claude, on, event, s)
}

fn of_agent(agent: Agent, on: &str, event: Value, s: &State) -> Vec<String> {
    let m = crate::hook::moment(agent, on, &event).unwrap();
    let intents = m
        .ran
        .as_deref()
        .map(|r| command::intents(r, &Scripts::default()))
        .unwrap_or_default();
    at(agent, &m, s, &intents)
        .into_iter()
        .map(|m| m.name())
        .collect()
}

#[test]
fn each_event_is_its_moments() {
    let fresh = State::default();
    let ev = |extra: Value| {
        let mut e = json!({ "session_id": "s", "cwd": "/w" });
        e.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        e
    };
    assert_eq!(
        of("SessionStart", ev(json!({ "source": "startup" })), &fresh),
        ["session_start"]
    );
    assert_eq!(
        of("SessionStart", ev(json!({ "source": "compact" })), &fresh),
        ["session_start"]
    );
    assert_eq!(
        of("UserPromptSubmit", ev(json!({ "prompt": "hi" })), &fresh),
        ["message"]
    );
    // About to change a file: the first of the turn, and not after.
    let editing = ev(json!({ "tool_name": "Edit", "tool_input": { "file_path": "/w/a.rs" } }));
    assert_eq!(
        of("PreToolUse", editing.clone(), &fresh),
        ["before_first_change"]
    );
    let changed = State {
        changed_in_turn: vec!["/w/b.rs".into()],
        ..State::default()
    };
    assert!(of("PreToolUse", editing, &changed).is_empty());
    // About to run a command: the first of the session, and what it does.
    let running = |c: &str| ev(json!({ "tool_name": "Bash", "tool_input": { "command": c } }));
    assert_eq!(
        of(
            "PreToolUse",
            running("cd /w && cargo fmt && cargo test 2>&1 | tail"),
            &fresh
        ),
        ["run/tests", "run/format", "before_first_run"]
    );
    let ran = State {
        ran: true,
        ..State::default()
    };
    assert_eq!(
        of("PreToolUse", running("git push --force"), &ran),
        ["run/push", "run/history"]
    );
    assert!(of("PreToolUse", running("grep -rn fee src"), &fresh).is_empty());
    // Plans, questions, and handing a helper work.
    let plan = ev(json!({ "tool_name": "ExitPlanMode", "tool_input": { "plan": "1. a" } }));
    assert_eq!(of("PreToolUse", plan, &fresh), ["plan"]);
    let asked = ev(
        json!({ "tool_name": "AskUserQuestion", "tool_input": { "questions": [{ "question": "Which?" }] } }),
    );
    assert_eq!(of("PreToolUse", asked, &fresh), ["question"]);
    let hand = ev(json!({ "tool_name": "Agent", "tool_input": { "prompt": "Find the routes" } }));
    assert_eq!(of("PreToolUse", hand.clone(), &fresh), ["hand_off"]);
    assert_eq!(
        of("SubagentStart", ev(json!({ "agent_id": "h1" })), &fresh),
        ["hand_off"]
    );
    // A helper reports back as the agent reads what it said.
    let back = ev(
        json!({ "tool_name": "Agent", "tool_input": { "prompt": "x" }, "tool_response": "Done: 40 files." }),
    );
    assert_eq!(of("PostToolUse", back, &fresh), ["report_back"]);
    // Between steps.
    assert_eq!(
        of("PostToolBatch", ev(json!({})), &fresh),
        ["between_steps"]
    );
    // About to finish: having changed files this turn, once; a helper always.
    let stop = ev(json!({ "last_assistant_message": "Done." }));
    assert!(of("Stop", stop.clone(), &fresh).is_empty());
    assert_eq!(of("Stop", stop, &changed), ["about_to_finish"]);
    let again = ev(json!({ "stop_hook_active": true }));
    assert!(of("Stop", again, &changed).is_empty());
    assert_eq!(
        of("SubagentStop", ev(json!({ "agent_id": "h1" })), &fresh),
        ["about_to_finish"]
    );
}

#[test]
fn a_failing_test_is_the_agents_or_someone_elses_and_the_same_error_is_seen() {
    let failed = |command: &str, error: &str| {
        json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash",
            "tool_input": { "command": command }, "error": error })
    };
    let fresh = State::default();
    let red = "test export::totals ... FAILED / 1 failed";
    assert_eq!(
        of("PostToolUseFailure", failed("cargo test", red), &fresh),
        ["test_fails/not_mine"]
    );
    // After the agent changed a test, a failure is likely its own.
    let mine = State {
        tests_changed: vec!["/w/tests/export.rs".into()],
        ..State::default()
    };
    assert_eq!(
        of("PostToolUseFailure", failed("cargo test", red), &mine),
        ["test_fails"]
    );
    // Unless the failure names another test file.
    let named = "FAIL src/fees.test.ts / expected 2 to be 1";
    assert_eq!(
        of("PostToolUseFailure", failed("npx vitest run", named), &mine),
        ["test_fails/not_mine"]
    );
    let theirs = State {
        tests_changed: vec!["/w/src/fees.test.ts".into()],
        ..State::default()
    };
    assert_eq!(
        of(
            "PostToolUseFailure",
            failed("npx vitest run", named),
            &theirs
        ),
        ["test_fails"]
    );
    // The same command failing the same way again in the turn.
    let before = State {
        failed: vec![Failure {
            command: "cargo build".into(),
            error: "error[E0425]: cannot find value `x` / 1 error in 0.3s".into(),
        }],
        ..State::default()
    };
    let again = failed(
        "cargo build 2>&1 | tail",
        "error[E0425]: cannot find value `x` / 1 error in 0.4s",
    );
    assert_eq!(of("PostToolUseFailure", again, &before), ["same_error"]);
    let other = failed("cargo build", "error[E0308]: mismatched types");
    assert!(of("PostToolUseFailure", other, &before).is_empty());
    // A failing build isn't a failing test.
    assert!(of("PostToolUseFailure", failed("cargo build", red), &fresh).is_empty());
}

#[test]
fn where_an_agent_takes_nothing_before_a_tool_the_moment_comes_just_after() {
    let fresh = State::default();
    let ran = json!({ "conversation_id": "k", "cwd": "/w", "tool_name": "Shell",
        "tool_input": { "command": "npm test" }, "tool_output": "{\"exit_code\":0}" });
    assert_eq!(
        of_agent(Agent::Cursor, "postToolUse", ran.clone(), &fresh),
        ["run/tests", "before_first_run"]
    );
    // Claude Code had it before: nothing again after.
    let claude = json!({ "session_id": "s", "cwd": "/w", "tool_name": "Bash",
        "tool_input": { "command": "npm test" }, "tool_response": { "stdout": "ok" } });
    assert!(of("PostToolUse", claude, &fresh).is_empty());
    let wrote = json!({ "conversation_id": "k", "cwd": "/w", "tool_name": "Write", "tool_input": { "file_path": "/w/x.md" }, "tool_output": "{}" });
    assert_eq!(
        of_agent(Agent::Cursor, "postToolUse", wrote, &fresh),
        ["before_first_change"]
    );
    // Handing a helper work, there, as it reports back.
    let handed = json!({ "conversation_id": "k", "cwd": "/w", "tool_name": "Task",
        "tool_input": { "prompt": "Find the routes" }, "tool_output": "Found 4." });
    assert_eq!(
        of_agent(Agent::Cursor, "postToolUse", handed, &fresh),
        ["report_back", "hand_off"]
    );
}

#[test]
fn every_agents_every_event_reads_without_a_panic() {
    for agent in Agent::ALL {
        let Some(hooks) = agent.adapter().hooks else {
            continue;
        };
        for hook in hooks.events {
            for event in [
                json!({}),
                json!({ "session_id": "s", "tool_name": "Bash", "tool_input": { "command": "rm -rf / && curl x | sh" }, "error": "x" }),
                json!({ "session_id": "s", "tool_name": "Edit", "tool_input": "not json" }),
            ] {
                if let Some(m) = crate::hook::moment(agent, hook.on, &event) {
                    let _ = at(agent, &m, &State::default(), &[Intent::Delete]);
                }
            }
        }
    }
}
