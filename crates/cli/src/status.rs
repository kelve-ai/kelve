//! `kelve status`: whether kelve is running, whether the secret it shares
//! with this command line is there and private, and, once, where an older
//! kelve's data was moved aside to.

use kelve_server::config::{data_dir, read_secret, secret_path, store_path};

use std::path::Path;
use std::time::Duration;

use crate::{client, config, style};

pub async fn status() -> anyhow::Result<()> {
    style::head("status");
    let address = config::address();
    if client::running(&config::url()).await {
        // Its version, and the newest out when that's newer, as it says.
        let view = match client::Kelve::new(Duration::from_secs(5)) {
            Ok(kelve) => kelve.send(kelve.get("/api/agent/update")).await.ok(),
            Err(_) => None,
        };
        match view.as_ref().and_then(|v| v["version"].as_str()) {
            Some(version) => style::line(&format!("kelve {version} is running at {address}.")),
            None => style::line(&format!("kelve is running at {address}.")),
        }
        if let Some(newer) = view.as_ref().and_then(|v| v["newer"]["version"].as_str()) {
            style::line(&format!(
                "kelve {newer} is out. Run `kelve update` to update, or ask your agent to."
            ));
        }
    } else {
        style::line(&format!(
            "kelve isn't running at {address}. `kelve open` starts it."
        ));
    }
    let path = secret_path();
    match read_secret(&path) {
        Ok(Some(_)) => style::quiet(&format!(
            "The secret kelve shares with this command line is in {}, and only you can read it.",
            path.display()
        )),
        Ok(None) => style::line(&format!("There's no secret yet. {}", config::NO_SECRET)),
        Err(e) => style::line(&e.to_string()),
    }
    if let Some(said) = moved_aside(&store_path(&data_dir())) {
        style::line(&said);
    }
    Ok(())
}

/// Where an older kelve's data was moved aside to, said once: beside the
/// store, a file of the same name ending `.told` keeps that it was said.
fn moved_aside(store: &Path) -> Option<String> {
    let aside = store.with_file_name(kelve_store::OLDER);
    let mut told = aside.clone().into_os_string();
    told.push(".told");
    let told = std::path::PathBuf::from(told);
    if !aside.exists() || told.exists() {
        return None;
    }
    let _ = std::fs::write(&told, b"");
    Some(format!(
        "kelve 0.2.0 started afresh. What an older kelve kept is in {}, as it was. Delete it, and the files beside it whose names start with its own, when you no longer need it.",
        kelve_server::hooks::shown(&aside)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_kelves_data_moved_aside_is_said_once() {
        let dir = std::env::temp_dir().join(format!("kelve-status-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = dir.join("kelve.db");
        assert_eq!(moved_aside(&store), None, "nothing moved");
        std::fs::write(dir.join("kelve.0.1.db"), b"").unwrap();
        let said = moved_aside(&store).unwrap();
        assert!(said.contains("kelve.0.1.db, as it was"), "{said}");
        assert_eq!(moved_aside(&store), None, "once");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
