//! `kelve open` asks kelve to open itself, starting it in the background
//! first when it isn't running, and kelve opens the browser on it, signed
//! in, with a one-time link. `kelve serve` runs kelve
//! in this terminal instead; `kelve stop` stops it, wherever it runs.
//! There's no account: the person at this computer signs in. The secret
//! lets the command line ask for a link, never have one.

use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::Context;

use crate::client::Kelve;
use crate::style;

/// How long kelve has to start before `kelve open` gives up on it.
const STARTING: Duration = Duration::from_secs(30);

/// Opens a link in the browser. Whether it could. `KELVE_NO_BROWSER`
/// stops it, for a machine with no browser to open, and for tests.
pub fn open_browser(url: &str) -> bool {
    if std::env::var_os("KELVE_NO_BROWSER").is_some() {
        return false;
    }
    let opened = if cfg!(target_os = "macos") {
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

/// Runs kelve. From a terminal, it opens itself in the browser. Started in
/// the background by `kelve open`, it opens each link it's asked for, but
/// not its first: the `kelve open` that started it asks for its own. Every
/// link goes to the person at this computer, never to whoever asked.
pub async fn serve(background: bool) -> anyhow::Result<()> {
    style::head("serve");
    let config = kelve_server::Config::from_env()?;
    let url = config.url.clone();
    let terminal = std::io::stdin().is_terminal();
    let first = AtomicBool::new(true);
    kelve_server::serve(config, move |link: &str| {
        let is_first = first.swap(false, Ordering::SeqCst);
        let opened = (terminal || (background && !is_first)) && open_browser(link);
        anstream::eprintln!();
        if is_first {
            style::note(&format!("kelve is running at {url}."), "");
        } else {
            style::note("`kelve open` asked for a new link.", "");
        }
        if opened {
            style::quiet(
                "Opened it in your browser. If it didn't open, this link works once, within a minute:",
            );
        } else {
            style::quiet("This link opens it, once, within a minute:");
        }
        style::link(link);
        style::quiet("For a new link, run `kelve open`. Stop kelve with Ctrl+C, or `kelve stop`.");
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

/// `kelve open`: asks kelve for a new link, starting it first if it isn't
/// running. kelve gives it to the person itself, opening their browser; it
/// never comes back here.
pub async fn open() -> anyhow::Result<()> {
    started().await?;
    let kelve = Kelve::new(Duration::from_secs(10))?;
    let answer = kelve.send(kelve.post("/api/signin-link")).await?;
    let opened = answer["opened"]
        .as_bool()
        .context("kelve didn't say whether it opened. Check it's running with `kelve status`.")?;
    style::head("open");
    if opened {
        style::line("kelve opened in your browser, signed in.");
    } else {
        style::line(
            "kelve couldn't open a browser. Run `kelve serve` in a terminal instead: it shows a link there.",
        );
    }
    Ok(())
}

/// `kelve open <path>` and `kelve diff`, which opened a folder, a file or
/// a change before kelve showed only work handed over: refused, with what
/// to do instead.
pub fn only_handed_over() -> anyhow::Result<()> {
    anyhow::bail!(
        "kelve doesn't open folders, files or changes any more: it shows the work your agent hands over, for its debrief. Run `kelve open` for kelve itself."
    )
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

/// What handing work over came to, for the agent: "You've handed Retries
/// over in kelve."
pub(crate) fn opened_line(o: &serde_json::Value) -> String {
    format!(
        "You've handed {} over in kelve.",
        o["title"].as_str().unwrap_or("your work")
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

    #[test]
    fn the_agent_is_told_what_it_handed_over() {
        assert_eq!(
            opened_line(&serde_json::json!({ "title": "Retries" })),
            "You've handed Retries over in kelve."
        );
        assert_eq!(
            opened_line(&serde_json::json!({})),
            "You've handed your work over in kelve."
        );
    }
}
