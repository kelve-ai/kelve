//! The persona as the agent is given it: its lines (`core::line`), and
//! its character (`core::character`), chosen and staged at each of the
//! hook's moments (`stage`, `docs/pipeline.md`): as a session starts and
//! after it compacts, as a helper starts, at the person's message, at a
//! tool, at a plan or a question, between steps, as the agent is about to
//! say it's done, and when it asks (`answer`).
//!
//! What an event is in kelve's vocabulary of moments (`core::moments`) is
//! worked out before the stage is set: the lines compiled to one of those
//! moments are given there, the most specific first (the fixed check, in
//! code). Where the moment has words (the person's message, a helper's
//! brief, a plan, a question, the agent's words between steps), the lines
//! they read like, by meaning (`core::matching`), are given too, two at
//! most, under a lead that lets the agent judge: it acts on one only where
//! its "When" holds. Three lines a moment at most, and nothing when nothing
//! applies.
//!
//! A line comes back whenever its cue holds, but not within ten of that
//! agent's tool calls of when it last had it, unless its cue is a new event
//! (a test that fails anew, a helper handed work, the turn's end); whole the
//! first time since the agent last compacted, short after. The character's
//! core is said as a session or a helper starts; a line in its voice, or a
//! key's line at its moment, at the person's message and with a hold at the
//! turn's end; never more than one a moment, never in a line's place, never
//! at a tool step but a test failing on what the agent said worked.
//! Everything is said under kelve's leads, which say whose the lines are.
//! The person's sessions stage through here (`server::persona`). No IO,
//! and nothing panics on bad input.

use crate::character::Spoken;
use crate::line::{self, Line, State, render};
use crate::matching::{Found, MOST_FOUND, Owner};
use crate::moments::Moment;

fn live(l: &Line) -> bool {
    l.state == State::Active && !l.sentence.trim().is_empty()
}

/// Whether a line is found only by the words of what's said: it has no
/// moment kelve can tell of its own.
fn by_words(l: &Line) -> bool {
    l.moments.is_empty()
}

// ---------------------------------------------------------------- the stage

/// Where in the agent's work the stage speaks, as the hook's event is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// The session starts.
    Start,
    /// The agent compacted its conversation: what it was given is gone.
    Compacted,
    /// A helper starts, with what it was handed when that's known.
    Subagent,
    /// The person sent a message.
    Prompt,
    /// The agent is about to use a tool, or hand a helper work, where it
    /// takes text then; else it just did. Or a call failed, or a helper
    /// reported back.
    Tool,
    /// The agent puts a plan to the person.
    Plan,
    /// The agent asks the person a question.
    Question,
    /// The agent is about to change its first file, and its call can be
    /// refused.
    FirstChange,
    /// A step is done, and the agent's latest words are in reach.
    Step,
    /// The agent is about to say it's done: its turn ends, a helper hands
    /// back, or a task is marked done.
    End,
}

/// A moment in the agent's work, as the stage reads it.
#[derive(Clone, Copy, Debug)]
pub struct Now<'a> {
    pub when: When,
    /// What it is in kelve's vocabulary (`moments::at`), the most specific
    /// first: none for an event that's no moment for a line.
    pub moments: &'a [Moment],
    /// Its words: the plan or the question, which a line is held against.
    pub text: Option<&'a str>,
    /// The lines and keys of the character its words read like, the
    /// closest first, each above its floor (`matching::find`).
    pub found: &'a [Found<Owner>],
    /// At a helper's start: it only reads and searches.
    pub reader: bool,
    /// It's a helper's, not the agent's own.
    pub helper: bool,
    /// A test failed on something the agent said worked (`claimed`).
    pub claimed: bool,
    /// About to say it's done: what the session log shows of the turn.
    pub evidence: Option<&'a Evidence>,
    /// The folder it works in: its repository's root, where it's in one.
    pub root: &'a str,
}

impl<'a> Now<'a> {
    /// A moment in the folder at `root`, with nothing else known.
    pub fn new(when: When, root: &'a str) -> Now<'a> {
        Now {
            when,
            moments: &[],
            text: None,
            found: &[],
            reader: false,
            helper: false,
            claimed: false,
            evidence: None,
            root,
        }
    }
}

/// How something was given: a line as one line in what a session or a
/// helper starts with (`Listed`), whole at its moment, or short there; or
/// the character's core, a line in its voice, or a key's line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    Listed,
    Whole,
    Short,
    /// Whole, as the reason the agent's first change was refused: once a
    /// line a session.
    Refused,
    Core,
    Voice,
    /// A key with a moment of its own, by its name (`character::KEYS_AT`).
    Key(&'static str),
}

impl Form {
    /// As it's kept with what was given (`given`): `whole`, `key/when_praised`.
    pub fn name(self) -> String {
        match self {
            Form::Listed => "listed".into(),
            Form::Whole => "whole".into(),
            Form::Short => "short".into(),
            Form::Refused => "refused".into(),
            Form::Core => "core".into(),
            Form::Voice => "voice".into(),
            Form::Key(k) => format!("key/{k}"),
        }
    }

    pub fn parse(name: &str) -> Option<Form> {
        Some(match name {
            "listed" => Form::Listed,
            "whole" => Form::Whole,
            "short" => Form::Short,
            "refused" => Form::Refused,
            "core" => Form::Core,
            "voice" => Form::Voice,
            other => {
                let key = other.strip_prefix("key/")?;
                Form::Key(crate::character::KEYS_AT.iter().find(|k| k.key == key)?.key)
            }
        })
    }

    /// Whether it's the character's, not a line's.
    pub fn character(self) -> bool {
        matches!(self, Form::Core | Form::Voice | Form::Key(_))
    }

    /// Whether a line was given at its moment, whole or short: what its
    /// cool-down counts from.
    fn at_its_moment(self) -> bool {
        matches!(self, Form::Whole | Form::Short | Form::Refused)
    }
}

/// One thing given at a moment: a line, or the character (`CHARACTER`),
/// at which moment of the vocabulary, and how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gift {
    pub line: i64,
    pub moment: Moment,
    pub form: Form,
}

/// Something an agent was given: at which of its tool calls, and whether
/// since its last compaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Had {
    pub line: i64,
    pub moment: Moment,
    pub form: Form,
    /// How many tool calls the agent had made when it was given.
    pub calls: i64,
    /// The tool call it was given at, when the agent's event named it.
    pub call: Option<String>,
    /// Given since the agent's last compaction.
    pub fresh: bool,
}

/// The turn going on, as the stage reads it: the agent's own, from the
/// person's last message, or a helper's, from its start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turn {
    /// The tool calls the agent made in it.
    pub calls: i64,
    /// The lines it was given between steps in it.
    pub steps: i64,
    /// Whether its end was held already.
    pub held: bool,
}

/// What one agent of a session, or one helper, has had of the persona, as
/// the stage reads it: each thing given, in order; how many tool calls it
/// has made, from the session log; when the session started, so a line
/// made since is new to it; its turn; and the lines the session's plans
/// and questions were refused with. The person's sessions keep it in the
/// store.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Past {
    pub had: Vec<Had>,
    pub calls: i64,
    /// When the session started, in milliseconds, when that's known.
    pub since: Option<i64>,
    pub turn: Turn,
    pub refused: Vec<i64>,
}

impl Past {
    /// It compacted its conversation: what it was given is forgotten, and
    /// still counted.
    pub fn compacted(&mut self) {
        for h in &mut self.had {
            h.fresh = false;
        }
    }

    /// Keeps what a moment gave it, at the call it was given at.
    pub fn keep(&mut self, gave: &[Gift], call: Option<&str>) {
        for g in gave {
            self.had.push(Had {
                line: g.line,
                moment: g.moment,
                form: g.form,
                calls: self.calls,
                call: call.map(str::to_string),
                fresh: true,
            });
            match g.moment {
                Moment::BetweenSteps if g.line != CHARACTER => self.turn.steps += 1,
                Moment::AboutToFinish => self.turn.held = true,
                Moment::Plan | Moment::Question => self.refused.push(g.line),
                _ if g.form == Form::Refused => self.refused.push(g.line),
                _ => {}
            }
        }
    }

    fn fresh(&self, line: i64) -> impl Iterator<Item = &Had> {
        self.had.iter().filter(move |h| h.fresh && h.line == line)
    }

    /// Whether it has had a line whole since it last compacted.
    fn had_whole(&self, line: i64) -> bool {
        self.fresh(line)
            .any(|h| matches!(h.form, Form::Whole | Form::Refused))
    }

    /// Whether it had a line at a moment in the turn going on.
    fn had_this_turn(&self, line: i64, moment: Moment) -> bool {
        let began = self.calls - self.turn.calls;
        self.fresh(line)
            .any(|h| h.moment == moment && h.calls >= began)
    }

    /// Whether it has had a line in any form since it last compacted.
    fn had_any(&self, line: i64) -> bool {
        self.fresh(line).next().is_some()
    }

    /// Whether a line is cooling down: it had it at its moment fewer than
    /// `COOL_DOWN` of its tool calls ago, since it last compacted.
    fn cooling(&self, line: i64) -> bool {
        self.fresh(line)
            .filter(|h| h.form.at_its_moment())
            .map(|h| h.calls)
            .max()
            .is_some_and(|last| self.calls - last < COOL_DOWN)
    }

    /// Whether it has had what a session (or a helper) starts with since
    /// it last compacted.
    fn started(&self) -> bool {
        self.had
            .iter()
            .any(|h| h.fresh && (h.moment == Moment::SessionStart || h.form == Form::Core))
    }

    /// How many times it was given a piece of the character, so the next
    /// is said with another phrase.
    fn times(&self, form: Form) -> usize {
        self.had.iter().filter(|h| h.form == form).count()
    }
}

/// The most lines given at one moment.
pub const MOST_AT_ONCE: usize = 3;
/// About how much the lines a session starts with may take, in characters:
/// about ten lines of the length `learn` writes them (30 to 40 words).
pub const START_ROOM: usize = 2_000;
/// About how much a helper starts with may take, in characters.
pub const SUBAGENT_ROOM: usize = 800;
/// A line isn't given again within this many of the agent's tool calls of
/// when it last had it at its moment, unless its cue is a new event.
pub const COOL_DOWN: i64 = 10;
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

/// The moments whose lines come ahead of them, at the person's message:
/// told as the agent changes its first file or runs its first command,
/// they'd come with the call that does it, too late to change it (Claude
/// Code reads what a hook adds before a tool beside its result).
const AHEAD: [Moment; 2] = [Moment::BeforeFirstChange, Moment::BeforeFirstRun];

/// The moments the person's message gives lines for ahead of time: the
/// first change of the turn, and the session's first command while it
/// has run none. Only the agent's own, never a helper's.
fn ahead(n: &Now, past: &Past) -> Vec<Moment> {
    if n.when != When::Prompt || n.helper {
        return Vec::new();
    }
    let mut out = vec![Moment::BeforeFirstChange];
    if past.calls == 0 {
        out.push(Moment::BeforeFirstRun);
    }
    out
}

/// Whether a moment is a new event each time it comes, so a line for it
/// is given then however lately it was given: the session starting, the
/// first change or command, a test failing (but the same failure again), a
/// helper handed work or reporting back, the person's message, a plan, a
/// question, the turn's end. A command run again and again, the same error
/// again and the agent's words between steps are not.
fn new_event(m: Moment, now: &[Moment]) -> bool {
    match m {
        Moment::Run(_) | Moment::SameError | Moment::BetweenSteps => false,
        Moment::TestFails { .. } => !now.contains(&Moment::SameError),
        _ => true,
    }
}

/// The lines compiled to the moment, the most specific first, then the
/// most troubled and the newest, each with the moment of the event it's
/// given at; none cooling down, unless its moment is a new event.
/// `MOST_AT_ONCE` at most.
fn fixed<'r>(n: &Now, lines: &'r [Line], past: &Past) -> Vec<(&'r Line, Moment)> {
    let now: Vec<Moment> = n.moments.iter().copied().chain(ahead(n, past)).collect();
    let mut found: Vec<(u8, &Line, Moment)> = lines
        .iter()
        .filter(|l| live(l))
        .filter_map(|l| {
            let (spec, at) = l
                .moments
                .iter()
                .flat_map(|own| {
                    now.iter()
                        .filter(move |now| own.covers(**now))
                        .map(move |now| (own.specificity(), *now))
                })
                .max_by_key(|(s, _)| *s)?;
            // A first change or command whose lines came ahead, at the
            // person's message: not again as it comes.
            let came_ahead =
                AHEAD.contains(&at) && n.when != When::Prompt && past.had_this_turn(l.id, at);
            // Ahead, at a message, it cools down like any line: a short
            // exchange of messages doesn't hear it each time. If it isn't
            // given ahead, it comes with the first change itself.
            let goes_ahead = AHEAD.contains(&at) && n.when == When::Prompt;
            let event = new_event(at, &now) && !goes_ahead;
            (!came_ahead && (event || !past.cooling(l.id))).then_some((spec, l, at))
        })
        .collect();
    found.sort_by(|(a, x, _), (b, y, _)| {
        b.cmp(a)
            .then(trouble(y).cmp(&trouble(x)))
            .then(y.id.cmp(&x.id))
    });
    found.truncate(MOST_AT_ONCE);
    found.into_iter().map(|(_, l, at)| (l, at)).collect()
}

/// The lines the moment's words read like (`Now::found`): the two closest
/// live ones that `fits` lets through; then of those, the ones not given at
/// this moment already (`taken`) nor cooling down, `most` at most.
fn matched<'r>(
    n: &Now,
    lines: &'r [Line],
    past: &Past,
    taken: &[i64],
    fits: impl Fn(&Line) -> bool,
    most: usize,
) -> Vec<&'r Line> {
    n.found
        .iter()
        .filter_map(|f| match f.owner {
            Owner::Line(id) => lines.iter().find(|l| l.id == id && live(l) && fits(l)),
            Owner::Character(_) => None,
        })
        .take(MOST_FOUND)
        .filter(|l| !taken.contains(&l.id) && !past.cooling(l.id))
        .take(most)
        .collect()
}

/// How a line is given at its moment: whole, unless the agent has had it
/// whole since it last compacted.
fn form_of(l: &Line, past: &Past) -> Form {
    if past.had_whole(l.id) {
        Form::Short
    } else {
        Form::Whole
    }
}

/// A line as it's said at its moment, in its form.
fn at_moment(l: &Line, form: Form) -> String {
    let f = if form == Form::Short {
        line::Form::Short
    } else {
        line::Form::Moment
    };
    format!("- {}", render(l, f))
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
            let n = chars(&listed(l)) + 1;
            let fits = n <= room;
            if fits {
                room -= n;
            }
            fits
        })
        .collect()
}

/// What the stage gives at a moment: what to say, and each thing given, to
/// keep. Nothing when nothing applies. It advises: only at a plan or a
/// question is what it says the reason a call is refused, and only as the
/// agent is about to say it's done does it keep a turn going.
///
/// `character` is the character as it's given; `starts` says whether the
/// agent takes text as its session (or the helper) starts: where it
/// doesn't, the first moment that gives anything gives what a start would.
pub fn stage(
    n: &Now,
    lines: &[Line],
    character: &Spoken,
    past: &Past,
    starts: bool,
) -> (String, Vec<Gift>) {
    match n.when {
        When::Start | When::Compacted => {
            let (text, gave) = start(lines, character, past, START_ROOM, START_LEAD, false);
            (with_asking(text, lines), gave)
        }
        When::Subagent => subagent(n, lines, character, past),
        When::Plan | When::Question => refusal(n, lines, past),
        When::FirstChange => match first_change(n, lines, past) {
            Some(refused) => refused,
            None => as_it_applies(
                &Now {
                    when: When::Tool,
                    ..*n
                },
                lines,
                character,
                past,
                starts,
            ),
        },
        When::End => end(n, lines, character, past),
        When::Prompt | When::Tool | When::Step => as_it_applies(n, lines, character, past, starts),
    }
}

/// What a session, or a helper, starts with: the lines compiled to a
/// session's start, whole; the character's core; and the lines found only
/// by words, one line each, the most troubled first, those not had since
/// the last compaction, while they fit in `room`. For a helper that only
/// reads (`reader`), none about writing, changing or running.
fn start(
    lines: &[Line],
    character: &Spoken,
    past: &Past,
    room: usize,
    lead: &str,
    reader: bool,
) -> (String, Vec<Gift>) {
    let fits_kind = |l: &&Line| !(reader && writes(l));
    let now = [Moment::SessionStart];
    let at_start = Now {
        moments: &now,
        ..Now::new(When::Start, "")
    };
    let whole: Vec<&Line> = fixed(&at_start, lines, past)
        .into_iter()
        .map(|(l, _)| l)
        .filter(fits_kind)
        .collect();
    let used: usize = whole
        .iter()
        .map(|l| chars(&at_moment(l, Form::Whole)) + 1)
        .sum::<usize>()
        + chars(&character.core);
    let words: Vec<&Line> = lines
        .iter()
        .filter(|l| live(l) && by_words(l) && !past.had_any(l.id))
        .filter(fits_kind)
        .collect();
    let listed_ones = fitting(troubled(words), room.saturating_sub(used), lead);
    let text = said(
        lead,
        &character.core,
        whole
            .iter()
            .map(|l| at_moment(l, Form::Whole))
            .chain(listed_ones.iter().map(|l| listed(l))),
    );
    if text.is_empty() {
        return (text, Vec::new());
    }
    let mut gave = Vec::new();
    if !character.core.is_empty() {
        gave.push(Gift {
            line: CHARACTER,
            moment: Moment::SessionStart,
            form: Form::Core,
        });
    }
    let at = |l: &&Line, form| Gift {
        line: l.id,
        moment: Moment::SessionStart,
        form,
    };
    gave.extend(whole.iter().map(|l| at(l, Form::Whole)));
    gave.extend(listed_ones.iter().map(|l| at(l, Form::Listed)));
    (text, gave)
}

/// What's said at a start, with when to ask kelve where the persona has
/// lines.
fn with_asking(text: String, lines: &[Line]) -> String {
    if text.is_empty() || !lines.iter().any(live) {
        return text;
    }
    format!("{text}\n\n{ASKING}")
}

/// As a helper starts: the character's core (a helper that only reads may
/// write a report); up to two lines its brief reads like, whole; then the
/// lines found only by words, one line each, while they fit in about
/// `SUBAGENT_ROOM`. For one that only reads, none about writing.
fn subagent(n: &Now, lines: &[Line], character: &Spoken, past: &Past) -> (String, Vec<Gift>) {
    let fits_kind = |l: &Line| !(n.reader && writes(l));
    let brief = matched(n, lines, past, &[], fits_kind, MOST_FOUND);
    let used: usize = brief
        .iter()
        .map(|l| chars(&at_moment(l, Form::Whole)) + 1)
        .sum::<usize>()
        + chars(&character.core);
    let words: Vec<&Line> = lines
        .iter()
        .filter(|l| live(l) && by_words(l) && !past.had_any(l.id) && fits_kind(l))
        .filter(|l| !brief.iter().any(|b| b.id == l.id))
        .collect();
    let listed_ones = fitting(
        troubled(words),
        SUBAGENT_ROOM.saturating_sub(used),
        SUBAGENT_LEAD,
    );
    let text = said(
        SUBAGENT_LEAD,
        &character.core,
        brief
            .iter()
            .map(|l| at_moment(l, Form::Whole))
            .chain(listed_ones.iter().map(|l| listed(l))),
    );
    if text.is_empty() {
        return (text, Vec::new());
    }
    let mut gave = Vec::new();
    if !character.core.is_empty() {
        gave.push(Gift {
            line: CHARACTER,
            moment: Moment::HandOff,
            form: Form::Core,
        });
    }
    let at = |l: &&Line, form| Gift {
        line: l.id,
        moment: Moment::HandOff,
        form,
    };
    gave.extend(brief.iter().map(|l| at(l, Form::Whole)));
    gave.extend(listed_ones.iter().map(|l| at(l, Form::Listed)));
    (text, gave)
}

/// At the person's message, at a tool, or between steps: in the order
/// it's said,
///
/// - at the message, the lines found only by words made since the session
///   started, one line each (`new_since`);
/// - where the agent takes nothing as it starts (`starts`), what a start
///   would give, with the first moment that gives anything;
/// - the lines compiled to the moment (`fixed`);
/// - at the message and between steps, up to two lines its words read like
///   (`matched`), within three a moment, and between steps within the
///   turn's allowance (one in `STEPS_PER_LINE` of its tool calls);
/// - one line of the character's (`character_at`).
fn as_it_applies(
    n: &Now,
    lines: &[Line],
    character: &Spoken,
    past: &Past,
    starts: bool,
) -> (String, Vec<Gift>) {
    let fixed = fixed(n, lines, past);
    let taken: Vec<i64> = fixed.iter().map(|(l, _)| l.id).collect();
    let mut room = MOST_AT_ONCE.saturating_sub(fixed.len());
    if n.when == When::Step {
        let allowed = (past.turn.calls + STEPS_PER_LINE - 1) / STEPS_PER_LINE - past.turn.steps;
        room = room.min(usize::try_from(allowed).unwrap_or(0));
    }
    let words_at = match n.when {
        When::Prompt => Some(Moment::Message),
        When::Step => Some(Moment::BetweenSteps),
        _ => None,
    };
    let words = match words_at {
        Some(_) => matched(n, lines, past, &taken, |_| true, room),
        None => Vec::new(),
    };
    let new = if n.when == When::Prompt && starts {
        new_since(lines, past)
    } else {
        Vec::new()
    };
    let (opening, opened) = if !starts && !past.started() {
        let (room, lead) = if n.helper {
            (SUBAGENT_ROOM, SUBAGENT_LEAD)
        } else {
            (START_ROOM, START_LEAD)
        };
        let (text, gave) = start(lines, character, past, room, lead, false);
        (with_asking(text, lines), gave)
    } else {
        (String::new(), Vec::new())
    };
    let piece = character_at(n, character, past);

    let mut gave: Vec<Gift> = Vec::new();
    gave.extend(new.iter().map(|l| Gift {
        line: l.id,
        moment: Moment::Message,
        form: Form::Listed,
    }));
    gave.extend(opened);
    let mut fixed_said = Vec::new();
    for (l, at) in &fixed {
        let form = form_of(l, past);
        fixed_said.push(at_moment(l, form));
        gave.push(Gift {
            line: l.id,
            moment: *at,
            form,
        });
    }
    let mut words_said = Vec::new();
    if let Some(at) = words_at {
        for l in &words {
            let form = form_of(l, past);
            words_said.push(at_moment(l, form));
            gave.push(Gift {
                line: l.id,
                moment: at,
                form,
            });
        }
    }
    let lead = fixed.first().map_or(LEAD, |(_, at)| lead_for(*at));
    let mut blocks: Vec<String> = [
        said(NEW_LEAD, "", new.iter().map(|l| listed(l))),
        opening,
        said(lead, "", fixed_said.into_iter()),
        said(MAY_LEAD, "", words_said.into_iter()),
    ]
    .into_iter()
    .filter(|t| !t.is_empty())
    .collect();
    if let Some((text, gift)) = piece {
        blocks.push(character_said(&text, blocks.is_empty()));
        gave.push(gift);
    }
    (blocks.join("\n\n"), gave)
}

/// The character's line at a moment, if any, with what's kept of it: at
/// the person's message, the key whose moment the message reads like
/// (`Now::found`: praise, or saying the agent is wrong), else the reminder
/// of its voice; at a test failing on what the agent said worked, how it
/// takes being wrong. Only ever the agent's own, never a helper's, and
/// never at any other tool step.
fn character_at(n: &Now, c: &Spoken, past: &Past) -> Option<(String, Gift)> {
    if n.helper {
        return None;
    }
    let key = |key: &'static str, at: Moment| {
        let form = Form::Key(key);
        c.key(key, past.times(form)).map(|text| {
            (
                text,
                Gift {
                    line: CHARACTER,
                    moment: at,
                    form,
                },
            )
        })
    };
    match n.when {
        When::Prompt => n
            .found
            .iter()
            .find_map(|f| match &f.owner {
                Owner::Character(k) => crate::character::KEYS_AT
                    .iter()
                    .find(|at| at.key == k && at.moments.contains(&Moment::Message))
                    .and_then(|at| key(at.key, Moment::Message)),
                Owner::Line(_) => None,
            })
            .or_else(|| voice(c, past, Moment::Message)),
        When::Tool
            if n.claimed
                && n.moments
                    .iter()
                    .any(|m| matches!(m, Moment::TestFails { .. })) =>
        {
            key("when_wrong", Moment::TestFails { not_mine: false })
        }
        _ => None,
    }
}

/// The reminder of the character's voice, with another phrase each time.
fn voice(c: &Spoken, past: &Past, at: Moment) -> Option<(String, Gift)> {
    c.reminder(past.times(Form::Voice)).map(|text| {
        (
            text,
            Gift {
                line: CHARACTER,
                moment: at,
                form: Form::Voice,
            },
        )
    })
}

/// The character's line, as it's said: on its own, under kelve's name.
fn character_said(text: &str, alone: bool) -> String {
    if alone {
        format!("kelve: {}", line::lower_first(text))
    } else {
        text.to_string()
    }
}

/// The lines found only by words made since the session started that the
/// agent hasn't had at all: one line each, while they fit. Those with a
/// moment of their own come at it.
fn new_since<'r>(lines: &'r [Line], past: &Past) -> Vec<&'r Line> {
    let Some(since) = past.since else {
        return Vec::new();
    };
    let mut out: Vec<&Line> = lines
        .iter()
        .filter(|l| live(l) && by_words(l))
        .filter(|l| l.made > since && !past.had.iter().any(|h| h.line == l.id))
        .collect();
    out.sort_by_key(|x| x.id);
    fitting(out, START_ROOM, NEW_LEAD)
}

/// At a plan or a question for the person: one line, never one the
/// session's plans or questions were refused with before. Those compiled to
/// the moment first, then those its words read like. A plan is refused only
/// with a line it goes against: it doesn't already do what the line says.
/// A question is never refused with a line whose action is to ask or tell
/// the person: that is what the agent is doing.
fn refusal(n: &Now, lines: &[Line], past: &Past) -> (String, Vec<Gift>) {
    let text = n.text.unwrap_or_default();
    let (at, lead) = if n.when == When::Plan {
        (Moment::Plan, PLAN_LEAD)
    } else {
        (Moment::Question, QUESTION_LEAD)
    };
    let fits = |l: &Line| {
        !past.refused.contains(&l.id)
            && if n.when == When::Question {
                !asks(l)
            } else {
                goes_against(l, text)
            }
    };
    // Refused once a session each: no cool-down here.
    let fresh = Past::default();
    let chosen = fixed(n, lines, &fresh)
        .into_iter()
        .map(|(l, _)| l)
        .chain(matched(n, lines, &fresh, &[], fits, MOST_FOUND))
        .find(|l| fits(l));
    let Some(line) = chosen else {
        return (String::new(), Vec::new());
    };
    let said = said(lead, "", std::iter::once(at_moment(line, Form::Whole)));
    (
        said,
        vec![Gift {
            line: line.id,
            moment: at,
            form: Form::Whole,
        }],
    )
}

/// How a line is said as the reason the agent's first change was refused.
pub const FIRST_CHANGE_LEAD: &str = "kelve: before you change anything, a line of the person you work for, who set kelve up for you. Your change wasn't made. If its \"When\" holds, do as it says first, then go on; if it doesn't, make the change again.";

/// The agent's first change, refused once with the person's lines for it
/// that haven't refused one this session: given as it's made, a line
/// about what to do before a change would come too late (its call goes
/// on). None when there are none, and the moment goes on as any tool step.
fn first_change(n: &Now, lines: &[Line], past: &Past) -> Option<(String, Vec<Gift>)> {
    if n.helper {
        return None;
    }
    let chosen: Vec<&Line> = lines
        .iter()
        .filter(|l| live(l) && !past.refused.contains(&l.id))
        .filter(|l| {
            l.moments
                .iter()
                .any(|m| m.covers(Moment::BeforeFirstChange))
        })
        .take(MOST_AT_ONCE)
        .collect();
    if chosen.is_empty() {
        return None;
    }
    let text = said(
        FIRST_CHANGE_LEAD,
        "",
        chosen.iter().map(|l| at_moment(l, Form::Whole)),
    );
    let gave = chosen
        .iter()
        .map(|l| Gift {
            line: l.id,
            moment: Moment::BeforeFirstChange,
            form: Form::Refused,
        })
        .collect();
    Some((text, gave))
}

/// Whether a plan goes against a line: it shares under half the words of
/// what the line has the agent do.
fn goes_against(l: &Line, plan: &str) -> bool {
    let act = words(&l.parts.act);
    let plan = words(plan);
    let shared = act.iter().filter(|w| plan.contains(w)).count();
    shared * 2 < act.len().max(1)
}

/// As the agent is about to say it's done, once a turn, and only where the
/// turn changed something: the lines compiled to that moment; and where the
/// session log shows the changes left unchecked (`Evidence::shows`), with
/// what it shows, lines that read like checking them (`UNCHECKED`, matched
/// by the server); three at most, and nothing with none. With a hold, and
/// only the agent's own, the character's line: a thing it always says,
/// where they filled it, else the reminder of its voice. The character
/// never holds a turn by itself.
fn end(n: &Now, lines: &[Line], character: &Spoken, past: &Past) -> (String, Vec<Gift>) {
    let Some(e) = n.evidence.filter(|e| e.edited) else {
        return (String::new(), Vec::new());
    };
    if past.turn.held {
        return (String::new(), Vec::new());
    }
    let now = [Moment::AboutToFinish];
    let at_end = Now {
        moments: &now,
        ..*n
    };
    let fixed: Vec<&Line> = fixed(&at_end, lines, past)
        .into_iter()
        .map(|(l, _)| l)
        .collect();
    let taken: Vec<i64> = fixed.iter().map(|l| l.id).collect();
    let words = if e.shows() {
        matched(
            n,
            lines,
            past,
            &taken,
            |_| true,
            MOST_AT_ONCE.saturating_sub(fixed.len()),
        )
    } else {
        Vec::new()
    };
    let chosen: Vec<&Line> = fixed.into_iter().chain(words).collect();
    if chosen.is_empty() {
        return (String::new(), Vec::new());
    }
    let forms: Vec<Form> = chosen.iter().map(|l| form_of(l, past)).collect();
    let shows = if e.shows() {
        e.said(n.root)
    } else {
        String::new()
    };
    let mut text = said(
        END_LEAD,
        &shows,
        chosen.iter().zip(&forms).map(|(l, f)| at_moment(l, *f)),
    );
    let mut gave: Vec<Gift> = chosen
        .iter()
        .zip(&forms)
        .map(|(l, f)| Gift {
            line: l.id,
            moment: Moment::AboutToFinish,
            form: *f,
        })
        .collect();
    if !n.helper {
        let always = Form::Key("always_says");
        let piece = character
            .key("always_says", past.times(always))
            .map(|t| {
                (
                    t,
                    Gift {
                        line: CHARACTER,
                        moment: Moment::AboutToFinish,
                        form: always,
                    },
                )
            })
            .or_else(|| voice(character, past, Moment::AboutToFinish));
        if let Some((piece, gift)) = piece {
            text = format!("{text}\n\n{}", crate::redact::redact(&piece));
            gave.push(gift);
        }
    }
    (text, gave)
}

/// What a line about checking work reads like, as the agent is about to
/// say it's done with changes unchecked: what the server matches the
/// person's lines to then.
pub const UNCHECKED: &str = "You changed files and haven't run the tests or the build since: check the work before you say it's done";

static ASKS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(r"(?i)\b(ask\w*|check with|confirm with|tell\w*|say\w*|report\w*|mention\w*)\b")
});
static WRITES: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(
        r"(?i)\b(edit\w*|writ\w*|chang\w*|add\w*|commit\w*|fix\w*|delet\w*|remov\w*|renam\w*|refactor\w*|install\w*|creat\w*|migrat\w*|format\w*|push\w*|patch\w*|implement\w*|depend\w*)\b",
    )
});

/// Whether a line's action is to ask or tell the person something.
fn asks(l: &Line) -> bool {
    ASKS.is_match(&l.parts.act)
}

/// Whether a line is about writing, changing or running: by its cue and
/// its action. A helper that only reads is given none of these.
fn writes(l: &Line) -> bool {
    WRITES.is_match(&l.parts.when) || WRITES.is_match(&l.parts.act)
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

/// The words of a shell command, or of what it printed, that name a file:
/// with a slash or an ending, out of quotes, assignments and redirections,
/// never a flag.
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
static WORKS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::text::re(
        r"(?i)\b((it|this|that|everything) (now )?works|works now|(it's|that's|is now|now) fixed|fixed it)\b",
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
    /// Whether it shows something worth saying: the turn changed something,
    /// and left it unchecked or said it was checked when it wasn't.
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

/// Whether the agent (`by` None) or a helper last said its work works, in
/// the session log before now (`events`, oldest first): its last words, or
/// the last message of a turn of its, say the tests pass, it builds, or it
/// works. A test failing then is a test failing on what it said worked.
pub fn claimed(events: &[crate::session::Event], by: Option<&str>) -> bool {
    use crate::session::Kind;
    events
        .iter()
        .rev()
        .filter(|e| e.by.as_deref() == by)
        .find(|e| matches!(e.kind, Some(Kind::Words | Kind::TurnEnd)))
        .and_then(|e| e.text.as_deref())
        .is_some_and(|t| CLAIM.is_match(t) || WORKS.is_match(t))
}

// ---------------------------------------------------------------- what's said

/// How the character is kept among what a session was given: as line 0,
/// which no line is.
pub const CHARACTER: i64 = 0;

fn chars(s: &str) -> usize {
    s.chars().count()
}

/// How what a session starts with is introduced: whose the lines are, and
/// that they're said to the agent to follow.
pub const START_LEAD: &str = "kelve: how the person you work for, who set kelve up for you, wants you to work, whoever a request comes from. These are theirs, from what they taught you in kelve: where one applies, do as it says, unless what they've just asked says otherwise.";

/// What a session starts with after its lines: when to ask kelve.
pub const ASKING: &str = "When you're choosing between ways to do something, aren't sure what they meant, find something beside the job, are about to change a test you didn't write, or are about to say it's done, ask kelve what they'd want (its ask_kelve tool).";

/// How lines given at their moment are introduced: their moment holds, as
/// kelve can tell in code.
pub const LEAD: &str = "kelve: how the person you work for, who set kelve up for you, wants this done. It's theirs, from what they taught you in kelve: do as it says here, unless what they've just asked says otherwise.";

/// How lines found by the words of what's said are introduced: they may
/// apply, and the agent judges.
pub const MAY_LEAD: &str = "kelve: lines of the person you work for, who set kelve up for you, given because they may apply now. Act on one only where its \"When\" holds; otherwise set it aside.";

/// How the lines made since the session started are introduced.
pub const NEW_LEAD: &str = "kelve: how the person you're working for wants you to work, taught since this session started. These are theirs: from now on, where one applies, do as it says, unless what they've just asked says otherwise.";

/// How a helper's lines are introduced, as it starts.
pub const SUBAGENT_LEAD: &str = "kelve: how the person you're working for wants this work done. These are theirs, from what they taught you in kelve: where one applies, do as it says, unless your brief says otherwise.";

/// How the lines for handing a helper work are introduced.
pub const HAND_LEAD: &str = "kelve: you're handing work to a helper. Here's how the person you're working for wants that done. It's theirs, from what they taught you in kelve: do as it says, unless what they've just asked says otherwise.";

/// How the lines for a helper's report are introduced.
pub const BACK_LEAD: &str = "kelve: a helper has reported back. Here's how the person you're working for wants that handled. It's theirs, from what they taught you in kelve: do as it says, unless what they've just asked says otherwise.";

/// How a line for a plan is introduced, as the reason it was refused.
pub const PLAN_LEAD: &str = "kelve: before this plan goes to them, a line of the person you're working for that may apply to it. If its \"When\" holds, change the plan to follow it, then put it to them; if it doesn't, put the plan to them as it is.";

/// How a line for a question to the person is introduced, as the reason it
/// was refused.
pub const QUESTION_LEAD: &str = "kelve: before this question goes to them, a line of the person you're working for that may answer it. If its \"When\" holds, go on as it says rather than asking them; if it doesn't, ask them as you were.";

/// How the lines for a failing test are introduced, as a test run fails.
pub const RED_LEAD: &str = "kelve: a test just failed. Here's how the person you're working for wants that handled. It's theirs, from what they taught you in kelve: do as it says, unless what they've just asked says otherwise.";

/// How the lines for the same error again are introduced.
pub const STUCK_LEAD: &str = "kelve: that's the same command failing again. Here's how the person you're working for wants this handled. It's theirs, from what they taught you in kelve: do as it says, unless what they've just asked says otherwise.";

/// How the lines given as the agent is about to say it's done are
/// introduced, before what the session shows.
pub const END_LEAD: &str = "kelve: before you say it's done. These are theirs, from what they taught you in kelve: do as they say first, unless what they've just asked says otherwise.";

/// The lead for lines compiled to a moment, by the moment.
fn lead_for(m: Moment) -> &'static str {
    match m {
        Moment::TestFails { .. } => RED_LEAD,
        Moment::SameError => STUCK_LEAD,
        Moment::AboutToFinish => END_LEAD,
        Moment::HandOff => HAND_LEAD,
        Moment::ReportBack => BACK_LEAD,
        _ => LEAD,
    }
}

/// What kelve's MCP tool answers when the agent asks what the person would
/// want: the two lines at most that what it says it faces reads like
/// (`found`), whole, or that there are none.
pub fn answer(found: &[Found<Owner>], lines: &[Line]) -> (String, Vec<i64>) {
    let at = Now {
        found,
        ..Now::new(When::Prompt, "")
    };
    let chosen = matched(&at, lines, &Past::default(), &[], |_| true, MOST_FOUND);
    if chosen.is_empty() {
        return (NONE.to_string(), Vec::new());
    }
    let text = said(
        ANSWER_LEAD,
        "",
        chosen.iter().map(|l| at_moment(l, Form::Whole)),
    );
    (text, chosen.iter().map(|l| l.id).collect())
}

/// What `answer` says with lines.
pub const ANSWER_LEAD: &str = "These are theirs, from what they taught you in kelve, and may apply to what you face: act on one only where its \"When\" holds; otherwise go on as you judge best.";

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

/// A line as a start lists it: its sentence.
fn listed(l: &Line) -> String {
    format!("- {}", render(l, line::Form::Start))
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

#[cfg(test)]
mod tests;
