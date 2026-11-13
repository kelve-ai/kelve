//! A persona: the person's records, one for each decision they made, and
//! the stage that gives them to their agent at the moments they apply. Each
//! record keeps the person's own words beside the rule said to the agent;
//! the reason and an example, said with it; and its scope, triggers and
//! situations, used only for finding it.
//!
//! Choosing is plain code over the records, with no model, no embeddings
//! and no network, so the hook answers in milliseconds (`choose`): scope
//! and triggers first, then the words of what the person asked against
//! each record's situations, rule and reason, with a floor below which
//! nothing is sent. At most three records at one moment, each once a
//! session, and nothing when nothing matches. What's said is said as fact
//! about the person, calmly, with the reason (`say`). The person's
//! sessions choose and say through here (`server::persona`). No IO.

use serde::{Deserialize, Serialize};

/// One decision the person made, as it's kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    /// The store's id: 0 for one not kept yet.
    #[serde(default)]
    pub id: i64,
    /// The person's answer, as they gave it. Never changed.
    pub said: String,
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
    /// Plain sentences of when it would come up: for finding it in what the
    /// person asks.
    #[serde(default)]
    pub situations: Vec<String>,
    #[serde(default)]
    pub state: State,
    #[serde(default)]
    pub used: Used,
    /// When it was kept, in ms since 1970.
    #[serde(default)]
    pub made: i64,
}

/// Where a record applies. It starts narrow, where the answer was given,
/// and is widened only by the person.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Scope {
    #[default]
    Everywhere,
    /// One repository, by its root.
    Repository { root: String },
    /// Files of a kind, anywhere: a pattern such as `*.rs` or `Cargo.toml`.
    Files { pattern: String },
}

impl Scope {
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
    compiled(pattern).is_some_and(|r| r.is_match(text))
}

/// The most a pattern may take once compiled, in bytes: small, so testing a
/// hundred of them at a tool call stays in milliseconds.
const PATTERN_SIZE: usize = 1 << 16;

/// A pattern compiled, case-blind, within the size limit: none for one
/// that doesn't compile. Each is compiled once in a process, and kept while
/// there are few, so the hook's moments stay in milliseconds with a
/// hundred rules.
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

/// Whether a rule is said as a "don't": what not to do.
pub fn is_dont(rule: &str) -> bool {
    static DONT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        crate::text::re(
            r"(?i)\b(don['’]?t|do not|never|avoid|no longer|not|nor|instead of|rather than|without)\b",
        )
    });
    DONT.is_match(rule)
}

/// Whether a record is followed now. Never overwritten: a record reworded
/// is superseded by the new one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum State {
    #[default]
    Active,
    /// By another record, when.
    Superseded {
        by: i64,
        at: i64,
    },
    Retired {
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

/// How a record has been used: times it was sent, and when it was last
/// sent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Used {
    #[serde(default)]
    pub sent: i64,
    #[serde(default)]
    pub last: Option<i64>,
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

    /// Whether the record was given whole, not as one line.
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

/// The records to give at a moment, in the order they're said: those in
/// scope, active, and not given this way since the session's last
/// compaction (`given`), chosen as the moment allows.
///
/// - As the session starts, or after a compaction: every one in scope as
///   one line, while the lines fit in about `START_ROOM`; files of a kind
///   wait for one of their files. The newest first.
/// - At the person's message: up to three whose situations, rule or reason
///   match what they asked, above the floor (`fits`), of those text search
///   found where it was asked.
/// - At a tool: up to two whose triggers fire on its file, tool or command.
///
/// At a message, ordered by how well what was asked matches, then the
/// newest. Nothing when nothing matches.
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
    found.sort_by(|(a, x), (b, y)| b.total_cmp(a).then(y.id.cmp(&x.id)));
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
        .filter(|r| r.made > since && !now.contains(&r.id))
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
    let at_tool = m.when == When::Tool;
    let mut taken = past.given();
    let whole_of = |rs: &[&Record]| {
        rs.iter()
            .map(|r| Given {
                record: r.id,
                whole: true,
            })
            .collect::<Vec<_>>()
    };
    let whole = choose(m, records, &taken);
    taken.extend(whole_of(&whole));
    let now: Vec<i64> = whole.iter().map(|r| r.id).collect();
    let mut again = if at_tool {
        again(m, records, past, &now)
    } else {
        Vec::new()
    };
    again.truncate(MOST_AT_ONCE.saturating_sub(whole.len()));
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
        (&whole, Way::from(m.when)),
        (&again, Way::Again),
    ] {
        kept.extend(rs.iter().map(|r| (r.id, way)));
    }
    let said = [
        said(NEW_LEAD, new.iter().map(|r| line(r))),
        say(When::Start, &lines),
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

fn chars(s: &str) -> usize {
    s.chars().count()
}

/// How the lines a session starts with are introduced.
const START_LEAD: &str = "kelve: decisions the person you're working for has made, one line each. They're theirs, from their own answers: where one differs from what you'd do, do it their way, unless what they've just asked says otherwise.";

/// How records given whole are introduced.
const LEAD: &str = "kelve: what the person you're working for has decided about this. It's theirs, from their own answer: where it differs from what you'd do, do it their way, unless what they've just asked says otherwise.";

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
        // The newest first.
        let asked = Moment {
            asked: Some("Write a migration for the database"),
            ..at(When::Prompt, "/w")
        };
        let ids: Vec<i64> = choose(&asked, &records, &[]).iter().map(|r| r.id).collect();
        assert_eq!(ids, [5, 4, 3]);
        // A better match comes before them all.
        records[2].situations = vec!["Write a migration for the database".into()];
        let ids: Vec<i64> = choose(&asked, &records, &[]).iter().map(|r| r.id).collect();
        assert_eq!(ids, [3, 5, 4]);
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
    fn a_rule_made_since_the_session_started_reaches_it_at_its_next_message() {
        let mut old = record(1, "Small commits, one change each.");
        old.made = 1_000;
        let mut new = record(2, "Ask before adding a dependency.");
        new.made = 5_000;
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
    fn the_stage_with_a_hundred_rules_answers_in_milliseconds() {
        let records: Vec<Record> = (1..=100)
            .map(|id| {
                let mut r = Record {
                    id,
                    said: format!("said {id}"),
                    scope: Scope::Repository {
                        root: "/w/ledger".into(),
                    },
                    ..Record::default()
                };
                r.triggers.files = vec!["src/**/*.rs".into()];
                r.rule = format!("Rule {id}: don't write thing{id}.");
                r.situations = vec![format!("Writing thing {id} in the library")];
                r.triggers.command = Some(format!(r"^cargo\s+thing{id}\b"));
                r
            })
            .collect();
        let mut past = Past::default();
        past.keep(
            &records
                .iter()
                .map(|r| (r.id, Way::Start))
                .collect::<Vec<_>>(),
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
        // The first moment in a process compiles the triggers.
        let first = timed(&|| {
            let _ = stage(&tool, &records, &past, true);
        });
        let warm = [
            timed(&|| {
                let _ = stage(&tool, &records, &past, true);
            }),
            timed(&|| {
                let _ = stage(&asked, &records, &past, true);
            }),
        ];
        // The hook waits 200 ms for kelve, starting its process and the
        // request included: each moment keeps well inside it, even
        // unoptimised, and the first, compiling the triggers, too.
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
    fn a_record_travels_as_json_and_moments_parse() {
        let r = cargo_add();
        let back: Record = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(back, r);
        let bare: Record = serde_json::from_str(r#"{"said":"x","rule":"y"}"#).unwrap();
        assert_eq!(bare.state, State::Active);
        assert_eq!(bare.scope, Scope::Everywhere);
        assert_eq!(When::of("read", true), None);
        assert_eq!(When::of("read", false), Some(When::Tool));
        assert_eq!(When::of("before", true), Some(When::Tool));
        assert_eq!(When::of("end", false), None);
    }
}
