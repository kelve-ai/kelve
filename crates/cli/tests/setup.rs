//! `kelve setup` finds the person's agents and connects each, with their
//! yes, and says so; and `kelve setup --undo` takes everything out again,
//! leaving the rest of each agent's settings as they were: the `kelve`
//! command as built, on a folder, a port and agents' homes of its own,
//! with a stand-in `claude` on the PATH, so the person's own agents are
//! never touched or started.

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
    fn new(name: &str) -> Place {
        let dir =
            std::env::temp_dir().join(format!("kelve-cli-setup-{name}-{}", std::process::id()));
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
            // Never the person's own Claude Code or agents' settings.
            .env("KELVE_CLAUDE_DIR", self.dir.join("claude"))
            .env("CLAUDE_CONFIG_DIR", self.dir.join("claude"))
            .env("KELVE_AGENTS_HOME", self.dir.join("home"))
            .env("HOME", self.dir.join("home"))
            // Nor where any other agent was moved to.
            .env_remove("CODEX_HOME")
            .env_remove("COPILOT_HOME")
            .env_remove("QWEN_HOME")
            .env_remove("QODER_CONFIG_DIR")
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.dir.join("bin").display()),
            )
            .env("KELVE_BIND", format!("127.0.0.1:{}", self.port))
            .env_remove("KELVE_URL")
            .env("KELVE_BROWSER", "false")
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

#[test]
fn setup_adds_kelves_hook_and_undo_takes_everything_out_leaving_the_rest() {
    let place = Place::new("hook");
    // What the person had: kept as it was.
    std::fs::create_dir_all(place.dir.join("claude")).unwrap();
    std::fs::write(
        place.dir.join("claude/settings.json"),
        "{\"permissions\":{\"allow\":[\"Bash(npm test *)\"]},\"model\":\"opus\"}\n",
    )
    .unwrap();

    let out = place.kelve(&["setup", "--agent", "claude"]);
    let text = said(&out);
    assert!(out.status.success(), "{text}");
    // Run by the agent, with no one to ask: installing kelve is the yes,
    // said plainly, with how to take it back.
    assert!(
        text.contains("so kelve takes installing it as yes, and says what it did"),
        "{text}"
    );
    assert!(
        text.contains("`kelve setup --undo` takes it all out."),
        "{text}"
    );
    for gone in ["comparison", "skills", "kelve-jobs", "hands work over"] {
        assert!(!text.contains(gone), "{gone}: {text}");
    }
    let settings = place.settings();
    assert!(settings["hooks"].to_string().contains("kelve moment"));
    assert_eq!(settings["model"], "opus");
    assert_eq!(
        settings["permissions"]["allow"],
        serde_json::json!(["Bash(npm test *)"])
    );

    let out = place.kelve(&["setup", "--undo"]);
    let text = said(&out);
    assert!(out.status.success(), "{text}");
    assert!(
        text.contains("Took kelve out of Claude Code: its hook from")
            && text.contains("and its MCP server."),
        "{text}"
    );
    assert_eq!(
        place.settings(),
        serde_json::json!({ "permissions": { "allow": ["Bash(npm test *)"] }, "model": "opus" })
    );
    // Nothing left to take out.
    std::fs::write(place.dir.join("bin/claude"), "#!/bin/sh\nexit 1\n").unwrap();
    let again = said(&place.kelve(&["setup", "--undo"]));
    assert!(
        again.contains("kelve wasn't in any agent's settings."),
        "{again}"
    );
}

#[test]
fn setup_finds_every_agent_connects_each_once_and_undo_leaves_theirs() {
    let place = Place::new("every");
    let home = place.dir.join("home");
    // Cursor, with servers of the person's own; Gemini CLI; Amp; Zed, whose
    // settings have comments kelve can't keep.
    std::fs::create_dir_all(home.join(".cursor")).unwrap();
    let cursor = r#"{"mcpServers":{"other":{"command":"x"}}}"#;
    std::fs::write(home.join(".cursor/mcp.json"), cursor).unwrap();
    std::fs::create_dir_all(home.join(".gemini/tmp")).unwrap();
    std::fs::create_dir_all(home.join(".config/amp")).unwrap();
    std::fs::create_dir_all(home.join(".config/zed")).unwrap();
    let zed = "// mine\n{}\n";
    std::fs::write(home.join(".config/zed/settings.json"), zed).unwrap();

    let out = place.kelve(&["setup"]);
    let text = said(&out);
    assert!(out.status.success(), "{text}");
    // Claude Code, by its stand-in command.
    assert!(
        text.contains("Found Claude Code, Cursor, Gemini CLI, Zed and Amp."),
        "{text}"
    );
    assert!(text.contains("✓ Cursor: its hook in"), "{text}");
    assert!(
        text.contains("Restart Gemini CLI, so it reads kelve's hooks."),
        "{text}"
    );
    assert!(
        text.contains("settings.json isn't JSON kelve can read, so it's left as it is. Add kelve to it yourself: {\"context_servers\"")
            && !text.contains("Zed was connected already"),
        "says what to add to Zed: {text}"
    );
    assert!(text.contains("Any other agent with MCP"), "{text}");
    let read = |p: &str| std::fs::read_to_string(home.join(p)).unwrap_or_default();
    assert!(read(".cursor/hooks.json").contains("kelve moment --agent cursor"));
    assert!(
        read(".cursor/mcp.json").contains("other")
            && read(".cursor/mcp.json").contains("\"kelve\"")
    );
    assert!(read(".gemini/settings.json").contains("kelve moment --agent gemini"));
    assert!(read(".config/amp/settings.json").contains("amp.mcpServers"));
    assert_eq!(read(".config/zed/settings.json"), zed);

    // Again: nothing changes.
    let again = said(&place.kelve(&["setup"]));
    assert!(again.contains("✓ Cursor was connected already."), "{again}");
    assert!(
        again.contains("✓ Gemini CLI was connected already."),
        "{again}"
    );

    let out = place.kelve(&["setup", "--undo"]);
    let text = said(&out);
    assert!(out.status.success(), "{text}");
    assert!(text.contains("Took kelve out of Cursor"), "{text}");
    assert!(
        !home.join(".cursor/hooks.json").exists() || !read(".cursor/hooks.json").contains("kelve")
    );
    assert_eq!(
        serde_json::from_str::<Value>(&read(".cursor/mcp.json")).unwrap(),
        serde_json::from_str::<Value>(cursor).unwrap()
    );
    assert!(!read(".gemini/settings.json").contains("kelve"));
    assert!(!read(".config/amp/settings.json").contains("kelve"));
}
