//! A check's runs on disk, in kelve's own folder for them: each prepared
//! for kelve to start headless (`check_runner`), and read back once it's
//! done (research/checks-design-round-two.md, "Paired runs, isolated").
//!
//! A run's folder holds the copy the agent works in (`work`: the commit the
//! task started from, alone, with the part taken out of any skill file in
//! it, and, in the run with the part, the part added where the agent reads
//! a project's skills), the request, and what kelve wrote, to read the
//! change against. Both runs are the person's own agent as it is; only when
//! a check can't run that way is there a temporary home (`home`), the same
//! in both runs. Nothing in a run's path says whether it has the part.
//!
//! Each run starts inside its agent's sandbox, from the script kelve writes
//! in its folder (`core::skills::sandbox`), and its last step builds its
//! change and runs the project's own tests, inside the same sandbox, by a
//! script kelve writes in its copy. For speed, the commit a task started from is exported once,
//! into a base (`b-`), built there warm where the system's sandbox can
//! confine the build, and each run's copy, its warm build and its caches
//! are cloned copy-on-write from the base and the person's own caches.

use std::path::{Path, PathBuf};

use kelve_core::skills::Skill;
use kelve_core::skills::compare::Line;
use kelve_core::skills::runs::{self, Addition, Place, Recipe, Setting, Transcript};
use kelve_core::skills::sandbox::{self, Cache, Confiner, Project};
use kelve_engine::clone;
use kelve_engine::copy::{self, Copied, Edit};
use serde_json::Value;

use crate::state::Shared;

/// What kelve wrote in a run's folder, to read its change against.
const WRITTEN: &str = "written.json";
/// What a run was set up with, to give its spec again as it's collected.
const SETTING: &str = "setting.json";

/// Where a check's runs are kept: kelve's own folder in the system's
/// temporary folder, one for each kelve. Not under the person's home or a
/// project: an agent reads instruction files (`CLAUDE.md`, `AGENTS.md`)
/// from every folder above where it works, and none may reach a run.
pub fn dir(app: &Shared) -> PathBuf {
    app.config.runs.clone()
}

/// Where the runs of the kelve keeping its data in `data` are: a folder of
/// its own in the system's temporary folder, named for its data folder; or,
/// when its data is itself in the temporary folder, as a test's and the
/// end-to-end tests' are, `runs` inside it, so removing the data removes
/// its runs.
pub fn dir_for(data: &Path) -> PathBuf {
    let temp = std::env::temp_dir();
    if data.starts_with(&temp) || real_or_near(data).starts_with(real_or_near(&temp)) {
        return data.join("runs");
    }
    use sha2::Digest;
    let hash = sha2::Sha256::digest(data.to_string_lossy().as_bytes());
    let short: String = hash.iter().take(5).map(|b| format!("{b:02x}")).collect();
    temp.join(format!("kelve-runs-{short}"))
}

/// A path as the system has it, links resolved as far as it exists: a
/// folder not made yet is under what its nearest folder that is resolves to.
fn real_or_near(path: &Path) -> PathBuf {
    for near in path.ancestors() {
        if let Ok(real) = std::fs::canonicalize(near) {
            return match path.strip_prefix(near) {
                Ok(rest) if !rest.as_os_str().is_empty() => real.join(rest),
                _ => real,
            };
        }
    }
    path.to_path_buf()
}

/// Whether a path is in a check's run: what a run does there is never the
/// person's work.
pub fn inside(app: &Shared, path: &Path) -> bool {
    let runs = dir(app);
    let runs = std::fs::canonicalize(&runs).unwrap_or(runs);
    path.starts_with(&runs)
        || std::fs::canonicalize(path).is_ok_and(|p| p.starts_with(&runs))
        || path
            .ancestors()
            .find_map(|a| std::fs::canonicalize(a).ok())
            .is_some_and(|p| p.starts_with(&runs))
}

/// A run's name: `r-` and twelve random letters, saying nothing of the run.
pub fn name() -> String {
    let mut bytes = [0u8; 6];
    if getrandom::fill(&mut bytes).is_err() {
        // Never the same twice, even so.
        bytes.copy_from_slice(&uuid::Uuid::now_v7().as_bytes()[10..16]);
    }
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("r-{hex}")
}

/// A place for a run, in kelve's folder for them.
pub fn place(app: &Shared, run: &str) -> Place {
    Place::new(&dir(app).to_string_lossy(), run)
}

/// What a run is given beside its copy of the project.
#[derive(Debug, Clone)]
pub struct Given {
    /// The checked part's heading: no skill file in the copy carries it.
    pub heading: String,
    /// What the run with the part gets in its copy, and the run without it
    /// doesn't.
    pub addition: Addition,
    /// Only in a temporary home: the person's skills as they're sent, each
    /// by its name, installed where the agent reads them, the same in both
    /// runs. None on the person's own agent, as it is.
    pub home: Option<Vec<(String, String)>>,
    /// When kelve's hook gives the run with the part its part
    /// (`runs::Route::Hook`): what it gives, for that run's folder; the run
    /// without has the same, saying nothing. Then nothing is added to the
    /// copy.
    pub push: Option<runs::Pushed>,
    /// The agent the runs are of: in a temporary home, kelve's hook is put
    /// in its settings there, when the hook gives the part.
    pub agent: kelve_core::hook::Agent,
}

/// Gives a run a set of records through kelve's hook, in place of a
/// part: what kelve's hook reads in the run's folder, and the temporary
/// folder it keeps what it gave in. The hook chooses and says them at each
/// moment as the person's own sessions are given their persona
/// (`core::persona::stage`), from this file alone: a run never reads the
/// person's live persona. An empty set is the run with nothing; the
/// person's records, or a placebo's, the others. A repository's records
/// are the run's copy's (`persona::for_run`). For comparing runs.
pub fn give_records(place: &Place, records: &[kelve_core::persona::Record]) -> Result<(), String> {
    let pushed = runs::Pushed {
        kind: None,
        text: String::new(),
        records: Some(crate::persona::for_run(records, &place.work)),
    };
    std::fs::write(
        place.pushed(),
        serde_json::to_string(&pushed).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::create_dir_all(place.tmp()).map_err(|e| e.to_string())
}

/// A skill file in a project, wherever an agent might find it.
pub fn is_skill_file(path: &str) -> bool {
    path == "SKILL.md" || path.ends_with("/SKILL.md")
}

/// Where the person's agent reads their own skills, as its recipe says, in
/// their home: Claude Code's from its own folder, which may be elsewhere.
pub fn personal(recipe: &Recipe, home: &Path, claude: &Path) -> Vec<PathBuf> {
    recipe
        .personal
        .iter()
        .map(|rel| match rel.strip_prefix(".claude/") {
            Some(rest) if recipe.agent == kelve_core::hook::Agent::Claude => claude.join(rest),
            _ => home.join(rel),
        })
        .collect()
}

/// A skill in one of these folders, by its file, that has the part with
/// this heading, as an agent reading them would read it: a copy of the part
/// kelve can't hold back, when kelve's own links have none.
pub fn own_copy(folders: &[PathBuf], heading: &str) -> Option<PathBuf> {
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let file = entry.path().join("SKILL.md");
            let Ok(text) = std::fs::read_to_string(&file) else {
                continue;
            };
            if Skill::parse(&text).part(heading).is_some() {
                return Some(file);
            }
        }
    }
    None
}

/// The base for a task's start commit, in kelve's folder for runs: the
/// commit exported once (`src`), what it is (`project`), and where it's
/// built warm (`build`), when it is.
#[derive(Debug, Clone)]
pub struct Base {
    pub name: String,
    pub folder: PathBuf,
    pub copied: Copied,
    pub project: Project,
    /// The person's own caches its builds read, by kind: where each is.
    pub shared: Vec<(Cache, PathBuf)>,
}

impl Base {
    fn src(&self) -> PathBuf {
        self.folder.join("src")
    }

    fn build(&self) -> PathBuf {
        self.folder.join("build")
    }

    /// Whether its warm build ran and passed.
    pub fn warm(&self) -> bool {
        std::fs::read_to_string(self.folder.join("warm.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .is_some_and(|v| v["warm"] == "passed")
    }
}

/// A base's name: `b-` and the start commit's project and commit, hashed,
/// so every check on the task shares it.
pub fn base_name(root: &Path, start: &str) -> String {
    use sha2::Digest;
    let hash = sha2::Sha256::digest(format!("{}\0{start}", root.display()).as_bytes());
    let short: String = hash.iter().take(6).map(|b| format!("{b:02x}")).collect();
    format!("b-{short}")
}

/// How long a base is kept after a run last used it, and the most kept: a
/// warm build of a big project takes room.
const BASE_KEPT: std::time::Duration = std::time::Duration::from_secs(2 * 60 * 60);
const MOST_BASES: usize = 3;

/// The base for `start` in the repository at `root`: exported once, as the
/// commit alone, and read for what kind of project it is.
pub fn base(runs: &Path, root: &Path, start: &str) -> Result<Base, String> {
    let name = base_name(root, start);
    let folder = runs.join(&name);
    let copied_at = folder.join("copied.json");
    let read = || -> Option<Copied> {
        serde_json::from_str(&std::fs::read_to_string(&copied_at).ok()?).ok()
    };
    let copied = match read().filter(|_| folder.join("src").is_dir()) {
        Some(c) => c,
        None => {
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            // Exported beside, then moved in whole: two checks preparing at
            // once never see half a base.
            let fresh = folder.join(format!("src-{}", name_suffix()));
            let copied =
                copy::export(root, start, &fresh, &|_, _| Edit::Keep).map_err(|e| e.to_string())?;
            match std::fs::rename(&fresh, folder.join("src")) {
                Ok(()) => {
                    let text = serde_json::to_string(&copied).map_err(|e| e.to_string())?;
                    std::fs::write(&copied_at, text).map_err(|e| e.to_string())?;
                    copied
                }
                Err(_) => {
                    let _ = std::fs::remove_dir_all(&fresh);
                    read().ok_or("another check is making the same copy")?
                }
            }
        }
    };
    let _ = std::fs::write(folder.join("used"), "");
    let src = folder.join("src");
    let names: Vec<String> = std::fs::read_dir(&src)
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let package = std::fs::read_to_string(src.join("package.json")).ok();
    let project = Project::of(&names, package.as_deref());
    let home = home_dir().display().to_string();
    let shared = project
        .caches()
        .into_iter()
        .map(|c| {
            (
                c,
                PathBuf::from(c.shared(&home, var, cfg!(target_os = "macos"))),
            )
        })
        .collect();
    Ok(Base {
        project,
        shared,
        name,
        folder,
        copied,
    })
}

fn name_suffix() -> String {
    name().trim_start_matches("r-").to_string()
}

/// The system's own sandbox, that confines a warm build: `sandbox-exec` on
/// macOS, bubblewrap on Linux. None where neither is: then runs start cold.
pub fn confiner() -> Option<Confiner> {
    if cfg!(target_os = "macos") && Path::new("/usr/bin/sandbox-exec").is_file() {
        return Some(Confiner::Seatbelt);
    }
    let on_path = std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("bwrap").is_file()));
    (cfg!(target_os = "linux") && on_path).then_some(Confiner::Bubblewrap)
}

/// A path as the system has it, links resolved, as a sandbox profile needs
/// it; as it is when it isn't there yet.
fn real(path: &Path) -> String {
    std::fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .display()
        .to_string()
}

/// The person's home folder, for their shared caches.
fn home_dir() -> PathBuf {
    std::env::home_dir().unwrap_or_else(std::env::temp_dir)
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// A task's warm build, when it needs one: the base's build folder made
/// from its copy, and the script that builds it, confined, for kelve to
/// start once before the runs. None when it's built already, when the
/// project builds nothing warm, where nothing can confine a build, or when
/// it was started once and cut short: then the runs start cold.
pub fn warm(base: &Base) -> Result<Option<sandbox::Base>, String> {
    let commands = base.project.warm();
    let Some(confiner) = confiner() else {
        return Ok(None);
    };
    let offered = base.folder.join("offered");
    if commands.is_empty() || base.folder.join("warm.json").is_file() || offered.is_file() {
        return Ok(None);
    }
    if !base.build().is_dir() {
        clone::tree(&base.src(), &base.build()).map_err(|e| e.to_string())?;
    }
    let cache = caches(base)?;
    let macos = cfg!(target_os = "macos");
    let mut writes = Vec::new();
    let files = Vec::new();
    let env = base
        .project
        .caches()
        .iter()
        .map(|c| {
            (
                c.var().to_string(),
                cache.join(c.name()).display().to_string(),
            )
        })
        .collect();
    // Where macOS's compilers keep their own caches: beside the system's
    // temporary folder, in `C`.
    if macos
        && let Some(parent) = std::fs::canonicalize(std::env::temp_dir())
            .ok()
            .and_then(|t| t.parent().map(Path::to_path_buf))
    {
        writes.push(parent.join("C").display().to_string());
    }
    let spec = sandbox::Base {
        folder: real(&base.folder),
        writes,
        files,
        env,
    };
    if confiner == Confiner::Seatbelt {
        std::fs::write(spec.profile(), sandbox::seatbelt(&spec)).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        spec.script(),
        sandbox::warm_script(&spec, &commands, confiner),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(&offered, "").map_err(|e| e.to_string())?;
    Ok(Some(spec))
}

#[cfg(unix)]
fn executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn executable(_: &Path) -> Result<(), String> {
    Ok(())
}

/// How long after a base was last used it's never taken away, whatever the
/// count: a check that has just found it may not have said so yet.
const JUST_USED: std::time::Duration = std::time::Duration::from_secs(60);

/// Takes away bases, each with its warm build and its clones of the
/// person's caches, that no run has used lately, and the oldest past the
/// most kept, but never one in `keep`, the bases of the checks going, nor
/// one used a moment ago.
pub fn sweep(runs: &Path, keep: &[String]) {
    let now = std::time::SystemTime::now();
    let mut bases: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(runs)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with("b-") && !keep.contains(&name)
        })
        .map(|e| {
            let at = std::fs::metadata(e.path().join("used"))
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            (at, e.path())
        })
        .collect();
    bases.sort();
    let over = (bases.len() + keep.len()).saturating_sub(MOST_BASES);
    for (i, (at, path)) in bases.iter().enumerate() {
        let ago = now.duration_since(*at).unwrap_or_default();
        if (ago > BASE_KEPT || i < over)
            && ago >= JUST_USED
            && let Err(e) = std::fs::remove_dir_all(path)
        {
            tracing::warn!(error = %e, "couldn't take a check's base away");
        }
    }
}

/// Takes away everything in kelve's folder for runs, and the folder: every
/// base, with its warm build and its cloned caches, and any run left. For
/// when no check is going and none is asked for, and as kelve stops: the
/// next check makes what it needs again.
pub fn clear(runs: &Path) {
    if let Err(e) = std::fs::remove_dir_all(runs)
        && runs.exists()
    {
        tracing::warn!(error = %e, "couldn't clear kelve's folder for check runs");
    }
}

/// The caches the builds on a base fill, in its `cache` folder, made once:
/// each a clone of the person's, so theirs are only ever read. Where the
/// disk can't clone, Cargo's index and downloads are copied (its sources
/// are unpacked again from them), and npm's and pip's start empty, filling
/// from the registries. Made beside, then moved in whole.
pub fn caches(base: &Base) -> Result<PathBuf, String> {
    let at = base.folder.join("cache");
    if at.is_dir() {
        return Ok(at);
    }
    let fresh = base.folder.join(format!("cache-{}", name_suffix()));
    std::fs::create_dir_all(&fresh).map_err(|e| e.to_string())?;
    for (c, shared) in &base.shared {
        let own = fresh.join(c.name());
        match c {
            Cache::Cargo => {
                std::fs::create_dir_all(&own).map_err(|e| e.to_string())?;
                let registry = shared.join(c.within());
                let to = own.join(c.within());
                if registry.is_dir()
                    && !clone::tree_if_cloning(&registry, &to).map_err(|e| e.to_string())?
                {
                    std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
                    for part in ["index", "cache"] {
                        if registry.join(part).is_dir() {
                            clone::tree(&registry.join(part), &to.join(part))
                                .map_err(|e| e.to_string())?;
                        }
                    }
                }
                // How the person set Cargo up, never its credentials.
                for config in ["config.toml", "config"] {
                    if shared.join(config).is_file() {
                        std::fs::copy(shared.join(config), own.join(config))
                            .map_err(|e| e.to_string())?;
                    }
                }
            }
            Cache::Npm | Cache::Pip => {
                let cloned = shared.is_dir()
                    && clone::tree_if_cloning(shared, &own).map_err(|e| e.to_string())?;
                if !cloned {
                    std::fs::create_dir_all(&own).map_err(|e| e.to_string())?;
                }
            }
        }
    }
    if std::fs::rename(&fresh, &at).is_err() {
        let _ = std::fs::remove_dir_all(&fresh);
    }
    Ok(at)
}

/// Prepares a run: its copy, cloned from the base of the commit the task
/// started from, with the part taken out of every skill file in it, and
/// added when `with`; the warm build's output cloned in, when there is one;
/// its own caches; what its agent's sandbox is told; the model it's told to
/// use, when kelve tells it one, the same in both runs; a temporary home with
/// the person's skills installed where the recipe says, only when `given`
/// has one; the request; and the script that starts it. Made from nothing
/// each time it's `fresh`, so a run taken again after its job lapsed never
/// starts in a copy an earlier run changed; else, as for collecting it,
/// only when it isn't prepared. What it was set up with.
#[allow(clippy::too_many_arguments)]
pub fn prepare(
    place: &Place,
    recipe: &Recipe,
    base: &Base,
    request: &str,
    given: &Given,
    with: bool,
    fresh: bool,
    token: Option<&str>,
    model: Option<&str>,
) -> Result<Setting, String> {
    let folder = Path::new(&place.folder);
    if !fresh
        && folder.join(WRITTEN).is_file()
        && let Some(setting) = std::fs::read_to_string(folder.join(SETTING))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
    {
        return Ok(setting);
    }
    // A run prepared or half prepared before is made again from nothing.
    if folder.exists() {
        std::fs::remove_dir_all(folder).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let work = Path::new(&place.work);
    // The copy, cloned: every skill file in the project loses the part, in
    // both runs, so it reaches a run only as it's added to the run with it.
    clone::tree(&base.src(), work).map_err(|e| e.to_string())?;
    let mut copied = base.copied.clone();
    let skills: Vec<String> = copied
        .files
        .keys()
        .filter(|p| is_skill_file(p))
        .cloned()
        .collect();
    for path in skills {
        let Ok(text) = std::fs::read_to_string(work.join(&path)) else {
            continue;
        };
        let mut skill = Skill::parse(&text);
        if skill.remove_part(&given.heading).is_ok() {
            copy::add(work, &mut copied, &path, &skill.write(), false)
                .map_err(|e| e.to_string())?;
        }
    }
    match &given.push {
        // By kelve's hook: what it gives, beside the copy, and its own
        // temporary folder to keep what it gave in. The same in both runs
        // but for the part.
        Some(push) => {
            let pushed = runs::Pushed {
                kind: push.kind.clone(),
                text: if with {
                    push.text.clone()
                } else {
                    String::new()
                },
                records: None,
            };
            std::fs::write(
                place.pushed(),
                serde_json::to_string(&pushed).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            std::fs::create_dir_all(place.tmp()).map_err(|e| e.to_string())?;
        }
        None if with => {
            let a = &given.addition;
            copy::add(work, &mut copied, &a.path, &a.text, a.append).map_err(|e| e.to_string())?;
        }
        None => {}
    }
    let caches = if recipe.own_caches {
        base.project.caches()
    } else {
        Vec::new()
    };
    let cache = if caches.is_empty() {
        None
    } else {
        Some(self::caches(base)?.display().to_string())
    };
    let mut setting = Setting {
        commands: base.project.commands(),
        caches,
        cache,
        warm: Vec::new(),
        model: model.map(str::to_string),
    };
    // Its last step, the same in both runs: the project's build and tests,
    // by kelve's script in the copy, inside the run's sandbox.
    let guards = sandbox::guards_script(&base.project);
    if let Some(text) = &guards {
        copy::add(work, &mut copied, sandbox::GUARDS_SCRIPT, text, false)
            .map_err(|e| e.to_string())?;
        setting
            .commands
            .push(format!("sh {}", sandbox::GUARDS_SCRIPT));
    }
    // What its agent reads of its sandbox in the project, the same in both.
    for (path, text) in runs::in_copy(recipe, place, &setting) {
        copy::add(work, &mut copied, &path, &text, false).map_err(|e| e.to_string())?;
    }
    // The warm build's output, so the run starts where the build left off.
    if base.warm() {
        for out in base.project.outputs() {
            let built = base.build().join(out);
            if built.is_dir() && !work.join(out).exists() {
                clone::tree(&built, &work.join(out)).map_err(|e| e.to_string())?;
                setting.warm.push(out.to_string());
            }
        }
    }
    copied.warm = setting.warm.clone();
    // Apart from the person's agent: a temporary home, the same in both
    // runs, with their skills as they're sent, and nothing carried into it
    // but what kelve keeps for check runs.
    if let Some(skills) = &given.home {
        let home = Path::new(&place.home);
        let installed = home.join(recipe.personal.first().copied().unwrap_or("skills"));
        for (name, text) in skills {
            let at = installed.join(name);
            std::fs::create_dir_all(&at).map_err(|e| e.to_string())?;
            std::fs::write(at.join("SKILL.md"), text).map_err(|e| e.to_string())?;
        }
        std::fs::create_dir_all(home).map_err(|e| e.to_string())?;
        if recipe.agent == kelve_core::hook::Agent::Claude {
            // Its first run marked done, so it starts on the request.
            let config = home.join(".claude");
            std::fs::create_dir_all(&config).map_err(|e| e.to_string())?;
            std::fs::write(
                config.join(".claude.json"),
                "{\"hasCompletedOnboarding\":true}",
            )
            .map_err(|e| e.to_string())?;
        }
        // kelve's hook, as the person has it, when it gives the part.
        if given.push.is_some() {
            let config = match recipe.config {
                Some((_, dir)) if !dir.is_empty() => home.join(dir),
                _ => home.join(".claude"),
            };
            crate::hooks::set(given.agent, true, home, &config)?;
        }
        // The token kept for check runs, for the run's command alone.
        if let Some(token) = token {
            write_private(&folder.join(runs::TOKEN_FILE), token).map_err(|e| e.to_string())?;
        }
    }
    let request = match guards {
        Some(_) => format!("{}\n\n{}\n", request.trim_end(), sandbox::LAST_STEP),
        None => request.to_string(),
    };
    std::fs::write(&place.request, request).map_err(|e| e.to_string())?;
    for (path, text) in runs::files(recipe, place, &setting) {
        std::fs::write(path, text).map_err(|e| e.to_string())?;
    }
    let script = runs::script(recipe, place, given.home.is_some(), &setting);
    std::fs::write(place.script(), script).map_err(|e| e.to_string())?;
    executable(Path::new(&place.script()))?;
    let _ = std::fs::write(base.folder.join("used"), "");
    std::fs::write(
        folder.join(SETTING),
        serde_json::to_string(&setting).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    // Last: a run with this file is ready.
    let written = serde_json::to_string(&copied).map_err(|e| e.to_string())?;
    std::fs::write(folder.join(WRITTEN), written).map_err(|e| e.to_string())?;
    Ok(setting)
}

/// Whether a run was prepared apart from the person's agent, in a
/// temporary home.
pub fn apart(place: &Place) -> bool {
    Path::new(&place.home).is_dir()
}

/// Writes a file only the person can read.
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    use std::io::Write;
    options.open(path)?.write_all(text.as_bytes())
}

/// Whether a run ended because its agent couldn't sign in, as its
/// transcript or what it wrote on stderr says.
pub fn signed_out(place: &Place) -> bool {
    let read = |p: String| {
        std::fs::metadata(&p)
            .ok()
            .filter(|m| m.len() <= MOST_TRANSCRIPT)
            .and_then(|_| std::fs::read_to_string(p).ok())
            .unwrap_or_default()
    };
    let transcript = read(place.transcript());
    runs::read_transcript(&transcript, "").signed_out
        || (transcript.trim().is_empty() || transcript.lines().count() <= 3)
            && runs::signed_out(&read(format!("{}/stderr.txt", place.folder)))
}

/// Whether a run ended because its agent's sandbox couldn't start, as
/// what it wrote on stderr says, having done nothing.
pub fn sandbox_failed(place: &Place) -> bool {
    let read = |p: String| {
        std::fs::metadata(&p)
            .ok()
            .filter(|m| m.len() <= MOST_TRANSCRIPT)
            .and_then(|_| std::fs::read_to_string(p).ok())
            .unwrap_or_default()
    };
    let transcript = read(place.transcript());
    transcript.lines().count() <= 3
        && (sandbox::sandbox_failed(&read(format!("{}/stderr.txt", place.folder)))
            || sandbox::sandbox_failed(&transcript))
}

/// Prepares a blind judge's run: an empty folder to work in, the question,
/// and the script that starts it, on the model its check's runs used.
pub fn prepare_judge(
    place: &Place,
    recipe: &Recipe,
    prompt: &str,
    model: Option<&str>,
) -> Result<(), String> {
    std::fs::create_dir_all(&place.work).map_err(|e| e.to_string())?;
    std::fs::write(place.prompt(), prompt).map_err(|e| e.to_string())?;
    std::fs::write(place.script(), runs::judge_script(recipe, place, model))
        .map_err(|e| e.to_string())?;
    executable(Path::new(&place.script()))
}

/// What kelve read of a run once it was done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Read {
    /// Its change, file by file.
    pub changed: Vec<copy::Changed>,
    pub transcript: Transcript,
    /// What its last step wrote of the build and the tests, if it did.
    pub guards: Option<Value>,
}

impl Read {
    pub fn lines(&self) -> Vec<Line> {
        self.changed
            .iter()
            .flat_map(|(path, lines)| lines.iter().map(move |(a, t)| Line::new(path, *a, t)))
            .collect()
    }
}

/// The most of a transcript kelve reads, in bytes.
const MOST_TRANSCRIPT: u64 = 50_000_000;

/// Reads a run back: what it changed in its copy against what was written
/// there, from the repository at `root`, and its transcript, for `skill`.
/// None when it was never prepared.
pub fn read(place: &Place, root: &Path, skill: &str) -> Option<Read> {
    let folder = Path::new(&place.folder);
    let copied: Copied =
        serde_json::from_str(&std::fs::read_to_string(folder.join(WRITTEN)).ok()?).ok()?;
    // How its build and tests went, as its last step wrote it in its copy:
    // read, then taken away, so it's never the run's change.
    let guards = std::fs::read_to_string(place.guards())
        .ok()
        .and_then(|g| serde_json::from_str(&g).ok());
    let _ = std::fs::remove_file(place.guards());
    let changed = copy::changed_from(root, Path::new(&place.work), &copied).unwrap_or_default();
    let transcript = std::fs::metadata(place.transcript())
        .ok()
        .filter(|m| m.len() <= MOST_TRANSCRIPT)
        .and_then(|_| std::fs::read_to_string(place.transcript()).ok())
        .map(|t| runs::read_transcript(&t, skill))
        .unwrap_or_default();
    Some(Read {
        changed,
        transcript,
        guards,
    })
}

/// Takes a run's folder away, once it's read.
pub fn remove(place: &Place) {
    let folder = Path::new(&place.folder);
    if let Err(e) = std::fs::remove_dir_all(folder)
        && folder.exists()
    {
        tracing::warn!(error = %e, run = %place.run, "couldn't take a check's run away");
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use kelve_core::hook::Agent;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    const RUST: &str = "---\nname: rust\ndescription: Use when writing Rust.\n---\n\n# Rust\n\n## How you like it\n\n### Walking directories\n`walkdir` with `max_depth`.\n\n### Never unwrap\nReturn the error.\n";

    /// The folders a test made, taken away as it ends, however it ends: a
    /// runs folder holds bases, builds and cloned caches.
    struct Gone(Vec<PathBuf>);

    impl Drop for Gone {
        fn drop(&mut self) {
            for path in &self.0 {
                std::fs::remove_dir_all(path).ok();
            }
        }
    }

    fn walk(dir: &Path) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else if let Ok(t) = std::fs::read_to_string(&p) {
                out.push((p.display().to_string(), t));
            }
        }
        out
    }

    #[test]
    fn a_pairs_runs_differ_only_by_the_part_in_the_copy_and_see_no_later_work() {
        let repo =
            std::env::temp_dir().join(format!("kelve-runs-repo-{}", uuid::Uuid::now_v7().simple()));
        std::fs::create_dir_all(repo.join(".kelve/skills/rust")).unwrap();
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(repo.join("src/lib.rs"), "pub fn a() {}\n").unwrap();
        // The project's own copy of the skill, part and all.
        std::fs::write(repo.join(".kelve/skills/rust/SKILL.md"), RUST).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "start"]);
        let start = git(&repo, &["rev-parse", "HEAD"]);
        std::fs::write(repo.join("src/lib.rs"), "use walkdir::WalkDir;\n").unwrap();
        git(&repo, &["commit", "-q", "-am", "the answer"]);

        let runs =
            std::env::temp_dir().join(format!("kelve-runs-{}", uuid::Uuid::now_v7().simple()));
        let _gone = Gone(vec![runs.clone(), repo.clone()]);
        let recipe = runs::recipe(Agent::Claude).unwrap();
        let given = Given {
            heading: "Walking directories".into(),
            addition: runs::addition(&recipe, "rust", RUST, "Walking directories").unwrap(),
            home: None,
            push: None,
            agent: Agent::Claude,
        };
        // The commit, exported once, for every run on the task.
        let base = base(&runs, &repo, &start).unwrap();
        assert_eq!(base.name, base_name(&repo, &start));
        assert_eq!(
            super::base(&runs, &repo, &start).unwrap().copied,
            base.copied
        );
        let with = Place::new(&runs.to_string_lossy(), &name());
        let without = Place::new(&runs.to_string_lossy(), &name());
        let sonnet = Some("claude-sonnet-5-5");
        let made = |p: &Place, w: bool, fresh: bool, g: &Given, token: Option<&str>| {
            prepare(
                p,
                &recipe,
                &base,
                "List the folders.",
                g,
                w,
                fresh,
                token,
                sonnet,
            )
            .unwrap()
        };
        made(&with, true, true, &given, None);
        // A token is never written for a run on the person's own agent.
        made(&without, false, true, &given, Some("sk-ant-oat01-a-token"));
        assert!(!Path::new(&without.folder).join(runs::TOKEN_FILE).exists());
        // Each run starts from its own script, inside Claude Code's sandbox,
        // with its settings beside it.
        for p in [&with, &without] {
            let script = std::fs::read_to_string(p.script()).unwrap();
            assert!(
                script.contains(&format!("cd '{}' || exit 1", p.work)),
                "{script}"
            );
            assert!(script.contains("--settings"));
            // Both on the model the check was told.
            assert!(script.contains(" claude '--model=claude-sonnet-5-5' -p "));
            let settings = std::fs::read_to_string(p.settings()).unwrap();
            assert!(settings.contains("\"enabled\": true"));
        }

        let files = |p: &Place| -> Vec<(String, String)> {
            let mut f: Vec<(String, String)> = walk(Path::new(&p.folder))
                .into_iter()
                .map(|(path, t)| (path.replace(&p.folder, ""), t))
                .filter(|(path, _)| path.starts_with("/work/"))
                .collect();
            f.sort();
            f
        };
        let (a, b) = (files(&with), files(&without));
        // The same files, the same text, but the part, in the agent's project
        // skills folder of the run with it. No home in either: both are the
        // person's own agent.
        let only: Vec<&String> = a
            .iter()
            .filter(|f| !b.contains(f))
            .map(|(p, _)| p)
            .collect();
        assert_eq!(
            only,
            ["/work/.claude/skills/rust-walking-directories/SKILL.md"]
        );
        assert!(b.iter().all(|f| a.contains(f)));
        assert!(!apart(&with) && !apart(&without));
        let added = std::fs::read_to_string(format!(
            "{}/.claude/skills/rust-walking-directories/SKILL.md",
            with.work
        ))
        .unwrap();
        assert!(added.contains("### Walking directories"));
        assert!(!added.contains("Never unwrap"));
        // The project's .kelve copy of the skill doesn't carry the part, in either run.
        for p in [&with, &without] {
            let project =
                std::fs::read_to_string(format!("{}/.kelve/skills/rust/SKILL.md", p.work)).unwrap();
            assert!(!project.contains("Walking directories"), "{project}");
            assert!(project.contains("### Never unwrap"));
            // No history, no later work.
            assert!(!Path::new(&p.work).join(".git").exists());
            assert_eq!(
                std::fs::read_to_string(format!("{}/src/lib.rs", p.work)).unwrap(),
                "pub fn a() {}\n"
            );
            assert_eq!(
                std::fs::read_to_string(&p.request).unwrap(),
                "List the folders."
            );
        }
        // Nothing in either run's paths names it but the part's own file.
        for (path, _) in a.iter().chain(&b) {
            assert!(
                !path.contains("with") || path.contains("rust-walking-directories"),
                "{path}"
            );
        }

        // The run with the part walks with walkdir; kelve reads it back, and
        // the part it was given isn't its change.
        std::fs::write(
            format!("{}/src/lib.rs", with.work),
            "pub fn a() {}\npub fn b() { WalkDir::new(\".\").max_depth(2); }\n",
        )
        .unwrap();
        std::fs::write(with.transcript(), "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Skill\",\"input\":{\"skill\":\"rust-walking-directories\"}}]}}\n{\"type\":\"result\",\"usage\":{\"input_tokens\":10,\"output_tokens\":5}}\n").unwrap();
        std::fs::write(with.guards(), "{\"build\":\"passed\",\"tests\":\"passed\"}").unwrap();
        let got = read(&with, &repo, "rust-walking-directories").unwrap();
        assert_eq!(
            got.lines(),
            vec![Line::new(
                "src/lib.rs",
                true,
                "pub fn b() { WalkDir::new(\".\").max_depth(2); }"
            )]
        );
        assert_eq!(got.transcript.loaded, Some(true));
        assert_eq!(got.transcript.tokens, Some(15));
        assert!(!runs::broke(got.guards.as_ref().unwrap()));
        // Collecting it leaves the run as it is.
        made(&with, true, false, &given, None);
        assert_eq!(read(&with, &repo, "rust").unwrap().lines().len(), 1);
        // A run's not signed out while it says nothing of signing in.
        assert!(!signed_out(&with));
        // Prepared afresh, as when its job is taken again, it starts from
        // the commit, whatever an earlier run changed.
        made(&with, true, true, &given, None);
        assert!(read(&with, &repo, "rust").unwrap().lines().is_empty());
        std::fs::write(
            with.transcript(),
            "{\"type\":\"system\"}\n{\"type\":\"result\",\"is_error\":true,\"result\":\"Not logged in · Please run /login\"}\n",
        )
        .unwrap();
        assert!(signed_out(&with));

        // Apart, as a fallback: a temporary home, the same in both runs, with
        // the person's skills as sent, and the token kept for check runs in
        // the run's folder alone, readable only by the person.
        let apart_given = Given {
            home: Some(vec![("rust".into(), "# Rust, as sent\n".into())]),
            ..given.clone()
        };
        made(
            &with,
            true,
            true,
            &apart_given,
            Some("sk-ant-oat01-a-token"),
        );
        made(
            &without,
            false,
            true,
            &apart_given,
            Some("sk-ant-oat01-a-token"),
        );
        for p in [&with, &without] {
            assert!(apart(p));
            assert_eq!(
                std::fs::read_to_string(format!("{}/.claude/skills/rust/SKILL.md", p.home))
                    .unwrap(),
                "# Rust, as sent\n"
            );
            let token = Path::new(&p.folder).join(runs::TOKEN_FILE);
            assert_eq!(
                std::fs::read_to_string(&token).unwrap(),
                "sk-ant-oat01-a-token"
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(
                    std::fs::metadata(&token).unwrap().permissions().mode() & 0o777,
                    0o600
                );
            }
        }
        let (a, b) = (files(&with), files(&without));
        let only: Vec<&String> = a
            .iter()
            .filter(|f| !b.contains(f))
            .map(|(p, _)| p)
            .collect();
        assert_eq!(
            only,
            ["/work/.claude/skills/rust-walking-directories/SKILL.md"]
        );

        // By kelve's hook: nothing added to either copy; beside each, what
        // the hook gives, the same but for the part, and a temporary folder
        // for the hook to keep what it gave in.
        let pushed = runs::Pushed {
            kind: Some("rust".into()),
            text: "kelve: the person's own skills… ### Walking directories".into(),
            records: None,
        };
        let hook_given = Given {
            push: Some(pushed.clone()),
            ..given.clone()
        };
        made(&with, true, true, &hook_given, None);
        made(&without, false, true, &hook_given, None);
        let (a, b) = (files(&with), files(&without));
        assert_eq!(a, b, "the copies are the same");
        let read_pushed = |p: &Place| -> runs::Pushed {
            serde_json::from_str(&std::fs::read_to_string(p.pushed()).unwrap()).unwrap()
        };
        assert_eq!(read_pushed(&with), pushed);
        assert_eq!(
            read_pushed(&without),
            runs::Pushed {
                kind: Some("rust".into()),
                text: String::new(),
                records: None,
            }
        );
        for p in [&with, &without] {
            assert!(Path::new(&p.tmp()).is_dir());
            let script = std::fs::read_to_string(p.script()).unwrap();
            assert!(
                script.contains(&format!("{}='{}'", runs::RUN_VAR, p.folder)),
                "{script}"
            );
        }
        // Apart, kelve's hook is put in the temporary home, in both.
        let apart_hooked = Given {
            home: Some(vec![("rust".into(), "# Rust, as sent\n".into())]),
            ..hook_given.clone()
        };
        made(&with, true, true, &apart_hooked, None);
        made(&without, false, true, &apart_hooked, None);
        for p in [&with, &without] {
            let settings =
                std::fs::read_to_string(format!("{}/.claude/settings.json", p.home)).unwrap();
            assert!(
                kelve_core::hook::installed(Agent::Claude, &settings),
                "{settings}"
            );
        }

        remove(&with);
        assert!(!Path::new(&with.folder).exists());
        assert!(read(&with, &repo, "rust").is_none());
    }

    #[test]
    fn a_run_starts_warm_from_its_bases_build_with_caches_of_its_own() {
        let repo =
            std::env::temp_dir().join(format!("kelve-warm-repo-{}", uuid::Uuid::now_v7().simple()));
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(repo.join("Cargo.toml"), "[package]\nname = \"a\"\n").unwrap();
        std::fs::write(repo.join("src/lib.rs"), "pub fn a() {}\n").unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "start"]);
        let start = git(&repo, &["rev-parse", "HEAD"]);
        let runs =
            std::env::temp_dir().join(format!("kelve-runs-{}", uuid::Uuid::now_v7().simple()));
        // The person's own Cargo, in a folder of the test's: never theirs.
        let cargo = runs.with_extension("cargo");
        let _gone = Gone(vec![runs.clone(), cargo.clone(), repo.clone()]);
        std::fs::create_dir_all(cargo.join("registry/index")).unwrap();
        std::fs::create_dir_all(cargo.join("registry/cache")).unwrap();
        std::fs::write(cargo.join("registry/index/walkdir"), "{}\n").unwrap();
        std::fs::write(cargo.join("registry/cache/walkdir-2.5.0.crate"), "crate").unwrap();
        std::fs::write(cargo.join("config.toml"), "[net]\n").unwrap();
        std::fs::write(cargo.join("credentials.toml"), "token = \"secret\"\n").unwrap();

        let mut base = base(&runs, &repo, &start).unwrap();
        assert!(base.project.rust);
        assert_eq!(base.shared.len(), 1);
        base.shared = vec![(Cache::Cargo, cargo.clone())];
        // The warm build, once, where the system can confine it.
        match confiner() {
            Some(c) => {
                let warm = warm(&base).unwrap().unwrap();
                let script = std::fs::read_to_string(warm.script()).unwrap();
                assert!(script.contains("cargo test --no-run"), "{script}");
                assert!(Path::new(&base.folder).join("build/Cargo.toml").is_file());
                // Pointed at the base's caches; the person's are never written.
                assert!(
                    script.contains(&format!(
                        "export CARGO_HOME='{}/cache/cargo'",
                        base.folder.display()
                    )),
                    "{script}"
                );
                if c == Confiner::Seatbelt {
                    let profile = std::fs::read_to_string(warm.profile()).unwrap();
                    assert!(!profile.contains(&cargo.display().to_string()), "{profile}");
                    assert!(!profile.contains(&format!("(subpath \"{}\")", home_dir().display())));
                }
                // Offered once: not run, the runs start cold.
                assert!(super::warm(&base).unwrap().is_none());
            }
            None => assert!(warm(&base).unwrap().is_none()),
        }
        // As the warm build leaves it.
        std::fs::create_dir_all(base.folder.join("build/target/debug")).unwrap();
        std::fs::write(base.folder.join("build/target/debug/a.rlib"), "built\n").unwrap();
        std::fs::write(
            base.folder.join("warm.json"),
            "{\"warm\":\"passed\",\"seconds\":3}",
        )
        .unwrap();
        assert!(base.warm());

        let recipe = runs::recipe(Agent::Claude).unwrap();
        let given = Given {
            heading: "Walking directories".into(),
            addition: runs::addition(&recipe, "rust", RUST, "Walking directories").unwrap(),
            home: None,
            push: None,
            agent: Agent::Claude,
        };
        let place = Place::new(&runs.to_string_lossy(), &name());
        let setting = prepare(
            &place, &recipe, &base, "Walk.", &given, false, true, None, None,
        )
        .unwrap();
        // On the model the agent uses itself: its script names none.
        assert_eq!(setting.model, None);
        assert_eq!(setting.warm, ["target"]);
        assert_eq!(setting.caches, [Cache::Cargo]);
        assert_eq!(
            setting.commands,
            ["cargo check", "cargo test", "sh .kelve-guards.sh"]
        );
        let work = Path::new(&place.work);
        assert_eq!(
            std::fs::read_to_string(work.join("target/debug/a.rlib")).unwrap(),
            "built\n"
        );
        // The base's registry, a clone, and Cargo's settings, never its
        // credentials.
        let own = base.folder.join("cache/cargo");
        assert_eq!(
            setting.cache,
            Some(base.folder.join("cache").display().to_string())
        );
        assert!(own.join("registry/index/walkdir").is_file());
        assert!(own.join("registry/cache/walkdir-2.5.0.crate").is_file());
        assert!(own.join("config.toml").is_file());
        assert!(!own.join("credentials.toml").exists());
        let script = std::fs::read_to_string(place.script()).unwrap();
        assert!(script.contains(&format!("export CARGO_HOME='{}'", own.display())));
        // What the run builds is its own: the base's build is as it was.
        std::fs::write(work.join("target/debug/a.rlib"), "rebuilt\n").unwrap();
        std::fs::write(own.join("registry/index/walkdir"), "changed\n").unwrap();
        assert_eq!(
            std::fs::read_to_string(base.folder.join("build/target/debug/a.rlib")).unwrap(),
            "built\n"
        );
        assert_eq!(
            std::fs::read_to_string(cargo.join("registry/index/walkdir")).unwrap(),
            "{}\n"
        );
        // The warm build's output is never the run's change.
        std::fs::write(work.join("src/lib.rs"), "pub fn a() {}\npub fn b() {}\n").unwrap();
        let got = read(&place, &repo, "").unwrap();
        assert_eq!(
            got.lines(),
            vec![Line::new("src/lib.rs", true, "pub fn b() {}")]
        );
        // Collecting it gives what it was set up with.
        assert_eq!(
            prepare(
                &place, &recipe, &base, "Walk.", &given, false, false, None, None
            )
            .unwrap(),
            setting
        );

        // Its last step, the project's own build and tests, by kelve's
        // script in the copy, the same in both runs: asked for after the
        // request, and allowed where an allow-list holds the run.
        assert!(work.join(sandbox::GUARDS_SCRIPT).is_file());
        assert_eq!(
            std::fs::read_to_string(&place.request).unwrap(),
            format!("Walk.\n\n{}\n", sandbox::LAST_STEP)
        );
        // What it writes is read, and never the run's change.
        std::fs::write(
            work.join(sandbox::GUARDS),
            "{\"build\":\"passed\",\"tests\":\"failed\"}\n",
        )
        .unwrap();
        let got = read(&place, &repo, "").unwrap();
        assert!(runs::broke(got.guards.as_ref().unwrap()));
        assert_eq!(got.lines().len(), 1);
        assert!(!work.join(sandbox::GUARDS).exists());

        // Bases no run has used lately go, the one in use stays.
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        for n in 0..4 {
            let b = runs.join(format!("b-old{n}"));
            std::fs::create_dir_all(&b).unwrap();
            std::fs::File::create(b.join("used"))
                .unwrap()
                .set_modified(long_ago + std::time::Duration::from_secs(n))
                .unwrap();
        }
        // One used a moment ago stays, whatever the count: a run may be on it.
        std::fs::create_dir_all(runs.join("b-now")).unwrap();
        std::fs::write(runs.join("b-now/used"), "").unwrap();
        sweep(&runs, std::slice::from_ref(&base.name));
        let left: Vec<String> = std::fs::read_dir(&runs)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("b-"))
            .collect();
        assert!(left.contains(&base.name), "{left:?}");
        assert!(left.contains(&"b-now".to_string()), "{left:?}");
        assert!(left.contains(&"b-old3".to_string()), "{left:?}");
        assert_eq!(left.len(), 3, "{left:?}");
    }

    #[test]
    fn a_runs_last_step_runs_the_projects_tests_and_says_how_they_went() {
        let dir = std::env::temp_dir().join(format!("kelve-guards-{}", name()));
        let _gone = Gone(vec![dir.clone()]);
        std::fs::create_dir_all(&dir).unwrap();
        // A project whose tests fail: `false test`.
        let pkg = r#"{"scripts":{"test":"vitest run"}}"#;
        let mut fails = Project::of(&["package.json"], Some(pkg));
        fails.node = Some("false");
        let text = sandbox::guards_script(&fails).unwrap();
        std::fs::write(dir.join(sandbox::GUARDS_SCRIPT), text).unwrap();
        let ran = std::process::Command::new("sh")
            .arg(sandbox::GUARDS_SCRIPT)
            .current_dir(&dir)
            .status()
            .unwrap();
        assert!(ran.success());
        assert_eq!(
            std::fs::read_to_string(dir.join(sandbox::GUARDS)).unwrap(),
            "{\"build\":\"none\",\"tests\":\"failed\"}\n"
        );
        assert!(!dir.join(".kelve-tests.log").exists());
    }

    #[test]
    fn a_copy_of_the_part_in_the_agents_own_skills_is_found_and_kelves_held_copy_isnt() {
        let base =
            std::env::temp_dir().join(format!("kelve-own-{}", uuid::Uuid::now_v7().simple()));
        let _gone = Gone(vec![base.clone()]);
        let (home, claude) = (base.join("home"), base.join("claude"));
        let recipe = runs::recipe(Agent::Claude).unwrap();
        let folders = personal(&recipe, &home, &claude);
        assert_eq!(folders, [claude.join("skills")]);
        let codex = personal(&runs::recipe(Agent::Copilot).unwrap(), &home, &claude);
        assert!(codex.contains(&home.join(".claude/skills")), "{codex:?}");
        assert_eq!(own_copy(&folders, "Walking directories"), None);
        // kelve's copy as sent, without the part: nothing found.
        std::fs::create_dir_all(claude.join("skills/rust")).unwrap();
        std::fs::write(
            claude.join("skills/rust/SKILL.md"),
            kelve_core::skills::compare::without_part(RUST, "Walking directories").unwrap(),
        )
        .unwrap();
        assert_eq!(own_copy(&folders, "Walking directories"), None);
        // The agent's own skill with the part in it: found.
        std::fs::create_dir_all(claude.join("skills/mine")).unwrap();
        std::fs::write(claude.join("skills/mine/SKILL.md"), RUST).unwrap();
        assert_eq!(
            own_copy(&folders, "walking directories"),
            Some(claude.join("skills/mine/SKILL.md"))
        );
    }

    #[test]
    fn a_store_in_the_temporary_folder_keeps_its_runs_with_it_and_any_other_apart() {
        // A test's, the end-to-end tests': gone with their data.
        let data = std::env::temp_dir().join("kelve-test-of-runs");
        assert_eq!(dir_for(&data), data.join("runs"));
        // The person's: in the temporary folder, named for their data, where
        // no instruction file above can reach a run.
        let theirs = dir_for(Path::new("/home/sam/.config/kelve"));
        assert_eq!(theirs.parent(), Some(std::env::temp_dir().as_path()));
        let name = theirs.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.starts_with("kelve-runs-") && name.len() == 21,
            "{name}"
        );
        assert_eq!(theirs, dir_for(Path::new("/home/sam/.config/kelve")));
        // Everything in a runs folder goes when it's cleared.
        let runs = std::env::temp_dir().join(format!("kelve-runs-{}", name_suffix()));
        let _gone = Gone(vec![runs.clone()]);
        std::fs::create_dir_all(runs.join("b-1/cache/cargo")).unwrap();
        std::fs::create_dir_all(runs.join("r-1/work")).unwrap();
        clear(&runs);
        assert!(!runs.exists());
        clear(&runs);
    }
}
