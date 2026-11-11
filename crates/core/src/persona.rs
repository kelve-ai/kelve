//! A persona: what's kept of the person's answers, one record for each
//! decision they made, and the stage that gives them to their agent at the
//! moments they apply (docs/persona.md). Each record keeps the answer as
//! they gave it beside what a model wrote from it: the rule, said to the
//! agent; the reason and an example, said with it; and its scope, triggers
//! and situations, used only for finding it.
//!
//! Choosing is plain code over the records, with no model, no embeddings
//! and no network, so the hook answers in milliseconds (`choose`): scope
//! and triggers first, then the words of what the person asked against
//! each record's situations, rule and reason, with a floor below which
//! nothing is sent. At most three records at one moment, each once a
//! session, and nothing when nothing matches. What's said is said as fact
//! about the person, calmly, with the reason (`say`). The person's own
//! sessions (`server::persona`) and a run given a set of records (`kelve
//! moment` in a check's run) both choose and say through here. No IO.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One decision the person made, as it's kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    /// The store's id: 0 for one not kept yet.
    #[serde(default)]
    pub id: i64,
    /// The person's answer, as they gave it. Never changed.
    pub said: String,
    /// What it was about.
    #[serde(default)]
    pub about: About,
    /// One sentence: what to do, when, and the exception. What the agent is
    /// given.
    pub rule: String,
    /// Why: given with the rule. Empty when they gave no reason.
    #[serde(default)]
    pub why: String,
    /// What the agent did and what they wanted instead: given at the
    /// moment it applies.
    #[serde(default)]
    pub example: String,
    #[serde(default)]
    pub scope: Scope,
    /// For finding it as the agent works.
    #[serde(default)]
    pub triggers: Triggers,
    /// A pattern that shows it's about to be broken, kept only when it was
    /// proven on the work it came from (`Check::prove`): tested before a
    /// tool call, never said to the agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<Check>,
    /// Plain sentences of when it would come up: for finding it in what the
    /// person asks.
    #[serde(default)]
    pub situations: Vec<String>,
    #[serde(default)]
    pub state: State,
    #[serde(default)]
    pub used: Used,
    /// Where it came from.
    #[serde(default)]
    pub origin: Origin,
    /// The group kelve put it under, named as a way of thinking ("Adding
    /// things", "When to ask"): empty until kelve has grouped it. The
    /// person never files it.
    #[serde(default)]
    pub group: String,
    /// When the agent is given it, as a plain sentence: "When your agent
    /// adds or updates a Rust dependency". Written for the person, never
    /// said to the agent.
    #[serde(default)]
    pub when: String,
    /// Whose words the rule is: the person's, as they wrote or changed it,
    /// or kelve's wording of their answer.
    #[serde(default)]
    pub whose: Whose,
    /// Whether kelve's model has written how it's found yet.
    #[serde(default)]
    pub expansion: Expansion,
}

/// Whose words a rule is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "PersonaWhose")]
pub enum Whose {
    /// The person's own: written or changed by them.
    Person,
    /// kelve's wording of the person's answer.
    #[default]
    Kelve,
}

impl Whose {
    pub fn name(self) -> &'static str {
        match self {
            Whose::Person => "person",
            Whose::Kelve => "kelve",
        }
    }

    pub fn parse(name: &str) -> Whose {
        if name == "person" {
            Whose::Person
        } else {
            Whose::Kelve
        }
    }
}

/// How far kelve's model has got with a rule: written (`done`), waiting
/// for it (`waiting`: an answer, or the person's words, given meanwhile as
/// they stand), or kept in the person's own words because what it wrote
/// didn't pass the guard twice (`plain`, `core::expand`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "PersonaExpansion")]
pub enum Expansion {
    #[default]
    Done,
    Waiting,
    Plain,
}

impl Expansion {
    pub fn name(self) -> &'static str {
        match self {
            Expansion::Done => "done",
            Expansion::Waiting => "waiting",
            Expansion::Plain => "plain",
        }
    }

    pub fn parse(name: &str) -> Expansion {
        match name {
            "waiting" => Expansion::Waiting,
            "plain" => Expansion::Plain,
            _ => Expansion::Done,
        }
    }
}

/// What an answer was about: the question, what the agent did and the
/// paths it didn't take, a few lines of the change, and where: the
/// repository and the files.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "PersonaAbout")]
pub struct About {
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub did: String,
    #[serde(default)]
    pub change: String,
    #[serde(default)]
    pub not_taken: Vec<String>,
    /// The repository's root, absolute; empty for none.
    #[serde(default)]
    pub root: String,
    /// The files involved, from the root.
    #[serde(default)]
    pub files: Vec<String>,
}

/// Where a record applies. It starts narrow, where the answer was given,
/// and is widened only by the person.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, rename = "PersonaScope")]
pub enum Scope {
    #[default]
    Everywhere,
    /// One repository, by its root.
    Repository { root: String },
    /// Files of a kind, anywhere: a pattern such as `*.rs` or `Cargo.toml`.
    Files { pattern: String },
}

impl Scope {
    /// Whether a record could apply to work at `root`: files of a kind
    /// could, anywhere.
    pub fn in_scope(&self, root: &str) -> bool {
        self.holds(root, None, true)
    }

    /// Whether the work at `root`, on `file` (from the root) when there is
    /// one, is in it. Files of a kind are in it only with a file of that
    /// kind; with none, `no_file` says.
    fn holds(&self, root: &str, file: Option<&str>, no_file: bool) -> bool {
        match self {
            Scope::Everywhere => true,
            Scope::Repository { root: r } => {
                let r = r.trim_end_matches('/');
                !r.is_empty() && (root == r || root.starts_with(&format!("{r}/")))
            }
            Scope::Files { pattern } => file.map_or(no_file, |f| glob(pattern, f)),
        }
    }
}

/// What finds a record as the agent works: patterns for the files it reads
/// or edits (from the repository's root, or a file's name alone when the
/// pattern has no `/`), and a pattern for a tool and one for the command,
/// each a regular expression.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Triggers {
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

impl Triggers {
    /// Whether the agent's tool call matches: a file pattern on its file,
    /// or the tool and command patterns, each that's set, on its tool and
    /// command. A pattern that doesn't parse matches nothing.
    fn fire(&self, file: Option<&str>, tool: Option<&str>, command: Option<&str>) -> bool {
        if let Some(f) = file
            && self.files.iter().any(|p| glob(p, f))
        {
            return true;
        }
        if self.tool.is_none() && self.command.is_none() {
            return false;
        }
        let on = |pattern: &Option<String>, text: Option<&str>| match pattern {
            None => true,
            Some(p) => text.is_some_and(|t| matches(p, t)),
        };
        // A command pattern needs a command: a tool alone is too loose.
        (self.command.is_none() || command.is_some())
            && on(&self.tool, tool)
            && on(&self.command, command)
    }
}

/// A pattern, as a regular expression, matched case-blind; never one too
/// big to build.
fn matches(pattern: &str, text: &str) -> bool {
    compiled(pattern, true).is_some_and(|r| r.is_match(text))
}

/// A pattern compiled, case-blind or as written, within the size limit:
/// none for one that doesn't compile. Each is compiled once in a process,
/// and kept while there are few, so the hook's moments stay in
/// milliseconds with a hundred rules.
fn compiled(pattern: &str, blind: bool) -> Option<regex::Regex> {
    type Kept = std::collections::HashMap<(String, bool), Option<regex::Regex>>;
    static KEPT: std::sync::LazyLock<std::sync::Mutex<Kept>> =
        std::sync::LazyLock::new(Default::default);
    let key = (pattern.to_string(), blind);
    if let Ok(kept) = KEPT.lock()
        && let Some(r) = kept.get(&key)
    {
        return r.clone();
    }
    let r = regex::RegexBuilder::new(pattern)
        .case_insensitive(blind)
        .size_limit(CHECK_SIZE)
        .dfa_size_limit(CHECK_SIZE)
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

// ---------------------------------------------------------------- checks

/// Where a check looks: in the text an edit writes, or in a command.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Looks {
    #[default]
    Edit,
    Command,
}

/// A pattern that shows a rule is about to be broken: a regular expression
/// over the text an edit is about to write to one of its files, or over a
/// command about to run. Matched as written, case and all, unless the
/// pattern says otherwise. kelve keeps one only when it compiles within a
/// small limit, fires on what the agent did in the work the rule came from
/// and not on what the person wanted instead (`prove`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub pattern: String,
    #[serde(default)]
    pub looks: Looks,
    /// For an edit: the files it looks in, as patterns; none for any file
    /// in the rule's scope.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

/// The longest a check's pattern may be, in characters.
pub const MOST_PATTERN: usize = 200;
/// The most a check's pattern may take once compiled, in bytes: small, so
/// testing a hundred of them before a tool call stays in milliseconds.
const CHECK_SIZE: usize = 1 << 16;
/// The most of what an edit writes, or of a command, the hook tests, in
/// characters.
pub const MOST_WRITES: usize = 64 * 1024;

impl Check {
    /// The pattern, compiled: none for one that doesn't, or is too large.
    pub fn regex(&self) -> Option<regex::Regex> {
        let p = self.pattern.trim();
        if p.is_empty() || p.chars().count() > MOST_PATTERN {
            return None;
        }
        compiled(p, false)
    }

    /// Whether it looks at this tool call: an edit to one of its files, or
    /// a command.
    pub fn looks_at(&self, file: Option<&str>, w: &Writes) -> bool {
        match self.looks {
            Looks::Command => w.looks == Looks::Command,
            Looks::Edit => {
                w.looks == Looks::Edit
                    && (self.files.is_empty()
                        || file.is_some_and(|f| self.files.iter().any(|p| glob(p, f))))
            }
        }
    }

    /// Whether it fires on this tool call: it looks at it, and its pattern
    /// is in what it writes or runs.
    pub fn fires(&self, file: Option<&str>, w: &Writes) -> bool {
        self.looks_at(file, w) && self.regex().is_some_and(|r| r.is_match(&w.text))
    }

    /// The check, kept only when it's safe and proven: its files are
    /// patterns that parse; it compiles within the limit; it fires on at
    /// least one of what the agent did (`did`: the lines an edit wrote, or
    /// the commands it ran, as `looks` says); and on none of what the
    /// person wanted instead (`instead`), where that's known. None
    /// otherwise, and the rule is kept with no check.
    pub fn prove(&self, did: &[String], instead: &[String]) -> Option<Check> {
        let files: Vec<String> = self
            .files
            .iter()
            .map(|f| f.trim().to_string())
            .filter(|f| !f.is_empty())
            .collect();
        if files
            .iter()
            .any(|f| f.chars().count() > 200 || f.contains(char::is_whitespace))
        {
            return None;
        }
        let check = Check {
            pattern: self.pattern.trim().to_string(),
            looks: self.looks,
            files,
        };
        let r = check.regex()?;
        let fired = did.iter().any(|d| r.is_match(d));
        let wanted = instead.iter().any(|i| r.is_match(i));
        (fired && !wanted).then_some(check)
    }
}

/// What a tool call writes or runs, as kelve's hook reads it from the
/// agent's event, before the call or just after it: the new text of an
/// edit, with what it replaces where the event says, or the whole command,
/// secrets stripped. It's tested against the checks of the rules in scope
/// and never kept: nothing stores it, nothing logs it, and it never leaves
/// the person's computer. Its `Debug` says only how long it is.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Writes {
    pub looks: Looks,
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub replaces: String,
}

impl std::fmt::Debug for Writes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Writes {{ looks: {:?}, {} characters }}",
            self.looks,
            self.text.chars().count()
        )
    }
}

/// Whether a rule is said as a "don't": what not to do.
pub fn is_dont(rule: &str) -> bool {
    static DONT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        crate::text::re(
            r"(?i)\b(don['’]?t|do not|never|avoid|no longer|not|nor|instead of|rather than|without)\b",
        )
    });
    DONT.is_match(rule)
}

/// The records whose check fires on a tool call: each check that looks at
/// it, tested in one pass over what it writes or runs, so a hundred cost
/// about what one does. The set is compiled once in a process.
fn fired(rel: Option<&str>, w: &Writes, records: &[Record]) -> Vec<i64> {
    let looking: Vec<(i64, &str)> = records
        .iter()
        .filter_map(|r| {
            let c = r.check.as_ref()?;
            (c.looks_at(rel, w) && c.regex().is_some()).then(|| (r.id, c.pattern.trim()))
        })
        .collect();
    if looking.is_empty() {
        return Vec::new();
    }
    type Sets = std::collections::HashMap<String, Option<regex::RegexSet>>;
    static SETS: std::sync::LazyLock<std::sync::Mutex<Sets>> =
        std::sync::LazyLock::new(Default::default);
    let key = looking
        .iter()
        .map(|(_, p)| *p)
        .collect::<Vec<_>>()
        .join("\u{0}");
    let kept = SETS.lock().ok().and_then(|s| s.get(&key).cloned());
    let set = kept.unwrap_or_else(|| {
        let set = regex::RegexSetBuilder::new(looking.iter().map(|(_, p)| *p))
            .size_limit(CHECK_SIZE.saturating_mul(looking.len()))
            .dfa_size_limit(CHECK_SIZE.saturating_mul(looking.len()))
            .build()
            .ok();
        if let Ok(mut sets) = SETS.lock() {
            if sets.len() >= 64 {
                sets.clear();
            }
            sets.insert(key, set.clone());
        }
        set
    });
    match set {
        Some(set) => set
            .matches(&w.text)
            .into_iter()
            .map(|i| looking[i].0)
            .collect(),
        None => looking
            .iter()
            .filter(|(_, p)| compiled(p, false).is_some_and(|r| r.is_match(&w.text)))
            .map(|(id, _)| *id)
            .collect(),
    }
}

/// Whether a record is followed now. Never overwritten: a record reworded
/// is superseded by the new one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, rename = "PersonaState")]
pub enum State {
    #[default]
    Active,
    /// By another record, when.
    Superseded {
        #[ts(type = "number")]
        by: i64,
        #[ts(type = "number")]
        at: i64,
    },
    Retired {
        #[ts(type = "number")]
        at: i64,
    },
}

impl State {
    pub fn name(&self) -> &'static str {
        match self {
            State::Active => "active",
            State::Superseded { .. } => "superseded",
            State::Retired { .. } => "retired",
        }
    }
}

/// How a record has been used: times it was sent, times the person had to
/// say it again after it was, and when it was last sent; and, where it has
/// a check, times it held and times it was broken after a tool call it was
/// about (`outcomes`), and of those, times it was broken after the session
/// had been given it twice. `troubled` is when it was last broken or said
/// again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Used {
    #[serde(default)]
    pub sent: i64,
    #[serde(default)]
    pub said_again: i64,
    #[serde(default)]
    pub last: Option<i64>,
    #[serde(default)]
    pub held: i64,
    #[serde(default)]
    pub broken: i64,
    #[serde(default)]
    pub ignored: i64,
    #[serde(default)]
    pub troubled: Option<i64>,
}

impl Used {
    /// Whether the record isn't working: the person had to say it again,
    /// or the agent went against it after being given it twice in a
    /// session.
    pub fn working(&self) -> bool {
        self.said_again == 0 && self.ignored == 0
    }

    /// The sentence for the person when it isn't working: none when it
    /// is. "Given 6 times. Your agent still went against it twice."
    pub fn not_working(&self) -> Option<String> {
        if self.working() {
            return None;
        }
        let given = format!("Given {}.", times(self.sent));
        Some(if self.said_again > 0 {
            format!(
                "{given} You still had to say it again {}.",
                times(self.said_again)
            )
        } else {
            format!(
                "{given} Your agent still went against it {}.",
                times(self.broken.max(self.ignored))
            )
        })
    }
}

/// A count as words: "once", "twice", "6 times".
fn times(n: i64) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{n} times"),
    }
}

/// Where a record came from: the work handed over it was an answer about,
/// when it was, and when it was kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Origin {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handover: Option<i64>,
    /// The decision in the log it was an answer about, when it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<i64>,
    #[serde(default)]
    pub at: i64,
}

/// A persona's kind: the person's work, for fun, or a placebo, someone
/// else's of the same length, for comparing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "PersonaKind")]
pub enum Kind {
    Work,
    Fun,
    Placebo,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Work => "work",
            Kind::Fun => "fun",
            Kind::Placebo => "placebo",
        }
    }

    pub fn parse(name: &str) -> Option<Kind> {
        [Kind::Work, Kind::Fun, Kind::Placebo]
            .into_iter()
            .find(|k| k.name() == name)
    }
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
    /// At a tool: what it writes or runs, for the checks (`Writes`).
    pub writes: Option<&'a Writes>,
    /// At a tool: whether the call has happened, for an agent that takes no
    /// text before its tools, or a moment just after one.
    pub done: bool,
    /// The tool call's id, as the agent names it, when its event says.
    pub call: Option<&'a str>,
    /// At the person's message: the records SQLite's text search found,
    /// the only ones chosen whole then; none for every record, as in a run.
    pub found: Option<&'a [i64]>,
    /// Now, in milliseconds, for what was lately: 0 when it isn't known.
    pub now: i64,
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
            writes: None,
            done: false,
            call: None,
            found: None,
            now: 0,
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

/// What a session was given of a record since its last compaction: one
/// line, or the whole of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Given {
    pub record: i64,
    pub whole: bool,
}

/// How a session was given a record: one line as it started, after a
/// compaction, or as a rule made since it started (`New`); whole at the
/// person's message or at a tool; whole as its check fired (`Check`); or
/// whole again, a "don't" whose trigger fired a long way on (`Again`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Way {
    Start,
    Compacted,
    Prompt,
    Tool,
    Check,
    Again,
    New,
}

impl Way {
    const ALL: [Way; 7] = [
        Way::Start,
        Way::Compacted,
        Way::Prompt,
        Way::Tool,
        Way::Check,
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
            Way::Check => "check",
            Way::Again => "again",
            Way::New => "new",
        }
    }

    pub fn parse(name: &str) -> Option<Way> {
        Way::ALL.into_iter().find(|w| w.name() == name)
    }

    /// Whether the record was given whole, not as one line.
    pub fn whole(self) -> bool {
        matches!(self, Way::Prompt | Way::Tool | Way::Check | Way::Again)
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
    pub record: i64,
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
/// record given, in order; how many tool calls it has made, from its log;
/// and when it started, so a rule made since is new to it. The person's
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
                record: h.record,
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
        self.had.extend(gave.iter().map(|&(record, way)| Had {
            record,
            way,
            calls,
            call: call.map(str::to_string),
            fresh: true,
        }));
    }

    fn ways(&self, record: i64, way: Way) -> usize {
        self.had
            .iter()
            .filter(|h| h.record == record && h.way == way)
            .count()
    }

    /// The tool calls it had made when it was last given the record.
    fn last(&self, record: i64) -> Option<i64> {
        self.had
            .iter()
            .filter(|h| h.record == record)
            .map(|h| h.calls)
            .max()
    }
}

/// The most records given whole at one moment: at the person's message,
/// and at a tool, where a check firing or a "don't" coming up again can
/// make it three.
pub const MOST_AT_PROMPT: usize = 3;
pub const MOST_AT_TOOL: usize = 2;
pub const MOST_AT_ONCE: usize = 3;
/// About how much the lines a session starts with may take, in characters.
pub const START_ROOM: usize = 1_500;
/// The most times a session is given a record because its check fired.
pub const MOST_WARNINGS: usize = 2;
/// A "don't" is given again when its trigger fires this many tool calls on
/// from when it was last given, twice a session at most.
pub const AGAIN_AFTER: i64 = 30;
pub const MOST_AGAIN: usize = 2;
/// How long ago a record broken or said again still comes first as a
/// session starts, in milliseconds: thirty days.
const LATELY: i64 = 30 * 24 * 60 * 60 * 1000;

/// The records to give at a moment, in the order they're said: those in
/// scope, active, and not given this way since the session's last
/// compaction (`given`), chosen as the moment allows.
///
/// - As the session starts, or after a compaction: every one in scope as
///   one line, while the lines fit in about `START_ROOM`; files of a kind
///   wait for one of their files. Those lately broken or said again come
///   first, then those that have held, then the newest.
/// - At the person's message: up to three whose situations, rule or reason
///   match what they asked, above the floor (`fits`), of those text search
///   found where it was asked.
/// - At a tool: up to two whose triggers fire on its file, tool or command.
///
/// At a message, ordered by how well what was asked matches; then the
/// ones the person had to say again most; then the newest. Nothing when
/// nothing matches.
pub fn choose<'r>(m: &Moment, records: &'r [Record], given: &[Given]) -> Vec<&'r Record> {
    let rel = m.rel();
    let had = |r: &Record| {
        given
            .iter()
            .any(|g| g.record == r.id && (g.whole || !m.when.whole()))
    };
    let mut found: Vec<(f64, &Record)> = records
        .iter()
        .filter(|r| r.state == State::Active && !r.rule.trim().is_empty())
        .filter(|r| r.scope.holds(m.root, rel, m.when == When::Prompt))
        .filter(|r| !had(r))
        .filter_map(|r| match m.when {
            When::Start | When::Compacted => Some((0.0, r)),
            When::Prompt => m
                .found
                .is_none_or(|f| f.contains(&r.id))
                .then(|| fits(r, m.asked.unwrap_or_default()))
                .flatten()
                .map(|s| (s, r)),
            When::Tool => r.triggers.fire(rel, m.tool, m.command).then_some((0.0, r)),
        })
        .collect();
    let lately = |r: &Record| {
        r.used
            .troubled
            .filter(|t| m.now == 0 || m.now - t <= LATELY)
    };
    found.sort_by(|(a, x), (b, y)| match m.when {
        When::Start | When::Compacted => lately(y)
            .cmp(&lately(x))
            .then(y.used.held.cmp(&x.used.held))
            .then(y.id.cmp(&x.id)),
        When::Prompt | When::Tool => b
            .total_cmp(a)
            .then(y.used.said_again.cmp(&x.used.said_again))
            .then(y.id.cmp(&x.id)),
    });
    let chosen = found.into_iter().map(|(_, r)| r);
    match m.when {
        When::Prompt => chosen.take(MOST_AT_PROMPT).collect(),
        When::Tool => chosen.take(MOST_AT_TOOL).collect(),
        When::Start | When::Compacted => fitting(chosen, START_LEAD),
    }
}

/// Records as one line each, while they fit in the start's room under
/// their lead.
fn fitting<'r>(records: impl Iterator<Item = &'r Record>, lead: &str) -> Vec<&'r Record> {
    let mut room = START_ROOM.saturating_sub(chars(lead));
    records
        .take_while(|r| {
            let n = chars(&line(r)) + 1;
            let fits = n <= room;
            room = room.saturating_sub(n);
            fits
        })
        .collect()
}

/// The records in scope whose check fires on what the tool call writes or
/// runs, that the session hasn't been warned of twice: two at most, those
/// the person had to say again first, then the newest.
fn warned<'r>(m: &Moment, records: &'r [Record], past: &Past) -> Vec<&'r Record> {
    let Some(w) = m.writes else {
        return Vec::new();
    };
    let rel = m.rel();
    let fired = fired(rel, w, records);
    let mut out: Vec<&Record> = records
        .iter()
        .filter(|r| fired.contains(&r.id))
        .filter(|r| r.state == State::Active && !r.rule.trim().is_empty())
        .filter(|r| r.scope.holds(m.root, rel, false))
        .filter(|r| past.ways(r.id, Way::Check) < MOST_WARNINGS)
        .collect();
    out.sort_by(|x, y| {
        y.used
            .said_again
            .cmp(&x.used.said_again)
            .then(y.id.cmp(&x.id))
    });
    out.truncate(MOST_AT_TOOL);
    out
}

/// The "don'ts" whose trigger fires again a long way on from when the
/// session was last given them (`AGAIN_AFTER` tool calls, from its log),
/// twice a session at most, not among `now`, given at this moment already.
fn again<'r>(m: &Moment, records: &'r [Record], past: &Past, now: &[i64]) -> Vec<&'r Record> {
    let rel = m.rel();
    let mut out: Vec<&Record> = records
        .iter()
        .filter(|r| r.state == State::Active && is_dont(&r.rule) && !now.contains(&r.id))
        .filter(|r| r.scope.holds(m.root, rel, false))
        .filter(|r| r.triggers.fire(rel, m.tool, m.command))
        .filter(|r| {
            past.last(r.id)
                .is_some_and(|last| past.calls - last >= AGAIN_AFTER)
        })
        .filter(|r| past.ways(r.id, Way::Again) < MOST_AGAIN)
        .collect();
    out.sort_by_key(|x| std::cmp::Reverse(x.id));
    out
}

/// The rules in scope made since the session started that it hasn't been
/// given at all, nor at this moment (`now`): one line each, while they fit.
fn new_since<'r>(m: &Moment, records: &'r [Record], past: &Past, now: &[i64]) -> Vec<&'r Record> {
    let Some(since) = past.since else {
        return Vec::new();
    };
    let mut out: Vec<&Record> = records
        .iter()
        .filter(|r| r.state == State::Active && !r.rule.trim().is_empty())
        .filter(|r| r.origin.at > since && !now.contains(&r.id))
        .filter(|r| r.scope.holds(m.root, None, false))
        .filter(|r| past.last(r.id).is_none())
        .collect();
    out.sort_by_key(|x| x.id);
    fitting(out.into_iter(), NEW_LEAD)
}

/// What the stage gives at a moment: what to say, and each record given,
/// with how, to keep. In the order it's said:
///
/// - At the person's message, the rules made since the session started,
///   one line each, before the usual choosing (`new_since`).
/// - Where the agent's hook has no session start (`starts`), the lines a
///   session starts with, at its first message or tool instead.
/// - At a tool, the rules whose check fires on what it writes or runs,
///   each as what the person decided and what's about to go against it,
///   or just went, for an agent with no moment before a tool: even if the
///   session had it already, twice a session at most (`warned`).
/// - The records chosen for the moment (`choose`).
/// - At a tool, a "don't" whose trigger fires a long way on from when it
///   was given, again (`again`).
///
/// Three whole at a tool at most. It advises; nothing here stops a tool.
pub fn stage(
    m: &Moment,
    records: &[Record],
    past: &Past,
    starts: bool,
) -> (String, Vec<(i64, Way)>) {
    let given = past.given();
    let at_tool = m.when == When::Tool;
    let warned = if at_tool {
        warned(m, records, past)
    } else {
        Vec::new()
    };
    let mut taken = given.clone();
    let whole_of = |rs: &[&Record]| {
        rs.iter()
            .map(|r| Given {
                record: r.id,
                whole: true,
            })
            .collect::<Vec<_>>()
    };
    taken.extend(whole_of(&warned));
    let mut whole = choose(m, records, &taken);
    if at_tool {
        whole.truncate(MOST_AT_ONCE.saturating_sub(warned.len()));
    }
    taken.extend(whole_of(&whole));
    let now: Vec<i64> = warned.iter().chain(&whole).map(|r| r.id).collect();
    let mut again = if at_tool {
        again(m, records, past, &now)
    } else {
        Vec::new()
    };
    again.truncate(MOST_AT_ONCE.saturating_sub(warned.len() + whole.len()));
    taken.extend(whole_of(&again));
    let new = if m.when == When::Prompt && starts {
        new_since(m, records, past, &now)
    } else {
        Vec::new()
    };
    let lines = if m.when.whole() && !starts {
        let start = Moment {
            when: When::Start,
            file: None,
            ..*m
        };
        choose(&start, records, &taken)
    } else {
        Vec::new()
    };
    let mut kept: Vec<(i64, Way)> = Vec::new();
    for (rs, way) in [
        (&new, Way::New),
        (&lines, Way::Start),
        (&warned, Way::Check),
        (&whole, Way::from(m.when)),
        (&again, Way::Again),
    ] {
        kept.extend(rs.iter().map(|r| (r.id, way)));
    }
    let said = [
        said(NEW_LEAD, new.iter().map(|r| line(r))),
        say(When::Start, &lines),
        said(
            if m.done { WARNED_LEAD } else { WARN_LEAD },
            warned
                .iter()
                .map(|r| format!("{} {}", whole_line(r, true), against(m))),
        ),
        say(m.when, &whole),
        said(AGAIN_LEAD, again.iter().map(|r| whole_line(r, true))),
    ];
    let text = said
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    (text, kept)
}

/// What came of a tool call for a record it was about: whether the record
/// held or was broken, and, when broken, whether the session had been
/// given it twice before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub record: i64,
    pub held: bool,
    pub ignored: bool,
}

/// What came of a tool call that has happened, for each record in scope
/// that has a check looking at it and that the session was given: broken
/// when the check fires on what it wrote or ran; held when it doesn't and
/// the record's triggers matched the call. A warning given for this very
/// call doesn't count as given before it: told by the call's id, or, with
/// none, by the session's count of tool calls.
pub fn outcomes(m: &Moment, records: &[Record], past: &Past) -> Vec<Outcome> {
    let Some(w) = m.writes.filter(|_| m.done) else {
        return Vec::new();
    };
    let rel = m.rel();
    let fired = fired(rel, w, records);
    records
        .iter()
        .filter(|r| r.state == State::Active)
        .filter(|r| r.scope.holds(m.root, rel, false))
        .filter_map(|r| {
            let c = r.check.as_ref()?;
            if !c.looks_at(rel, w) || c.regex().is_none() {
                return None;
            }
            let broken = fired.contains(&r.id);
            if !broken && !r.triggers.fire(rel, m.tool, m.command) {
                return None;
            }
            let before = past
                .had
                .iter()
                .filter(|h| h.record == r.id)
                .filter(|h| match m.call {
                    Some(call) => h.call.as_deref() != Some(call),
                    // With no id to tell the call by: a warning given at
                    // its own tool calls' count is taken to be for it.
                    None => !(h.way == Way::Check && h.calls >= past.calls - 1),
                })
                .count();
            (before > 0).then_some(Outcome {
                record: r.id,
                held: !broken,
                ignored: broken && before >= 2,
            })
        })
        .collect()
}

/// A session of a run given a set of records, as kelve's hook keeps it in
/// the run's temporary folder: what it had, and the tool calls after which
/// a rule held, with the rule, for its decision log. The person's own
/// sessions keep the same in the store.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSession {
    #[serde(default)]
    pub past: Past,
    #[serde(default)]
    pub held: Vec<(String, i64)>,
}

/// What's about to go against a rule, or just went, in a sentence.
fn against(m: &Moment) -> String {
    let file = m.rel().map(|f| f.replace('`', ""));
    match (m.writes.map(|w| w.looks), file, m.done) {
        (Some(Looks::Command), _, false) => "The command about to run goes against it.".into(),
        (Some(Looks::Command), _, true) => "The command just run went against it.".into(),
        (_, Some(f), false) => format!("The edit about to be made to `{f}` goes against it."),
        (_, Some(f), true) => format!("The edit just made to `{f}` went against it."),
        (_, None, false) => "The edit about to be made goes against it.".into(),
        (_, None, true) => "The edit just made went against it.".into(),
    }
}

fn chars(s: &str) -> usize {
    s.chars().count()
}

/// How the lines a session starts with are introduced.
const START_LEAD: &str = "kelve: decisions the person you're working for has made, one line each. They're theirs, from their own answers: where one differs from what you'd do, do it their way, unless what they've just asked says otherwise.";

/// How records given whole are introduced.
const LEAD: &str = "kelve: what the person you're working for has decided about this. It's theirs, from their own answer: where it differs from what you'd do, do it their way, unless what they've just asked says otherwise.";

/// How a record whose check fired is introduced, before the tool call.
const WARN_LEAD: &str = "kelve: what the person you're working for decided, and what's about to go against it. It's theirs, from their own answer: do it their way, unless what they've just asked says otherwise.";

/// And just after it, for an agent with no moment before a tool.
const WARNED_LEAD: &str = "kelve: what the person you're working for decided, and what just went against it. It's theirs, from their own answer: put it right their way, unless what they've just asked says otherwise.";

/// How a "don't" given again a long way on is introduced.
const AGAIN_LEAD: &str = "kelve: what the person you're working for decided about this, again, as it's come up again. It's theirs, from their own answer: where it differs from what you'd do, do it their way, unless what they've just asked says otherwise.";

/// How the rules made since the session started are introduced.
const NEW_LEAD: &str = "kelve: decisions the person you're working for has made since this session started, one line each. They're theirs, from their own answers: from now on, where one differs from what you'd do, do it their way, unless what they've just asked says otherwise.";

/// The most of the person's words said with a record.
const MOST_SAID: usize = 240;

/// What the stage says at a moment of the records chosen for it: nothing
/// for none. As the session starts, each record's rule, one line each; at
/// the person's message, the rule, the reason and their words; at a tool,
/// the example too. Said as fact about the person, never as a command:
/// a word in capitals for emphasis is said plainly. Secrets are stripped.
pub fn say(when: When, records: &[&Record]) -> String {
    match when {
        When::Start | When::Compacted => said(START_LEAD, records.iter().map(|r| line(r))),
        When::Prompt | When::Tool => said(
            LEAD,
            records.iter().map(|r| whole_line(r, when == When::Tool)),
        ),
    }
}

/// Lines under their lead, secrets stripped: nothing for no lines.
fn said(lead: &str, lines: impl Iterator<Item = String>) -> String {
    let lines: Vec<String> = lines.collect();
    if lines.is_empty() {
        return String::new();
    }
    crate::redact::redact(&format!("{lead}\n\n{}", lines.join("\n")))
}

/// A record as one line: its rule.
fn line(r: &Record) -> String {
    format!("- {}", sentence(&r.rule))
}

/// A record whole: its rule, its reason, the person's words, and, with
/// `example`, what happened last time.
fn whole_line(r: &Record, example: bool) -> String {
    let mut out = format!("- {}", sentence(&r.rule));
    if !r.why.trim().is_empty() {
        out.push_str(&format!(
            " Their reason: {}",
            sentence(&lower_first(&r.why))
        ));
    }
    let said = r.said.split_whitespace().collect::<Vec<_>>().join(" ");
    if !said.is_empty() && said != r.rule.trim() {
        out.push_str(&format!(
            " Their words: \"{}\".",
            crate::text::clip(said.trim_end_matches('.'), MOST_SAID)
        ));
    }
    if example && !r.example.trim().is_empty() {
        out.push_str(&format!(
            " Last time: {}",
            sentence(&lower_first(&r.example))
        ));
    }
    out
}

/// Words written in capitals to shout, said plainly.
const SHOUTED: [&str; 10] = [
    "MUST",
    "NEVER",
    "ALWAYS",
    "DO",
    "NOT",
    "DON'T",
    "IMPORTANT",
    "CRITICAL",
    "ONLY",
    "NO",
];

/// Text as one calm sentence: on one line, words shouted in capitals said
/// plainly, ending in a full stop.
fn sentence(text: &str) -> String {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            let bare = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'');
            if SHOUTED.contains(&bare) {
                w.replace(bare, &bare.to_lowercase())
            } else {
                w.to_string()
            }
        })
        .collect();
    let mut s = words.join(" ");
    // A sentence a capital was taken from starts with one again.
    if let Some(first) = s.chars().next()
        && first.is_lowercase()
        && text.trim_start().starts_with(|c: char| c.is_uppercase())
    {
        s = format!("{}{}", first.to_uppercase(), &s[first.len_utf8()..]);
    }
    let s = s.trim_end();
    if s.is_empty() || s.ends_with(['.', '!', '?', '"', ')', '`']) {
        s.to_string()
    } else {
        format!("{s}.")
    }
}

/// Text with its first letter small, unless the first word is a name in
/// capitals or code.
fn lower_first(text: &str) -> String {
    let t = text.trim();
    let first_word = t.split_whitespace().next().unwrap_or_default();
    let mut c = t.chars();
    match c.next() {
        Some(f) if f.is_uppercase() && first_word.chars().skip(1).all(char::is_lowercase) => {
            format!("{}{}", f.to_lowercase(), c.as_str())
        }
        _ => t.to_string(),
    }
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

/// How well a record matches what was asked, when it clears the floor: at
/// least two of the words of one of its situations, its rule or its reason
/// are in what was asked, and they're at least a third of that sentence's.
/// None below it.
pub fn fits(r: &Record, asked: &str) -> Option<f64> {
    let asked = words(asked);
    if asked.is_empty() {
        return None;
    }
    r.situations
        .iter()
        .map(String::as_str)
        .chain([r.rule.as_str(), r.why.as_str()])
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

/// Whether what the person said, correcting their agent, says again what a
/// record says: their words, its rule, situations or reason clear the floor
/// against it (`fits`), or their own words do.
pub fn said_again(r: &Record, said: &str) -> bool {
    if fits(r, said).is_some() {
        return true;
    }
    let theirs = Record {
        situations: vec![r.said.clone(), r.example.clone()],
        rule: String::new(),
        why: String::new(),
        ..Record::default()
    };
    fits(&theirs, said).is_some()
}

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

    fn record(id: i64, rule: &str) -> Record {
        Record {
            id,
            said: format!("said {id}"),
            rule: rule.into(),
            ..Record::default()
        }
    }

    fn cargo_add() -> Record {
        Record {
            id: 1,
            said: "always cargo add".into(),
            rule: "When adding a dependency to a Rust crate, they run `cargo add` and don't edit Cargo.toml by hand.".into(),
            why: "The lockfile drifted when it was edited by hand".into(),
            example: "You added `walkdir = \"2\"` to Cargo.toml; they had you run `cargo add walkdir`.".into(),
            scope: Scope::Repository { root: "/w/ledger".into() },
            triggers: Triggers {
                files: vec!["Cargo.toml".into()],
                tool: Some("^Bash$".into()),
                command: Some(r"^cargo\s+add\b".into()),
            },
            situations: vec![
                "Adding a dependency to a Rust crate".into(),
                "Using a new crate in the project".into(),
            ],
            ..Record::default()
        }
    }

    fn at<'a>(when: When, root: &'a str) -> Moment<'a> {
        Moment::new(when, root)
    }

    #[test]
    fn scope_comes_first() {
        let r = cargo_add();
        let records = [r];
        let here = Moment {
            asked: Some("Add walkdir as a dependency to the crate"),
            ..at(When::Prompt, "/w/ledger")
        };
        assert_eq!(choose(&here, &records, &[]).len(), 1);
        let inside = Moment {
            root: "/w/ledger/crates/core",
            ..here
        };
        assert_eq!(
            choose(&inside, &records, &[]).len(),
            1,
            "a folder inside it"
        );
        for elsewhere in ["/w/other", "/w/ledger-2", ""] {
            let there = Moment {
                root: elsewhere,
                ..here
            };
            assert!(choose(&there, &records, &[]).is_empty(), "{elsewhere}");
        }
        // Files of a kind: only with one of their files, at a tool; at the
        // message, by what's asked; never at the start.
        let mut rs = record(
            2,
            "Errors in a Rust library are one enum per crate, never a string.",
        );
        rs.scope = Scope::Files {
            pattern: "*.rs".into(),
        };
        rs.triggers.files = vec!["src/**".into()];
        rs.situations = vec!["Writing errors for a Rust library".into()];
        let records = [rs];
        assert!(choose(&at(When::Start, "/w"), &records, &[]).is_empty());
        let tool = |file| Moment {
            file: Some(file),
            ..at(When::Tool, "/w")
        };
        assert_eq!(choose(&tool("/w/src/lib.rs"), &records, &[]).len(), 1);
        assert!(choose(&tool("/w/src/main.py"), &records, &[]).is_empty());
        let asked = Moment {
            asked: Some("Write the errors for this Rust library"),
            ..at(When::Prompt, "/w")
        };
        assert_eq!(choose(&asked, &records, &[]).len(), 1);
    }

    #[test]
    fn triggers_find_a_record_at_a_tool() {
        let records = [cargo_add()];
        let tool = |file: Option<&'static str>, tool, command| Moment {
            file,
            tool,
            command,
            ..at(When::Tool, "/w/ledger")
        };
        // Its file, by name, wherever it is.
        let edit = tool(Some("/w/ledger/crates/core/Cargo.toml"), Some("Edit"), None);
        assert_eq!(choose(&edit, &records, &[]).len(), 1);
        // Its command, with its tool.
        let ran = tool(None, Some("Bash"), Some("cargo add walkdir"));
        assert_eq!(choose(&ran, &records, &[]).len(), 1);
        // Another command, or the right one through another tool, no.
        assert!(choose(&tool(None, Some("Bash"), Some("cargo test")), &records, &[]).is_empty());
        assert!(
            choose(
                &tool(None, Some("Task"), Some("cargo add x")),
                &records,
                &[]
            )
            .is_empty()
        );
        assert!(
            choose(
                &tool(Some("/w/ledger/src/lib.rs"), Some("Edit"), None),
                &records,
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
        let bare = record(3, "Small commits.");
        assert!(choose(&ran, &[bad, bare], &[]).is_empty());
    }

    #[test]
    fn what_was_asked_has_a_floor_below_which_nothing_is_sent() {
        let records = [cargo_add()];
        let asked = |text| Moment {
            asked: Some(text),
            ..at(When::Prompt, "/w/ledger")
        };
        for yes in [
            "Add a dependency on walkdir to the crate",
            "We need a new crate for walking folders in this project",
            "can you add rust dependencies",
        ] {
            assert_eq!(choose(&asked(yes), &records, &[]).len(), 1, "{yes}");
        }
        for no in [
            "Fix the failing test in the parser",
            "Rename the crate",
            "",
            "the and for you",
        ] {
            assert!(choose(&asked(no), &records, &[]).is_empty(), "{no}");
        }
    }

    #[test]
    fn at_most_three_at_a_message_and_two_at_a_tool_ordered() {
        let mut records: Vec<Record> = (1..=5)
            .map(|id| {
                let mut r = record(id, &format!("Rule {id} about database migrations."));
                r.situations = vec!["Writing a database migration".into()];
                r.triggers.files = vec!["migrations/*.sql".into()];
                r
            })
            .collect();
        // One the person had to say again comes first; then the newest.
        records[0].used.said_again = 2;
        let asked = Moment {
            asked: Some("Write a migration for the database"),
            ..at(When::Prompt, "/w")
        };
        let ids: Vec<i64> = choose(&asked, &records, &[]).iter().map(|r| r.id).collect();
        assert_eq!(ids, [1, 5, 4]);
        // A better match comes before them all.
        records[2].situations = vec!["Write a migration for the database".into()];
        let ids: Vec<i64> = choose(&asked, &records, &[]).iter().map(|r| r.id).collect();
        assert_eq!(ids, [3, 1, 5]);
        let tool = Moment {
            file: Some("/w/migrations/0001.sql"),
            ..at(When::Tool, "/w")
        };
        assert_eq!(choose(&tool, &records, &[]).len(), 2);
    }

    #[test]
    fn once_a_session_and_again_after_compaction() {
        let records = [cargo_add()];
        let asked = Moment {
            asked: Some("Add a dependency on walkdir to the crate"),
            ..at(When::Prompt, "/w/ledger")
        };
        let tool = Moment {
            file: Some("/w/ledger/Cargo.toml"),
            ..at(When::Tool, "/w/ledger")
        };
        let start = at(When::Start, "/w/ledger");
        // One line at the start doesn't stop it being given whole.
        let line = [Given {
            record: 1,
            whole: false,
        }];
        assert!(choose(&start, &records, &line).is_empty());
        assert_eq!(choose(&asked, &records, &line).len(), 1);
        // Given whole: not again, whole or as a line.
        let whole = [Given {
            record: 1,
            whole: true,
        }];
        assert!(choose(&asked, &records, &whole).is_empty());
        assert!(choose(&tool, &records, &whole).is_empty());
        assert!(choose(&start, &records, &whole).is_empty());
        // After a compaction, what was given is forgotten: the caller
        // passes what was given since.
        let compacted = at(When::Compacted, "/w/ledger");
        assert_eq!(choose(&compacted, &records, &[]).len(), 1);
        assert_eq!(choose(&tool, &records, &[]).len(), 1);
    }

    #[test]
    fn nothing_when_nothing_matches_and_never_what_isnt_active() {
        assert!(choose(&at(When::Start, "/w"), &[], &[]).is_empty());
        let mut retired = record(1, "Old rule.");
        retired.state = State::Retired { at: 1 };
        let mut superseded = record(2, "Older rule.");
        superseded.state = State::Superseded { by: 3, at: 1 };
        let empty = record(4, "  ");
        assert!(choose(&at(When::Start, "/w"), &[retired, superseded, empty], &[]).is_empty());
        assert_eq!(say(When::Start, &[]), "");
    }

    #[test]
    fn the_start_gives_one_line_each_while_they_fit() {
        let records: Vec<Record> = (1..=40)
            .map(|id| record(id, &format!("Rule number {id}, which says something of a moderate length about the work.")))
            .collect();
        let chosen = choose(&at(When::Start, "/w"), &records, &[]);
        assert!(chosen.len() > 3 && chosen.len() < 40, "{}", chosen.len());
        let said = say(When::Start, &chosen);
        assert!(chars(&said) <= START_ROOM + 2, "{}", chars(&said));
        assert!(said.starts_with(START_LEAD), "{said}");
        assert_eq!(
            said.lines().filter(|l| l.starts_with("- ")).count(),
            chosen.len()
        );
        // The newest first.
        assert_eq!(chosen[0].id, 40);
    }

    #[test]
    fn what_is_said_at_each_moment() {
        let r = cargo_add();
        let start = say(When::Start, &[&r]);
        assert_eq!(
            start,
            format!(
                "{START_LEAD}\n\n- When adding a dependency to a Rust crate, they run `cargo add` and don't edit Cargo.toml by hand."
            )
        );
        let prompt = say(When::Prompt, &[&r]);
        assert_eq!(
            prompt,
            format!(
                "{LEAD}\n\n- When adding a dependency to a Rust crate, they run `cargo add` and don't edit Cargo.toml by hand. Their reason: the lockfile drifted when it was edited by hand. Their words: \"always cargo add\"."
            )
        );
        assert!(!prompt.contains("Last time"));
        let tool = say(When::Tool, &[&r]);
        assert!(
            tool.ends_with(" Last time: you added `walkdir = \"2\"` to Cargo.toml; they had you run `cargo add walkdir`."),
            "{tool}"
        );
        // Calm: shouting said plainly, secrets stripped.
        let mut loud = record(
            2,
            "NEVER use unwrap in a library. You MUST return the error.",
        );
        loud.said = "token ghp_abcdefghijklmnopqrstuvwxyz0123456789 never".into();
        let said = say(When::Prompt, &[&loud]);
        assert!(
            said.contains("- Never use unwrap in a library. You must return the error."),
            "{said}"
        );
        assert!(
            !said.contains("ghp_abcdefghijklmnopqrstuvwxyz0123456789"),
            "{said}"
        );
        assert!(!said.contains("MUST") && !said.contains("NEVER"));
    }

    #[test]
    fn where_a_session_has_no_start_its_lines_come_with_the_first_moment() {
        let mut other = record(2, "Small commits, one change each.");
        other.scope = Scope::Repository {
            root: "/w/ledger".into(),
        };
        let records = [cargo_add(), other];
        let asked = Moment {
            asked: Some("Add a dependency on walkdir to the crate"),
            ..at(When::Prompt, "/w/ledger")
        };
        // With a start of its own, only what matches.
        let (said, kept) = stage(&asked, &records, &Past::default(), true);
        assert_eq!(kept, [(1, Way::Prompt)]);
        assert!(said.starts_with(LEAD) && !said.contains("Small commits"));
        // Without: the other as a line too, never the matched one twice.
        let (said, kept) = stage(&asked, &records, &Past::default(), false);
        assert_eq!(kept, [(2, Way::Start), (1, Way::Prompt)]);
        assert!(said.starts_with(START_LEAD), "{said}");
        assert_eq!(said.matches("cargo add").count(), 2, "rule and words, once");
        assert!(said.contains("- Small commits, one change each."));
        let (said, kept) = stage(
            &at(When::Start, "/nowhere"),
            &records,
            &Past::default(),
            true,
        );
        assert_eq!((said.as_str(), kept.len()), ("", 0));
    }

    #[test]
    fn a_correction_says_a_record_again() {
        let r = cargo_add();
        assert!(said_again(
            &r,
            "No, use cargo add for the dependency, don't edit Cargo.toml"
        ));
        assert!(said_again(&r, "I said always cargo add"));
        assert!(!said_again(&r, "No, the test should check the empty case"));
    }

    // ------------------------------------------------------------ checks

    fn no_unwrap() -> Record {
        Record {
            id: 9,
            said: "No unwrap in the library: return the error.".into(),
            rule: "In library code, don't call `.unwrap()`; return the error with `?`.".into(),
            example: "You wrote `parse().unwrap()` in src/lib.rs; they wanted `parse()?`.".into(),
            scope: Scope::Repository {
                root: "/w/ledger".into(),
            },
            triggers: Triggers {
                files: vec!["src/**/*.rs".into()],
                ..Triggers::default()
            },
            check: Some(Check {
                pattern: r"\.unwrap\(\)".into(),
                looks: Looks::Edit,
                files: vec!["src/**/*.rs".into()],
            }),
            ..Record::default()
        }
    }

    fn edit(text: &str) -> Writes {
        Writes {
            looks: Looks::Edit,
            text: text.into(),
            replaces: String::new(),
        }
    }

    fn before<'a>(file: &'a str, w: &'a Writes) -> Moment<'a> {
        Moment {
            file: Some(file),
            tool: Some("Edit"),
            command: Some("Edit"),
            writes: Some(w),
            ..at(When::Tool, "/w/ledger")
        }
    }

    #[test]
    fn a_check_is_kept_only_when_it_fires_on_the_work_and_not_on_what_they_wanted() {
        let c = Check {
            pattern: r"\.unwrap\(\)".into(),
            looks: Looks::Edit,
            files: vec!["src/**/*.rs".into()],
        };
        let did = ["let n = s.parse().unwrap();".to_string()];
        let wanted = ["let n = s.parse()?;".to_string()];
        assert_eq!(c.prove(&did, &wanted), Some(c.clone()));
        // Not on the work: dropped.
        assert_eq!(c.prove(&wanted, &[]), None);
        // On what they wanted instead too: dropped.
        assert_eq!(c.prove(&did, &did), None);
        // Doesn't compile, too long, or too large once compiled: dropped.
        for bad in [
            "(unwrap".to_string(),
            "a".repeat(MOST_PATTERN + 1),
            r"\w{500}\w{500}\w{500}".to_string(),
        ] {
            let c = Check {
                pattern: bad.clone(),
                ..c.clone()
            };
            assert_eq!(c.prove(&[format!("{bad} {}", "x".repeat(2000))], &[]), None);
        }
        // A file pattern that doesn't parse.
        let spaced = Check {
            files: vec!["src/ x.rs".into()],
            ..c
        };
        assert_eq!(spaced.prove(&did, &[]), None);
    }

    #[test]
    fn what_is_written_is_never_shown_in_debug() {
        let w = edit("let secret_ish = s.parse().unwrap();");
        let shown = format!("{w:?}");
        assert!(
            !shown.contains("unwrap") && shown.contains("characters"),
            "{shown}"
        );
    }

    #[test]
    fn a_check_firing_before_a_tool_gives_the_rule_at_most_twice_a_session() {
        let records = [no_unwrap()];
        let bad = edit("let n = s.parse().unwrap();");
        let good = edit("let n = s.parse()?;");
        let mut past = Past::default();
        // Given at the start already: still given when the check fires.
        past.keep(&[(9, Way::Start)], None);
        let (said, kept) = stage(&before("/w/ledger/src/lib.rs", &bad), &records, &past, true);
        assert_eq!(kept, [(9, Way::Check)]);
        assert!(said.starts_with(WARN_LEAD), "{said}");
        assert!(
            said.contains("don't call `.unwrap()`; return the error with `?`. Their words: \"No unwrap in the library: return the error\". Last time: you wrote"),
            "{said}"
        );
        assert!(
            said.ends_with("The edit about to be made to `src/lib.rs` goes against it."),
            "{said}"
        );
        // What it's about to write isn't quoted back.
        assert!(!said.contains("s.parse().unwrap()"), "{said}");
        past.keep(&kept, None);
        // Not when it doesn't fire, nor on another file, nor a command.
        let (said, kept) = stage(
            &before("/w/ledger/src/lib.rs", &good),
            &records,
            &past,
            true,
        );
        assert_eq!((said.as_str(), kept.len()), ("", 0));
        let (said, _) = stage(&before("/w/ledger/README.md", &bad), &records, &past, true);
        assert_eq!(said, "");
        // A second time; never a third.
        let (_, kept) = stage(&before("/w/ledger/src/a.rs", &bad), &records, &past, true);
        assert_eq!(kept, [(9, Way::Check)]);
        past.keep(&kept, None);
        let (said, kept) = stage(&before("/w/ledger/src/b.rs", &bad), &records, &past, true);
        assert_eq!((said.as_str(), kept.len()), ("", 0));
        // After a tool, for an agent with no moment before one: what just
        // went against it.
        let w = edit("x.unwrap()");
        let after = Moment {
            done: true,
            ..before("/w/ledger/src/lib.rs", &w)
        };
        let (said, _) = stage(&after, &records, &Past::default(), true);
        assert!(said.starts_with(WARNED_LEAD), "{said}");
        assert!(
            said.ends_with("The edit just made to `src/lib.rs` went against it."),
            "{said}"
        );
        // A command.
        let mut npm = record(4, "In this repository, don't use npm; run bun.");
        npm.check = Some(Check {
            pattern: r"\bnpm\s+(i|install)\b".into(),
            looks: Looks::Command,
            files: Vec::new(),
        });
        let ran = Writes {
            looks: Looks::Command,
            text: "cd web && npm install left-pad".into(),
            replaces: String::new(),
        };
        let m = Moment {
            tool: Some("Bash"),
            command: Some("npm install left-pad"),
            writes: Some(&ran),
            ..at(When::Tool, "/w")
        };
        let (said, kept) = stage(&m, &[npm], &Past::default(), true);
        assert_eq!(kept, [(4, Way::Check)]);
        assert!(
            said.ends_with("The command about to run goes against it."),
            "{said}"
        );
    }

    #[test]
    fn held_and_broken_are_counted_after_the_call() {
        let records = [no_unwrap()];
        let bad = edit("x.unwrap()");
        let good = edit("x?");
        let done = |w: &'static Writes, call: &'static str| Moment {
            done: true,
            call: Some(call),
            ..before("/w/ledger/src/lib.rs", w)
        };
        let bad: &'static Writes = Box::leak(Box::new(bad));
        let good: &'static Writes = Box::leak(Box::new(good));
        // Never given this session: nothing counted.
        assert!(outcomes(&done(good, "c1"), &records, &Past::default()).is_empty());
        let mut past = Past::default();
        past.keep(&[(9, Way::Start)], None);
        assert_eq!(
            outcomes(&done(good, "c1"), &records, &past),
            [Outcome {
                record: 9,
                held: true,
                ignored: false
            }]
        );
        // The warning given for this very call doesn't count as given
        // before it: broken, not yet ignored.
        past.keep(&[(9, Way::Check)], Some("c2"));
        assert_eq!(
            outcomes(&done(bad, "c2"), &records, &past),
            [Outcome {
                record: 9,
                held: false,
                ignored: false
            }]
        );
        // Broken again after being given twice: ignored.
        assert_eq!(
            outcomes(&done(bad, "c3"), &records, &past),
            [Outcome {
                record: 9,
                held: false,
                ignored: true
            }]
        );
        // With no call ids, a warning at the call's own count is its own.
        let mut quiet = Past {
            calls: 4,
            ..Past::default()
        };
        quiet.keep(&[(9, Way::Start)], None);
        quiet.keep(&[(9, Way::Check)], None);
        quiet.calls = 5;
        let unnamed = Moment {
            done: true,
            ..before("/w/ledger/src/lib.rs", bad)
        };
        assert_eq!(
            outcomes(&unnamed, &records, &quiet),
            [Outcome {
                record: 9,
                held: false,
                ignored: false
            }]
        );
        // Before the call, or a call it isn't about: nothing.
        assert!(outcomes(&before("/w/ledger/src/lib.rs", bad), &records, &past).is_empty());
        let readme = Moment {
            done: true,
            ..before("/w/ledger/README.md", good)
        };
        assert!(outcomes(&readme, &records, &past).is_empty());
    }

    #[test]
    fn a_rule_made_since_the_session_started_reaches_it_at_its_next_message() {
        let mut old = record(1, "Small commits, one change each.");
        old.origin.at = 1_000;
        let mut new = record(2, "Ask before adding a dependency.");
        new.origin.at = 5_000;
        let records = [old, new];
        let mut past = Past {
            since: Some(2_000),
            ..Past::default()
        };
        past.keep(&[(1, Way::Start)], None);
        let asked = Moment {
            asked: Some("Fix the parser"),
            ..at(When::Prompt, "/w")
        };
        let (said, kept) = stage(&asked, &records, &past, true);
        assert_eq!(kept, [(2, Way::New)]);
        assert_eq!(
            said,
            format!("{NEW_LEAD}\n\n- Ask before adding a dependency.")
        );
        past.keep(&kept, None);
        let (said, _) = stage(&asked, &records, &past, true);
        assert_eq!(said, "", "once");
        // Before the usual choosing, and never twice at once.
        let mut past = Past {
            since: Some(2_000),
            ..Past::default()
        };
        past.keep(&[(1, Way::Start)], None);
        let mut matched = records.clone();
        matched[1].situations = vec!["Add a dependency for this".into()];
        let asked = Moment {
            asked: Some("Add a dependency for this"),
            ..at(When::Prompt, "/w")
        };
        let (_, kept) = stage(&asked, &matched, &past, true);
        assert_eq!(kept, [(2, Way::Prompt)]);
        // Without a start: the start's lines carry it, as before.
        let fix = Moment {
            asked: Some("Fix the parser"),
            ..at(When::Prompt, "/w")
        };
        let (_, kept) = stage(
            &fix,
            &records,
            &Past {
                since: Some(2_000),
                ..Past::default()
            },
            false,
        );
        assert!(kept.contains(&(2, Way::Start)) && !kept.iter().any(|(_, w)| *w == Way::New));
    }

    #[test]
    fn a_dont_is_given_again_thirty_calls_on_twice_at_most() {
        let records = [cargo_add()];
        assert!(is_dont(&records[0].rule));
        let tool = Moment {
            file: Some("/w/ledger/Cargo.toml"),
            tool: Some("Edit"),
            ..at(When::Tool, "/w/ledger")
        };
        let mut past = Past {
            calls: 3,
            ..Past::default()
        };
        let (_, kept) = stage(&tool, &records, &past, true);
        assert_eq!(kept, [(1, Way::Tool)]);
        past.keep(&kept, None);
        // Soon after: nothing.
        past.calls = 3 + AGAIN_AFTER - 1;
        assert_eq!(stage(&tool, &records, &past, true).0, "");
        // Thirty calls on: again, with what happened last time.
        past.calls = 3 + AGAIN_AFTER;
        let (said, kept) = stage(&tool, &records, &past, true);
        assert_eq!(kept, [(1, Way::Again)]);
        assert!(
            said.starts_with(AGAIN_LEAD) && said.contains("Last time:"),
            "{said}"
        );
        past.keep(&kept, None);
        past.calls += AGAIN_AFTER;
        let (_, kept) = stage(&tool, &records, &past, true);
        assert_eq!(kept, [(1, Way::Again)]);
        past.keep(&kept, None);
        past.calls += AGAIN_AFTER;
        assert_eq!(stage(&tool, &records, &past, true).0, "", "twice at most");
        // A rule that isn't a "don't": never again this way.
        let mut plain = cargo_add();
        plain.rule = "Add dependencies with `cargo add`.".into();
        assert!(!is_dont(&plain.rule));
        let mut past = Past::default();
        past.keep(&[(1, Way::Tool)], None);
        past.calls = 100;
        assert_eq!(stage(&tool, &[plain], &past, true).0, "");
    }

    #[test]
    fn the_start_leads_with_what_was_lately_broken_then_what_held_then_the_newest() {
        let mut rs: Vec<Record> = (1..=5)
            .map(|id| record(id, &format!("Rule {id}.")))
            .collect();
        rs[0].used.held = 4;
        rs[1].used.troubled = Some(9_000);
        rs[1].used.broken = 1;
        rs[2].used.said_again = 1;
        rs[2].used.troubled = Some(10_000);
        // Broken long ago: not lately.
        rs[3].used.troubled = Some(1);
        let m = Moment {
            now: 10_000 + LATELY - 5_000,
            ..at(When::Start, "/w")
        };
        let ids: Vec<i64> = choose(&m, &rs, &[]).iter().map(|r| r.id).collect();
        assert_eq!(ids, [3, 2, 1, 5, 4]);
    }

    #[test]
    fn health_says_when_a_rule_isnt_working() {
        let mut u = Used {
            sent: 6,
            held: 3,
            ..Used::default()
        };
        assert_eq!(u.not_working(), None);
        u.broken = 2;
        assert_eq!(u.not_working(), None, "broken before it was given twice");
        u.ignored = 1;
        assert_eq!(
            u.not_working().as_deref(),
            Some("Given 6 times. Your agent still went against it twice.")
        );
        u.said_again = 1;
        assert_eq!(
            u.not_working().as_deref(),
            Some("Given 6 times. You still had to say it again once.")
        );
    }

    #[test]
    fn the_stage_with_a_hundred_rules_and_checks_answers_in_milliseconds() {
        let records: Vec<Record> = (1..=100)
            .map(|id| {
                let mut r = no_unwrap();
                r.id = id;
                r.rule = format!("Rule {id}: don't write thing{id}.");
                r.situations = vec![format!("Writing thing {id} in the library")];
                r.check = Some(Check {
                    pattern: format!(r"\bthing{id}\b|\.unwrap\(\)\s*;\s*// {id}"),
                    looks: Looks::Edit,
                    files: vec!["src/**/*.rs".into()],
                });
                r
            })
            .collect();
        let text = "fn main() { let x = parse(); }\n".repeat(MOST_WRITES / 32);
        let w = edit(&text);
        let mut past = Past::default();
        past.keep(
            &records
                .iter()
                .map(|r| (r.id, Way::Start))
                .collect::<Vec<_>>(),
            None,
        );
        past.calls = 40;
        let tool_at = |done| Moment {
            done,
            ..before("/w/ledger/src/lib.rs", &w)
        };
        // Before a tool: the checks tested. After one: what came of it,
        // and, for an agent with nothing before a tool, the checks too.
        let before_tool = || stage(&tool_at(false), &records, &past, true);
        let after_tool = || {
            let _ = outcomes(&tool_at(true), &records, &past);
            stage(&tool_at(true), &records, &past, true)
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
        // The first moment in a process compiles the checks.
        let first = timed(&|| {
            let _ = before_tool();
        });
        let warm = [
            timed(&|| {
                let _ = before_tool();
            }),
            timed(&|| {
                let _ = after_tool();
            }),
            timed(&|| {
                let _ = stage(&asked, &records, &past, true);
            }),
        ];
        let warned =
            |(_, kept): (String, Vec<(i64, Way)>)| kept.iter().any(|(_, w)| *w == Way::Check);
        assert!(
            !warned(before_tool()) && !warned(after_tool()),
            "nothing fires"
        );
        // The hook waits 200 ms for kelve, starting its process and the
        // request included: each moment keeps well inside it, even
        // unoptimised, and the first, compiling the checks, too.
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
    fn a_record_travels_as_json_and_kinds_parse() {
        let r = cargo_add();
        let back: Record = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(back, r);
        let bare: Record = serde_json::from_str(r#"{"said":"x","rule":"y"}"#).unwrap();
        assert_eq!(bare.state, State::Active);
        assert_eq!(bare.scope, Scope::Everywhere);
        assert_eq!(Kind::parse("placebo"), Some(Kind::Placebo));
        assert_eq!(Kind::parse("x"), None);
        assert_eq!(When::of("read", true), None);
        assert_eq!(When::of("read", false), Some(When::Tool));
        assert_eq!(When::of("before", true), Some(When::Tool));
        assert_eq!(When::of("end", false), None);
    }
}
