//! kelve's hook goes in with no `/kelve-jobs` beside it, an older kelve's
//! comes out with it, and the job command takes only the agent's account:
//! the `kelve` command as built, on a folder, a port and agents' homes of
//! its own.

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
fn no_command_goes_in_with_the_hook_and_an_older_kelves_comes_out() {
    let place = Place::new("commands");
    let home = place.dir.join("home");
    let claude = place.dir.join("claude");
    let command = claude.join("commands/kelve-jobs.md");
    let on = place.kelve(&["hook", "install", "claude"]);
    assert!(on.status.success(), "{}", said(&on));
    assert!(!command.exists(), "no /kelve-jobs");
    assert!(
        said(&on).contains("keeps a log of each session"),
        "{}",
        said(&on)
    );
    // An older kelve's, left from before, comes out with the hook.
    let old = "---\ndescription: Do kelve's jobs as they come, in this session, until you close it\n---\n\nDo kelve's jobs as they come: run `kelve wait` in the background, and each time it ends, do what it says. Keep this session for that, and say in a line what you did each time.\n";
    std::fs::create_dir_all(command.parent().unwrap()).unwrap();
    std::fs::write(&command, old).unwrap();
    let off = place.kelve(&["hook", "remove", "claude"]);
    assert!(off.status.success(), "{}", said(&off));
    assert!(!command.exists(), "the older command comes out");
    // An agent without commands gets the hook alone.
    let on = place.kelve(&["hook", "install", "cursor"]);
    assert!(on.status.success(), "{}", said(&on));
    assert!(home.join(".cursor/hooks.json").exists());
}

#[test]
fn the_job_command_takes_only_the_account_and_one_not_open_cant_be_set_aside() {
    let place = Place::new("choose");
    let wrong = place.kelve(&["job", "--kind", "learn"]);
    assert!(!wrong.status.success(), "{}", said(&wrong));
    assert!(
        said(&wrong).contains("kelve has no job of the kind learn. Its one job for you is account"),
        "{}",
        said(&wrong)
    );
    let aside = place.kelve(&["job", "aside", "999", "It needs a build I can't run."]);
    assert!(!aside.status.success(), "{}", said(&aside));
    assert!(
        said(&aside).contains("That job isn't open any more."),
        "{}",
        said(&aside)
    );
}
