//! kelve starting the person's agent for a check's runs, and for nothing
//! else: with their yes at setup (`kelve setup`, kept in `check-runs.json`
//! in kelve's data folder), each run inside the agent's own sandbox, as kelve
//! wrote its script (`core::skills::runs`, `check_runs`). kelve runs as the
//! person, outside any agent's sandbox, so a run has their sign-in and their
//! network, which an agent's own sandbox rightly keeps from anything it
//! starts; the run's own sandbox confines it.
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

/// The agent the person said kelve may start for check runs, kept in
/// kelve's data folder `data`: none when they haven't, or said no. A file,
/// not a setting in the store, so `kelve setup` and `kelve setup --remove`
/// can say so with kelve running or not, as they do for linking skills.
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
}

#[derive(Debug)]
struct Going {
    stop: watch::Sender<bool>,
    groups: Vec<u32>,
    /// The base its runs are cloned from, by name, once it has one: never
    /// swept while the check goes.
    base: Option<String>,
}

impl Default for Runner {
    fn default() -> Self {
        let cores = std::thread::available_parallelism().map_or(4, usize::from);
        Runner {
            checks: std::sync::Mutex::default(),
            at_once: Semaphore::new(sandbox::most_at_once(cores)),
        }
    }
}

impl Runner {
    fn checks(&self) -> std::sync::MutexGuard<'_, BTreeMap<i64, Going>> {
        self.checks.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Takes a check on, unless it's going already: whether it's this
    /// caller's to run.
    pub fn take(&self, check: i64) -> bool {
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
            },
        );
        true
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
    let path = run_path(app);
    let sh = shell(&path).ok_or(NO_SHELL)?;
    let mut command = tokio::process::Command::new(sh);
    command
        .arg(script)
        .current_dir(folder)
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
    if !matches!(ended, Ended::Ran(_)) {
        end_group(pid);
        let _ = child.kill().await;
    }
    app.runner.group(check, pid, false);
    Ok(ended)
}

/// The PATH a run's script gets: the person's, after the folders kelve is
/// told to look in first (`KELVE_RUN_PATH`: a stand-in agent, in the tests
/// and the sandbox).
fn run_path(app: &Shared) -> std::ffi::OsString {
    let theirs = std::env::var_os("PATH").unwrap_or_default();
    match &app.config.run_path {
        Some(first) => {
            let mut all: Vec<PathBuf> = std::env::split_paths(first).collect();
            all.extend(std::env::split_paths(&theirs));
            std::env::join_paths(all).unwrap_or(theirs)
        }
        None => theirs,
    }
}

/// Ends a script's process group: asked, then made to, a moment later. Its
/// agent and everything it started go with it.
fn end_group(pid: u32) {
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
