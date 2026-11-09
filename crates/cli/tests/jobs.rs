//! `/kelve-jobs` goes in and comes out with kelve's hook, in each agent that
//! has commands, and the job commands choose and set aside: the `kelve`
//! command as built, on a folder, a port and agents' homes of its own.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::PathBuf;
use std::process::{Command, Output};

struct Place {
    dir: PathBuf,
    port: u16,
}

impl Place {
    fn new(name: &str) -> Place {
        let dir = std::env::temp_dir().join(format!("kelve-cli-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        Place { dir, port }
    }

    /// Runs `kelve`, its output going to files, not pipes: on Windows the
    /// kelve it starts in the background would inherit the pipes and hold
    /// them open, and waiting for them to close would never end.
    fn kelve(&self, args: &[&str]) -> Output {
        let out = self.dir.join("out.txt");
        let err = self.dir.join("err.txt");
        let status = Command::new(env!("CARGO_BIN_EXE_kelve"))
            .args(args)
            .env("KELVE_DATA", self.dir.join("data"))
            .env("KELVE_SECRET_FILE", self.dir.join("secret"))
            // Never the person's own Claude Code, agents' settings or skills:
            // kelve brings its hook up to date as it starts.
            .env("KELVE_CLAUDE_DIR", self.dir.join("claude"))
            .env("KELVE_AGENTS_HOME", self.dir.join("home"))
            .env("KELVE_SKILLS", self.dir.join("skills"))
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
}

/// Stops the kelve a test started, however the test ends.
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
fn kelve_jobs_goes_in_and_out_with_the_hook_in_each_agent_with_commands() {
    let place = Place::new("commands");
    let home = place.dir.join("home");
    let claude = place.dir.join("claude");
    let commands = [
        ("claude", claude.join("commands/kelve-jobs.md")),
        ("codex", home.join(".codex/prompts/kelve-jobs.md")),
        ("gemini", home.join(".gemini/commands/kelve-jobs.toml")),
        ("qwen", home.join(".qwen/commands/kelve-jobs.md")),
        ("droid", home.join(".factory/commands/kelve-jobs.md")),
        ("augment", home.join(".augment/commands/kelve-jobs.md")),
        ("qoder", home.join(".qoder/commands/kelve-jobs.md")),
        (
            "antigravity",
            home.join(".gemini/config/workflows/kelve-jobs.md"),
        ),
    ];
    for (agent, command) in &commands {
        let on = place.kelve(&["hook", "install", agent]);
        assert!(on.status.success(), "{}", said(&on));
        let says = std::fs::read_to_string(command).unwrap();
        assert!(says.contains("kelve's jobs session"), "{agent}: {says}");
        assert!(says.contains("kelve wait --agent"), "{agent}: {says}");
        let off = place.kelve(&["hook", "remove", agent]);
        assert!(off.status.success(), "{}", said(&off));
        assert!(
            !command.exists(),
            "{agent}'s command comes out with its hook"
        );
    }
    // An agent without commands gets the hook alone.
    let on = place.kelve(&["hook", "install", "cursor"]);
    assert!(on.status.success(), "{}", said(&on));
    assert!(!home.join(".cursor/commands").exists());
    // Nothing went anywhere but the test's own homes.
    assert!(home.join(".cursor/hooks.json").exists());
}

#[test]
fn a_job_is_chosen_by_kind_and_one_not_open_cant_be_set_aside() {
    let place = Place::new("choose");
    let wrong = place.kelve(&["job", "--kind", "lunch"]);
    assert!(!wrong.status.success(), "{}", said(&wrong));
    assert!(
        said(&wrong).contains("kelve has no job of the kind lunch. Its kinds are debrief, learn"),
        "{}",
        said(&wrong)
    );
    let none = place.kelve(&["job", "--kind", "learn"]);
    assert!(none.status.success(), "{}", said(&none));
    assert!(
        said(&none).contains("There's no more of kelve's work."),
        "{}",
        said(&none)
    );
    let aside = place.kelve(&["job", "aside", "999", "It needs a build I can't run."]);
    assert!(!aside.status.success(), "{}", said(&aside));
    assert!(
        said(&aside).contains("That job isn't open any more."),
        "{}",
        said(&aside)
    );
}
