//! The persona as the agent is given it: its lines (`core::line`), and
//! its character, chosen and staged at each of the pipeline's moments
//! (`stage`, `docs/pipeline.md`): as a session starts and after it
//! compacts, as a subagent starts, at the person's message, before a tool,
//! at a plan or a question, when a test run fails, when the agent is
//! stuck, between steps, as it's about to say it's done, and when it asks
//! (`answer`).
//!
//! Choosing is plain code over the lines, with no model, no embeddings and
//! no network, so the hook answers in milliseconds: triggers on a tool's
//! file and command; what the session log shows (`evidence`); and the
//! words of what was asked, handed over, planned or said against each
//! line's situations, sentence and reason, with a floor below which
//! nothing is sent (`fits`). Each line once for each agent and subagent
//! until it compacts, three whole at one moment at most, and nothing when
//! nothing matches. Everything is said under kelve's lead, which says
//! whose the lines are. The person's sessions choose and say through here
//! (`server::persona`). No IO.

use serde::{Deserialize, Serialize};

use crate::line::{Form, Line, State, Triggers, render};

/// Whether the agent's tool call matches a line's triggers: a file pattern
/// on its file or a file its command names (`command_paths`), or the command pattern on its command (with the tool
/// pattern on its tool, when one is set). A tool pattern alone never
/// fires: it would give the line at every call of that tool, which in
/// real sessions is nearly always the wrong moment. A pattern that
/// doesn't parse matches nothing.
fn fire(t: &Triggers, files: &[&str], tool: Option<&str>, command: Option<&str>) -> bool {
    if files.iter().any(|f| t.files.iter().any(|p| glob(p, f))) {
        return true;
    }
    let (Some(pattern), Some(command)) = (&t.command, command) else {
        return false;
    };
    matches(pattern, command)
        && t.tool
            .as_deref()
            .is_none_or(|p| tool.is_some_and(|t| matches(p, t)))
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
    /// A subagent starts, with what it was asked when that's known.
    Subagent,
    /// The person sent a message.
    Prompt,
    /// The agent is about to use a tool, where it takes text then; else
    /// it just read or edited a file, or ran a command.
    Tool,
    /// The agent puts a plan to the person.
    Plan,
    /// The agent asks the person a question.
    Question,
    /// A test run failed: the tests went red.
    Red,
    /// The same command failed twice.
    Stuck,
    /// A step is done, and the agent's latest words are in reach.
    Step,
    /// The agent is about to say it's done: its turn ends, a subagent hands
    /// back, or a task is marked done.
    End,
}

impl When {
    /// Whether lines are given whole then, not as one line each.
    fn whole(self) -> bool {
        matches!(self, When::Prompt | When::Tool)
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
    /// What lines are matched against, by their situations: the person's
    /// message, a subagent's brief, the plan, the question, the command
    /// that failed and its error, or the agent's latest words.
    pub text: Option<&'a str>,
    /// The lines SQLite's text search found for `text`, the only ones
    /// matched against it; none for every line.
    pub found: Option<&'a [i64]>,
    /// At a subagent's start: it only reads and searches.
    pub reader: bool,
    /// About to say it's done: what the session log shows of the turn.
    pub evidence: Option<&'a Evidence>,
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
            text: None,
            found: None,
            reader: false,
            evidence: None,
        }
    }

    /// The file, from the root.
    fn rel(&self) -> Option<&str> {
        let f = self.file?;
        Some(from_root(self.root, f))
    }

    /// The files the call is about, from the root where they're in it: its
    /// file, and every file its command names. Agents read and change files
    /// through the shell as often as through their own tools (`cat`, `sed`,
    /// a script that writes one), and a line about a kind of file applies
    /// there too.
    fn files(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self.rel().into_iter().collect();
        for p in self.command.map(command_paths).unwrap_or_default() {
            let p = from_root(self.root, p);
            if !out.contains(&p) {
                out.push(p);
            }
        }
        out
    }
}

/// The words of a shell command that name a file: with a slash or an
/// ending, out of quotes, assignments and redirections, never a flag.
pub fn command_paths(command: &str) -> Vec<&str> {
    static PATHLIKE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        crate::text::re(r"^/?(?:[\w.~-]+/)*[\w.-]+(?:/[\w.-]+|\.[A-Za-z]\w{0,5})$")
    });
    command
        .split(|c: char| c.is_whitespace() || "'\"`=;|&<>(),{}[]".contains(c))
        .map(|w| w.trim_start_matches("./"))
        .filter(|w| !w.is_empty() && !w.starts_with('-') && w.len() <= 300)
        .filter(|w| (w.contains('/') || w.contains('.')) && PATHLIKE.is_match(w))
        .collect()
}

/// A path from a root, where it's in it.
fn from_root<'p>(root: &str, path: &'p str) -> &'p str {
    let root = root.trim_end_matches('/');
    path.strip_prefix(root)
        .and_then(|r| r.strip_prefix('/'))
        .filter(|_| !root.is_empty())
        .unwrap_or(path)
}

/// What an agent was given of a line since its last compaction: one line,
/// or the whole of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Given {
    pub line: i64,
    pub whole: bool,
}

/// How an agent was given a line: one line as its session started, after
/// it compacted, as a line made since the session started (`New`), or as
/// a subagent started (`Subagent`); whole at the person's message, at a
/// tool, matched to a subagent's brief (`Brief`), as the reason a plan or
/// question was refused (`Refused`), when a test run failed (`Red`), when
/// it was stuck, between steps, or
/// as it was about to say it was done (`End`); or whole again, a "don't"
/// whose trigger fired a long way on (`Again`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Way {
    Start,
    Compacted,
    New,
    Subagent,
    Prompt,
    Tool,
    Again,
    Brief,
    Refused,
    Red,
    Stuck,
    Step,
    End,
}

impl Way {
    const ALL: [Way; 13] = [
        Way::Start,
        Way::Compacted,
        Way::New,
        Way::Subagent,
        Way::Prompt,
        Way::Tool,
        Way::Again,
        Way::Brief,
        Way::Refused,
        Way::Red,
        Way::Stuck,
        Way::Step,
        Way::End,
    ];

    /// How it's kept with what was given (`given`).
    pub fn name(self) -> &'static str {
        match self {
            Way::Start => "start",
            Way::Compacted => "compacted",
            Way::New => "new",
            Way::Subagent => "subagent",
            Way::Prompt => "prompt",
            Way::Tool => "tool",
            Way::Again => "again",
            Way::Brief => "brief",
            Way::Refused => "refused",
            Way::Red => "red",
            Way::Stuck => "stuck",
            Way::Step => "step",
            Way::End => "end",
        }
    }

    pub fn parse(name: &str) -> Option<Way> {
        Way::ALL.into_iter().find(|w| w.name() == name)
    }

    /// Whether the line was given whole, not as one line.
    pub fn whole(self) -> bool {
        !matches!(self, Way::Start | Way::Compacted | Way::New | Way::Subagent)
    }
}

/// A line an agent was given: how, at which of its tool calls, and whether
/// since its last compaction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Had {
    pub line: i64,
    pub way: Way,
    /// How many tool calls the agent had made when it was given.
    #[serde(default)]
    pub calls: i64,
    /// The tool call it was given at, when the agent's event named it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call: Option<String>,
    /// Given since the agent's last compaction.
    #[serde(default = "since_compaction")]
    pub fresh: bool,
}

fn since_compaction() -> bool {
    true
}

/// The turn going on, as the stage reads it: the agent's own, from the
/// person's last message, or a subagent's, from its start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    /// The tool calls the agent made in it.
    #[serde(default)]
    pub calls: i64,
    /// The lines it was given between steps in it.
    #[serde(default)]
    pub steps: i64,
    /// Whether its end was held already.
    #[serde(default)]
    pub held: bool,
}

/// What one agent of a session, or one subagent, has had of the persona,
/// as the stage reads it: each line given, in order; how many tool calls it
/// has made, from the session log; when the session started, so a line
/// made since is new to it; its turn; and the lines a plan or question of
/// the session's was refused with. The person's sessions keep it in the
/// store.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Past {
    #[serde(default)]
    pub had: Vec<Had>,
    #[serde(default)]
    pub calls: i64,
    /// When the session started, in milliseconds, when that's known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    #[serde(default)]
    pub turn: Turn,
    #[serde(default)]
    pub refused: Vec<i64>,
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

    /// It compacted its conversation: what it was given is forgotten, and
    /// still counted.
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
        for &(line, way) in gave {
            match way {
                Way::Step => self.turn.steps += 1,
                Way::End => self.turn.held = true,
                Way::Refused => self.refused.push(line),
                _ => {}
            }
        }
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
/// The most lines matched to a subagent's brief, given whole.
pub const MOST_AT_BRIEF: usize = 2;
/// The most lines given as the agent is about to say it's done.
pub const MOST_AT_END: usize = 2;
/// Lines whole as a test run fails.
pub const MOST_AT_RED: usize = 2;
/// About how much the lines a session starts with may take, in characters:
/// about ten lines of the length `learn` writes them (30 to 40 words). At
/// 1,500, eight of a fourteen-line persona fitted, and in runs on real
/// tasks a line left out with no event of its own never reached the agent.
pub const START_ROOM: usize = 2_000;
/// About how much a subagent starts with may take, in characters.
pub const SUBAGENT_ROOM: usize = 800;
/// A "don't" is given again when its trigger fires this many tool calls on
/// from when it was last given, twice a session at most.
pub const AGAIN_AFTER: i64 = 30;
pub const MOST_AGAIN: usize = 2;
/// Between steps, a line at most once in this many tool calls of a turn:
/// past that, nothing between steps until the person's next message.
pub const STEPS_PER_LINE: i64 = 10;

/// How troubled a line is, as kelve can tell: how many times the person
/// said it, and more for one they wrote of a real session, when their
/// agent went another way.
fn trouble(l: &Line) -> usize {
    let real = matches!(l.origin, crate::line::Origin::Session { .. });
    l.said.len() + if real { 2 } else { 0 }
}

/// Lines in the order a start says them: the most troubled first, then the
/// newest.
fn troubled(mut ls: Vec<&Line>) -> Vec<&Line> {
    ls.sort_by(|a, b| trouble(b).cmp(&trouble(a)).then(b.id.cmp(&a.id)));
    ls
}

/// The lines to give at a moment, in the order they're said: those
/// active, and not given this way since the agent's last compaction
/// (`given`), chosen as the moment allows.
///
/// - As the session starts, or after a compaction: every one that fits in
///   about `START_ROOM`. First those with no sure moment of their own
///   (`sure_moment`), which the start is the only certain way in for; then
///   the rest; each the most troubled first (`trouble`).
/// - At the person's message: up to three whose situations, sentence or
///   reason match what they asked, above the floor (`fits`), of those text
///   search found where it was asked.
/// - At a tool: up to two whose triggers fire on its file, tool or command.
///
/// At a message, ordered by how well what was asked matches, then the
/// newest. Nothing when nothing matches.
pub fn choose<'r>(m: &Moment, lines: &'r [Line], given: &[Given]) -> Vec<&'r Line> {
    let had = |l: &Line| {
        given
            .iter()
            .any(|g| g.line == l.id && (g.whole || !m.when.whole()))
    };
    let fresh = lines.iter().filter(|l| live(l) && !had(l));
    match m.when {
        When::Start | When::Compacted => {
            let (sure, others): (Vec<&Line>, Vec<&Line>) = troubled(fresh.collect())
                .into_iter()
                .partition(|l| sure_moment(l));
            fitting(others.into_iter().chain(sure), START_ROOM, START_LEAD)
        }
        When::Tool => {
            let files = m.files();
            let mut found: Vec<&Line> = fresh
                .filter(|l| fire(&l.triggers, &files, m.tool, m.command))
                .collect();
            found.sort_by_key(|l| std::cmp::Reverse(l.id));
            found.truncate(MOST_AT_TOOL);
            found
        }
        _ => {
            let mut found = matched(m, fresh);
            found.truncate(MOST_AT_PROMPT);
            found
        }
    }
}

/// The lines whose situations, sentence or reason match the moment's text
/// above the floor (`fits`), of those text search found: the best first,
/// then the newest. The person's message and a subagent's brief, long and
/// about many things, are held to the higher floor (`Floor::Strict`); the
/// agent's own words, its plan or question, a failing command and what it
/// asks kelve are short and about one thing, and held to the lower.
fn matched<'r>(m: &Moment, lines: impl Iterator<Item = &'r Line>) -> Vec<&'r Line> {
    let floor = if matches!(m.when, When::Prompt | When::Subagent) {
        Floor::Strict
    } else {
        Floor::Loose
    };
    matched_above(m, lines, floor)
}

fn matched_above<'r>(
    m: &Moment,
    lines: impl Iterator<Item = &'r Line>,
    floor: Floor,
) -> Vec<&'r Line> {
    let text = m.text.unwrap_or_default();
    let mut found: Vec<(f64, &Line)> = lines
        .filter(|l| m.found.is_none_or(|f| f.contains(&l.id)))
        .filter_map(|l| fits(l, text, floor).map(|s| (s, l)))
        .collect();
    found.sort_by(|(a, x), (b, y)| b.total_cmp(a).then(y.id.cmp(&x.id)));
    found.into_iter().map(|(_, l)| l).collect()
}

/// Lines as one line each, as many as fit in `room` under their lead.
fn fitting<'r>(
    lines: impl IntoIterator<Item = &'r Line>,
    room: usize,
    lead: &str,
) -> Vec<&'r Line> {
    let mut room = room.saturating_sub(chars(lead));
    // A line too long for what's left is passed over, not the end of it: a
    // shorter one after it may still fit.
    lines
        .into_iter()
        .filter(|l| {
            let n = chars(&short(l)) + 1;
            let fits = n <= room;
            if fits {
                room -= n;
            }
            fits
        })
        .collect()
}

/// Whether a line has a moment kelve will surely find, given whole there:
/// a file or command it fires on, or a cue about a failing test, which a
/// failing test run gives. Others (the person's ask, the agent's words, a
/// turn's end that may not hold) may never come, so the start carries them
/// first.
fn sure_moment(l: &Line) -> bool {
    !l.triggers.files.is_empty() || l.triggers.command.is_some() || red_cue(l)
}

/// The "don'ts" whose trigger fires again a long way on from when the
/// agent was last given them (`AGAIN_AFTER` tool calls, from its log),
/// twice a session at most, not among `now`, given at this moment already.
fn again<'r>(m: &Moment, lines: &'r [Line], past: &Past, now: &[i64]) -> Vec<&'r Line> {
    let files = m.files();
    let mut out: Vec<&Line> = lines
        .iter()
        .filter(|l| live(l) && l.is_dont() && !now.contains(&l.id))
        .filter(|l| fire(&l.triggers, &files, m.tool, m.command))
        .filter(|l| {
            past.last(l.id)
                .is_some_and(|last| past.calls - last >= AGAIN_AFTER)
        })
        .filter(|l| past.ways(l.id, Way::Again) < MOST_AGAIN)
        .collect();
    out.sort_by_key(|x| std::cmp::Reverse(x.id));
    out
}

/// The lines made since the session started that the agent hasn't been
/// given at all, nor at this moment (`now`): one line each, while they fit.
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
    fitting(out, START_ROOM, NEW_LEAD)
}

/// What the stage gives at a moment: what to say, and each line given,
/// with how, to keep. Nothing when nothing applies. It advises: only at a
/// plan or a question is what it says the reason a call is refused, and
/// only as the agent is about to say it's done does it keep a turn going.
///
/// `character` is the character's paragraph, said as the session starts
/// and after a compaction; `starts` says whether the agent takes text as
/// its session (or the subagent) starts: where it doesn't, the first
/// message or tool gives what a start would.
pub fn stage(
    m: &Moment,
    lines: &[Line],
    character: &str,
    past: &Past,
    starts: bool,
) -> (String, Vec<(i64, Way)>) {
    match m.when {
        When::Start | When::Compacted => {
            let chosen = choose(m, lines, &past.given());
            let way = if m.when == When::Start {
                Way::Start
            } else {
                Way::Compacted
            };
            let text = say_start(character, &chosen, lines.iter().any(live));
            gave(text, character, way, &chosen, way)
        }
        When::Prompt | When::Tool => as_it_applies(m, lines, character, past, starts),
        When::Subagent => subagent(m, lines, past),
        When::Plan | When::Question => refusal(m, lines, past),
        When::Red => one(m, lines, past, Way::Red, RED_LEAD, red_cue),
        When::Stuck => one(m, lines, past, Way::Stuck, STUCK_LEAD, stuck_cue),
        When::Step => {
            let allowed = (past.turn.calls + STEPS_PER_LINE - 1) / STEPS_PER_LINE;
            if past.turn.steps >= allowed {
                return (String::new(), Vec::new());
            }
            one(m, lines, past, Way::Step, STEP_LEAD, |_| true)
        }
        When::End => end(m, lines, past),
    }
}

/// What's said, and what's kept of it: the character (as line 0), then the
/// lines, each with how.
fn gave(
    text: String,
    character: &str,
    character_way: Way,
    lines: &[&Line],
    way: Way,
) -> (String, Vec<(i64, Way)>) {
    if text.is_empty() {
        return (text, Vec::new());
    }
    let mut kept = Vec::new();
    if !character.trim().is_empty() {
        kept.push((CHARACTER, character_way));
    }
    kept.extend(lines.iter().map(|l| (l.id, way)));
    (text, kept)
}

/// At the person's message, or at a tool: in the order it's said,
///
/// - at the message, the lines made since the session started, one line
///   each (`new_since`);
/// - where the agent takes nothing as it starts (`starts`), what a start
///   would give, at its first message or tool: the character, while
///   nothing's been given, and the lines;
/// - the lines chosen for the moment (`choose`);
/// - at a tool, a "don't" whose trigger fires a long way on from when it
///   was given, again (`again`).
fn as_it_applies(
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
    let start_lines = if starts {
        Vec::new()
    } else {
        choose(&Moment::new(When::Start, m.root), lines, &taken)
    };
    // The character, where the agent takes nothing as it starts: with the
    // first moment that gives anything.
    let character = if !starts && past.given().is_empty() {
        character
    } else {
        ""
    };
    let mut kept: Vec<(i64, Way)> = Vec::new();
    if !character.trim().is_empty() {
        kept.push((CHARACTER, Way::Start));
    }
    let way = if at_tool { Way::Tool } else { Way::Prompt };
    for (ls, way) in [
        (&new, Way::New),
        (&start_lines, Way::Start),
        (&whole, way),
        (&again, Way::Again),
    ] {
        kept.extend(ls.iter().map(|l| (l.id, way)));
    }
    let opening = say_start(character, &start_lines, !start_lines.is_empty());
    let text = [
        said(NEW_LEAD, "", new.iter().map(|l| short(l))),
        opening,
        said(LEAD, "", whole.iter().map(|l| whole_line(l))),
        said(AGAIN_LEAD, "", again.iter().map(|l| whole_line(l))),
    ]
    .into_iter()
    .filter(|t| !t.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n");
    (text, kept)
}

/// As a subagent starts: up to two lines matched to what it was asked,
/// whole, then the rest one line each, while they fit in about
/// `SUBAGENT_ROOM`; for one that only reads, none about writing.
fn subagent(m: &Moment, lines: &[Line], past: &Past) -> (String, Vec<(i64, Way)>) {
    let given = past.given();
    let had = |l: &Line| given.iter().any(|g| g.line == l.id);
    let fits_kind = |l: &&Line| !(m.reader && writes(l));
    let fresh: Vec<&Line> = lines
        .iter()
        .filter(|l| live(l) && !had(l))
        .filter(fits_kind)
        .collect();
    let mut whole = if m.text.is_some() {
        matched(m, fresh.iter().copied())
    } else {
        Vec::new()
    };
    whole.truncate(MOST_AT_BRIEF);
    let used: usize = whole.iter().map(|l| chars(&whole_line(l)) + 1).sum();
    let rest: Vec<&Line> = fresh
        .into_iter()
        .filter(|l| !whole.iter().any(|w| w.id == l.id))
        .collect();
    let short_ones = fitting(
        troubled(rest),
        SUBAGENT_ROOM.saturating_sub(used),
        SUBAGENT_LEAD,
    );
    let text = said(
        SUBAGENT_LEAD,
        "",
        whole
            .iter()
            .map(|l| whole_line(l))
            .chain(short_ones.iter().map(|l| short(l))),
    );
    let mut kept: Vec<(i64, Way)> = whole.iter().map(|l| (l.id, Way::Brief)).collect();
    kept.extend(short_ones.iter().map(|l| (l.id, Way::Subagent)));
    (text, kept)
}

/// At a plan or a question for the person: one line whose situations match
/// it, never one it was refused with before in the session. A plan is
/// refused only when it goes against the line: it doesn't already do what
/// the line says. A question is never refused with a line whose action is
/// to ask or tell the person: that is what the agent is doing.
fn refusal(m: &Moment, lines: &[Line], past: &Past) -> (String, Vec<(i64, Way)>) {
    let text = m.text.unwrap_or_default();
    let fresh = lines
        .iter()
        .filter(|l| live(l) && !past.refused.contains(&l.id))
        .filter(|l| m.when != When::Question || !asks(l))
        .filter(|l| m.when == When::Question || goes_against(l, text));
    let Some(line) = matched(m, fresh).into_iter().next() else {
        return (String::new(), Vec::new());
    };
    let lead = if m.when == When::Plan {
        PLAN_LEAD
    } else {
        QUESTION_LEAD
    };
    let text = said(lead, "", std::iter::once(whole_line(line)));
    (text, vec![(line.id, Way::Refused)])
}

/// Whether a plan goes against a line: it shares under half the words of
/// what the line has the agent do.
fn goes_against(l: &Line, plan: &str) -> bool {
    let act = words(&l.parts.act);
    let plan = words(plan);
    let shared = act.iter().filter(|w| plan.contains(w)).count();
    shared * 2 < act.len().max(1)
}

/// One line, whole, not given whole to the agent since its last
/// compaction: of those `cue` takes, the one that best matches the moment's
/// text, else the most troubled.
fn one(
    m: &Moment,
    lines: &[Line],
    past: &Past,
    way: Way,
    lead: &str,
    cue: fn(&Line) -> bool,
) -> (String, Vec<(i64, Way)>) {
    let given = past.given();
    let fresh: Vec<&Line> = lines
        .iter()
        .filter(|l| live(l) && cue(l))
        .filter(|l| !given.iter().any(|g| g.line == l.id && g.whole))
        .collect();
    let most = if way == Way::Red { MOST_AT_RED } else { 1 };
    let chosen: Vec<&Line> = match way {
        // Between steps only what the agent's words match.
        Way::Step => matched(m, fresh.into_iter()).into_iter().take(1).collect(),
        _ => {
            let mut best = matched(&Moment { found: None, ..*m }, fresh.iter().copied());
            for l in troubled(fresh) {
                if !best.iter().any(|b| b.id == l.id) {
                    best.push(l);
                }
            }
            best.into_iter().take(most).collect()
        }
    };
    if chosen.is_empty() {
        return (String::new(), Vec::new());
    }
    let text = said(lead, "", chosen.iter().map(|l| whole_line(l)));
    (text, chosen.iter().map(|l| (l.id, way)).collect())
}

/// As the agent is about to say it's done, once a turn, and only where the
/// session log shows the turn changed something and left it unchecked
/// (`Evidence::shows`): up to two lines of the "before you say it's done"
/// kind, or that match what the log shows, whole, with what it shows.
fn end(m: &Moment, lines: &[Line], past: &Past) -> (String, Vec<(i64, Way)>) {
    let Some(e) = m.evidence.filter(|e| e.shows()) else {
        return (String::new(), Vec::new());
    };
    if past.turn.held {
        return (String::new(), Vec::new());
    }
    let mut found: Vec<(f64, &Line)> = lines
        .iter()
        .filter(|l| live(l))
        .filter_map(|l| {
            let fit = fits(l, UNCHECKED, Floor::Loose);
            let cue = finish_cue(l);
            // The "before you say it's done" kind first.
            (cue || fit.is_some()).then(|| (fit.unwrap_or(0.0) + if cue { 10.0 } else { 0.0 }, l))
        })
        .collect();
    found.sort_by(|(a, x), (b, y)| b.total_cmp(a).then(y.id.cmp(&x.id)));
    let chosen: Vec<&Line> = found
        .into_iter()
        .map(|(_, l)| l)
        .take(MOST_AT_END)
        .collect();
    if chosen.is_empty() {
        return (String::new(), Vec::new());
    }
    let text = said(
        END_LEAD,
        &e.said(m.root),
        chosen.iter().map(|l| whole_line(l)),
    );
    let kept = chosen.iter().map(|l| (l.id, Way::End)).collect();
    (text, kept)
}

/// What a line about checking work matches, as the agent is about to say
/// it's done with changes unchecked.
const UNCHECKED: &str = "You changed files and haven't run the tests or the build since: check the work before you say it's done";

static FINISH: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(
        r"(?i)\b(done|finish\w*|complete\w*|wrap\w* (it |things )?up|hand\w* (it |the work )?back|report\w* back|ready to (ship|merge|hand))\b",
    )
});
static STUCK: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(
        r"(?i)\b(fail\w*|error\w*|stuck|again|broken|keeps?|doesn['’]?t (work|pass|build)|won['’]?t (work|run|pass|build|compile))\b",
    )
});
static WRITES: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(
        r"(?i)\b(edit\w*|writ\w*|chang\w*|add\w*|commit\w*|fix\w*|delet\w*|remov\w*|renam\w*|refactor\w*|install\w*|creat\w*|migrat\w*|format\w*|push\w*|patch\w*|implement\w*|depend\w*)\b",
    )
});

/// Whether a line is of the "before you say it's done" kind, by its cue.
fn finish_cue(l: &Line) -> bool {
    FINISH.is_match(&l.parts.when)
}

static RED: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(
        r"(?i)\btests?\b[^.]*\b(fail\w*|red|break\w*|broke\w*|didn['’]?t write|did not write|someone else wrote|else wrote)\b|\b(fail\w*|red|break\w*)\b[^.]*\btests?\b",
    )
});
static TEST_RUN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(
        r"(?i)\b(cargo (test|nextest)|(npm|yarn|pnpm|bun) (run )?test|bun test|pytest|python3? -m (unittest|pytest)|go test|jest|vitest|playwright test|rspec|mix test|dotnet test|make test|deno test|phpunit|mvn test|gradle\w* test)\b",
    )
});

/// Whether a command runs a project's tests.
pub fn runs_tests(command: &str) -> bool {
    TEST_RUN.is_match(command)
}

static TEST_PATH: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(
        r"(^|/)(tests?|__tests__|spec|specs)/|[._-](test|spec)\.[a-z]+$|_test\.(go|py|rs|ex|exs)$|(^|/)test_[^/]+\.py$",
    )
});

/// Whether a path is a test file's, by where it is or what it's called:
/// `tests/x.rs`, `src/a.test.ts`, `fees_test.go`, `test_fees.py`.
pub fn is_test_file(path: &str) -> bool {
    TEST_PATH.is_match(path)
}

/// Whether the agent changed a test file in what the session log shows. A
/// test going red after it did is likely its own, not one someone else
/// wrote: in runs on real tasks the agent's first test run often failed on
/// the test it had just written, and the lines about others' tests came
/// then, at the wrong moment.
pub fn changed_a_test(agent: crate::agents::Agent, events: &[crate::session::Event]) -> bool {
    use crate::flow::Verb;
    events
        .iter()
        .filter(|e| e.kind == Some(crate::session::Kind::Tool))
        .filter(|e| agent.verb(e.tool.as_deref().unwrap_or_default()) == Some(Verb::Edit))
        .filter_map(|e| {
            let input: serde_json::Value = e
                .input
                .as_deref()
                .and_then(|i| serde_json::from_str(i).ok())
                .unwrap_or_default();
            crate::hook::file_in(&input)
        })
        .any(|f| TEST_PATH.is_match(&f))
}

/// Whether a line is about a test failing, by its cue: a test that fails
/// or goes red, or a test someone else wrote.
fn red_cue(l: &Line) -> bool {
    RED.is_match(&l.parts.when)
}

static ASKS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(r"(?i)\b(ask\w*|check with|confirm with|tell\w*|say\w*|report\w*|mention\w*)\b")
});

/// Whether a line's action is to ask or tell the person something.
fn asks(l: &Line) -> bool {
    ASKS.is_match(&l.parts.act)
}

/// Whether a line is about being stuck, by its cue.
fn stuck_cue(l: &Line) -> bool {
    STUCK.is_match(&l.parts.when)
}

/// Whether a line is about writing, changing or running: by its cue and
/// its action. A subagent that only reads is given none of these.
fn writes(l: &Line) -> bool {
    WRITES.is_match(&l.parts.when) || WRITES.is_match(&l.parts.act)
}

// ---------------------------------------------------------------- evidence

static CHECKS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(
        r"(?i)\b(test\w*|spec|build|check|typecheck|lint|clippy|tsc|pytest|jest|vitest|rspec|mocha|phpunit|compile\w*|make|ctest|xcodebuild|gradle\w*|mvn|e2e)\b",
    )
});
static CLAIM: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(
        r"(?i)\b(tests? (now )?(pass|passed|passes|passing|are green|all pass)|all (the )?tests pass|(it )?builds (cleanly|fine)|compiles (cleanly|fine)|everything (passes|works)|verified|all green)\b",
    )
});

/// What the session log shows of a turn as the agent is about to say it's
/// done (`evidence`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Evidence {
    /// It changed files in the turn.
    pub edited: bool,
    /// The files it changed since it last ran the tests or a build, in the
    /// order it first changed them.
    pub changed: Vec<String>,
    /// It ran the tests or a build in the turn.
    pub checked: bool,
    /// Its last message says the tests pass, or the build does, and no test
    /// or build ran in the turn.
    pub claim: bool,
}

impl Evidence {
    /// Whether it's worth holding the turn's end for: the turn changed
    /// something, and left it unchecked or said it was checked when it
    /// wasn't.
    pub fn shows(&self) -> bool {
        self.edited && (!self.changed.is_empty() || self.claim)
    }

    /// What it shows, in a sentence, with the files from `root`.
    pub fn said(&self, root: &str) -> String {
        const MOST: usize = 5;
        let files: Vec<&str> = self
            .changed
            .iter()
            .take(MOST)
            .map(|f| from_root(root, f))
            .collect();
        let mut files = files.join(", ");
        if self.changed.len() > MOST {
            files.push_str(&format!(" and {} more", self.changed.len() - MOST));
        }
        let shows = match (self.changed.is_empty(), self.checked, self.claim) {
            (true, _, _) => {
                "you said the tests pass, and no test or build ran this turn".to_string()
            }
            (false, true, _) => {
                format!("you changed {files} after you last ran the tests or a build")
            }
            (false, false, false) => {
                format!("you changed {files}, and haven't run the tests or a build this turn")
            }
            (false, false, true) => format!(
                "you changed {files}, and haven't run the tests or a build this turn, though you said they pass"
            ),
        };
        format!("What the session shows: {shows}.")
    }
}

/// What the session log shows of a turn (`turn`, oldest first) as the agent
/// is about to say it's done, with its last message: the files its tool
/// calls changed, by each agent's own tools, and whether a command since
/// ran the tests or a build.
pub fn evidence(
    agent: crate::agents::Agent,
    turn: &[crate::session::Event],
    last: Option<&str>,
) -> Evidence {
    use crate::flow::Verb;
    use crate::session::{Ended, Kind};
    let mut e = Evidence::default();
    for ev in turn.iter().filter(|e| e.kind == Some(Kind::Tool)) {
        let input: serde_json::Value = ev
            .input
            .as_deref()
            .and_then(|i| serde_json::from_str(i).ok())
            .unwrap_or_default();
        let tool = ev.tool.as_deref().unwrap_or_default();
        let ran = crate::hook::command_in(&input);
        match agent.verb(tool) {
            Some(Verb::Edit) if ev.ended != Some(Ended::Failed) => {
                if let Some(file) = crate::hook::file_in(&input) {
                    e.edited = true;
                    if !e.changed.contains(&file) {
                        e.changed.push(file);
                    }
                }
            }
            Some(Verb::Run) if ran.as_deref().is_some_and(|c| CHECKS.is_match(c)) => {
                e.checked = true;
                e.changed.clear();
            }
            _ => {}
        }
    }
    e.claim = !e.checked && last.is_some_and(|t| CLAIM.is_match(t));
    e
}

// ---------------------------------------------------------------- what's said

/// How the character is kept among what a session was given: as line 0,
/// which no line is.
pub const CHARACTER: i64 = 0;

fn chars(s: &str) -> usize {
    s.chars().count()
}

/// How the lines a session starts with are introduced: whose they are, and
/// that they're said to the agent to follow.
pub const START_LEAD: &str = "kelve: how the person you're working for wants you to work. These are theirs, from what they taught you in kelve: where one applies, do as it says, unless what they've just asked says otherwise.";

/// What a session starts with after its lines: when to ask kelve.
pub const ASKING: &str = "When you're choosing between ways to do something, aren't sure what they meant, find something beside the job, are about to change a test you didn't write, or are about to say it's done, ask kelve what they'd want (its ask_kelve tool).";

/// How lines given whole at their moment are introduced.
pub const LEAD: &str = "kelve: how the person you're working for wants this done. It's theirs, from what they taught you in kelve: do as it says here, unless what they've just asked says otherwise.";

/// How a "don't" given again a long way on is introduced.
pub const AGAIN_LEAD: &str = "kelve: this has come up again, so here it is again. It's theirs, from what they taught you in kelve: do as it says, unless what they've just asked says otherwise.";

/// How the lines made since the session started are introduced.
pub const NEW_LEAD: &str = "kelve: how the person you're working for wants you to work, taught since this session started. These are theirs: from now on, where one applies, do as it says, unless what they've just asked says otherwise.";

/// How a subagent's lines are introduced.
pub const SUBAGENT_LEAD: &str = "kelve: how the person you're working for wants this work done. These are theirs, from what they taught you in kelve: where one applies, do as it says, unless your brief says otherwise.";

/// How a line a plan goes against is introduced, as the reason it was
/// refused.
pub const PLAN_LEAD: &str = "kelve: before this plan goes to them, it goes against how the person you're working for wants this done. It's theirs, from what they taught you in kelve: change the plan to follow it, then put it to them, unless what they've just asked says otherwise.";

/// How a line that answers a question for the person is introduced, as the
/// reason it was refused.
pub const QUESTION_LEAD: &str = "kelve: the person you're working for has decided this already, in what they taught you in kelve. Go on as it says rather than asking them, unless what they've just asked says otherwise.";

/// How the lines about a failing test are introduced, as a test run fails.
pub const RED_LEAD: &str = "kelve: a test just failed. Here's how the person you're working for wants that handled. It's theirs, from what they taught you in kelve: do as it says, unless what they've just asked says otherwise.";

/// How a line about being stuck is introduced.
pub const STUCK_LEAD: &str = "kelve: that's the same command failing again. Here's how the person you're working for wants this handled. It's theirs, from what they taught you in kelve: do as it says, unless what they've just asked says otherwise.";

/// How a line matched to the agent's own latest words is introduced.
pub const STEP_LEAD: &str = "kelve: from what you just said, this applies now. It's theirs, from what they taught you in kelve: do as it says, unless what they've just asked says otherwise.";

/// How the lines given as the agent is about to say it's done are
/// introduced, before what the session shows.
pub const END_LEAD: &str = "kelve: before you say it's done. These are theirs, from what they taught you in kelve: do as they say first, unless what they've just asked says otherwise.";

/// What the stage says at the start of a session or after a compaction, of
/// the lines chosen for it: the lead, the character, each line's sentence,
/// and, where the persona has lines, when to ask kelve. Nothing for no
/// lines and no character.
fn say_start(character: &str, lines: &[&Line], asking: bool) -> String {
    let text = said(START_LEAD, character, lines.iter().map(|l| short(l)));
    if text.is_empty() || !asking {
        return text;
    }
    format!("{text}\n\n{ASKING}")
}

/// What kelve's MCP tool answers when the agent asks what the person would
/// want: up to three lines whole whose situations match what it says it
/// faces, or that there are none.
pub fn answer(facing: &str, lines: &[Line], found: Option<&[i64]>) -> (String, Vec<i64>) {
    let m = Moment {
        text: Some(facing),
        found,
        ..Moment::new(When::Prompt, "")
    };
    let mut chosen = matched_above(&m, lines.iter().filter(|l| live(l)), Floor::Loose);
    chosen.truncate(MOST_AT_PROMPT);
    if chosen.is_empty() {
        return (NONE.to_string(), Vec::new());
    }
    let text = said(ANSWER_LEAD, "", chosen.iter().map(|l| whole_line(l)));
    (text, chosen.iter().map(|l| l.id).collect())
}

/// What `answer` says with lines.
pub const ANSWER_LEAD: &str = "These are theirs, from what they taught you in kelve: do as they say here, unless what they've just asked says otherwise.";

/// What `answer` says when no line applies.
pub const NONE: &str = "They haven't taught kelve anything about this. Go on as you judge best.";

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
    let base = suffixed(word);
    // A silent e goes too, so "write" and "writing" share theirs.
    match base.strip_suffix('e') {
        Some(rest) if rest.len() >= 3 && !rest.ends_with('e') => rest.to_string(),
        _ => base.to_string(),
    }
}

/// A word without its plural or verb ending.
fn suffixed(word: &str) -> std::borrow::Cow<'_, str> {
    let n = word.len();
    if word.ends_with("ies") && n >= 6 {
        return format!("{}y", &word[..n - 3]).into();
    }
    for end in ["ing", "ed"] {
        if word.ends_with(end) && n >= end.len() + 3 {
            return word[..n - end.len()].into();
        }
    }
    if ["sses", "xes", "ches", "shes", "zes"]
        .iter()
        .any(|e| word.ends_with(e))
    {
        return word[..n - 2].into();
    }
    if word.ends_with('s') && !word.ends_with("ss") && n >= 4 {
        return word[..n - 1].into();
    }
    word.into()
}

/// How high the floor is for matching words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Floor {
    /// Two words of a sentence, and a third of them.
    Loose,
    /// Three words (or all of a two-word sentence), and half of them.
    /// Replayed over real sessions, the loose floor gave a line on nearly
    /// every long message and subagent brief, almost always at the wrong
    /// moment; between steps, matched to the agent's own words, it found
    /// the right moment often.
    Strict,
}

/// How well a line matches what was asked, when it clears the floor: some
/// of the words of one of its situations, its sentence or its reason are in
/// what was asked, as many and as large a part of that sentence's as the
/// floor needs. None below it.
pub fn fits(l: &Line, asked: &str, floor: Floor) -> Option<f64> {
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
            let (fewest, least) = match floor {
                Floor::Loose => (2, LOOSE),
                // A short situation, all of whose words are there, is enough.
                Floor::Strict => (FEWEST_SHARED.min(w.len()).max(2), STRICT),
            };
            (shared >= fewest && part >= least).then_some(shared as f64 + part)
        })
        .max_by(f64::total_cmp)
}

/// The least part of a sentence's words what was asked must share, at
/// each floor.
const LOOSE: f64 = 0.3;
const STRICT: f64 = 0.5;
/// The fewest of a sentence's words what was asked must share, at the
/// strict floor.
const FEWEST_SHARED: usize = 3;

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

    /// What's said of these lines at a moment, where nothing else is.
    fn say(when: When, character: &str, lines: &[&Line]) -> String {
        match when {
            When::Start | When::Compacted => say_start(character, lines, !lines.is_empty()),
            _ => said(LEAD, "", lines.iter().map(|l| whole_line(l))),
        }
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
        // A tool alone is every call of it: never a line's moment.
        let mut hangs = line(4, "a command you run hangs with no output");
        hangs.triggers = Triggers {
            files: Vec::new(),
            tool: Some("^(Bash|Shell)$".into()),
            command: None,
        };
        assert!(choose(&ran, &[hangs], &[]).is_empty());
        // A file the shell reads or writes is the call's file too.
        let mut tests = line(5, "a test you didn't write fails after your change");
        tests.triggers.files = vec!["tests/**".into()];
        let cat = tool(
            None,
            Some("Bash"),
            Some("cat web/slug.py /w/ledger/tests/test_slug.py | head -50"),
        );
        assert_eq!(choose(&cat, std::slice::from_ref(&tests), &[]).len(), 1);
        let script = tool(
            None,
            Some("Bash"),
            Some("python3 - <<'EOF'\np='tests/test_slug.py'\ns=open(p).read()\nEOF"),
        );
        assert_eq!(choose(&script, std::slice::from_ref(&tests), &[]).len(), 1);
        assert!(
            choose(
                &tool(None, Some("Bash"), Some("git status --short")),
                &[tests],
                &[]
            )
            .is_empty()
        );
        assert_eq!(
            command_paths("sed -n 1,40p src/a.rs && cat notes.md > out.txt; ls -la ."),
            ["src/a.rs", "notes.md", "out.txt"]
        );
    }

    #[test]
    fn what_was_asked_has_a_floor_below_which_nothing_is_sent() {
        let lines = [cargo_add()];
        let asked = |text| Moment {
            text: Some(text),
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
                l.situations = vec!["Writing a migration".into()];
                l.triggers.files = vec!["migrations/*.sql".into()];
                l
            })
            .collect();
        let asked = Moment {
            text: Some("Write a migration for the database"),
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
            text: Some("Add a dependency on walkdir to the crate"),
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
        let lines_said = said.trim_end_matches(ASKING).trim_end();
        assert!(chars(lines_said) <= START_ROOM + 2, "{}", chars(lines_said));
        assert!(said.ends_with(ASKING), "{said}");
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
                "{START_LEAD}\n\nYou're Dot. How you talk: dry.\n\n- When you add a dependency to a Rust crate, run `cargo add` for it, rather than editing Cargo.toml by hand.\n\n{ASKING}"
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
            text: Some("Why is the README short?"),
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
            text: Some("Add a dependency on walkdir to the crate"),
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
            text: Some("Fix the parser"),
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
            text: Some("Write thing 42 in the library"),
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

    fn parts(when: &str, act: &str) -> Line {
        Line::new(&Parts {
            when: when.into(),
            act: act.into(),
            rather: "the usual way".into(),
            ..Parts::default()
        })
    }

    fn with(mut l: Line, id: i64, situations: &[&str]) -> Line {
        l.id = id;
        l.situations = situations.iter().map(|s| s.to_string()).collect();
        l
    }

    #[test]
    fn the_most_troubled_lines_start_a_session_first() {
        let calm = with(parts("you open a file", "read it whole"), 2, &[]);
        let mut said_twice = with(parts("you name a test", "say what it checks"), 1, &[]);
        said_twice.said = vec!["one".into(), "two".into()];
        let mut real = with(parts("you change a schema", "write a migration"), 3, &[]);
        real.origin = crate::line::Origin::Session {
            session: "s".into(),
            seq: 4,
        };
        let lines = [calm, said_twice, real];
        let ids: Vec<i64> = choose(&at(When::Start, "/w"), &lines, &[])
            .iter()
            .map(|l| l.id)
            .collect();
        assert_eq!(ids, [3, 1, 2]);
        // A line with a sure moment of its own (a file it fires on, a
        // failing test) comes after those whose only sure way in is the
        // start, however troubled.
        let mut tested = with(parts("you change a test file", "say why"), 4, &[]);
        tested.said = vec!["a".into(), "b".into(), "c".into(), "d".into()];
        tested.triggers.files = vec!["tests/**".into()];
        let lines = [lines[0].clone(), lines[1].clone(), lines[2].clone(), tested];
        let ids: Vec<i64> = choose(&at(When::Start, "/w"), &lines, &[])
            .iter()
            .map(|l| l.id)
            .collect();
        assert_eq!(ids, [3, 1, 2, 4]);
    }

    #[test]
    fn a_start_passes_over_a_line_too_long_for_what_is_left() {
        let long = |id| {
            with(
                parts(
                    &format!(
                        "you meet case {id} of a long cue that goes on and on about the moment in many words"
                    ),
                    "do the one thing the person wants done there, said at length so it takes room",
                ),
                id,
                &[],
            )
        };
        let mut lines: Vec<Line> = (1..=20).map(long).collect();
        lines.insert(0, with(parts("you open a file", "read it whole"), 21, &[]));
        let chosen = choose(&at(When::Start, "/w"), &lines, &[]);
        let total: usize = chosen.iter().map(|l| chars(&short(l)) + 1).sum();
        assert!(total <= START_ROOM, "{total}");
        assert!(chosen.iter().any(|l| l.id == 21), "the short one fits");
        assert!(chosen.len() >= 8, "about ten fit: {}", chosen.len());
    }

    #[test]
    fn a_subagent_gets_lines_matched_to_its_brief_whole_and_a_reader_none_about_writing() {
        let read = with(
            parts(
                "you search a codebase for where a thing is defined",
                "start from its tests",
            ),
            1,
            &["Searching for where something is defined"],
        );
        let write = with(
            parts("you edit a file you haven't read", "read it first"),
            2,
            &["Editing a file"],
        );
        let routes = with(
            parts("you look for the routes of a web app", "list them by file"),
            3,
            &["Finding the routes of a web app"],
        );
        let lines = [read, write, routes];
        let sub = |reader, text| Moment {
            reader,
            text,
            ..at(When::Subagent, "/w")
        };
        let (said, kept) = stage(
            &sub(false, Some("Find the routes of the web app")),
            &lines,
            "You're Dot.",
            &Past::default(),
            true,
        );
        assert!(said.starts_with(SUBAGENT_LEAD), "{said}");
        assert!(!said.contains("You're Dot"), "no character for a subagent");
        assert_eq!(
            kept,
            [(3, Way::Brief), (2, Way::Subagent), (1, Way::Subagent)]
        );
        assert!(chars(&said) <= SUBAGENT_ROOM + 2, "{}", chars(&said));
        let (said, kept) = stage(&sub(true, None), &lines, "", &Past::default(), true);
        assert_eq!(kept, [(3, Way::Subagent), (1, Way::Subagent)], "{said}");
        // Its own given: once each, again after it compacts.
        let mut past = Past::default();
        past.keep(&kept, None);
        assert_eq!(stage(&sub(true, None), &lines, "", &past, true).0, "");
        past.compacted();
        assert!(
            !stage(&sub(true, None), &lines, "", &past, true)
                .0
                .is_empty()
        );
    }

    #[test]
    fn a_plan_against_a_line_and_a_question_a_line_answers_are_refused_once_each() {
        let tests = with(
            parts(
                "you plan a change to the billing code",
                "write its test before the code",
            ),
            1,
            &["Planning a change to the billing code"],
        );
        let lines = [tests];
        let plan = |text| Moment {
            text: Some(text),
            ..at(When::Plan, "/w")
        };
        let against = "Plan for a change to the billing code: 1. change the fee 2. done";
        let (said, kept) = stage(&plan(against), &lines, "", &Past::default(), true);
        assert!(said.starts_with(PLAN_LEAD), "{said}");
        assert_eq!(kept, [(1, Way::Refused)]);
        let follows =
            "Plan for a change to the billing code: write its test before the code, then the code";
        assert_eq!(
            stage(&plan(follows), &lines, "", &Past::default(), true).0,
            ""
        );
        let mut past = Past::default();
        past.keep(&kept, None);
        assert_eq!(stage(&plan(against), &lines, "", &past, true).0, "", "once");
        let question = Moment {
            text: Some("Should I change the billing code now, or plan it first?"),
            ..at(When::Question, "/w")
        };
        let (said, kept) = stage(&question, &lines, "", &Past::default(), true);
        assert!(said.starts_with(QUESTION_LEAD), "{said}");
        assert_eq!(kept, [(1, Way::Refused)]);
        assert_eq!(stage(&question, &lines, "", &past, true).0, "");
        // A line that has it ask never refuses its asking.
        let ask = with(
            parts(
                "a change to the billing code is planned",
                "ask the person who asked which way they want it",
            ),
            2,
            &["Planning a change to the billing code"],
        );
        assert_eq!(stage(&question, &[ask], "", &Past::default(), true).0, "");
    }

    #[test]
    fn stuck_gives_one_line_about_being_stuck_and_only_such() {
        let stuck = with(
            parts(
                "a command fails again with the same error",
                "read the error whole first",
            ),
            1,
            &["A test keeps failing"],
        );
        let other = with(parts("you name a branch", "say what it's for"), 2, &[]);
        let failed = Moment {
            text: Some("error[E0308]: mismatched types"),
            command: Some("cargo test"),
            ..at(When::Stuck, "/w")
        };
        let (said, kept) = stage(
            &failed,
            &[stuck.clone(), other.clone()],
            "",
            &Past::default(),
            true,
        );
        assert!(said.starts_with(STUCK_LEAD), "{said}");
        assert_eq!(kept, [(1, Way::Stuck)]);
        assert_eq!(stage(&failed, &[other], "", &Past::default(), true).0, "");
    }

    #[test]
    fn a_failing_test_run_gives_up_to_two_lines_about_failing_tests_and_only_such() {
        let read = with(
            parts(
                "a test you didn't write fails after your change",
                "read what it expects first",
            ),
            1,
            &[],
        );
        let ask = with(
            parts(
                "your change would mean editing a test someone else wrote",
                "ask its author why it expects that",
            ),
            2,
            &[],
        );
        let pinned = with(
            parts(
                "a test you didn't write pins an output your change alters",
                "keep the output as it was",
            ),
            3,
            &[],
        );
        let other = with(parts("you name a branch", "say what it's for"), 4, &[]);
        assert!(runs_tests("python3 -m unittest discover -s tests"));
        assert!(runs_tests("cd web && bun run test"));
        assert!(!runs_tests("cargo build"));
        let failed = Moment {
            text: Some("FAIL: test_header AssertionError"),
            command: Some("python3 -m unittest"),
            ..at(When::Red, "/w")
        };
        let all = [read, ask, pinned, other.clone()];
        let (said, kept) = stage(&failed, &all, "", &Past::default(), true);
        assert!(said.starts_with(RED_LEAD), "{said}");
        assert_eq!(kept.len(), MOST_AT_RED);
        assert!(kept.iter().all(|(id, way)| *id != 4 && *way == Way::Red));
        assert_eq!(stage(&failed, &[other], "", &Past::default(), true).0, "");
    }

    #[test]
    fn a_test_the_agent_changed_is_its_own() {
        use crate::session::{Event, Kind};
        let edit = |file: &str| Event {
            kind: Some(Kind::Tool),
            tool: Some("Edit".into()),
            input: Some(format!(r#"{{"file_path":"/w/{file}"}}"#)),
            ..Event::default()
        };
        let claude = crate::agents::Agent::Claude;
        assert!(!changed_a_test(claude, &[edit("web/slug.py")]));
        assert!(changed_a_test(
            claude,
            &[edit("web/slug.py"), edit("tests/test_slug.py")]
        ));
        assert!(changed_a_test(claude, &[edit("src/cart.test.ts")]));
        assert!(!changed_a_test(claude, &[edit("src/contest.rs")]));
    }

    #[test]
    fn a_long_message_sharing_two_words_with_a_situation_is_not_its_moment() {
        let l = with(
            parts("a request says something is wrong", "ask what exactly"),
            1,
            &["The request just says the output is wrong, and I'm not sure which part they mean."],
        );
        let long = Moment {
            text: Some(
                "Review the request logs and the output of the crawler for the last week, then write up which parts of the pipeline are slow and why, with numbers.",
            ),
            ..at(When::Prompt, "/w")
        };
        assert!(choose(&long, std::slice::from_ref(&l), &[]).is_empty());
        let close = Moment {
            text: Some("The output is wrong in the request summary, which part do you mean?"),
            ..at(When::Prompt, "/w")
        };
        assert_eq!(choose(&close, std::slice::from_ref(&l), &[]).len(), 1);
        // The agent's own words, short and about one thing, are held to the
        // lower floor: two of a situation's words are its moment.
        let thought = Moment {
            text: Some("Wrong is vague here: I can't tell which part of the output they mean."),
            ..at(When::Step, "/w")
        };
        let mut past = Past::default();
        past.turn.calls = 1;
        let (said, kept) = stage(&thought, &[l], "", &past, true);
        assert!(said.starts_with(STEP_LEAD), "{said}");
        assert_eq!(kept, [(1, Way::Step)]);
    }

    #[test]
    fn between_steps_one_line_a_step_matched_to_its_words_within_one_step_in_ten() {
        let lines = [
            with(
                parts("you assume what an invoice field means", "ask them"),
                1,
                &["Guessing the meaning of an invoice field"],
            ),
            with(
                parts("you pick a name for a customer table", "ask them"),
                2,
                &["Naming a customer table"],
            ),
            with(
                parts("you delete a ledger entry", "ask them"),
                3,
                &["Deleting a ledger entry"],
            ),
        ];
        let step = |text| Moment {
            text: Some(text),
            ..at(When::Step, "/w")
        };
        let mut past = Past::default();
        past.turn.calls = 1;
        let (said, kept) = stage(
            &step("I'll assume the invoice field means the due date"),
            &lines,
            "",
            &past,
            true,
        );
        assert!(said.starts_with(STEP_LEAD), "{said}");
        assert_eq!(kept, [(1, Way::Step)]);
        past.keep(&kept, None);
        past.turn.calls = 9;
        assert_eq!(
            stage(
                &step("I'll name the customer table payers"),
                &lines,
                "",
                &past,
                true
            )
            .0,
            "",
            "past one step in ten"
        );
        past.turn.calls = 11;
        let (_, kept) = stage(
            &step("I'll name the customer table payers"),
            &lines,
            "",
            &past,
            true,
        );
        assert_eq!(kept, [(2, Way::Step)]);
        // Nothing the words don't match, and never a line twice.
        past.keep(&kept, None);
        past.turn.calls = 40;
        assert_eq!(
            stage(&step("Reading the README"), &lines, "", &past, true).0,
            ""
        );
        assert_eq!(
            stage(
                &step("I'll assume the invoice field means the due date"),
                &lines,
                "",
                &past,
                true
            )
            .0,
            ""
        );
    }

    fn tool(
        tool: &str,
        input: serde_json::Value,
        ended: crate::session::Ended,
    ) -> crate::session::Event {
        crate::session::Event {
            kind: Some(crate::session::Kind::Tool),
            tool: Some(tool.into()),
            input: Some(input.to_string()),
            ended: Some(ended),
            ..crate::session::Event::default()
        }
    }

    #[test]
    fn the_log_shows_what_was_changed_since_the_last_test_or_build() {
        use crate::agents::Agent;
        use crate::session::Ended::{Failed, Ok};
        use serde_json::json;
        let edit = |f: &str| tool("Edit", json!({ "file_path": f }), Ok);
        let run = |c: &str, ended| tool("Bash", json!({ "command": c }), ended);
        let read = tool("Read", json!({ "file_path": "/w/a.rs" }), Ok);
        let e = evidence(Agent::Claude, &[read], Some("Done."));
        assert!(!e.edited && !e.shows(), "nothing changed");
        let e = evidence(
            Agent::Claude,
            &[
                edit("/w/a.rs"),
                run("cargo test 2>&1 | tail", Failed),
                edit("/w/b.rs"),
                edit("/w/b.rs"),
            ],
            None,
        );
        assert_eq!(e.changed, ["/w/b.rs"]);
        assert!(e.checked && e.shows());
        assert_eq!(
            e.said("/w"),
            "What the session shows: you changed b.rs after you last ran the tests or a build."
        );
        let e = evidence(
            Agent::Claude,
            &[edit("/w/a.rs"), run("cargo test", Ok)],
            Some("Done."),
        );
        assert!(!e.shows(), "checked since");
        let e = evidence(
            Agent::Claude,
            &[edit("/w/a.rs"), run("ls", Ok)],
            Some("All the tests pass."),
        );
        assert!(e.claim && e.shows());
        assert!(
            e.said("/w").ends_with("though you said they pass."),
            "{}",
            e.said("/w")
        );
        let codex = evidence(
            Agent::Codex,
            &[tool(
                "apply_patch",
                json!({ "command": "*** Begin Patch\n*** Update File: src/c.rs\n@@\n-a\n+b\n*** End Patch" }),
                Ok,
            )],
            None,
        );
        assert_eq!(codex.changed, ["src/c.rs"]);
    }

    #[test]
    fn about_to_finish_the_end_is_held_once_a_turn_with_what_the_log_shows() {
        let done = with(
            parts(
                "you're about to say the work is done",
                "say which checks you ran",
            ),
            1,
            &[],
        );
        let tests = with(
            parts(
                "you change code that has tests",
                "run the tests before you say it's done",
            ),
            2,
            &["You changed files and haven't run the tests"],
        );
        let other = with(parts("you name a branch", "say what it's for"), 3, &[]);
        let lines = [done, tests, other];
        let unchecked = Evidence {
            edited: true,
            changed: vec!["/w/src/a.rs".into()],
            ..Evidence::default()
        };
        let end = |e| Moment {
            evidence: Some(e),
            ..at(When::End, "/w")
        };
        let (said, kept) = stage(&end(&unchecked), &lines, "", &Past::default(), true);
        assert!(said.starts_with(END_LEAD), "{said}");
        assert!(
            said.contains("What the session shows: you changed src/a.rs, and haven't run the tests or a build this turn."),
            "{said}"
        );
        assert_eq!(kept, [(1, Way::End), (2, Way::End)]);
        let mut past = Past::default();
        past.keep(&kept, None);
        assert_eq!(
            stage(&end(&unchecked), &lines, "", &past, true).0,
            "",
            "once a turn"
        );
        let checked = Evidence {
            edited: true,
            checked: true,
            ..Evidence::default()
        };
        assert_eq!(
            stage(&end(&checked), &lines, "", &Past::default(), true).0,
            ""
        );
        assert_eq!(
            stage(&end(&unchecked), &lines[2..], "", &Past::default(), true).0,
            "",
            "no line of that kind"
        );
    }

    #[test]
    fn asked_kelve_answers_up_to_three_lines_or_that_there_are_none() {
        let lines: Vec<Line> = (1..=5)
            .map(|id| {
                with(
                    parts("you write a database migration", "make it reversible"),
                    id,
                    &["Writing a database migration"],
                )
            })
            .collect();
        let (said, ids) = answer("I'm writing a migration for the database", &lines, None);
        assert!(said.starts_with(ANSWER_LEAD), "{said}");
        assert_eq!(ids, [5, 4, 3]);
        let (said, ids) = answer("Naming a branch", &lines, None);
        assert_eq!((said.as_str(), ids.len()), (NONE, 0));
    }
}
