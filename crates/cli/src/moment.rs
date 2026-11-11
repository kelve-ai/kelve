//! `kelve moment`: what kelve's hook runs, on each agent's own events
//! (`core::hook`). The installed command names the agent and the event: `kelve
//! moment --agent codex --on PostToolUse`. As the person sends a message: one
//! line, once for each version, when a newer kelve is out; and what
//! they sent, short and with secrets stripped, kept to catch what they
//! corrected (`server::moment`); and the person's skills, as their session
//! starts. As the agent reads or edits a file: the skill for that kind of
//! work, the first time. As the turn ends: to show its work in kelve, when
//! it hasn't, and the jobs waiting for it. As it opens something in kelve:
//! nothing, but kelve keeps that its session handed that work over. As the
//! agent compacts its conversation, where its hook can say so: the skills
//! again. In a check's run whose part kelve's hook gives, what the run's
//! folder says to give, at the moment the person's own sessions would get
//! it, without reaching kelve (`check_run`). It reads the event on
//! standard input,
//! answers in a fraction of a second (a few seconds as a turn ends, or as
//! something is opened) or says nothing, and starts nothing when kelve isn't
//! running. Never an error. At every event it passes on what the session
//! log keeps (`core::hook::step`): on events kelve only logs, that alone.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use kelve_core::hook::{Agent, Moment, Skill, bench, moment, reply, skill};
use kelve_core::skills::runs::{self, Pushed};
use serde_json::Value;

use crate::client::Kelve;

/// How long the hook waits for kelve.
const WAIT: Duration = Duration::from_millis(200);
/// How long it waits at a session's first moment: kelve has the most to say
/// then, the skills the session starts with, and a skill it says once a
/// session is lost if the hook gives up first.
const FIRST_WAIT: Duration = Duration::from_millis(500);
/// How long it waits as a turn ends: the agent is done, so what kelve has
/// for it then isn't lost. And as the agent opens something in kelve, which
/// is busy then keeping what was handed over: it's kept for its session.
const END_WAIT: Duration = Duration::from_secs(3);

/// The agent and event, from the command's flags, else from the event, for
/// a hook installed before they were named: Claude Code's.
fn which(agent: Option<&str>, on: Option<&str>, event: &Value) -> (Agent, String) {
    let agent = agent.and_then(Agent::parse).unwrap_or(Agent::Claude);
    let on = on
        .map(str::to_string)
        .or_else(|| event["hook_event_name"].as_str().map(str::to_string))
        .unwrap_or_else(|| "UserPromptSubmit".into());
    (agent, on)
}

/// `kelve moment`.
pub async fn run(
    agent: Option<&str>,
    on: Option<&str>,
    bench: Option<&Path>,
) -> anyhow::Result<()> {
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return Ok(());
    }
    let event: Value = serde_json::from_str(&input).unwrap_or(Value::Null);
    let (agent, on) = which(agent, on, &event);
    let Some(m) = moment(agent, &on, &event) else {
        return Ok(());
    };
    // An event only logged: nothing to say, and nothing in a verified or a
    // check's run, whose agent kelve started.
    let logged = m.what == "logged";
    if logged && (bench.is_some() || std::env::var_os(runs::RUN_VAR).is_some()) {
        return Ok(());
    }
    if let Some(folder) = bench {
        let given = given_file(&m.session);
        let text = benched(&m, agent, folder, &given);
        if !text.is_empty() {
            // The runner reads this back: the skills reached the agent.
            let _ = std::fs::write(delivered_file(), "1");
        }
        if let Some(out) = reply(agent, &on, &text) {
            anstream::println!("{out}");
        }
        return Ok(());
    }
    if let Some((folder, pushed)) = check_run(std::env::var_os(runs::RUN_VAR), &m) {
        let text = in_run(&m, &folder, &pushed);
        if let Some(out) = reply(agent, &on, &text) {
            anstream::println!("{out}");
        }
        return Ok(());
    }
    let wait = if matches!(m.what.as_str(), "end" | "opened") {
        END_WAIT
    } else if logged {
        // Never a session's first: that's for the moment kelve speaks at.
        WAIT
    } else if m.what == "compacted" || first_moment(&m.session) {
        FIRST_WAIT
    } else {
        WAIT
    };
    let Ok(kelve) = Kelve::new(wait) else {
        return Ok(());
    };
    // As the person sends a message:
    let text = if m.what == "prompt" {
        // Both at once, so the hook still answers within its wait: a newer
        // kelve, and the skills the session starts with.
        let (told, asked) = tokio::join!(
            kelve.send(kelve.post("/api/agent/update/tell")),
            kelve.send(kelve.post("/api/agent/moment").json(&m))
        );
        let update = told
            .ok()
            .and_then(|t| t["line"].as_str().map(str::to_string));
        let asked = asked
            .ok()
            .and_then(|t| t["text"].as_str().map(str::to_string))
            .filter(|t| !t.is_empty());
        [update, asked]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        match kelve.send(kelve.post("/api/agent/moment").json(&m)).await {
            Ok(v) => v["text"].as_str().unwrap_or_default().to_string(),
            Err(_) => String::new(),
        }
    };
    if let Some(out) = reply(agent, &on, &text) {
        anstream::println!("{out}");
    }
    Ok(())
}

/// The check's run this moment is in, when kelve's hook gives its part
/// there: the run's folder, from the variable kelve's script for it sets,
/// and what to give, from the file kelve wrote there. Only for a moment in
/// that run's own copy, and a folder named as kelve names its runs.
fn check_run(var: Option<std::ffi::OsString>, m: &Moment) -> Option<(PathBuf, Pushed)> {
    let folder = PathBuf::from(var?);
    if !folder.file_name()?.to_str()?.starts_with("r-") {
        return None;
    }
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    if !real(Path::new(&m.cwd)).starts_with(real(&folder.join("work"))) {
        return None;
    }
    let text = std::fs::read_to_string(folder.join(runs::PUSHED)).ok()?;
    Some((folder, serde_json::from_str(&text).ok()?))
}

/// What kelve's hook says at a moment in a check's run: the part, the first
/// time the moment is one the person's sessions get the skill at, and again
/// after a compaction, as they would. What it gave is kept in the run's
/// temporary folder, by session; where that can't be written, it gives
/// nothing, so it never says it twice, and the check says the part didn't
/// reach the run.
fn in_run(m: &Moment, folder: &Path, pushed: &Pushed) -> String {
    let place = runs::Place::new(
        &folder.parent().unwrap_or(folder).display().to_string(),
        &folder.file_name().unwrap_or_default().to_string_lossy(),
    );
    let gave_file = PathBuf::from(place.gave());
    let mut gave: Vec<String> = std::fs::read_to_string(&gave_file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let keep = |gave: &Vec<String>| {
        std::fs::write(&gave_file, serde_json::to_string(gave).unwrap_or_default()).is_ok()
    };
    if m.what == "compacted" && gave.contains(&m.session) {
        gave.retain(|s| *s != m.session);
        if !keep(&gave) {
            return String::new();
        }
    }
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let work = real(Path::new(&place.work));
    let file = m.file.as_deref().map(|f| {
        real(Path::new(f))
            .strip_prefix(&work)
            .map(|r| r.display().to_string())
            .unwrap_or_else(|_| f.to_string())
    });
    if pushed.text.is_empty()
        || gave.contains(&m.session)
        || !runs::gives_at(pushed, &m.what, file.as_deref())
    {
        return String::new();
    }
    gave.push(m.session.clone());
    if !keep(&gave) {
        return String::new();
    }
    pushed.text.clone()
}

/// A session's id as a file's name: its letters, digits and dashes, 64 at most.
fn session_name(session: &str) -> String {
    session
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(64)
        .collect()
}

/// Whether this is the session's first moment the hook has seen: each
/// session leaves an empty file in the temporary folder as it's first seen.
fn first_moment(session: &str) -> bool {
    let name = session_name(session);
    if name.is_empty() {
        return false;
    }
    let seen = std::env::temp_dir().join(format!("kelve-moment-seen-{name}"));
    if seen.exists() {
        return false;
    }
    std::fs::write(&seen, b"").is_ok()
}

/// Where a benchmark run's hook keeps the skills it has handed over in a
/// session: `KELVE_BENCH_GIVEN`, or a file in the temporary folder, named for
/// the session.
fn given_file(session: &str) -> PathBuf {
    if let Some(file) = std::env::var_os("KELVE_BENCH_GIVEN") {
        return PathBuf::from(file);
    }
    std::env::temp_dir().join(format!("kelve-bench-given-{}.json", session_name(session)))
}

/// Where a benchmark run's hook says it handed skills over at all, for the
/// runner to read back: a run where they never reached the agent isn't a
/// score (research/benchmarks-and-loop.md, §3.3).
pub fn delivered_file() -> PathBuf {
    std::env::temp_dir().join("kelve-bench-delivered")
}

/// What a verified run's hook says, from the skills in `folder`, one
/// folder each with its `SKILL.md`, as the person's own sessions are told
/// (`core::hook::bench`), keeping what it handed over in `given`. Nothing
/// leaves the computer it runs on: no kelve, no network.
fn benched(m: &Moment, agent: Agent, folder: &Path, given: &Path) -> String {
    let mut skills: Vec<Skill> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            let file = entry.path().join("SKILL.md");
            let text = std::fs::read_to_string(&file).ok()?;
            Some(skill(&name, &file.display().to_string(), &text))
        })
        .collect();
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    let before: Vec<String> = std::fs::read_to_string(given)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let (text, now) = bench(m, agent, &skills, &before);
    if now != before {
        let _ = std::fs::write(given, serde_json::to_string(&now).unwrap_or_default());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_hook_installed_before_agents_were_named_is_claude_codes() {
        let (agent, on) = which(
            None,
            None,
            &json!({ "hook_event_name": "PostToolUseFailure" }),
        );
        assert_eq!((agent, on.as_str()), (Agent::Claude, "PostToolUseFailure"));
        let (agent, on) = which(Some("cursor"), Some("postToolUse"), &json!({}));
        assert_eq!((agent, on.as_str()), (Agent::Cursor, "postToolUse"));
    }

    #[test]
    fn a_sessions_first_moment_is_the_first_only() {
        let session = format!("first-moment-test-{}", std::process::id());
        assert!(first_moment(&session));
        assert!(!first_moment(&session));
        assert!(!first_moment(""), "no session, no first");
        let _ =
            std::fs::remove_file(std::env::temp_dir().join(format!("kelve-moment-seen-{session}")));
    }

    #[test]
    fn a_check_run_is_given_its_part_by_the_hook_once_at_its_moment_and_after_compacting() {
        let runs = std::env::temp_dir().join(format!("kelve-runs-test-{}", std::process::id()));
        let folder = runs.join("r-0123456789ab");
        let work = folder.join("work");
        std::fs::create_dir_all(work.join("src")).unwrap();
        std::fs::create_dir_all(folder.join("tmp")).unwrap();
        let pushed = Pushed {
            kind: Some("rust".into()),
            text: "kelve: the person's own skills… No unwrap".into(),
        };
        std::fs::write(
            folder.join(runs::PUSHED),
            serde_json::to_string(&pushed).unwrap(),
        )
        .unwrap();
        let w = work.display().to_string();
        let prompt = moment(
            Agent::Codex,
            "UserPromptSubmit",
            &json!({ "session_id": "s", "cwd": w, "prompt": "Fix it" }),
        )
        .unwrap();
        let read = |file: &str, agent: Agent, on: &str, tool: &str| {
            moment(
                agent,
                on,
                &json!({ "session_id": "s", "cwd": w, "tool_name": tool,
                    "tool_input": { "file_path": work.join(file).display().to_string() } }),
            )
            .unwrap()
        };
        let var = Some(folder.clone().into_os_string());
        // Only with kelve's variable for this run, and in its copy.
        assert!(check_run(None, &prompt).is_none());
        assert!(check_run(Some(runs.join("x").into_os_string()), &prompt).is_none());
        let mut elsewhere = prompt.clone();
        elsewhere.cwd = runs.display().to_string();
        assert!(check_run(var.clone(), &elsewhere).is_none());
        let (f, p) = check_run(var.clone(), &prompt).unwrap();
        assert_eq!(p, pushed);
        // A kind's part: not on the message, nor a file of another kind;
        // on the first Rust file, once, in Codex's and Gemini CLI's terms.
        assert_eq!(in_run(&prompt, &f, &p), "");
        let readme = read("README.md", Agent::Gemini, "AfterTool", "read_file");
        assert_eq!(in_run(&readme, &f, &p), "");
        let lib = read("src/lib.rs", Agent::Gemini, "AfterTool", "read_file");
        assert_eq!(in_run(&lib, &f, &p), pushed.text);
        assert_eq!(in_run(&lib, &f, &p), "", "once a session");
        assert!(
            std::path::Path::new(
                &runs::Place::new(&runs.display().to_string(), "r-0123456789ab").gave()
            )
            .is_file()
        );
        // After compacting, again at its next moment.
        let compacted = moment(
            Agent::Codex,
            "SessionStart",
            &json!({ "session_id": "s", "cwd": w, "source": "compact" }),
        )
        .unwrap();
        assert_eq!(in_run(&compacted, &f, &p), "");
        let edit = read("src/lib.rs", Agent::Codex, "PostToolUse", "Edit");
        assert_eq!(in_run(&edit, &f, &p), pushed.text);
        // The run without the part: the same file, saying nothing.
        let without = Pushed {
            text: String::new(),
            ..pushed.clone()
        };
        let other = read("src/main.rs", Agent::Claude, "PostToolUse", "Read");
        let mut other = other;
        other.session = "t".into();
        assert_eq!(in_run(&other, &f, &without), "");
        // How you work: on the message.
        let start = Pushed {
            kind: None,
            ..pushed.clone()
        };
        let mut fresh = prompt.clone();
        fresh.session = "u".into();
        assert_eq!(in_run(&fresh, &f, &start), pushed.text);
        // Where what it gave can't be kept, nothing.
        std::fs::remove_dir_all(folder.join("tmp")).unwrap();
        fresh.session = "v".into();
        assert_eq!(in_run(&fresh, &f, &start), "");
        let _ = std::fs::remove_dir_all(&runs);
    }

    #[test]
    fn a_verified_run_reads_its_skills_from_a_folder() {
        let dir = std::env::temp_dir().join(format!("kelve-bench-test-{}", std::process::id()));
        let skills = dir.join("skills");
        std::fs::create_dir_all(skills.join("everywhere")).unwrap();
        std::fs::create_dir_all(skills.join("rust")).unwrap();
        std::fs::create_dir_all(skills.join("empty")).unwrap();
        std::fs::write(
            skills.join("everywhere/SKILL.md"),
            "---\nname: everywhere\ndescription: All work\n---\nSmall changes.\n",
        )
        .unwrap();
        std::fs::write(
            skills.join("rust/SKILL.md"),
            "---\nname: rust\n---\nOne error enum.\n",
        )
        .unwrap();
        let given = dir.join("given.json");
        let event = json!({ "session_id": "s1", "cwd": "/workspace", "prompt": "Add a flag" });
        let m = moment(Agent::Claude, "UserPromptSubmit", &event).unwrap();
        let said = benched(&m, Agent::Claude, &skills, &given);
        assert!(
            said.starts_with("kelve: the person's own skills for this work"),
            "{said}"
        );
        let file = skills.join("everywhere/SKILL.md").display().to_string();
        assert!(
            said.contains(&format!("<skill name=\"everywhere\" file=\"{file}\">")),
            "{said}"
        );
        assert!(!said.contains("rust"), "{said}");
        assert_eq!(benched(&m, Agent::Claude, &skills, &given), "");
        let read = json!({
            "session_id": "s1", "cwd": "/workspace", "tool_name": "Read",
            "tool_input": { "file_path": "/workspace/src/lib.rs" }
        });
        let m = moment(Agent::Claude, "PostToolUse", &read).unwrap();
        assert!(benched(&m, Agent::Claude, &skills, &given).contains("One error enum."));
        // After compacting, How you work again.
        let compact = json!({ "session_id": "s1", "cwd": "/workspace", "source": "compact" });
        let m = moment(Agent::Claude, "SessionStart", &compact).unwrap();
        assert!(benched(&m, Agent::Claude, &skills, &given).contains("Small changes."));
        // A folder that isn't there says nothing.
        assert_eq!(
            benched(&m, Agent::Claude, &dir.join("none"), &dir.join("g2.json")),
            ""
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
