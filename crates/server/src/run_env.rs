//! The environment kelve starts a check's runs, its warm build and its
//! blind judge with: the person's own, as their login shell has it, never
//! the one kelve happened to be started with (`core::skills::env`).
//!
//! kelve asks their login shell once, the way editors do, the first time
//! it needs to, and again when a run can't find the agent: started with
//! almost nothing, so what it answers with is their profile's, within ten
//! seconds, as an interactive shell when kelve has no terminal for it to
//! take. On Windows it reads the person's environment from the registry.
//! With no answer, a run starts with who they are and the usual places.
//! What marks an agent's session is taken out either way.
//!
//! Its values are never logged: they hold the keys the person signs in
//! with.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use kelve_core::skills::env::{self, Var};
use kelve_core::skills::runs::Os;

use crate::config::Config;

/// How long the person's login shell is given to answer.
pub const ASK_FOR: Duration = Duration::from_secs(10);

/// What a run starts with. Shown only as how many variables it has.
#[derive(Clone, PartialEq, Eq)]
pub struct RunEnv {
    vars: Vec<Var>,
    /// Whether the person's login shell, or on Windows the registry,
    /// answered: else it's who they are and the usual places alone.
    pub theirs: bool,
}

impl std::fmt::Debug for RunEnv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunEnv")
            .field("variables", &self.vars.len())
            .field("theirs", &self.theirs)
            .finish()
    }
}

impl RunEnv {
    /// Every variable, with its value: for a run's own process, nowhere
    /// else.
    pub fn vars(&self) -> &[Var] {
        &self.vars
    }

    /// The names it has, for a test to look at.
    pub fn names(&self) -> Vec<&str> {
        self.vars.iter().map(|(n, _)| n.as_str()).collect()
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.vars
            .iter()
            .find(|(n, _)| {
                if cfg!(windows) {
                    n.eq_ignore_ascii_case(name)
                } else {
                    n == name
                }
            })
            .map(|(_, v)| v.as_str())
    }

    /// The PATH a run gets: the person's, after the folders kelve is told
    /// to look in first (`KELVE_RUN_PATH`: a stand-in agent, in the tests
    /// and the sandbox).
    pub fn path(&self, first: Option<&OsStr>) -> OsString {
        let theirs = OsString::from(self.get("PATH").unwrap_or_default());
        match first {
            Some(first) => {
                let mut all: Vec<PathBuf> = std::env::split_paths(first).collect();
                all.extend(std::env::split_paths(&theirs));
                std::env::join_paths(all).unwrap_or(theirs)
            }
            None => theirs,
        }
    }

    /// Where a run would find a command, by name, on that PATH: none when
    /// it isn't there.
    pub fn find(&self, bin: &str, first: Option<&OsStr>) -> Option<PathBuf> {
        let endings: &[&str] = if cfg!(windows) {
            &[".exe", ".cmd", ".bat", ""]
        } else {
            &[""]
        };
        std::env::split_paths(&self.path(first))
            .flat_map(|dir| endings.iter().map(move |e| dir.join(format!("{bin}{e}"))))
            .find(|p| p.is_file())
    }
}

/// The environment for runs, kept from the first time it's needed.
#[derive(Debug, Default)]
pub struct Kept(tokio::sync::Mutex<Option<Arc<RunEnv>>>);

impl Kept {
    /// The environment for runs: asked for once in each kelve.
    pub async fn get(&self, config: &Config) -> Arc<RunEnv> {
        let mut kept = self.0.lock().await;
        if let Some(env) = kept.as_ref() {
            return env.clone();
        }
        let env = Arc::new(resolve(config, ASK_FOR).await);
        *kept = Some(env.clone());
        env
    }

    /// Asked for again: a run couldn't find the agent, and the person may
    /// have installed it, or changed their profile, since.
    pub async fn again(&self, config: &Config) -> Arc<RunEnv> {
        let mut kept = self.0.lock().await;
        let env = Arc::new(resolve(config, ASK_FOR).await);
        *kept = Some(env.clone());
        env
    }
}

/// Works out what a run starts with: asks the person's login shell, or on
/// Windows the registry, giving the shell at most `most` to answer.
pub async fn resolve(config: &Config, most: Duration) -> RunEnv {
    let os = Os::this();
    let tmp = own_tmp().await;
    let base = env::base(&config.started_with.0, os, tmp.as_deref());
    let asked = if os == Os::Windows {
        registry(&base).await
    } else {
        match &config.shell {
            Some(shell) => ask(shell, &base, most).await,
            None => None,
        }
    };
    let theirs = asked.is_some();
    let mut vars = env::unmarked(asked.unwrap_or(base));
    // The usual places after their own PATH, so a run finds the agent even
    // when their shell answered without the part of a profile that adds it.
    let home = vars
        .iter()
        .find(|(n, _)| {
            n == if os == Os::Windows {
                "USERPROFILE"
            } else {
                "HOME"
            }
        })
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    let path = vars
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case("PATH"))
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    vars.retain(|(n, _)| !n.eq_ignore_ascii_case("PATH"));
    vars.push(("PATH".into(), env::with_usual(&path, &home, os)));
    // How many, never what: its values are the person's keys.
    tracing::info!(
        theirs,
        variables = vars.len(),
        "read the environment check runs start with"
    );
    RunEnv { vars, theirs }
}

/// Whether kelve has a terminal of its own: an interactive shell would
/// take it, so there the login shell is asked without being one.
fn has_terminal() -> bool {
    cfg!(unix)
        && std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/tty")
            .is_ok()
}

/// Asks a login shell for its environment, started with `base` alone.
/// None when it doesn't answer in time, or answers with nothing to read.
async fn ask(shell: &Path, base: &[Var], most: Duration) -> Option<Vec<Var>> {
    let mark = format!("kelve-{}", uuid::Uuid::now_v7().simple());
    let mut command = tokio::process::Command::new(shell);
    command
        .args(env::shell_args(&shell.to_string_lossy(), !has_terminal()))
        .arg(env::ask(&mark))
        .env_clear()
        .envs(base.iter().map(|(n, v)| (n, v)))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    // In their home, as a login shell starts, when it's there.
    if let Some(home) = base.iter().find(|(n, _)| n == "HOME").map(|(_, v)| v)
        && Path::new(home).is_dir()
    {
        command.current_dir(home);
    }
    #[cfg(unix)]
    command.process_group(0);
    let child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!(error = %e, "couldn't start the login shell to read its environment");
            return None;
        }
    };
    let pid = child.id().unwrap_or(0);
    match tokio::time::timeout(most, child.wait_with_output()).await {
        Ok(Ok(out)) => {
            let read = env::read(&out.stdout, &mark);
            if read.is_none() {
                tracing::warn!("the login shell's environment couldn't be read");
            }
            read
        }
        Ok(Err(e)) => {
            tracing::warn!(error = %e, "the login shell's environment couldn't be read");
            None
        }
        Err(_) => {
            // Whatever its profile started goes with it.
            crate::check_runner::end_group(pid);
            tracing::warn!("the login shell took too long to say its environment");
            None
        }
    }
}

/// The person's own temporary folder, where the system has one for each
/// person that isn't in their shell's environment: macOS's.
async fn own_tmp() -> Option<String> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let out = tokio::process::Command::new("/usr/bin/getconf")
        .arg("DARWIN_USER_TEMP_DIR")
        .env_clear()
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .await
        .ok()?;
    let tmp = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && Path::new(&tmp).is_dir()).then_some(tmp)
}

/// On Windows, the person's environment as the registry keeps it: the
/// machine's variables and their own, over what the system sets for their
/// session. None when neither can be read.
async fn registry(base: &[Var]) -> Option<Vec<Var>> {
    const MACHINE: &str = "HKLM\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment";
    const USER: &str = "HKCU\\Environment";
    let machine = reg_query(MACHINE, base).await;
    let user = reg_query(USER, base).await;
    if machine.is_none() && user.is_none() {
        tracing::warn!("the registry's environment couldn't be read");
        return None;
    }
    Some(env::windows(
        base.to_vec(),
        &machine.unwrap_or_default(),
        &user.unwrap_or_default(),
    ))
}

/// What `reg query` prints for a key.
async fn reg_query(key: &str, base: &[Var]) -> Option<String> {
    let out = tokio::process::Command::new("reg")
        .args(["query", key])
        .env_clear()
        .envs(base.iter().map(|(n, v)| (n, v)))
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(ASK_FOR, out).await.ok()?.ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(all(test, unix))]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::config::{StartedWith, test_config};

    /// A stand-in for the person's login shell, as a script: what their
    /// profile would print and export, then the command it's given.
    fn shell(dir: &Path, profile: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join("login-shell");
        std::fs::write(
            &path,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" > '{}/args'\n{profile}\nwhile [ $# -gt 1 ]; do shift; done\nexec /bin/sh -c \"$1\"\n",
                dir.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// kelve as an agent's session starts it.
    fn started() -> StartedWith {
        let vars = [
            ("HOME", "/Users/sam"),
            ("USER", "sam"),
            ("SHELL", "/bin/zsh"),
            ("PATH", "/a/session/bin:/usr/bin:/bin"),
            ("ANTHROPIC_BASE_URL", "http://127.0.0.1:1/a-session"),
            ("ANTHROPIC_API_KEY", "a-session's-key"),
            ("CLAUDECODE", "1"),
            ("CLAUDE_CODE_ENTRYPOINT", "claude-desktop"),
            ("CLAUDE_AGENT_SDK_VERSION", "0.3.0"),
            ("CODEX_THREAD_ID", "t-1"),
            ("NODE_OPTIONS", "--a-session's"),
        ];
        StartedWith(
            vars.iter()
                .map(|(n, v)| ((*n).to_string(), (*v).to_string()))
                .collect(),
        )
    }

    #[tokio::test]
    async fn a_run_starts_with_the_login_shells_environment_never_the_one_kelve_was_started_with() {
        let mut config = test_config();
        let dir = config.data.join("shell");
        // Their profile: a greeting, their PATH, the key they sign in with,
        // their own address for the model, and, as a profile never would, a
        // variable that marks a session.
        config.shell = Some(shell(
            &dir,
            "echo 'Welcome back'\nexport PATH=\"/Users/sam/bin:$PATH\" OPENAI_API_KEY=sk-theirs ANTHROPIC_BASE_URL=https://their.example GEMINI_CLI=1 NOTE='two\nlines'",
        ));
        config.started_with = started();
        let env = resolve(&config, ASK_FOR).await;
        assert!(env.theirs);
        // Asked as a login shell, for its environment.
        let args = std::fs::read_to_string(dir.join("args")).unwrap();
        assert!(args.starts_with("-l "), "{args}");
        assert!(args.contains("command env -0"), "{args}");
        // Their profile's, values and all.
        assert_eq!(env.get("OPENAI_API_KEY"), Some("sk-theirs"));
        assert_eq!(env.get("ANTHROPIC_BASE_URL"), Some("https://their.example"));
        assert_eq!(env.get("NOTE"), Some("two\nlines"));
        assert_eq!(env.get("HOME"), Some("/Users/sam"));
        let path = env.get("PATH").unwrap();
        assert!(
            path.starts_with("/Users/sam/bin:/Users/sam/.local/bin:"),
            "{path}"
        );
        // Nothing of the session kelve was started in, and nothing that
        // marks one, whoever set it.
        assert!(!path.contains("/a/session/bin"), "{path}");
        for gone in [
            "CLAUDECODE",
            "CLAUDE_CODE_ENTRYPOINT",
            "CLAUDE_AGENT_SDK_VERSION",
            "CODEX_THREAD_ID",
            "NODE_OPTIONS",
            "ANTHROPIC_API_KEY",
            "GEMINI_CLI",
        ] {
            assert_eq!(env.get(gone), None, "{gone}");
        }
        // Said without its values.
        let shown = format!("{env:?}");
        assert!(
            !shown.contains("sk-theirs") && shown.contains("theirs: true"),
            "{shown}"
        );
        // The folders kelve is told to look in come first on a run's PATH.
        let first = OsString::from("/stand-in/bin");
        let path = env.path(Some(&first));
        assert!(
            path.to_string_lossy()
                .starts_with("/stand-in/bin:/Users/sam/bin:")
        );
        std::fs::remove_dir_all(&config.data).ok();
    }

    #[tokio::test]
    async fn a_shell_that_doesnt_answer_leaves_who_the_person_is_and_the_usual_places() {
        let mut config = test_config();
        config.started_with = started();
        let names = |env: &RunEnv| {
            let mut names: Vec<String> = env.names().iter().map(|n| (*n).to_string()).collect();
            names.retain(|n| n != "TMPDIR");
            names
        };
        let minimal = ["HOME", "USER", "SHELL", "LANG", "PATH"];
        // No shell to ask.
        let none = resolve(&config, ASK_FOR).await;
        assert!(!none.theirs);
        assert_eq!(names(&none), minimal);
        assert!(
            none.get("PATH")
                .unwrap()
                .starts_with("/Users/sam/.local/bin:/Users/sam/.cargo/bin:/Users/sam/.bun/bin:"),
        );
        assert!(
            none.get("PATH")
                .unwrap()
                .ends_with("/usr/bin:/bin:/usr/sbin:/sbin")
        );
        if cfg!(target_os = "macos") {
            assert!(
                none.get("TMPDIR")
                    .is_some_and(|t| t.starts_with("/var/folders/"))
            );
        }
        // One that takes too long is stopped, whatever it started with it.
        let dir = config.data.join("shell");
        config.shell = Some(shell(&dir, "sleep 30"));
        let began = std::time::Instant::now();
        let slow = resolve(&config, Duration::from_millis(300)).await;
        assert!(began.elapsed() < Duration::from_secs(5));
        assert!(!slow.theirs);
        assert_eq!(names(&slow), minimal);
        // One that answers with nothing kelve can read, or fails.
        for profile in ["exec true", "exit 3", "unset HOME"] {
            config.shell = Some(shell(&dir, profile));
            let env = resolve(&config, ASK_FOR).await;
            assert!(!env.theirs, "{profile}");
            assert_eq!(names(&env), minimal, "{profile}");
        }
        // And one that isn't there.
        config.shell = Some(dir.join("no-such-shell"));
        assert!(!resolve(&config, ASK_FOR).await.theirs);
        std::fs::remove_dir_all(&config.data).ok();
    }

    #[tokio::test]
    async fn the_environment_is_asked_for_once_and_again_only_when_told() {
        let mut config = test_config();
        let dir = config.data.join("shell");
        config.shell = Some(shell(
            &dir,
            &format!("echo asked >> '{}/asked'\nexport FIRST=1", dir.display()),
        ));
        config.started_with = started();
        let kept = Kept::default();
        let one = kept.get(&config).await;
        let two = kept.get(&config).await;
        assert!(Arc::ptr_eq(&one, &two));
        let asked = || {
            std::fs::read_to_string(dir.join("asked"))
                .unwrap()
                .lines()
                .count()
        };
        assert_eq!(asked(), 1);
        // The person installed their agent since: asked again, on the PATH
        // their profile has now.
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(dir.join("bin/claude"), "").unwrap();
        assert_eq!(one.find("claude", None), None);
        config.shell = Some(shell(
            &dir,
            &format!(
                "echo asked >> '{0}/asked'\nexport PATH=\"{0}/bin:$PATH\"",
                dir.display()
            ),
        ));
        let again = kept.again(&config).await;
        assert_eq!(asked(), 2);
        assert_eq!(again.find("claude", None), Some(dir.join("bin/claude")));
        assert!(Arc::ptr_eq(&again, &kept.get(&config).await));
        std::fs::remove_dir_all(&config.data).ok();
    }
}
