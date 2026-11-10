//! `kelve setup` adds one narrow permission to Claude Code's settings, for
//! starting kelve's check runs and nothing else, says what it added, and
//! `kelve setup --remove` takes it out: the `kelve` command as built, on a
//! folder, a port and agents' homes of its own, with a stand-in `claude` on
//! the PATH, so the person's own Claude Code is never touched.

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

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn setup_lets_claude_code_start_kelves_runs_alone_and_remove_takes_it_out() {
    let place = Place::new();
    // What the person had: kept as it was, in and out.
    std::fs::create_dir_all(place.dir.join("claude")).unwrap();
    std::fs::write(
        place.dir.join("claude/settings.json"),
        "{\"permissions\":{\"allow\":[\"Bash(npm test *)\"]},\"model\":\"opus\"}\n",
    )
    .unwrap();

    let out = place.kelve(&["setup", "--agent", "claude"]);
    let text = said(&out);
    assert!(out.status.success(), "{text}");
    let runs = kelve_server::check_runs::dir_for(&place.dir.join("data"));
    let rule = format!("Bash({}/run.sh *)", runs.display());
    // It says what it added, and how to take it out.
    assert!(text.contains(&rule), "{text}");
    assert!(
        text.contains("`kelve setup --remove` takes it out"),
        "{text}"
    );
    let settings = place.settings();
    let allow: Vec<&str> = settings["permissions"]["allow"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    // One rule, for kelve's run script alone: never the agent, never Bash.
    assert_eq!(allow, ["Bash(npm test *)", rule.as_str()]);
    assert_eq!(settings["model"], "opus");
    // Set up again, it's there once.
    place.kelve(&["setup", "--agent", "claude"]);
    assert_eq!(
        place.settings()["permissions"]["allow"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    let out = place.kelve(&["setup", "--remove"]);
    let text = said(&out);
    assert!(out.status.success(), "{text}");
    assert!(
        text.contains("asks again before it starts kelve's check runs"),
        "{text}"
    );
    let settings = place.settings();
    assert_eq!(
        settings["permissions"]["allow"],
        serde_json::json!(["Bash(npm test *)"])
    );
    assert_eq!(settings["model"], "opus");
    assert!(!settings.to_string().contains("kelve-runs-"));
}
