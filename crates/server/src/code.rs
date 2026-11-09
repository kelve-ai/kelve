//! Exploring the code beside a debrief (boards CodeFind, CodeDefinition and
//! CodeUses): finding a file or a name by a few of its letters, where a name
//! is defined, and the places it's used. It reads the change as it was
//! handed over, over the rest of its repository as git had it at the commit
//! it was handed over on: read from git, never run, with secrets masked
//! (`engine::git::files_at`). Names are found by their look in each language
//! (`core::names`). Nothing here leaves.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use kelve_core::names::{self, Defined};
use kelve_core::views::{
    CodeFound, CodeHit, CodePlace, CodePlaces, DebriefDiffView, DebriefLine, DebriefLineKind,
};
use kelve_store::debriefs as store;
use kelve_store::handovers::{self, HandedFile, Handover};

use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// The most files of a repository kelve reads for this.
const MOST_FILES: usize = 100_000;
/// The most text it keeps of them, in bytes: past it, the rest are found by
/// their paths alone.
const MOST_TEXT: usize = 64 * 1024 * 1024;
/// How many repositories it keeps read at once, as each is read again only
/// at another commit.
const KEPT: usize = 2;
/// The most places it lists for a name, and of each kind of thing it finds.
const MOST_PLACES: usize = 100;
const MOST_CHANGED: usize = 8;
const MOST_NAMES: usize = 12;
const MOST_ELSEWHERE: usize = 12;
/// The longest a place's line is shown.
const LINE: usize = 240;

/// A repository's files at a commit, with the names each defines.
#[derive(Debug)]
pub struct Index {
    files: Vec<Indexed>,
    at: HashMap<String, usize>,
}

#[derive(Debug)]
struct Indexed {
    path: String,
    lang: Option<&'static str>,
    text: Option<String>,
    defs: Vec<Defined>,
}

/// The repositories read lately, by their folder and commit: the newest last.
#[derive(Debug, Default)]
pub struct Indexes {
    kept: Mutex<Vec<(String, Arc<Index>)>>,
    /// One read at a time: two asks at once wait for the same one.
    reading: tokio::sync::Mutex<()>,
}

impl Indexes {
    fn get(&self, key: &str) -> Option<Arc<Index>> {
        let kept = self.kept.lock().ok()?;
        kept.iter().find(|(k, _)| k == key).map(|(_, i)| i.clone())
    }

    fn keep(&self, key: String, index: Arc<Index>) {
        if let Ok(mut kept) = self.kept.lock() {
            kept.retain(|(k, _)| *k != key);
            kept.push((key, index));
            let over = kept.len().saturating_sub(KEPT);
            kept.drain(..over);
        }
    }
}

/// The repository at a handover's commit, read once and kept: none when it
/// isn't where it was, or no longer has that commit.
async fn repository(app: &Shared, h: &Handover) -> Option<Arc<Index>> {
    if h.head.is_empty() || h.root.is_empty() {
        return None;
    }
    let key = format!("{}\n{}", h.root, h.head);
    if let Some(i) = app.code.get(&key) {
        return Some(i);
    }
    let _one = app.code.reading.lock().await;
    if let Some(i) = app.code.get(&key) {
        return Some(i);
    }
    let root = PathBuf::from(&h.root);
    let head = h.head.clone();
    let read = tokio::task::spawn_blocking(move || {
        kelve_engine::git::files_at(&root, &head, MOST_FILES, MOST_TEXT)
    })
    .await
    .ok()?;
    let at = match read {
        Ok(at) => at,
        Err(e) => {
            tracing::debug!(error = %e, "couldn't read the repository a change came from");
            return None;
        }
    };
    let index = Arc::new(
        tokio::task::spawn_blocking(move || indexed(at))
            .await
            .ok()?,
    );
    app.code.keep(key, index.clone());
    Some(index)
}

fn indexed(at: kelve_engine::git::AtCommit) -> Index {
    let files: Vec<Indexed> = at
        .files
        .into_iter()
        .map(|(path, text)| {
            let lang = kelve_core::code::language(&path);
            let defs = match (lang, &text) {
                (Some(lang), Some(t)) => names::defined(lang, numbered(t)),
                _ => Vec::new(),
            };
            Indexed {
                path,
                lang,
                text,
                defs,
            }
        })
        .collect();
    let at = files
        .iter()
        .enumerate()
        .map(|(i, f)| (f.path.clone(), i))
        .collect();
    Index { files, at }
}

fn numbered(text: &str) -> impl Iterator<Item = (u32, &str)> {
    text.lines()
        .enumerate()
        .map(|(i, l)| (u32::try_from(i + 1).unwrap_or(u32::MAX), l))
}

/// A file of the change, as handed over: its lines as they are after it.
#[derive(Debug)]
struct Changed {
    path: String,
    lang: Option<&'static str>,
    kind: &'static str,
    added: u32,
    removed: u32,
    lines: Vec<(u32, String)>,
    defs: Vec<Defined>,
}

/// What exploring a change reads: its files as handed over, over its
/// repository as it was then.
#[derive(Debug)]
pub struct Code {
    changed: Vec<Changed>,
    repo: Option<Arc<Index>>,
}

/// A file as exploring reads it: one of the change's, or the repository's.
struct File<'a> {
    path: &'a str,
    lang: Option<&'static str>,
    kind: &'static str,
    changed: Option<&'a Changed>,
    text: Option<&'a str>,
    defs: &'a [Defined],
}

impl File<'_> {
    fn lines(&self) -> Box<dyn Iterator<Item = (u32, &str)> + '_> {
        match (self.changed, self.text) {
            (Some(c), _) => Box::new(c.lines.iter().map(|(n, t)| (*n, t.as_str()))),
            (None, Some(t)) => Box::new(numbered(t)),
            (None, None) => Box::new(std::iter::empty()),
        }
    }
}

impl Code {
    /// Every file: the change's, then the rest of the repository's.
    fn files(&self) -> impl Iterator<Item = File<'_>> {
        let mine: HashSet<&str> = self.changed.iter().map(|c| c.path.as_str()).collect();
        let changed = self.changed.iter().map(|c| File {
            path: &c.path,
            lang: c.lang,
            kind: c.kind,
            changed: Some(c),
            text: None,
            defs: &c.defs,
        });
        let rest = self.repo.iter().flat_map(move |r| {
            let mine = mine.clone();
            r.files
                .iter()
                .filter(move |f| !mine.contains(f.path.as_str()))
                .map(|f| File {
                    path: &f.path,
                    lang: f.lang,
                    kind: "unchanged",
                    changed: None,
                    text: f.text.as_deref(),
                    defs: &f.defs,
                })
        });
        changed.chain(rest)
    }

    fn whole(&self) -> bool {
        self.repo.is_some()
    }
}

/// What a debrief's change reads from.
pub async fn of_debrief(app: &Shared, id: i64) -> ApiResult<Code> {
    let mut conn = app.db.acquire().await?;
    let row = store::get(&mut conn, id)
        .await?
        .ok_or_else(crate::debriefs::not_found)?;
    let handover = match row.handover {
        Some(h) => handovers::get(&mut conn, h).await?,
        None => None,
    };
    let Some(h) = handover else {
        return Ok(Code {
            changed: Vec::new(),
            repo: None,
        });
    };
    let files = handovers::new_files(&mut conn, h.id).await?;
    let yours = yours(&mut conn, h.id).await?;
    drop(conn);
    Ok(code(app, &h, &files, &yours).await)
}

/// What work handed over with no debrief reads from.
pub async fn of_handover(app: &Shared, id: i64) -> ApiResult<Code> {
    let mut conn = app.db.acquire().await?;
    let h = handovers::get(&mut conn, id).await?.ok_or_else(|| {
        ApiError::not_found("There's no such change. Go back to home to see your agent's work.")
    })?;
    let files = handovers::files(&mut conn, id).await?;
    let yours = yours(&mut conn, id).await?;
    drop(conn);
    Ok(code(app, &h, &files, &yours).await)
}

async fn yours(conn: &mut kelve_store::Conn, handover: i64) -> ApiResult<HashSet<String>> {
    Ok(kelve_store::candidates::edits_after(conn, handover)
        .await?
        .into_iter()
        .map(|e| e.path)
        .collect())
}

async fn code(app: &Shared, h: &Handover, files: &[HandedFile], yours: &HashSet<String>) -> Code {
    let changed = files
        .iter()
        .map(|f| {
            let lang = kelve_core::code::language(&f.path);
            let lines: Vec<(u32, String)> = if f.skip.is_some() {
                Vec::new()
            } else {
                crate::debriefs::whole(f)
                    .into_iter()
                    .filter(|l| !matches!(l.kind, DebriefLineKind::Removed | DebriefLineKind::Fold))
                    .filter_map(|l| Some((l.n?, kelve_core::redact::mask(&l.text))))
                    .collect()
            };
            let defs = lang
                .map(|lang| names::defined(lang, lines.iter().map(|(n, t)| (*n, t.as_str()))))
                .unwrap_or_default();
            Changed {
                path: f.path.clone(),
                lang,
                kind: kind_of(f, yours.contains(&f.path)),
                added: u32::try_from(f.added).unwrap_or(0),
                removed: u32::try_from(f.removed).unwrap_or(0),
                lines,
                defs,
            }
        })
        .collect();
    Code {
        changed,
        repo: repository(app, h).await,
    }
}

/// A file of the change, as the change view says it.
fn kind_of(f: &HandedFile, yours: bool) -> &'static str {
    if yours {
        return "your edit";
    }
    match f.status.as_str() {
        "added" => "new",
        "deleted" => "deleted",
        _ => "changed",
    }
}

/// Works something out from the code away from the server's own threads:
/// a big repository takes a moment to go through.
pub async fn run<T: Send + 'static>(
    code: Code,
    f: impl FnOnce(&Code) -> T + Send + 'static,
) -> ApiResult<T> {
    tokio::task::spawn_blocking(move || f(&code))
        .await
        .map_err(ApiError::internal)
}

/// Finds a file or a name by a few of its letters.
pub fn find(code: &Code, query: &str) -> CodeFound {
    let q: String = query
        .chars()
        .filter(|c| !c.is_whitespace())
        .take(100)
        .collect();
    let mut changed = Vec::new();
    let mut named = Vec::new();
    let mut elsewhere = Vec::new();
    let lower = q.to_lowercase();
    for f in code.files() {
        if let Some((score, hits)) = could(&lower, f.path)
            .then(|| names::fuzzy(&q, f.path))
            .flatten()
        {
            let hit = CodeHit {
                path: f.path.to_string(),
                name: None,
                kind: None,
                line: None,
                changed: f.changed.is_some(),
                added: f.changed.map_or(0, |c| c.added),
                removed: f.changed.map_or(0, |c| c.removed),
                hits: places(hits),
            };
            if f.changed.is_some() {
                changed.push((score, hit));
            } else {
                elsewhere.push((score, hit));
            }
        }
        if q.is_empty() {
            continue;
        }
        for d in f.defs {
            if !could(&lower, &d.name) {
                continue;
            }
            if let Some((score, hits)) = names::fuzzy(&q, &d.name) {
                // A name that is the letters, as typed, comes first.
                let exact = if d.name.eq_ignore_ascii_case(&q) {
                    100
                } else {
                    0
                };
                let mine = if f.changed.is_some() { 4 } else { 0 };
                named.push((
                    score + exact + mine,
                    CodeHit {
                        path: f.path.to_string(),
                        name: Some(d.name.clone()),
                        kind: Some(d.kind.word().to_string()),
                        line: Some(d.line),
                        changed: f.changed.is_some(),
                        added: 0,
                        removed: 0,
                        hits: places(hits),
                    },
                ));
            }
        }
    }
    let best = |mut v: Vec<(i64, CodeHit)>, most: usize| {
        v.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then(a.1.path.len().cmp(&b.1.path.len()))
                .then(a.1.path.cmp(&b.1.path))
                .then(a.1.line.cmp(&b.1.line))
        });
        v.into_iter().take(most).map(|(_, h)| h)
    };
    let mut found: Vec<CodeHit> = best(changed, MOST_CHANGED).collect();
    found.extend(best(named, MOST_NAMES));
    found.extend(best(elsewhere, MOST_ELSEWHERE));
    CodeFound {
        found,
        whole: code.whole(),
    }
}

/// Whether every letter is somewhere in the text, in order: a quick look
/// before matching properly, as most of a repository won't match.
fn could(lower: &str, text: &str) -> bool {
    let mut t = text.chars().flat_map(char::to_lowercase);
    lower.chars().all(|c| t.any(|x| x == c))
}

fn places(hits: Vec<usize>) -> Vec<u32> {
    hits.into_iter()
        .filter_map(|h| u32::try_from(h).ok())
        .collect()
}

/// Where a name is defined: nearest where it's asked from first, then this
/// change's files, then the rest.
pub fn defined(code: &Code, name: &str, from: &str) -> CodePlaces {
    let mut out = Vec::new();
    for f in code.files() {
        for d in f.defs.iter().filter(|d| d.name == name) {
            let text = f
                .lines()
                .find(|(n, _)| *n == d.line)
                .map(|(_, t)| t)
                .unwrap_or_default();
            out.push(place(&f, d.line, text, name, Some(d.kind.word())));
        }
    }
    listed(code, name, from, out)
}

/// Where a name is, as a whole word: where it's defined first, then each
/// use, this change's files first.
pub fn used(code: &Code, name: &str, from: &str) -> CodePlaces {
    let mut out = Vec::new();
    if !names::is_name(name) {
        return listed(code, name, from, out);
    }
    for f in code.files() {
        let defs: HashMap<u32, &Defined> = f
            .defs
            .iter()
            .filter(|d| d.name == name)
            .map(|d| (d.line, d))
            .collect();
        for (n, text) in f.lines() {
            if text.contains(name) && !names::at(name, text).is_empty() {
                out.push(place(
                    &f,
                    n,
                    text,
                    name,
                    defs.get(&n).map(|d| d.kind.word()),
                ));
            }
        }
    }
    listed(code, name, from, out)
}

fn place(f: &File<'_>, line: u32, text: &str, name: &str, defines: Option<&str>) -> CodePlace {
    let shown: String = text.chars().take(LINE).collect();
    let at = names::at(name, &shown)
        .into_iter()
        .filter_map(|b| u32::try_from(shown[..b].chars().count()).ok())
        .collect();
    CodePlace {
        path: f.path.to_string(),
        line,
        text: shown,
        lang: f.lang.map(str::to_string),
        kind: f.kind.to_string(),
        defines: defines.map(str::to_string),
        at,
    }
}

/// The places, in the order they're read, the first `MOST_PLACES`.
fn listed(code: &Code, name: &str, from: &str, mut out: Vec<CodePlace>) -> CodePlaces {
    let folder = |p: &str| p.rsplit_once('/').map_or("", |(d, _)| d).to_string();
    let here = folder(from);
    out.sort_by_key(|p| {
        (
            p.defines.is_none(),
            p.path != from,
            p.kind == "unchanged",
            folder(&p.path) != here,
            p.path.clone(),
            p.line,
        )
    });
    let total = u32::try_from(out.len()).unwrap_or(u32::MAX);
    let files = u32::try_from(
        out.iter()
            .map(|p| p.path.as_str())
            .collect::<HashSet<_>>()
            .len(),
    )
    .unwrap_or(u32::MAX);
    out.truncate(MOST_PLACES);
    CodePlaces {
        name: name.to_string(),
        places: out,
        total,
        files,
        whole: code.whole(),
    }
}

/// The names in a file that are defined somewhere: those that lead
/// somewhere when ⌘ is held.
pub fn names_in(code: &Code, path: &str) -> Vec<String> {
    let Some(file) = code.files().find(|f| f.path == path) else {
        return Vec::new();
    };
    let used: HashSet<&str> = file.lines().flat_map(|(_, t)| names::words(t)).collect();
    let mut out: Vec<String> = code
        .files()
        .flat_map(|f| f.defs.iter())
        .filter(|d| used.contains(d.name.as_str()))
        .map(|d| d.name.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    out.sort();
    out
}

/// A file of the repository the work didn't change, whole, as it was
/// handed over: for going to a name defined in it, or finding it.
pub async fn unchanged(
    app: &Shared,
    h: Option<&Handover>,
    path: &str,
) -> ApiResult<DebriefDiffView> {
    let gone = || {
        ApiError::not_found(
            "That file isn't in this change, or in its repository as it was handed over.",
        )
    };
    let h = h.ok_or_else(gone)?;
    let repo = repository(app, h).await.ok_or_else(gone)?;
    let &i = repo.at.get(path).ok_or_else(gone)?;
    let file = &repo.files[i];
    let text = match &file.text {
        Some(t) => Some(t.clone()),
        // Past what's kept, read again on its own.
        None => {
            let root = PathBuf::from(&h.root);
            let head = h.head.clone();
            let path = path.to_string();
            tokio::task::spawn_blocking(move || {
                kelve_engine::git::file_at(&root, &head, &path)
                    .ok()
                    .flatten()
            })
            .await
            .map_err(ApiError::internal)?
        }
    };
    Ok(DebriefDiffView {
        path: file.path.clone(),
        lang: file.lang.map(str::to_string),
        kind: "unchanged".into(),
        shown: text.is_some(),
        lines: text
            .as_deref()
            .map(|t| {
                numbered(t)
                    .map(|(n, l)| DebriefLine {
                        kind: DebriefLineKind::Context,
                        n: Some(n),
                        text: l.to_string(),
                        folded: 0,
                    })
                    .collect()
            })
            .unwrap_or_default(),
        notes: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed(path: &str, text: &str) -> Changed {
        let lang = kelve_core::code::language(path);
        let lines: Vec<(u32, String)> = numbered(text).map(|(n, t)| (n, t.to_string())).collect();
        let defs = lang
            .map(|l| names::defined(l, lines.iter().map(|(n, t)| (*n, t.as_str()))))
            .unwrap_or_default();
        Changed {
            path: path.into(),
            lang,
            kind: "new",
            added: 3,
            removed: 0,
            lines,
            defs,
        }
    }

    fn code() -> Code {
        let repo = indexed(kelve_engine::git::AtCommit {
            files: vec![
                ("src/retry.rs".into(), Some("fn old_version() {}\n".into())),
                ("src/random.rs".into(), Some("/// A number.\npub fn random_between(low: u64, high: u64) -> u64 {\n    low\n}\n".into())),
                ("tests/fetch.rs".into(), Some("#[test]\nfn retried() {\n    assert!(should_retry(&err));\n}\n".into())),
                (".env".into(), None),
            ],
            more: false,
        });
        Code {
            changed: vec![
                changed(
                    "src/retry.rs",
                    "use crate::random::random_between;\n\nfn wait_before(attempt: u32) -> u64 {\n    random_between(0, 2)\n}\n",
                ),
                changed(
                    "src/fetch.rs",
                    "pub fn should_retry(err: &E) -> bool {\n    true\n}\n",
                ),
            ],
            repo: Some(Arc::new(repo)),
        }
    }

    #[test]
    fn the_change_hides_the_repositorys_own_version() {
        let c = code();
        assert!(
            c.files()
                .all(|f| f.path != "src/retry.rs" || f.changed.is_some())
        );
        assert_eq!(c.files().filter(|f| f.path == "src/retry.rs").count(), 1);
        assert!(defined(&c, "old_version", "src/retry.rs").places.is_empty());
    }

    #[test]
    fn finding_puts_the_changes_files_then_names_then_the_rest() {
        let c = code();
        let f = find(&c, "r");
        assert!(f.whole);
        let order: Vec<(bool, Option<&str>)> = f
            .found
            .iter()
            .map(|h| (h.changed, h.name.as_deref()))
            .collect();
        let first_name = order
            .iter()
            .position(|o| o.1.is_some())
            .unwrap_or(usize::MAX);
        let first_other = order
            .iter()
            .position(|o| !o.0 && o.1.is_none())
            .unwrap_or(usize::MAX);
        assert!(order.iter().take_while(|o| o.0 && o.1.is_none()).count() >= 2);
        assert!(first_name < first_other);
        let named = find(&c, "randb");
        assert_eq!(named.found[0].name.as_deref(), Some("random_between"));
        assert_eq!(named.found[0].line, Some(2));
        assert_eq!(named.found[0].path, "src/random.rs");
        assert!(find(&c, "zzq").found.is_empty());
        // Nothing typed: the change's files alone.
        assert!(find(&c, "").found.iter().all(|h| h.name.is_none()));
    }

    #[test]
    fn a_definition_and_its_uses_as_a_list() {
        let c = code();
        let d = defined(&c, "random_between", "src/retry.rs");
        assert_eq!(d.places.len(), 1);
        assert_eq!(
            (d.places[0].path.as_str(), d.places[0].line),
            ("src/random.rs", 2)
        );
        assert_eq!(d.places[0].defines.as_deref(), Some("function"));
        assert_eq!(d.places[0].kind, "unchanged");
        let u = used(&c, "should_retry", "src/retry.rs");
        let at: Vec<(&str, u32, bool)> = u
            .places
            .iter()
            .map(|p| (p.path.as_str(), p.line, p.defines.is_some()))
            .collect();
        assert_eq!(
            at,
            [("src/fetch.rs", 1, true), ("tests/fetch.rs", 3, false)]
        );
        assert_eq!((u.total, u.files), (2, 2));
        assert_eq!(u.places[1].at, vec![12]);
        assert!(used(&c, "->", "src/retry.rs").places.is_empty());
    }

    #[test]
    fn the_names_in_a_file_that_lead_somewhere() {
        let c = code();
        assert_eq!(
            names_in(&c, "src/retry.rs"),
            ["random_between", "wait_before"]
        );
        assert!(names_in(&c, "no/such.rs").is_empty());
    }

    #[test]
    fn with_no_repository_only_the_change() {
        let mut c = code();
        c.repo = None;
        assert!(!find(&c, "r").whole);
        assert!(
            defined(&c, "random_between", "src/retry.rs")
                .places
                .is_empty()
        );
    }
}
