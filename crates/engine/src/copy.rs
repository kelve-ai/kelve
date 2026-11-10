//! A check's run copy: the files of the commit a past task started from,
//! written into a folder of kelve's own, read from git's own objects, with no
//! history, remotes or later work; and, once the run is done, what it changed
//! there, read back against what was written. Nothing is run: no git, no
//! hooks, no filters.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use gix::bstr::ByteSlice;
use gix::objs::tree::EntryKind;

use crate::git::{GitError, LineKind, blob_id, hunks};
use crate::read::text_of;
use crate::walk::walk_within_skipping;

/// The most files a copy takes, and the most bytes in all.
pub const MOST_FILES: usize = 100_000;
pub const MOST_BYTES: u64 = 2_000_000_000;

/// What to do with a file as it's copied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Write it as it is.
    Keep,
    /// Leave it out.
    Drop,
    /// Write this instead.
    Write(Vec<u8>),
}

/// What a copy holds: each file written, by path, with the blob id of what
/// was written, and the text of any file written other than as it was, so
/// what a run changed can be read against it.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Copied {
    pub files: BTreeMap<String, String>,
    pub written: BTreeMap<String, String>,
    /// Folders at the copy's root cloned in from a warm build (`target`,
    /// `node_modules`, `.venv`): what the run starts from, never its change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warm: Vec<String>,
}

/// Writes the files at `commit` in the repository `repo_dir` is in into
/// `dest`, which must not exist yet, each as `edit` says: no `.git`, so no
/// history at all. Links and submodules are left out.
pub fn export(
    repo_dir: &Path,
    commit: &str,
    dest: &Path,
    edit: &dyn Fn(&str, &[u8]) -> Edit,
) -> Result<Copied, GitError> {
    let repo = gix::open_opts(
        crate::git::root_of(repo_dir).ok_or(GitError::NotARepo)?,
        gix::open::Options::isolated(),
    )
    .map_err(|_| GitError::NotARepo)?;
    let tree = repo
        .rev_parse_single(commit)
        .map_err(|_| GitError::Unknown(commit.to_string()))?
        .object()
        .map_err(|e| GitError::Read(e.to_string()))?
        .peel_to_tree()
        .map_err(|_| GitError::Unknown(commit.to_string()))?;
    let mut recorder = gix::traverse::tree::Recorder::default();
    tree.traverse()
        .breadthfirst(&mut recorder)
        .map_err(|e| GitError::Read(e.to_string()))?;
    std::fs::create_dir(dest).map_err(|e| GitError::Read(e.to_string()))?;
    let mut copied = Copied::default();
    let mut bytes = 0u64;
    for entry in recorder.records {
        let exec = match entry.mode.kind() {
            EntryKind::Blob => false,
            EntryKind::BlobExecutable => true,
            _ => continue,
        };
        let path = entry.filepath.to_str_lossy().into_owned();
        // Only plain relative paths: nothing may land outside the copy.
        if path
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == "..")
            || path.starts_with(".git/")
        {
            continue;
        }
        if copied.files.len() >= MOST_FILES || bytes > MOST_BYTES {
            return Err(GitError::Read(
                "the project is too big to copy for a check".into(),
            ));
        }
        let data = repo
            .find_object(entry.oid)
            .map_err(|e| GitError::Read(e.to_string()))?
            .data
            .clone();
        let data = match edit(&path, &data) {
            Edit::Keep => data,
            Edit::Drop => continue,
            Edit::Write(new) => {
                copied
                    .written
                    .insert(path.clone(), String::from_utf8_lossy(&new).into_owned());
                new
            }
        };
        bytes += data.len() as u64;
        let at = dest.join(&path);
        if let Some(parent) = at.parent() {
            std::fs::create_dir_all(parent).map_err(|e| GitError::Read(e.to_string()))?;
        }
        std::fs::write(&at, &data).map_err(|e| GitError::Read(e.to_string()))?;
        #[cfg(unix)]
        if exec {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755));
        }
        #[cfg(not(unix))]
        let _ = exec;
        if let Some(id) = blob_id(&data) {
            copied.files.insert(path, id);
        }
    }
    Ok(copied)
}

/// Adds a file to a copy, or adds `text` to the end of the one there when
/// `append`, as kelve writes it before the run: kept as written, so it's
/// never read as the run's change. Only a plain relative path.
pub fn add(
    dest: &Path,
    copied: &mut Copied,
    path: &str,
    text: &str,
    append: bool,
) -> std::io::Result<()> {
    if path
        .split('/')
        .any(|p| p.is_empty() || p == "." || p == "..")
    {
        return Err(std::io::Error::other("not a plain relative path"));
    }
    let at = dest.join(path);
    let text = match std::fs::read_to_string(&at) {
        Ok(there) if append && !there.trim().is_empty() => {
            format!("{}\n\n{text}", there.trim_end())
        }
        _ => text.to_string(),
    };
    if let Some(parent) = at.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&at, &text)?;
    if let Some(id) = blob_id(text.as_bytes()) {
        copied.files.insert(path.to_string(), id);
    }
    copied.written.insert(path.to_string(), text);
    Ok(())
}

/// One file a run changed: its path, and the lines it took out and added,
/// in order, `true` for added.
pub type Changed = (String, Vec<(bool, String)>);

/// What a run changed in its copy, against what was written there: files
/// added, changed and taken out, read as text with secrets masked, as git
/// would see them (`.gitignore` kept to, `.git` left out). `old` gives a
/// file's text as it was written, by its blob id.
pub fn changed(
    dest: &Path,
    copied: &Copied,
    old: &dyn Fn(&str, &str) -> Option<String>,
) -> Result<Vec<Changed>, crate::Error> {
    let walked = walk_within_skipping(dest, MOST_FILES, Duration::from_secs(60), &copied.warm)?;
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    let before = |path: &str| -> String {
        copied
            .written
            .get(path)
            .cloned()
            .or_else(|| copied.files.get(path).and_then(|id| old(path, id)))
            .unwrap_or_default()
    };
    for f in walked.files {
        seen.insert(f.rel.clone());
        if f.skip.is_some() {
            continue;
        }
        let Ok(bytes) = std::fs::read(dest.join(&f.rel)) else {
            continue;
        };
        if copied.files.get(&f.rel) == blob_id(&bytes).as_ref() {
            continue;
        }
        let Ok(now) = text_of(&f.rel, &bytes) else {
            continue;
        };
        out.push((f.rel.clone(), lines(&before(&f.rel), &now)));
    }
    for path in copied.files.keys() {
        if !seen.contains(path) && !dest.join(path).exists() {
            out.push((path.clone(), lines(&before(path), "")));
        }
    }
    out.retain(|(_, l)| !l.is_empty());
    Ok(out)
}

/// What a run changed in its copy, against what was written there from the
/// repository `repo_dir` is in: `changed`, with each file's text as it was
/// read from that repository's objects, secrets masked.
pub fn changed_from(
    repo_dir: &Path,
    dest: &Path,
    copied: &Copied,
) -> Result<Vec<Changed>, crate::Error> {
    let repo = crate::git::root_of(repo_dir)
        .and_then(|r| gix::open_opts(r, gix::open::Options::isolated()).ok());
    changed(dest, copied, &|path, id| {
        let repo = repo.as_ref()?;
        let id = gix::ObjectId::from_hex(id.as_bytes()).ok()?;
        let data = repo.find_object(id).ok()?.data.clone();
        text_of(path, &data).ok()
    })
}

fn lines(old: &str, new: &str) -> Vec<(bool, String)> {
    hunks(old, new)
        .0
        .into_iter()
        .flat_map(|h| h.lines)
        .filter_map(|l| match l.kind {
            LineKind::Added => Some((true, l.text)),
            LineKind::Removed => Some((false, l.text)),
            LineKind::Context => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]
    use super::*;
    use crate::tests::folder;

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
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[test]
    fn a_copy_is_the_start_commit_alone_with_no_history_and_what_it_changed_is_read_back() {
        let repo = folder(&[
            ("src/lib.rs", "pub fn a() {}\n"),
            (".kelve/skills/rust/SKILL.md", "### Walking\nUse walkdir.\n"),
            ("old.txt", "gone soon\n"),
        ]);
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "start"]);
        let start = git(&repo, &["rev-parse", "HEAD"]);
        // Later work, the answer: never in the copy.
        std::fs::write(repo.join("src/lib.rs"), "pub fn a() { walk() }\n").unwrap();
        std::fs::write(repo.join("later.rs"), "the answer\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "later"]);

        let dest =
            std::env::temp_dir().join(format!("kelve-copy-{}", uuid::Uuid::now_v7().simple()));
        let copied = export(&repo, &start, &dest, &|path, _| {
            if path.ends_with("SKILL.md") {
                Edit::Write(b"### Other\nKept.\n".to_vec())
            } else {
                Edit::Keep
            }
        })
        .unwrap();
        assert!(!dest.join(".git").exists(), "no history");
        assert!(!dest.join("later.rs").exists(), "no later work");
        assert_eq!(
            std::fs::read_to_string(dest.join("src/lib.rs")).unwrap(),
            "pub fn a() {}\n"
        );
        assert_eq!(
            std::fs::read_to_string(dest.join(".kelve/skills/rust/SKILL.md")).unwrap(),
            "### Other\nKept.\n"
        );
        assert_eq!(copied.files.len(), 3);
        // A file kelve adds before the run, and one it adds to, aren't the
        // run's change.
        let mut copied = copied;
        add(
            &dest,
            &mut copied,
            ".claude/skills/a/SKILL.md",
            "# A\n",
            false,
        )
        .unwrap();
        add(&dest, &mut copied, "old.txt", "## More\n", true).unwrap();
        assert_eq!(
            std::fs::read_to_string(dest.join("old.txt")).unwrap(),
            "gone soon\n\n## More\n"
        );
        assert!(add(&dest, &mut copied, "../out", "x", false).is_err());
        // An existing folder isn't written over.
        assert!(export(&repo, &start, &dest, &|_, _| Edit::Keep).is_err());

        // The run: changes a file, adds one, takes one out, leaves a build output.
        std::fs::write(dest.join("src/lib.rs"), "pub fn a() {}\npub fn b() {}\n").unwrap();
        std::fs::write(dest.join("new.rs"), "fn c() {}\n").unwrap();
        std::fs::remove_file(dest.join("old.txt")).unwrap();
        std::fs::write(dest.join(".gitignore"), "target/\n").unwrap();
        std::fs::create_dir_all(dest.join("target")).unwrap();
        std::fs::write(dest.join("target/out"), "built\n").unwrap();
        // A warm build's output cloned in, though nothing ignores it.
        copied.warm = vec!["node_modules".into()];
        std::fs::create_dir_all(dest.join("node_modules/a")).unwrap();
        std::fs::write(dest.join("node_modules/a/index.js"), "x\n").unwrap();
        let old = |_: &str, id: &str| -> Option<String> {
            let r = gix::open(&repo).ok()?;
            let id = gix::ObjectId::from_hex(id.as_bytes()).ok()?;
            Some(String::from_utf8_lossy(&r.find_object(id).ok()?.data).into_owned())
        };
        let mut got = changed(&dest, &copied, &old).unwrap();
        got.sort();
        assert_eq!(
            got,
            vec![
                (
                    ".gitignore".to_string(),
                    vec![(true, "target/".to_string())]
                ),
                ("new.rs".to_string(), vec![(true, "fn c() {}".to_string())]),
                (
                    "old.txt".to_string(),
                    vec![
                        (false, "gone soon".to_string()),
                        (false, "".to_string()),
                        (false, "## More".to_string())
                    ]
                ),
                (
                    "src/lib.rs".to_string(),
                    vec![(true, "pub fn b() {}".to_string())]
                ),
            ]
        );
        std::fs::remove_dir_all(&dest).ok();
        std::fs::remove_dir_all(&repo).ok();
    }
}
