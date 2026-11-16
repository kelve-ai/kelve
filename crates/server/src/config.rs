//! How the install runs: read once, from the environment, at start. The rest
//! is set in the app, and lives in the local store; secrets from the
//! environment never do.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use crate::crypto::Key;

#[derive(Clone)]
pub struct Config {
    /// Where the person opens kelve, without a trailing slash:
    /// `http://kelve.localhost:4600`. Browsers and macOS send any name
    /// under `.localhost` to this computer, so kelve has a name of its own
    /// without anyone touching their hosts file.
    pub url: String,
    pub bind: SocketAddr,
    /// The local store: one SQLite file, in the data folder unless
    /// `KELVE_STORE` says otherwise.
    pub store: PathBuf,
    /// Seals the keys pasted in the app before they're stored.
    pub key: Key,
    /// Where kelve keeps files of its own.
    pub data: PathBuf,
    /// The secret kelve and its command line share (`kelve open`, `kelve
    /// mcp`), in a file only its owner can read.
    pub secret_file: PathBuf,
    /// Where kelve reaches the services it calls: each model provider's
    /// own address, unless a test's stand-in is set.
    pub endpoints: Endpoints,
    /// Claude Code's folder, whose settings hold the hook that gives it the
    /// person's rules (`KELVE_CLAUDE_DIR`, else Claude Code's own
    /// `CLAUDE_CONFIG_DIR`, else `~/.claude`).
    pub claude_dir: PathBuf,
    /// The home folder other agents' settings are in, for their hooks
    /// (`KELVE_AGENTS_HOME`, else `HOME`).
    pub agents_home: PathBuf,
    /// Where kelve asks for its newest release, once a day: GitHub's
    /// newest release of its repository, or `KELVE_UPDATES`'s address.
    /// None with `KELVE_UPDATES=off`, and for a development build that
    /// isn't given an address (`updates::source`).
    pub updates: Option<String>,
    /// How long kelve keeps running with no tab open before it stops by
    /// itself: set for the kelve `kelve` starts in the background; none
    /// for `kelve serve`, which runs until it's stopped.
    pub idle: Option<std::time::Duration>,
    /// The kelve command a run of Try it calls for its hook and MCP server:
    /// this one (`KELVE_BIN` for another).
    pub kelve: PathBuf,
    /// The `PATH` a run of the person's agent gets (`KELVE_AGENT_PATH`);
    /// else their login shell's, read as it starts.
    pub agent_path: Option<String>,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("url", &self.url)
            .field("bind", &self.bind)
            .finish_non_exhaustive()
    }
}

/// Where kelve reaches each service.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Endpoints {
    /// kelve's own model, for both providers (`KELVE_MODEL_URL`): a
    /// stand-in, for tests and development. None calls each provider's
    /// own address.
    pub model: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{name} isn't valid: {why}")]
    Invalid { name: &'static str, why: String },
    #[error("couldn't read or write {path}: {source}")]
    File {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(
        "{0} can be read by other people on this computer. Make it yours alone with `chmod 600 {0}`, then start kelve again."
    )]
    Exposed(String),
}

fn var(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn http_url(name: &'static str, value: String) -> Result<String, ConfigError> {
    match url::Url::parse(&value) {
        Ok(u) if matches!(u.scheme(), "http" | "https") && u.host_str().is_some() => {
            Ok(value.trim_end_matches('/').to_string())
        }
        _ => Err(ConfigError::Invalid {
            name,
            why: "use an http or https address".into(),
        }),
    }
}

impl Config {
    /// Reads the environment. See `docs/developing.md` for every setting.
    pub fn from_env() -> Result<Config, ConfigError> {
        let bind: SocketAddr = var("KELVE_BIND")
            .unwrap_or_else(|| "127.0.0.1:4600".into())
            .parse()
            .map_err(|e: std::net::AddrParseError| ConfigError::Invalid {
                name: "KELVE_BIND",
                why: e.to_string(),
            })?;
        let url = http_url(
            "KELVE_URL",
            var("KELVE_URL").unwrap_or_else(|| format!("http://kelve.localhost:{}", bind.port())),
        )?;
        let data = data_dir();
        let key = match var("KELVE_SECRET_KEY") {
            Some(hex) => Key::from_hex(&hex).ok_or(ConfigError::Invalid {
                name: "KELVE_SECRET_KEY",
                why: "use 64 hex characters".into(),
            })?,
            None => key_file(&data)?,
        };
        let secret_file = var("KELVE_SECRET_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(secret_path);
        let mut endpoints = Endpoints::default();
        if let Some(value) = var("KELVE_MODEL_URL") {
            endpoints.model = Some(http_url("KELVE_MODEL_URL", value)?);
        }
        let claude_dir = var("KELVE_CLAUDE_DIR")
            .or_else(|| var("CLAUDE_CONFIG_DIR"))
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::home_dir().unwrap_or_default().join(".claude"));
        // The home folder as the system has it: `HOME`, or on Windows the
        // user's profile.
        let agents_home = var("KELVE_AGENTS_HOME")
            .map(PathBuf::from)
            .or_else(std::env::home_dir)
            .unwrap_or_default();
        let updates = crate::updates::source(var("KELVE_UPDATES").as_deref()).map_err(|why| {
            ConfigError::Invalid {
                name: "KELVE_UPDATES",
                why,
            }
        })?;
        let kelve = var("KELVE_BIN")
            .map(PathBuf::from)
            .or_else(|| std::env::current_exe().ok())
            .unwrap_or_else(|| PathBuf::from("kelve"));
        Ok(Config {
            kelve,
            agent_path: var("KELVE_AGENT_PATH"),
            updates,
            claude_dir,
            agents_home,
            url,
            bind,
            store: store_path(&data),
            key,
            data,
            secret_file,
            endpoints,
            idle: None,
        })
    }

    /// The host people see in links: `kelve.localhost:4600`.
    pub fn host(&self) -> String {
        url::Url::parse(&self.url)
            .ok()
            .and_then(|u| {
                let host = u.host_str()?.to_string();
                Some(match u.port() {
                    Some(port) => format!("{host}:{port}"),
                    None => host,
                })
            })
            .unwrap_or_default()
    }

    /// Whether cookies need the Secure flag: everywhere but plain http.
    pub fn secure(&self) -> bool {
        self.url.starts_with("https://")
    }
}

/// Where kelve keeps its files: `KELVE_DATA`, or beside the secret
/// (`~/.config/kelve`), so it's the same folder wherever kelve is started.
pub fn data_dir() -> PathBuf {
    let data = var("KELVE_DATA").map(PathBuf::from).unwrap_or_else(|| {
        secret_path()
            .parent()
            .map_or_else(|| PathBuf::from("data"), Path::to_path_buf)
    });
    std::path::absolute(&data).unwrap_or(data)
}

/// Where the store is: `KELVE_STORE`, or [`STORE`] in the data folder.
pub fn store_path(data: &Path) -> PathBuf {
    var("KELVE_STORE")
        .map(PathBuf::from)
        .unwrap_or_else(|| data.join(STORE))
}

/// Where the secret kelve shares with its command line lives:
/// `~/.config/kelve/secret` (or under `$XDG_CONFIG_HOME`, or `%APPDATA%`).
/// `KELVE_SECRET_FILE` overrides it, for both.
pub fn secret_path() -> PathBuf {
    if let Some(path) = var("KELVE_SECRET_FILE") {
        return PathBuf::from(path);
    }
    let base = var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| var("APPDATA").filter(|_| cfg!(windows)).map(PathBuf::from))
        .or_else(|| std::env::home_dir().map(|h| h.join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("kelve").join("secret")
}

/// The shared secret: read, or made the first time, in a file only its
/// owner can read. kelve won't use a secret others can read.
pub fn ensure_secret(path: &Path) -> Result<String, ConfigError> {
    let fail = |source| ConfigError::File {
        path: path.to_path_buf(),
        source,
    };
    if let Ok(text) = std::fs::read_to_string(path) {
        check_private(path)?;
        let secret = text.trim().to_string();
        if secret.len() >= 32 {
            return Ok(secret);
        }
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(fail)?;
        private_dir(dir).map_err(fail)?;
    }
    let secret = crate::crypto::token();
    write_private(path, &secret, true).map_err(fail)?;
    tracing::info!(path = %path.display(), "made the secret kelve shares with its command line");
    Ok(secret)
}

/// Reads the shared secret, if there is one. For the command line.
pub fn read_secret(path: &Path) -> Result<Option<String>, ConfigError> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            check_private(path)?;
            Ok(Some(text.trim().to_string()).filter(|s| !s.is_empty()))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(ConfigError::File {
            path: path.to_path_buf(),
            source,
        }),
    }
}

#[cfg(unix)]
fn check_private(path: &Path) -> Result<(), ConfigError> {
    use std::os::unix::fs::PermissionsExt;
    let meta = std::fs::metadata(path).map_err(|source| ConfigError::File {
        path: path.to_path_buf(),
        source,
    })?;
    if meta.permissions().mode() & 0o077 != 0 {
        return Err(ConfigError::Exposed(path.display().to_string()));
    }
    Ok(())
}

// Windows keeps a user's profile folders private by default; kelve doesn't
// set an access list of its own yet (docs/developing.md says so).
#[cfg(not(unix))]
fn check_private(_path: &Path) -> Result<(), ConfigError> {
    Ok(())
}

#[cfg(unix)]
fn private_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn private_dir(_dir: &Path) -> std::io::Result<()> {
    Ok(())
}

/// The install's sealing key, kept in a file under the data directory when
/// it isn't given: made on first start, readable only by kelve.
fn key_file(dir: &Path) -> Result<Key, ConfigError> {
    let path = dir.join("secret.key");
    let fail = |source| ConfigError::File {
        path: path.clone(),
        source,
    };
    if let Ok(hex) = std::fs::read_to_string(&path) {
        return Key::from_hex(hex.trim()).ok_or(ConfigError::Invalid {
            name: "the key file",
            why: "it should hold 64 hex characters".into(),
        });
    }
    std::fs::create_dir_all(dir).map_err(fail)?;
    let key = Key::generate();
    write_private(&path, &key.to_hex(), false).map_err(fail)?;
    tracing::info!(path = %path.display(), "made a new sealing key; keep it with your backups");
    Ok(key)
}

#[cfg(unix)]
fn write_private(path: &Path, text: &str, replace: bool) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).mode(0o600);
    if replace {
        options.create(true).truncate(true);
    } else {
        options.create_new(true);
    }
    let mut file = options.open(path)?;
    file.write_all(text.as_bytes())?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn write_private(path: &Path, text: &str, _replace: bool) -> std::io::Result<()> {
    std::fs::write(path, text)
}

/// A config for tests: a fresh data folder, store and secret, and the
/// stand-ins' addresses where the test gives them.
pub fn test_config() -> Config {
    let data = std::env::temp_dir().join(format!("kelve-test-{}", uuid::Uuid::now_v7().simple()));
    Config {
        url: "http://localhost:4600".into(),
        bind: SocketAddr::from(([127, 0, 0, 1], 4600)),
        store: data.join("kelve.db"),
        key: Key::generate(),
        secret_file: data.join("secret"),
        data: data.clone(),
        endpoints: Endpoints {
            // Never a real provider: an address nothing answers at, until
            // a test gives its stand-in.
            model: Some("http://127.0.0.1:9".into()),
        },
        // Never the person's own Claude Code settings.
        claude_dir: data.join("claude"),
        agents_home: data.join("home"),
        // Never GitHub.
        updates: None,
        idle: None,
        kelve: PathBuf::from("kelve"),
        // Never the person's own agents: a test gives its stand-ins'.
        agent_path: Some(data.join("bin").display().to_string()),
    }
}

/// The store's file in the data folder. A store an older kelve left there
/// is moved aside as kelve starts (`store::open_current`).
pub const STORE: &str = "kelve.db";

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    #[test]
    fn the_secret_is_made_once_and_kept_private() {
        let dir =
            std::env::temp_dir().join(format!("kelve-secret-{}", uuid::Uuid::now_v7().simple()));
        let path = dir.join("kelve").join("secret");
        let first = ensure_secret(&path).expect("made");
        let again = ensure_secret(&path).expect("read");
        assert_eq!(first, again);
        assert!(first.len() >= 32);
        assert_eq!(
            read_secret(&path).expect("read").as_deref(),
            Some(first.as_str())
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))
                .expect("opened up");
            assert!(matches!(read_secret(&path), Err(ConfigError::Exposed(_))));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
