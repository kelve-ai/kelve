//! What earlier debriefs covered, and what of a change is new
//! (docs/skills.md, "When there's a debrief"). Each debrief keeps the
//! commits it covered, by id, and each file's patch in them, by a patch id:
//! the lines a change adds and takes out, as `git patch-id` reads them, so a
//! commit merged, cherry-picked or rebased onto another branch is the same
//! patch. A handover is then only what no debrief has covered: merging
//! branches already debriefed adds nothing, and a handover against a far
//! base covers only what's new. What isn't committed is new until a debrief
//! has seen the same patch, committed or not.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// One file's change in a commit, or in what isn't committed: its patch id,
/// and the lines it adds and takes out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilePatch {
    pub path: String,
    pub patch: String,
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

impl FilePatch {
    /// A file's patch, from the lines it adds and takes out.
    pub fn new(path: &str, added: Vec<String>, removed: Vec<String>) -> FilePatch {
        FilePatch {
            path: path.to_string(),
            patch: patch_id(path, &added, &removed),
            added,
            removed,
        }
    }
}

/// A commit a change holds, with each file it changes. Merges aren't read
/// as commits of their own: what they bring is in the commits merged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitPatch {
    pub id: String,
    /// Its first line, as people read it: "Revert …" says what it is.
    pub subject: String,
    pub files: Vec<FilePatch>,
}

/// A change, by its patches: the commits it holds, oldest first, and what
/// isn't committed, file by file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patches {
    /// The repository, as every worktree of it shares it: its git folder.
    pub repo: String,
    pub commits: Vec<CommitPatch>,
    pub uncommitted: Vec<FilePatch>,
    /// Whether it held more commits than were read: those beyond are new.
    pub more: bool,
}

/// A line as patch ids compare it: no spaces anywhere, as `git patch-id`.
fn bare(line: &str) -> String {
    line.chars().filter(|c| !c.is_whitespace()).collect()
}

/// A line as what's covered keeps it: a short hash of it, spaces left out,
/// or none for a line that says nothing.
pub fn line_key(line: &str) -> Option<String> {
    let b = bare(line);
    if b.is_empty() {
        return None;
    }
    let mut h = Sha256::new();
    h.update(b.as_bytes());
    Some(
        h.finalize()
            .iter()
            .take(6)
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

/// The lines a file's patches add and take out, by their keys.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lines {
    pub added: BTreeSet<String>,
    pub removed: BTreeSet<String>,
}

impl Lines {
    fn add(&mut self, f: &FilePatch) {
        self.added
            .extend(f.added.iter().filter_map(|l| line_key(l)));
        self.removed
            .extend(f.removed.iter().filter_map(|l| line_key(l)));
    }

    fn join(&mut self, other: &Lines) {
        self.added.extend(other.added.iter().cloned());
        self.removed.extend(other.removed.iter().cloned());
    }
}

/// A file's patch id: its path, and the lines it adds and takes out, with
/// spaces and line numbers left out, as `git patch-id` leaves them. Lines
/// around the change are left out too, so a commit rebased past a change
/// nearby keeps its id.
pub fn patch_id(path: &str, added: &[String], removed: &[String]) -> String {
    let mut h = Sha256::new();
    h.update(path.as_bytes());
    for (mark, lines) in [(b'-', removed), (b'+', added)] {
        for l in lines {
            h.update([b'\n', mark]);
            h.update(bare(l).as_bytes());
        }
    }
    h.finalize()
        .iter()
        .take(20)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// What debriefs have covered in a repository: commits by id, files'
/// patches by their ids, and, file by file, the lines they added and took
/// out, so the same lines handed over again, however they came, are seen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Covered {
    pub commits: HashSet<String>,
    pub patches: HashSet<String>,
    pub lines: BTreeMap<String, Lines>,
}

impl Covered {
    /// Whether nothing is covered.
    pub fn is_empty(&self) -> bool {
        self.commits.is_empty() && self.patches.is_empty()
    }

    /// Everything a change holds, as a debrief of it covers it.
    pub fn of(p: &Patches) -> Covered {
        let mut out = Covered::default();
        for c in &p.commits {
            out.commits.insert(c.id.clone());
        }
        for f in p
            .commits
            .iter()
            .flat_map(|c| &c.files)
            .chain(&p.uncommitted)
        {
            out.patches.insert(f.patch.clone());
            out.lines.entry(f.path.clone()).or_default().add(f);
        }
        out
    }

    /// What two debriefs covered between them.
    pub fn join(&mut self, other: &Covered) {
        self.commits.extend(other.commits.iter().cloned());
        self.patches.extend(other.patches.iter().cloned());
        for (path, lines) in &other.lines {
            self.lines.entry(path.clone()).or_default().join(lines);
        }
    }
}

/// How much of one file's change is new.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileNew {
    /// All of it: nothing in it was covered, or it's not known to be.
    Whole,
    /// Some of it: the lines already covered, by their keys, to leave out.
    Partly(Lines),
    /// None of it: every patch in it was covered.
    Seen,
}

/// What of a change no debrief has covered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct New {
    /// The new commits' ids, oldest first.
    pub commits: Vec<String>,
    /// Their subjects.
    pub subjects: Vec<String>,
    /// Whether what isn't committed has something new.
    pub uncommitted: bool,
    /// Files with something covered, by path: any other is wholly new.
    pub files: BTreeMap<String, FileNew>,
    /// How many commits were covered already.
    pub covered: usize,
}

impl New {
    /// How much of a file is new.
    pub fn file(&self, path: &str) -> FileNew {
        self.files.get(path).cloned().unwrap_or(FileNew::Whole)
    }

    /// Whether nothing at all was covered: the change is new as it is.
    pub fn all(&self) -> bool {
        self.files.is_empty() && self.covered == 0
    }
}

/// What of a change, by its patches, no debrief has covered. A commit is
/// covered when its id is, or every file's patch in it is; a file's patch
/// when its commit is or the patch itself is. A file whose patches were all
/// covered is seen; one with some, or with lines a debrief covered however
/// they came, partly new.
pub fn new_in(p: &Patches, covered: &Covered) -> New {
    let mut out = New::default();
    // Each path's patches: whether each was covered, and its lines.
    let mut by_path: BTreeMap<&str, Vec<(bool, &FilePatch)>> = BTreeMap::new();
    for c in &p.commits {
        let seen = covered.commits.contains(&c.id)
            || (!c.files.is_empty() && c.files.iter().all(|f| covered.patches.contains(&f.patch)));
        if seen {
            out.covered += 1;
        } else {
            out.commits.push(c.id.clone());
            out.subjects.push(c.subject.clone());
        }
        for f in &c.files {
            by_path
                .entry(f.path.as_str())
                .or_default()
                .push((seen || covered.patches.contains(&f.patch), f));
        }
    }
    for f in &p.uncommitted {
        let seen = covered.patches.contains(&f.patch);
        out.uncommitted |= !seen;
        by_path.entry(f.path.as_str()).or_default().push((seen, f));
    }
    for (path, patches) in by_path {
        let before = covered.lines.get(path);
        if patches.iter().all(|(seen, _)| !seen) && before.is_none() {
            continue;
        }
        let new = if patches.iter().all(|(seen, _)| *seen) {
            FileNew::Seen
        } else {
            let mut lines = before.cloned().unwrap_or_default();
            for (_, f) in patches.iter().filter(|(seen, _)| *seen) {
                lines.add(f);
            }
            FileNew::Partly(lines)
        };
        out.files.insert(path.to_string(), new);
    }
    // Files the change holds that no patch read names, as when there were
    // more commits than were read: partly new, by the lines covered.
    for (path, lines) in &covered.lines {
        out.files
            .entry(path.clone())
            .or_insert_with(|| FileNew::Partly(lines.clone()));
    }
    out
}

/// Whether a run of changed lines was covered already: every line it adds,
/// and every line it takes out, is one a covered patch did, or says nothing.
/// `lines` are each line's kind, `added` or `removed`, and text.
pub fn hunk_seen<'a>(lines: impl IntoIterator<Item = (&'a str, &'a str)>, seen: &Lines) -> bool {
    lines.into_iter().all(|(kind, text)| {
        let Some(key) = line_key(text) else {
            return true;
        };
        match kind {
            "added" => seen.added.contains(&key),
            "removed" => seen.removed.contains(&key),
            _ => true,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, added: &[&str], removed: &[&str]) -> FilePatch {
        FilePatch::new(
            path,
            added.iter().map(|s| s.to_string()).collect(),
            removed.iter().map(|s| s.to_string()).collect(),
        )
    }

    fn commit(id: &str, files: Vec<FilePatch>) -> CommitPatch {
        CommitPatch {
            id: id.into(),
            subject: format!("commit {id}"),
            files,
        }
    }

    #[test]
    fn a_patch_id_ignores_spaces_and_where_the_lines_are() {
        let a = file("src/a.rs", &["fn a() {", "    b()", "}"], &["old()"]);
        let b = file("src/a.rs", &["fn a(){", "\tb()", "}"], &["old() "]);
        assert_eq!(a.patch, b.patch);
        assert_ne!(
            a.patch,
            file("src/b.rs", &["fn a() {", "    b()", "}"], &["old()"]).patch
        );
        assert_ne!(
            a.patch,
            file("src/a.rs", &["fn a() {", "    c()", "}"], &["old()"]).patch
        );
        assert_eq!(a.patch.len(), 40);
    }

    #[test]
    fn work_debriefed_on_another_branch_is_covered_whatever_its_commit() {
        let a1 = commit("a1", vec![file("src/a.rs", &["a"], &[])]);
        let b1 = commit("b1", vec![file("src/b.rs", &["b"], &[])]);
        let covered = Covered::of(&Patches {
            commits: vec![a1.clone(), b1.clone()],
            ..Default::default()
        });
        // Merged as it was, or cherry-picked as another commit with the same patch.
        let merged = Patches {
            commits: vec![a1, commit("b1-picked", vec![file("src/b.rs", &["b"], &[])])],
            ..Default::default()
        };
        let new = new_in(&merged, &covered);
        assert!(new.commits.is_empty());
        assert_eq!(new.covered, 2);
        assert_eq!(new.file("src/a.rs"), FileNew::Seen);
        assert_eq!(new.file("src/b.rs"), FileNew::Seen);
        assert!(!new.uncommitted);
    }

    #[test]
    fn only_what_no_debrief_covered_is_new() {
        let old = commit("o1", vec![file("src/a.rs", &["one"], &[])]);
        let covered = Covered::of(&Patches {
            commits: vec![old.clone()],
            ..Default::default()
        });
        let far = Patches {
            commits: vec![
                old,
                commit(
                    "n1",
                    vec![
                        file("src/a.rs", &["two"], &[]),
                        file("src/c.rs", &["c"], &[]),
                    ],
                ),
            ],
            uncommitted: vec![file("src/d.rs", &["d"], &[])],
            ..Default::default()
        };
        let new = new_in(&far, &covered);
        assert_eq!(new.commits, vec!["n1".to_string()]);
        assert!(new.uncommitted);
        assert_eq!(new.file("src/c.rs"), FileNew::Whole);
        assert_eq!(new.file("src/d.rs"), FileNew::Whole);
        let FileNew::Partly(seen) = new.file("src/a.rs") else {
            panic!("a.rs is partly new");
        };
        // The run that only adds `one` was covered; one that adds `two` wasn't.
        assert!(hunk_seen(
            [("context", "x"), ("added", "one"), ("added", " ")],
            &seen
        ));
        assert!(!hunk_seen([("added", "one"), ("added", "two")], &seen));
    }

    #[test]
    fn what_isnt_committed_is_new_until_a_debrief_has_seen_its_patch() {
        let edit = file("src/a.rs", &["a"], &[]);
        let before = Patches {
            uncommitted: vec![edit.clone()],
            ..Default::default()
        };
        assert!(new_in(&before, &Covered::default()).uncommitted);
        let covered = Covered::of(&before);
        // The same, still not committed, then committed as it was.
        assert!(!new_in(&before, &covered).uncommitted);
        let committed = Patches {
            commits: vec![commit("c1", vec![edit])],
            ..Default::default()
        };
        let new = new_in(&committed, &covered);
        assert!(new.commits.is_empty() && new.file("src/a.rs") == FileNew::Seen);
        // Changed again before it was committed: new, but only the line
        // the debrief hasn't seen.
        let changed = Patches {
            uncommitted: vec![file("src/a.rs", &["a", "b"], &[])],
            ..Default::default()
        };
        let new = new_in(&changed, &covered);
        assert!(new.uncommitted);
        let FileNew::Partly(seen) = new.file("src/a.rs") else {
            panic!("a.rs is partly new");
        };
        assert!(hunk_seen([("added", "a")], &seen));
        assert!(!hunk_seen([("added", "b")], &seen));
    }
}
