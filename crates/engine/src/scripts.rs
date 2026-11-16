//! The scripts a project names, read from its own files so `npm run check`
//! or `make ci` can be read as what they run (`core::command::Scripts`):
//! the nearest `package.json`'s scripts and the nearest Makefile's
//! targets, from the folder a command runs in up to its repository's root.
//! Read only: nothing in them is ever run.

use std::path::Path;

use kelve_core::command::Scripts;

/// The most of a file that's read, in bytes: a `package.json` or Makefile
/// bigger than this is left alone.
const BIGGEST: u64 = 512 * 1024;

/// How many folders up from where a command runs are looked in, at most.
const UP: usize = 8;

/// The scripts of the project a folder is in: the nearest `package.json`
/// and Makefile from `dir` up, stopping at the repository's root (the
/// folder holding `.git`). Empty where there are none, or they can't be
/// read.
pub fn near(dir: &Path) -> Scripts {
    let mut scripts = Scripts::default();
    let (mut npm, mut make) = (false, false);
    for d in dir.ancestors().take(UP) {
        if !npm && let Some(text) = small(&d.join("package.json")) {
            scripts.npm = package_scripts(&text);
            npm = true;
        }
        if !make
            && let Some(text) = ["Makefile", "makefile", "GNUmakefile"]
                .iter()
                .find_map(|n| small(&d.join(n)))
        {
            scripts.make = makefile(&text);
            make = true;
        }
        if (npm && make) || d.join(".git").exists() {
            break;
        }
    }
    scripts
}

/// A file's text, when it's there and small enough.
fn small(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > BIGGEST {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// `package.json`'s scripts, by name: none when it isn't JSON.
fn package_scripts(text: &str) -> std::collections::BTreeMap<String, String> {
    let value: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    value
        .get("scripts")
        .and_then(serde_json::Value::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

/// A Makefile's targets, each as the commands it runs: its prerequisites
/// first, as `make <target>`, then its recipe, without `@`, `-` or `+`
/// before a line, its continued lines joined, and `$(MAKE)` as `make`.
/// Variables are otherwise left as written.
fn makefile(text: &str) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut out: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let mut current: Vec<String> = Vec::new();
    let joined = text.replace("\\\r\n", " ").replace("\\\n", " ");
    for line in joined.lines() {
        if let Some(recipe) = line.strip_prefix('\t') {
            let recipe = recipe
                .trim()
                .trim_start_matches(['@', '-', '+'])
                .replace("$(MAKE)", "make")
                .replace("${MAKE}", "make")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if recipe.is_empty() || recipe.starts_with('#') {
                continue;
            }
            for t in &current {
                out.entry(t.clone()).or_default().push(recipe.clone());
            }
            continue;
        }
        let line = line.split('#').next().unwrap_or_default();
        if line.trim().is_empty() {
            continue;
        }
        current.clear();
        let Some((targets, deps)) = line.split_once(':') else {
            continue;
        };
        // A variable (`X := y`, `X = a:b`), not a rule.
        if deps.starts_with('=') || targets.contains('=') {
            continue;
        }
        let deps = deps.trim_start_matches(':');
        let (deps, inline) = match deps.split_once(';') {
            Some((d, r)) => (d, Some(r.trim())),
            None => (deps, None),
        };
        for t in targets.split_whitespace().filter(|t| !t.starts_with('.')) {
            let entry = out.entry(t.to_string()).or_default();
            entry.extend(
                deps.split_whitespace()
                    .filter(|d| !d.contains('$') && !d.contains('%') && !d.contains('/'))
                    .map(|d| format!("make {d}")),
            );
            if let Some(r) = inline.filter(|r| !r.is_empty()) {
                entry.push(r.to_string());
            }
            current.push(t.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::tests::folder;
    use kelve_core::command::{Intent, intents};

    #[test]
    fn a_projects_scripts_are_read_from_its_nearest_files_up_to_its_root() {
        let root = folder(&[
            (".git/HEAD", "ref: refs/heads/main\n"),
            (
                "Makefile",
                "# kelve's\nCARGO := cargo\n.PHONY: ci lint\n\nci: lint test\n\t@echo ci\n\nlint:\n\t-$(CARGO) clippy \\\n\t  -- -D warnings\n\ntest: ; cargo test\nclean:\n\trm -rf target\n\t$(MAKE) -C web clean\n",
            ),
            (
                "web/package.json",
                r#"{ "name": "web", "scripts": { "check": "tsc --noEmit", "ship": "vite build && wrangler deploy", "odd": 3 } }"#,
            ),
            ("package.json", r#"{ "scripts": { "root": "echo root" } }"#),
        ]);
        let web = near(&root.join("web"));
        assert_eq!(web.npm["check"], "tsc --noEmit");
        assert!(!web.npm.contains_key("odd") && !web.npm.contains_key("root"));
        assert_eq!(web.make["ci"], ["make lint", "make test", "echo ci"]);
        assert_eq!(web.make["lint"], ["$(CARGO) clippy -- -D warnings"]);
        assert_eq!(web.make["test"], ["cargo test"]);
        assert_eq!(web.make["clean"], ["rm -rf target", "make -C web clean"]);
        assert!(!web.make.contains_key("CARGO") && !web.make.contains_key(".PHONY"));
        // A recipe kelve can't read (`$(CARGO)`) is read by its target's name.
        assert_eq!(intents("make ci", &web), [Intent::Tests, Intent::Lint]);
        assert_eq!(
            intents("npm run ship", &web),
            [Intent::Build, Intent::Deploy]
        );
        assert_eq!(intents("npm run check", &web), [Intent::Lint]);
        // Nothing past the repository's root, and nothing where there's
        // nothing.
        let alone = folder(&[
            ("a/.git/HEAD", "x"),
            ("package.json", r#"{"scripts":{"x":"y"}}"#),
        ]);
        assert_eq!(near(&alone.join("a")), Scripts::default());
        assert_eq!(near(Path::new("/nowhere/at/all")), Scripts::default());
    }

    #[test]
    fn a_broken_package_json_is_no_scripts() {
        let root = folder(&[(".git/HEAD", "x"), ("package.json", "{ not json")]);
        assert!(near(&root).npm.is_empty());
    }
}
