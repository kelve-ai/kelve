//! What an older kelve put in each agent for skills, taken out: its links
//! to the person's skills in each agent's own skills folder, and the file
//! that named those agents. Only kelve's own links go: a link the person
//! made, or anything else in those folders, stays, and so do the skills.
//! `kelve setup` and `kelve setup --remove` call it (`cli::skills_setup`);
//! `/kelve-jobs` is taken out with the hook (`hooks::take_out_command`).

use std::io;
use std::path::{Path, PathBuf};

use kelve_core::hook::Agent;

/// The file in kelve's own skills folder an older kelve named the agents
/// in whose skills folders it linked the person's skills.
const LINKED: &str = ".linked";

/// Where an agent reads the person's own skills, when it has such a folder.
fn folder(agent: Agent, home: &Path, claude: &Path) -> Option<PathBuf> {
    match agent {
        Agent::Claude => Some(claude.join("skills")),
        Agent::Codex => Some(home.join(".agents").join("skills")),
        Agent::Gemini => Some(home.join(".gemini").join("skills")),
        Agent::Cursor => Some(home.join(".cursor").join("skills")),
        _ => None,
    }
}

/// Whether `entry` is kelve's own link: one into kelve's skills folder.
fn ours(entry: &Path, skills: &Path) -> bool {
    std::fs::read_link(entry).is_ok_and(|to| to.starts_with(skills))
}

/// A link to a folder, taken out: on Windows a junction or a directory
/// link goes as a folder does.
#[cfg(windows)]
fn remove_link(path: &Path) -> io::Result<()> {
    std::fs::remove_dir(path)
}

#[cfg(not(windows))]
fn remove_link(path: &Path) -> io::Result<()> {
    std::fs::remove_file(path)
}

/// Takes kelve's links out of an agent's skills folder: how many went, or
/// why it couldn't, in a sentence. The file naming the agents goes once
/// none is left in it.
pub fn take_out_links(
    agent: Agent,
    home: &Path,
    claude: &Path,
    skills: &Path,
) -> Result<usize, String> {
    let Some(to) = folder(agent, home, claude) else {
        return Ok(0);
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
    let named = skills.join(LINKED);
    if let Ok(text) = std::fs::read_to_string(&named) {
        let left: String = text
            .lines()
            .filter(|l| Agent::parse(l.trim()) != Some(agent))
            .map(|l| format!("{l}\n"))
            .collect();
        let done = if left.trim().is_empty() {
            std::fs::remove_file(&named)
        } else {
            std::fs::write(&named, left)
        };
        done.map_err(|e| format!("kelve couldn't change {LINKED}: {e}."))?;
    }
    Ok(gone)
}

#[cfg(all(test, unix))]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn only_kelves_links_go() {
        let home =
            std::env::temp_dir().join(format!("kelve-older-{}", uuid::Uuid::now_v7().simple()));
        let (claude, skills) = (home.join(".claude"), home.join("skills"));
        std::fs::create_dir_all(skills.join("rust")).unwrap();
        std::fs::create_dir_all(claude.join("skills/theirs")).unwrap();
        std::fs::create_dir_all(home.join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(skills.join("rust"), claude.join("skills/rust")).unwrap();
        std::os::unix::fs::symlink(home.join("elsewhere"), claude.join("skills/mine")).unwrap();
        std::fs::write(skills.join(LINKED), "claude\n").unwrap();
        assert_eq!(
            take_out_links(Agent::Claude, &home, &claude, &skills).unwrap(),
            1
        );
        assert!(!claude.join("skills/rust").exists());
        assert!(claude.join("skills/theirs").is_dir());
        assert!(claude.join("skills/mine").exists());
        assert!(skills.join("rust").is_dir(), "the skill stays");
        assert!(!skills.join(LINKED).exists());
        assert_eq!(
            take_out_links(Agent::Claude, &home, &claude, &skills).unwrap(),
            0
        );
        std::fs::remove_dir_all(&home).unwrap();
    }
}
