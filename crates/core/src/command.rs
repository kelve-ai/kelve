//! A shell command as kelve reads it, to know what the agent is about to
//! do: split into the commands it runs (`a && b`, `a; b`, `a | b`), each
//! without what only wraps it (`cd x`, `FOO=1`, `sudo`, `npx`, `uv run`,
//! `docker compose exec app`), and each read through one table, program
//! and subcommand, as an intent: running the tests, building, adding a
//! dependency, committing, pushing, rewriting history, deleting, and so
//! on. A script a project names (`npm run check`, `make ci`) is read
//! through what its `package.json` or Makefile says it runs, which the
//! engine reads for it (`Scripts`); kelve never runs it. A command that
//! only reads or searches (`ls`, `cat`, `git status`) has no intent. No IO,
//! and nothing panics on bad input.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::text::re;

/// What a command does, as far as the person's lines care: one of a small,
/// closed list. A command may do several (`cargo fmt && cargo test`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intent {
    /// Runs the tests.
    Tests,
    /// Builds or compiles.
    Build,
    /// Lints or type-checks, changing nothing.
    Lint,
    /// Formats the code.
    Format,
    /// Adds a dependency, or changes one the project has.
    Install,
    /// Makes a commit.
    Commit,
    /// Pushes to a remote.
    Push,
    /// Rewrites history: a reset, a rebase, an amended commit, a forced push.
    History,
    /// Deletes: files, a branch, uncommitted work, a table's rows, storage.
    Delete,
    /// Changes a database's schema.
    Migrate,
    /// Deploys or publishes.
    Deploy,
    /// Fetches from or sends to the network (`curl`, `wget`).
    Network,
    /// Anything else that does something.
    Other,
}

impl Intent {
    /// Every intent, in order.
    pub const ALL: [Intent; 13] = [
        Intent::Tests,
        Intent::Build,
        Intent::Lint,
        Intent::Format,
        Intent::Install,
        Intent::Commit,
        Intent::Push,
        Intent::History,
        Intent::Delete,
        Intent::Migrate,
        Intent::Deploy,
        Intent::Network,
        Intent::Other,
    ];

    /// As kelve writes it: `tests`, `build`, `delete`.
    pub fn name(self) -> &'static str {
        match self {
            Intent::Tests => "tests",
            Intent::Build => "build",
            Intent::Lint => "lint",
            Intent::Format => "format",
            Intent::Install => "install",
            Intent::Commit => "commit",
            Intent::Push => "push",
            Intent::History => "history",
            Intent::Delete => "delete",
            Intent::Migrate => "migrate",
            Intent::Deploy => "deploy",
            Intent::Network => "network",
            Intent::Other => "other",
        }
    }

    /// The intent a name means, as `name` writes it.
    pub fn parse(name: &str) -> Option<Intent> {
        Intent::ALL.into_iter().find(|i| i.name() == name.trim())
    }

    /// In plain words, after "before": "running the tests".
    pub fn shown(self) -> &'static str {
        match self {
            Intent::Tests => "running the tests",
            Intent::Build => "building",
            Intent::Lint => "linting or type-checking",
            Intent::Format => "formatting",
            Intent::Install => "adding a dependency",
            Intent::Commit => "committing",
            Intent::Push => "pushing",
            Intent::History => "rewriting history",
            Intent::Delete => "deleting anything",
            Intent::Migrate => "changing the database's schema",
            Intent::Deploy => "deploying",
            Intent::Network => "fetching from the network",
            Intent::Other => "running a command",
        }
    }
}

/// The scripts a project names, as its own files say, for reading `npm run
/// x` or `make x` as what they run: `package.json`'s scripts, and each of
/// the Makefile's targets as the commands it runs (its prerequisites first,
/// as `make <target>`). The engine reads them; nothing here runs one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scripts {
    /// `package.json`'s scripts, by name.
    pub npm: BTreeMap<String, String>,
    /// The Makefile's targets, by name, each the commands it runs.
    pub make: BTreeMap<String, Vec<String>>,
}

/// How deep a script that runs another is followed.
const DEEPEST: usize = 4;

/// The most of a command that's read, in characters.
const LONGEST: usize = 8_000;

/// What a command does, by intent, each once, in order: none for one that
/// only reads or searches. `cd app && cargo fmt && cargo test 2>&1 | tail`
/// is formatting and the tests.
pub fn intents(command: &str, scripts: &Scripts) -> Vec<Intent> {
    let mut out = Vec::new();
    read(command, scripts, 0, &mut out);
    out.sort();
    out.dedup();
    out
}

fn read(command: &str, scripts: &Scripts, depth: usize, out: &mut Vec<Intent>) {
    let command: String = command.chars().take(LONGEST).collect();
    for part in split(&command) {
        let words = words(part);
        let words = unwrap(&words);
        let Some((program, args)) = words.split_first() else {
            continue;
        };
        match table(&name_of(program), args) {
            Read::Looks => {}
            Read::Does(found) => out.extend(found),
            Read::Script(kind, name) => {
                let ran = match kind {
                    Kind::Npm => scripts.npm.get(&name).map(|s| vec![s.clone()]),
                    Kind::Make => scripts.make.get(&name).cloned(),
                };
                let mut theirs = Vec::new();
                if depth < DEEPEST {
                    for c in ran.iter().flatten() {
                        read(c, scripts, depth + 1, &mut theirs);
                    }
                }
                theirs.retain(|i| *i != Intent::Other);
                if theirs.is_empty() {
                    theirs = by_name(&name);
                }
                if theirs.is_empty() {
                    theirs.push(Intent::Other);
                }
                out.extend(theirs);
            }
        }
    }
}

/// The simple commands a command line runs, split at `&&`, `||`, `;`, `|`,
/// `&` and new lines outside quotes and `$(…)`, each trimmed of a
/// subshell's brackets; none empty.
pub fn split(command: &str) -> Vec<&str> {
    let bytes = command.as_bytes();
    let mut out = Vec::new();
    let (mut start, mut i) = (0, 0);
    let (mut quote, mut depth) = (None::<u8>, 0usize);
    while i < bytes.len() {
        let b = bytes[i];
        match (quote, b) {
            (Some(b'\''), b'\'') => quote = None,
            (Some(b'\''), _) => {}
            (_, b'\\') => i += 1,
            (Some(q), _) if b == q => quote = None,
            (Some(_), _) => {}
            (None, b'\'' | b'"' | b'`') => quote = Some(b),
            (None, b'$') if bytes.get(i + 1) == Some(&b'(') => {
                depth += 1;
                i += 1;
            }
            (None, b')') if depth > 0 => depth -= 1,
            (None, b';' | b'\n' | b'|' | b'&') if depth == 0 => {
                // `2>&1` and `&>` redirect: they don't end a command.
                let redirect = b == b'&'
                    && (bytes.get(i.wrapping_sub(1)) == Some(&b'>')
                        || bytes.get(i + 1) == Some(&b'>'));
                if !redirect {
                    out.push(&command[start..i]);
                    let pair = matches!(b, b'|' | b'&') && bytes.get(i + 1) == Some(&b);
                    if pair {
                        i += 1;
                    }
                    start = i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&command[start.min(command.len())..]);
    out.into_iter()
        .map(unbracket)
        .filter(|c| !c.is_empty())
        .collect()
}

/// A simple command without a subshell's or group's brackets round it,
/// or a `!` before it: `(cd x` is `cd x`, and `make)` is `make`, but
/// `echo $(date)` keeps its own.
fn unbracket(command: &str) -> &str {
    let mut c = command
        .trim()
        .trim_start_matches(['(', '{', '!', ' '])
        .trim();
    let count = |c: &str, b: char| c.chars().filter(|x| *x == b).count();
    while let Some(rest) = c.strip_suffix([')', '}']) {
        if count(c, ')') + count(c, '}') <= count(c, '(') + count(c, '{') {
            break;
        }
        c = rest.trim_end();
    }
    c
}

/// A command's words, as the shell splits them: at spaces outside quotes,
/// the quotes and escapes taken off, without redirections (`2>&1`, `>
/// out.txt`). `git -c user.name='Ada Lovelace' commit` is four.
pub fn words(command: &str) -> Vec<String> {
    let (mut out, mut word, mut quote, mut any) = (Vec::new(), String::new(), None, false);
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some('\''), '\'') => quote = None,
            (Some('\''), c) => word.push(c),
            (_, '\\') => {
                if let Some(n) = chars.next() {
                    word.push(n);
                    any = true;
                }
            }
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => word.push(c),
            (None, '\'' | '"') => (quote, any) = (Some(c), true),
            (None, c) if c.is_whitespace() => {
                if any {
                    out.push(std::mem::take(&mut word));
                }
                any = false;
            }
            (None, c) => {
                word.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(word);
    }
    without_redirects(out)
}

static REDIRECT: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d*|&)(>>?|<<?<?|>&|<&)(.*)$"));

/// Words without redirections: `2>&1`, `>/dev/null`, and `> out.txt`, the
/// file with it.
fn without_redirects(words: Vec<String>) -> Vec<String> {
    let mut out = Vec::with_capacity(words.len());
    let mut skip = false;
    for w in words {
        if skip {
            skip = false;
            continue;
        }
        match REDIRECT.captures(&w) {
            Some(c) => skip = c.get(3).is_some_and(|t| t.as_str().is_empty()),
            None => out.push(w),
        }
    }
    out
}

/// A program as the table knows it: its file's name, without a path or
/// `.exe` (`./node_modules/.bin/jest` is `jest`, `./gradlew` is `gradle`).
fn name_of(program: &str) -> String {
    let base = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let base = base.strip_suffix(".exe").unwrap_or(base).to_lowercase();
    match base.as_str() {
        "gradlew" => "gradle".into(),
        "mvnw" => "mvn".into(),
        "py" | "python3" | "python2" => "python".into(),
        "pip3" => "pip".into(),
        "docker-compose" => "docker compose".into(),
        b if b.starts_with("python3.") => "python".into(),
        _ => base,
    }
}

/// Whether a word is an environment variable's assignment: `FOO=bar`.
fn assigns(word: &str) -> bool {
    match word.split_once('=') {
        Some((name, _)) => {
            !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !name.starts_with(|c: char| c.is_ascii_digit())
        }
        None => false,
    }
}

/// Skips the flags at the start of `words`, and the value of each named in
/// `taking`: what's left.
fn past_flags<'w>(words: &'w [String], taking: &[&str]) -> &'w [String] {
    let mut i = 0;
    while let Some(w) = words.get(i) {
        if w == "--" {
            return &words[i + 1..];
        }
        if !w.starts_with('-') || w == "-" {
            break;
        }
        i += if taking.contains(&w.as_str()) { 2 } else { 1 };
    }
    words.get(i..).unwrap_or_default()
}

/// A command without what only wraps it: assignments before it, and
/// `sudo`, `time`, `env`, `npx`, `uv run`, `bundle exec`, `docker compose
/// exec <service>` and their like, however many deep.
pub fn unwrap(words: &[String]) -> &[String] {
    let mut w = words;
    for _ in 0..16 {
        while w.first().is_some_and(|x| assigns(x)) {
            w = &w[1..];
        }
        let Some(first) = w.first() else {
            return w;
        };
        let rest = &w[1..];
        let second = rest.first().map(String::as_str).unwrap_or_default();
        let next = match name_of(first).as_str() {
            "sudo" | "doas" => past_flags(rest, &["-u", "-g", "-C", "-D", "-h", "-p", "-U"]),
            "time" | "nohup" | "command" | "exec" | "builtin" | "caffeinate" | "stdbuf"
            | "unbuffer" | "chronic" => past_flags(rest, &[]),
            "nice" => past_flags(rest, &["-n"]),
            "env" => {
                let mut r = past_flags(rest, &["-u", "-C", "-S"]);
                while r.first().is_some_and(|x| assigns(x)) {
                    r = &r[1..];
                }
                if r.is_empty() {
                    return w;
                }
                r
            }
            "timeout" | "gtimeout" => {
                let r = past_flags(rest, &["-s", "-k", "--signal", "--kill-after"]);
                r.get(1..).unwrap_or_default()
            }
            "xargs" => past_flags(
                rest,
                &["-n", "-I", "-P", "-L", "-d", "-E", "-s", "-a", "--max-args"],
            ),
            "npx" | "bunx" | "pnpx" => past_flags(rest, &["-p", "--package", "-c"]),
            "uvx" | "pipx" if second != "install" => {
                let r = past_flags(rest, &["--from", "--with", "--python"]);
                match r.first().map(String::as_str) {
                    Some("run") => &r[1..],
                    _ => r,
                }
            }
            "pnpm" | "yarn" if matches!(second, "dlx" | "exec") => past_flags(&rest[1..], &[]),
            "npm" if matches!(second, "exec" | "x") => past_flags(&rest[1..], &["-p", "-c"]),
            "uv" | "poetry" | "pipenv" | "rye" | "mise" | "conda" | "micromamba"
                if matches!(second, "run" | "exec") =>
            {
                past_flags(
                    &rest[1..],
                    &["--with", "--python", "-p", "-n", "--name", "-e", "--env"],
                )
            }
            "bundle" | "bundler" if second == "exec" => past_flags(&rest[1..], &[]),
            "rustup" if second == "run" => rest.get(2..).unwrap_or_default(),
            "nix" if second == "develop" => match rest.iter().position(|x| x == "-c") {
                Some(at) => &rest[at + 1..],
                None => return w,
            },
            "direnv" if second == "exec" => rest.get(2..).unwrap_or_default(),
            "dotenv" => match rest.iter().position(|x| x == "--") {
                Some(at) => &rest[at + 1..],
                None => past_flags(rest, &["-e", "-c"]),
            },
            "docker" | "podman" if second == "exec" => {
                let r = past_flags(&rest[1..], &["-u", "-w", "-e", "--user", "--workdir"]);
                r.get(1..).unwrap_or_default()
            }
            "docker compose" if matches!(second, "exec" | "run") => {
                let r = past_flags(&rest[1..], &["-u", "-w", "-e", "--user", "--workdir"]);
                r.get(1..).unwrap_or_default()
            }
            "docker" | "podman"
                if second == "compose"
                    && matches!(rest.get(1).map(String::as_str), Some("exec" | "run")) =>
            {
                let r = past_flags(&rest[2..], &["-u", "-w", "-e", "--user", "--workdir"]);
                r.get(1..).unwrap_or_default()
            }
            "kubectl" if second == "exec" => match rest.iter().position(|x| x == "--") {
                Some(at) => &rest[at + 1..],
                None => return w,
            },
            _ => return w,
        };
        if next.is_empty() {
            return w;
        }
        w = next;
    }
    w
}

/// Which kind of project script a command names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Npm,
    Make,
}

/// What the table makes of one simple command.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Read {
    /// It only reads or searches.
    Looks,
    /// It does these.
    Does(Vec<Intent>),
    /// It runs a script the project names, read through what it runs.
    Script(Kind, String),
}

use Intent::*;

fn does(intents: &[Intent]) -> Read {
    Read::Does(intents.to_vec())
}

/// The words of a command that aren't flags.
fn plain(args: &[String]) -> Vec<&str> {
    args.iter()
        .map(String::as_str)
        .filter(|a| !a.starts_with('-'))
        .collect()
}

/// Whether any of `args` is one of `flags`.
fn has(args: &[String], flags: &[&str]) -> bool {
    args.iter().any(|a| {
        flags
            .iter()
            .any(|f| a == f || a.starts_with(&format!("{f}=")))
    })
}

/// Programs that only read or search: none of them is a moment to give a
/// line about running something.
const LOOKS: &[&str] = &[
    "cat",
    "bat",
    "less",
    "more",
    "head",
    "tail",
    "ls",
    "ll",
    "la",
    "tree",
    "grep",
    "egrep",
    "fgrep",
    "rg",
    "ag",
    "ack",
    "fd",
    "wc",
    "echo",
    "printf",
    "pwd",
    "which",
    "where",
    "whereis",
    "type",
    "file",
    "stat",
    "du",
    "df",
    "diff",
    "cmp",
    "jq",
    "yq",
    "awk",
    "sort",
    "uniq",
    "cut",
    "tr",
    "column",
    "nl",
    "date",
    "whoami",
    "uname",
    "id",
    "hostname",
    "ps",
    "top",
    "htop",
    "cd",
    "pushd",
    "popd",
    "true",
    "false",
    "sleep",
    "test",
    "[",
    "[[",
    "realpath",
    "dirname",
    "basename",
    "readlink",
    "history",
    "man",
    "tldr",
    "export",
    "set",
    "unset",
    "alias",
    "source",
    ".",
    "clear",
    "lsof",
    "free",
    "uptime",
    "printenv",
    "tee",
    "od",
    "xxd",
    "hexdump",
    "strings",
    "md5",
    "md5sum",
    "shasum",
    "sha256sum",
    "base64",
    "seq",
    "yes",
    "zcat",
    "open",
];

/// Reads one simple command, its program by name and its other words.
fn table(program: &str, args: &[String]) -> Read {
    let p = plain(args);
    let sub = p.first().copied().unwrap_or_default();
    let all = || args.join(" ");
    match program {
        p if LOOKS.contains(&p) => Read::Looks,
        "sed" | "perl" if !has(args, &["-i"]) && !args.iter().any(|a| a.starts_with("-i")) => {
            Read::Looks
        }
        "find" => {
            if has(args, &["-delete"])
                || args
                    .windows(2)
                    .any(|w| w[0].starts_with("-exec") && matches!(w[1].as_str(), "rm" | "unlink"))
            {
                does(&[Delete])
            } else {
                Read::Looks
            }
        }
        "rm" | "rmdir" | "unlink" | "shred" | "trash" | "srm" | "truncate" => does(&[Delete]),
        "curl" | "wget" | "http" | "https" | "xh" | "aria2c" | "httpie" => does(&[Network]),
        "git" => git(args),
        "gh" => match (sub, p.get(1).copied().unwrap_or_default()) {
            ("release", "create" | "upload") => does(&[Deploy]),
            ("pr", "merge") => does(&[Push]),
            ("repo" | "release", "delete") => does(&[Delete]),
            (
                "pr" | "issue" | "repo" | "run" | "release" | "api" | "auth" | "browse",
                "list" | "view" | "status" | "diff" | "checks" | "",
            ) => Read::Looks,
            _ => does(&[Other]),
        },
        "cargo" => cargo(args),
        "rustfmt" => does(&[Format]),
        "npm" | "pnpm" | "yarn" | "bun" => node(program, args),
        "deno" => match sub {
            "test" | "bench" => does(&[Tests]),
            "lint" | "check" => does(&[Lint]),
            "fmt" => does(&[Format]),
            "compile" | "bundle" => does(&[Build]),
            "add" | "install" if p.len() > 1 => does(&[Install]),
            "task" => Read::Script(Kind::Npm, p.get(1).copied().unwrap_or_default().into()),
            "publish" => does(&[Deploy]),
            _ => does(&[Other]),
        },
        "jest" | "vitest" | "mocha" | "ava" | "karma" | "jasmine" | "tap" | "playwright"
        | "cypress" | "pytest" | "py.test" | "tox" | "nox" | "rspec" | "phpunit" | "pest"
        | "ctest" | "behave" | "cucumber" | "cucumber-js" | "bats" => match (program, sub) {
            ("playwright", "install") => does(&[Other]),
            ("cypress", "open") => does(&[Other]),
            ("vitest", "bench") => does(&[Other]),
            _ => does(&[Tests]),
        },
        "node" if has(args, &["--test"]) => does(&[Tests]),
        "eslint" | "tslint" | "oxlint" | "stylelint" | "jshint" | "standard" | "xo"
        | "svelte-check" | "vue-tsc" | "flake8" | "pylint" | "mypy" | "pyright" | "pyflakes"
        | "pycodestyle" | "bandit" | "rubocop" | "standardrb" | "golangci-lint" | "staticcheck"
        | "revive" | "shellcheck" | "hadolint" | "phpstan" | "psalm" | "phpcs" | "swiftlint"
        | "ktlint" | "detekt" | "clang-tidy" | "cppcheck" | "credo" | "markdownlint"
        | "actionlint" | "tflint" | "yamllint" | "sqlfluff" | "cspell" | "knip" => {
            if has(args, &["--fix", "-a", "--autocorrect", "-A", "--format"])
                || (program == "swiftlint" && sub == "autocorrect")
            {
                does(&[Format])
            } else {
                does(&[Lint])
            }
        }
        "prettier" | "black" | "isort" | "autopep8" | "yapf" | "gofmt" | "goimports"
        | "clang-format" | "swiftformat" | "php-cs-fixer" | "dprint" | "taplo" | "shfmt"
        | "stylua" | "rufo" | "ormolu" | "scalafmt" | "elm-format" | "terraform-fmt" => {
            if has(
                args,
                &["--check", "-l", "--list-different", "--diff", "--dry-run"],
            ) {
                does(&[Lint])
            } else {
                does(&[Format])
            }
        }
        "ruff" => match sub {
            "format" if has(args, &["--check", "--diff"]) => does(&[Lint]),
            "format" => does(&[Format]),
            _ if has(args, &["--fix"]) => does(&[Format]),
            _ => does(&[Lint]),
        },
        "biome" | "rome" => match sub {
            "format" if !has(args, &["--write", "--apply"]) => does(&[Lint]),
            "format" => does(&[Format]),
            _ if has(args, &["--write", "--apply", "--fix"]) => does(&[Format]),
            _ => does(&[Lint]),
        },
        "tsc" => {
            if has(args, &["--noEmit", "--noemit"]) {
                does(&[Lint])
            } else {
                does(&[Build])
            }
        }
        "vite" | "next" | "nuxt" | "astro" | "remix" | "svelte-kit" | "parcel" | "ng"
            if sub == "build" =>
        {
            does(&[Build])
        }
        "ng" if sub == "test" => does(&[Tests]),
        "ng" if sub == "lint" => does(&[Lint]),
        "webpack" | "rollup" | "esbuild" | "tsup" | "swc" | "babel" | "ninja" | "gcc" | "g++"
        | "clang" | "clang++" | "cc" | "c++" | "rustc" | "javac" | "kotlinc" | "scalac"
        | "msbuild" | "ghc" => does(&[Build]),
        "turbo" | "nx" | "lerna" => {
            let task = match sub {
                "run" | "run-many" => p.get(1).copied().unwrap_or_default(),
                t => t,
            };
            let found = by_name(task);
            if found.is_empty() {
                does(&[Other])
            } else {
                Read::Does(found)
            }
        }
        "make" | "gmake" => {
            let targets: Vec<&str> = plain(past_flags(
                args,
                &["-C", "-f", "-j", "--directory", "--file"],
            ))
            .into_iter()
            .filter(|t| !t.contains('='))
            .collect();
            match targets.first() {
                Some(t) => Read::Script(Kind::Make, (*t).into()),
                None => does(&[Build]),
            }
        }
        "just" | "task" | "invoke" | "mage" | "earthly" => match by_name(sub) {
            found if found.is_empty() => does(&[Other]),
            found => Read::Does(found),
        },
        "cmake" if has(args, &["--build"]) => does(&[Build]),
        "meson" | "bazel" | "bazelisk" | "buck" | "buck2" | "pants" | "zig" | "swift" | "scons" => {
            match (sub, p.get(1).copied().unwrap_or_default()) {
                ("test", _) | ("build", "test") => does(&[Tests]),
                ("build" | "compile", _) => does(&[Build]),
                ("fmt", _) => does(&[Format]),
                _ => does(&[Other]),
            }
        }
        "xcodebuild" => {
            if args
                .iter()
                .any(|a| a == "test" || a == "test-without-building")
            {
                does(&[Tests])
            } else {
                does(&[Build])
            }
        }
        "go" => match sub {
            "test" => does(&[Tests]),
            "build" => does(&[Build]),
            "vet" => does(&[Lint]),
            "fmt" => does(&[Format]),
            "get" | "install" => does(&[Install]),
            _ => does(&[Other]),
        },
        "python" => python(args),
        "pip" | "pip3" => pip(args),
        "uv" => match sub {
            "add" => does(&[Install]),
            "pip" => pip(&args[1..]),
            "build" => does(&[Build]),
            "publish" => does(&[Deploy]),
            "lock" | "sync" | "venv" | "tool" | "python" => does(&[Other]),
            _ => does(&[Other]),
        },
        "pdm" | "hatch" if sub == "run" => {
            // Their `run` takes a script of the project's as often as a
            // program.
            let rest = past_flags(&args[1..], &["-e", "--env"]);
            let Some((script, more)) = rest.split_first() else {
                return does(&[Other]);
            };
            match table(&name_of(script), more) {
                Read::Looks | Read::Does(_) if !by_name(script).is_empty() => {
                    Read::Does(by_name(script))
                }
                found => found,
            }
        }
        "poetry" | "pdm" | "rye" | "hatch" => match sub {
            "add" => does(&[Install]),
            "update" | "upgrade" => does(&[Install]),
            "build" => does(&[Build]),
            "publish" => does(&[Deploy]),
            "test" => does(&[Tests]),
            "fmt" => does(&[Format]),
            "lint" => does(&[Lint]),
            _ => does(&[Other]),
        },
        "pipenv" | "conda" | "mamba" | "micromamba" | "brew" | "apt" | "apt-get" | "dnf"
        | "yum" | "pacman" | "apk" | "port" | "choco" | "winget" | "scoop" | "gem" => match sub {
            "install" | "add" | "upgrade" | "update" if p.len() > 1 || program == "gem" => {
                does(&[Install])
            }
            "uninstall" | "remove" | "purge" => does(&[Other]),
            _ => does(&[Other]),
        },
        "bundle" | "bundler" => match sub {
            "add" | "update" => does(&[Install]),
            _ => does(&[Other]),
        },
        "composer" => match sub {
            "require" | "update" | "upgrade" => does(&[Install]),
            "test" => does(&[Tests]),
            "run-script" | "run" => {
                Read::Script(Kind::Npm, p.get(1).copied().unwrap_or_default().into())
            }
            _ => does(&[Other]),
        },
        "rails" | "rake" => rails(args),
        "php" if p.first().is_some_and(|f| f.ends_with("artisan")) => artisan(&args[1..]),
        "artisan" => artisan(args),
        "mix" => match sub {
            "test" => does(&[Tests]),
            "compile" | "release" | "escript.build" => does(&[Build]),
            "format" if has(args, &["--check-formatted"]) => does(&[Lint]),
            "format" => does(&[Format]),
            "credo" | "dialyzer" => does(&[Lint]),
            "ecto.migrate" | "ecto.rollback" | "ecto.gen.migration" => does(&[Migrate]),
            "ecto.drop" => does(&[Delete]),
            "ecto.reset" => does(&[Delete, Migrate]),
            "hex.publish" => does(&[Deploy]),
            "deps.update" => does(&[Install]),
            _ => does(&[Other]),
        },
        "gradle" => jvm(args, true),
        "mvn" => jvm(args, false),
        "dotnet" => match (sub, p.get(1).copied().unwrap_or_default()) {
            ("test", _) => does(&[Tests]),
            ("build" | "publish" | "pack", _) => does(&[Build]),
            ("format", _) if has(args, &["--verify-no-changes"]) => does(&[Lint]),
            ("format", _) => does(&[Format]),
            ("add", "package" | "reference") => does(&[Install]),
            ("ef", "database") if args.iter().any(|a| a == "drop") => does(&[Delete]),
            ("ef", "database" | "migrations") => does(&[Migrate]),
            ("nuget", "push") => does(&[Deploy]),
            _ => does(&[Other]),
        },
        "swiftlint-autocorrect" => does(&[Format]),
        "psql" | "mysql" | "mariadb" | "sqlite3" | "sqlite" | "duckdb" | "mongosh" | "mongo"
        | "sqlcmd" | "clickhouse-client" | "cqlsh" | "redis-cli" | "cockroach" | "turso"
        | "wrangler-d1" => database(&all()),
        "prisma" => match (sub, p.get(1).copied().unwrap_or_default()) {
            ("migrate", "reset") => does(&[Delete, Migrate]),
            ("migrate", _) | ("db", "push") => does(&[Migrate]),
            ("db", "seed") => does(&[Other]),
            _ => does(&[Other]),
        },
        "drizzle-kit" => match sub {
            "push" | "migrate" | "generate" | "drop" => does(&[Migrate]),
            _ => does(&[Other]),
        },
        "knex" | "sequelize" | "typeorm" | "node-pg-migrate" | "db-migrate" | "migrate"
        | "golang-migrate" => {
            if all().contains("drop") {
                does(&[Delete])
            } else if all().contains("migrat") || matches!(sub, "up" | "down" | "redo") {
                does(&[Migrate])
            } else {
                does(&[Other])
            }
        }
        "alembic" | "goose" | "dbmate" | "atlas" | "liquibase" | "flyway" | "diesel" | "sqlx"
        | "sea-orm-cli" | "refinery" | "migrate-mongo" => match sub {
            "clean" | "drop" => does(&[Delete]),
            "database" if args.iter().any(|a| a == "drop") => does(&[Delete]),
            "database" if args.iter().any(|a| a == "reset") => does(&[Delete, Migrate]),
            "database" if args.iter().any(|a| a == "create") => does(&[Other]),
            "current" | "history" | "status" | "info" | "validate" | "heads" | "show" => {
                Read::Looks
            }
            "" => does(&[Other]),
            _ => does(&[Migrate]),
        },
        "terraform" | "tofu" | "terragrunt" | "pulumi" | "cdk" | "cdktf" | "sst" => match sub {
            "destroy" => does(&[Delete]),
            "apply" | "up" | "deploy" => does(&[Deploy]),
            "fmt" if has(args, &["-check"]) => does(&[Lint]),
            "fmt" => does(&[Format]),
            "validate" | "plan" | "preview" | "diff" | "synth" | "show" | "output" => {
                does(&[Other])
            }
            _ => does(&[Other]),
        },
        "kubectl" | "oc" => match sub {
            "delete" | "drain" => does(&[Delete]),
            "apply" | "create" | "replace" | "rollout" | "set" | "scale" | "patch" | "edit" => {
                does(&[Deploy])
            }
            "get" | "describe" | "logs" | "top" | "explain" | "diff" | "config" | "version" => {
                Read::Looks
            }
            _ => does(&[Other]),
        },
        "helm" => match sub {
            "install" | "upgrade" | "rollback" => does(&[Deploy]),
            "uninstall" | "delete" | "del" => does(&[Delete]),
            "list" | "ls" | "status" | "get" | "show" | "template" | "lint" => Read::Looks,
            _ => does(&[Other]),
        },
        "docker" | "podman" | "nerdctl" => docker(args),
        "docker compose" => compose(args),
        "aws" => {
            let action = p.get(1).copied().unwrap_or_default();
            if (sub == "s3" && matches!(action, "rm" | "rb"))
                || action.starts_with("delete")
                || action.starts_with("terminate")
                || action.starts_with("remove")
            {
                does(&[Delete])
            } else if action == "deploy" || action.starts_with("update-function") {
                does(&[Deploy])
            } else {
                does(&[Other])
            }
        }
        "gcloud" | "az" | "doctl" | "gsutil" | "firebase" | "supabase" | "heroku" | "railway"
        | "fly" | "flyctl" | "vercel" | "netlify" | "wrangler" | "serverless" | "sls" | "eb"
        | "render" | "cap" | "ansible-playbook" | "kamal" | "copilot" => {
            let words = plain(args);
            if words.iter().any(|w| {
                matches!(*w, "delete" | "rm" | "rb" | "destroy" | "remove" | "drop")
                    || w.starts_with("delete-")
            }) {
                does(&[Delete])
            } else if program == "ansible-playbook"
                || program == "vercel"
                    && !matches!(
                        sub,
                        "env" | "login" | "link" | "dev" | "logs" | "ls" | "pull"
                    )
                || words.iter().any(|w| {
                    matches!(
                        *w,
                        "deploy" | "publish" | "up" | "release" | "push" | "promote"
                    ) || w.starts_with("deploy:")
                })
            {
                does(&[Deploy])
            } else if words
                .iter()
                .any(|w| w.contains("migrat") || *w == "db:push")
            {
                does(&[Migrate])
            } else {
                does(&[Other])
            }
        }
        "twine" if sub == "upload" => does(&[Deploy]),
        "vsce" | "ovsx" if sub == "publish" => does(&[Deploy]),
        "manage.py" => django(args),
        "scp" | "rsync" | "ssh" | "sftp" | "ftp" => does(&[Network]),
        "git-filter-repo" | "bfg" => does(&[History]),
        "" => Read::Looks,
        _ => does(&[Other]),
    }
}

/// `git`, by its subcommand and flags.
fn git(args: &[String]) -> Read {
    let a = past_flags(
        args,
        &["-C", "-c", "--git-dir", "--work-tree", "--namespace"],
    );
    let Some((sub, rest)) = a.split_first() else {
        return Read::Looks;
    };
    let p = plain(rest);
    match sub.as_str() {
        "status" | "diff" | "log" | "show" | "blame" | "remote" | "rev-parse" | "ls-files"
        | "ls-tree" | "grep" | "describe" | "shortlog" | "reflog" | "cat-file" | "help"
        | "whatchanged" | "rev-list" | "name-rev" | "merge-base" | "for-each-ref" | "show-ref"
        | "var" | "version" => Read::Looks,
        "config" if has(rest, &["--get", "--list", "-l", "--get-all"]) => Read::Looks,
        "branch" if has(rest, &["-D", "-d", "--delete"]) => does(&[Delete]),
        "branch" if p.is_empty() || has(rest, &["--list", "-a", "-r", "-v", "-vv"]) => Read::Looks,
        "tag" if has(rest, &["-d", "--delete"]) => does(&[Delete]),
        "tag" if p.is_empty() || has(rest, &["-l", "--list"]) => Read::Looks,
        "stash" if matches!(p.first().copied(), Some("drop" | "clear")) => does(&[Delete]),
        "stash" if matches!(p.first().copied(), Some("list" | "show")) => Read::Looks,
        "commit" if has(rest, &["--amend"]) => does(&[Commit, History]),
        "commit" | "merge" | "revert" | "cherry-pick" => does(&[Commit]),
        "push" => {
            let mut found = vec![Push];
            if has(
                rest,
                &["-f", "--force", "--force-with-lease", "--force-if-includes"],
            ) || p.iter().any(|r| r.starts_with('+'))
            {
                found.push(History);
            }
            if has(rest, &["-d", "--delete"]) || p.iter().skip(1).any(|r| r.starts_with(':')) {
                found.push(Delete);
            }
            Read::Does(found)
        }
        "reset" => {
            let moves = has(rest, &["--hard", "--soft", "--keep", "--merge", "--mixed"])
                || p.iter().any(|r| {
                    r.contains('~')
                        || r.contains('^')
                        || r.starts_with("origin/")
                        || r.starts_with("upstream/")
                        || (r.len() >= 7 && r.chars().all(|c| c.is_ascii_hexdigit()))
                });
            if has(rest, &["--hard"]) {
                does(&[History, Delete])
            } else if moves {
                does(&[History])
            } else {
                does(&[Other])
            }
        }
        "rebase" | "filter-branch" | "filter-repo" | "replace" => does(&[History]),
        "clean" if !has(rest, &["-n", "--dry-run"]) => does(&[Delete]),
        "clean" => Read::Looks,
        "rm" => does(&[Delete]),
        "checkout"
            if rest.iter().any(|r| r == "--" || r == ".") || has(rest, &["-f", "--force"]) =>
        {
            does(&[Delete])
        }
        "restore" if !has(rest, &["--staged", "-S"]) || has(rest, &["--worktree", "-W"]) => {
            does(&[Delete])
        }
        "worktree" if matches!(p.first().copied(), Some("remove" | "prune")) => does(&[Delete]),
        "worktree" if matches!(p.first().copied(), Some("list")) => Read::Looks,
        "clone" | "fetch" | "pull" => does(&[Network]),
        _ => does(&[Other]),
    }
}

/// `cargo`, by its subcommand, past a toolchain (`cargo +nightly test`).
fn cargo(args: &[String]) -> Read {
    let a: Vec<String> = args
        .iter()
        .filter(|x| !x.starts_with('+'))
        .cloned()
        .collect();
    let a = past_flags(&a, &["-Z", "--config", "-C"]);
    let sub = a.first().map(String::as_str).unwrap_or_default();
    match sub {
        "test" | "t" | "nextest" | "llvm-cov" | "tarpaulin" | "miri" | "insta" | "mutants" => {
            does(&[Tests])
        }
        "build" | "b" | "check" | "c" | "rustc" => does(&[Build]),
        "clippy" if has(a, &["--fix"]) => does(&[Format]),
        "clippy" | "deny" | "audit" | "machete" | "udeps" | "semver-checks" => does(&[Lint]),
        "fmt" if has(a, &["--check"]) => does(&[Lint]),
        "fmt" => does(&[Format]),
        "fix" => does(&[Format]),
        "add" | "update" | "upgrade" | "install" => does(&[Install]),
        "publish" => does(&[Deploy]),
        "tree" | "metadata" | "search" | "version" | "locate-project" | "pkgid" | "--version" => {
            Read::Looks
        }
        _ => does(&[Other]),
    }
}

/// What `npm`, `pnpm`, `yarn` or `bun` runs, past its own flags: a script
/// of the project's, or one of its own commands.
fn node(program: &str, args: &[String]) -> Read {
    let a = past_flags(
        args,
        &[
            "--prefix",
            "-C",
            "--cwd",
            "--dir",
            "--filter",
            "-F",
            "-w",
            "--workspace",
        ],
    );
    let p = plain(a);
    let sub = p.first().copied().unwrap_or_default();
    let named = || p.get(1).copied().unwrap_or_default().to_string();
    let adds = p.len() > 1 && !has(a, &["-g", "--global"]);
    match sub {
        "" if program == "yarn" || program == "bun" => does(&[Other]),
        "" => Read::Looks,
        "run" | "run-script" | "rs" => Read::Script(Kind::Npm, named()),
        "test" | "t" | "tst" if program == "bun" => does(&[Tests]),
        "test" | "t" | "tst" => Read::Script(Kind::Npm, "test".into()),
        "start" => Read::Script(Kind::Npm, "start".into()),
        "add" => does(&[Install]),
        "install" | "i" | "in" if adds => does(&[Install]),
        "install" | "i" | "in" if has(a, &["-g", "--global"]) => does(&[Install]),
        "install" | "i" | "in" | "ci" | "rebuild" | "dedupe" | "prune" => does(&[Other]),
        "update" | "up" | "upgrade" | "upgrade-interactive" => does(&[Install]),
        "remove" | "rm" | "uninstall" | "un" | "unlink" => does(&[Other]),
        "publish" => does(&[Deploy]),
        "build" if program == "bun" => does(&[Build]),
        "ls" | "list" | "outdated" | "view" | "info" | "why" | "explain" | "audit" | "config"
        | "help" | "version" | "-v" | "--version" | "bin" | "root" | "whoami" | "pm" => Read::Looks,
        "exec" | "x" | "dlx" | "create" | "init" | "link" | "pack" | "login" | "logout"
        | "cache" | "set" | "patch" | "workspaces" => does(&[Other]),
        "workspace" if program == "yarn" => {
            let rest: Vec<String> = a.iter().skip(2).cloned().collect();
            node(program, &rest)
        }
        s if program == "bun" && (s.contains('.') || s.contains('/')) => does(&[Other]),
        s => Read::Script(Kind::Npm, s.into()),
    }
}

/// `python`: a module it runs (`python -m pytest`), or a script it knows
/// (`manage.py`).
fn python(args: &[String]) -> Read {
    let mut a = args;
    while let Some(flag) = a
        .first()
        .filter(|f| f.starts_with('-') && !matches!(f.as_str(), "-m" | "-c"))
    {
        a = &a[if matches!(flag.as_str(), "-X" | "-W") {
            2
        } else {
            1
        }
        .min(a.len())..];
    }
    match a.first().map(String::as_str) {
        Some("-m") => {
            let rest = a.get(2..).unwrap_or_default();
            match a.get(1).map(String::as_str).unwrap_or_default() {
                "pytest" | "unittest" | "nose2" | "tox" | "nox" | "doctest" => does(&[Tests]),
                "pip" => pip(rest),
                "mypy" | "pylint" | "flake8" | "pyright" | "ruff" | "bandit" => {
                    table(a.get(1).map(String::as_str).unwrap_or_default(), rest)
                }
                "black" | "isort" | "autopep8" => table("black", rest),
                "build" => does(&[Build]),
                "twine" => table("twine", rest),
                "alembic" => table("alembic", rest),
                "http.server" | "json.tool" | "venv" | "site" => does(&[Other]),
                _ => does(&[Other]),
            }
        }
        Some(script) if script.ends_with("manage.py") => django(&a[1..]),
        Some("-c") => does(&[Other]),
        _ => does(&[Other]),
    }
}

/// `pip install`: a package added, unless it's the project's own list
/// (`-r requirements.txt`) or itself (`-e .`).
fn pip(args: &[String]) -> Read {
    let p = plain(args);
    match p.first().copied() {
        Some("install") => {
            let own = has(args, &["-r", "--requirement", "-e", "--editable"])
                || p.get(1..).is_some_and(|r| r.iter().all(|x| *x == "."));
            if own || p.len() < 2 && !has(args, &["-U", "--upgrade"]) {
                does(&[Other])
            } else {
                does(&[Install])
            }
        }
        Some("list" | "show" | "freeze" | "check" | "index") => Read::Looks,
        _ => does(&[Other]),
    }
}

/// Django's `manage.py`.
fn django(args: &[String]) -> Read {
    match plain(args).first().copied().unwrap_or_default() {
        "migrate" | "makemigrations" | "sqlmigrate" => does(&[Migrate]),
        "flush" | "reset_db" => does(&[Delete]),
        "test" => does(&[Tests]),
        "showmigrations" | "check" | "diffsettings" => Read::Looks,
        "collectstatic" | "compilemessages" => does(&[Build]),
        _ => does(&[Other]),
    }
}

/// Rails's and Rake's tasks.
fn rails(args: &[String]) -> Read {
    let p = plain(args);
    let mut found = Vec::new();
    for t in &p {
        match *t {
            "test" | "spec" | "test:system" | "test:all" => found.push(Tests),
            "db:drop" | "db:purge" | "db:truncate_all" => found.push(Delete),
            "db:reset" | "db:schema:load" | "db:setup" => found.extend([Delete, Migrate]),
            t if t.starts_with("db:migrate") || t == "db:rollback" || t == "db:prepare" => {
                found.push(Migrate)
            }
            t if t.starts_with("assets:") => found.push(Build),
            "routes" | "about" | "stats" | "notes" | "db:version" => {}
            _ => {}
        }
    }
    if found.is_empty() {
        let routes = p
            .first()
            .is_some_and(|t| matches!(*t, "routes" | "about" | "stats" | "notes" | "db:version"));
        if routes {
            return Read::Looks;
        }
        found.push(Other);
    }
    Read::Does(found)
}

/// Laravel's `artisan`.
fn artisan(args: &[String]) -> Read {
    match plain(args).first().copied().unwrap_or_default() {
        "migrate:fresh" | "migrate:reset" | "migrate:refresh" => does(&[Delete, Migrate]),
        "db:wipe" => does(&[Delete]),
        m if m.starts_with("migrate") && m != "migrate:status" => does(&[Migrate]),
        "migrate:status" | "route:list" | "about" => Read::Looks,
        "test" => does(&[Tests]),
        _ => does(&[Other]),
    }
}

/// Gradle's tasks, or Maven's phases and goals: each one read.
fn jvm(args: &[String], gradle: bool) -> Read {
    let mut found = Vec::new();
    for t in plain(args) {
        let t = t.rsplit(':').next().unwrap_or(t).to_lowercase();
        let t = t.as_str();
        match t {
            "test"
            | "check"
            | "verify"
            | "integration-test"
            | "integrationtest"
            | "connectedcheck"
            | "connectedandroidtest" => found.push(Tests),
            "build" | "assemble" | "compile" | "package" | "jar" | "bootjar" | "war"
            | "compilejava" | "compilekotlin" | "shadowjar" | "assembledebug"
            | "assemblerelease" => found.push(Build),
            "install" if !gradle => found.push(Build),
            "spotlessapply" | "ktlintformat" | "apply" | "format" => found.push(Format),
            "spotlesscheck" | "ktlintcheck" | "detekt" | "lint" | "checkstyle" | "pmd" => {
                found.push(Lint)
            }
            "deploy" | "publish" | "publishtomavencentral" => found.push(Deploy),
            "flywaymigrate" | "migrate" | "update" => found.push(Migrate),
            "flywayclean" => found.push(Delete),
            "dependencies" | "tasks" | "projects" | "properties" | "tree" | "help" => {}
            _ => {}
        }
    }
    if found.is_empty() {
        found.push(Other);
    }
    Read::Does(found)
}

/// `docker`, by its subcommand.
fn docker(args: &[String]) -> Read {
    let a = past_flags(args, &["-H", "--host", "--context", "-c", "--config"]);
    let p = plain(a);
    match (
        p.first().copied().unwrap_or_default(),
        p.get(1).copied().unwrap_or_default(),
    ) {
        ("compose", _) => compose(&a[1..]),
        ("build", _) | ("buildx" | "image", "build" | "bake") => does(&[Build]),
        ("push", _) | ("image" | "buildx", "push") => does(&[Deploy]),
        ("rm" | "rmi" | "kill", _)
        | ("system" | "volume" | "image" | "container" | "network" | "builder", "prune" | "rm")
        | ("container" | "image", "remove") => does(&[Delete]),
        (
            "ps" | "images" | "logs" | "inspect" | "version" | "info" | "stats" | "top" | "port"
            | "history" | "diff",
            _,
        )
        | ("volume" | "image" | "container" | "network" | "context", "ls" | "inspect") => {
            Read::Looks
        }
        ("pull", _) => does(&[Network]),
        _ => does(&[Other]),
    }
}

/// `docker compose`, by its subcommand.
fn compose(args: &[String]) -> Read {
    let a = past_flags(
        args,
        &[
            "-f",
            "--file",
            "-p",
            "--project-name",
            "--profile",
            "--env-file",
        ],
    );
    match plain(a).first().copied().unwrap_or_default() {
        "build" => does(&[Build]),
        "down" if has(a, &["-v", "--volumes", "--rmi"]) => does(&[Delete]),
        "rm" => does(&[Delete]),
        "push" => does(&[Deploy]),
        "ps" | "logs" | "config" | "ls" | "images" | "top" | "version" => Read::Looks,
        "pull" => does(&[Network]),
        _ => does(&[Other]),
    }
}

static DROPS: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\b(drop|delete|truncate|deletemany|deleteone|flushall|flushdb|unlink)\b|\.(drop|remove|deleteMany|deleteOne)\(|\bdel\s",
    )
});
static SCHEMA: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)\b(alter|create)\s+(table|index|schema|type|view|column)\b|\badd\s+column\b")
});
static QUERIES: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\b(select|show|describe|explain|get|keys|scan|info|ping)\b|\\d\w*|\.(tables|schema|indexes)\b",
    )
});

/// A database's own command line, by what its query says: deleting rows
/// or tables, or changing the schema.
fn database(all: &str) -> Read {
    if DROPS.is_match(all) {
        does(&[Delete])
    } else if SCHEMA.is_match(all) {
        does(&[Migrate])
    } else if QUERIES.is_match(all) {
        Read::Looks
    } else {
        does(&[Other])
    }
}

/// What a script or task's name says it does, when what it runs can't be
/// read: `test:unit` the tests, `build` building, `db:migrate` migrating.
/// None when its name says nothing kelve knows.
fn by_name(name: &str) -> Vec<Intent> {
    let mut found = Vec::new();
    for part in name
        .to_lowercase()
        .split([':', '-', '_', '.', '/'])
        .filter(|p| !p.is_empty())
    {
        let intent = match part {
            "test" | "tests" | "spec" | "specs" | "e2e" | "unit" | "integration" | "coverage"
            | "cypress" | "playwright" | "vitest" | "jest" | "pytest" | "smoke" => Tests,
            "build" | "compile" | "bundle" | "dist" | "package" | "assemble" => Build,
            "lint" | "typecheck" | "types" | "tsc" | "check" | "clippy" | "eslint" | "vet" => Lint,
            "format" | "fmt" | "prettier" | "prettify" => Format,
            "deploy" | "release" | "publish" | "ship" => Deploy,
            "migrate" | "migration" | "migrations" => Migrate,
            "drop" | "purge" | "wipe" | "nuke" | "destroy" => Delete,
            _ => continue,
        };
        found.push(intent);
    }
    found.sort();
    found.dedup();
    found
}

#[cfg(test)]
mod tests;
