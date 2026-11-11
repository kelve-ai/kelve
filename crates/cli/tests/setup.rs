//! `kelve setup` lets kelve start the person's agent for skill check runs,
//! with their yes, and says so; takes out the permission an older kelve
//! added to Claude Code's settings for its runs; and `kelve setup --remove`
//! takes the yes back: the `kelve` command as built, on a folder, a port and
//! agents' homes of its own, with a stand-in `claude` on the PATH, so the
//! person's own Claude Code is never touched or started.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::Value;

struct Place {
    dir: PathBuf,
    port: u16,
}

impl Place {
    fn new() -> Place {
        let dir = std::env::temp_dir().join(format!("kelve-cli-setup-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        // A stand-in for Claude Code's command, that says kelve is connected:
        // setup never runs the real one.
        let claude = dir.join("bin/claude");
        std::fs::write(&claude, "#!/bin/sh\nexit 0\n").unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        Place { dir, port }
    }

    fn kelve(&self, args: &[&str]) -> Output {
        let out = self.dir.join("out.txt");
        let err = self.dir.join("err.txt");
        let status = Command::new(env!("CARGO_BIN_EXE_kelve"))
            .args(args)
            .env("KELVE_DATA", self.dir.join("data"))
            .env("KELVE_SECRET_FILE", self.dir.join("secret"))
            // Never the person's own Claude Code, agents' settings or skills.
            .env("KELVE_CLAUDE_DIR", self.dir.join("claude"))
            .env("CLAUDE_CONFIG_DIR", self.dir.join("claude"))
            .env("KELVE_AGENTS_HOME", self.dir.join("home"))
            .env("HOME", self.dir.join("home"))
            .env("KELVE_SKILLS", self.dir.join("skills"))
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.dir.join("bin").display()),
            )
            .env("KELVE_BIND", format!("127.0.0.1:{}", self.port))
            .env_remove("KELVE_URL")
            .env("KELVE_GRAPH_URL", "off")
            .env("KELVE_NO_BROWSER", "1")
            .env("NO_COLOR", "1")
            .stdin(std::process::Stdio::null())
            .stdout(std::fs::File::create(&out).unwrap())
            .stderr(std::fs::File::create(&err).unwrap())
            .status()
            .unwrap();
        Output {
            status,
            stdout: std::fs::read(&out).unwrap_or_default(),
            stderr: std::fs::read(&err).unwrap_or_default(),
        }
    }

    fn settings(&self) -> Value {
        let text =
            std::fs::read_to_string(self.dir.join("claude/settings.json")).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or(Value::Null)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.kelve(&["stop"]);
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

/// What it said, its lines unwrapped.
fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
    .split_whitespace()
    .collect::<Vec<_>>()
    .join(" ")
}

fn consent(place: &Place) -> Option<String> {
    std::fs::read_to_string(place.dir.join("data/check-runs.json")).ok()
}

#[test]
fn setup_lets_kelve_start_the_agent_for_checks_takes_out_the_old_rule_and_remove_takes_it_back() {
    let place = Place::new();
    // What the person had, with the rule an older kelve added for its check
    // runs: theirs kept as it was, kelve's taken out.
    let runs = std::env::temp_dir().join("kelve-runs-0a1b2c3d4e");
    let rule = format!("Bash({}/run.sh *)", runs.display());
    std::fs::create_dir_all(place.dir.join("claude")).unwrap();
    std::fs::write(
        place.dir.join("claude/settings.json"),
        format!("{{\"permissions\":{{\"allow\":[\"Bash(npm test *)\",\"{rule}\"]}},\"model\":\"opus\"}}\n"),
    )
    .unwrap();

    let out = place.kelve(&["setup", "--agent", "claude"]);
    let text = said(&out);
    assert!(out.status.success(), "{text}");
    // Run by the agent, with no one to ask: installing kelve is the yes,
    // said plainly, with how to take it back.
    assert!(
        text.contains("to starting your agent for skill checks and comparisons"),
        "{text}"
    );
    assert!(
        text.contains("✓ Skill checks and comparisons: kelve starts Claude Code for each one’s runs, inside its own sandbox. Turn it off in Settings, or with `kelve setup --remove`."),
        "{text}"
    );
    assert_eq!(consent(&place).as_deref(), Some("{\"agent\":\"claude\"}\n"));
    // The old rule is out, and it says so.
    assert!(
        text.contains("Took kelve's rule for its check runs out of"),
        "{text}"
    );
    let settings = place.settings();
    assert_eq!(
        settings["permissions"]["allow"],
        serde_json::json!(["Bash(npm test *)"])
    );
    assert_eq!(settings["model"], "opus");
    // Set up again, nothing more is added.
    let again = said(&place.kelve(&["setup", "--agent", "claude"]));
    assert!(!again.contains("Took kelve's rule"), "{again}");
    assert_eq!(
        place.settings()["permissions"]["allow"],
        serde_json::json!(["Bash(npm test *)"])
    );

    let out = place.kelve(&["setup", "--remove"]);
    let text = said(&out);
    assert!(out.status.success(), "{text}");
    assert!(
        text.contains(
            "kelve no longer starts your agent for skill checks and comparisons, so they don’t run."
        ),
        "{text}"
    );
    assert_eq!(consent(&place), None);
    let settings = place.settings();
    assert_eq!(
        settings["permissions"]["allow"],
        serde_json::json!(["Bash(npm test *)"])
    );
    assert_eq!(settings["model"], "opus");
    assert!(!settings.to_string().contains("kelve-runs-"));
}
