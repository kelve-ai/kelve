//! The person's skills in each agent's own skills folder, so they work where
//! kelve isn't running and in any agent that reads skills. It's on for a new
//! install: `kelve setup` asks as it connects an agent, and anything else that
//! connects one gets the links as kelve next starts or next changes a skill,
//! until the person says no, in setup or in settings. Each skill folder is
//! linked, not copied, so an edit is everywhere at once; kelve keeps the links
//! in step as skills come and go, and touches nothing in those folders that
//! isn't its own link. A skill with parts not sent to the agent, as one
//! being checked (`skill_checks::held`) or one that changed nothing twice
//! (`skill_checks::sent`), is linked to a copy as it's sent instead, in
//! `.sent` in kelve's skills folder, so an agent reading its folder never
//! reads what the hook and the `skills` tool leave out.
//!
//! Where each agent reads personal skills, from its docs (November 2026):
//! - Claude Code: `~/.claude/skills/<name>/SKILL.md` (its own folder,
//!   which may be elsewhere), following links;
//! - Codex: `~/.agents/skills`, following links;
//! - Gemini CLI: `~/.gemini/skills` (it reads `~/.agents/skills` too);
//! - Cursor: `~/.cursor/skills` (it reads Claude Code's and Codex's too).
//!
//! The others kelve connects to have no skills folder kelve knows of.

use std::io;
use std::path::{Path, PathBuf};

use kelve_core::hook::Agent;

use crate::skills_home;
use crate::state::Shared;

/// The file in kelve's own skills folder naming the agents whose skills
/// folders the person said yes to, one a line. Empty, they said no. Not
/// there, they've said nothing yet, and the setting stands.
const LINKED: &str = ".linked";

/// Where an agent reads the person's own skills, when it has such a folder.
pub fn folder(agent: Agent, home: &Path, claude: &Path) -> Option<PathBuf> {
    match agent {
        Agent::Claude => Some(claude.join("skills")),
        Agent::Codex => Some(home.join(".agents").join("skills")),
        Agent::Gemini => Some(home.join(".gemini").join("skills")),
        Agent::Cursor => Some(home.join(".cursor").join("skills")),
        _ => None,
    }
}

/// The agents the person said yes to.
pub fn linked(skills: &Path) -> Vec<Agent> {
    std::fs::read_to_string(skills.join(LINKED))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| Agent::parse(l.trim()))
        .collect()
}

/// Whether the person has said: yes to an agent's folder, or no to them
/// all. None until they do.
fn said(skills: &Path) -> Option<bool> {
    skills
        .join(LINKED)
        .is_file()
        .then(|| !linked(skills).is_empty())
}

fn set_linked(skills: &Path, agents: &[Agent]) -> io::Result<()> {
    std::fs::create_dir_all(skills)?;
    let text: String = agents.iter().map(|a| format!("{}\n", a.name())).collect();
    std::fs::write(skills.join(LINKED), text)
}

/// Whether `entry` is kelve's own link: one into kelve's skills folder.
fn ours(entry: &Path, skills: &Path) -> bool {
    std::fs::read_link(entry).is_ok_and(|to| to.starts_with(skills))
}

/// The folder in kelve's skills folder that holds skills as they're sent,
/// when they're sent without some of their parts.
const SENT: &str = ".sent";

/// Where an agent's link to a skill leads: its copy as it's sent, when it
/// has one, else the skill itself.
fn target(skills: &Path, found: &skills_home::Found) -> PathBuf {
    let sent = skills.join(SENT).join(&found.name);
    if sent.join(skills_home::FILE).is_file() {
        sent
    } else {
        found.dir.clone()
    }
}

/// Keeps a skill's copy as it's sent to the agent: with `text`, its
/// `SKILL.md` as sent, beside links to the skill's other files; with none,
/// as when every part is sent, no copy.
pub fn write_sent(skills: &Path, name: &str, text: Option<&str>) -> io::Result<()> {
    let at = skills.join(SENT).join(name);
    let Some(text) = text else {
        return match std::fs::remove_dir_all(&at) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    };
    std::fs::create_dir_all(&at)?;
    let file = at.join(skills_home::FILE);
    if std::fs::read_to_string(&file).ok().as_deref() != Some(text) {
        std::fs::write(&file, text)?;
    }
    if let Ok(entries) = std::fs::read_dir(skills.join(name)) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let into = at.join(&name);
            if name == skills_home::FILE || into.symlink_metadata().is_ok() {
                continue;
            }
            symlink(&entry.path(), &into)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn symlink(to: &Path, at: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(to, at)
}

/// A symbolic link needs Developer Mode on Windows; without it, a directory
/// junction, which any account may make and which Windows and the agents
/// follow the same way.
#[cfg(windows)]
fn symlink(to: &Path, at: &Path) -> io::Result<()> {
    match std::os::windows::fs::symlink_dir(to, at) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(1314) => {
            // ERROR_PRIVILEGE_NOT_HELD: a junction instead, made as `mklink /J` makes one.
            let made = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(at)
                .arg(to)
                .output()?;
            if made.status.success() {
                Ok(())
            } else {
                Err(io::Error::other(format!(
                    "couldn't make a link or a junction: {}",
                    String::from_utf8_lossy(&made.stderr).trim()
                )))
            }
        }
        Err(e) => Err(e),
    }
}

#[cfg(not(any(unix, windows)))]
fn symlink(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::other("links aren't made here"))
}

/// Puts a link to each of the person's skills in an agent's folder, takes
/// out its links to skills that are gone, and leaves everything else as it
/// was. The names it links, and the names it couldn't, because the agent
/// has a skill of its own by that name.
fn in_step(skills: &Path, to: &Path) -> io::Result<(Vec<String>, Vec<String>)> {
    std::fs::create_dir_all(to)?;
    let mut clashes = Vec::new();
    let mut linked = Vec::new();
    for found in skills_home::list(skills)? {
        let at = to.join(&found.name);
        let want = target(skills, &found);
        if ours(&at, skills) {
            // Led to the skill or its copy as sent, whichever it is now.
            if std::fs::read_link(&at).ok().as_deref() != Some(want.as_path()) {
                remove_link(&at)?;
                symlink(&want, &at)?;
            }
            linked.push(found.name);
            continue;
        }
        if at.symlink_metadata().is_ok() {
            clashes.push(found.name);
            continue;
        }
        symlink(&want, &at)?;
        linked.push(found.name);
    }
    for entry in std::fs::read_dir(to)? {
        let path = entry?.path();
        if ours(&path, skills) && !path.join(skills_home::FILE).is_file() {
            remove_link(&path)?;
        }
    }
    Ok((linked, clashes))
}

#[cfg(windows)]
fn remove_link(path: &Path) -> io::Result<()> {
    std::fs::remove_dir(path)
}

#[cfg(not(windows))]
fn remove_link(path: &Path) -> io::Result<()> {
    std::fs::remove_file(path)
}

/// Links the person's skills into an agent's skills folder, and keeps them
/// in step from now on: what was done, in a sentence, or why not.
pub fn link(agent: Agent, home: &Path, claude: &Path, skills: &Path) -> Result<String, String> {
    let Some(to) = folder(agent, home, claude) else {
        return Err(format!(
            "{} has no skills folder kelve knows of, so your skills reach it through kelve's hook and its skills tool.",
            agent.shown()
        ));
    };
    let cant = |e: io::Error| {
        format!(
            "kelve couldn't link your skills into {}: {e}. Check you can write there, and try again.",
            crate::reader::shown(&to)
        )
    };
    std::fs::create_dir_all(skills).map_err(cant)?;
    let (names, clashes) = in_step(skills, &to).map_err(cant)?;
    let mut agents = linked(skills);
    if !agents.contains(&agent) {
        agents.push(agent);
    }
    set_linked(skills, &agents).map_err(cant)?;
    // Each by name, so what was linked where is plain, even to someone
    // reading what their agent ran.
    let mut said = format!(
        "Your skills are in {}’s skills folder, {}: {} now, and each new one as kelve makes it.",
        agent.shown(),
        crate::reader::shown(&to),
        named(&names)
    );
    if !clashes.is_empty() {
        said.push_str(&format!(
            " It has skills of its own called {}, so kelve left those as they are.",
            clashes.join(", ")
        ));
    }
    Ok(said)
}

/// Skills by name, as a sentence counts them: "rust", "rust and docs", "rust,
/// docs and 3 more"; "none" with none.
fn named(names: &[String]) -> String {
    const SHOWN: usize = 6;
    match names {
        [] => "none".into(),
        [one] => one.clone(),
        _ if names.len() <= SHOWN => format!(
            "{} and {}",
            names[..names.len() - 1].join(", "),
            names[names.len() - 1]
        ),
        _ => format!(
            "{} and {} more",
            names[..SHOWN].join(", "),
            names.len() - SHOWN
        ),
    }
}

/// Takes kelve's links out of an agent's skills folder, and stops keeping
/// them in step: what was done, in a sentence.
pub fn unlink(agent: Agent, home: &Path, claude: &Path, skills: &Path) -> Result<String, String> {
    let Some(to) = folder(agent, home, claude) else {
        return Ok(String::new());
    };
    let mut gone = 0;
    if let Ok(entries) = std::fs::read_dir(&to) {
        for entry in entries.flatten() {
            let path = entry.path();
            if ours(&path, skills) {
                remove_link(&path).map_err(|e| {
                    format!(
                        "kelve couldn't take its links out of {}: {e}.",
                        crate::reader::shown(&to)
                    )
                })?;
                gone += 1;
            }
        }
    }
    let agents: Vec<Agent> = linked(skills).into_iter().filter(|a| *a != agent).collect();
    set_linked(skills, &agents).map_err(|e| format!("kelve couldn't change {LINKED}: {e}."))?;
    Ok(if gone == 0 {
        String::new()
    } else {
        format!(
            "Took your skills out of {}’s skills folder: {gone} {}. The skills themselves stay in {}.",
            agent.shown(),
            if gone == 1 { "link" } else { "links" },
            crate::reader::shown(skills)
        )
    })
}

/// The person turned "skills in each agent's own folder" on or off in
/// settings: linked into each agent whose hook kelve has, or taken out of
/// every one. What couldn't be done, logged.
pub fn follow_setting(app: &Shared, on: bool) {
    let (home, claude, skills) = (
        &app.config.agents_home,
        &app.config.claude_dir,
        &app.config.skills_dir,
    );
    let agents: Vec<Agent> = if on {
        Agent::ALL
            .into_iter()
            .filter(|a| folder(*a, home, claude).is_some())
            .filter(|a| crate::hooks::installed(*a, home, claude))
            .collect()
    } else {
        linked(skills)
    };
    for agent in agents {
        let done = if on {
            link(agent, home, claude, skills)
        } else {
            unlink(agent, home, claude, skills)
        };
        if let Err(e) = done {
            tracing::warn!(agent = agent.name(), error = %e, "couldn't change the skills links");
        }
    }
    // Turned on with no agent to link yet: a no from before no longer stands.
    if on
        && linked(skills).is_empty()
        && let Err(e) = std::fs::remove_file(skills.join(LINKED))
        && e.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(error = %e, "couldn't change the skills links");
    }
}

/// The setting as the person last said: on when setup linked an agent's
/// folder, off when they said no or took them all out. If they've said
/// nothing yet, it stands.
pub async fn sync_setting(app: &Shared) {
    let Some(on) = said(&app.config.skills_dir) else {
        return;
    };
    if app.settings().skills_folder == on {
        return;
    }
    let kept = app
        .update_settings(|s| {
            s.skills_folder = on;
            Ok(())
        })
        .await;
    if let Err(e) = kept {
        tracing::warn!(error = %e.message, "couldn't keep whether skills are linked");
    }
}

/// One at a time: a check starting, its runs being prepared and kelve's
/// look at what's held back can come together, and two never relink one
/// skill at once.
static IN_STEP: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Keeps each of the person's skills' copies as sent in step with what's
/// sent of it now, then the links: what changed a part's being sent, a
/// check or an edit, changes what an agent reads in its folder too.
pub async fn sent_in_step(app: &Shared) {
    let _one = IN_STEP.lock().await;
    let skills = &app.config.skills_dir;
    for s in super::files::all(app, None) {
        let sent = match app.db.acquire().await {
            Ok(mut conn) => super::deliver::as_sent(&mut conn, &s).await,
            Err(e) => Err(e.into()),
        };
        let done = match sent {
            Ok(text) => write_sent(skills, &s.name, (text != s.text).then_some(text.as_str())),
            Err(e) => {
                tracing::warn!(skill = %s.name, error = %e.message, "couldn't read what's sent of a skill");
                continue;
            }
        };
        if let Err(e) = done {
            tracing::warn!(skill = %s.name, error = %e, "couldn't keep a skill's copy as it's sent");
        }
    }
    keep_in_step(app);
}

/// Keeps the links in each agent's folder the person said yes to in step
/// with their skills: new skills linked, gone ones taken out. With the
/// setting on and nothing said yet, that's each agent with kelve's hook.
pub fn keep_in_step(app: &Shared) {
    let skills = &app.config.skills_dir;
    if app.settings().skills_folder && said(skills).is_none() {
        follow_setting(app, true);
    }
    for agent in linked(skills) {
        let Some(to) = folder(agent, &app.config.agents_home, &app.config.claude_dir) else {
            continue;
        };
        if let Err(e) = in_step(skills, &to) {
            tracing::warn!(agent = agent.name(), error = %e, "couldn't keep the skills links in step");
        }
    }
}

#[cfg(test)]
mod names {
    use super::named;

    #[test]
    fn skills_are_named_as_a_sentence_counts_them() {
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(named(&names(&[])), "none");
        assert_eq!(named(&names(&["rust"])), "rust");
        assert_eq!(named(&names(&["rust", "docs"])), "rust and docs");
        assert_eq!(named(&names(&["a", "b", "c"])), "a, b and c");
        assert_eq!(
            named(&names(&["a", "b", "c", "d", "e", "f", "g", "h"])),
            "a, b, c, d, e, f and 2 more"
        );
    }
}

#[cfg(all(test, unix))]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn skills_are_linked_kept_in_step_and_taken_out_leaving_the_agents_own() {
        let base = std::env::temp_dir().join(format!("kelve-links-{}", crate::crypto::token()));
        let (home, claude, skills) = (base.join("home"), base.join("claude"), base.join("skills"));
        skills_home::write(&skills, "rust", "---\nname: rust\n---\n").unwrap();
        // Claude has a skill of its own called rust.
        std::fs::create_dir_all(claude.join("skills/docs")).unwrap();
        skills_home::write(&skills, "docs", "---\nname: docs\n---\n").unwrap();
        let said = link(Agent::Claude, &home, &claude, &skills).unwrap();
        // What was linked, by name, and where.
        assert!(said.contains("claude/skills: rust now"), "{said}");
        assert!(said.contains("called docs"), "{said}");
        assert!(claude.join("skills/rust/SKILL.md").is_file());
        assert_eq!(linked(&skills), vec![Agent::Claude]);
        // A new skill is linked; a gone one's link goes.
        skills_home::write(&skills, "words", "---\nname: words\n---\n").unwrap();
        std::fs::remove_dir_all(skills.join("rust")).unwrap();
        in_step(&skills, &claude.join("skills")).unwrap();
        assert!(claude.join("skills/words/SKILL.md").is_file());
        assert!(claude.join("skills/rust").symlink_metadata().is_err());
        // A skill with a part no longer sent is linked to its copy as sent.
        write_sent(
            &skills,
            "words",
            Some("---\nname: words\n---\n\nAs sent.\n"),
        )
        .unwrap();
        in_step(&skills, &claude.join("skills")).unwrap();
        assert!(
            std::fs::read_to_string(claude.join("skills/words/SKILL.md"))
                .unwrap()
                .contains("As sent.")
        );
        write_sent(&skills, "words", None).unwrap();
        in_step(&skills, &claude.join("skills")).unwrap();
        assert!(
            !std::fs::read_to_string(claude.join("skills/words/SKILL.md"))
                .unwrap()
                .contains("As sent.")
        );
        assert!(
            skills_home::list(&skills)
                .unwrap()
                .iter()
                .all(|f| f.name != SENT)
        );
        let said = unlink(Agent::Claude, &home, &claude, &skills).unwrap();
        assert!(said.contains("1 link."), "{said}");
        assert!(claude.join("skills/docs").is_dir(), "the agent's own stays");
        assert!(linked(&skills).is_empty());
        assert!(
            folder(Agent::Codex, &home, &claude)
                .unwrap()
                .ends_with(".agents/skills")
        );
        std::fs::remove_dir_all(&base).ok();
    }
}
