//! The debrief: what the person's agent did, how it works and what it
//! decided, written by the agent as one markdown file (`kelve: debrief/1`),
//! because markdown is what agents write best. kelve reads it into its
//! parts, checks it before it shows it, and adds the actions on top.
//!
//! Also the answers to the two jobs a debrief leads to: research on a
//! decision, and an explanation of an idea, both markdown in a fixed shape.
//!
//! Every problem is a sentence the agent can act on: a debrief that fails
//! goes back to it once, with them.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::md;
use crate::skills::WorkKind;
use crate::text::re;

/// What the front matter's `kelve:` says of a debrief in this format.
pub const FORMAT: &str = "debrief/1";
/// The longest title, in characters.
pub const MOST_TITLE: usize = 100;
/// The most words in research's short answer, before its ways.
pub const MOST_ANSWER_WORDS: usize = 80;
/// The most words in research as a whole, outside code.
pub const MOST_RESEARCH_WORDS: usize = 300;
/// The most ways research compares.
pub const MOST_OPTIONS: usize = 6;
/// The most words in an explanation, outside code: about 200, with room
/// for a sentence over.
pub const MOST_EXPLAIN_WORDS: usize = 230;
/// The most choices under How it went about it: the person goes through
/// them one at a time.
pub const MOST_CHOICES: usize = 8;
/// What it did: at most three sentences, and this many words.
pub const MOST_DID_SENTENCES: usize = 3;
pub const LEAST_DID_WORDS: usize = 12;
pub const MOST_DID_WORDS: usize = 70;
/// A choice's why, in words: a sentence or two, as the page is for writing on.
pub const LEAST_WHY_WORDS: usize = 10;
pub const MOST_WHY_WORDS: usize = 60;
/// The most words in a hint: a line.
pub const MOST_HINT_WORDS: usize = 30;
/// The longest heading of a choice, in characters.
pub const MOST_HEADING: usize = 90;
/// The fewest words in a choice's question.
pub const LEAST_ASK_WORDS: usize = 4;
/// How many ways a choice offers into a rule: enough to choose between.
pub const LEAST_WAYS: usize = 2;
pub const MOST_WAYS: usize = 3;
/// The most words in a way, outside its link: a line.
pub const MOST_WAY_WORDS: usize = 18;
/// The longest heading a choice gives the part it would make, in characters.
pub const MOST_PART_HEADING: usize = 60;
/// The most words in a choice's draft answer: a sentence or two.
pub const MOST_DRAFT_WORDS: usize = 50;
/// Phrases that fit any work, so say nothing about this one: refused in
/// What it did, a why, research and an explanation.
pub const GENERIC: [&str; 8] = [
    "handles the logic",
    "improves robustness",
    "for better maintainability",
    "as needed",
    "various",
    "ensures correctness",
    "follows best practices",
    "improves readability",
];

/// What the agent was given with the debrief job, beyond the change, that
/// its debrief is checked against as it's handed in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Given<'a> {
    /// The skills it was given, by name: a choice's `skill:` names one of
    /// them. None, and `skill:` isn't checked.
    pub skills: Option<&'a [String]>,
    /// The person said it made choices here worth teaching.
    pub asked_how: bool,
    /// The lines the change added and took out, in all.
    pub lines: u32,
    /// A debrief of this was sent back already: a change over `due::LINES`
    /// is asked for a choice once.
    pub sent_back: bool,
    /// What the change makes the project's own: a choice's question, ways
    /// and heading name none of it, so the rule holds in any project.
    pub own: Option<&'a crate::own::Own>,
}

/// Where a decision came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Origin {
    /// The agent's own call: nothing told it how.
    Own,
    /// What the person said while it worked.
    Said,
    /// The person's edit after it handed over.
    Edit,
}

impl Origin {
    pub const ALL: [Origin; 3] = [Origin::Own, Origin::Said, Origin::Edit];

    /// How the debrief writes it, after `from:`.
    pub fn words(self) -> &'static str {
        match self {
            Origin::Own => "its own call",
            Origin::Said => "what you said",
            Origin::Edit => "your edit",
        }
    }

    /// The origin `from:` names, written as `words` gives it, in any case.
    pub fn of(words: &str) -> Option<Origin> {
        let words = words.trim().trim_end_matches('.').trim().to_lowercase();
        Origin::ALL.into_iter().find(|o| o.words() == words)
    }
}

/// A run of lines, both ends included, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "LineRange")]
pub struct Range {
    pub from: u32,
    pub to: u32,
}

impl Range {
    pub fn new(from: u32, to: u32) -> Range {
        Range { from, to }
    }

    fn overlaps(self, other: Range) -> bool {
        self.from <= other.to && other.from <= self.to
    }
}

/// Lines in one file: where a decision is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lines {
    pub path: String,
    /// Its runs of lines; none means the file as a whole.
    pub ranges: Vec<Range>,
}

/// A file the change touched, with the lines it added or changed, on the
/// file's new side: what a decision's lines are checked against. A file
/// with none, such as one deleted, takes any lines.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changed {
    pub path: String,
    pub ranges: Vec<Range>,
}

/// One decision in the work, as the agent wrote it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    /// What it chose, as a sentence: its `###` heading.
    pub title: String,
    pub from: Origin,
    /// Where it is in the change.
    pub lines: Vec<Lines>,
    /// The other ways it could have gone.
    pub could_have: Vec<String>,
    /// The ideas it rests on, by name.
    pub rests_on: Vec<String>,
    /// On a large change, the part of the change it belongs to.
    pub part: Option<String>,
    /// For a choice in how it went about the work: the skill it would go in,
    /// by name, if the person teaches their agent something here.
    pub skill: Option<String>,
    /// For a choice in how it went about the work: the question only the
    /// person can answer, that would make a good rule for next time.
    pub ask: Option<String>,
    /// For a choice in how it went about the work: the ways into a rule,
    /// in the order of `HintKind::ALL`.
    #[serde(default)]
    pub hints: Vec<Hint>,
    /// For a choice in how it went about the work: the ways the person could
    /// take into a rule, the one the agent took first.
    #[serde(default)]
    pub ways: Vec<Direction>,
    /// The heading the part it leads to would have in a skill: a few words
    /// that hold in any project, "Locks in async code".
    #[serde(default)]
    pub heading: Option<String>,
    /// The section of the skill it would go in.
    #[serde(default)]
    pub section: Option<crate::skills::SectionKind>,
    /// When `skill` names a skill the person doesn't have yet: what that
    /// skill is for, as its description says it ("Use when …").
    #[serde(default)]
    pub about: Option<String>,
    /// The answer the person would likely give its question, as kelve
    /// shows it faint under it: from their own words when they corrected
    /// the agent, else from the reason the agent gave.
    #[serde(default)]
    pub draft: Option<String>,
    /// Why, in markdown.
    pub why: String,
    /// The line its heading is on, from 1.
    pub line: usize,
}

/// A way into a rule a choice offers: a line, in markdown, and the lines of
/// the change it's seen in, as a link, when it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Direction {
    pub text: String,
    /// A link to where it's seen in the change: `[as here](src/state.rs:145-159)`.
    pub here: Option<String>,
}

/// A way, read from its field: its words, and the last code link in them as
/// where it's seen.
fn direction(value: &str) -> Direction {
    let value = value.trim();
    let found = CODE_LINK_WHOLE
        .find_iter(value)
        .filter(|m| code_link_of(m.as_str()).is_some())
        .last();
    match found {
        Some(m) => {
            let text = format!("{}{}", &value[..m.start()], &value[m.end()..]);
            let text = text
                .trim()
                .trim_end_matches(['(', ')', '—', '–', '-', ',', ':'])
                .replace("()", "")
                .trim()
                .to_string();
            Direction {
                text,
                here: Some(m.as_str().to_string()),
            }
        }
        None => Direction {
            text: value.to_string(),
            here: None,
        },
    }
}

/// The lines a whole `[words](path:lines)` link leads to.
fn code_link_of(link: &str) -> Option<Lines> {
    CODE_LINK
        .captures(link)
        .and_then(|c| code_link(c.get(1)?.as_str()))
}

impl Decision {
    /// The kind of work its lines are, as skills name kinds: what most of
    /// its files are, or `everywhere`. What gathers choices across debriefs.
    pub fn kind(&self) -> &'static str {
        let kinds: Vec<crate::skills::WorkKind> = self
            .lines
            .iter()
            .filter_map(|l| crate::skills::work::kind_of(&l.path))
            .collect();
        crate::skills::work::one_kind(&kinds).name()
    }

    /// How many lines it's about, as its ranges count them: what ranks it,
    /// beside its question. A whole file counts none.
    pub fn size(&self) -> u32 {
        self.lines
            .iter()
            .flat_map(|l| &l.ranges)
            .map(|r| r.to.saturating_sub(r.from) + 1)
            .sum()
    }
}

/// A way into a rule a choice offers, as a skill's three sections have
/// them: a mistake it makes (Watch out for), a default (How you like it),
/// and a step it skips (Steps). The agent only points: the rule is the
/// person's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HintKind {
    Mistake,
    Default,
    Step,
}

impl HintKind {
    /// In the order the page gives them: the mistake first, as rules that
    /// say what not to do are the ones that change the work most.
    pub const ALL: [HintKind; 3] = [HintKind::Mistake, HintKind::Default, HintKind::Step];

    /// Its field in a choice: `- mistake:`.
    pub fn field(self) -> &'static str {
        match self {
            HintKind::Mistake => "mistake",
            HintKind::Default => "default",
            HintKind::Step => "step",
        }
    }

    fn of(field: &str) -> Option<HintKind> {
        HintKind::ALL.into_iter().find(|k| k.field() == field)
    }
}

/// One way into a rule, as the agent wrote it, in markdown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Hint {
    pub kind: HintKind,
    pub text: String,
}

/// Whether the agent followed a part of the person's skills.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Followed {
    Followed,
    NotFollowed,
    /// It didn't come up in this work.
    DidntApply,
}

impl Followed {
    fn of(words: &str) -> Option<Followed> {
        let w = words
            .trim()
            .trim_end_matches('.')
            .trim()
            .to_lowercase()
            .replace('’', "'");
        match w.as_str() {
            "followed" | "followed it" | "held" => Some(Followed::Followed),
            "not followed" | "didn't follow" | "did not follow" | "didn't hold" => {
                Some(Followed::NotFollowed)
            }
            "didn't apply" | "did not apply" | "not applicable" => Some(Followed::DidntApply),
            _ => None,
        }
    }
}

/// A part of the person's skills the work used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Used {
    /// The skill, by its name.
    pub skill: String,
    /// The part, by its heading.
    pub part: String,
    pub followed: Followed,
    /// What shows it, in markdown: '' when the debrief doesn't say.
    pub how: String,
}

/// An idea the work rests on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Idea {
    pub name: String,
    /// What it is, in a line.
    pub what: String,
}

/// A debrief, read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Debrief {
    pub title: String,
    /// What it did, in markdown.
    pub did: String,
    /// How it works, in markdown.
    pub how: String,
    pub decisions: Vec<Decision>,
    /// How it went about the work: the choices a skill can come from, such
    /// as why this library or data structure. `from` is always its own call.
    pub approach: Vec<Decision>,
    pub used: Vec<Used>,
    pub rests_on: Vec<Idea>,
}

impl Debrief {
    /// Its decisions, then how it went about the work: numbered in this order.
    pub fn items(&self) -> impl Iterator<Item = &Decision> {
        self.decisions.iter().chain(&self.approach)
    }
}

/// The sections a debrief has, in order.
const DID: &str = "What it did";
const HOW: &str = "How it works";
const DECISIONS: &str = "Decisions";
const APPROACH: &str = "How it went about it";
const USED: &str = "What it used from your skills";
const RESTS_ON: &str = "What it rests on";
const SECTIONS: [&str; 6] = [DID, HOW, DECISIONS, APPROACH, USED, RESTS_ON];

/// A section's heading, as kelve compares them.
fn plain(heading: &str) -> String {
    heading
        .trim()
        .trim_end_matches(['.', ':'])
        .to_lowercase()
        .replace('’', "'")
}

static FIELD: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s{0,3}[-*+]\s+([A-Za-z][A-Za-z ]{0,20}):\s*(.*)$"));
static RANGE: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d+)(?:\s*[-–—]\s*(\d+))?$"));
static IDEA: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s{0,3}[-*+]\s+(?:\*\*([^*]+?)[:.]?\*\*[:.]?|([^:*][^:]*?):)\s*(.*)$"));
static ITEM: LazyLock<Regex> = LazyLock::new(|| re(r"^\s{0,3}(?:[-*+]|\d+[.)])\s+(.*)$"));
static WEB_LINK: LazyLock<Regex> = LazyLock::new(|| re(r"\[([^\]]+)\]\((https?://[^)\s]+)\)"));
/// A phrase that leads to its code: `[the rows it draws](src/list.rs:80-99)`.
static CODE_LINK: LazyLock<Regex> = LazyLock::new(|| re(r"\[[^\[\]]+\]\(([^()\s]+)\)"));
/// The same, matched whole.
static CODE_LINK_WHOLE: LazyLock<Regex> = LazyLock::new(|| re(r"\[[^\[\]]+\]\([^()\s]+\)"));
/// An idea named in the prose, that opens its explanation: `[[windowing]]`.
static TERM: LazyLock<Regex> = LazyLock::new(|| re(r"\[\[([^\[\]\n]+)\]\]"));
/// A step of How it works that names its part: `1. **The tree:** …`.
static STEP: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s{0,3}\d+[.)]\s+\*\*([^*]+?)[:.]?\*\*[:.]?\s*(.*)$"));
/// A code span, which isn't prose.
static CODE_SPAN: LazyLock<Regex> = LazyLock::new(|| re(r"`[^`\n]*`"));
/// A link's target, after its phrase.
static LINK_TARGET: LazyLock<Regex> = LazyLock::new(|| re(r"\]\([^)\s]*\)"));
/// Where a sentence ends: a full stop, question or exclamation mark, then a
/// space or the end.
static SENTENCE_END: LazyLock<Regex> = LazyLock::new(|| re(r#"[.!?]["”')]?(?:\s|$)"#));

/// A debrief's lines in one file, read from `src/fetch.rs 59-66, 70`: a
/// path, then its runs of lines. `src/fetch.rs:59-66` reads too.
fn lines_in(text: &str) -> Option<Lines> {
    let text = text.trim().trim_end_matches('.');
    let mut tokens: Vec<&str> = text.split_whitespace().collect();
    let mut ranges = Vec::new();
    // Runs of lines, read back from the end: `59-66,` then `70`.
    while tokens.len() > 1 {
        let last = tokens[tokens.len() - 1];
        let found: Option<Vec<Range>> = last
            .split(',')
            .filter(|p| !p.is_empty())
            .map(range)
            .collect();
        match found {
            Some(found) if !found.is_empty() => {
                ranges.splice(0..0, found);
                tokens.pop();
            }
            _ => break,
        }
    }
    let mut path = tokens.join(" ");
    if ranges.is_empty()
        && let Some((p, r)) = path.clone().rsplit_once(':')
        && let Some(found) = r
            .split(',')
            .filter(|p| !p.is_empty())
            .map(range)
            .collect::<Option<Vec<Range>>>()
        && !found.is_empty()
    {
        ranges = found;
        path = p.to_string();
    }
    let path = path
        .trim()
        .trim_matches('`')
        .trim_start_matches("./")
        .to_string();
    (!path.is_empty() && !path.contains(char::is_whitespace)).then_some(Lines { path, ranges })
}

/// A run of lines, from `59-66`, `59–66` or `59`.
fn range(text: &str) -> Option<Range> {
    let c = RANGE.captures(text.trim())?;
    let from: u32 = c.get(1)?.as_str().parse().ok()?;
    let to: u32 = match c.get(2) {
        Some(m) => m.as_str().parse().ok()?,
        None => from,
    };
    Some(Range { from, to })
}

/// Where a phrase's code is, from its link's target, `src/list.rs:80-99`.
pub fn code_link(target: &str) -> Option<Lines> {
    if target.contains("://") {
        return None;
    }
    lines_in(target).filter(|l| !l.ranges.is_empty())
}

/// The code the phrases in some markdown lead to.
pub fn code_links(text: &str) -> Vec<Lines> {
    CODE_LINK
        .captures_iter(text)
        .filter_map(|c| code_link(c.get(1)?.as_str()))
        .collect()
}

/// The ideas named in some markdown with `[[…]]`.
pub fn terms(text: &str) -> Vec<String> {
    TERM.captures_iter(text)
        .filter_map(|c| Some(c.get(1)?.as_str().trim().to_string()))
        .filter(|t| !t.is_empty())
        .collect()
}

/// How it works, as its parts, each with what it says: none for a small
/// change, which says it in a sentence, or steps that don't name a part.
pub fn parts_of(how: &str) -> Vec<(String, String)> {
    let mut parts: Vec<(String, String)> = Vec::new();
    for line in how.lines() {
        if let Some(c) = STEP.captures(line) {
            let (title, said) = (
                c.get(1).map_or("", |m| m.as_str()),
                c.get(2).map_or("", |m| m.as_str()),
            );
            parts.push((title.trim().to_string(), said.trim().to_string()));
        } else if let Some((_, said)) = parts.last_mut() {
            if !line.trim().is_empty() {
                said.push(' ');
                said.push_str(line.trim());
            }
        } else if !line.trim().is_empty() {
            return Vec::new();
        }
    }
    parts
}

/// A list's items, from a field's value: split on semicolons, or commas.
fn list(value: &str, by: char) -> Vec<String> {
    value
        .split(by)
        .map(|v| v.trim().trim_end_matches('.').trim().to_string())
        .filter(|v| !v.is_empty())
        .collect()
}

/// A decision as it's read, before its fields are checked.
struct Draft {
    title: String,
    line: usize,
    fields: Vec<(String, String, usize)>,
    why: Vec<String>,
    in_fields: bool,
    /// Under How it went about it, not Decisions.
    approach: bool,
}

/// Reads a debrief and checks it against the change it's about: its
/// files, with the lines each added or changed. The debrief, when it
/// passes; else every problem, as sentences the agent can act on.
pub fn read(text: &str, change: &[Changed]) -> Result<Debrief, Vec<String>> {
    read_against(text, Some(change), &Given::default())
}

/// The same, checked too against what the agent was given with the job:
/// its skills, whether the person asked how, and the change's size.
pub fn read_given(
    text: &str,
    change: &[Changed],
    given: &Given<'_>,
) -> Result<Debrief, Vec<String>> {
    read_against(text, Some(change), given)
}

/// Reads a debrief kelve kept: it passed its checks as it was handed in, so
/// its lines aren't checked again, as the work may have moved on since.
pub fn read_kept(text: &str) -> Result<Debrief, Vec<String>> {
    read_against(text, None, &Given::default())
}

/// A text's prose, as its words are counted and read for phrases: without
/// code spans, the targets of links and the marks of bold and italics.
fn prose(text: &str) -> String {
    let no_code = CODE_SPAN.replace_all(text, " ");
    let no_targets = LINK_TARGET.replace_all(&no_code, "]");
    no_targets.replace(['*', '_', '[', ']'], "").to_lowercase()
}

/// How many sentences some prose has.
fn sentences(text: &str) -> usize {
    SENTENCE_END.find_iter(&prose(text)).count()
}

/// The first phrase in some prose that fits any work, if there is one.
fn generic_in(text: &str) -> Option<&'static str> {
    let prose = prose(text);
    GENERIC.into_iter().find(|g| {
        prose.match_indices(g).any(|(at, _)| {
            let before = prose[..at].chars().next_back();
            let after = prose[at + g.len()..].chars().next();
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        })
    })
}

fn read_against(
    text: &str,
    change: Option<&[Changed]>,
    given: &Given<'_>,
) -> Result<Debrief, Vec<String>> {
    let mut problems = Vec::new();
    let Some(front) = md::front_matter(text) else {
        return Err(vec![format!(
            "The debrief has no front matter. Start it with `---`, then `kelve: {FORMAT}` and `title:`, then `---`."
        )]);
    };
    match front.get("kelve") {
        Some(f) if f.trim() == FORMAT => {}
        Some(f) => problems.push(format!(
            "The front matter says `kelve: {f}`. A debrief says `kelve: {FORMAT}`."
        )),
        None => problems.push(format!(
            "The front matter has no `kelve: {FORMAT}`. Add it."
        )),
    }
    let title = front.get("title").unwrap_or_default().trim().to_string();
    if title.is_empty() {
        problems.push(
            "The front matter has no `title:`. Add one: what the work did, in a few words.".into(),
        );
    } else if title.chars().count() > MOST_TITLE {
        problems.push(format!(
            "The title is {} characters long, and the most is {MOST_TITLE}. Shorten it.",
            title.chars().count()
        ));
    }

    let body = &text[front.len..];
    let offset = front.lines;
    problems.extend(md::problems_but(body, offset + 1, |t| {
        code_link(t).is_some()
    }));

    let mut section: Option<&'static str> = None;
    let mut seen: HashSet<&'static str> = HashSet::new();
    let mut did = Vec::new();
    let mut how = Vec::new();
    let mut drafts: Vec<Draft> = Vec::new();
    let mut used = Vec::new();
    let mut ideas = Vec::new();

    for line in md::lines(body) {
        let n = line.number + offset;
        let heading = (!line.code).then(|| md::heading(line.text)).flatten();
        match heading {
            Some((1, _)) => {
                problems.push(format!(
                    "Line {n} is a `#` heading. The title goes in the front matter, and sections start with `##`."
                ));
                continue;
            }
            Some((2, words)) => {
                match SECTIONS.iter().find(|s| plain(s) == plain(words)) {
                    Some(s) => {
                        if !seen.insert(s) {
                            problems.push(format!(
                                "“{s}” is in the debrief twice, the second time on line {n}. Put it all under one heading."
                            ));
                        }
                        section = Some(s);
                    }
                    None => {
                        problems.push(format!(
                            "Line {n} starts a section kelve doesn't know, “{words}”. Use only: {}.",
                            SECTIONS.join(", ")
                        ));
                        // What's under it is said once, here.
                        section = Some("");
                    }
                }
                continue;
            }
            Some((3, words)) if section == Some(DECISIONS) || section == Some(APPROACH) => {
                drafts.push(Draft {
                    title: words.to_string(),
                    line: n,
                    fields: Vec::new(),
                    why: Vec::new(),
                    in_fields: true,
                    approach: section == Some(APPROACH),
                });
                continue;
            }
            _ => {}
        }
        match section {
            None => {
                if !line.text.trim().is_empty() {
                    problems.push(format!(
                        "Line {n} isn't under a section. Start with `## {DID}`."
                    ));
                    // Say it once.
                    section = Some("");
                }
            }
            Some(DID) => did.push(line.text),
            Some(HOW) => how.push(line.text),
            Some(s @ (DECISIONS | APPROACH)) => {
                match drafts.last_mut().filter(|d| d.approach == (s == APPROACH)) {
                    None => {
                        if !line.text.trim().is_empty() {
                            problems.push(format!(
                            "Line {n}, under {s}, isn't in a choice of its own. Start each one with a `###` heading: what it chose, as a sentence."
                        ));
                        }
                    }
                    Some(d) => {
                        let blank = line.text.trim().is_empty();
                        if d.in_fields && !line.code {
                            if let Some(c) = FIELD.captures(line.text) {
                                let key = c.get(1).map_or("", |m| m.as_str()).trim().to_lowercase();
                                let value = c.get(2).map_or("", |m| m.as_str()).trim().to_string();
                                d.fields.push((key, value, n));
                                continue;
                            }
                            if blank && d.fields.is_empty() {
                                continue;
                            }
                            d.in_fields = false;
                        }
                        d.why.push(line.text.to_string());
                    }
                }
            }
            Some(USED) => {
                if line.text.trim().is_empty() {
                    continue;
                }
                match used_item(line.text) {
                    Some(u) => used.push(u),
                    None => problems.push(format!(
                        "Line {n} doesn't say a skill, its part and whether it was followed. Write it as `- rust: Errors are one enum: followed`, or `not followed`, or `didn't apply`."
                    )),
                }
            }
            Some(RESTS_ON) => {
                if line.text.trim().is_empty() {
                    continue;
                }
                match idea_item(line.text) {
                    Some(i) => ideas.push(i),
                    None => problems.push(format!(
                        "Line {n} doesn't name an idea and say what it is. Write it as `- **Exponential backoff:** waiting longer after each failure.`"
                    )),
                }
            }
            Some(_) => {}
        }
    }

    let did = joined(&did);
    let how = joined(&how);
    if did.is_empty() {
        problems.push(format!(
            "The debrief doesn't say what the work did. Add `## {DID}`, with a few sentences."
        ));
    }

    if change.is_some_and(|c| c.iter().any(|f| !f.ranges.is_empty()))
        && !did.is_empty()
        && code_links(&did).is_empty()
    {
        problems.push(format!(
            "“{DID}” has no phrase that leads to its code. Make the words about particular lines a link to them: `[the rows it draws](src/list.rs:80-99)`."
        ));
    }
    // What it did says what's different now, at a glance: checked as it's
    // handed in, not as it's read back.
    if change.is_some() && !did.is_empty() {
        let words = md::words(&did);
        let said = sentences(&did);
        if said > MOST_DID_SENTENCES {
            problems.push(format!(
                "“{DID}” has {said} sentences, and the most is {MOST_DID_SENTENCES}. Say what's different now, for someone who uses it, in at most three."
            ));
        } else if words < LEAST_DID_WORDS && given.lines > crate::due::LINES {
            // Small work can be said in a few words.
            problems.push(format!(
                "“{DID}” has {words} words, and the fewest is {LEAST_DID_WORDS}. Say what's different now, for someone who uses it, in a sentence or two."
            ));
        } else if words > MOST_DID_WORDS {
            problems.push(format!(
                "“{DID}” has {words} words, and the most is {MOST_DID_WORDS}. Cut whatever the reader wouldn't miss."
            ));
        }
        if let Some(phrase) = generic_in(&did) {
            problems.push(format!(
                "“{DID}” says “{phrase}”, which fits any work. Say what this work does."
            ));
        }
    }
    let choices = drafts.iter().filter(|d| d.approach).count();
    if change.is_some() {
        if choices > MOST_CHOICES {
            problems.push(format!(
                "There are {choices} choices under “{APPROACH}”, and the most is {MOST_CHOICES}. Keep the ones the person could teach you most from, in order."
            ));
        } else if choices == 0
            && given.lines > crate::due::LINES
            && !given.asked_how
            && !given.sent_back
        {
            problems.push(format!(
                "The change is {} lines, and there's no choice under “{APPROACH}”. Add at least one call you made in how you did the work that someone who knows the field would have a view on, with its question. If you honestly made none, hand it in again as it is.",
                given.lines
            ));
        }
    }
    // A new skill is named once with what it's for: the choices after that
    // go in it by `skill:` alone.
    let named_new: Vec<String> = drafts
        .iter()
        .filter(|d| d.approach)
        .filter_map(|d| {
            let field = |k: &str| {
                d.fields
                    .iter()
                    .find(|(key, v, _)| key == k && !v.trim().is_empty())
                    .map(|(_, v, _)| v.trim().trim_matches('`').to_string())
            };
            field("about").and(field("skill"))
        })
        .collect();
    let with_new: Option<Vec<String>> = given
        .skills
        .map(|s| s.iter().cloned().chain(named_new).collect());
    let given = &Given {
        skills: with_new.as_deref(),
        ..given.clone()
    };
    let mut decisions = Vec::new();
    let mut approach: Vec<Decision> = Vec::new();
    // Numbered as written, those that go back included, so no two share a
    // number.
    let (mut choices_seen, mut decisions_seen) = (0, 0);
    for d in drafts {
        let (into, seen) = if d.approach {
            (&mut approach, &mut choices_seen)
        } else {
            (&mut decisions, &mut decisions_seen)
        };
        *seen += 1;
        let name = format!(
            "{} {}, “{}”,",
            if d.approach { "Choice" } else { "Decision" },
            *seen,
            crate::text::clip(&d.title, 50)
        );
        let as_approach = d.approach;
        match decision(d, &name, change, as_approach, given) {
            Ok(decision) => into.push(decision),
            Err(found) => problems.extend(found),
        }
    }
    if let Some(change) = change {
        for found in code_links(body) {
            if !change
                .iter()
                .any(|c| c.path.trim_start_matches("./") == found.path)
            {
                problems.push(format!(
                    "A phrase leads to {}, which this change didn't touch. Link only to files it changed, or leave the link out.",
                    found.path
                ));
            }
        }
    }

    // Each choice that goes in a new skill knows what it's for, as the first
    // to name it said.
    let abouts: Vec<(Option<String>, String)> = approach
        .iter()
        .filter_map(|d| d.about.clone().map(|a| (d.skill.clone(), a)))
        .collect();
    for d in approach.iter_mut().filter(|d| d.about.is_none()) {
        d.about = abouts
            .iter()
            .find(|(s, _)| s.is_some() && *s == d.skill)
            .map(|(_, a)| a.clone());
    }

    // The page shows decisions part by part, and numbers them as it shows them,
    // whatever order they were written in: the first you read is always 1.
    let order: Vec<String> = parts_of(&how)
        .into_iter()
        .map(|(title, _)| plain(&title))
        .collect();
    if !order.is_empty() {
        decisions.sort_by_key(|d| {
            d.part
                .as_deref()
                .and_then(|p| order.iter().position(|o| *o == plain(p)))
                .unwrap_or(order.len())
        });
    }

    if problems.is_empty() {
        Ok(Debrief {
            title,
            did,
            how,
            decisions,
            approach,
            used,
            rests_on: ideas,
        })
    } else {
        Err(problems)
    }
}

/// Lines joined again, without the blank lines around them.
fn joined(lines: &[&str]) -> String {
    lines.join("\n").trim_matches('\n').trim_end().to_string()
}

/// A decision's fields, read and checked.
fn decision(
    d: Draft,
    name: &str,
    change: Option<&[Changed]>,
    approach: bool,
    given: &Given<'_>,
) -> Result<Decision, Vec<String>> {
    let mut problems = Vec::new();
    if d.title.trim().is_empty() {
        problems.push(format!(
            "The decision on line {} has no heading. Say what it chose, as a sentence.",
            d.line
        ));
    } else if change.is_some() && d.title.chars().count() > MOST_HEADING {
        problems.push(format!(
            "{name} has a heading of {} characters, and the most is {MOST_HEADING}. Say what it chose in one short sentence.",
            d.title.chars().count()
        ));
    }
    let mut keys: HashSet<String> = HashSet::new();
    let mut from = approach.then_some(Origin::Own);
    let mut skill = None;
    let mut ask = None;
    let mut hints: Vec<Hint> = Vec::new();
    let mut lines = Vec::new();
    let mut could_have = Vec::new();
    let mut rests_on = Vec::new();
    let mut part = None;
    let mut ways: Vec<Direction> = Vec::new();
    let mut heading = None;
    let mut section = None;
    let mut about = None;
    let mut draft = None;
    let mut has_lines = false;
    for (key, value, n) in &d.fields {
        if key == "way" {
            if !value.trim().is_empty() {
                ways.push(direction(value));
            }
            continue;
        }
        if !keys.insert(key.clone()) {
            problems.push(format!("{name} gives `{key}` twice. Give it once."));
            continue;
        }
        match key.as_str() {
            "from" => match Origin::of(value) {
                Some(o) => from = Some(o),
                None => problems.push(format!(
                    "{name} says it's from “{value}”. `from` is one of: its own call, what you said, your edit."
                )),
            },
            "lines" => {
                has_lines = true;
                for piece in value.split(';').filter(|p| !p.trim().is_empty()) {
                    match lines_in(piece) {
                        Some(l) => lines.push(l),
                        None => problems.push(format!(
                            "{name} has lines on line {n} kelve can't read, “{}”. Write a path, then line ranges: `src/fetch.rs 59-66, 70`, with more files after a semicolon.",
                            piece.trim()
                        )),
                    }
                }
            }
            "could have" => could_have = list(value, ';'),
            "rests on" => rests_on = list(value, ','),
            "part" => part = Some(value.clone()).filter(|v| !v.is_empty()),
            "skill" => skill = Some(value.trim().trim_matches('`').to_string()).filter(|v| !v.is_empty()),
            "ask" => ask = Some(value.trim().to_string()).filter(|v| !v.is_empty()),
            "heading" => {
                heading = Some(value.trim().trim_matches('`').trim_start_matches('#').trim().to_string())
                    .filter(|v| !v.is_empty())
            }
            "section" => match crate::skills::SectionKind::of(value) {
                Some(k) => section = Some(k),
                None => problems.push(format!(
                    "{name} says `section: {value}`. A section is one of: Watch out for, How you like it, Steps."
                )),
            },
            "about" => about = Some(value.trim().to_string()).filter(|v| !v.is_empty()),
            "draft" => draft = Some(value.trim().to_string()).filter(|v| !v.is_empty()),
            other if HintKind::of(other).is_some() => {
                if let Some(kind) = HintKind::of(other)
                    && !value.trim().is_empty()
                {
                    hints.push(Hint {
                        kind,
                        text: value.trim().to_string(),
                    });
                }
            }
            other => problems.push(format!(
                "{name} has a field kelve doesn't know, `{other}`, on line {n}. Use only from, lines, could have, rests on, part, skill, about, ask, draft, way, heading, section, mistake, default and step."
            )),
        }
    }
    if !approach && from.is_none() && !keys.contains("from") {
        problems.push(format!(
            "{name} doesn't say where it came from. Add `- from:` with its own call, what you said or your edit."
        ));
    }
    if !has_lines {
        problems.push(format!(
            "{name} has no lines. Add `- lines:` with the path and the line ranges in the change, such as `src/fetch.rs 59-66`."
        ));
    }
    if let Some(change) = change {
        for l in &lines {
            problems.extend(in_change(l, name, change));
        }
        if approach {
            match &ask {
                None => problems.push(format!(
                    "{name} doesn't ask anything. Add `- ask:` with the one question only the person can answer here."
                )),
                Some(a) if !is_question(a) => problems.push(format!(
                    "{name} asks “{a}”, which isn't a question. Make `ask` the one question only the person can answer here: at least {LEAST_ASK_WORDS} words, ending with a question mark."
                )),
                Some(_) => {}
            }
            // Ways are no longer asked for: a debrief kept with them still reads.
            if !ways.is_empty() && (ways.len() < LEAST_WAYS || ways.len() > MOST_WAYS) {
                problems.push(format!(
                    "{name} gives {} ways into a rule. Give {LEAST_WAYS} or {MOST_WAYS}, each as `- way:`, the one you took first, so there's a choice.",
                    ways.len()
                ));
            }
            for (i, w) in ways.iter().enumerate() {
                let words = md::words(&w.text);
                if words == 0 {
                    problems.push(format!(
                        "{name}'s way {} has no words. Say the way in a line.",
                        i + 1
                    ));
                } else if words > MOST_WAY_WORDS {
                    problems.push(format!(
                        "{name}'s way {} is {words} words, and the most is {MOST_WAY_WORDS}. Say it in a line: the person writes the rule.",
                        i + 1
                    ));
                }
                if let Some(l) = w.here.as_deref().and_then(code_link_of) {
                    problems.extend(in_change(&l, name, change));
                }
            }
            match &draft {
                None => problems.push(format!(
                    "{name} has no `- draft:`. Draft, in a sentence or two, the answer the person would likely give its question: from their own words when they corrected you, else from the reason you gave."
                )),
                Some(t) if md::words(t) > MOST_DRAFT_WORDS => problems.push(format!(
                    "{name}'s draft is {} words, and the most is {MOST_DRAFT_WORDS}. Say the answer in a sentence or two.",
                    md::words(t)
                )),
                Some(_) => {}
            }
            match &heading {
                None => problems.push(format!(
                    "{name} has no `- heading:`. Give the heading the part would have in a skill, in a few words that hold in any project: `Locks in async code`."
                )),
                Some(h) if h.chars().count() > MOST_PART_HEADING => problems.push(format!(
                    "{name}'s heading is {} characters, and the most is {MOST_PART_HEADING}. Name the habit in a few words.",
                    h.chars().count()
                )),
                Some(_) => {}
            }
            if section.is_none() && !keys.contains("section") {
                problems.push(format!(
                    "{name} has no `- section:`. Say where in a skill it would go: Watch out for, How you like it or Steps."
                ));
            }
            // The question, the ways and the heading hold in any project: what
            // was done here goes in the why, with its links.
            if let Some(own) = given.own {
                let said = ask
                    .iter()
                    .map(|a| ("`ask`".to_string(), a.as_str()))
                    .chain(
                        heading
                            .iter()
                            .map(|h| ("`heading`".to_string(), h.as_str())),
                    )
                    .chain(
                        ways.iter()
                            .enumerate()
                            .map(|(i, w)| (format!("way {}", i + 1), w.text.as_str())),
                    );
                for (field, text) in said {
                    if let Some(found) = own.named_in(text) {
                        problems.push(format!(
                            "{name}'s {field} names {found}, which is this project's own. Ask about the habit, in words anyone doing this kind of work could answer for their own project; say what you did here in the why."
                        ));
                    }
                }
            }
            for h in &hints {
                let field = h.kind.field();
                let words = md::words(&h.text);
                if words > MOST_HINT_WORDS {
                    problems.push(format!(
                        "{name}'s `{field}` is {words} words, and the most is {MOST_HINT_WORDS}. Point at the rule in a line: the person writes it."
                    ));
                }
                if let Some(phrase) = generic_in(&h.text) {
                    problems.push(format!(
                        "{name}'s `{field}` says “{phrase}”, which fits any work. Point at this work."
                    ));
                }
                for l in code_links(&h.text) {
                    problems.extend(in_change(&l, name, change));
                }
            }
            if could_have.is_empty() && ways.len() < LEAST_WAYS && draft.is_none() {
                problems.push(format!(
                    "{name} doesn't say what else it could have done. Add `- could have:` with the other ways, each as it follows “I could have”, separated by semicolons."
                ));
            } else if could_have.iter().any(|c| plain(c) == plain(&d.title)) {
                problems.push(format!(
                    "{name} gives what it chose as `could have`. Say the other ways it could have gone."
                ));
            }
        }
        // How you work is filled only from what the person corrected: a
        // choice of the agent's own goes in a skill for a kind of work,
        // named, or the one its lines are in.
        if approach && from == Some(Origin::Own) {
            let named = skill.as_deref().map(str::trim).filter(|s| !s.is_empty());
            // With none named, its first file's kind of work, as kelve
            // places it.
            let into = named.unwrap_or_else(|| {
                lines
                    .first()
                    .and_then(|l| crate::skills::work::kind_of(&l.path))
                    .unwrap_or(WorkKind::Everywhere)
                    .name()
            });
            if WorkKind::how_you_work(into) {
                problems.push(match named {
                    Some(s) => format!(
                        "{name} is your own call, and says `skill: {s}`. That skill is how the person works, and takes only what they corrected (`from: what you said` or `from: your edit`). Name the skill for the kind of work it's a practice in, such as the language's; or, for one they don't have yet, add `- about:` with what it's for, starting “Use when”."
                    ),
                    None => format!(
                        "{name} is your own call, in files of no kind of work kelve has a skill for, so its answer would have nowhere to go. Add `- skill:` with the skill for the kind of work it's a practice in; for one the person doesn't have yet, add `- about:` too, with what it's for, starting “Use when”."
                    ),
                });
            }
        }
        if let (Some(s), Some(_)) = (&skill, &about) {
            if let Some(p) = crate::skills::name_problem(s) {
                problems.push(format!("{name}'s new skill, `{s}`: {p}"));
            }
            if let Some(a) = &about
                && let Some(p) = crate::skills::description_problem(a)
            {
                problems.push(format!("{name}'s `about`: {p}"));
            }
        } else if let (Some(s), Some(skills)) = (&skill, given.skills)
            && !skills.iter().any(|k| k.eq_ignore_ascii_case(s))
        {
            if skills.is_empty() {
                problems.push(format!(
                    "{name} says `skill: {s}`, and no skills came with this job. Leave `skill` out."
                ));
            } else {
                problems.push(format!(
                    "{name} says `skill: {s}`, which isn't one of the skills given: {}. Name one of them; or, for a skill the person doesn't have yet, add `- about:` with what it's for, starting “Use when”.",
                    skills.join(", ")
                ));
            }
        }
    }
    let why = d.why.join("\n").trim_matches('\n').trim_end().to_string();
    if why.trim().is_empty() {
        problems.push(format!(
            "{name} doesn't say why. Add a sentence or two after its fields."
        ));
    } else if change.is_some() {
        if code_links(&why).is_empty() {
            problems.push(format!(
                "{name} has no phrase that leads to its code. Make the words about particular lines a link to them: `[the rows it draws](src/list.rs:80-99)`."
            ));
        }
        let words = md::words(&why);
        if approach && words < LEAST_WHY_WORDS {
            problems.push(format!(
                "{name} says why in {words} words, and the fewest is {LEAST_WHY_WORDS}. Say the point first, then the cost or what's uncertain, in plain words someone new to it can follow."
            ));
        } else if words > MOST_WHY_WORDS {
            problems.push(format!(
                "{name} says why in {words} words, and the most is {MOST_WHY_WORDS}. Keep a paragraph to one idea, and cut whatever the reader wouldn't miss."
            ));
        }
        if let Some(phrase) = generic_in(&why) {
            problems.push(format!(
                "{name} says “{phrase}”, which fits any work. Say why this way, here."
            ));
        }
    }
    match (problems.is_empty(), from) {
        (true, Some(from)) => Ok(Decision {
            title: d.title,
            from,
            lines,
            could_have,
            rests_on,
            part,
            skill,
            ask,
            hints: {
                hints.sort_by_key(|h| h.kind);
                hints
            },
            ways,
            heading,
            section,
            about,
            draft,
            why,
            line: d.line,
        }),
        _ => Err(problems),
    }
}

/// Whether a choice's `ask` is a question: it ends with a question mark and
/// has a few words. "None" and "n/a" aren't.
fn is_question(ask: &str) -> bool {
    let ask = ask.trim();
    ask.ends_with('?') && md::words(ask) >= LEAST_ASK_WORDS
}

/// What's wrong with a decision's lines, against the change.
fn in_change(lines: &Lines, name: &str, change: &[Changed]) -> Vec<String> {
    let Some(file) = change
        .iter()
        .find(|c| c.path.trim_start_matches("./") == lines.path)
    else {
        return vec![format!(
            "{name} has lines in {}, which this change didn't touch. Give lines in the files it changed.",
            lines.path
        )];
    };
    let mut problems = Vec::new();
    for r in &lines.ranges {
        if r.from == 0 || r.from > r.to {
            problems.push(format!(
                "{name} gives lines {}-{} in {}. Give the first line, then the last, counting from 1.",
                r.from, r.to, lines.path
            ));
            continue;
        }
        if !file.ranges.is_empty() && !file.ranges.iter().any(|c| r.overlaps(*c)) {
            let changed: Vec<String> = file.ranges.iter().take(5).map(|c| show(*c)).collect();
            problems.push(format!(
                "{name} gives lines {} in {}, which this change didn't add or change. Its changed lines there are {}.",
                show(*r),
                lines.path,
                changed.join(", ")
            ));
        }
    }
    problems
}

/// A run of lines as a debrief writes it.
fn show(r: Range) -> String {
    if r.from == r.to {
        r.from.to_string()
    } else {
        format!("{}-{}", r.from, r.to)
    }
}

/// A line of "What it used from your skills": `- rust: Errors are one enum: followed`.
fn used_item(line: &str) -> Option<Used> {
    let item = ITEM.captures(line)?.get(1)?.as_str().trim();
    let (skill, rest) = item.split_once(':')?;
    // `skill: part: followed`, then, when it says, `: what shows it`.
    let pieces: Vec<&str> = rest.split(':').collect();
    let at = (1..pieces.len()).find(|i| Followed::of(pieces[*i]).is_some())?;
    let skill = skill.replace("**", "").trim().trim_matches('`').to_string();
    let part = pieces[..at].join(":").replace("**", "").trim().to_string();
    if skill.is_empty() || part.is_empty() {
        return None;
    }
    Some(Used {
        skill,
        part,
        followed: Followed::of(pieces[at])?,
        how: pieces[at + 1..].join(":").trim().to_string(),
    })
}

/// A line of "What it rests on": `- **Exponential backoff:** waiting longer…`.
fn idea_item(line: &str) -> Option<Idea> {
    let c = IDEA.captures(line)?;
    let name = c.get(1).or_else(|| c.get(2))?.as_str().trim();
    let what = c.get(3).map_or("", |m| m.as_str()).trim();
    (!name.is_empty() && !what.is_empty()).then(|| Idea {
        name: name.to_string(),
        what: what.to_string(),
    })
}

/// One way research compared.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Way {
    pub name: String,
    /// What's for it and against it, in a line.
    pub says: String,
    /// Whether it's the one suggested: its name in bold.
    pub suggested: bool,
}

/// A page research looked at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub name: String,
    pub url: String,
}

/// Research on a decision, read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Research {
    /// The short answer, in markdown.
    pub answer: String,
    pub ways: Vec<Way>,
    /// The one it suggests, as its sentence says it, in markdown.
    pub suggests: String,
    pub sources: Vec<Source>,
    /// The research as written, to render.
    pub markdown: String,
}

const FOUND: &str = "#### What your agent found";

/// A list item's words, without its mark: `- **Retry 429**: …` is
/// `**Retry 429**: …`. None for a line that isn't one.
fn list_item(line: &str) -> Option<&str> {
    let t = line.trim_start();
    t.strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .map(str::trim)
}

/// Whether a line starts a table: research answers in lists, which are
/// easy to change as markdown, and tables aren't.
fn is_table(line: &str) -> bool {
    line.trim_start().starts_with('|')
}

/// Reads research on a decision, in its fixed shape: a short answer, a
/// list of the ways it compared (`- **Retry 429**: does what the server
/// asked, for a few more lines.`), the one it suggests (`**It suggests**
/// …`), and where it looked (`Sources: …`).
pub fn research(text: &str) -> Result<Research, Vec<String>> {
    let mut problems = md::problems(text, 1);
    let lines = md::lines(text);
    let body: Vec<&md::Line> = lines.iter().filter(|l| !l.text.trim().is_empty()).collect();
    match body.first() {
        Some(l) if l.text.trim() == FOUND => {}
        Some(l) if l.text.trim() == WROTE => return wrote(text, &body, problems),
        _ => problems.push(format!(
            "Research starts with `{FOUND}`, or `{WROTE}` when you were asked to write something. Add it as the first line."
        )),
    }
    if body.iter().any(|l| !l.code && is_table(l.text)) {
        problems.push("Research compares ways in a list, never a table: the person changes it as markdown. Give each way a line, `- **The way**: one thing for it, and one against.`".into());
    }
    let ends_answer = |l: &&&md::Line| {
        !l.code
            && (list_item(l.text).is_some()
                || is_table(l.text)
                || l.text.trim_start().starts_with("**It suggests**")
                || l.text.trim_start().to_lowercase().starts_with("sources:"))
    };
    let answer: Vec<&str> = body
        .iter()
        .skip(1)
        .take_while(|l| !ends_answer(l))
        .map(|l| l.text)
        .collect();
    let answer = answer.join("\n");
    if answer.trim().is_empty() {
        problems.push("Research gives no short answer. Say what you found, in a sentence or two, before the ways.".into());
    } else if md::words(&answer) > MOST_ANSWER_WORDS {
        problems.push(format!(
            "The short answer has {} words, and the most is {MOST_ANSWER_WORDS}. Say what you found in a sentence or two; the ways hold the rest.",
            md::words(&answer)
        ));
    }

    // The ways it compared, a list item each, the one it suggests in bold.
    // The answer lands on the person's page as text: a list is for when ways
    // are worth comparing.
    let mut ways = Vec::new();
    for item in body
        .iter()
        .skip(1)
        .skip_while(|l| !ends_answer(l))
        .take_while(|l| l.code || !l.text.trim_start().starts_with("**It suggests**"))
        .filter(|l| !l.code)
        .filter_map(|l| list_item(l.text))
    {
        let bold = item.starts_with("**");
        let (name, says) = if bold {
            match item[2..].split_once("**") {
                Some((name, rest)) => (name.trim_end_matches(':'), rest),
                None => (item, ""),
            }
        } else {
            item.split_once(':').unwrap_or((item, ""))
        };
        let says = says.trim_start_matches(':').trim();
        if name.trim().is_empty() || says.is_empty() {
            problems.push(format!(
                "“{}” doesn't say what's for it and against it. Write each way as `- **The way**: one thing for it, and one against.`",
                crate::text::clip(item, 40)
            ));
            continue;
        }
        ways.push(Way {
            name: name.trim().to_string(),
            says: says.to_string(),
            suggested: bold,
        });
    }
    if ways.len() == 1 {
        problems.push("Research compares one way. Give at least two, the one there now among them, or leave the list out when the short answer says it.".into());
    }
    if ways.len() > MOST_OPTIONS {
        problems.push(format!(
            "Research compares {} ways, and the most is {MOST_OPTIONS}. Keep the ones that matter.",
            ways.len()
        ));
    }

    let suggests = body
        .iter()
        .find(|l| !l.code && l.text.trim_start().starts_with("**It suggests**"))
        .map(|l| l.text.trim().to_string());
    if suggests.is_none() && !ways.is_empty() {
        problems.push(
            "Research compares ways and doesn't say which it suggests. Add a line starting `**It suggests**`."
                .into(),
        );
    }

    let sources_line = body
        .iter()
        .find(|l| !l.code && l.text.trim_start().to_lowercase().starts_with("sources:"));
    let sources: Vec<Source> = sources_line
        .map(|l| {
            WEB_LINK
                .captures_iter(l.text)
                .map(|c| Source {
                    name: c.get(1).map_or("", |m| m.as_str()).to_string(),
                    url: c.get(2).map_or("", |m| m.as_str()).to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    if sources.is_empty() {
        problems.push("Research doesn't say where it looked. End with `Sources:` and a link to each page you read, such as `[RFC 9110](https://www.rfc-editor.org/rfc/rfc9110)`.".into());
    }
    if md::words(text) > MOST_RESEARCH_WORDS {
        problems.push(format!(
            "Research has {} words, and the most is {MOST_RESEARCH_WORDS}. Keep to the answer, the ways, the suggestion and the sources.",
            md::words(text)
        ));
    }
    if let Some(phrase) = generic_in(text) {
        problems.push(format!(
            "Research says “{phrase}”, which fits any work. Say what you found about this decision."
        ));
    }
    if problems.is_empty() {
        Ok(Research {
            answer: answer.trim().to_string(),
            ways,
            suggests: suggests.unwrap_or_default(),
            sources,
            markdown: text.trim().to_string(),
        })
    } else {
        Err(problems)
    }
}

const WROTE: &str = "#### What your agent wrote";

/// What the person asked their agent to write for them, as their skill
/// would hold it: markdown under its heading, in a few words or a block of
/// code, with no ways or sources of its own.
fn wrote(
    text: &str,
    body: &[&md::Line],
    mut problems: Vec<String>,
) -> Result<Research, Vec<String>> {
    let written: Vec<&str> = body.iter().skip(1).map(|l| l.text).collect();
    let written = written.join("\n");
    if written.trim().is_empty() {
        problems.push("It says it wrote something, and nothing follows. Write what they asked for under the heading.".into());
    }
    if md::words(text) > MOST_RESEARCH_WORDS {
        problems.push(format!(
            "What you wrote has {} words, and the most is {MOST_RESEARCH_WORDS}. Write only what they asked for.",
            md::words(text)
        ));
    }
    if let Some(phrase) = generic_in(text) {
        problems.push(format!(
            "What you wrote says “{phrase}”, which fits any work. Say it plainly."
        ));
    }
    if problems.is_empty() {
        Ok(Research {
            answer: written.trim().to_string(),
            ways: Vec::new(),
            suggests: String::new(),
            sources: Vec::new(),
            markdown: text.trim().to_string(),
        })
    } else {
        Err(problems)
    }
}

/// Reads an explanation of an idea: markdown, at most about 200 words,
/// using the change as its example.
pub fn explanation(text: &str) -> Result<String, Vec<String>> {
    let mut problems = md::problems(text, 1);
    let words = md::words(text);
    if text.trim().is_empty() {
        problems.push("The explanation is empty. Explain the idea in a short paragraph or two, using this change as the example.".into());
    } else if words > MOST_EXPLAIN_WORDS {
        problems.push(format!(
            "The explanation has {words} words, and the most is about 200. Keep to what the idea is and how this change uses it."
        ));
    }
    for line in md::lines(text) {
        if !line.code && matches!(md::heading(line.text), Some((1..=3, _))) {
            problems.push(format!(
                "Line {} is a heading. An explanation sits under the idea, so leave headings out, or use `####`.",
                line.number
            ));
        }
    }
    if let Some(phrase) = generic_in(text) {
        problems.push(format!(
            "The explanation says “{phrase}”, which fits any work. Say what the idea is, and how this change uses it."
        ));
    }
    if problems.is_empty() {
        Ok(text.trim().to_string())
    } else {
        Err(problems)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEBRIEF: &str = "---
kelve: debrief/1
title: Retry failed downloads with a growing wait
---

## What it did

When a download fails because of the network or the server, fetch now
[tries again, up to 5 times](src/fetch.rs:59-66), waiting longer each time.

## How it works

Every download now goes through `with_retries()`, in `src/retry.rs`.
When a request fails, it asks `should_retry()` whether the failure might pass:

- timeouts and dropped connections: **yes**
- anything that says the request is wrong, 4xx: **no**

## Decisions

### Retry only failures that might pass next time
- from: its own call
- lines: src/fetch.rs 59-66
- could have: retried every failure; retried 429 too
- rests on: HTTP status codes, Idempotence

Timeouts, dropped connections and server errors often clear up by
themselves. A 4xx [means the request itself is wrong](src/fetch.rs:59-66).

### Bad arguments exit with 1
- from: your edit
- lines: src/args.rs 15; src/retry.rs 8-9, 13
- part: The command line

- `1` says [fetch was called wrong](src/args.rs:15).
- `2` says fetch itself failed.

## What it used from your skills

- rust: Errors are one enum, with a message for each: followed
- rust: Fix clippy warnings, never quiet them: didn't apply

## What it rests on

- **Exponential backoff:** waiting longer after each failure: 1, 2, 4, 8 seconds.
- **Jitter**: a little randomness added to a wait.
";

    fn change() -> Vec<Changed> {
        vec![
            Changed {
                path: "src/fetch.rs".into(),
                ranges: vec![Range::new(55, 70)],
            },
            Changed {
                path: "src/args.rs".into(),
                ranges: vec![Range::new(15, 15)],
            },
            Changed {
                path: "src/retry.rs".into(),
                ranges: vec![Range::new(1, 69)],
            },
        ]
    }

    #[test]
    fn the_specs_debrief_reads() {
        let d = read(DEBRIEF, &change()).unwrap();
        assert_eq!(d.title, "Retry failed downloads with a growing wait");
        assert!(d.did.starts_with("When a download fails"));
        assert!(d.did.ends_with("waiting longer each time."));
        assert!(
            d.how
                .contains("- anything that says the request is wrong, 4xx: **no**")
        );
        assert_eq!(d.decisions.len(), 2);

        let first = &d.decisions[0];
        assert_eq!(first.title, "Retry only failures that might pass next time");
        assert_eq!(first.from, Origin::Own);
        assert_eq!(
            first.lines,
            vec![Lines {
                path: "src/fetch.rs".into(),
                ranges: vec![Range::new(59, 66)]
            }]
        );
        assert_eq!(
            first.could_have,
            vec!["retried every failure", "retried 429 too"]
        );
        assert_eq!(first.rests_on, vec!["HTTP status codes", "Idempotence"]);
        assert_eq!(first.part, None);
        assert!(first.why.starts_with("Timeouts, dropped"));
        assert!(first.why.contains("request itself is wrong"));
        assert_eq!(first.line, 21);

        let second = &d.decisions[1];
        assert_eq!(second.from, Origin::Edit);
        assert_eq!(second.part.as_deref(), Some("The command line"));
        assert_eq!(
            second.lines[1],
            Lines {
                path: "src/retry.rs".into(),
                ranges: vec![Range::new(8, 9), Range::new(13, 13)]
            }
        );
        // A why that's a list, after a blank line, isn't fields.
        assert!(second.why.starts_with("- `1` says"));

        assert_eq!(
            d.used,
            vec![
                Used {
                    skill: "rust".into(),
                    part: "Errors are one enum, with a message for each".into(),
                    followed: Followed::Followed,
                    how: String::new(),
                },
                Used {
                    skill: "rust".into(),
                    part: "Fix clippy warnings, never quiet them".into(),
                    followed: Followed::DidntApply,
                    how: String::new(),
                },
            ]
        );
        assert_eq!(
            d.rests_on,
            vec![
                Idea {
                    name: "Exponential backoff".into(),
                    what: "waiting longer after each failure: 1, 2, 4, 8 seconds.".into()
                },
                Idea {
                    name: "Jitter".into(),
                    what: "a little randomness added to a wait.".into()
                },
            ]
        );
    }

    #[test]
    fn a_short_debrief_needs_only_what_it_did_and_how() {
        let text = "---\nkelve: debrief/1\ntitle: Fix a typo\n---\n\n## What it did\n\nFixed a typo.\n\n## How it works\n\nOne word in the README.\n";
        let d = read(text, &[]).unwrap();
        assert!(d.decisions.is_empty() && d.used.is_empty() && d.rests_on.is_empty());
    }

    fn problems(text: &str) -> Vec<String> {
        read(text, &change()).unwrap_err()
    }

    #[test]
    fn decisions_must_be_in_the_change() {
        let moved = DEBRIEF.replace("src/fetch.rs 59-66", "src/fetch.rs 10-20");
        let found = problems(&moved);
        assert_eq!(
            found,
            vec![
                "Decision 1, “Retry only failures that might pass next time”, gives lines 10-20 in src/fetch.rs, which this change didn't add or change. Its changed lines there are 55-70."
            ]
        );
        let elsewhere = DEBRIEF.replace("src/fetch.rs 59-66", "src/http.rs 59-66");
        assert!(problems(&elsewhere)[0].contains("in src/http.rs, which this change didn't touch"));
        // Kept, it reads whatever lines it gives: the work may have moved on.
        assert!(read_kept(&elsewhere).is_ok());
        assert!(read_kept("no front matter").is_err());
        let backwards = DEBRIEF.replace("src/fetch.rs 59-66", "src/fetch.rs 66-59");
        assert!(problems(&backwards)[0].contains("Give the first line, then the last"));
        let none = DEBRIEF.replace("- lines: src/fetch.rs 59-66\n", "");
        assert!(problems(&none)[0].contains("has no lines"));
        let unreadable = DEBRIEF.replace("src/fetch.rs 59-66", "somewhere near the top");
        assert!(problems(&unreadable)[0].contains("kelve can't read"));
        // Other ways of writing lines read too.
        for fine in [
            "src/fetch.rs:59-66",
            "./src/fetch.rs 59–66",
            "`src/fetch.rs` 59, 60-61",
            "src/fetch.rs",
        ] {
            let text = DEBRIEF.replace("src/fetch.rs 59-66", fine);
            assert!(
                read(&text, &change()).is_ok(),
                "{fine}: {:?}",
                read(&text, &change())
            );
        }
        // A file with no changed lines, such as one deleted, takes any.
        let mut deleted = change();
        deleted[0].ranges.clear();
        assert!(read(&moved, &deleted).is_ok());
    }

    #[test]
    fn from_is_one_of_three() {
        let wrong = DEBRIEF.replace("from: its own call", "from: my own idea");
        assert_eq!(
            problems(&wrong),
            vec![
                "Decision 1, “Retry only failures that might pass next time”, says it's from “my own idea”. `from` is one of: its own call, what you said, your edit."
            ]
        );
        for fine in ["Its own call.", "WHAT YOU SAID", "your edit"] {
            let text = DEBRIEF.replace("from: its own call", &format!("from: {fine}"));
            assert!(read(&text, &change()).is_ok(), "{fine}");
        }
        let missing = DEBRIEF.replace("- from: its own call\n", "");
        assert!(problems(&missing)[0].contains("doesn't say where it came from"));
    }

    #[test]
    fn a_decision_has_known_fields_once_and_says_why() {
        let unknown = DEBRIEF.replace("- part: The command line", "- because: it had to");
        assert!(problems(&unknown)[0].contains("a field kelve doesn't know, `because`"));
        let twice = DEBRIEF.replace("- part: The command line", "- from: your edit");
        assert!(problems(&twice)[0].contains("gives `from` twice"));
        let no_why = DEBRIEF.replace(
            "Timeouts, dropped connections and server errors often clear up by\nthemselves. A 4xx [means the request itself is wrong](src/fetch.rs:59-66).\n",
            "",
        );
        assert!(problems(&no_why)[0].contains("doesn't say why"));
        let stray = DEBRIEF.replace("## Decisions\n", "## Decisions\n\nSome words first.\n");
        assert!(problems(&stray)[0].contains("isn't in a choice of its own"));
    }

    #[test]
    fn a_summary_and_choices_are_enough_and_every_choice_asks() {
        let change = [Changed {
            path: "a.rs".into(),
            ranges: vec![Range::new(1, 9)],
        }];
        let text = "---\nkelve: debrief/1\ntitle: T\n---\n\n## What it did\n\nIt [did it](a.rs:1-2).\n\n## How it went about it\n\n### By hand\n- lines: a.rs 1-2\n- could have: used a crate\n- ask: When is a crate worth it?\n- draft: A few lines by hand, until it needs more than a loop.\n- way: a few lines by hand\n- way: a crate for anything past a loop\n- heading: Crates or code by hand\n- section: How you like it\n\n[A few lines](a.rs:1-2) do the whole job here, and the project adds no dependency it can do without.\n";
        let d = read(text, &change).expect("a summary and a choice are enough");
        assert!(d.how.is_empty() && d.decisions.is_empty());
        assert_eq!(
            d.approach[0].ask.as_deref(),
            Some("When is a crate worth it?")
        );
        let silent = text.replace("- ask: When is a crate worth it?\n- draft: A few lines by hand, until it needs more than a loop.\n", "");
        assert!(read(&silent, &change).unwrap_err()[0].contains("doesn't ask anything"));
        // What was kept reads as it is, from before this was asked.
        assert!(read_kept(&silent).is_ok());
    }

    /// A debrief with one choice in how it went about it, whose fields and
    /// why the content checks read.
    const CHOICE: &str = "---\nkelve: debrief/1\ntitle: Retry failed downloads\n---\n\n## What it did\n\nWhen a download fails because the network dropped, fetch now [tries again, up to 5 times](a.rs:1-2), waiting longer each time.\n\n## How it went about it\n\n### Write the waiting by hand, with no retry library\n- lines: a.rs 1-2\n- could have: used the backoff crate; used tokio-retry\n- skill: rust\n- ask: When is a crate worth it, rather than a few lines by hand?\n- draft: A few lines by hand, until it needs more than a loop.\n- way: by hand, under a screenful of code [as here](a.rs:1-2)\n- way: a crate whenever one does it\n- way: look in `Cargo.toml` for one first\n- heading: Crates or code by hand\n- section: How you like it\n\n**The whole of it is [a few lines](a.rs:1-2)**, and the project adds no dependency it can do without. A crate would bring its own ideas with it.\n";

    fn choice_change() -> Vec<Changed> {
        vec![Changed {
            path: "a.rs".into(),
            ranges: vec![Range::new(1, 9)],
        }]
    }

    fn given_problems(text: &str, given: &Given<'_>) -> Vec<String> {
        read_given(text, &choice_change(), given).unwrap_err()
    }

    #[test]
    fn choices_are_numbered_as_written_those_sent_back_included() {
        let rust = ["rust".to_string()];
        let given = Given {
            skills: Some(&rust),
            lines: 40,
            ..Given::default()
        };
        let choice = CHOICE.split("## How it went about it\n").nth(1).unwrap();
        let no_draft = |title: &str| {
            choice
                .replace(
                    "### Write the waiting by hand, with no retry library",
                    title,
                )
                .replace(
                    "- draft: A few lines by hand, until it needs more than a loop.\n",
                    "",
                )
        };
        let two = format!(
            "{}{}",
            CHOICE.replace(choice, &no_draft("### Write the waiting by hand")),
            no_draft("### Wait longer each time")
        );
        let found = given_problems(&two, &given);
        assert!(
            found
                .iter()
                .any(|p| p.starts_with("Choice 1, “Write the waiting by hand”")),
            "{found:?}"
        );
        assert!(
            found
                .iter()
                .any(|p| p.starts_with("Choice 2, “Wait longer each time”")),
            "{found:?}"
        );
    }

    #[test]
    fn a_choice_says_what_else_it_could_have_done_and_asks_a_real_question() {
        let rust = ["rust".to_string()];
        let given = Given {
            skills: Some(&rust),
            lines: 40,
            ..Given::default()
        };
        assert!(read_given(CHOICE, &choice_change(), &given).is_ok());
        let none = CHOICE.replace(
            "- could have: used the backoff crate; used tokio-retry\n",
            "",
        );
        // Its ways say what else it could have done.
        assert!(read_given(&none, &choice_change(), &given).is_ok());
        let same = CHOICE.replace(
            "- could have: used the backoff crate; used tokio-retry",
            "- could have: Write the waiting by hand, with no retry library",
        );
        assert!(given_problems(&same, &given)[0].contains("gives what it chose as `could have`"));
        for not_one in ["none", "n/a", "Why?", "Whether to use a crate."] {
            let text = CHOICE.replace(
                "- ask: When is a crate worth it, rather than a few lines by hand?",
                &format!("- ask: {not_one}"),
            );
            let found = given_problems(&text, &given);
            assert!(
                found[0].contains("isn't a question"),
                "{not_one}: {found:?}"
            );
        }
    }

    #[test]
    fn a_question_has_a_draft_of_its_answer_and_needs_no_ways() {
        let given = Given::default();
        let d = read_given(CHOICE, &choice_change(), &given).unwrap();
        assert_eq!(
            d.approach[0].draft.as_deref(),
            Some("A few lines by hand, until it needs more than a loop.")
        );
        let none = CHOICE.replace(
            "- draft: A few lines by hand, until it needs more than a loop.\n",
            "",
        );
        assert!(given_problems(&none, &given)[0].contains("has no `- draft:`"));
        let long = CHOICE.replace(
            "- draft: A few lines",
            &format!("- draft: {}A few lines", "and then ".repeat(25)),
        );
        assert!(given_problems(&long, &given)[0].contains("the most is 50"));
        let no_ways = CHOICE
            .replace(
                "- way: by hand, under a screenful of code [as here](a.rs:1-2)\n",
                "",
            )
            .replace("- way: a crate whenever one does it\n", "")
            .replace("- way: look in `Cargo.toml` for one first\n", "");
        assert!(read_given(&no_ways, &choice_change(), &given).is_ok());
    }

    #[test]
    fn a_choice_offers_ways_into_a_rule_without_writing_it() {
        let given = Given::default();
        let d = read_given(CHOICE, &choice_change(), &given).expect("its ways read");
        let c = &d.approach[0];
        assert_eq!(c.ways.len(), 3);
        // The way it took first, with where it's seen apart from its words.
        assert_eq!(c.ways[0].text, "by hand, under a screenful of code");
        assert_eq!(c.ways[0].here.as_deref(), Some("[as here](a.rs:1-2)"));
        assert_eq!(c.ways[2].here, None);
        assert_eq!(c.heading.as_deref(), Some("Crates or code by hand"));
        assert_eq!(c.section, Some(crate::skills::SectionKind::HowYouLikeIt));
        let one = CHOICE
            .replace("- way: a crate whenever one does it\n", "")
            .replace("- way: look in `Cargo.toml` for one first\n", "");
        assert!(given_problems(&one, &given)[0].contains("gives 1 ways into a rule"));
        let long = CHOICE.replace(
            "- way: a crate whenever",
            &format!("- way: {}a crate whenever", "and then ".repeat(8)),
        );
        assert!(given_problems(&long, &given)[0].contains("the most is 18"));
        let elsewhere = CHOICE.replace("[as here](a.rs:1-2)", "[as here](b.rs:1-2)");
        assert!(!given_problems(&elsewhere, &given).is_empty());
        let no_heading = CHOICE.replace("- heading: Crates or code by hand\n", "");
        assert!(given_problems(&no_heading, &given)[0].contains("has no `- heading:`"));
        let no_section = CHOICE.replace("- section: How you like it\n", "");
        assert!(given_problems(&no_section, &given)[0].contains("has no `- section:`"));
        let odd_section = CHOICE.replace("- section: How you like it", "- section: Errors");
        assert!(given_problems(&odd_section, &given)[0].contains("A section is one of"));
        // A debrief kept from before ways were asked for still reads.
        assert!(read_kept(&one).is_ok());
    }

    #[test]
    fn a_choice_asks_about_the_habit_not_the_project() {
        let own = crate::own::Own::of(
            [(
                "a.rs",
                vec![
                    (1, "const WAITER_GONE: Duration = Duration::from_secs(15);"),
                    (2, "fn retry_download() {}"),
                ],
            )],
            ["fetcher"],
        );
        let given = Given {
            own: Some(&own),
            ..Given::default()
        };
        assert!(read_given(CHOICE, &choice_change(), &given).is_ok());
        for (from, to, found) in [
            (
                "When is a crate worth it, rather than a few lines by hand?",
                "Should `retry_download` use a crate?",
                "retry_download",
            ),
            (
                "When is a crate worth it, rather than a few lines by hand?",
                "Is forgetting after 15 seconds right?",
                "15",
            ),
            (
                "- heading: Crates or code by hand",
                "- heading: WAITER_GONE and crates",
                "WAITER_GONE",
            ),
            (
                "- way: a crate whenever one does it",
                "- way: a crate, as fetcher does",
                "fetcher",
            ),
            (
                "- way: look in `Cargo.toml` for one first",
                "- way: look in a.rs first",
                "a.rs",
            ),
        ] {
            let text = CHOICE.replace(from, to);
            let problems = given_problems(&text, &given);
            assert!(
                problems
                    .iter()
                    .any(|p| p.contains(&format!("names {found}, which is this project's own"))),
                "{to}: {problems:?}"
            );
        }
        // The why may say what was done here: it's where that goes.
        let why = CHOICE.replace(
            "A crate would bring its own ideas with it.",
            "`retry_download` waits 15 seconds at most.",
        );
        assert!(read_given(&why, &choice_change(), &given).is_ok());
    }

    #[test]
    fn a_choice_can_lead_to_a_skill_the_person_doesnt_have_yet() {
        let rust = ["rust".to_string()];
        let given = Given {
            skills: Some(&rust),
            ..Given::default()
        };
        let tests = CHOICE.replace(
            "- skill: rust",
            "- skill: tests\n- about: Use when writing or changing tests: where they live and what they check.",
        );
        let d =
            read_given(&tests, &choice_change(), &given).expect("a new skill, with what it's for");
        assert_eq!(d.approach[0].skill.as_deref(), Some("tests"));
        assert!(
            d.approach[0]
                .about
                .as_deref()
                .is_some_and(|a| a.starts_with("Use when"))
        );
        let no_when = tests.replace("Use when writing or changing tests", "Tests");
        assert!(given_problems(&no_when, &given)[0].contains("doesn't say when to use the skill"));
        let bad_name = tests.replace("- skill: tests", "- skill: My Tests");
        assert!(given_problems(&bad_name, &given)[0].contains("new skill, `My Tests`"));
    }

    #[test]
    fn a_new_skill_is_named_once_with_what_its_for() {
        let rust = ["rust".to_string()];
        let given = Given {
            skills: Some(&rust),
            ..Given::default()
        };
        let first = CHOICE.replace(
            "- skill: rust",
            "- skill: tests\n- about: Use when writing or changing tests.",
        );
        let choice = CHOICE.split("## How it went about it\n").nth(1).unwrap();
        let second = choice
            .replace(
                "### Write the waiting by hand, with no retry library",
                "### Keep the tests beside the code",
            )
            .replace("- skill: rust", "- skill: tests")
            .replace("Crates or code by hand", "Where tests live")
            .replace(
                "When is a crate worth it, rather than a few lines by hand?",
                "Where should a module's tests live, beside it or apart?",
            );
        let both = format!("{}\n{second}", first.trim_end());
        let d = read_given(&both, &choice_change(), &given).expect("named once, with about");
        assert_eq!(d.approach.len(), 2);
        assert_eq!(
            d.approach[1].about.as_deref(),
            Some("Use when writing or changing tests.")
        );
        // Named with no about anywhere, it's still sent back.
        let none = both.replace("\n- about: Use when writing or changing tests.", "");
        assert!(
            given_problems(&none, &given)
                .iter()
                .any(|p| p.contains("`skill: tests`, which isn't one of the skills given"))
        );
    }

    #[test]
    fn how_you_work_is_named_only_on_what_the_person_corrected() {
        let rust = ["rust".to_string(), "everywhere".to_string()];
        let given = Given {
            skills: Some(&rust),
            ..Given::default()
        };
        // The agent's own call can't go there.
        let own = CHOICE.replace("- skill: rust", "- skill: everywhere");
        let found = given_problems(&own, &given);
        assert!(
            found.iter().any(
                |p| p.contains("is your own call, and says `skill: everywhere`")
                    && p.contains("takes only what they corrected")
            ),
            "{found:?}"
        );
        // What the person said, or changed after, can.
        for from in ["what you said", "your edit"] {
            let theirs = own.replace(
                "- lines: a.rs 1-2\n- could have",
                &format!("- from: {from}\n- lines: a.rs 1-2\n- could have"),
            );
            let d = read_given(&theirs, &choice_change(), &given).expect(from);
            assert_eq!(d.approach[0].skill.as_deref(), Some("everywhere"));
        }
        // Its own call in a file of no kind of work, with no skill named,
        // would land there too: it's sent back to name one.
        let nowhere = CHOICE
            .replace("a.rs", "notes.xyz")
            .replace("- skill: rust\n", "");
        let change = vec![Changed {
            path: "notes.xyz".into(),
            ranges: vec![Range::new(1, 9)],
        }];
        let found = read_given(&nowhere, &change, &given).unwrap_err();
        assert!(
            found
                .iter()
                .any(|p| p.contains("in files of no kind of work kelve has a skill for")),
            "{found:?}"
        );
        // Named for the kind of work it's a practice in, it's taken.
        let named = nowhere.replace(
            "- ask:",
            "- skill: notes\n- about: Use when writing notes.\n- ask:",
        );
        assert!(read_given(&named, &change, &given).is_ok());
        // With none named, in a file of a kind kelve knows, it goes there.
        assert!(
            read_given(
                &CHOICE.replace("- skill: rust\n", ""),
                &choice_change(),
                &given
            )
            .is_ok()
        );
    }

    #[test]
    fn a_choices_skill_is_one_of_those_given() {
        let rust = ["rust".to_string(), "everywhere".to_string()];
        let given = Given {
            skills: Some(&rust),
            ..Given::default()
        };
        assert!(read_given(CHOICE, &choice_change(), &given).is_ok());
        let other = CHOICE.replace("- skill: rust", "- skill: python");
        let found = given_problems(&other, &given);
        assert!(
            found[0]
                .contains("`skill: python`, which isn't one of the skills given: rust, everywhere"),
            "{found:?}"
        );
        let none: [String; 0] = [];
        let found = given_problems(
            CHOICE,
            &Given {
                skills: Some(&none),
                ..Given::default()
            },
        );
        assert!(
            found[0].contains("no skills came with this job"),
            "{found:?}"
        );
        // Not given, not checked: as a kept debrief is read.
        assert!(read(&other, &choice_change()).is_ok());
    }

    #[test]
    fn what_it_did_and_why_are_short_and_about_this_work() {
        let given = Given {
            lines: 40,
            ..Given::default()
        };
        let long_did = CHOICE.replace(
            "waiting longer each time.",
            "waiting longer each time. It logs each try. It gives up after a minute. It says so.",
        );
        assert!(
            given_problems(&long_did, &given)[0].contains("has 4 sentences, and the most is 3")
        );
        let short_did = CHOICE.replace(
            "When a download fails because the network dropped, fetch now [tries again, up to 5 times](a.rs:1-2), waiting longer each time.",
            "Fetch [retries](a.rs:1-2).",
        );
        assert!(
            given_problems(&short_did, &given)[0].contains("has 2 words, and the fewest is 12")
        );
        // Small work can be said in a few words.
        assert!(read_given(&short_did, &choice_change(), &Given::default()).is_ok());
        let wordy = CHOICE.replace("waiting longer each time.", &"and so on ".repeat(30));
        assert!(given_problems(&wordy, &given)[0].contains("and the most is 70"));
        let generic = CHOICE.replace("waiting longer each time.", "which improves robustness.");
        assert!(
            given_problems(&generic, &given)[0]
                .contains("says “improves robustness”, which fits any work")
        );
        let short_why = CHOICE.replace(
            " A crate would bring its own ideas with it.",
            "",
        )
        .replace("**The whole of it is [a few lines](a.rs:1-2)**, and the project adds no dependency it can do without.", "[A few lines](a.rs:1-2), no dependency.");
        assert!(
            given_problems(&short_why, &given)[0]
                .contains("says why in 5 words, and the fewest is 10")
        );
        let long_why = CHOICE.replace(
            "A crate would bring its own ideas with it.",
            &"More words here. ".repeat(40),
        );
        assert!(given_problems(&long_why, &given)[0].contains("and the most is 60"));
        let generic_why = CHOICE.replace(
            "A crate would bring its own ideas with it.",
            "It handles the logic as needed.",
        );
        assert!(
            given_problems(&generic_why, &given)[0]
                .contains("says “handles the logic”, which fits any work")
        );
        // "Various" is only the word, not part of another.
        let variously = CHOICE.replace(
            "A crate would bring its own ideas with it.",
            "A crate reads variously.",
        );
        assert!(read_given(&variously, &choice_change(), &given).is_ok());
        let long_heading = CHOICE.replace(
            "### Write the waiting by hand, with no retry library",
            &format!("### {}", "Long heading ".repeat(10)),
        );
        assert!(
            given_problems(&long_heading, &given)[0]
                .contains("and the most is 90. Say what it chose")
        );
    }

    #[test]
    fn choices_are_few_and_a_real_change_has_at_least_one_once() {
        let given = Given {
            lines: 40,
            ..Given::default()
        };
        let no_choice = "---\nkelve: debrief/1\ntitle: Retry failed downloads\n---\n\n## What it did\n\nWhen a download fails because the network dropped, fetch now [tries again, up to 5 times](a.rs:1-2), waiting longer each time.\n";
        let found = given_problems(no_choice, &given);
        assert!(
            found[0].contains("The change is 40 lines, and there's no choice"),
            "{found:?}"
        );
        assert!(found[0].contains("hand it in again as it is"));
        // Asked once: sent back already, or small, or the person asked how.
        for fine in [
            Given {
                sent_back: true,
                ..given.clone()
            },
            Given {
                asked_how: true,
                ..given.clone()
            },
            Given {
                lines: 10,
                ..given.clone()
            },
        ] {
            assert!(
                read_given(no_choice, &choice_change(), &fine).is_ok(),
                "{fine:?}"
            );
        }
        let choice = CHOICE.split("## How it went about it\n").nth(1).unwrap();
        let mut many = CHOICE.to_string();
        for n in 0..8 {
            many.push_str(&choice.replace(
                "### Write the waiting by hand",
                &format!("### Choice {n} by hand"),
            ));
        }
        let found = given_problems(&many, &given);
        assert!(
            found[0].contains("There are 9 choices") && found[0].contains("the most is 8"),
            "{found:?}"
        );
    }

    #[test]
    fn research_and_explanations_say_something_about_this_work() {
        let generic = RESEARCH.replace("It means the server is busy", "It improves robustness");
        assert!(
            research(&generic)
                .unwrap_err()
                .iter()
                .any(|p| p.contains("“improves robustness”, which fits any work"))
        );
        let found = explanation("This ensures correctness, as needed.").unwrap_err();
        assert!(
            found[0].contains("“as needed”, which fits any work"),
            "{found:?}"
        );
        assert_eq!(
            sentences("One. Two? Three! `a. b.` [x](y.rs:1-2). 4.5 is not"),
            4
        );
    }

    #[test]
    fn decisions_are_numbered_in_the_order_their_parts_are_shown() {
        let text = "---\nkelve: debrief/1\ntitle: T\n---\n\n## What it did\n\nIt did it.\n\n## How it works\n\n1. **First:** one.\n2. **Second:** two.\n\n## Decisions\n\n### B\n- from: its own call\n- lines: a.rs 1\n- part: Second\n\nWhy.\n\n### C\n- from: its own call\n- lines: a.rs 3\n\nWhy.\n\n### A\n- from: its own call\n- lines: a.rs 2\n- part: First\n\nWhy.\n";
        let d = read_kept(text).expect("reads");
        let titles: Vec<&str> = d.decisions.iter().map(|x| x.title.as_str()).collect();
        assert_eq!(titles, ["A", "B", "C"]);
    }

    #[test]
    fn what_it_says_leads_to_its_code() {
        let no_link = DEBRIEF.replace(
            "[tries again, up to 5 times](src/fetch.rs:59-66)",
            "tries again, up to 5 times",
        );
        assert!(problems(&no_link)[0].contains("“What it did” has no phrase"));
        let no_link = DEBRIEF.replace(
            "[means the request itself is wrong](src/fetch.rs:59-66)",
            "means the request itself is wrong",
        );
        assert!(problems(&no_link)[0].contains("has no phrase that leads to its code"));
        // What was kept reads as it is, from before this was asked.
        assert!(read_kept(&no_link).is_ok());
        let elsewhere = DEBRIEF.replace(
            "[means the request itself is wrong](src/fetch.rs:59-66)",
            "[means the request itself is wrong](src/other.rs:1-2)",
        );
        assert!(problems(&elsewhere)[0].contains("which this change didn't touch"));
    }

    #[test]
    fn its_shape_is_checked() {
        assert!(read("no front matter", &[]).unwrap_err()[0].contains("no front matter"));
        let wrong = DEBRIEF.replace("kelve: debrief/1", "kelve: debrief/2");
        assert!(problems(&wrong)[0].contains("A debrief says `kelve: debrief/1`"));
        let untitled = DEBRIEF.replace("title: Retry failed downloads with a growing wait\n", "");
        assert!(problems(&untitled)[0].contains("no `title:`"));
        let unknown = DEBRIEF.replace("## What it rests on", "## Notes");
        let found = problems(&unknown);
        assert!(
            found[0].contains("a section kelve doesn't know, “Notes”"),
            "{found:?}"
        );
        let h1 = DEBRIEF.replace("## What it did\n", "# Title\n\n## What it did\n");
        assert!(problems(&h1)[0].contains("is a `#` heading"));
        let empty = "---\nkelve: debrief/1\ntitle: x\n---\n";
        let found = read(empty, &[]).unwrap_err();
        assert_eq!(found.len(), 1, "{found:?}");
        let loose = DEBRIEF.replace("---\n\n## What it did", "---\n\nHello.\n\n## What it did");
        assert!(problems(&loose)[0].contains("isn't under a section"));
        let twice = format!("{DEBRIEF}\n## What it did\n\nMore.\n");
        assert!(problems(&twice)[0].contains("in the debrief twice"));
        let bad_item = DEBRIEF.replace(
            "- **Jitter**: a little randomness added to a wait.",
            "- Jitter",
        );
        assert!(problems(&bad_item)[0].contains("doesn't name an idea"));
        let bad_used = DEBRIEF.replace(": didn't apply", ": maybe");
        assert!(problems(&bad_used)[0].contains("doesn't say a skill"));
    }

    #[test]
    fn only_the_markdown_kelve_shows_passes() {
        let html = DEBRIEF.replace(
            "tries again, up to 5 times",
            "tries <b>again</b>, up to 5 times",
        );
        let found = problems(&html);
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with("Line 9 has HTML in it"), "{found:?}");
        let image = DEBRIEF.replace(
            "## How it works\n",
            "## How it works\n\n![chart](https://example.com/c.png)\n",
        );
        assert!(problems(&image)[0].contains("an image"));
        let link = DEBRIEF.replace("in `src/retry.rs`", "in [retry](src/retry.rs)");
        assert!(problems(&link)[0].contains("Link only to sources on the web"));
        let source = DEBRIEF.replace(
            "in `src/retry.rs`",
            "as [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110) says",
        );
        assert!(read(&source, &change()).is_ok());
    }

    const RESEARCH: &str = "#### What your agent found

Retry **429** too. It means the server is busy, not that the request
is wrong, and it usually says when to come back.

- Leave 429 alone: nothing to change, but a busy server stops the download.
- **Retry 429, as Retry-After says**: does what the server asked, for a few more lines.

**It suggests** retrying 429, waiting at least as long as `Retry-After`.

Sources: [RFC 6585](https://www.rfc-editor.org/rfc/rfc6585), [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110)
";

    #[test]
    fn the_specs_research_reads() {
        let r = research(RESEARCH).unwrap();
        assert!(r.answer.starts_with("Retry **429** too."));
        assert!(r.answer.ends_with("when to come back."));
        assert_eq!(r.ways.len(), 2);
        assert_eq!(r.ways[0].name, "Leave 429 alone");
        assert!(!r.ways[0].suggested);
        assert_eq!(r.ways[1].name, "Retry 429, as Retry-After says");
        assert!(r.ways[1].suggested);
        assert_eq!(
            r.ways[1].says,
            "does what the server asked, for a few more lines."
        );
        assert!(r.suggests.starts_with("**It suggests** retrying 429"));
        assert_eq!(
            r.sources,
            vec![
                Source {
                    name: "RFC 6585".into(),
                    url: "https://www.rfc-editor.org/rfc/rfc6585".into()
                },
                Source {
                    name: "RFC 9110".into(),
                    url: "https://www.rfc-editor.org/rfc/rfc9110".into()
                },
            ]
        );
    }

    /// The ways in the spec's research, as its list has them.
    fn new_list() -> &'static str {
        "- Leave 429 alone: nothing to change, but a busy server stops the download.\n- **Retry 429, as Retry-After says**: does what the server asked, for a few more lines.\n"
    }

    #[test]
    fn research_keeps_its_shape() {
        let no_head = RESEARCH.replace("#### What your agent found\n", "");
        assert!(
            research(&no_head)
                .unwrap_err()
                .iter()
                .any(|p| p.contains("starts with `#### What your agent found`"))
        );
        let no_list = RESEARCH
            .lines()
            .filter(|l| !l.starts_with("- "))
            .collect::<Vec<_>>()
            .join("\n");
        // A short answer can say it all: no ways, and nothing to suggest.
        let plain = no_list
            .lines()
            .filter(|l| !l.starts_with("**It suggests**"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(research(&plain).is_ok(), "{plain}");
        // What they asked their agent to write: just that.
        let wrote = research("#### What your agent wrote\n\n```rust\nlet next = { state.lock().take() };\nsend(next).await;\n```\n")
            .expect("what was written");
        assert!(wrote.answer.starts_with("```rust") && wrote.sources.is_empty());
        assert!(research("#### What your agent wrote\n").is_err());
        let one = RESEARCH.replace(
            "- Leave 429 alone: nothing to change, but a busy server stops the download.\n",
            "",
        );
        assert!(
            research(&one)
                .unwrap_err()
                .iter()
                .any(|p| p.contains("compares one way"))
        );
        let bare = RESEARCH.replace(
            "- Leave 429 alone: nothing to change, but a busy server stops the download.",
            "- Leave 429 alone",
        );
        assert!(
            research(&bare)
                .unwrap_err()
                .iter()
                .any(|p| p.contains("for it and against it"))
        );
        // Never a table: it's awkward to change as markdown.
        let table = RESEARCH.replace(
            new_list(),
            "| Option | For | Against |\n|---|---|---|\n| Leave 429 alone | Nothing to change | A busy server stops the download |\n| **Retry 429** | Does what the server asked | A few more lines |\n",
        );
        assert!(
            research(&table)
                .unwrap_err()
                .iter()
                .any(|p| p.contains("never a table"))
        );
        let no_pick = RESEARCH.replace("**It suggests** retrying", "Retrying");
        assert!(
            research(&no_pick)
                .unwrap_err()
                .iter()
                .any(|p| p.contains("which it suggests"))
        );
        let no_sources = RESEARCH.replace("Sources: [RFC 6585](https://www.rfc-editor.org/rfc/rfc6585), [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110)", "Sources: the RFCs");
        assert!(
            research(&no_sources)
                .unwrap_err()
                .iter()
                .any(|p| p.contains("where it looked"))
        );
        let long = RESEARCH.replace("it usually says when to come back.", &"word ".repeat(90));
        assert!(
            research(&long)
                .unwrap_err()
                .iter()
                .any(|p| p.contains("short answer has"))
        );
        let html = RESEARCH.replace("Retry **429** too.", "Retry <em>429</em> too.");
        assert!(
            research(&html)
                .unwrap_err()
                .iter()
                .any(|p| p.contains("HTML"))
        );
    }

    #[test]
    fn an_explanation_is_short_markdown() {
        let text = "In this change, `wait_before()` adds up to half of each wait at random:\n\n```\nlet jitter = random_between(0, ceiling / 2);\n```\n\nWithout it, clients that failed together retry together.";
        assert_eq!(explanation(text).unwrap(), text);
        assert!(explanation("  ").unwrap_err()[0].contains("empty"));
        let long = "word ".repeat(260);
        assert!(explanation(&long).unwrap_err()[0].contains("260 words"));
        // Code doesn't count.
        let code = format!("Short.\n```\n{}\n```", "x ".repeat(400));
        assert!(explanation(&code).is_ok());
        assert!(explanation("## Jitter\nText.").unwrap_err()[0].contains("is a heading"));
        assert!(explanation("#### In this change\nText.").is_ok());
        assert!(explanation("See ![x](https://x.com/a.png)").is_err());
    }

    #[test]
    fn origins_are_written_as_the_debrief_has_them() {
        for o in Origin::ALL {
            assert_eq!(Origin::of(o.words()), Some(o));
        }
        assert_eq!(serde_json::to_value(Origin::Said).unwrap(), "said");
    }
}
