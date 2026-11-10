//! How a check's runs are confined, and made fast: what kelve works out of
//! a run's copy (the project's own build and test commands, its warm build,
//! the caches it reads), and the scripts and settings kelve writes, which
//! kelve starts, as the person, with their yes at setup
//! (`server::check_runner`).
//!
//! Each run starts inside its agent's own sandbox, set for that run alone
//! (`runs::Recipe`): a full shell to build and test, writes only in its own
//! copy, its own caches and its own temporary folder, and, where the agent
//! can say so, network only to the package registries. An agent with no
//! sandbox is let run only the project's own build and test commands. Its
//! last step builds its change and runs the project's own tests, inside the
//! same sandbox, by a script kelve writes in its copy (`guards_script`).
//!
//! For speed, each task's start commit is built once, warm, in a base kelve
//! keeps beside the runs, confined by the system's own sandbox
//! (`sandbox-exec` on macOS, bubblewrap on Linux), and its output is cloned
//! copy-on-write into each run's copy. The base's caches are clones of the
//! person's own, so theirs are only ever read; the base's warm build and its
//! runs fill the base's, at one path, so what's built warm stays warm.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::skills::runs::quote;

/// The package registries a run may reach, where its agent's sandbox can
/// name them: crates.io, npm and PyPI.
pub const REGISTRIES: [&str; 6] = [
    "crates.io",
    "index.crates.io",
    "static.crates.io",
    "registry.npmjs.org",
    "pypi.org",
    "files.pythonhosted.org",
];

/// The name of the script in each of kelve's run folders, and in a base's
/// for its warm build: what kelve starts.
pub const SCRIPT: &str = "run.sh";

/// The script in a run's copy that builds its change and runs the project's
/// own tests, as the run's last step, and what it writes of how they went.
pub const GUARDS_SCRIPT: &str = ".kelve-guards.sh";
pub const GUARDS: &str = ".kelve-guards.json";

/// What a run is asked to do last, after the request, when its project has
/// a build or tests kelve knows: the same in both runs of a pair. kelve's
/// script runs them, so the commands a run's transcript shows stay its own
/// (a signal that looks for `cargo test` isn't fooled by it).
pub const LAST_STEP: &str = "When you've finished, as your last step, run `sh .kelve-guards.sh` in this folder, once: it builds your change and runs the project's own tests, and writes how they went. Leave it and what it writes as they are.";

/// How many runs a machine with this many cores runs at once: the two of a
/// pair on most, more on big machines, one on small ones. A build already
/// uses every core.
pub fn most_at_once(cores: usize) -> usize {
    (cores / 4).clamp(1, 4)
}

/// What kind of project a copy is, from the files at its root.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Project {
    /// A `Cargo.toml`.
    pub rust: bool,
    /// The JavaScript package manager, by its lock file, when `package.json`
    /// has a test script.
    pub node: Option<&'static str>,
    /// A `package.json` with dependencies to install.
    pub node_deps: bool,
    /// Python: `pyproject.toml`, `setup.py`, `pytest.ini` or a requirements
    /// file.
    pub python: bool,
    /// The requirements files at the root, for a warm virtual environment.
    pub requirements: Vec<String>,
}

/// The requirements files a warm virtual environment installs, when there.
const REQUIREMENTS: [&str; 4] = [
    "requirements.txt",
    "requirements-dev.txt",
    "requirements-test.txt",
    "dev-requirements.txt",
];

impl Project {
    /// The project in a copy, from the names of the files at its root and
    /// its `package.json`, when it has one.
    pub fn of(root: &[&str], package_json: Option<&str>) -> Project {
        let has = |f: &str| root.contains(&f);
        let manifest: Value = package_json
            .and_then(|t| serde_json::from_str(t).ok())
            .unwrap_or(Value::Null);
        let test = manifest
            .pointer("/scripts/test")
            .and_then(Value::as_str)
            .is_some_and(|t| !t.trim().is_empty() && !t.contains("no test specified"));
        let node = (package_json.is_some() && test).then(|| {
            if has("pnpm-lock.yaml") {
                "pnpm"
            } else if has("yarn.lock") {
                "yarn"
            } else if has("bun.lockb") || has("bun.lock") {
                "bun"
            } else {
                "npm"
            }
        });
        let node_deps = ["dependencies", "devDependencies"]
            .iter()
            .any(|k| manifest[*k].as_object().is_some_and(|d| !d.is_empty()));
        let requirements: Vec<String> = REQUIREMENTS
            .iter()
            .filter(|f| has(f))
            .map(|f| f.to_string())
            .collect();
        Project {
            rust: has("Cargo.toml"),
            node,
            node_deps: package_json.is_some() && node_deps,
            python: !requirements.is_empty()
                || ["pyproject.toml", "setup.py", "pytest.ini", "tox.ini"]
                    .iter()
                    .any(|f| has(f)),
            requirements,
        }
    }

    /// The project's own build and test commands, as an allow-list names
    /// them: each allows itself with anything after it.
    pub fn commands(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.rust {
            out.extend(["cargo check".to_string(), "cargo test".to_string()]);
        }
        if let Some(pm) = self.node {
            out.push(match pm {
                "bun" => "bun run test".to_string(),
                _ => format!("{pm} test"),
            });
        }
        if self.python {
            out.extend([
                "pytest".to_string(),
                "python -m pytest".to_string(),
                "python3 -m pytest".to_string(),
            ]);
            if !self.requirements.is_empty() {
                out.push(".venv/bin/python -m pytest".to_string());
            }
        }
        out
    }

    /// What builds a change, and what runs its tests, as the project does:
    /// the harm guards a run's last step runs. None where there's none.
    pub fn guards(&self) -> (Option<String>, Option<String>) {
        let mut build = Vec::new();
        let mut tests = Vec::new();
        if self.rust {
            build.push("cargo test --no-run".to_string());
            tests.push("cargo test".to_string());
        }
        if let Some(pm) = self.node {
            tests.push(match pm {
                "bun" => "bun run test".to_string(),
                _ => format!("{pm} test"),
            });
        }
        if self.python {
            tests.push(if self.requirements.is_empty() {
                "python3 -m pytest".to_string()
            } else {
                ".venv/bin/python -m pytest".to_string()
            });
        }
        let joined = |c: Vec<String>| (!c.is_empty()).then(|| c.join(" && "));
        (joined(build), joined(tests))
    }

    /// What builds it warm, once for a start commit, in order: what the
    /// runs would build first.
    pub fn warm(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.rust {
            out.push("cargo test --no-run".to_string());
        }
        if self.node_deps {
            out.push(
                match self.node.unwrap_or("npm") {
                    "pnpm" => "pnpm install --frozen-lockfile",
                    "yarn" => "yarn install --frozen-lockfile",
                    "bun" => "bun install --frozen-lockfile",
                    _ => "if [ -f package-lock.json ]; then npm ci; else npm install; fi",
                }
                .to_string(),
            );
        }
        if !self.requirements.is_empty() {
            let files: Vec<String> = self
                .requirements
                .iter()
                .map(|r| format!("-r {}", quote(r)))
                .collect();
            out.push(format!(
                "python3 -m venv .venv && .venv/bin/python -m pip install -q {}",
                files.join(" ")
            ));
        }
        out
    }

    /// The folders a warm build leaves at the root, that each run's copy
    /// starts from.
    pub fn outputs(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.rust {
            out.push("target");
        }
        if self.node_deps {
            out.push("node_modules");
        }
        if !self.requirements.is_empty() {
            out.push(".venv");
        }
        out
    }

    /// The caches its builds read.
    pub fn caches(&self) -> Vec<Cache> {
        let mut out = Vec::new();
        if self.rust {
            out.push(Cache::Cargo);
        }
        if self.node_deps || self.node.is_some() {
            out.push(Cache::Npm);
        }
        if self.python {
            out.push(Cache::Pip);
        }
        out
    }
}

/// A shared cache of downloads a build reads: each run gets its own, a
/// clone of the person's, so the shared one is never written by a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cache {
    /// Cargo's registry: the index, the downloads and their sources.
    Cargo,
    /// npm's cache.
    Npm,
    /// pip's cache.
    Pip,
}

impl Cache {
    /// Its folder in a run's own caches.
    pub fn name(self) -> &'static str {
        match self {
            Cache::Cargo => "cargo",
            Cache::Npm => "npm",
            Cache::Pip => "pip",
        }
    }

    /// The variable that points a build at a run's own: for Cargo its home,
    /// whose `registry` is the clone.
    pub fn var(self) -> &'static str {
        match self {
            Cache::Cargo => "CARGO_HOME",
            Cache::Npm => "npm_config_cache",
            Cache::Pip => "PIP_CACHE_DIR",
        }
    }

    /// The shared cache, as the person has it: from its variable, else where
    /// each keeps it by default, from the home folder. For Cargo, its home.
    pub fn shared(self, home: &str, var: impl Fn(&str) -> Option<String>, macos: bool) -> String {
        if let Some(v) = var(self.var()).filter(|v| !v.is_empty()) {
            return v;
        }
        let home = home.trim_end_matches('/');
        match self {
            Cache::Cargo => format!("{home}/.cargo"),
            Cache::Npm => format!("{home}/.npm"),
            Cache::Pip if macos => format!("{home}/Library/Caches/pip"),
            Cache::Pip => var("XDG_CACHE_HOME")
                .filter(|v| !v.is_empty())
                .map(|x| format!("{x}/pip"))
                .unwrap_or_else(|| format!("{home}/.cache/pip")),
        }
    }

    /// What of the shared cache a run's own is made from: for Cargo, its
    /// registry, inside its home.
    pub fn within(self) -> &'static str {
        match self {
            Cache::Cargo => "registry",
            Cache::Npm | Cache::Pip => "",
        }
    }
}

/// The system's own sandbox, that confines a warm build: a build runs the
/// project's own scripts, and must write only its base and the caches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confiner {
    /// macOS: `sandbox-exec`, with a profile kelve writes.
    Seatbelt,
    /// Linux: bubblewrap (`bwrap`).
    Bubblewrap,
}

/// A base for a task's start commit: its folder, which holds the caches its
/// builds fill (clones of the person's, so theirs are only ever read), and
/// what else its warm build may write, real paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Base {
    pub folder: String,
    /// The folders the warm build may write beside its own: on macOS, the
    /// one beside the system's temporary folder where its compilers keep
    /// their caches.
    pub writes: Vec<String>,
    /// Files it may write beside them.
    pub files: Vec<String>,
    /// What its builds are pointed at: each cache's variable, and the
    /// base's clone of it.
    pub env: Vec<(String, String)>,
}

impl Base {
    pub fn build(&self) -> String {
        format!("{}/build", self.folder)
    }

    pub fn source(&self) -> String {
        format!("{}/src", self.folder)
    }

    /// What the warm build wrote of how it went: `{"warm": "passed" |
    /// "failed", "seconds": n}`.
    pub fn outcome(&self) -> String {
        format!("{}/warm.json", self.folder)
    }

    pub fn script(&self) -> String {
        format!("{}/{SCRIPT}", self.folder)
    }

    pub fn profile(&self) -> String {
        format!("{}/warm.sb", self.folder)
    }
}

/// A path as a Seatbelt profile's string.
fn sb(path: &str) -> String {
    format!("\"{}\"", path.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The Seatbelt profile a warm build runs in on macOS: everything as usual
/// but writing, which only its base (its caches with it), what `writes`
/// names and the devices a build writes to may have.
pub fn seatbelt(base: &Base) -> String {
    let mut allow = vec![format!("(subpath {})", sb(&base.folder))];
    allow.extend(base.writes.iter().map(|w| format!("(subpath {})", sb(w))));
    allow.extend(base.files.iter().map(|f| format!("(literal {})", sb(f))));
    allow.extend([
        "(literal \"/dev/null\")".to_string(),
        "(literal \"/dev/zero\")".to_string(),
        "(literal \"/dev/dtracehelper\")".to_string(),
        "(regex #\"^/dev/tty\")".to_string(),
        "(regex #\"^/dev/fd/\")".to_string(),
    ]);
    format!(
        ";; kelve's warm build: written by kelve, for one task's start commit.\n(version 1)\n(allow default)\n(deny file-write*)\n(allow file-write*\n  {})\n",
        allow.join("\n  ")
    )
}

/// The script that builds a base warm, as kelve starts it: the project's
/// own commands, in the base's build folder, confined; then how it went, in
/// its outcome file. Bubblewrap mounts everything read-only but the base and
/// what `writes` names, which must be there first.
pub fn warm_script(base: &Base, commands: &[String], confiner: Confiner) -> String {
    let folder = quote(&base.folder);
    let inner = quote(&commands.join(" && "));
    let confine = match confiner {
        Confiner::Seatbelt => format!("sandbox-exec -f {}", quote(&base.profile())),
        Confiner::Bubblewrap => {
            let mut binds = vec![format!("--bind {folder} {folder}")];
            binds.extend(
                base.writes
                    .iter()
                    .map(|w| format!("--bind {} {}", quote(w), quote(w))),
            );
            format!(
                "bwrap --ro-bind / / --dev /dev --proc /proc --tmpfs /tmp {} --unshare-all --share-net --die-with-parent --chdir {}",
                binds.join(" "),
                quote(&base.build())
            )
        }
    };
    let make: Vec<String> = base.writes.iter().map(|w| quote(w)).collect();
    let env: String = base
        .env
        .iter()
        .map(|(k, v)| format!("export {k}={}\n", quote(v)))
        .collect();
    format!(
        "#!/bin/sh
# kelve's warm build for one task's start commit: built once, here, and
# cloned into each run's copy, so the runs start warm. Written and started
# by kelve. It writes only here, its caches with it.
set -u
base={folder}
cd \"$base/build\" || exit 1
mkdir -p \"$base/tmp\" {make}
export TMPDIR=\"$base/tmp\"
{env}start=$(date +%s)
if {confine} /bin/sh -c {inner} > \"$base/warm.log\" 2>&1; then said=passed; else said=failed; fi
took=$(( $(date +%s) - start ))
printf '{{\"warm\":\"%s\",\"seconds\":%s}}\\n' \"$said\" \"$took\" > \"$base/warm.json\"
echo \"kelve: the warm build $said in ${{took}}s.\"
",
        make = make.join(" "),
    )
}

/// The script a run's last step runs in its copy, inside its sandbox:
/// builds its change, then runs the project's own tests, and writes how
/// each went (`GUARDS`). None for a project with neither.
pub fn guards_script(project: &Project) -> Option<String> {
    let (build, tests) = project.guards();
    if build.is_none() && tests.is_none() {
        return None;
    }
    let step = |name: &str, command: Option<String>, after: &str| match command {
        Some(c) => format!(
            "{name}=none\n{after}if /bin/sh -c {} > {}.log 2>&1; then {name}=passed; else {name}=failed; fi\n",
            quote(&c),
            quote(&format!(".kelve-{name}"))
        ),
        None => format!("{name}=none\n"),
    };
    let tests_after = if build.is_some() {
        "[ \"$build\" = failed ] || "
    } else {
        ""
    };
    let build = step("build", build, "");
    let tests = step("tests", tests, tests_after);
    Some(format!(
        "#!/bin/sh\n# kelve: builds this change and runs the project's own tests, then writes how they went. Written by kelve.\ncd \"$(dirname \"$0\")\" || exit 1\n{build}{tests}printf '{{\"build\":\"%s\",\"tests\":\"%s\"}}\\n' \"$build\" \"$tests\" > {GUARDS}\nrm -f .kelve-build.log .kelve-tests.log\n"
    ))
}

/// Claude Code's settings for one run, passed with `--settings`: its
/// sandbox on, required and never left; every sandboxed command allowed;
/// writes only in the copy (its working folder) and `writes`; network only
/// to the registries, never asked about.
pub fn claude_settings(writes: &[String]) -> Value {
    json!({
        "sandbox": {
            "enabled": true,
            "failIfUnavailable": true,
            "autoAllowBashIfSandboxed": true,
            "allowUnsandboxedCommands": false,
            "filesystem": { "allowWrite": writes },
            "network": { "allowedDomains": REGISTRIES, "strictAllowlist": true },
        }
    })
}

/// Factory Droid's settings for one run, passed with `--settings`: its
/// sandbox on, writes only in the copy and `writes`, network only to the
/// registries (and Factory's own, which it always allows).
pub fn droid_settings(writes: &[String]) -> Value {
    json!({
        "sandbox": {
            "enabled": true,
            "filesystem": { "allowWrite": writes },
            "network": { "allowedDomains": REGISTRIES },
        }
    })
}

/// Cursor's sandbox for one run, as `.cursor/sandbox.json` in its copy, the
/// only place Cursor reads it per project: writes only in the copy and
/// `writes`, network only to the registries.
pub fn cursor_sandbox(writes: &[String]) -> Value {
    json!({
        "type": "workspace_readwrite",
        "additionalReadwritePaths": writes,
        "networkPolicy": { "default": "deny", "allow": REGISTRIES },
    })
}

/// Augment's permissions for one run, as `.augment/settings.local.json`
/// in its copy: Auggie has no sandbox, so a run reads, edits and writes,
/// runs only the project's own build and test commands, and nothing on the
/// web.
pub fn augment_permissions(commands: &[String]) -> Value {
    let alternatives: Vec<String> = commands.iter().map(|c| regex_escape(c)).collect();
    let mut rules = vec![
        json!({ "toolName": "read", "permission": { "type": "allow" } }),
        json!({ "toolName": "edit", "permission": { "type": "allow" } }),
        json!({ "toolName": "write", "permission": { "type": "allow" } }),
    ];
    if !alternatives.is_empty() {
        rules.push(json!({
            "toolName": "bash",
            "shellInputRegex": format!("^({})(\\s|$)", alternatives.join("|")),
            "permission": { "type": "allow" },
        }));
    }
    rules.extend([
        json!({ "toolName": "bash", "permission": { "type": "deny" } }),
        json!({ "toolName": "web-fetch", "permission": { "type": "deny" } }),
        json!({ "toolName": "web-search", "permission": { "type": "deny" } }),
    ]);
    json!({ "toolPermissions": rules })
}

fn regex_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if "\\.+*?()|[]{}^$".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// What an agent wrote when its sandbox couldn't start: Claude Code's
/// `failIfUnavailable`, a missing bubblewrap or socat on Linux.
const NO_SANDBOX: [&str; 6] = [
    "sandbox is not available",
    "sandbox unavailable",
    "sandbox is required",
    "failed to start the sandbox",
    "bubblewrap",
    "socat",
];

/// Whether what an agent wrote as it ended says its sandbox couldn't start.
pub fn sandbox_failed(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("sandbox") && NO_SANDBOX.iter().any(|s| lower.contains(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_is_known_by_its_files_with_its_own_commands_warm_build_and_caches() {
        let rust = Project::of(&["Cargo.toml", "Cargo.lock", "src"], None);
        assert!(rust.rust && rust.node.is_none() && !rust.python);
        assert_eq!(rust.commands(), ["cargo check", "cargo test"]);
        assert_eq!(rust.warm(), ["cargo test --no-run"]);
        assert_eq!(rust.outputs(), ["target"]);
        assert_eq!(rust.caches(), [Cache::Cargo]);

        let pkg = r#"{"scripts":{"test":"vitest run"},"devDependencies":{"vitest":"1"}}"#;
        let node = Project::of(&["package.json", "pnpm-lock.yaml"], Some(pkg));
        assert_eq!(node.node, Some("pnpm"));
        assert_eq!(node.commands(), ["pnpm test"]);
        assert_eq!(node.warm(), ["pnpm install --frozen-lockfile"]);
        assert_eq!(node.outputs(), ["node_modules"]);
        let npm = Project::of(&["package.json"], Some(pkg));
        assert_eq!(npm.commands(), ["npm test"]);
        assert!(npm.warm()[0].contains("npm ci"));
        // npm's placeholder test script isn't a test script.
        let none = r#"{"scripts":{"test":"echo \"Error: no test specified\" && exit 1"}}"#;
        let bare = Project::of(&["package.json"], Some(none));
        assert!(bare.commands().is_empty() && bare.warm().is_empty());

        let py = Project::of(&["pyproject.toml", "requirements.txt"], None);
        assert!(py.commands().contains(&"pytest".to_string()));
        assert!(
            py.commands()
                .contains(&".venv/bin/python -m pytest".to_string())
        );
        assert_eq!(
            py.warm(),
            ["python3 -m venv .venv && .venv/bin/python -m pip install -q -r 'requirements.txt'"]
        );
        assert_eq!(py.outputs(), [".venv"]);
        assert_eq!(py.caches(), [Cache::Pip]);
        // Python with no requirements: tests, but nothing built warm.
        let bare = Project::of(&["pyproject.toml"], None);
        assert!(bare.warm().is_empty() && bare.outputs().is_empty());
        assert!(Project::of(&["README.md"], None).commands().is_empty());
    }

    #[test]
    fn shared_caches_are_where_each_tool_keeps_them() {
        let none = |_: &str| None;
        assert_eq!(Cache::Cargo.shared("/h", none, true), "/h/.cargo");
        assert_eq!(Cache::Npm.shared("/h/", none, false), "/h/.npm");
        assert_eq!(Cache::Pip.shared("/h", none, true), "/h/Library/Caches/pip");
        assert_eq!(Cache::Pip.shared("/h", none, false), "/h/.cache/pip");
        let set = |v: &str| (v == "CARGO_HOME").then(|| "/c".to_string());
        assert_eq!(Cache::Cargo.shared("/h", set, true), "/c");
        assert_eq!(Cache::Cargo.within(), "registry");
    }

    #[test]
    fn a_machine_runs_a_pair_at_once_and_never_more_than_it_can_build() {
        assert_eq!(most_at_once(1), 1);
        assert_eq!(most_at_once(8), 2);
        assert_eq!(most_at_once(10), 2);
        assert_eq!(most_at_once(64), 4);
    }

    #[test]
    fn a_warm_build_writes_only_its_base_and_the_caches() {
        let base = Base {
            folder: "/r/b-1".into(),
            writes: vec!["/v/C".into()],
            files: vec!["/h/.lock".into()],
            env: vec![("CARGO_HOME".into(), "/r/b-1/cache/cargo".into())],
        };
        let profile = seatbelt(&base);
        assert!(profile.contains("(deny file-write*)"));
        assert!(profile.contains("(subpath \"/r/b-1\")"));
        assert!(profile.contains("(subpath \"/v/C\")"));
        assert!(profile.contains("(literal \"/h/.lock\")"));
        assert!(!profile.contains("(subpath \"/h\")"));
        let script = warm_script(&base, &["cargo test --no-run".into()], Confiner::Seatbelt);
        assert!(script.contains(
            "if sandbox-exec -f '/r/b-1/warm.sb' /bin/sh -c 'cargo test --no-run' > \"$base/warm.log\""
        ));
        assert!(script.contains("> \"$base/warm.json\""));
        assert!(script.contains("export CARGO_HOME='/r/b-1/cache/cargo'\n"));
        let linux = warm_script(&base, &["cargo test --no-run".into()], Confiner::Bubblewrap);
        assert!(linux.contains("bwrap --ro-bind / / "));
        assert!(linux.contains("--bind '/r/b-1' '/r/b-1' --bind '/v/C' '/v/C'"));
        assert!(linux.contains("--chdir '/r/b-1/build'"));
        assert!(linux.contains("mkdir -p \"$base/tmp\" '/v/C'"));
        // A path with a quote stays one string in the profile.
        assert_eq!(sb("/a\"b"), "\"/a\\\"b\"");
    }

    #[test]
    fn a_runs_last_step_builds_then_tests_and_says_how_each_went() {
        let rust = Project::of(&["Cargo.toml"], None);
        assert_eq!(
            rust.guards(),
            (
                Some("cargo test --no-run".to_string()),
                Some("cargo test".to_string())
            )
        );
        let script = guards_script(&rust).unwrap();
        assert!(script.starts_with("#!/bin/sh\n"));
        assert!(script.contains("if /bin/sh -c 'cargo test --no-run' > '.kelve-build'.log 2>&1; then build=passed; else build=failed; fi"));
        // The tests run only once it builds.
        assert!(script.contains("[ \"$build\" = failed ] || if /bin/sh -c 'cargo test'"));
        assert!(script.contains("> .kelve-guards.json"));
        let pkg = r#"{"scripts":{"test":"vitest run"}}"#;
        let node = Project::of(&["package.json"], Some(pkg));
        assert_eq!(node.guards(), (None, Some("npm test".to_string())));
        assert!(guards_script(&node).unwrap().contains("build=none\n"));
        assert_eq!(guards_script(&Project::of(&["README.md"], None)), None);
    }

    #[test]
    fn each_agents_settings_confine_a_run_to_its_copy_and_the_registries() {
        let writes = vec!["/r/r-1/cache".to_string(), "/r/r-1/tmp".to_string()];
        let c = claude_settings(&writes);
        assert_eq!(c["sandbox"]["enabled"], true);
        assert_eq!(c["sandbox"]["failIfUnavailable"], true);
        assert_eq!(c["sandbox"]["allowUnsandboxedCommands"], false);
        assert_eq!(c["sandbox"]["autoAllowBashIfSandboxed"], true);
        assert_eq!(c["sandbox"]["filesystem"]["allowWrite"], json!(writes));
        assert_eq!(c["sandbox"]["network"]["allowedDomains"][0], "crates.io");
        assert_eq!(c["sandbox"]["network"]["strictAllowlist"], true);
        assert!(c.get("permissions").is_none(), "never a broad allow");
        assert_eq!(droid_settings(&writes)["sandbox"]["enabled"], true);
        let cursor = cursor_sandbox(&writes);
        assert_eq!(cursor["networkPolicy"]["default"], "deny");
        let a = augment_permissions(&["cargo test".into(), "npm test".into()]);
        let rules = a["toolPermissions"]
            .as_array()
            .unwrap_or(&Vec::new())
            .clone();
        assert_eq!(rules[3]["shellInputRegex"], "^(cargo test|npm test)(\\s|$)");
        assert_eq!(rules[4]["toolName"], "bash");
        assert_eq!(rules[4]["permission"]["type"], "deny");
        assert_eq!(regex_escape("a.b"), "a\\.b");
    }

    #[test]
    fn a_sandbox_that_couldnt_start_is_told_from_a_run_that_mentions_one() {
        assert!(sandbox_failed(
            "Error: sandbox is required but not available: install bubblewrap and socat"
        ));
        assert!(!sandbox_failed("I ran the tests in the sandbox."));
        assert!(!sandbox_failed(""));
    }
}
