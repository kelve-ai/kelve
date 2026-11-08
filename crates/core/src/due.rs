//! Whether a piece of work is worth a debrief, decided by kelve from the
//! change itself, never by the agent. A debrief is due only when the work is
//! teachable: there are likely choices in it the person could teach their
//! agent from. That's when the agent says it decided something or weighed
//! one way against another, as its handover is asked to, or when the work
//! adds a dependency to a project. Only what no earlier debrief covered
//! counts (`core::covered`). None is due for merges, syncs or reverts; for files a
//! tool wrote or generated, screenshots and images; for renames, moves and
//! formatting; for a version bump; when the person's messages already said
//! exactly what to write, or the choice was theirs; or when nothing new
//! changed. Size alone is never a reason, nor new files, nor a new
//! command: on today's work they made debriefs of plans the person had
//! written, and of code only moved. Each answer comes with its reason, in
//! plain words, for home.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::skills::work::made_by_tools;
use crate::text::re;

/// About this many lines changed is a real change, with choices in it: what
/// a debrief's checks expect of one, and what's offered first. Never, on its
/// own, a reason for a debrief.
pub const LINES: u32 = 20;

/// How often the person wants a debrief, from settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DebriefsWhen {
    /// For work worth one.
    #[default]
    WorthOne,
    /// For every handover.
    Every,
    /// Only when they ask.
    OnlyAsked,
}

/// What happened to a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Added,
    Modified,
    Deleted,
    Renamed,
}

/// One file of a change, as `due` needs it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    pub path: String,
    pub status: Status,
    pub added: u32,
    pub removed: u32,
    /// Whether all that changed in it is spaces and line breaks.
    pub whitespace_only: bool,
    /// The lines it adds and takes out, as far as kelve kept them: what's
    /// new in manifests and Makefiles, and what the person's messages
    /// already said.
    pub added_lines: Vec<String>,
    pub removed_lines: Vec<String>,
}

impl File {
    /// A file with only its counts.
    pub fn new(path: &str, status: Status, added: u32, removed: u32) -> File {
        File {
            path: path.to_string(),
            status,
            added,
            removed,
            whitespace_only: false,
            added_lines: Vec::new(),
            removed_lines: Vec::new(),
        }
    }
}

/// What the agent said as it handed over, and what the person said.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handover {
    /// What the agent said of its work.
    pub said: String,
    /// The person's own messages to their agent in this piece of work: when
    /// they already said exactly what to write, the agent decided nothing.
    pub messages: Vec<String>,
    /// The first line of each new commit in it, as people read them:
    /// merges, syncs and reverts have nothing to teach.
    pub commits: Vec<String>,
    /// Whether some of what's new isn't committed.
    pub uncommitted: bool,
    /// Whether an earlier debrief covered some of the work: then nothing
    /// new is "all in a debrief already".
    pub covered: bool,
}

/// Whether a debrief is due, and why, in a sentence for home.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "DebriefDue")]
pub struct Due {
    pub due: bool,
    pub reason: String,
}

impl Due {
    fn yes(reason: impl Into<String>) -> Due {
        Due {
            due: true,
            reason: reason.into(),
        }
    }

    fn no(reason: impl Into<String>) -> Due {
        Due {
            due: false,
            reason: reason.into(),
        }
    }
}

static DECIDED: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\b(?:decided|decide to|chose|chosen|choosing|opted|went with|instead of|rather than|trade-?offs?|picked|over the alternative|could have)\b",
    )
});

/// A choice that was the person's, as the agent tells it: "as Nathan chose",
/// "as you asked", "like they wanted". Not a call the agent made.
static THEIRS: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\b(?:as|like)\s+(?:[\w'’-]+\s+){0,2}(?:chose|decided|asked|wanted|said|picked|preferred)\b",
    )
});

/// Commits that bring or take back work, by their first line.
static BRINGS: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)^\s*(?:merge|revert|reapply|sync|rebase|update\s+from|pull)\b"));

/// Manifests, by name, and what they list.
const MANIFESTS: &[&str] = &[
    "cargo.toml",
    "package.json",
    "pyproject.toml",
    "requirements.txt",
    "requirements-dev.txt",
    "pipfile",
    "setup.py",
    "setup.cfg",
    "go.mod",
    "gemfile",
    "composer.json",
    "build.gradle",
    "build.gradle.kts",
    "pom.xml",
    "mix.exs",
    "pubspec.yaml",
    "deno.json",
    "chart.yaml",
    "version",
    "version.txt",
];

/// Keys in a manifest that aren't dependencies.
const NOT_DEPENDENCIES: &[&str] = &[
    "version",
    "name",
    "edition",
    "description",
    "license",
    "authors",
    "author",
    "rust-version",
    "repository",
    "readme",
    "homepage",
    "documentation",
    "keywords",
    "categories",
    "publish",
    "resolver",
    "members",
    "exclude",
    "include",
    "main",
    "module",
    "types",
    "type",
    "private",
    "workspaces",
    "engines",
    "node",
    "npm",
    "bun",
    "packagemanager",
    "requires-python",
    "python",
    "go",
    "toolchain",
    "path",
    "workspace",
    "default",
    "features",
    "optional",
    "lints",
    "build",
    "test",
    "dev",
    "start",
    "lint",
    "format",
    "typecheck",
];

static TOML_DEP: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"^\s*([A-Za-z0-9_.-]+)\s*=\s*(?:"[\^~=<>]?\d[^"]*"|\{.*\b(?:version|path|git|workspace)\b)"#,
    )
});
static JSON_DEP: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"^\s*"(@?[A-Za-z0-9_./-]+)"\s*:\s*"(?:[\^~=<>]*\s*\d|workspace:|npm:|file:|github:|git\+|latest)"#,
    )
});
static PY_DEP: LazyLock<Regex> =
    LazyLock::new(|| re(r#"^\s*([A-Za-z0-9_.-]+)\s*(?:\[[^\]]*\])?\s*(?:[<>=!~]=?|@)"#));
static PY_QUOTED: LazyLock<Regex> =
    LazyLock::new(|| re(r#"^\s*"([A-Za-z0-9_.-]+)\s*(?:\[[^\]]*\])?\s*(?:[<>=!~]=?|@)"#));
static GO_DEP: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s*(?:require\s+)?([a-z0-9.-]+\.[a-z]{2,}/[^\s]+)\s+v\d"));
static GEM: LazyLock<Regex> = LazyLock::new(|| re(r#"^\s*gem\s+['"]([^'"]+)['"]"#));
/// A file's name, lower case.
fn name_of(path: &str) -> String {
    path.trim()
        .replace('\\', "/")
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Whether a manifest's line names the project's own code, by where it is,
/// not a library chosen: `{ path = "v1" }`, `"workspace:*"`, `"file:../a"`.
fn own_code(line: &str) -> bool {
    let l = line.replace(' ', "");
    (l.contains("path=") && !l.contains("version=") && !l.contains("git="))
        || l.contains("\"workspace:")
        || l.contains("\"file:")
        || l.contains("\"link:")
}

/// The dependencies a manifest's lines name: libraries, not the project's
/// own code.
fn dependencies(name: &str, lines: &[String]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in lines.iter().filter(|l| !own_code(l)) {
        let found = match name {
            "cargo.toml" | "pipfile" => TOML_DEP.captures(line).and_then(|c| c.get(1)),
            "pyproject.toml" => TOML_DEP
                .captures(line)
                .or_else(|| PY_QUOTED.captures(line))
                .and_then(|c| c.get(1)),
            "package.json" | "composer.json" | "deno.json" => {
                JSON_DEP.captures(line).and_then(|c| c.get(1))
            }
            "go.mod" => GO_DEP.captures(line).and_then(|c| c.get(1)),
            "gemfile" => GEM.captures(line).and_then(|c| c.get(1)),
            n if n.starts_with("requirements") => {
                let t = line.trim();
                (!t.is_empty() && !t.starts_with('#') && !t.starts_with('-'))
                    .then(|| PY_DEP.captures(t).and_then(|c| c.get(1)))
                    .flatten()
            }
            _ => None,
        };
        if let Some(m) = found {
            let dep = m.as_str().trim_matches('"').to_lowercase();
            if !NOT_DEPENDENCIES.contains(&dep.as_str()) {
                out.insert(dep);
            }
        }
        // A whole requirements line with no version is a dependency too.
        if name.starts_with("requirements") {
            let t = line.trim();
            if !t.is_empty()
                && !t.starts_with('#')
                && !t.starts_with('-')
                && t.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.[]".contains(c))
            {
                out.insert(t.to_lowercase());
            }
        }
    }
    out
}

/// Whether a file is a manifest, by its name.
fn manifest(path: &str) -> bool {
    MANIFESTS.contains(&name_of(path).as_str())
}

/// Whether a file is a changelog.
fn changelog(path: &str) -> bool {
    let n = name_of(path);
    n.starts_with("changelog") || n.starts_with("changes") || n.starts_with("history")
}

/// A list, in words: "a, b and c".
fn and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Images, screenshots and other files read as pictures, by extension.
const PICTURES: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "avif", "bmp", "ico", "icns", "tiff", "pdf", "mp4", "mov",
    "webm", "woff", "woff2", "ttf", "otf",
];

/// Whether a file is a picture: an image, a screenshot, a font or a video.
fn picture(path: &str) -> bool {
    name_of(path)
        .rsplit_once('.')
        .is_some_and(|(_, ext)| PICTURES.contains(&ext))
}

/// Whether a file was generated, by its path, beyond what tools write
/// (`made_by_tools`): in a folder of generated code, a built file with a hash
/// in its name, or a list a command writes, as of licences or an API.
fn generated(path: &str) -> bool {
    let lower = path.trim().replace('\\', "/").to_ascii_lowercase();
    let name = name_of(&lower);
    let folders: Vec<&str> = lower.split('/').rev().skip(1).collect();
    let stem = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s);
    // A bundler's name for a built file: `Change-CfFC1xM0.js`.
    let hashed = stem.rsplit_once(['-', '.']).is_some_and(|(_, h)| {
        h.len() >= 8
            && h.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && h.chars().any(|c| c.is_ascii_digit())
    });
    folders.iter().any(|f| {
        matches!(
            *f,
            "gen" | "generated" | "__generated__" | "snapshots" | "screenshots"
        )
    }) || name.contains(".generated.")
        || name.contains("_generated.")
        || name.ends_with(".pb.go")
        || matches!(
            name.as_str(),
            "third_party_notices.md" | "third-party-notices.md" | "notices.md" | "openapi.json"
        )
        || (hashed
            && folders
                .iter()
                .any(|f| matches!(*f, "assets" | "static" | "public")))
}

/// Whether a debrief is due for a piece of work, from what's new in the
/// change, what was said, and how often the person wants one.
pub fn due(files: &[File], handover: &Handover, when: DebriefsWhen) -> Due {
    let changed: Vec<&File> = files
        .iter()
        .filter(|f| f.added + f.removed > 0 || f.status != Status::Modified)
        .collect();
    if changed.is_empty() {
        return Due::no(if handover.covered {
            "It's all in a debrief already."
        } else {
            "Nothing changed."
        });
    }
    match when {
        DebriefsWhen::OnlyAsked => {
            return Due::no("You asked for debriefs only when you ask for one.");
        }
        DebriefsWhen::Every => {
            return Due::yes("You asked for a debrief of every handover.");
        }
        DebriefsWhen::WorthOne => {}
    }

    if !handover.uncommitted
        && !handover.commits.is_empty()
        && handover.commits.iter().all(|c| BRINGS.is_match(c))
    {
        return Due::no("It only merges, syncs or takes back work.");
    }

    // What a person or their agent wrote, as against what tools wrote or
    // generated, pictures, and what was only moved or spaced.
    let written: Vec<&File> = changed
        .iter()
        .copied()
        .filter(|f| {
            !made_by_tools(&f.path)
                && !generated(&f.path)
                && !picture(&f.path)
                && !f.whitespace_only
        })
        .filter(|f| !(f.status == Status::Renamed && f.added + f.removed == 0))
        .collect();

    if written.is_empty() {
        let tools = changed
            .iter()
            .any(|f| made_by_tools(&f.path) || generated(&f.path));
        let pictures = changed.iter().any(|f| picture(&f.path));
        let moved = changed.iter().any(|f| f.status == Status::Renamed);
        let spaced = changed.iter().any(|f| f.whitespace_only);
        return Due::no(match (tools, pictures, moved, spaced) {
            (false, false, false, true) => "Only spacing changed.",
            (true, false, false, false) => "Only files a tool wrote changed.",
            (false, true, false, false) => "Only screenshots and images changed.",
            (false, false, true, false) => "It only moves files.",
            _ => "Only spacing, moves, pictures and files a tool wrote changed.",
        });
    }

    if let Some(e) = said_exactly(&written, &handover.messages) {
        return Due::no(e.reason());
    }

    // The agent's own call, not one it says the person made: a sentence
    // that says the choice was theirs is left out.
    let said: String = handover
        .said
        .split_inclusive(['.', '!', '?', ';', '\n'])
        .filter(|s| !THEIRS.is_match(s))
        .collect();
    if let Some(m) = DECIDED.find(&said) {
        return Due::yes(format!(
            "Your agent said it {}, so there's a choice you could teach it from.",
            match m.as_str().to_lowercase().as_str() {
                "decided" | "decide to" | "chose" | "chosen" | "choosing" | "opted" | "picked" => {
                    "decided something"
                }
                _ => "weighed one way against another",
            }
        ));
    }

    // Dependencies added to a project: a new manifest's are of a project
    // made, or moved, whole.
    let mut deps: BTreeSet<String> = BTreeSet::new();
    for f in written.iter().filter(|f| f.status != Status::Added) {
        let name = name_of(&f.path);
        let before = dependencies(&name, &f.removed_lines);
        deps.extend(
            dependencies(&name, &f.added_lines)
                .difference(&before)
                .cloned(),
        );
    }
    if !deps.is_empty() {
        let deps: Vec<String> = deps.into_iter().collect();
        return Due::yes(format!(
            "It adds {} {}, and which to use is a choice you could teach.",
            if deps.len() == 1 {
                "a dependency,"
            } else {
                "dependencies,"
            },
            and(&deps)
        ));
    }

    let bump = written
        .iter()
        .all(|f| (manifest(&f.path) && f.added <= 2 && f.removed <= 2) || changelog(&f.path));
    if bump && written.iter().any(|f| manifest(&f.path)) {
        return Due::no("It only changes a version.");
    }

    let lines: u32 = written.iter().map(|f| f.added.max(f.removed)).sum();
    Due::no(format!(
        "Nothing in it looks like a choice to teach: your agent named none, and it adds no dependency ({lines} {} in {}).",
        if lines == 1 { "line" } else { "lines" },
        files_count(written.len())
    ))
}

/// Of the lines changed, at least this share must be ones the person's
/// messages spelled out for them to have said exactly what to write...
const SPELLED: usize = 80;
/// ...and no more than this many lines may be the agent's own.
const BEYOND: usize = 10;
/// Quoted text in a message, as a named edit gives it.
const QUOTED: &str = r#"`([^`\n]{1,80})`|"([^"\n]{1,80})"|“([^”\n]{1,80})”|'([^'\n]{1,80})'"#;

/// An edit a message names: "change `30` to `60`", "replace "foo" with
/// "bar"", "rename old_name to new_name", "s/foo/bar/".
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)\b(?:replace|change|rename|swap|turn)\s+(?:{QUOTED}|([A-Za-z0-9_.:-]+))\s+(?:with|to|into|for)\s+(?:{q2}|([A-Za-z0-9_.:-]+))",
        q2 = QUOTED
    ))
});
static SED: LazyLock<Regex> = LazyLock::new(|| re(r"\bs/([^/\n]{1,80})/([^/\n]{0,80})/g?"));
static ARROW: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?:{QUOTED})\s*(?:->|→|=>)\s*(?:{q2})",
        q2 = QUOTED
    ))
});

/// How the person's messages said exactly what to write: how many of the
/// lines that changed they spelled out, of how many, and the edit they
/// named, if one made some of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exactly {
    pub spelled: usize,
    pub of: usize,
    pub named: Option<(String, String)>,
}

impl Exactly {
    /// Why no debrief is due, in a sentence for home.
    pub fn reason(&self) -> String {
        let lines = if self.spelled == self.of {
            if self.of == 1 {
                "the one line it changed".to_string()
            } else {
                format!("all {} lines it changed", self.of)
            }
        } else {
            format!("{} of the {} lines it changed", self.spelled, self.of)
        };
        match &self.named {
            Some((from, to)) => format!(
                "Your messages already said exactly what to write: change “{from}” to “{to}”, which is {lines}."
            ),
            None => format!(
                "Your messages already said exactly what to write: {lines} {} in them.",
                if self.spelled == 1 { "is" } else { "are" }
            ),
        }
    }
}

/// A line as it's compared: its words, with every run of spaces as one.
fn squeezed(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a line says anything: not only brackets, punctuation or a word
/// of two letters.
fn says_something(line: &str) -> bool {
    line.chars().filter(|c| c.is_alphanumeric()).count() >= 3
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether `text` holds `line` whole: not as part of a longer word.
fn holds(text: &str, line: &str) -> bool {
    text.match_indices(line).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + line.len()..].chars().next();
        let starts = line.chars().next().is_some_and(word_char);
        let ends = line.chars().next_back().is_some_and(word_char);
        !(starts && before.is_some_and(word_char)) && !(ends && after.is_some_and(word_char))
    })
}

/// The edits the messages name, each as what's replaced and with what.
fn named_edits(messages: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let pair = |c: regex::Captures<'_>| -> Option<(String, String)> {
        let found: Vec<&str> = c.iter().skip(1).flatten().map(|m| m.as_str()).collect();
        match found[..] {
            [from, to] if !from.is_empty() && from != to => Some((from.into(), to.into())),
            _ => None,
        }
    };
    for re in [&*NAMED, &*SED, &*ARROW] {
        out.extend(re.captures_iter(messages).filter_map(pair));
    }
    out.dedup();
    out
}

/// Whether the person's messages already said exactly what to write: the
/// work changed little beyond what they spelled out. A line changed is
/// spelled out when it's in their messages whole, spacing aside, or when
/// an edit they named ("change `30` to `60`") turns a line taken out into
/// a line put in. At least 80% of the lines that say something must be,
/// and no more than ten may not. Lines kelve didn't keep count against it.
pub fn said_exactly(written: &[&File], messages: &[String]) -> Option<Exactly> {
    let text = squeezed(&messages.join("\n"));
    if text.is_empty() || written.is_empty() {
        return None;
    }
    let edits = named_edits(&messages.join("\n"));
    let mut spelled = 0;
    let mut of = 0;
    let mut named = None;
    for f in written {
        let kept = |lines: &[String]| -> Vec<String> {
            lines
                .iter()
                .map(|l| squeezed(l))
                .filter(|l| says_something(l))
                .collect()
        };
        let added = kept(&f.added_lines);
        let removed = kept(&f.removed_lines);
        // Lines kelve didn't keep are the agent's, as far as it knows.
        let unkept = (f.added as usize).saturating_sub(f.added_lines.len())
            + (f.removed as usize).saturating_sub(f.removed_lines.len());
        of += added.len() + removed.len() + unkept;
        let mut used = vec![false; added.len()];
        for r in &removed {
            let made = edits.iter().find_map(|(from, to)| {
                if !r.contains(from.as_str()) {
                    return None;
                }
                let now = r.replace(from.as_str(), to);
                let i = (0..added.len()).find(|&i| !used[i] && added[i] == now)?;
                Some((i, (from.clone(), to.clone())))
            });
            if let Some((i, edit)) = made {
                used[i] = true;
                spelled += 2;
                named.get_or_insert(edit);
            } else if holds(&text, r) {
                spelled += 1;
            }
        }
        spelled += added
            .iter()
            .zip(&used)
            .filter(|(a, used)| !**used && holds(&text, a))
            .count();
    }
    let beyond = of.saturating_sub(spelled);
    (spelled > 0 && beyond * 100 <= of * (100 - SPELLED) && beyond <= BEYOND).then_some(Exactly {
        spelled,
        of,
        named,
    })
}

/// "1 file", "3 files".
fn files_count(n: usize) -> String {
    if n == 1 {
        "1 file".to_string()
    } else {
        format!("{n} files")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worth(files: &[File]) -> Due {
        due(files, &Handover::default(), DebriefsWhen::WorthOne)
    }

    fn with_lines(mut f: File, added: &[&str], removed: &[&str]) -> File {
        f.added_lines = added.iter().map(|s| s.to_string()).collect();
        f.removed_lines = removed.iter().map(|s| s.to_string()).collect();
        f
    }

    #[test]
    fn size_alone_is_never_a_reason() {
        let files = [
            File::new("src/retry.rs", Status::Modified, 180, 20),
            File::new("src/fetch.rs", Status::Modified, 50, 90),
        ];
        assert_eq!(
            worth(&files),
            Due::no(
                "Nothing in it looks like a choice to teach: your agent named none, and it adds no dependency (270 lines in 2 files)."
            )
        );
        // Sixty-five files are no more a reason.
        let many: Vec<File> = (0..65)
            .map(|i| File::new(&format!("docs/page{i}.md"), Status::Added, 40, 0))
            .collect();
        assert!(!worth(&many).due);
    }

    #[test]
    fn new_files_alone_are_not() {
        for path in [
            "src/retry.rs",
            "crates/store/migrations/0083_retries.sql",
            "tests/retry.rs",
            "docs/retry.md",
            ".github/workflows/ci.yml",
        ] {
            assert!(
                !worth(&[File::new(path, Status::Added, 80, 0)]).due,
                "{path}"
            );
        }
        // A new crate's manifest lists what it was made, or moved, with.
        let made = with_lines(
            File::new("v1/Cargo.toml", Status::Added, 2, 0),
            &["axum = \"0.8\"", "serde = \"1\""],
            &[],
        );
        assert!(!worth(&[made]).due);
        // A lockfile a tool wrote isn't either.
        let files = [File::new("web/bun.lock", Status::Added, 400, 0)];
        assert_eq!(worth(&files), Due::no("Only files a tool wrote changed."));
    }

    #[test]
    fn a_new_dependency_is_worth_a_debrief() {
        let cargo = with_lines(
            File::new("Cargo.toml", Status::Modified, 1, 0),
            &["rand = \"0.9\""],
            &[],
        );
        assert_eq!(
            worth(&[cargo]),
            Due::yes("It adds a dependency, rand, and which to use is a choice you could teach.")
        );
        let table = with_lines(
            File::new("crates/cli/Cargo.toml", Status::Modified, 2, 0),
            &[
                "tokio = { workspace = true }",
                "serde = { version = \"1\", features = [\"derive\"] }",
            ],
            &[],
        );
        assert_eq!(
            worth(&[table]),
            Due::yes(
                "It adds dependencies, serde and tokio, and which to use is a choice you could teach."
            )
        );
        let npm = with_lines(
            File::new("web/package.json", Status::Modified, 1, 0),
            &["    \"zod\": \"^3.23.8\","],
            &[],
        );
        assert_eq!(
            worth(&[npm]),
            Due::yes("It adds a dependency, zod, and which to use is a choice you could teach.")
        );
        // The project's own code, by where it is, is no library chosen.
        for own in [
            "kelve-graph-v1 = { path = \"v1\" }",
            "    \"@kelve/ui\": \"workspace:*\",",
            "    \"shared\": \"file:../shared\",",
        ] {
            let f = with_lines(File::new("Cargo.toml", Status::Modified, 1, 0), &[own], &[]);
            assert!(!worth(&[f]).due, "{own}");
        }
        let py = with_lines(
            File::new("requirements.txt", Status::Modified, 2, 0),
            &["httpx>=0.27", "# a comment"],
            &[],
        );
        assert_eq!(
            worth(&[py]),
            Due::yes("It adds a dependency, httpx, and which to use is a choice you could teach.")
        );
        let go = with_lines(
            File::new("go.mod", Status::Modified, 1, 0),
            &["\tgithub.com/google/uuid v1.6.0"],
            &[],
        );
        assert_eq!(
            worth(&[go]),
            Due::yes(
                "It adds a dependency, github.com/google/uuid, and which to use is a choice you could teach."
            )
        );
    }

    #[test]
    fn a_version_bump_is_not() {
        let bump = with_lines(
            File::new("Cargo.toml", Status::Modified, 1, 1),
            &["version = \"0.1.13\""],
            &["version = \"0.1.12\""],
        );
        let log = File::new("CHANGELOG.md", Status::Modified, 6, 0);
        assert_eq!(worth(&[bump, log]), Due::no("It only changes a version."));
        // A dependency's version moving isn't a new dependency.
        let moved = with_lines(
            File::new("Cargo.toml", Status::Modified, 1, 1),
            &["serde = \"1.0.200\""],
            &["serde = \"1.0.199\""],
        );
        assert_eq!(worth(&[moved]), Due::no("It only changes a version."));
        let npm = with_lines(
            File::new("package.json", Status::Modified, 1, 1),
            &["  \"version\": \"0.2.0\","],
            &["  \"version\": \"0.1.0\","],
        );
        assert_eq!(worth(&[npm]), Due::no("It only changes a version."));
    }

    #[test]
    fn a_new_command_alone_is_not() {
        let make = with_lines(
            File::new("Makefile", Status::Modified, 2, 0),
            &["fixtures:", "\t./scripts/fixtures.sh"],
            &[],
        );
        assert!(!worth(&[make]).due);
        let scripts = with_lines(
            File::new("web/package.json", Status::Modified, 1, 0),
            &["    \"size\": \"bun run build && du -sh dist\","],
            &[],
        );
        assert!(!worth(&[scripts]).due);
    }

    #[test]
    fn a_handover_that_names_a_decision_is_worth_a_debrief() {
        let files = [File::new("src/retry.rs", Status::Modified, 3, 1)];
        let said = Handover {
            said: "Capped the wait at 30 seconds. I chose a cap over a growing limit.".into(),
            messages: Vec::new(),
            ..Default::default()
        };
        let got = due(&files, &said, DebriefsWhen::WorthOne);
        assert!(got.due);
        assert_eq!(
            got.reason,
            "Your agent said it decided something, so there's a choice you could teach it from."
        );
        let weighed = Handover {
            said: "Used a loop rather than recursion.".into(),
            messages: Vec::new(),
            ..Default::default()
        };
        assert!(
            due(&files, &weighed, DebriefsWhen::WorthOne)
                .reason
                .contains("weighed one way against another")
        );
        // "Decision" alone, or "decides", is not a call it made.
        let plain = Handover {
            said: "Fixed the decision table's typo.".into(),
            messages: Vec::new(),
            ..Default::default()
        };
        assert!(!due(&files, &plain, DebriefsWhen::WorthOne).due);
        // Saying what else it could have done is weighing it.
        let could = Handover {
            said: "Dropped the uptime check. Could have kept a 15-minute one.".into(),
            ..Default::default()
        };
        assert!(
            due(&files, &could, DebriefsWhen::WorthOne)
                .reason
                .contains("weighed one way against another")
        );
        // A choice the person made is theirs, not one to teach the agent.
        for theirs in [
            "Moved v1 into its own crate, as Nathan chose.",
            "Kept the old names, as you asked.",
            "Went with SQLite like they wanted.",
        ] {
            let said = Handover {
                said: theirs.into(),
                ..Default::default()
            };
            assert!(!due(&files, &said, DebriefsWhen::WorthOne).due, "{theirs}");
        }
    }

    #[test]
    fn small_and_mechanical_work_is_not() {
        assert_eq!(worth(&[]), Due::no("Nothing changed."));
        assert_eq!(
            worth(&[File::new("src/a.rs", Status::Modified, 0, 0)]),
            Due::no("Nothing changed.")
        );
        let covered = Handover {
            covered: true,
            ..Default::default()
        };
        assert_eq!(
            due(&[], &covered, DebriefsWhen::WorthOne),
            Due::no("It's all in a debrief already.")
        );
        assert_eq!(
            due(&[], &covered, DebriefsWhen::Every),
            Due::no("It's all in a debrief already.")
        );
        assert!(
            worth(&[File::new("README.md", Status::Modified, 1, 1)])
                .reason
                .starts_with("Nothing in it looks like a choice to teach")
        );
        let mut spaces = File::new("src/a.rs", Status::Modified, 300, 280);
        spaces.whitespace_only = true;
        assert_eq!(worth(&[spaces]), Due::no("Only spacing changed."));
        let moved = File::new("src/old.rs", Status::Renamed, 0, 0);
        assert_eq!(worth(&[moved]), Due::no("It only moves files."));
        let built = [
            File::new("Cargo.lock", Status::Modified, 120, 40),
            File::new("web/dist/app.js", Status::Modified, 900, 880),
            File::new("web/src/api/gen/DebriefView.ts", Status::Added, 80, 0),
            File::new(
                "public/demo/assets/Change-CfFC1xM0.js",
                Status::Added,
                900,
                0,
            ),
            File::new("THIRD_PARTY_NOTICES.md", Status::Modified, 40, 2),
        ];
        assert_eq!(worth(&built), Due::no("Only files a tool wrote changed."));
        let shots = [
            File::new(
                "web/e2e/looks/screenshots/home-dark.png",
                Status::Modified,
                0,
                0,
            ),
            File::new(".github/assets/debrief-light.png", Status::Added, 0, 0),
        ];
        assert_eq!(
            worth(&shots),
            Due::no("Only screenshots and images changed.")
        );
    }

    #[test]
    fn merges_syncs_and_reverts_are_not() {
        let files = [File::new("src/retry.rs", Status::Added, 80, 0)];
        let merged = |commits: &[&str], uncommitted: bool| Handover {
            said: "Merged the fixes, choosing theirs over ours.".into(),
            commits: commits.iter().map(|c| c.to_string()).collect(),
            uncommitted,
            ..Default::default()
        };
        for commits in [
            &["Merge branch 'fix' into v2"][..],
            &[
                "Revert \"retry: back off\"",
                "merge v2-fixes: the review's fixes",
            ],
            &["sync with main"],
        ] {
            assert_eq!(
                due(&files, &merged(commits, false), DebriefsWhen::WorthOne),
                Due::no("It only merges, syncs or takes back work."),
                "{commits:?}"
            );
        }
        // Work of its own beside a merge is still work.
        assert!(
            due(
                &files,
                &merged(&["Merge branch 'fix'"], true),
                DebriefsWhen::WorthOne
            )
            .due
        );
        assert!(
            due(
                &files,
                &merged(&["Merge branch 'fix'", "retry: back off"], false),
                DebriefsWhen::WorthOne
            )
            .due
        );
    }

    fn said(messages: &[&str]) -> Handover {
        Handover {
            said: "I chose this.".into(),
            messages: messages.iter().map(|m| m.to_string()).collect(),
            ..Default::default()
        }
    }

    const RETRY: &[&str] = &[
        "pub fn backoff(attempt: u32) -> Duration {",
        "    let wait = Duration::from_millis(100 * 2u64.pow(attempt));",
        "    wait.min(Duration::from_secs(30))",
        "}",
    ];

    #[test]
    fn what_the_person_said_and_chose_comes_first() {
        let big = [with_lines(
            File::new("src/retry.rs", Status::Added, 4, 0),
            RETRY,
            &[],
        )];
        let pasted = format!(
            "Add this to src/retry.rs:\n\n```rust\n{}\n```",
            RETRY.join("\n")
        );
        assert_eq!(
            due(&big, &said(&[&pasted]), DebriefsWhen::WorthOne),
            Due::no(
                "Your messages already said exactly what to write: all 3 lines it changed are in them."
            )
        );
        let small = [File::new("README.md", Status::Modified, 1, 1)];
        assert!(due(&small, &Handover::default(), DebriefsWhen::Every).due);
        assert!(!due(&big, &Handover::default(), DebriefsWhen::OnlyAsked).due);
        // Every handover still needs something to have changed.
        assert!(!due(&[], &Handover::default(), DebriefsWhen::Every).due);
    }

    #[test]
    fn lines_the_messages_spelled_out_are_no_call_of_the_agents() {
        let file = |added: &[&str], removed: &[&str]| {
            with_lines(
                File::new(
                    "src/retry.rs",
                    Status::Modified,
                    added.len() as u32,
                    removed.len() as u32,
                ),
                added,
                removed,
            )
        };
        let check = |files: &[File], messages: &[&str]| {
            let written: Vec<&File> = files.iter().collect();
            let messages: Vec<String> = messages.iter().map(|m| m.to_string()).collect();
            said_exactly(&written, &messages)
        };
        // Pasted with other spacing, the lines are still the same.
        let pasted = "please add\n  pub fn backoff(attempt: u32)   -> Duration {\n let wait = Duration::from_millis(100 * 2u64.pow(attempt));\nwait.min(Duration::from_secs(30))\n}";
        let got = check(&[file(RETRY, &[])], &[pasted]).expect("said exactly");
        assert_eq!((got.spelled, got.of, got.named), (3, 3, None));
        // Without the messages, or with ones about something else, it's the
        // agent's work.
        assert_eq!(check(&[file(RETRY, &[])], &[]), None);
        assert_eq!(
            check(&[file(RETRY, &[])], &["Make the retries back off."]),
            None
        );
        // Most, but not enough: the agent wrote the rest.
        let more: Vec<&str> = RETRY
            .iter()
            .copied()
            .chain([
                "    log::warn!(\"retrying\");",
                "    metrics::count(\"retry\");",
            ])
            .collect();
        assert_eq!(check(&[file(&more, &[])], &[pasted]), None);
        // A little beyond is still what they said: 4 of 5, over two
        // messages; 3 of 4 isn't.
        let one: Vec<&str> = RETRY.iter().copied().chain(["    // capped"]).collect();
        assert_eq!(check(&[file(&one, &[])], &[pasted]), None);
        let traced = "and `tracing::debug!(attempt, \"backing off\");` first";
        let two: Vec<&str> = one
            .iter()
            .copied()
            .chain(["    tracing::debug!(attempt, \"backing off\");"])
            .collect();
        let got = check(&[file(&two, &[])], &[pasted, traced]).expect("a little beyond");
        assert_eq!((got.spelled, got.of), (4, 5));
        assert_eq!(
            got.reason(),
            "Your messages already said exactly what to write: 4 of the 5 lines it changed are in them."
        );
        // A line inside a longer word isn't the line.
        assert_eq!(check(&[file(&["x = 1"], &[])], &["max = 10"]), None);
        // Lines kelve didn't keep count against it.
        let mut cut = file(RETRY, &[]);
        cut.added = 40;
        assert_eq!(check(&[cut], &[pasted]), None);
    }

    #[test]
    fn an_edit_the_messages_named_is_no_call_of_the_agents() {
        let check = |files: &[File], messages: &[&str]| {
            let written: Vec<&File> = files.iter().collect();
            let messages: Vec<String> = messages.iter().map(|m| m.to_string()).collect();
            said_exactly(&written, &messages)
        };
        let timeout = |n: u32| {
            with_lines(
                File::new("src/client.rs", Status::Modified, n, n),
                &vec!["    .timeout(Duration::from_secs(60))"; n as usize],
                &vec!["    .timeout(Duration::from_secs(30))"; n as usize],
            )
        };
        for asked in [
            "Change `30` to `60` in the client's timeout.",
            "replace \"from_secs(30)\" with \"from_secs(60)\"",
            "s/from_secs(30)/from_secs(60)/g",
            "`30` -> `60`",
        ] {
            let got = check(&[timeout(3)], &[asked]).unwrap_or_else(|| panic!("{asked}"));
            assert_eq!((got.spelled, got.of), (6, 6), "{asked}");
            assert!(got.named.is_some(), "{asked}");
        }
        let got = check(&[timeout(1)], &["rename 30 to 60"]).expect("named bare");
        assert_eq!(
            got.reason(),
            "Your messages already said exactly what to write: change “30” to “60”, which is all 2 lines it changed."
        );
        // The edit named, and more besides.
        let mut more = timeout(1);
        more.added_lines
            .extend(["    .retries(5)".into(), "    .backoff(true)".into()]);
        more.added += 2;
        assert_eq!(check(&[more], &["Change `30` to `60`."]), None);
        // An edit that doesn't make the line that's there isn't it.
        assert_eq!(check(&[timeout(2)], &["Change `30` to `90`."]), None);
        // Through due, it's said in a sentence, before the size.
        let files: Vec<File> = (0..3)
            .map(|i| {
                let mut f = timeout(10);
                f.path = format!("src/client{i}.rs");
                f
            })
            .collect();
        let got = due(
            &files,
            &said(&["Change `30` to `60` everywhere."]),
            DebriefsWhen::WorthOne,
        );
        assert!(!got.due);
        assert!(got.reason.contains("change “30” to “60”"), "{}", got.reason);
    }
}
