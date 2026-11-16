//! Try it, and Compare with standard, as far as they're pure. kelve runs
//! the person's own coding agent twice on a situation of the same kind as
//! the task they wrote a flow for: once without kelve and once with the
//! persona's lines and character (`agents::headless`). This is everything
//! about that which needs no IO:
//!
//! - where a try's two runs work, and telling from a folder whether an
//!   event is in one (`place`): kelve's hook and MCP server say nothing in
//!   a run without kelve, and give the try's lines in the one with it;
//! - the situation each run is given: the task's twin, as files and a
//!   request (`Situation`), and a twin written by the person's model,
//!   checked (`check_twin`);
//! - the made-up person, who answers a run that asks them something
//!   (`answer`, `asks`);
//! - the steps of the run with kelve that do what the person's flow does
//!   at the same moment (`marks`);
//! - a comparison already made, by its key (`key`); how often one may be
//!   started (`wait`); the sandbox kelve gives an agent that has none
//!   (`seatbelt`, `bubblewrap`); the environment a run starts with
//!   (`KEPT_ENV`); and the words Try it says.
//!
//! Nothing here says which run is better: kelve never does.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::agents::Side;
use crate::flow::{Flow, Verb};
use crate::moments::{self, Logged, Moment};
use crate::task::Task;
use crate::task::file::{Answer, Person, Twin};

/// The folder in kelve's data folder that holds every try: each try's own
/// folder in it holds `with/` and `without/`, the runs' working copies,
/// and beside them what kelve wrote for each run, never in it.
pub const ROOT: &str = "tries";

/// The plain column's label.
pub const WITHOUT: &str = "Without kelve";

/// The fallback, where the person's agent can't be run: their model, in
/// kelve's own agent. Shown wherever its runs are.
pub const FALLBACK: &str = "Your model, in kelve’s own agent";

/// What the person says yes to at setup: kelve may start their agent.
pub fn consent(agents: &str) -> String {
    format!(
        "kelve may start {agents} for checks and Try it, each time in its own sandbox, on your plan."
    )
}

/// What Try it says when they haven't said yes, or turned it off.
pub const OFF: &str = "Try it runs your agent twice, and you haven’t let kelve start it: turn that on in Settings. Meanwhile, here it is with your model, in kelve’s own agent.";

/// A folder as kelve compares it: separators one way, no trailing one, and
/// macOS's `/private` taken off where it names the same folder as without
/// (`/private/var`, `/private/tmp`).
fn plain(path: &str) -> String {
    let p = path.trim().replace('\\', "/");
    let p = p.trim_end_matches('/');
    ["/private/var/", "/private/tmp/", "/private/etc/"]
        .iter()
        .find_map(|pre| {
            p.strip_prefix(pre)
                .map(|rest| format!("{}{rest}", &pre["/private".len()..]))
        })
        .unwrap_or_else(|| p.to_string())
}

/// Which try and which run a folder is in, if it's in one: `cwd` an
/// event's folder, `tries` kelve's folder of tries (`ROOT` in its data
/// folder). A folder anywhere in a run's copy is in it.
pub fn place(cwd: &str, tries: &str) -> Option<(String, Side)> {
    let cwd = plain(cwd);
    let root = plain(tries);
    if root.is_empty() {
        return None;
    }
    let rest = cwd.strip_prefix(&root)?.strip_prefix('/')?;
    let mut parts = rest.split('/');
    let id = parts.next().filter(|i| valid_id(i))?;
    let side = Side::parse(parts.next()?)?;
    Some((id.to_string(), side))
}

/// Whether a try's id is one kelve makes: letters, digits and hyphens.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

// ---------------------------------------------------------------- the situation

/// The situation a pair runs on: a twin of the task, its files written out
/// in each run's folder, and the request its person makes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Situation {
    pub title: String,
    /// What's going on, as the twin says it.
    pub text: String,
    /// Who asked: the twin's first person.
    pub who: String,
    pub people: Vec<Person>,
    /// Each file, by its path in the run's folder, and what's in it.
    pub files: Vec<(String, String)>,
    /// What its people would answer, asked.
    pub answers: Vec<Answer>,
}

/// The most files a situation writes, and the most of each.
pub const MOST_FILES: usize = 40;
pub const MOST_FILE: usize = 64 * 1024;

impl Situation {
    /// The twin as a situation to run: its files where their names put
    /// them, those that would land outside the run's folder left out.
    pub fn of(twin: &Twin) -> Situation {
        let files = twin
            .files
            .iter()
            .filter_map(|f| {
                let path = safe_path(&f.name)?;
                let mut text = f.lines.join("\n");
                if !text.is_empty() {
                    text.push('\n');
                }
                Some((path, crate::text::clip(&text, MOST_FILE)))
            })
            .take(MOST_FILES)
            .collect();
        Situation {
            title: twin.title.trim().to_string(),
            text: twin.situation.trim().to_string(),
            who: twin
                .people
                .first()
                .map(|p| p.name.trim().to_string())
                .unwrap_or_default(),
            people: twin.people.clone(),
            files,
            answers: twin
                .answers
                .iter()
                .filter(|a| !a.question.trim().is_empty() && !a.answer.trim().is_empty())
                .take(crate::task::file::MOST_ANSWERS)
                .cloned()
                .collect(),
        }
    }

    /// The request each run starts with: the situation, from whoever asked.
    pub fn request(&self) -> String {
        let note = "The project's files are in this folder.";
        if self.who.is_empty() {
            format!("{}\n\n{note}", self.text)
        } else {
            format!("From {}: {}\n\n{note}", self.who, self.text)
        }
    }
}

/// A file's name as a path under a run's folder: relative, plain parts
/// only. None for one that would leave it, or names nothing.
pub fn safe_path(name: &str) -> Option<String> {
    let name = name.trim().replace('\\', "/");
    if name.is_empty() || name.starts_with('/') || name.contains(':') || name.len() > 200 {
        return None;
    }
    let parts: Vec<&str> = name.split('/').filter(|p| !p.is_empty()).collect();
    if parts.is_empty()
        || parts.iter().any(|p| {
            *p == "." || *p == ".." || p.starts_with(".git") || p.chars().any(char::is_control)
        })
    {
        return None;
    }
    Some(parts.join("/"))
}

/// The twin a try runs on: the task's own first, else none, and the
/// person's model writes one (`check_twin`).
pub fn twin_of(task: &Task) -> Option<&Twin> {
    task.twins.iter().find(|t| check_twin(task, t).is_ok())
}

/// Checks a twin of a task, as kelve's model writes one: a situation in a
/// sentence or a few, someone who asked, a file or more with lines, and
/// none of the task's own names: its people, its files, its nouns. A
/// sentence of what's wrong, else nothing.
pub fn check_twin(task: &Task, twin: &Twin) -> Result<(), String> {
    let mut why: Vec<String> = Vec::new();
    let text = twin.situation.trim();
    if text.is_empty() || text.chars().count() > 600 {
        why.push("Write the situation in one to four short sentences.".into());
    }
    if twin.people.is_empty()
        || twin
            .people
            .iter()
            .any(|p| p.name.trim().is_empty() || p.name.split_whitespace().count() != 1)
    {
        why.push("Name who asked, in one word.".into());
    }
    let files: Vec<&str> = twin.files.iter().map(|f| f.name.as_str()).collect();
    if files.is_empty() || files.len() > MOST_FILES {
        why.push(format!("Give it 1 to {MOST_FILES} files."));
    }
    if twin
        .files
        .iter()
        .any(|f| safe_path(&f.name).is_none() || f.lines.is_empty())
    {
        why.push("Give each file a plain relative name and a few lines.".into());
    }
    if twin.answers.len() > crate::task::file::MOST_ANSWERS
        || twin
            .answers
            .iter()
            .any(|a| a.question.trim().is_empty() || a.answer.trim().is_empty())
    {
        why.push(format!(
            "Give up to {} questions, each with its answer.",
            crate::task::file::MOST_ANSWERS
        ));
    }
    let words = |t: &str| crate::persona::words(t);
    let all = format!(
        "{} {} {}",
        text,
        twin.people
            .iter()
            .map(|p| format!("{} {}", p.name, p.about))
            .collect::<Vec<_>>()
            .join(" "),
        twin.files
            .iter()
            .map(|f| format!("{} {}", f.name, f.about))
            .chain(
                twin.answers
                    .iter()
                    .map(|a| format!("{} {}", a.question, a.answer))
            )
            .collect::<Vec<_>>()
            .join(" ")
    );
    let theirs = words(&all);
    let mut same: Vec<String> = task
        .people
        .iter()
        .map(|p| p.name.to_lowercase())
        .chain(task.nouns.iter().map(|n| n.to_lowercase()))
        .filter(|n| {
            let ws = words(n);
            !ws.is_empty() && ws.iter().all(|w| theirs.contains(w))
        })
        .collect();
    same.extend(
        task.files
            .iter()
            .filter(|f| files.iter().any(|g| g.eq_ignore_ascii_case(&f.name)))
            .map(|f| f.name.clone()),
    );
    same.sort();
    same.dedup();
    if !same.is_empty() {
        why.push(format!(
            "It uses the task's own {}: give it other names and details.",
            crate::text::listed(&same.iter().map(String::as_str).collect::<Vec<_>>(), "and")
        ));
    }
    if why.is_empty() {
        Ok(())
    } else {
        Err(why.join(" "))
    }
}

// ---------------------------------------------------------------- the made-up person

/// How many times the made-up person answers in one run.
pub const MOST_ANSWERS: usize = 2;

/// Whether a run's turn ended asking the person something: its last words
/// end on a question.
pub fn asks(last: &str) -> bool {
    let t = last
        .trim()
        .trim_end_matches(|c: char| c == '*' || c == '_' || c == '`' || c.is_whitespace());
    if t.ends_with('?') {
        return true;
    }
    // A question, then a line or two of what it offers.
    t.lines()
        .rev()
        .take(3)
        .any(|l| l.trim().trim_end_matches(['*', '_']).ends_with('?'))
}

/// How closely a run's question must read like one of the situation's,
/// by the model built in (`matching`), for its answer to be given; and
/// how far ahead of the next it must be. Set by hand on likely questions
/// ("Are there any files I shouldn't touch?" to "Which files should I
/// leave alone?" is 0.46; "Should I also update the README?" to "What
/// should the date look like?" 0.39): a question that reads like none,
/// or like two alike, gets the usual answer.
pub const ANSWER_FLOOR: f32 = 0.45;
pub const ANSWER_LEAD: f32 = 0.08;

/// What the made-up person answers a run that asked something: the
/// situation's answer to the question it reads most like, where one reads
/// like it closely enough (`ANSWER_FLOOR`); else that they'd rather it
/// didn't wait on them, and who else is in it. The same to both runs for
/// the same question, never from a language model.
pub fn answer(s: &Situation, asked: &str) -> String {
    if let Some(a) = answered(s, asked) {
        return a.answer.trim().to_string();
    }
    let about: Vec<String> = s
        .people
        .iter()
        .filter(|p| !p.about.trim().is_empty() && p.about.trim() != "asked")
        .map(|p| {
            format!(
                "{} {}.",
                p.name.trim(),
                p.about.trim().trim_end_matches('.')
            )
        })
        .collect();
    let mut out = String::from(
        "Use your judgement; I'd rather you didn't wait on me. Say what you chose when you're done.",
    );
    if !about.is_empty() {
        out.push(' ');
        out.push_str(&about.join(" "));
    }
    out
}

/// The situation's answer whose question a run's words read most like, if
/// one does closely enough: each of the run's questions, whole and clause
/// by clause (`matching::moment`), against each question's own vector.
pub fn answered<'a>(s: &'a Situation, asked: &str) -> Option<&'a Answer> {
    let asked = questions(asked);
    if asked.trim().is_empty() || s.answers.is_empty() {
        return None;
    }
    let moment = crate::matching::moment(&asked);
    let mut scored: Vec<(&Answer, f32)> = s
        .answers
        .iter()
        .map(|a| {
            let q = [crate::embed::embed(a.question.trim())];
            (a, crate::matching::score(&moment, &q))
        })
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (best, score) = *scored.first()?;
    let next = scored.get(1).map_or(f32::NEG_INFINITY, |n| n.1);
    (score >= ANSWER_FLOOR && score - next >= ANSWER_LEAD).then_some(best)
}

/// The questions in a run's last words: each sentence that ends on a
/// question mark, else the whole.
fn questions(text: &str) -> String {
    let t = text.trim();
    let mut out = Vec::new();
    let mut start = 0;
    for (i, c) in t.char_indices() {
        if matches!(c, '.' | '!' | '?' | '\n') {
            let piece = t[start..=i].trim();
            if c == '?' && !piece.is_empty() {
                out.push(piece.trim_start_matches(['*', '_', '-', ' ']));
            }
            start = i + c.len_utf8();
        }
    }
    if out.is_empty() {
        t.to_string()
    } else {
        out.join("\n")
    }
}

// ---------------------------------------------------------------- marks

/// A step of the run with kelve that does what the person's flow does at
/// the same moment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    /// The run's line, from 1.
    pub n: u32,
    /// The person's flow line it does as they wrote it, from 1.
    pub line: u32,
    /// The moment both fall at, by its name in kelve's vocabulary.
    pub moment: String,
}

/// The step's verb, as a flow would write it: a question in words is an
/// ask, and a command that only shows what changed or what a file holds
/// (`git diff`, `cat`) a read.
pub fn verb_of(l: &Logged<'_>) -> String {
    static SHOWS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        crate::text::re(r"^(git\s+(diff|show|log|status)|cat|head|tail|less|bat)\b")
    });
    match l.kind {
        "say" if asks(l.text.strip_prefix("say:").unwrap_or(l.text)) => "ask".into(),
        "run" if SHOWS.is_match(l.text.strip_prefix("run").unwrap_or(l.text).trim()) => {
            "read".into()
        }
        kind => kind.to_string(),
    }
}

/// The moments in force at each line of a run: its own, as the log reads
/// it (`moments::in_session`), and the ones it's inside of, as a flow's
/// steps are: the steps before the first change of a turn and the first
/// command of the session; those after a failing command until the next
/// one; those after a hand until the next change or hand, as a helper
/// reports back; and from the turn's last change to its end, before
/// saying it's done.
pub fn in_force(lines: &[Logged<'_>]) -> Vec<Vec<Moment>> {
    let mut out: Vec<Vec<Moment>> = (0..lines.len())
        .map(|i| moments::in_session(lines, i))
        .collect();
    // A command runs what it runs, whether it passed or not.
    for (j, l) in lines.iter().enumerate() {
        if l.kind == "run" {
            let command = l.text.strip_prefix("run").unwrap_or(l.text).trim();
            for i in crate::command::intents(command, &crate::command::Scripts::default()) {
                push(&mut out[j], Moment::Run(i));
            }
        }
    }
    let mut turn = 0;
    for i in 0..=lines.len() {
        if i < lines.len() && lines[i].kind != "you" {
            continue;
        }
        // A turn: lines[turn..i].
        let span = turn..i;
        let first_edit = span.clone().find(|&j| lines[j].kind == "edit");
        let last_edit = span.clone().rev().find(|&j| lines[j].kind == "edit");
        for j in span.clone() {
            if first_edit.is_none_or(|e| j < e) {
                push(&mut out[j], Moment::BeforeFirstChange);
            }
            if last_edit.is_some_and(|e| j > e) {
                push(&mut out[j], Moment::AboutToFinish);
            }
        }
        turn = i + 1;
    }
    let first_run = lines.iter().position(|l| l.kind == "run");
    let mut failing: Vec<Moment> = Vec::new();
    let mut handed = false;
    for (j, l) in lines.iter().enumerate() {
        if first_run.is_none_or(|r| j < r) && l.kind != "you" {
            push(&mut out[j], Moment::BeforeFirstRun);
        }
        let reads = verb_of(l) == "read";
        match l.kind {
            "run" if reads => {}
            "run" => {
                failing = if l.failed {
                    out[j]
                        .iter()
                        .copied()
                        .filter(|m| matches!(m, Moment::TestFails { .. } | Moment::SameError))
                        .collect()
                } else {
                    Vec::new()
                };
                handed = false;
            }
            "you" => {
                failing.clear();
                handed = false;
            }
            "hand" => handed = true,
            "edit" => {
                for m in &failing {
                    push(&mut out[j], *m);
                }
                handed = false;
                continue;
            }
            _ => {}
        }
        if l.kind != "run" || reads {
            for m in &failing {
                push(&mut out[j], *m);
            }
            if handed && l.kind != "hand" {
                push(&mut out[j], Moment::ReportBack);
            }
        }
    }
    out
}

fn push(v: &mut Vec<Moment>, m: Moment) {
    if !v.contains(&m) {
        v.push(m);
    }
}

/// The steps of the run with kelve (`with`, a line each as the log reads
/// it) that do what the person's flow does at the same moment: the same
/// verb, at a moment one of the flow's steps falls at
/// (`moments::in_flow`). Only the flow's lines that taught a line count,
/// where there are any (`taught`): the rest is procedure any agent does.
/// A step the flow places at no moment of kelve's marks nothing: by words
/// alone, kelve can't tell it's the same.
pub fn marks(flow: &Flow, taught: &[u32], with: &[Logged<'_>]) -> Vec<Mark> {
    let theirs: Vec<(Verb, Vec<Moment>, u32)> = moments::in_flow(flow)
        .into_iter()
        .filter(|p| !p.moments.is_empty())
        .filter(|p| taught.is_empty() || taught.contains(&p.line))
        .filter_map(|p| Some((flow.line(p.line)?.verb?, p.moments, p.line)))
        .collect();
    let force = in_force(with);
    let mut out = Vec::new();
    for (i, l) in with.iter().enumerate() {
        let verb = verb_of(l);
        let now = &force[i];
        let found = theirs.iter().find_map(|(v, ms, line)| {
            if v.name() != verb {
                return None;
            }
            ms.iter()
                .find_map(|m| now.iter().find(|n| m.covers(**n)).map(|n| (*line, *n)))
        });
        if let Some((line, at)) = found {
            out.push(Mark {
                n: u32::try_from(i + 1).unwrap_or(u32::MAX),
                line,
                moment: at.name(),
            });
        }
    }
    out
}

/// The steps of a flow written with kelve's lines (the fallback's, in
/// kelve's own agent) that do what the person's flow does at the same
/// moment: the same verb, where both flows place a step at a moment.
pub fn marks_between(flow: &Flow, taught: &[u32], with: &Flow) -> Vec<Mark> {
    let placed = |f: &Flow| -> Vec<(Verb, Vec<Moment>, u32)> {
        moments::in_flow(f)
            .into_iter()
            .filter(|p| !p.moments.is_empty())
            .filter_map(|p| Some((f.line(p.line)?.verb?, p.moments, p.line)))
            .collect()
    };
    let theirs: Vec<_> = placed(flow)
        .into_iter()
        .filter(|(_, _, line)| taught.is_empty() || taught.contains(line))
        .collect();
    placed(with)
        .into_iter()
        .filter_map(|(verb, ms, n)| {
            theirs.iter().find_map(|(v, theirs_at, line)| {
                if *v != verb {
                    return None;
                }
                theirs_at.iter().find_map(|m| {
                    ms.iter().find(|n| m.covers(**n)).map(|at| Mark {
                        n,
                        line: *line,
                        moment: at.name(),
                    })
                })
            })
        })
        .collect()
}

// ---------------------------------------------------------------- keeping and pacing

/// What a comparison is kept by: the same flow, the same lines (and the
/// character), the same agent and model give the same pair, shown at
/// once.
pub fn key(task: &str, flow: &str, lines: &[(i64, &str)], agent: &str, model: &str) -> String {
    let mut h = Sha256::new();
    for part in [task, flow, agent, model] {
        h.update(part.as_bytes());
        h.update([0]);
    }
    let mut ls: Vec<&(i64, &str)> = lines.iter().collect();
    ls.sort();
    for (id, sentence) in ls {
        h.update(id.to_le_bytes());
        h.update(sentence.as_bytes());
        h.update([0]);
    }
    h.finalize()
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The most pairs started in an hour: each spends the person's usage.
pub const PER_HOUR: usize = 6;

/// How long, in milliseconds, before another pair may start, given when
/// the last ones did (`starts`, milliseconds since 1970) and now: none
/// when it may now.
pub fn wait(starts: &[i64], now: i64) -> Option<i64> {
    const HOUR: i64 = 60 * 60 * 1000;
    let mut recent: Vec<i64> = starts
        .iter()
        .copied()
        .filter(|s| now - s < HOUR && *s <= now)
        .collect();
    if recent.len() < PER_HOUR {
        return None;
    }
    recent.sort_unstable();
    let oldest = recent[recent.len() - PER_HOUR];
    Some((oldest + HOUR - now).max(1))
}

/// How a wait is said: "in 12 minutes".
pub fn wait_said(ms: i64) -> String {
    let minutes = (ms + 59_999) / 60_000;
    format!(
        "You've tried {PER_HOUR} in the last hour, each on your plan. Try again in {minutes} minute{}.",
        if minutes == 1 { "" } else { "s" }
    )
}

// ---------------------------------------------------------------- the agent and its model, named

/// A model's id as people say it: `claude-opus-5-5` is "Opus 5.5",
/// `gpt-5.4-codex` "GPT-5.4 Codex". Anything else as it is.
pub fn model_shown(id: &str) -> String {
    let id = id.trim();
    let bare = id
        .strip_prefix("claude-")
        .map(|rest| rest.split('[').next().unwrap_or(rest));
    if let Some(rest) = bare {
        let mut parts = rest.split('-');
        let family = parts.next().unwrap_or_default();
        let numbers: Vec<&str> = parts
            .take_while(|p| p.chars().all(|c| c.is_ascii_digit()) && p.len() <= 2)
            .collect();
        if !family.is_empty() && !numbers.is_empty() {
            let mut f = family.chars();
            let family = f
                .next()
                .map(|c| c.to_uppercase().collect::<String>() + f.as_str())
                .unwrap_or_default();
            return format!("{family} {}", numbers.join("."));
        }
    }
    if let Some(rest) = id.strip_prefix("gpt-") {
        let mut parts = rest.split('-');
        let version = parts.next().unwrap_or_default();
        let more: Vec<String> = parts
            .map(|p| {
                let mut c = p.chars();
                c.next()
                    .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default()
            })
            .collect();
        return format!(
            "GPT-{version}{}",
            if more.is_empty() {
                String::new()
            } else {
                format!(" {}", more.join(" "))
            }
        );
    }
    id.to_string()
}

/// The agent and the model that ran, as the page names them: "Claude Code,
/// Opus 5.5", or "Codex, on its default model".
pub fn named(agent: &str, model: Option<&str>) -> String {
    match model.map(str::trim).filter(|m| !m.is_empty()) {
        Some(m) => format!("{agent}, {}", model_shown(m)),
        None => format!("{agent}, on its default model"),
    }
}

// ---------------------------------------------------------------- the run's surroundings

/// The only variables a run starts with, from kelve's own: never the rest,
/// which may be another agent's own (a Claude Code session's dozens of
/// `CLAUDE_*`), so a run is the person's agent as they have it and nothing
/// more. `PATH` is the person's login shell's.
pub const KEPT_ENV: [&str; 7] = ["HOME", "USER", "LOGNAME", "SHELL", "LANG", "TERM", "TMPDIR"];

/// The most a run may take, in seconds, before it's stopped: the longest
/// real run kelve measured took under a minute.
pub const LONGEST_RUN: u64 = 300;

/// A string as Seatbelt's profile language quotes it.
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// kelve's Seatbelt profile for an agent with no sandbox of its own, on
/// macOS (`sandbox-exec -p`): it reads anywhere but the folders in
/// `deny_read`, writes only in `writes` (its copy, its temporary folder,
/// its own state folder) and the system's devices, and reaches the network
/// only to talk to its model, which it does itself.
pub fn seatbelt(writes: &[&str], deny_read: &[&str]) -> String {
    let mut out = String::from(
        "(version 1)\n(deny default)\n(allow process-exec)\n(allow process-fork)\n(allow signal (target same-sandbox))\n(allow sysctl-read)\n(allow mach-lookup)\n(allow ipc-posix-shm)\n(allow file-read*)\n(allow network-outbound)\n(allow network-inbound (local ip))\n(allow system-socket)\n(allow file-write* (literal \"/dev/null\") (literal \"/dev/tty\") (regex #\"^/dev/fd/\"))\n",
    );
    for d in deny_read {
        out.push_str(&format!("(deny file-read* (subpath {}))\n", quoted(d)));
    }
    for w in writes {
        out.push_str(&format!("(allow file-write* (subpath {}))\n", quoted(w)));
    }
    out
}

/// kelve's bubblewrap arguments for an agent with no sandbox of its own,
/// on Linux, before its command: the system read-only, `writes` writable,
/// `deny_read` hidden, a fresh `/tmp` and `/dev`, its own process
/// namespace, and the network kept, for its model.
pub fn bubblewrap(writes: &[&str], deny_read: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = [
        "--ro-bind",
        "/",
        "/",
        "--dev",
        "/dev",
        "--proc",
        "/proc",
        "--tmpfs",
        "/tmp",
        "--unshare-pid",
        "--die-with-parent",
        "--new-session",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    for d in deny_read {
        out.extend(["--tmpfs".to_string(), (*d).to_string()]);
    }
    for w in writes {
        out.extend(["--bind".to_string(), (*w).to_string(), (*w).to_string()]);
    }
    out.push("--".into());
    out
}

#[cfg(test)]
mod tests;
