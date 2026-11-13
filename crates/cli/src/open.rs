//! `kelve` (or `kelve open`) asks kelve to open itself, starting it in the
//! background first when it isn't running, and kelve opens the browser on
//! it, signed in, with a one-time link; `kelve log` opens its newest
//! session. Started so, kelve stops by itself once no tab has been open on
//! it for 15 minutes. `kelve serve` runs kelve in this terminal instead,
//! until it's stopped; `kelve stop` stops it, wherever it runs. The person
//! at this computer signs in, in their browser. The secret lets the command
//! line ask for a link, never have one, and the link is never shown in a
//! terminal.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::Context;

use crate::client::Kelve;
use crate::style;

/// How long kelve has to start before `kelve` gives up on it.
const STARTING: Duration = Duration::from_secs(30);

/// How long kelve, started in the background, keeps running with no tab
/// open on it.
const IDLE: Duration = Duration::from_secs(15 * 60);

/// Where `kelve` opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opens {
    /// Home, or arriving the first time.
    Home,
    /// The log's newest session.
    Log,
}

/// Opens a link in the browser. Whether it could. `KELVE_BROWSER` names a
/// command to open it with instead, for the tests and the sandbox.
pub fn open_browser(url: &str) -> bool {
    let opened = if let Some(browser) = std::env::var_os("KELVE_BROWSER") {
        std::process::Command::new(browser).arg(url).status()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).status()
    } else if cfg!(windows) {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .status()
    } else {
        std::process::Command::new("xdg-open").arg(url).status()
    };
    opened.is_ok_and(|s| s.success())
}

/// Runs kelve, and opens each sign-in link it makes in the person's
/// browser: but, started in the background by `kelve open`, not its first,
/// since the `kelve open` that started it asks for its own. Every link goes
/// to the person at this computer, in their browser, never to whoever
/// asked.
pub async fn serve(background: bool) -> anyhow::Result<()> {
    style::start("serve");
    let mut config = kelve_server::Config::from_env()?;
    if background {
        config.idle = Some(IDLE);
    }
    let url = config.url.clone();
    let first = AtomicBool::new(true);
    kelve_server::serve(config, move |link: &str| {
        let is_first = first.swap(false, Ordering::SeqCst);
        let asked = !(background && is_first);
        let opened = asked && open_browser(link);
        anstream::eprintln!();
        if is_first {
            style::note(&format!("kelve is running at {url}."), "");
        } else {
            style::note("`kelve` asked for kelve.", "");
        }
        if opened {
            style::quiet("Opened it in your browser, signed in.");
        } else if asked {
            style::quiet("kelve couldn't open your browser. Open one, then run `kelve`.");
        }
        style::quiet("Stop kelve with Ctrl+C, or `kelve stop`.");
        anstream::eprintln!();
        opened
    })
    .await?;
    Ok(())
}

/// Starts kelve in the background when it isn't running, and waits until it
/// answers. Its log goes to `kelve.log` in its data folder.
pub(crate) async fn started() -> anyhow::Result<()> {
    let me = std::env::current_exe().context("kelve couldn't tell where it's installed.")?;
    let path = std::env::var_os("PATH").unwrap_or_default();
    let installed = installed(&me, std::env::split_paths(&path)).context(
        "kelve isn't installed where it was when your agent started it. Install it again, then restart your agent.",
    )?;
    started_from(&installed).await
}

/// Where kelve is installed: this command, or, when it's been taken out
/// since it started, as an agent's `kelve mcp` outlives a reinstall, the
/// `kelve` first on the PATH.
fn installed(
    me: &std::path::Path,
    path: impl Iterator<Item = std::path::PathBuf>,
) -> Option<std::path::PathBuf> {
    if me.is_file() {
        return Some(me.to_path_buf());
    }
    let name = format!("kelve{}", std::env::consts::EXE_SUFFIX);
    path.map(|dir| dir.join(&name)).find(|p| p.is_file())
}

/// Starts kelve from the binary at `me`, as `started` does: what `kelve
/// update` starts, once it's put a new one there.
pub(crate) async fn started_from(me: &std::path::Path) -> anyhow::Result<()> {
    let url = crate::config::url();
    if crate::client::running(&url).await {
        return Ok(());
    }
    let data = kelve_server::config::data_dir();
    std::fs::create_dir_all(&data)
        .with_context(|| format!("kelve couldn't make its folder, {}.", data.display()))?;
    let log_path = data.join("kelve.log");
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .with_context(|| format!("kelve couldn't write its log, {}.", log_path.display()))?;
    let mut command = std::process::Command::new(me);
    command
        .args(["serve", "--background"])
        .stdin(std::process::Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    // Its own process group, so closing this terminal or pressing Ctrl+C in
    // it leaves kelve running.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    command.spawn().context("kelve couldn't start.")?;
    let since = std::time::Instant::now();
    while since.elapsed() < STARTING {
        tokio::time::sleep(Duration::from_millis(200)).await;
        if crate::client::running(&url).await {
            return Ok(());
        }
    }
    anyhow::bail!(
        "kelve didn't start. What went wrong is at the end of its log, {}.",
        log_path.display()
    )
}

/// `kelve`: asks kelve for a new link that opens where `opens` says,
/// starting it first if it isn't running, and says so in one line. kelve
/// gives the link to the person itself, opening their browser; it never
/// comes back here.
pub async fn open(opens: Opens) -> anyhow::Result<()> {
    if opened(opens).await? {
        style::note("kelve is open in your browser.", "");
    } else {
        style::note(
            "kelve couldn't open your browser. Open one, then run `kelve` again.",
            "",
        );
    }
    Ok(())
}

/// Starts kelve if it isn't running, and has it open the person's browser
/// where `opens` says, signed in. Whether a browser opened: what `kelve
/// setup` does last, too.
pub(crate) async fn opened(opens: Opens) -> anyhow::Result<bool> {
    started().await?;
    let kelve = Kelve::new(Duration::from_secs(30))?;
    let to = match opens {
        Opens::Home => "home",
        Opens::Log => "log",
    };
    let answer = kelve
        .send(
            kelve
                .post("/api/signin-link")
                .json(&serde_json::json!({ "to": to })),
        )
        .await?;
    answer["opened"]
        .as_bool()
        .context("kelve didn't say whether it opened. Check it's running with `kelve status`.")
}

/// `kelve stop`: stops kelve, wherever it was started.
pub async fn stop() -> anyhow::Result<()> {
    style::head("stop");
    let url = crate::config::url();
    if !crate::client::running(&url).await {
        style::line("kelve isn't running.");
        return Ok(());
    }
    let kelve = Kelve::new(Duration::from_secs(10))?;
    kelve.send(kelve.post("/api/stop")).await?;
    // The jobs it's running finish first.
    let since = std::time::Instant::now();
    while since.elapsed() < Duration::from_secs(40) {
        if !crate::client::running(&url).await {
            style::line("kelve stopped.");
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    anyhow::bail!(
        "kelve said it would stop, but it's still running at {}.",
        crate::config::address()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kelve_taken_out_since_it_started_is_started_from_where_it_is_now() {
        let root = std::env::temp_dir().join(format!("kelve-installed-{}", std::process::id()));
        let (old, new) = (root.join("old"), root.join("new"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        let name = format!("kelve{}", std::env::consts::EXE_SUFFIX);
        let me = old.join(&name);
        std::fs::write(&me, "").unwrap();
        std::fs::write(new.join(&name), "").unwrap();
        let path = || vec![root.join("elsewhere"), new.clone()].into_iter();
        // Where it was, while it's there.
        assert_eq!(installed(&me, path()), Some(me.clone()));
        // Taken out: the one on the PATH.
        std::fs::remove_file(&me).unwrap();
        assert_eq!(installed(&me, path()), Some(new.join(&name)));
        // Nowhere: none.
        assert_eq!(installed(&me, std::iter::empty()), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
