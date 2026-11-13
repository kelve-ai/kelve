//! The persona as the agent is given it: its lines (`core::line`), and
//! its character, chosen and staged at the moments they apply.
//!
//! Choosing is plain code over the lines, with no model, no embeddings and
//! no network, so the hook answers in milliseconds (`choose`): triggers
//! first, then the words of what the person asked against each line's
//! situations, sentence and reason, with a floor below which nothing is
//! sent. At most three lines at one moment, each once a session, and
//! nothing when nothing matches. As a session starts, the character's
//! paragraph and each line's sentence, said to the agent as instructions
//! under kelve's lead, which says whose they are (`say`). The person's
//! sessions choose and say through here (`server::persona`). No IO.

use serde::{Deserialize, Serialize};

use crate::line::{Form, Line, State, Triggers, render};

/// Whether the agent's tool call matches a line's triggers: a file pattern
/// on its file, or the tool and command patterns, each that's set, on its
/// tool and command. A pattern that doesn't parse matches nothing.
fn fire(t: &Triggers, file: Option<&str>, tool: Option<&str>, command: Option<&str>) -> bool {
    if let Some(f) = file
        && t.files.iter().any(|p| glob(p, f))
    {
        return true;
    }
    if t.tool.is_none() && t.command.is_none() {
        return false;
    }
    let on = |pattern: &Option<String>, text: Option<&str>| match pattern {
        None => true,
        Some(p) => text.is_some_and(|t| matches(p, t)),
    };
    // A command pattern needs a command: a tool alone is too loose.
    (t.command.is_none() || command.is_some()) && on(&t.tool, tool) && on(&t.command, command)
}

/// A pattern, as a regular expression, matched case-blind; never one too
/// big to build.
fn matches(pattern: &str, text: &str) -> bool {
    compiled(pattern).is_some_and(|r| r.is_match(text))
}

/// The most a pattern may take once compiled, in bytes: small, so testing a
/// hundred of them at a tool call stays in milliseconds.
const PATTERN_SIZE: usize = 1 << 16;

/// A pattern compiled, case-blind, within the size limit: none for one
/// that doesn't compile. Each is compiled once in a process, and kept while
/// there are few, so the hook's moments stay in milliseconds with a
/// hundred lines.
fn compiled(pattern: &str) -> Option<regex::Regex> {
    type Kept = std::collections::HashMap<String, Option<regex::Regex>>;
    static KEPT: std::sync::LazyLock<std::sync::Mutex<Kept>> =
        std::sync::LazyLock::new(Default::default);
    let key = pattern.to_string();
    if let Ok(kept) = KEPT.lock()
        && let Some(r) = kept.get(&key)
    {
        return r.clone();
    }
    let r = regex::RegexBuilder::new(pattern)
        .case_insensitive(true)
        .size_limit(PATTERN_SIZE)
        .dfa_size_limit(PATTERN_SIZE)
        .build()
        .ok();
    if let Ok(mut kept) = KEPT.lock() {
        if kept.len() >= 2_000 {
            kept.clear();
        }
        kept.insert(key, r.clone());
    }
    r
}

fn live(l: &Line) -> bool {
    l.state == State::Active && !l.sentence.trim().is_empty()
}

// ---------------------------------------------------------------- the stage

/// The moments the stage speaks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// The session starts.
    Start,
    /// The agent compacted its conversation: what it was given is gone.
    Compacted,
    /// The person sent a message.
    Prompt,
    /// The agent is about to use a tool, where it takes text then; else
    /// it just read or edited a file, or ran a command.
    Tool,
}

impl When {
    /// How the moment is kept with what it gave (`persona_given`).
    pub fn name(self) -> &'static str {
        match self {
            When::Start => "start",
            When::Compacted => "compacted",
            When::Prompt => "prompt",
            When::Tool => "tool",
        }
    }

    /// Whether a record is given whole then, not as one line.
    pub fn whole(self) -> bool {
        matches!(self, When::Prompt | When::Tool)
    }

    /// The moment the hook's is, for the stage: none for one it says
    /// nothing at. After a tool only where the agent takes no text before
    /// one (`before`).
    pub fn of(what: &str, before: bool) -> Option<When> {
        Some(match what {
            "start" => When::Start,
            "compacted" => When::Compacted,
            "prompt" => When::Prompt,
            "before" => When::Tool,
            "read" | "edit" | "ran" if !before => When::Tool,
            _ => return None,
        })
    }
}

/// A moment in the agent's work, as the stage reads it.
#[derive(Clone, Copy, Debug)]
pub struct Moment<'a> {
    pub when: When,
    /// The folder it works in: its repository's root, where it's in one.
    pub root: &'a str,
    /// The file it's about to use, or just read or edited, absolute or from
    /// the root.
    pub file: Option<&'a str>,
    pub tool: Option<&'a str>,
    pub command: Option<&'a str>,
    /// What the person asked, at their message.
    pub asked: Option<&'a str>,
    /// The tool call's id, as the agent names it, when its event says.
    pub call: Option<&'a str>,
    /// At the person's message: the records SQLite's text search found,
    /// the only ones chosen whole then; none for every record.
    pub found: Option<&'a [i64]>,
}

impl<'a> Moment<'a> {
    /// A moment in the folder at `root`, with nothing else known.
    pub fn new(when: When, root: &'a str) -> Moment<'a> {
        Moment {
            when,
            root,
            file: None,
            tool: None,
            command: None,
            asked: None,
            call: None,
            found: None,
        }
    }

    /// The file, from the root.
    fn rel(&self) -> Option<&str> {
        let f = self.file?;
        let root = self.root.trim_end_matches('/');
        Some(
            f.strip_prefix(root)
                .and_then(|r| r.strip_prefix('/'))
                .filter(|_| !root.is_empty())
                .unwrap_or(f),
        )
    }
}

/// What a session was given of a line since its last compaction: one
/// line, or the whole of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Given {
    pub line: i64,
    pub whole: bool,
}

/// How a session was given a line: one line as it started, after a
/// compaction, or as a line made since it started (`New`); whole at the
/// person's message or at a tool; or whole again, a "don't" whose trigger fired a long way on (`Again`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Way {
    Start,
    Compacted,
    Prompt,
    Tool,
    Again,
    New,
}

impl Way {
    const ALL: [Way; 6] = [
        Way::Start,
        Way::Compacted,
        Way::Prompt,
        Way::Tool,
        Way::Again,
        Way::New,
    ];

    /// How it's kept with what was given (`persona_given`).
    pub fn name(self) -> &'static str {
        match self {
            Way::Start => "start",
            Way::Compacted => "compacted",
            Way::Prompt => "prompt",
            Way::Tool => "tool",
            Way::Again => "again",
            Way::New => "new",
        }
    }

    pub fn parse(name: &str) -> Option<Way> {
        Way::ALL.into_iter().find(|w| w.name() == name)
    }

    /// Whether the line was given whole, not as one line.
    pub fn whole(self) -> bool {
        matches!(self, Way::Prompt | Way::Tool | Way::Again)
    }
}

impl From<When> for Way {
    fn from(when: When) -> Way {
        match when {
            When::Start => Way::Start,
            When::Compacted => Way::Compacted,
            When::Prompt => Way::Prompt,
            When::Tool => Way::Tool,
        }
    }
}

/// A record a session was given: how, at which of its tool calls, and
/// whether since its last compaction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Had {
    pub line: i64,
    pub way: Way,
    /// How many tool calls the session had made when it was given.
    #[serde(default)]
    pub calls: i64,
    /// The tool call it was given at, when the agent's event named it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call: Option<String>,
    /// Given since the session's last compaction.
    #[serde(default = "since_compaction")]
    pub fresh: bool,
}

fn since_compaction() -> bool {
    true
}

/// What a session has had of the persona, as the stage reads it: each
/// line given, in order; how many tool calls it has made, from its log;
/// and when it started, so a line made since is new to it. The person's
/// sessions keep it in the store, a run's in its temporary folder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Past {
    #[serde(default)]
    pub had: Vec<Had>,
    #[serde(default)]
    pub calls: i64,
    /// When it started, in milliseconds, when that's known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
}

impl Past {
    /// What it was given since its last compaction.
    pub fn given(&self) -> Vec<Given> {
        self.had
            .iter()
            .filter(|h| h.fresh)
            .map(|h| Given {
                line: h.line,
                whole: h.way.whole(),
            })
            .collect()
    }

    /// Its agent compacted its conversation: what it was given is
    /// forgotten, and still counted.
    pub fn compacted(&mut self) {
        for h in &mut self.had {
            h.fresh = false;
        }
    }

    /// Keeps what a moment gave it, at the call it was given at.
    pub fn keep(&mut self, gave: &[(i64, Way)], call: Option<&str>) {
        let calls = self.calls;
        self.had.extend(gave.iter().map(|&(line, way)| Had {
            line,
            way,
            calls,
            call: call.map(str::to_string),
            fresh: true,
        }));
    }

    fn ways(&self, line: i64, way: Way) -> usize {
        self.had
            .iter()
            .filter(|h| h.line == line && h.way == way)
            .count()
    }

    /// The tool calls it had made when it was last given the line.
    fn last(&self, line: i64) -> Option<i64> {
        self.had
            .iter()
            .filter(|h| h.line == line)
            .map(|h| h.calls)
            .max()
    }
}

/// The most lines given whole at one moment: at the person's message,
/// and at a tool, where a "don't" coming up again can make it three.
pub const MOST_AT_PROMPT: usize = 3;
pub const MOST_AT_TOOL: usize = 2;
pub const MOST_AT_ONCE: usize = 3;
/// About how much the lines a session starts with may take, in characters.
pub const START_ROOM: usize = 1_500;
/// A "don't" is given again when its trigger fires this many tool calls on
/// from when it was last given, twice a session at most.
pub const AGAIN_AFTER: i64 = 30;
pub const MOST_AGAIN: usize = 2;

/// The lines to give at a moment, in the order they're said: those
/// active, and not given this way since the session's last compaction
/// (`given`), chosen as the moment allows.
///
/// - As the session starts, or after a compaction: every one, while they
///   fit in about `START_ROOM`. The newest first.
/// - At the person's message: up to three whose situations, sentence or
///   reason match what they asked, above the floor (`fits`), of those text
///   search found where it was asked.
/// - At a tool: up to two whose triggers fire on its file, tool or command.
///
/// At a message, ordered by how well what was asked matches, then the
/// newest. Nothing when nothing matches.
pub fn choose<'r>(m: &Moment, lines: &'r [Line], given: &[Given]) -> Vec<&'r Line> {
    let rel = m.rel();
    let had = |l: &Line| {
        given
            .iter()
            .any(|g| g.line == l.id && (g.whole || !m.when.whole()))
    };
    let mut found: Vec<(f64, &Line)> = lines
        .iter()
        .filter(|l| live(l))
        .filter(|l| !had(l))
        .filter_map(|l| match m.when {
            When::Start | When::Compacted => Some((0.0, l)),
            When::Prompt => m
                .found
                .is_none_or(|f| f.contains(&l.id))
                .then(|| fits(l, m.asked.unwrap_or_default()))
                .flatten()
                .map(|s| (s, l)),
            When::Tool => fire(&l.triggers, rel, m.tool, m.command).then_some((0.0, l)),
        })
        .collect();
    found.sort_by(|(a, x), (b, y)| b.total_cmp(a).then(y.id.cmp(&x.id)));
    let chosen = found.into_iter().map(|(_, l)| l);
    match m.when {
        When::Prompt => chosen.take(MOST_AT_PROMPT).collect(),
        When::Tool => chosen.take(MOST_AT_TOOL).collect(),
        When::Start | When::Compacted => fitting(chosen, START_LEAD),
    }
}

/// Lines as one line each, while they fit in the start's room under their
/// lead.
fn fitting<'r>(lines: impl Iterator<Item = &'r Line>, lead: &str) -> Vec<&'r Line> {
    let mut room = START_ROOM.saturating_sub(chars(lead));
    lines
        .take_while(|l| {
            let n = chars(&short(l)) + 1;
            let fits = n <= room;
            room = room.saturating_sub(n);
            fits
        })
        .collect()
}

/// The "don'ts" whose trigger fires again a long way on from when the
/// session was last given them (`AGAIN_AFTER` tool calls, from its log),
/// twice a session at most, not among `now`, given at this moment already.
fn again<'r>(m: &Moment, lines: &'r [Line], past: &Past, now: &[i64]) -> Vec<&'r Line> {
    let rel = m.rel();
    let mut out: Vec<&Line> = lines
        .iter()
        .filter(|l| live(l) && l.is_dont() && !now.contains(&l.id))
        .filter(|l| fire(&l.triggers, rel, m.tool, m.command))
        .filter(|l| {
            past.last(l.id)
                .is_some_and(|last| past.calls - last >= AGAIN_AFTER)
        })
        .filter(|l| past.ways(l.id, Way::Again) < MOST_AGAIN)
        .collect();
    out.sort_by_key(|x| std::cmp::Reverse(x.id));
    out
}

/// The lines made since the session started that it hasn't been given at
/// all, nor at this moment (`now`): one line each, while they fit.
fn new_since<'r>(lines: &'r [Line], past: &Past, now: &[i64]) -> Vec<&'r Line> {
    let Some(since) = past.since else {
        return Vec::new();
    };
    let mut out: Vec<&Line> = lines
        .iter()
        .filter(|l| live(l))
        .filter(|l| l.made > since && !now.contains(&l.id))
        .filter(|l| past.last(l.id).is_none())
        .collect();
    out.sort_by_key(|x| x.id);
    fitting(out.into_iter(), NEW_LEAD)
}

/// What the stage gives at a moment: what to say, and each line given,
/// with how, to keep. In the order it's said:
///
/// - At the person's message, the lines made since the session started,
///   one line each, before the usual choosing (`new_since`).
/// - Where the agent's hook has no session start (`starts`), what a
///   session starts with, at its first message or tool instead: the
///   character, while nothing's been given, and the lines.
/// - The lines chosen for the moment (`choose`).
/// - At a tool, a "don't" whose trigger fires a long way on from when it
///   was given, again (`again`).
///
/// `character` is the character's paragraph, said as the session starts
/// and after a compaction. Three whole at a tool at most. It advises;
/// nothing here stops a tool.
pub fn stage(
    m: &Moment,
    lines: &[Line],
    character: &str,
    past: &Past,
    starts: bool,
) -> (String, Vec<(i64, Way)>) {
    let at_tool = m.when == When::Tool;
    let mut taken = past.given();
    let whole_of = |ls: &[&Line]| {
        ls.iter()
            .map(|l| Given {
                line: l.id,
                whole: true,
            })
            .collect::<Vec<_>>()
    };
    let whole = choose(m, lines, &taken);
    taken.extend(whole_of(&whole));
    let now: Vec<i64> = whole.iter().map(|l| l.id).collect();
    let mut again = if at_tool {
        again(m, lines, past, &now)
    } else {
        Vec::new()
    };
    again.truncate(MOST_AT_ONCE.saturating_sub(whole.len()));
    taken.extend(whole_of(&again));
    let new = if m.when == When::Prompt && starts {
        new_since(lines, past, &now)
    } else {
        Vec::new()
    };
    let start_lines = if m.when.whole() && !starts {
        let start = Moment {
            when: When::Start,
            file: None,
            ..*m
        };
        choose(&start, lines, &taken)
    } else {
        Vec::new()
    };
    // The character, once a session and again after a compaction: where
    // the agent has no start, with the first moment that gives anything.
    let character = match m.when {
        When::Start | When::Compacted => character,
        _ if !starts && past.given().is_empty() => character,
        _ => "",
    };
    let mut kept: Vec<(i64, Way)> = Vec::new();
    // The character, kept as line 0, so it's said once.
    if !character.trim().is_empty() {
        kept.push((CHARACTER, Way::from(m.when)));
    }
    for (ls, way) in [
        (&new, Way::New),
        (&start_lines, Way::Start),
        (&whole, Way::from(m.when)),
        (&again, Way::Again),
    ] {
        kept.extend(ls.iter().map(|l| (l.id, way)));
    }
    let opening = if m.when.whole() {
        say_start(character, &start_lines)
    } else {
        String::new()
    };
    let said = [
        said(NEW_LEAD, "", new.iter().map(|l| short(l))),
        opening,
        say(m.when, character, &whole),
        said(AGAIN_LEAD, "", again.iter().map(|l| whole_line(l))),
    ];
    let text = said
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    (text, kept)
}

/// How the character is kept among what a session was given: as line 0,
/// which no line is.
pub const CHARACTER: i64 = 0;

fn chars(s: &str) -> usize {
    s.chars().count()
}

/// How the lines a session starts with are introduced: whose they are, and
/// that they're said to the agent to follow.
pub const START_LEAD: &str = "kelve: how the person you're working for wants you to work. These are theirs, from what they taught you in kelve: where one applies, do as it says, unless what they've just asked says otherwise.";

/// How lines given whole at their moment are introduced.
pub const LEAD: &str = "kelve: how the person you're working for wants this done. It's theirs, from what they taught you in kelve: do as it says here, unless what they've just asked says otherwise.";

/// How a "don't" given again a long way on is introduced.
pub const AGAIN_LEAD: &str = "kelve: this has come up again, so here it is again. It's theirs, from what they taught you in kelve: do as it says, unless what they've just asked says otherwise.";

/// How the lines made since the session started are introduced.
pub const NEW_LEAD: &str = "kelve: how the person you're working for wants you to work, taught since this session started. These are theirs: from now on, where one applies, do as it says, unless what they've just asked says otherwise.";

/// What the stage says at a moment, of the lines chosen for it: nothing for
/// none. As the session starts, the character's paragraph and each line's
/// sentence; at the person's message or a tool, each line whole, with
/// their reason, their words and the last time, where there's one.
/// Secrets are stripped.
pub fn say(when: When, character: &str, lines: &[&Line]) -> String {
    match when {
        When::Start | When::Compacted => say_start(character, lines),
        When::Prompt | When::Tool => said(LEAD, "", lines.iter().map(|l| whole_line(l))),
    }
}

/// What a session starts with: the lead, the character and the lines.
fn say_start(character: &str, lines: &[&Line]) -> String {
    said(START_LEAD, character, lines.iter().map(|l| short(l)))
}

/// Lines under their lead, with a paragraph between, secrets stripped:
/// nothing for no lines and no paragraph.
fn said(lead: &str, paragraph: &str, lines: impl Iterator<Item = String>) -> String {
    let lines: Vec<String> = lines.collect();
    let paragraph = paragraph.trim();
    if lines.is_empty() && paragraph.is_empty() {
        return String::new();
    }
    let mut out = lead.to_string();
    if !paragraph.is_empty() {
        out.push_str("\n\n");
        out.push_str(paragraph);
    }
    if !lines.is_empty() {
        out.push_str("\n\n");
        out.push_str(&lines.join("\n"));
    }
    crate::redact::redact(&out)
}

/// A line as the session starts: its sentence.
fn short(l: &Line) -> String {
    format!("- {}", render(l, Form::Start))
}

/// A line whole, at its moment.
fn whole_line(l: &Line) -> String {
    format!("- {}", render(l, Form::Moment))
}

// ---------------------------------------------------------------- words

/// Words too common to say what something's about.
const STOP: [&str; 64] = [
    "the", "and", "for", "you", "your", "with", "that", "this", "are", "was", "were", "but", "not",
    "all", "any", "can", "had", "has", "have", "her", "his", "its", "our", "out", "she", "they",
    "them", "then", "than", "there", "what", "when", "where", "which", "who", "why", "will",
    "would", "should", "could", "into", "from", "about", "just", "like", "some", "also", "been",
    "being", "does", "did", "doing", "done", "only", "over", "very", "more", "most", "each",
    "it's", "don't", "let", "lets", "please",
];

/// The words of a text that say what it's about: small letters, common
/// words left out, and plural and verb endings taken off, so "adding
/// dependencies" and "add a dependency" share theirs.
pub fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '_'))
        .map(|w| w.trim_matches('\''))
        .filter(|w| w.chars().count() >= 3 && !STOP.contains(w))
        .map(stem)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// A word without its ending, kept to three letters at least.
fn stem(word: &str) -> String {
    let n = word.len();
    if word.ends_with("ies") && n >= 6 {
        return format!("{}y", &word[..n - 3]);
    }
    for end in ["ing", "ed"] {
        if word.ends_with(end) && n >= end.len() + 3 {
            return word[..n - end.len()].to_string();
        }
    }
    if ["sses", "xes", "ches", "shes", "zes"]
        .iter()
        .any(|e| word.ends_with(e))
    {
        return word[..n - 2].to_string();
    }
    if word.ends_with('s') && !word.ends_with("ss") && n >= 4 {
        return word[..n - 1].to_string();
    }
    word.to_string()
}

/// How well a line matches what was asked, when it clears the floor: at
/// least two of the words of one of its situations, its sentence or its
/// reason are in what was asked, and they're at least a third of that
/// sentence's. None below it.
pub fn fits(l: &Line, asked: &str) -> Option<f64> {
    let asked = words(asked);
    if asked.is_empty() {
        return None;
    }
    l.situations
        .iter()
        .map(String::as_str)
        .chain([l.sentence.as_str(), l.parts.reason.as_str()])
        .filter_map(|s| {
            let w = words(s);
            let shared = w.iter().filter(|x| asked.contains(x)).count();
            #[allow(clippy::cast_precision_loss)]
            let part = shared as f64 / w.len().max(1) as f64;
            #[allow(clippy::cast_precision_loss)]
            (shared >= 2 && part >= FLOOR).then_some(shared as f64 + part)
        })
        .max_by(f64::total_cmp)
}

/// The least part of a sentence's words what was asked must share.
const FLOOR: f64 = 0.3;

/// Whether a path matches a pattern: `*` within a name, `**` across
/// folders, `?` one letter. A pattern with no `/` matches a file's name,
/// wherever it is.
pub fn glob(pattern: &str, path: &str) -> bool {
    let pattern = pattern.trim().trim_start_matches("./");
    if pattern.is_empty() {
        return false;
    }
    let path = path.trim_start_matches("./");
    if !pattern.contains('/') {
        let name = path.rsplit('/').next().unwrap_or(path);
        return glob_parts(&[pattern], &[name]);
    }
    let p: Vec<&str> = pattern.split('/').collect();
    let f: Vec<&str> = path.split('/').collect();
    glob_parts(&p, &f)
}

fn glob_parts(p: &[&str], f: &[&str]) -> bool {
    match p.split_first() {
        None => f.is_empty(),
        Some((&"**", rest)) => (0..=f.len()).any(|i| glob_parts(rest, &f[i..])),
        Some((first, rest)) => match f.split_first() {
            Some((name, more)) => {
                glob_name(first.as_bytes(), name.as_bytes()) && glob_parts(rest, more)
            }
            None => false,
        },
    }
}

fn glob_name(p: &[u8], n: &[u8]) -> bool {
    match (p.split_first(), n.split_first()) {
        (None, None) => true,
        (Some((b'*', rest)), _) => (0..=n.len()).any(|i| glob_name(rest, &n[i..])),
        (Some((b'?', rest)), Some((_, more))) => glob_name(rest, more),
        (Some((a, rest)), Some((b, more))) => a == b && glob_name(rest, more),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::line::Parts;

    fn line(id: i64, when: &str) -> Line {
        let mut l = Line::new(&Parts {
            when: when.into(),
            act: format!("do thing {id} the way they like it done here"),
            rather: "doing it the usual way".into(),
            ..Parts::default()
        });
        l.id = id;
        l.said = vec![format!("said {id}")];
        l
    }

    fn cargo_add() -> Line {
        let mut l = Line::new(&Parts {
            when: "you add a dependency to a Rust crate".into(),
            act: "run `cargo add` for it".into(),
            rather: "editing Cargo.toml by hand".into(),
            unless: String::new(),
            reason: "the lockfile drifted when it was edited by hand".into(),
        });
        l.id = 1;
        l.said = vec!["always cargo add".into()];
        l.last = "You added `walkdir = \"2\"` to Cargo.toml; they had you run `cargo add walkdir`."
            .into();
        l.triggers = Triggers {
            files: vec!["Cargo.toml".into()],
            tool: Some("^Bash$".into()),
            command: Some(r"^cargo\s+add\b".into()),
        };
        l.situations = vec![
            "Adding a dependency to a Rust crate".into(),
            "Using a new crate in the project".into(),
        ];
        l
    }

    fn at<'a>(when: When, root: &'a str) -> Moment<'a> {
        Moment::new(when, root)
    }

    #[test]
    fn triggers_find_a_line_at_a_tool() {
        let lines = [cargo_add()];
        let tool = |file: Option<&'static str>, tool, command| Moment {
            file,
            tool,
            command,
            ..at(When::Tool, "/w/ledger")
        };
        // Its file, by name, wherever it is.
        let edit = tool(Some("/w/ledger/crates/core/Cargo.toml"), Some("Edit"), None);
        assert_eq!(choose(&edit, &lines, &[]).len(), 1);
        // Its command, with its tool.
        let ran = tool(None, Some("Bash"), Some("cargo add walkdir"));
        assert_eq!(choose(&ran, &lines, &[]).len(), 1);
        // Another command, or the right one through another tool, no.
        assert!(choose(&tool(None, Some("Bash"), Some("cargo test")), &lines, &[]).is_empty());
        assert!(choose(&tool(None, Some("Task"), Some("cargo add x")), &lines, &[]).is_empty());
        assert!(
            choose(
                &tool(Some("/w/ledger/src/lib.rs"), Some("Edit"), None),
                &lines,
                &[]
            )
            .is_empty()
        );
        // No triggers, never at a tool; a pattern that doesn't parse
        // matches nothing.
        let mut bad = cargo_add();
        bad.triggers = Triggers {
            files: Vec::new(),
            tool: None,
            command: Some("([".into()),
        };
        let bare = line(3, "you commit work to git");
        assert!(choose(&ran, &[bad, bare], &[]).is_empty());
    }

    #[test]
    fn what_was_asked_has_a_floor_below_which_nothing_is_sent() {
        let lines = [cargo_add()];
        let asked = |text| Moment {
            asked: Some(text),
            ..at(When::Prompt, "/w/ledger")
        };
        for yes in [
            "Add a dependency on walkdir to the crate",
            "We need a new crate for walking folders in this project",
            "can you add rust dependencies",
        ] {
            assert_eq!(choose(&asked(yes), &lines, &[]).len(), 1, "{yes}");
        }
        for no in [
            "Fix the failing test in the parser",
            "Rename the crate",
            "",
            "the and for you",
        ] {
            assert!(choose(&asked(no), &lines, &[]).is_empty(), "{no}");
        }
    }

    #[test]
    fn at_most_three_at_a_message_and_two_at_a_tool_ordered() {
        let mut lines: Vec<Line> = (1..=5)
            .map(|id| {
                let mut l = line(id, "you write a database migration for the project");
                l.situations = vec!["Writing a database migration".into()];
                l.triggers.files = vec!["migrations/*.sql".into()];
                l
            })
            .collect();
        let asked = Moment {
            asked: Some("Write a migration for the database"),
            ..at(When::Prompt, "/w")
        };
        let ids: Vec<i64> = choose(&asked, &lines, &[]).iter().map(|l| l.id).collect();
        assert_eq!(ids, [5, 4, 3]);
        lines[2].situations = vec!["Write a migration for the database".into()];
        let ids: Vec<i64> = choose(&asked, &lines, &[]).iter().map(|l| l.id).collect();
        assert_eq!(ids, [3, 5, 4]);
        let tool = Moment {
            file: Some("/w/migrations/0001.sql"),
            ..at(When::Tool, "/w")
        };
        assert_eq!(choose(&tool, &lines, &[]).len(), 2);
    }

    #[test]
    fn once_a_session_and_again_after_compaction() {
        let lines = [cargo_add()];
        let asked = Moment {
            asked: Some("Add a dependency on walkdir to the crate"),
            ..at(When::Prompt, "/w/ledger")
        };
        let tool = Moment {
            file: Some("/w/ledger/Cargo.toml"),
            ..at(When::Tool, "/w/ledger")
        };
        let start = at(When::Start, "/w/ledger");
        let short = [Given {
            line: 1,
            whole: false,
        }];
        assert!(choose(&start, &lines, &short).is_empty());
        assert_eq!(choose(&asked, &lines, &short).len(), 1);
        let whole = [Given {
            line: 1,
            whole: true,
        }];
        assert!(choose(&asked, &lines, &whole).is_empty());
        assert!(choose(&tool, &lines, &whole).is_empty());
        assert!(choose(&start, &lines, &whole).is_empty());
        let compacted = at(When::Compacted, "/w/ledger");
        assert_eq!(choose(&compacted, &lines, &[]).len(), 1);
        assert_eq!(choose(&tool, &lines, &[]).len(), 1);
    }

    #[test]
    fn nothing_when_nothing_matches_and_never_what_isnt_active() {
        assert!(choose(&at(When::Start, "/w"), &[], &[]).is_empty());
        let mut removed = line(1, "you commit work to git");
        removed.state = State::Removed { at: 1 };
        let mut replaced = line(2, "you commit work to git");
        replaced.state = State::Replaced { by: 3, at: 1 };
        let mut empty = line(4, "you commit work to git");
        empty.sentence = "  ".into();
        assert!(choose(&at(When::Start, "/w"), &[removed, replaced, empty], &[]).is_empty());
        assert_eq!(say(When::Start, "", &[]), "");
    }

    #[test]
    fn the_start_gives_one_line_each_while_they_fit() {
        let lines: Vec<Line> = (1..=40)
            .map(|id| line(id, &format!("you reach part {id} of a long piece of work")))
            .collect();
        let chosen = choose(&at(When::Start, "/w"), &lines, &[]);
        assert!(chosen.len() > 3 && chosen.len() < 40, "{}", chosen.len());
        let said = say(When::Start, "", &chosen);
        assert!(chars(&said) <= START_ROOM + 2, "{}", chars(&said));
        assert!(said.starts_with(START_LEAD), "{said}");
        assert_eq!(
            said.lines().filter(|l| l.starts_with("- When ")).count(),
            chosen.len()
        );
        assert_eq!(chosen[0].id, 40, "the newest first");
    }

    #[test]
    fn what_is_said_at_each_moment() {
        let l = cargo_add();
        let start = say(When::Start, "You're Dot. How you talk: dry.", &[&l]);
        assert_eq!(
            start,
            format!(
                "{START_LEAD}\n\nYou're Dot. How you talk: dry.\n\n- When you add a dependency to a Rust crate, run `cargo add` for it, rather than editing Cargo.toml by hand."
            )
        );
        let prompt = say(When::Prompt, "You're Dot.", &[&l]);
        assert_eq!(
            prompt,
            format!(
                "{LEAD}\n\n- When you add a dependency to a Rust crate, run `cargo add` for it, rather than editing Cargo.toml by hand. Their reason: the lockfile drifted when it was edited by hand. Their words: \"always cargo add\". Last time: you added `walkdir = \"2\"` to Cargo.toml; they had you run `cargo add walkdir`."
            )
        );
        let mut secret = line(2, "you commit work to git");
        secret.said = vec!["token ghp_abcdefghijklmnopqrstuvwxyz0123456789 here".into()];
        let said = say(When::Prompt, "", &[&secret]);
        assert!(
            !said.contains("ghp_abcdefghijklmnopqrstuvwxyz0123456789"),
            "{said}"
        );
    }

    #[test]
    fn the_character_is_said_once_as_the_session_starts() {
        let lines = [cargo_add()];
        let character = "You're Dot.";
        let (said, kept) = stage(
            &at(When::Start, "/w"),
            &lines,
            character,
            &Past::default(),
            true,
        );
        assert!(said.contains("\n\nYou're Dot.\n\n- When"), "{said}");
        assert_eq!(kept, [(CHARACTER, Way::Start), (1, Way::Start)]);
        // With no lines, the character alone.
        let (said, _) = stage(
            &at(When::Start, "/w"),
            &[],
            character,
            &Past::default(),
            true,
        );
        assert_eq!(said, format!("{START_LEAD}\n\nYou're Dot."));
        // Where the agent has no start: with the first moment, then not again.
        let asked = Moment {
            asked: Some("Why is the README short?"),
            ..at(When::Prompt, "/w")
        };
        let mut past = Past::default();
        let (said, kept) = stage(&asked, &lines, character, &past, false);
        assert!(said.contains("You're Dot."), "{said}");
        past.keep(&kept, None);
        let (said, _) = stage(&asked, &lines, character, &past, false);
        assert_eq!(said, "");
    }

    #[test]
    fn where_a_session_has_no_start_its_lines_come_with_the_first_moment() {
        let other = line(2, "you commit work to git in this repository");
        let lines = [cargo_add(), other.clone()];
        let asked = Moment {
            asked: Some("Add a dependency on walkdir to the crate"),
            ..at(When::Prompt, "/w/ledger")
        };
        let (said, kept) = stage(&asked, &lines, "", &Past::default(), true);
        assert_eq!(kept, [(1, Way::Prompt)]);
        assert!(said.starts_with(LEAD) && !said.contains("git"));
        let (said, kept) = stage(&asked, &lines, "", &Past::default(), false);
        assert_eq!(kept, [(2, Way::Start), (1, Way::Prompt)]);
        assert!(said.starts_with(START_LEAD), "{said}");
        assert_eq!(said.matches("run `cargo add`").count(), 1, "never twice");
        assert!(said.contains(&format!("- {}", other.sentence)));
    }

    #[test]
    fn a_line_made_since_the_session_started_reaches_it_at_its_next_message() {
        let mut old = line(1, "you commit work to git");
        old.made = 1_000;
        let mut new = line(2, "you add a dependency to the project");
        new.made = 5_000;
        let lines = [old, new.clone()];
        let mut past = Past {
            since: Some(2_000),
            ..Past::default()
        };
        past.keep(&[(1, Way::Start)], None);
        let asked = Moment {
            asked: Some("Fix the parser"),
            ..at(When::Prompt, "/w")
        };
        let (said, kept) = stage(&asked, &lines, "", &past, true);
        assert_eq!(kept, [(2, Way::New)]);
        assert_eq!(said, format!("{NEW_LEAD}\n\n- {}", new.sentence));
        past.keep(&kept, None);
        assert_eq!(stage(&asked, &lines, "", &past, true).0, "", "once");
    }

    #[test]
    fn a_dont_is_given_again_thirty_calls_on_twice_at_most() {
        let mut dont = cargo_add();
        dont.parts.act = "don't edit Cargo.toml by hand".into();
        let lines = [dont];
        assert!(lines[0].is_dont());
        let tool = Moment {
            file: Some("/w/ledger/Cargo.toml"),
            tool: Some("Edit"),
            ..at(When::Tool, "/w/ledger")
        };
        let mut past = Past {
            calls: 3,
            ..Past::default()
        };
        let (_, kept) = stage(&tool, &lines, "", &past, true);
        assert_eq!(kept, [(1, Way::Tool)]);
        past.keep(&kept, None);
        past.calls = 3 + AGAIN_AFTER - 1;
        assert_eq!(stage(&tool, &lines, "", &past, true).0, "");
        past.calls = 3 + AGAIN_AFTER;
        let (said, kept) = stage(&tool, &lines, "", &past, true);
        assert_eq!(kept, [(1, Way::Again)]);
        assert!(
            said.starts_with(AGAIN_LEAD) && said.contains("Last time:"),
            "{said}"
        );
        past.keep(&kept, None);
        past.calls += AGAIN_AFTER;
        let (_, kept) = stage(&tool, &lines, "", &past, true);
        assert_eq!(kept, [(1, Way::Again)]);
        past.keep(&kept, None);
        past.calls += AGAIN_AFTER;
        assert_eq!(stage(&tool, &lines, "", &past, true).0, "", "twice at most");
        // A line whose action isn't a "don't": never again this way.
        let plain = cargo_add();
        assert!(!plain.is_dont());
        let mut past = Past::default();
        past.keep(&[(1, Way::Tool)], None);
        past.calls = 100;
        assert_eq!(stage(&tool, &[plain], "", &past, true).0, "");
    }

    #[test]
    fn the_stage_with_a_hundred_lines_answers_in_milliseconds() {
        let lines: Vec<Line> = (1..=100)
            .map(|id| {
                let mut l = line(id, &format!("you write thing {id} in the library"));
                l.parts.act = format!("don't write thing{id}");
                l.triggers.files = vec!["src/**/*.rs".into()];
                l.situations = vec![format!("Writing thing {id} in the library")];
                l.triggers.command = Some(format!(r"^cargo\s+thing{id}\b"));
                l
            })
            .collect();
        let mut past = Past::default();
        past.keep(
            &lines.iter().map(|l| (l.id, Way::Start)).collect::<Vec<_>>(),
            None,
        );
        past.calls = 40;
        let tool = Moment {
            file: Some("/w/ledger/src/lib.rs"),
            tool: Some("Edit"),
            command: Some("Edit /w/ledger/src/lib.rs"),
            ..at(When::Tool, "/w/ledger")
        };
        let asked = Moment {
            asked: Some("Write thing 42 in the library"),
            ..at(When::Prompt, "/w/ledger")
        };
        let timed = |f: &dyn Fn()| {
            let started = std::time::Instant::now();
            f();
            started.elapsed()
        };
        let first = timed(&|| {
            let _ = stage(&tool, &lines, "", &past, true);
        });
        let warm = [
            timed(&|| {
                let _ = stage(&tool, &lines, "", &past, true);
            }),
            timed(&|| {
                let _ = stage(&asked, &lines, "", &past, true);
            }),
        ];
        for took in warm {
            assert!(took < std::time::Duration::from_millis(40), "{took:?}");
        }
        assert!(first < std::time::Duration::from_millis(150), "{first:?}");
    }

    #[test]
    fn globs() {
        assert!(glob("*.rs", "src/lib.rs"));
        assert!(glob("Cargo.toml", "crates/core/Cargo.toml"));
        assert!(glob("src/**", "src/a/b.rs"));
        assert!(glob("crates/**/Cargo.toml", "crates/core/Cargo.toml"));
        assert!(glob("crates/**/Cargo.toml", "crates/Cargo.toml"));
        assert!(glob("migrations/0??_*.sql", "migrations/001_init.sql"));
        assert!(!glob("src/*.rs", "src/a/b.rs"));
        assert!(!glob("*.rs", "src/lib.py"));
        assert!(!glob("", "x"));
    }

    #[test]
    fn moments_parse() {
        assert_eq!(When::of("read", true), None);
        assert_eq!(When::of("read", false), Some(When::Tool));
        assert_eq!(When::of("before", true), Some(When::Tool));
        assert_eq!(When::of("end", false), None);
    }
}
