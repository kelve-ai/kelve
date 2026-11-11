//! kelve starting the person's agent for a check's runs and a comparison's
//! (`compare`), and for nothing else: with their yes at setup (`kelve setup`, kept in `check-runs.json`
//! in kelve's data folder), each run inside the agent's own sandbox, as kelve
//! wrote its script (`core::skills::runs`, `check_runs`). kelve runs as the
//! person, outside any agent's sandbox, so a run has their sign-in and their
//! network, which an agent's own sandbox rightly keeps from anything it
//! starts; the run's own sandbox confines it.
//!
//! Every script starts with the person's own environment, as their login
//! shell has it (`run_env`), never the one kelve was started with, which is
//! often an agent's session's. And before a check's first run kelve asks the
//! agent, where it has a command for it that spends nothing, whether its
//! command line is signed in (`ready`): a check whose agent isn't waits,
//! saying what to do, rather than start runs that can't sign in.
//!
//! Each script runs in a process group of its own, with a time limit, and a
//! few at once at most (`sandbox::most_at_once`). Stopping a check, turning
//! checks off or kelve stopping ends its runs, group and all. What a run
//! writes is never logged: only that it started and how it ended.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use kelve_core::hook::Agent;
use kelve_core::skills::runs::{self, Os, Recipe};
use kelve_core::skills::sandbox;
use tokio::sync::{Semaphore, watch};

use crate::state::Shared;

/// The file in kelve's data folder that keeps the person's yes: the agent
/// kelve may start for check runs, by kelve's name for it.
pub const CONSENT: &str = "check-runs.json";

/// The agent the person said kelve may start for check and comparison
/// runs, kept in kelve's data folder `data`: none when they haven't, or said
/// no. A file, not a setting in the store, so `kelve setup` and `kelve setup
/// --remove` can say so with kelve running or not, as they do for linking
/// skills.
pub fn allowed(data: &Path) -> Option<Agent> {
    let text = std::fs::read_to_string(data.join(CONSENT)).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    value["agent"].as_str().and_then(Agent::parse)
}

/// Keeps the person's yes to kelve starting `agent` for check runs, or,
/// with none, takes it away.
pub fn allow(data: &Path, agent: Option<Agent>) -> std::io::Result<()> {
    let path = data.join(CONSENT);
    match agent {
        Some(a) => {
            std::fs::create_dir_all(data)?;
            std::fs::write(
                &path,
                format!("{}\n", serde_json::json!({ "agent": a.name() })),
            )
        }
        None => match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    }
}

/// The agent kelve may start for check runs here, with how it's run: none
/// without the person's yes. Why not, when its sandbox doesn't run on this
/// system, or it can't be run headless.
pub fn agent(app: &Shared) -> Option<Result<Recipe, String>> {
    let agent = allowed(&app.config.data)?;
    Some(
        runs::recipe(agent)
            .ok_or_else(|| {
                format!(
                    "kelve can’t run {}’s checks: it has no way to run headless. Use one of {} for checks.",
                    agent.shown(),
                    runs::agents().join(", ")
                )
            })
            .and_then(|r| runs::runnable(&r, Os::this()).map(|()| r)),
    )
}

/// The shell kelve starts a run's script with: `/bin/sh`, or on Windows the
/// one Git for Windows brings, from the PATH or where it installs.
fn shell(path: &std::ffi::OsStr) -> Option<PathBuf> {
    if !cfg!(windows) {
        return Some(PathBuf::from("/bin/sh"));
    }
    std::env::split_paths(path)
        .map(|d| d.join("sh.exe"))
        .find(|p| p.is_file())
        .or_else(|| {
            ["ProgramFiles", "ProgramW6432", "LOCALAPPDATA"]
                .iter()
                .filter_map(std::env::var_os)
                .map(|d| PathBuf::from(d).join("Git").join("bin").join("sh.exe"))
                .find(|p| p.is_file())
        })
}

/// Said when there's no shell to start a run's script with.
pub const NO_SHELL: &str = "kelve starts a check’s runs with a POSIX shell, and found none. Install Git for Windows, which brings one, then check again.";

/// How a run's script ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// It ran to its end: whether it said it went well.
    Ran(bool),
    /// It ran past its time and was stopped.
    TimedOut,
    /// Its check was stopped, checks were turned off, or kelve stopped.
    Stopped,
}

/// The runs kelve has going, by check: each check's stop, and its scripts'
/// process groups.
#[derive(Debug)]
pub struct Runner {
    checks: std::sync::Mutex<BTreeMap<i64, Going>>,
    /// The places a run, a warm build or a judge waits for.
    at_once: Semaphore,
    /// Whether the agent's command line is ready for runs, as last found.
    known: std::sync::Mutex<Option<Known>>,
}

#[derive(Debug)]
struct Going {
    stop: watch::Sender<bool>,
    groups: Vec<u32>,
    /// The base its runs are cloned from, by name, once it has one: never
    /// swept while the check goes.
    base: Option<String>,
    /// The skill whose part it checks.
    skill: i64,
}

/// Whether an agent's command line is ready for a check's runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ready {
    Yes,
    /// It isn't signed in: it said so when asked, or a run of it did.
    SignedOut,
    /// Its command isn't anywhere a run would find it.
    Missing,
}

/// What kelve last found of an agent's command line, and when.
#[derive(Clone, Copy, Debug)]
struct Known {
    agent: Agent,
    ready: Ready,
    at: std::time::Instant,
    /// A run said it, not the agent when asked: asking again says nothing
    /// new, so it's tried again only when the person says, or much later.
    by_run: bool,
}

/// How long an agent found signed in is taken to be, before it's asked
/// again.
const READY_FOR: Duration = Duration::from_secs(10 * 60);
/// How long after an agent said it isn't signed in before it's asked again,
/// unless the person asks: asking spends nothing.
const ASK_AGAIN: Duration = Duration::from_secs(60);
/// And how long after a run said so, for an agent that can't be asked: only
/// another run can tell.
const TRY_AGAIN: Duration = Duration::from_secs(60 * 60);
/// How long an agent is given to say whether it's signed in.
const ASK_FOR: Duration = Duration::from_secs(20);

impl Default for Runner {
    fn default() -> Self {
        let cores = std::thread::available_parallelism().map_or(4, usize::from);
        Runner {
            checks: std::sync::Mutex::default(),
            at_once: Semaphore::new(sandbox::most_at_once(cores)),
            known: std::sync::Mutex::default(),
        }
    }
}

impl Runner {
    fn checks(&self) -> std::sync::MutexGuard<'_, BTreeMap<i64, Going>> {
        self.checks.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Takes a check of a skill's part on, unless it's going already:
    /// whether it's this caller's to run.
    pub fn take(&self, check: i64, skill: i64) -> bool {
        let mut checks = self.checks();
        if checks.contains_key(&check) {
            return false;
        }
        checks.insert(
            check,
            Going {
                stop: watch::channel(false).0,
                groups: Vec::new(),
                base: None,
                skill,
            },
        );
        true
    }

    /// Whether a skill's check was stopped and its runs are still ending:
    /// from the moment it's stopped till their processes are gone.
    pub fn stopping(&self, skill: i64) -> bool {
        self.checks()
            .values()
            .any(|g| g.skill == skill && *g.stop.borrow())
    }

    /// Whether any check was stopped and its runs are still ending.
    pub fn any_stopping(&self) -> bool {
        self.checks().values().any(|g| *g.stop.borrow())
    }

    fn known(&self) -> std::sync::MutexGuard<'_, Option<Known>> {
        self.known.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// What kelve last found of an agent's command line, without asking:
    /// none when it hasn't looked yet.
    pub fn found(&self, agent: Agent) -> Option<Ready> {
        self.known().filter(|k| k.agent == agent).map(|k| k.ready)
    }

    /// A run of an agent said it couldn't sign in.
    pub fn signed_out(&self, agent: Agent) {
        *self.known() = Some(Known {
            agent,
            ready: Ready::SignedOut,
            at: std::time::Instant::now(),
            by_run: true,
        });
    }

    /// The check is done with, stopped or not.
    pub fn done(&self, check: i64) {
        self.checks().remove(&check);
    }

    /// Whether kelve has a check going.
    pub fn going(&self, check: i64) -> bool {
        self.checks().contains_key(&check)
    }

    /// A check's runs are cloned from this base.
    pub fn uses(&self, check: i64, base: &str) {
        if let Some(g) = self.checks().get_mut(&check) {
            g.base = Some(base.to_string());
        }
    }

    /// The bases the checks going use, by name.
    pub fn bases(&self) -> Vec<String> {
        self.checks()
            .values()
            .filter_map(|g| g.base.clone())
            .collect()
    }

    /// Whether kelve has any check going.
    pub fn any(&self) -> bool {
        !self.checks().is_empty()
    }

    /// Whether a check was stopped while it ran.
    pub fn stopped(&self, check: i64) -> bool {
        self.checks().get(&check).is_none_or(|g| *g.stop.borrow())
    }

    /// Stops a check's runs: each script's process group is ended, and
    /// nothing more of it starts.
    pub fn stop(&self, check: i64) {
        let groups = match self.checks().get(&check) {
            Some(g) => {
                g.stop.send_replace(true);
                g.groups.clone()
            }
            None => return,
        };
        for g in groups {
            end_group(g);
        }
    }

    /// Stops every check's runs: kelve is stopping.
    pub fn stop_all(&self) {
        let ids: Vec<i64> = self.checks().keys().copied().collect();
        for id in ids {
            self.stop(id);
        }
    }

    fn watch(&self, check: i64) -> Option<watch::Receiver<bool>> {
        self.checks().get(&check).map(|g| g.stop.subscribe())
    }

    fn group(&self, check: i64, pid: u32, on: bool) {
        if let Some(g) = self.checks().get_mut(&check) {
            if on {
                g.groups.push(pid);
            } else {
                g.groups.retain(|p| *p != pid);
            }
        }
    }
}

/// Starts a script kelve wrote for a check, `script`, as the person, in
/// `folder`, in a process group of its own, once there's a place for it,
/// and waits for it to end, at most `most`. It ends early, group and all,
/// when its check is stopped or kelve stops.
pub async fn run(
    app: &Shared,
    check: i64,
    script: &Path,
    folder: &Path,
    most: Duration,
) -> Result<Ended, String> {
    let Some(mut stop) = app.runner.watch(check) else {
        return Ok(Ended::Stopped);
    };
    let _place = tokio::select! {
        p = app.runner.at_once.acquire() => p.map_err(|e| e.to_string())?,
        _ = stop.wait_for(|s| *s) => return Ok(Ended::Stopped),
        () = app.stopped() => return Ok(Ended::Stopped),
    };
    if *stop.borrow() {
        return Ok(Ended::Stopped);
    }
    // The person's own environment, never the one kelve was started with.
    let env = app.run_env.get(&app.config).await;
    let path = env.path(app.config.run_path.as_deref());
    let sh = shell(&path).ok_or(NO_SHELL)?;
    let mut command = tokio::process::Command::new(sh);
    command
        .arg(script)
        .current_dir(folder)
        .env_clear()
        .envs(env.vars().iter().map(|(n, v)| (n, v)))
        .env("PATH", &path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command
        .spawn()
        .map_err(|e| format!("couldn't start a check's script: {e}"))?;
    let pid = child.id().unwrap_or(0);
    app.runner.group(check, pid, true);
    let ended = tokio::select! {
        status = child.wait() => Ended::Ran(status.is_ok_and(|s| s.success())),
        () = tokio::time::sleep(most) => Ended::TimedOut,
        _ = stop.wait_for(|s| *s) => Ended::Stopped,
        () = app.stopped() => Ended::Stopped,
    };
    // Stopped, its script ends too, and may be seen to end first: it was
    // stopped all the same, and never ran to its end.
    let ended = match ended {
        Ended::Ran(_) if *stop.borrow() => Ended::Stopped,
        ended => ended,
    };
    if !matches!(ended, Ended::Ran(_)) {
        end_group(pid);
        let _ = child.kill().await;
        // Stopped only once its agent and everything it started are gone.
        group_gone(pid).await;
    }
    app.runner.group(check, pid, false);
    Ok(ended)
}

/// Waits till a script's process group is gone, once it's been ended: a
/// few seconds at most, as it's made to a moment after it's asked.
async fn group_gone(pid: u32) {
    if pid == 0 || !cfg!(unix) {
        return;
    }
    for _ in 0..50 {
        let asked = tokio::process::Command::new("kill")
            .args(["-0", "--", &format!("-{pid}")])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .await;
        // Gone only when the system says so: not when it couldn't be asked.
        if asked.is_ok_and(|s| !s.success()) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Whether `recipe`'s agent's command line is ready for a check's runs,
/// found before its first: its command is where a run would find it, and
/// it says it's signed in, where it has a command that says so and spends
/// nothing (`runs::Probe`); an agent with none is taken to be till a run of
/// it says otherwise. What's found is kept a while: asked again at once
/// when `now`, as when the person presses Check.
pub async fn ready(app: &Shared, recipe: &Recipe, now: bool) -> Ready {
    let known = app.runner.known().filter(|k| k.agent == recipe.agent);
    if let Some(k) = known {
        let again = if k.by_run || recipe.probe.is_none() {
            TRY_AGAIN
        } else {
            ASK_AGAIN
        };
        match k.ready {
            Ready::Yes if k.at.elapsed() < READY_FOR => return Ready::Yes,
            Ready::Yes => {}
            not if !now && k.at.elapsed() < again => return not,
            _ => {}
        }
    }
    let ready = ask(app, recipe).await;
    *app.runner.known() = Some(Known {
        agent: recipe.agent,
        ready,
        at: std::time::Instant::now(),
        by_run: false,
    });
    if known.map(|k| k.ready) != Some(ready) {
        tracing::info!(agent = recipe.agent.name(), ready = ?ready, "asked whether the agent's command line is ready for check runs");
    }
    ready
}

/// Asks an agent's command line whether it's there and signed in. What it
/// answers is never logged: it names the person's account.
async fn ask(app: &Shared, recipe: &Recipe) -> Ready {
    let first = app.config.run_path.as_deref();
    let mut env = app.run_env.get(&app.config).await;
    let mut bin = env.find(recipe.bin, first);
    if bin.is_none() {
        // The person may have installed it, or changed their profile, since
        // their shell was asked.
        env = app.run_env.again(&app.config).await;
        bin = env.find(recipe.bin, first);
    }
    let Some(bin) = bin else {
        return Ready::Missing;
    };
    let Some(probe) = recipe.probe else {
        return Ready::Yes;
    };
    let mut command = tokio::process::Command::new(&bin);
    command
        .args(probe.args())
        .current_dir(std::env::temp_dir())
        .env_clear()
        .envs(env.vars().iter().map(|(n, v)| (n, v)))
        .env("PATH", env.path(first))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let out = match tokio::time::timeout(ASK_FOR, command.output()).await {
        Ok(Ok(out)) => out,
        // It couldn't be asked: its first run says.
        _ => return Ready::Yes,
    };
    let said = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    match probe.read(out.status.code(), &said) {
        Some(false) => Ready::SignedOut,
        Some(true) | None => Ready::Yes,
    }
}

/// Ends a script's process group: asked, then made to, a moment later. Its
/// agent and everything it started go with it.
pub(crate) fn end_group(pid: u32) {
    if pid == 0 {
        return;
    }
    #[cfg(unix)]
    {
        let group = format!("-{pid}");
        let ask = std::process::Command::new("kill")
            .args(["-TERM", "--", &group])
            .stderr(std::process::Stdio::null())
            .status();
        if ask.is_ok() {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(3));
                let _ = std::process::Command::new("kill")
                    .args(["-KILL", "--", &group])
                    .stderr(std::process::Stdio::null())
                    .status();
            });
        }
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn the_persons_yes_is_kept_and_taken_away() {
        let data =
            std::env::temp_dir().join(format!("kelve-consent-{}", uuid::Uuid::now_v7().simple()));
        assert_eq!(allowed(&data), None, "no yes until they say it");
        allow(&data, Some(Agent::Codex)).unwrap();
        assert_eq!(allowed(&data), Some(Agent::Codex));
        allow(&data, None).unwrap();
        assert_eq!(allowed(&data), None);
        allow(&data, None).unwrap();
        std::fs::remove_dir_all(&data).ok();
    }
}
