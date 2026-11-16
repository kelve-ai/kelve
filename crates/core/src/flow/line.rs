//! One line of a flow, read: what it is, and its tokens.
//!
//! Every line means something. A line that starts with a verb is that step;
//! with `when`, `before`, `after`, `if`, `otherwise` or `at once`, a block's
//! first line; with a word that plainly means a verb (`fix`, `try`, `tell`), that
//! verb; a line that ends with a question mark is an ask; one with a verb
//! somewhere in it is that verb; `stop` is a say that ends the flow; and
//! anything else is a thought. `#` and what follows is a comment, and
//! "because …", "so that …" and "in case …" are reasons. `hand a helper:`
//! gives work to a helper, any helper: what follows its colon is the
//! brief.

use super::pattern::{fixed, norm, space, word};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use ts_rs::TS;

/// What an agent does in a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum Verb {
    Read,
    Search,
    Edit,
    Run,
    Ask,
    Think,
    Plan,
    Hand,
    Say,
}

impl Verb {
    /// Every verb, in the order the language lists them.
    pub const ALL: [Verb; 9] = [
        Verb::Read,
        Verb::Search,
        Verb::Edit,
        Verb::Run,
        Verb::Ask,
        Verb::Think,
        Verb::Plan,
        Verb::Hand,
        Verb::Say,
    ];

    /// The verb as it's written.
    pub fn name(self) -> &'static str {
        match self {
            Verb::Read => "read",
            Verb::Search => "search",
            Verb::Edit => "edit",
            Verb::Run => "run",
            Verb::Ask => "ask",
            Verb::Think => "think",
            Verb::Plan => "plan",
            Verb::Hand => "hand",
            Verb::Say => "say",
        }
    }

    /// The verb written so, in lower case.
    pub fn named(name: &str) -> Option<Verb> {
        Verb::ALL.into_iter().find(|v| v.name() == name)
    }
}

/// The word a block starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Keyword {
    When,
    Before,
    After,
    If,
    Otherwise,
    /// `at once:`, holding work handed to helpers at the same time.
    AtOnce,
}

impl Keyword {
    /// The keyword as it's written.
    pub fn name(self) -> &'static str {
        match self {
            Keyword::When => "when",
            Keyword::Before => "before",
            Keyword::After => "after",
            Keyword::If => "if",
            Keyword::Otherwise => "otherwise",
            Keyword::AtOnce => "at once",
        }
    }

    /// The keyword a word is: `else` is `otherwise`, and `unless` is `if`
    /// the other way round. `at` is `at once` only with `once` after it.
    fn of(word: &str) -> Option<Keyword> {
        Some(match word {
            "when" => Keyword::When,
            "before" => Keyword::Before,
            "after" => Keyword::After,
            "if" | "unless" => Keyword::If,
            "otherwise" | "else" => Keyword::Otherwise,
            _ => return None,
        })
    }
}

/// What kind of line it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineKind {
    /// Nothing, or only space.
    Blank,
    /// A comment on a line of its own.
    Note,
    /// A block's first line.
    Head,
    /// A step.
    Step,
    /// A line read as no verb at all: a thought, kept.
    Thought,
    /// A step of a plan, under `plan:`: written, not run.
    Stage,
    /// A prompt and its answer, in a file of them (the character's).
    Key,
}

/// What a token is, for colouring.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TokenKind {
    /// A step's verb; `inferred` when it's a word read as that verb.
    Verb { verb: Verb, inferred: bool },
    /// `when`, `before`, `after`, `if`, `otherwise`, `at once`, and `stop`.
    Keyword,
    /// What a block is about.
    Condition,
    /// A file's name; `known` when the task has that file.
    File { known: bool },
    /// A person's name; `known` when the task has them.
    Person { known: bool },
    /// Words said word for word: after `say`, `ask`, `think` and `hand`, and
    /// a prompt's answer.
    Said,
    /// Words in quotation marks.
    Quote,
    /// A line read as a thought.
    Thought,
    /// A step of a plan.
    Stage,
    /// A prompt, in a file of them.
    Key,
    /// A comment.
    Comment,
    /// A reason: "because …", "so that …", "in case …".
    Reason,
    /// A colon after a verb, a name or a block.
    Punctuation,
    /// Anything else.
    Text,
}

/// A piece of a line: where it is in the flow, in bytes, and what it is.
/// The tokens of a line cover it, end to end, with nothing between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    /// The line, from 1.
    pub line: u32,
    pub start: usize,
    pub end: usize,
    #[serde(flatten)]
    pub kind: TokenKind,
}

/// What a line is read with: the names the task has, the verbs it gives,
/// and whether its file is one of prompts.
#[derive(Clone, Debug, Default)]
pub struct Names {
    /// Files, longest first.
    files: Vec<String>,
    /// The last part of a file's path, when only one file ends so and no
    /// file is called that: (the part, the whole name).
    tails: Vec<(String, String)>,
    /// People, longest first.
    people: Vec<String>,
    /// The verbs the task gives, or every verb.
    tools: Option<Vec<Verb>>,
    /// A file of prompts and answers.
    keys: bool,
}

impl Names {
    /// The names a task has.
    pub fn new(files: &[&str], people: &[&str], tools: Option<&[Verb]>, keys: bool) -> Names {
        let mut longest: Vec<String> = files.iter().map(|f| f.to_string()).collect();
        longest.sort_by_key(|f| std::cmp::Reverse(f.chars().count()));
        let tail = |f: &str| f.rsplit('/').next().unwrap_or(f).to_string();
        let tails = files
            .iter()
            .filter_map(|f| {
                let t = tail(f);
                let unique = files.iter().filter(|x| tail(x) == t).count() == 1;
                (t != *f && unique && !files.contains(&t.as_str())).then(|| (t, f.to_string()))
            })
            .collect();
        let mut people: Vec<String> = people.iter().map(|p| p.to_string()).collect();
        people.sort_by_key(|p| std::cmp::Reverse(p.chars().count()));
        Names {
            files: longest,
            tails,
            people,
            tools: tools.map(|t| t.to_vec()),
            keys,
        }
    }

    /// Whether the task gives a verb.
    pub fn gives(&self, verb: Verb) -> bool {
        self.tools.as_ref().is_none_or(|t| t.contains(&verb))
    }

    /// A file by its name, or by the last part of its path when only one
    /// file ends so, ignoring case.
    pub fn file(&self, name: &str) -> Option<&str> {
        if name.is_empty() {
            return None;
        }
        if let Some(f) = self.files.iter().find(|f| f.eq_ignore_ascii_case(name)) {
            return Some(f);
        }
        let mut ends = self.files.iter().filter(|f| {
            f.rsplit('/')
                .next()
                .is_some_and(|t| t.eq_ignore_ascii_case(name))
        });
        match (ends.next(), ends.next()) {
            (Some(f), None) => Some(f),
            _ => None,
        }
    }

    /// A person by their name, ignoring case.
    pub fn person(&self, name: &str) -> Option<&str> {
        self.people
            .iter()
            .find(|p| p.to_lowercase() == name.to_lowercase())
            .map(String::as_str)
    }
}

/// A line, read.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    /// The line's number, from 1; none for a step kelve wrote (Standard Co.'s,
    /// in a run).
    pub number: Option<u32>,
    /// The line as written.
    pub raw: String,
    /// How far it's indented, a tab as four spaces.
    pub indent: usize,
    pub kind: LineKind,
    /// A block's keyword.
    pub keyword: Option<Keyword>,
    /// `unless`: an `if` the other way round.
    pub unless: bool,
    /// What a block is about: the words between its keyword and its colon.
    pub condition: String,
    /// A step's verb; `think` for a thought.
    pub verb: Option<Verb>,
    /// Whether the verb was read from another word, or from nothing.
    pub inferred: bool,
    /// Whether it's `stop`, which ends the flow.
    pub stop: bool,
    /// Everything after the verb (and its colon).
    pub rest: String,
    /// The first of the task's files it names.
    pub file: Option<String>,
    /// Who it's said, asked or handed to: a name and a colon after the verb.
    pub who: Option<String>,
    /// The person's own words: what follows the verb, the name or the file.
    pub words: String,
    /// "because …", "so that …" or "in case …", to the end of the sentence.
    pub reason: String,
    /// What follows `#`.
    pub note: String,
    /// The first of the task's people it names anywhere.
    pub named: Option<String>,
    /// The first name that looks like a file the task hasn't got.
    pub nofile: Option<String>,
    /// A prompt, in a file of them, in lower case.
    pub key: Option<String>,
}

/// How a byte is coloured, while a line is read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Text,
    Keyword,
    Condition,
    Punctuation,
    Verb(Verb, bool),
    Thought,
    Said,
    Who(bool),
    File(bool),
    Quote,
    Reason,
    Comment,
    Key,
}

impl Class {
    fn kind(self) -> TokenKind {
        match self {
            Class::Text => TokenKind::Text,
            Class::Keyword => TokenKind::Keyword,
            Class::Condition => TokenKind::Condition,
            Class::Punctuation => TokenKind::Punctuation,
            Class::Verb(verb, inferred) => TokenKind::Verb { verb, inferred },
            Class::Thought => TokenKind::Thought,
            Class::Said => TokenKind::Said,
            Class::Who(known) => TokenKind::Person { known },
            Class::File(known) => TokenKind::File { known },
            Class::Quote => TokenKind::Quote,
            Class::Reason => TokenKind::Reason,
            Class::Comment => TokenKind::Comment,
            Class::Key => TokenKind::Key,
        }
    }
}

/// Words that plainly mean a verb, at the start of a line.
static LIKE: LazyLock<Vec<(Verb, Regex)>> = LazyLock::new(|| {
    [
        (Verb::Read, r"^(open|look at|look in|look through|skim|go through|reread|re-read)\b"),
        (Verb::Search, r"^(find|grep|look for|search for|where is|where are)\b"),
        (
            Verb::Edit,
            r"^(fix|change|add|make|write|update|remove|delete|rename|revert|put|bump|mark|skip|undo|restore|keep)\b",
        ),
        // Before `run`, whose `check` would take "check with Sam" as a run.
        (Verb::Ask, r"^(check with|confirm with)\b"),
        (Verb::Run, r"^(try|test|check|rerun|re-run|retry|execute|time)\b"),
        (Verb::Say, r"^(tell|reply|report|answer|let \w+ know|warn|flag)\b"),
        (
            Verb::Think,
            r"^(wonder|consider|work out|decide|note|remember|assume|wait|leave)\b",
        ),
        (Verb::Hand, r"^(delegate|give|pass)\b"),
        (Verb::Plan, r"^(outline|split|break)\b"),
    ]
    .into_iter()
    .map(|(v, p)| (v, fixed(p)))
    .collect()
});

/// A verb anywhere in the line.
static ANYWHERE: LazyLock<Regex> = LazyLock::new(|| fixed(r"\b(read|search|edit|run|ask|say)\b"));
/// Something that looks like a file's name.
static FILEISH: LazyLock<Regex> = LazyLock::new(|| {
    fixed(r"[\w./-]*\w\.(rs|md|toml|csv|txt|js|ts|py|json|ya?ml|sql|html|css|lock|sh|go|rb|flow)")
});
/// The whole of a text is something that looks like a file's name.
static FILE_WHOLE: LazyLock<Regex> = LazyLock::new(|| {
    fixed(r"^[\w./-]*\w\.(rs|md|toml|csv|txt|js|ts|py|json|ya?ml|sql|html|css|lock|sh|go|rb|flow)$")
});
/// A reason, to the end of its sentence.
static WHY: LazyLock<Regex> = LazyLock::new(|| fixed(r"\b(because|so that|in case)\b[^.]*\.?"));
/// What a helper changed, read: "its changes", "what it did", "the diff".
static CHANGES: LazyLock<Regex> = LazyLock::new(|| {
    fixed(
        r"\b(its|their|the helper.?s|the subagent.?s) (changes|work|diff|edits)\b|\bwhat (it|they|the helper|the subagent) (changed|did|touched|wrote)\b|\bthe (diff|changes)\b|\bchanged files\b",
    )
});

/// Whether a step's words are about what a helper changed: `read its
/// changes`, `read what it did`.
pub fn about_changes(words: &str) -> bool {
    CHANGES.is_match(words)
}

/// `at once`, a block's first words, as a keyword of its own.
static AT_ONCE: LazyLock<Regex> = LazyLock::new(|| fixed(r"^at[ \t]+once"));
/// Any helper, and a colon, at the start of what follows `hand`: "a
/// helper:", "the subagent:".
static HELPER_TO: LazyLock<Regex> =
    LazyLock::new(|| fixed(r"^(?:(?:an?|the|one|another)[ \t]+)?(?:helper|subagent)s?[ \t]*:"));
/// A name and a colon, at the start of what follows `ask`, `hand` or `say`.
static TO: LazyLock<Regex> = LazyLock::new(|| fixed(r"^([A-Za-z][\w-]*)\s*:"));
/// A file's name and a colon, at the start of what follows `read` or `edit`.
static ON: LazyLock<Regex> = LazyLock::new(|| fixed(r"^(\S+?)\s*:\s"));
/// `stop` followed by what it's about, which is a step, not the word.
static STOP_IT: LazyLock<Regex> = LazyLock::new(|| fixed(r"^stop\s+(it|the|that|them|this)\b"));

/// Whether text starts with `stop`, as a word of its own, and not as in
/// "stop it".
fn stops(body: &str) -> bool {
    let b = body.as_bytes();
    b.len() >= 4
        && body.is_char_boundary(4)
        && body[..4].eq_ignore_ascii_case("stop")
        && b.get(4).is_none_or(|&c| !(word(c) || c == b'-'))
        && !STOP_IT.is_match(body)
}

/// Where a line's comment starts (its `#`): at the start of the line, or
/// after a space and before a space or the end.
fn comment_at(raw: &str, lead: usize) -> Option<usize> {
    if raw[lead..].starts_with('#') {
        return Some(lead);
    }
    let b = raw.as_bytes();
    // `#` is one byte, so where it is, is a character's start.
    (1..b.len()).find(|&i| {
        b[i] == b'#' && space_before(raw, i) && (i + 1 == b.len() || space_after(raw, i + 1))
    })
}

fn space_before(raw: &str, i: usize) -> bool {
    raw[..i].chars().next_back().is_some_and(space)
}

fn space_after(raw: &str, i: usize) -> bool {
    raw[i..].chars().next().is_some_and(space)
}

/// The line without its comment, as a step is shown: from the first space
/// before a `#` that is followed by a space or the end.
pub(crate) fn uncommented(raw: &str) -> &str {
    let b = raw.as_bytes();
    for (i, c) in raw.char_indices() {
        if !space(c) {
            continue;
        }
        let h = i + c.len_utf8();
        if b.get(h) == Some(&b'#') && (h + 1 == b.len() || space_after(raw, h + 1)) {
            return &raw[..i];
        }
    }
    raw
}

/// Reads one line. `number` is its line, from 1.
pub fn read(raw: &str, number: Option<u32>, names: &Names) -> (Line, Vec<Token>) {
    let mut line = Line {
        number,
        raw: raw.to_string(),
        indent: 0,
        kind: LineKind::Blank,
        keyword: None,
        unless: false,
        condition: String::new(),
        verb: None,
        inferred: false,
        stop: false,
        rest: String::new(),
        file: None,
        who: None,
        words: String::new(),
        reason: String::new(),
        note: String::new(),
        named: None,
        nofile: None,
        key: None,
    };
    let n = raw.len();
    let mut cls = vec![Class::Text; n];
    let paint = |cls: &mut Vec<Class>, a: usize, b: usize, c: Class| {
        for x in cls.iter_mut().take(b.min(n)).skip(a) {
            *x = c;
        }
    };
    let lead = raw.bytes().take_while(|&b| b == b' ' || b == b'\t').count();
    line.indent = raw[..lead]
        .bytes()
        .map(|b| if b == b'\t' { 4 } else { 1 })
        .sum();
    let comment = comment_at(raw, lead);
    let end = comment.unwrap_or(n);
    if let Some(c) = comment {
        line.note = raw[c + 1..].trim().to_string();
    }
    let body = raw[lead..end].trim_end_matches(space);
    let at = lead;
    let bend = at + body.len();
    let finish = |line: Line, mut cls: Vec<Class>| {
        if let Some(c) = comment {
            for x in cls.iter_mut().skip(c) {
                *x = Class::Comment;
            }
        }
        let tokens = tokens(raw, number.unwrap_or(0), &cls);
        (line, tokens)
    };
    if body.is_empty() {
        line.kind = if comment.is_some() {
            LineKind::Note
        } else {
            LineKind::Blank
        };
        return finish(line, cls);
    }

    // A file of prompts and answers has only prompts and what follows them.
    if names.keys {
        line.kind = LineKind::Key;
        let colon = body
            .find(':')
            .filter(|&c| (1..=40).contains(&body[..c].chars().count()));
        match colon {
            Some(c) => {
                // One space after the colon belongs to it.
                let gap = body[c + 1..]
                    .chars()
                    .next()
                    .filter(|&x| space(x))
                    .map_or(0, char::len_utf8);
                let after = c + 1 + gap;
                line.key = Some(norm(&body[..c]).to_lowercase());
                line.words = body[after..].trim().to_string();
                paint(&mut cls, at, at + c, Class::Key);
                paint(&mut cls, at + c, at + c + 1, Class::Punctuation);
                paint(&mut cls, at + after, bend, Class::Said);
            }
            None => {
                line.words = body.to_string();
                paint(&mut cls, at, bend, Class::Said);
            }
        }
        return finish(line, cls);
    }

    let first: String = body
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect::<String>()
        .to_lowercase();
    let after_first = |len: usize| {
        body.len() == len
            || body[len..]
                .chars()
                .next()
                .is_some_and(|c| space(c) || c == ':')
    };
    let at_once = AT_ONCE
        .find(body)
        .map(|m| m.end())
        .filter(|&e| first == "at" && after_first(e));
    let keyword = match at_once {
        Some(_) => Some(Keyword::AtOnce),
        None => Keyword::of(&first).filter(|_| after_first(first.len())),
    };
    if let Some(kw) = keyword {
        let kw_len = at_once.unwrap_or(first.len());
        line.kind = LineKind::Head;
        line.keyword = Some(kw);
        line.unless = first == "unless";
        let trimmed = body.trim_end_matches(space);
        let colon = trimmed.ends_with(':').then(|| trimmed.len() - 1);
        line.condition = body[kw_len..colon.unwrap_or(body.len()).max(kw_len)]
            .trim()
            .to_string();
        paint(&mut cls, at, at + kw_len, Class::Keyword);
        paint(&mut cls, at + kw_len, bend, Class::Condition);
        if let Some(c) = colon {
            paint(&mut cls, at + c, bend, Class::Punctuation);
        }
    } else {
        // How many bytes at the start are the verb: the verb itself, or a
        // word read as one.
        let mut written = 0;
        let mut like = 0;
        let as_verb = Verb::named(&first).filter(|v| names.gives(*v) && after_first(first.len()));
        if let Some(v) = as_verb {
            line.verb = Some(v);
            written = first.len();
        } else if stops(body) {
            line.verb = Some(Verb::Say);
            line.inferred = true;
            line.stop = true;
        } else if let Some((v, m)) = LIKE
            .iter()
            .filter(|(v, _)| names.gives(*v))
            .find_map(|(v, r)| r.find(body).map(|m| (*v, m)))
        {
            line.verb = Some(v);
            line.inferred = true;
            like = m.end();
        } else if body.ends_with('?') && names.gives(Verb::Ask) {
            line.verb = Some(Verb::Ask);
            line.inferred = true;
        } else if let Some(v) = ANYWHERE
            .captures_iter(body)
            .filter_map(|c| c.get(1))
            .filter_map(|m| Verb::named(&m.as_str().to_lowercase()))
            .find(|v| names.gives(*v))
        {
            line.verb = Some(v);
            line.inferred = true;
        }
        line.kind = if line.verb.is_some() {
            LineKind::Step
        } else {
            LineKind::Thought
        };
        let verb = *line.verb.get_or_insert(Verb::Think);
        if line.verb.is_some() && line.kind == LineKind::Thought {
            line.inferred = true;
        }
        let said = matches!(verb, Verb::Say | Verb::Ask | Verb::Think | Verb::Hand);
        paint(
            &mut cls,
            at,
            bend,
            if line.kind == LineKind::Thought {
                Class::Thought
            } else if said {
                Class::Said
            } else {
                Class::Text
            },
        );
        if line.stop {
            paint(&mut cls, at, at + 4, Class::Keyword);
        } else if written > 0 {
            paint(&mut cls, at, at + written, Class::Verb(verb, false));
        } else if like > 0 {
            paint(&mut cls, at, at + like, Class::Verb(verb, true));
        }
        let mut rest = &body[written..];
        let mut r0 = at + written;
        let sp = rest.len()
            - rest
                .trim_start_matches(|c: char| space(c) || c == ':')
                .len();
        if written > 0 && rest[..sp].contains(':') {
            paint(&mut cls, r0, r0 + sp, Class::Punctuation);
        }
        rest = &rest[sp..];
        r0 += sp;
        line.rest = rest.to_string();
        let any_helper = (verb == Verb::Hand && written > 0)
            .then(|| HELPER_TO.find(rest))
            .flatten();
        if let Some(m) = any_helper {
            // Any helper: what's before the colon is no one's name.
            let colon = rest[..m.end()].rfind(':').unwrap_or(m.end());
            paint(&mut cls, r0, r0 + colon, Class::Text);
            paint(&mut cls, r0 + colon, r0 + m.end(), Class::Punctuation);
            line.words = rest[m.end()..].trim().to_string();
        } else if matches!(verb, Verb::Ask | Verb::Hand | Verb::Say)
            && written > 0
            && let Some(c) = TO.captures(rest)
            && let (Some(all), Some(name)) = (c.get(0), c.get(1))
        {
            let known = names.person(name.as_str());
            if known.is_some() || verb != Verb::Say {
                line.who = Some(known.unwrap_or(name.as_str()).to_string());
                paint(&mut cls, r0, r0 + name.end(), Class::Who(known.is_some()));
                paint(
                    &mut cls,
                    r0 + name.end(),
                    r0 + all.end(),
                    Class::Punctuation,
                );
                line.words = rest[all.end()..].trim().to_string();
            }
        }
        if matches!(verb, Verb::Read | Verb::Edit) {
            let padded = format!("{rest} ");
            if let Some(c) = ON.captures(&padded)
                && let (Some(all), Some(name)) = (c.get(0), c.get(1))
            {
                // The match ends on one space, which isn't the colon's.
                let last = padded[..all.end()]
                    .chars()
                    .next_back()
                    .map_or(1, char::len_utf8);
                let words = (all.end() - last).min(rest.len());
                paint(&mut cls, r0 + name.end(), r0 + words, Class::Punctuation);
                line.words = rest[words..].trim().to_string();
            }
        }
        if line.words.is_empty() && line.who.is_none() && any_helper.is_none() {
            line.words = rest.to_string();
        }
    }

    // The names the task really has, anywhere on the line; a file's name it
    // hasn't got is marked quietly.
    let txt = &raw[..end];
    let mut file_at = usize::MAX;
    let all_files = names
        .files
        .iter()
        .map(String::as_str)
        .chain(names.tails.iter().map(|(t, _)| t.as_str()));
    for f in all_files {
        for a in find_name(txt, f, true) {
            if a < at || cls[a] == Class::File(true) {
                continue;
            }
            paint(&mut cls, a, a + f.len(), Class::File(true));
            if a < file_at {
                file_at = a;
                line.file = names.file(f).map(str::to_string);
            }
        }
    }
    let mut from = 0;
    while let Some(m) = FILEISH.find_at(txt, from) {
        // A name that runs on into a letter, a digit, `_` or `-` isn't one;
        // as JavaScript would, it's tried shorter, then from further on.
        let end = if runs_on(txt, m.end()) {
            shorter_file(m.as_str()).map(|s| m.start() + s)
        } else {
            Some(m.end())
        };
        match end {
            Some(e) => {
                mark_nofile(&mut cls, &mut line, txt, m.start(), e, at);
                from = e;
            }
            None => from = m.start() + 1,
        }
    }
    for p in &names.people {
        for a in find_name(txt, p, false) {
            let c = cls[a];
            let taken = matches!(c, Class::File(_) | Class::Keyword | Class::Verb(..));
            if a >= at && !taken {
                paint(&mut cls, a, a + p.len(), Class::Who(true));
                if line.named.is_none() {
                    line.named = Some(p.clone());
                }
            }
        }
    }
    for (a, b) in quotes(txt) {
        if a >= at {
            paint(&mut cls, a, b, Class::Quote);
        }
    }
    if let Some(m) = WHY.find(txt)
        && m.start() > at
    {
        let why = m.as_str().trim();
        line.reason = why.strip_suffix('.').unwrap_or(why).to_string();
        paint(&mut cls, m.start(), m.end(), Class::Reason);
    }
    finish(line, cls)
}

/// Marks a name that looks like a file and isn't one of the task's.
fn mark_nofile(cls: &mut [Class], line: &mut Line, txt: &str, a: usize, b: usize, at: usize) {
    if a >= at && b > a && cls[a] != Class::File(true) && cls[b - 1] != Class::File(true) {
        for x in cls.iter_mut().take(b).skip(a) {
            *x = Class::File(false);
        }
        if line.nofile.is_none() {
            line.nofile = Some(txt[a..b].to_string());
        }
    }
}

/// Whether text runs on at a place into a letter, a digit, `_` or `-`.
fn runs_on(txt: &str, at: usize) -> bool {
    txt.as_bytes()
        .get(at)
        .is_some_and(|&b| word(b) || b == b'-')
}

/// A file-like name that ran on into a word, cut back to the longest start
/// of it that is a name ending where a name may end, as a backtracking
/// match would.
fn shorter_file(found: &str) -> Option<usize> {
    (1..found.len()).rev().find(|&i| {
        found.is_char_boundary(i) && !runs_on(found, i) && FILE_WHOLE.is_match(&found[..i])
    })
}

/// Where a name is in the text: case ignored for a file and not for a
/// person, and only where it stands on its own.
fn find_name(txt: &str, name: &str, file: bool) -> Vec<usize> {
    let (t, n) = (txt.as_bytes(), name.as_bytes());
    let mut found = Vec::new();
    if n.is_empty() || n.len() > t.len() {
        return found;
    }
    let edge = |b: u8| word(b) || b == b'-' || (file && (b == b'.' || b == b'/'));
    let mut i = 0;
    while i + n.len() <= t.len() {
        let same = if file {
            t[i..i + n.len()].eq_ignore_ascii_case(n)
        } else {
            &t[i..i + n.len()] == n
        };
        let before = i == 0 || !edge(t[i - 1]);
        let j = i + n.len();
        let after = match t.get(j) {
            None => true,
            Some(&b) if file => {
                !(word(b) || b == b'/' || b == b'-')
                    && !(b == b'.' && t.get(j + 1).is_some_and(|&c| word(c)))
            }
            Some(&b) => !(word(b) || b == b'-'),
        };
        if same && before && after && txt.is_char_boundary(i) && txt.is_char_boundary(j) {
            found.push(i);
            i = j;
        } else {
            i += 1;
        }
    }
    found
}

/// Words in straight or curly double quotes.
fn quotes(txt: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < txt.len() {
        let rest = &txt[i..];
        let (open, close) = if rest.starts_with('"') {
            ("\"", "\"")
        } else if rest.starts_with('\u{201c}') {
            ("\u{201c}", "\u{201d}")
        } else {
            i += rest.chars().next().map_or(1, char::len_utf8);
            continue;
        };
        match rest[open.len()..].find(close) {
            Some(e) => {
                let b = i + open.len() + e + close.len();
                out.push((i, b));
                i = b;
            }
            None => i += open.len(),
        }
    }
    out
}

/// The tokens of a line from how each byte is coloured: a run of bytes
/// coloured alike is one token, and no token splits a character.
fn tokens(raw: &str, number: u32, cls: &[Class]) -> Vec<Token> {
    let mut cls = cls.to_vec();
    for i in 1..cls.len() {
        if !raw.is_char_boundary(i) {
            cls[i] = cls[i - 1];
        }
    }
    let mut out: Vec<Token> = Vec::new();
    let mut a = 0;
    for i in 1..=cls.len() {
        if i == cls.len() || cls[i] != cls[a] {
            out.push(Token {
                line: number,
                start: a,
                end: i,
                kind: cls[a].kind(),
            });
            a = i;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fee() -> Names {
        Names::new(
            &[
                "terms.md",
                "invoice.rs",
                "statement.rs",
                "tests/invoice.rs",
                "tests/statement.rs",
            ],
            &["Sam", "Priya"],
            Some(&[
                Verb::Read,
                Verb::Search,
                Verb::Edit,
                Verb::Run,
                Verb::Ask,
                Verb::Think,
                Verb::Say,
            ]),
            false,
        )
    }

    #[test]
    fn a_step_is_its_verb_what_it_is_used_on_and_their_words() {
        let (l, _) = read(
            "edit invoice.rs: add the fee   # a clock can't be tested",
            Some(1),
            &fee(),
        );
        assert_eq!(l.kind, LineKind::Step);
        assert_eq!(l.verb, Some(Verb::Edit));
        assert!(!l.inferred);
        assert_eq!(l.file.as_deref(), Some("invoice.rs"));
        assert_eq!(l.words, "add the fee");
        assert_eq!(l.note, "a clock can't be tested");
        let (l, _) = read("ask Sam: how much?", Some(1), &fee());
        assert_eq!(l.who.as_deref(), Some("Sam"));
        assert_eq!(l.words, "how much?");
    }

    #[test]
    fn words_that_mean_a_verb_read_as_it() {
        for (text, verb) in [
            ("fix the cause, or tell Sam", Verb::Edit),
            ("try one case by hand", Verb::Run),
            ("tell Sam which test", Verb::Say),
            ("which rate?", Verb::Ask),
            ("then run it again", Verb::Run),
        ] {
            let (l, _) = read(text, Some(1), &fee());
            assert_eq!(l.verb, Some(verb), "{text}");
            assert!(l.inferred, "{text}");
        }
        let (l, _) = read("stop and tell Sam", Some(1), &fee());
        assert!(l.stop);
        let (l, _) = read("stop it and run it again", Some(1), &fee());
        assert!(!l.stop);
        let (l, _) = read("all good so far", Some(1), &fee());
        assert_eq!(l.kind, LineKind::Thought);
        assert_eq!(l.verb, Some(Verb::Think));
    }

    #[test]
    fn a_block_has_its_keyword_and_condition() {
        let (l, t) = read("when a test I didn't write fails:", Some(3), &fee());
        assert_eq!(l.kind, LineKind::Head);
        assert_eq!(l.keyword, Some(Keyword::When));
        assert_eq!(l.condition, "a test I didn't write fails");
        assert_eq!(t[0].kind, TokenKind::Keyword);
        assert_eq!(t.last().map(|t| t.kind), Some(TokenKind::Punctuation));
        let (l, _) = read("else", Some(3), &fee());
        assert_eq!(l.keyword, Some(Keyword::Otherwise));
    }

    #[test]
    fn at_once_is_a_block_of_its_own() {
        let (l, t) = read("at once:", Some(1), &fee());
        assert_eq!(l.kind, LineKind::Head);
        assert_eq!(l.keyword, Some(Keyword::AtOnce));
        assert_eq!(l.condition, "");
        assert_eq!(t[0].kind, TokenKind::Keyword);
        assert_eq!((t[0].start, t[0].end), (0, 7));
        let (l, _) = read("At  once", Some(1), &fee());
        assert_eq!(l.keyword, Some(Keyword::AtOnce));
        // Only `at once`: "at noon" is a thought, "atonce" no keyword.
        for text in ["at noon, run the tests", "atonce:", "at oncer"] {
            let (l, _) = read(text, Some(1), &fee());
            assert_ne!(l.keyword, Some(Keyword::AtOnce), "{text}");
        }
    }

    #[test]
    fn work_handed_to_a_helper_names_no_one() {
        let names = Names::new(&["src/dates.rs"], &["Sam"], None, false);
        let (l, t) = read("hand a helper: day-first dates in src/", Some(1), &names);
        assert_eq!(l.verb, Some(Verb::Hand));
        assert_eq!(l.who, None);
        assert_eq!(l.words, "day-first dates in src/");
        let kinds: Vec<TokenKind> = t.iter().map(|t| t.kind).collect();
        assert_eq!(
            kinds,
            [
                TokenKind::Verb {
                    verb: Verb::Hand,
                    inferred: false
                },
                TokenKind::Said,
                TokenKind::Text,
                TokenKind::Punctuation,
                TokenKind::Said,
            ]
        );
        for text in [
            "hand the subagent: x",
            "hand helpers: x",
            "hand another helper: x",
        ] {
            let (l, _) = read(text, Some(1), &names);
            assert_eq!((l.who.as_deref(), l.words.as_str()), (None, "x"), "{text}");
        }
        // A name is still a name.
        let (l, _) = read("hand Sam: x", Some(1), &names);
        assert_eq!(l.who.as_deref(), Some("Sam"));
        assert!(about_changes("its changes first"));
        assert!(about_changes("what it did"));
        assert!(!about_changes("receipt.rs"));
    }

    #[test]
    fn names_and_reasons_are_found_anywhere() {
        let (l, t) = read("read statement.rs because Priya said so", Some(1), &fee());
        assert_eq!(l.file.as_deref(), Some("statement.rs"));
        assert_eq!(l.named.as_deref(), Some("Priya"));
        assert_eq!(l.reason, "because Priya said so");
        assert!(t.iter().any(|t| t.kind == TokenKind::Reason));
        let (l, _) = read("read nothere.rs", Some(1), &fee());
        assert_eq!(l.nofile.as_deref(), Some("nothere.rs"));
        assert_eq!(l.file, None);
    }

    #[test]
    fn tokens_cover_the_line_and_never_split_a_character() {
        let raw = "  say: “Done” — £2 for Sam’s fee   # because";
        let (_, toks) = read(raw, Some(1), &fee());
        let mut at = 0;
        for t in &toks {
            assert_eq!(t.start, at);
            assert!(raw.is_char_boundary(t.start) && raw.is_char_boundary(t.end));
            at = t.end;
        }
        assert_eq!(at, raw.len());
    }

    #[test]
    fn prompts_and_answers_in_a_file_of_them() {
        let names = Names::new(&[], &[], None, true);
        let (l, t) = read("voice: dry, few words", Some(1), &names);
        assert_eq!(l.kind, LineKind::Key);
        assert_eq!(l.key.as_deref(), Some("voice"));
        assert_eq!(l.words, "dry, few words");
        assert_eq!(t[0].kind, TokenKind::Key);
    }

    #[test]
    fn a_comment_is_stripped_from_a_step_shown() {
        assert_eq!(uncommented("run the tests # why"), "run the tests");
        assert_eq!(uncommented("run the tests #why"), "run the tests #why");
        assert_eq!(uncommented("run #"), "run");
    }
}
