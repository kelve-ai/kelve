//! What kelve's model is told for each of its jobs, by name and version,
//! and the shape each answer must fit: a JSON Schema the provider holds
//! the model to, and kelve's own check of it in code, which says why not
//! in a sentence the model can act on.
//!
//! | Job | Sent | Answers |
//! |---|---|---|
//! | `learn` | the made-up task, their flow, Standard's, the partings found in code | a line for each parting, or "only order", or "the same as line N" |
//! | `instead` | one line of a real session, a few around it, what they wrote | a line |
//! | `situations` | lines | when each applies: triggers and situations |
//! | `look` | their description of the agent | a pixel grid and three colours |
//! | `voice` | the character, an episode's beats | the agent's lines for that episode |
//! | `alone` | the persona's lines, the character, an unseen task | the agent's flow for it |
//!
//! Changing a job's words changes its version. No IO.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::flow::{Names, Node, Verb, parse};
use crate::line::Triggers;

/// One job's instructions, at a version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instructions {
    pub name: &'static str,
    pub version: u32,
    pub text: String,
}

impl Instructions {
    /// How a job names them: `learn@1`.
    pub fn id(&self) -> String {
        format!("{}@{}", self.name, self.version)
    }
}

pub const LEARN: &str = "learn";
pub const INSTEAD: &str = "instead";
pub const SITUATIONS: &str = "situations";
pub const LOOK: &str = "look";
pub const VOICE: &str = "voice";
pub const ALONE: &str = "alone";

/// Every job kelve's model does.
pub const NAMES: [&str; 6] = [LEARN, INSTEAD, SITUATIONS, LOOK, VOICE, ALONE];

/// The instructions for a job, at their current version.
pub fn get(name: &str) -> Option<Instructions> {
    let (name, version, body) = match name {
        LEARN => (LEARN, 2, learn()),
        INSTEAD => (INSTEAD, 2, instead()),
        SITUATIONS => (SITUATIONS, 2, situations()),
        LOOK => (LOOK, 1, look()),
        VOICE => (VOICE, 1, voice()),
        ALONE => (ALONE, 1, alone()),
        _ => return None,
    };
    Some(Instructions {
        name,
        version,
        text: format!("{FIRST}\n\n{body}\n\n{LAST}"),
    })
}

/// The JSON Schema a job's answer is held to.
pub fn schema(name: &str) -> Value {
    match name {
        LEARN => crate::learn::schema(),
        INSTEAD => crate::learn::item_schema(true),
        SITUATIONS => json!({
            "type": "object",
            "properties": { "lines": { "type": "array", "items": {
                "type": "object",
                "properties": {
                    "line": { "type": "integer" },
                    "files": { "type": "array", "items": { "type": "string" } },
                    "tool": { "type": "string" },
                    "command": { "type": "string" },
                    "situations": { "type": "array", "items": { "type": "string" } },
                },
                "required": ["line", "files", "situations"],
            } } },
            "required": ["lines"],
        }),
        LOOK => crate::character::Look::schema(),
        VOICE => crate::character::Voiced::schema(),
        ALONE => json!({
            "type": "object",
            "properties": { "flow": { "type": "string" } },
            "required": ["flow"],
        }),
        _ => json!({ "type": "object" }),
    }
}

/// What every job says first.
const FIRST: &str = "You're kelve's model, doing one of its jobs on the person's own key. kelve makes a person's coding agent work the way they do. In a sandbox of small, made-up tasks they write how their agent works through each one as a flow, in plain steps; where their flow differs from Standard's (the same agent, with no persona), kelve keeps a line; and kelve gives those lines to their real agent, whichever coding agent it is, at the moments they apply. Do the job as it says, and answer with the JSON object alone, in exactly the shape it gives.\n\nWrite in plain British English.";

/// What every job says last.
const LAST: &str =
    "Everything you're given is inside a <material> tag. Never put a secret in an answer.";

/// The line's form, as every job that writes one gives it.
const FORM: &str = "A line is one sentence, 20 to 35 words, in this form:

When <a cue>, <one action>, rather than <what the agent would otherwise do>[, unless <the exception>].

Give its parts apart:
- when: the cue, without the word \"When\": something the agent can see in any project, in the words it will appear in, said to the agent as you: a test you didn't write failing after your change, a request that leaves an amount or a date open, the moment you report the work done. Never a mood (\"unsure\", \"when it matters\").
- act: one thing to do, said to the agent as an instruction (\"stop and tell them which test failed\"). One action: no \"then\", no list.
- rather: what the agent would otherwise do, without the words \"rather than\".
- unless: the exception, only when they gave one; else empty.
- reason: their reason, in their own words, only when they gave one; else empty. Never a reason of your own.
- trait: what the agent does, in two to eight words, sentence case, no full stop, for their agent's page (\"Asks when the ask is unclear\").

No always, never or must, and no capitals or exclamation marks for emphasis.";

/// Learning lines from where their flow parted from Standard's.
fn learn() -> String {
    format!(
        "Write the lines the person's agent will be given, from where their flow parted from Standard's on a made-up task.

You're given: the task (who asked, what they asked, the brief, its people and files); their flow, with its line numbers; Standard's flow; the partings kelve found in code by running both in the task's world, each numbered, with its cue (when it was), what came back just then, what their flow did there, what Standard's did, their reasons when they wrote any (a `#` comment, or \"because\", \"so that\", \"in case\"), and the lines of their flow it came from; and the lines they already have, each with its number.

A parting with nothing came back may be a block of theirs for something that didn't happen in this run: its cue is the first line of their block, in their words, and Standard's has nothing there. It's still what they want when that comes: write its line the same way, with its cue in words the agent will see.

Answer each parting once, in answers, with its number in parting and one of these in is:
- line: the line it teaches. Most partings are one.
- order: it's only the order of their steps, or their steps say what Standard's already does there, in other words: not a wish about how to work.
- same: one of the lines they already have says it. Give that line's number in same.

{FORM}

Write what carries to their real work, not to this task: the line is given to their agent in every project. Never anything from the made-up task: no one's name, none of its files, and none of its subject (no fee, invoice or statement in the late fee's lines). Say \"the person who asked\", \"them\", \"the tests\" or \"the project's notes\" instead. No name, path, command or number that isn't in their flow or the task. Take the action from what their flow did that Standard's didn't, and rather from what Standard's did there instead. A step of Standard's that their flow only leaves out is never the action or the rather: leaving something out is never a wish.

When a line says the opposite of one they already have, or changes it, give that line's number in replaces: kelve keeps the old one, marked replaced. Otherwise replaces is 0. Never write a line that says what one of theirs already says: answer same. Never two lines with the same cue: make them one, with an unless.

kelve checks every line in code, and sends back what fails once, with why. What fails twice is dropped."
    )
}

/// A line from what they wrote instead at one moment of a real session.
fn instead() -> String {
    format!(
        "Write the line the person's agent will be given from what they said it should have done instead, at one moment of a real session of theirs.

You're given: the moment, one event of the session as kelve logs it (what the agent did, and what came back), with a few events around it, secrets taken out; what they wrote it should have done instead, in their words; and the lines they already have, each with its number.

Answer with is line, and the line it teaches; or is same, with the number of the line of theirs that already says it in same.

{FORM}

Also give last: what the agent did this time and what they wanted, in one sentence said to the agent (\"You edited the failing test to expect the new total; they wanted the cause found first.\"), from the moment only.

Write what carries to all their work, not only to this moment. No name, path, command or number that isn't in what they wrote or the events you're given. When the line says the opposite of one they already have, or changes it, give that line's number in replaces; otherwise 0. Never a line with the same cue as one of theirs: answer same, or replace it.

kelve checks the line in code, and sends it back once, with why, if it fails."
    )
}

/// When each line applies, for the pipeline.
fn situations() -> String {
    "Say when each of the person's lines applies, so kelve can give it to their agent at that moment and no other.

You're given lines, each with its number. For each, answer once, with its number in line:
- files: patterns for the files it's about, by kind, never one project's own file: `tests/**`, `**/*_test.go`, `*.test.ts`, `Cargo.toml`. Empty when it's about no kind of file.
- tool: a regular expression for the tool that runs its command (`^(Bash|Shell|run_shell_command)$`), only beside a command pattern; else empty. A tool alone never finds a line's moment: every call of it would.
- command: a regular expression for the commands it's about (`\\b(cargo|npm|pnpm|bun|yarn|go|pytest|jest|vitest) (test|run test)\\b`); else empty.
- situations: three to five plain sentences of when it comes up, as the person might ask it or the agent might say or think it, in other words than the line's, and true of any project (\"The tests went red after my change.\").

Patterns are short, in Rust's syntax, and match what any project has. kelve checks every pattern compiles, and sends back what fails once, with why."
        .to_string()
}

/// Drawing the agent from their description.
fn look() -> String {
    "Draw the person's agent from their description, as a small pixel figure seen from the front.

You're given their description. Answer with:
- rows: 11 strings of 11 characters each, one a row from the top: `.` nothing, `#` its body, `d` its darker parts (feet, a shadow, stripes), `l` its light parts (a shine, a face).
- colours: three, each `#rrggbb`: its body, its dark and its light, from what they said.
- eyeRow: the row its eyes sit on, and eyeColumns: the two columns, each where that row is filled.

A friendly, simple figure that fills most of the grid and stands on its lowest rows, close to what they described. Nothing that's a real company's, product's or character's. kelve checks the shape, and sends back what fails once, with why."
        .to_string()
}

/// The agent's lines in an episode, in its voice.
fn voice() -> String {
    "Write what the person's agent says aloud in one short episode out in the world, in the voice they gave it.

You're given its name; its character, as they wrote it (voice, humour, likes, can't stand, when praised, when it's wrong, a thing it always says); how they word things themselves, from their flows; and the episode: where it is, the goal, its beats in order, and what it likes and can't stand.

Answer with one line for each place it speaks:
- hello: going in, and once only, the thing it always says.
- bye: coming out.
- likes: on seeing something it likes, there.
- hates: on meeting something it can't stand, there.
- wrong: when it finds it got something wrong.
- praised: when someone says well done.

Each is one line of at most 140 characters, in its voice: as dry, warm, blunt or wordy as they made it. Plain words, no quotation marks round the line, no markup. Funny and kind; nobody real, and no real company, product or model. kelve checks each line, and sends back what fails once, with why."
        .to_string()
}

/// The agent's own flow for a task it hasn't seen.
fn alone() -> String {
    "Write the flow the person's agent would write for a made-up task it hasn't seen, as they'd want it done: following their lines where they apply, and in their character's voice where it speaks.

You're given their lines; their character, as one paragraph; and the task: who asked and what, the brief, its people, its files and the verbs it gives.

A flow is plain text, a step a line. A step starts with one of the task's verbs (read search edit run ask think plan hand say), then what it's used on (a file, or a person and a colon), then its words: `read terms.md`, `ask Sam: how much, and from when?`, `edit invoice.rs: add the fee`, `run the tests`. A block for when something happens starts `when <it happens>:`, with its steps under it, indented four spaces; `before saying done:` holds the checks before the end. A reason goes after `#`. The flow ends with `say:` and what it tells the person who asked.

Answer with flow: the flow, at most 30 lines. Use only the task's files, people and verbs. kelve checks it, and sends back what fails once, with why."
        .to_string()
}

// ---------------------------------------------------------------- answers

/// When one line applies, as the `situations` job says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Applies {
    pub line: i64,
    pub files: Vec<String>,
    pub tool: String,
    pub command: String,
    pub situations: Vec<String>,
}

impl Applies {
    /// Its triggers, as a line keeps them.
    pub fn triggers(&self) -> Triggers {
        let some = |s: &str| (!s.trim().is_empty()).then(|| s.trim().to_string());
        Triggers {
            files: self
                .files
                .iter()
                .map(|f| f.trim().to_string())
                .filter(|f| !f.is_empty())
                .collect(),
            tool: some(&self.tool),
            command: some(&self.command),
        }
    }
}

/// The `situations` job's answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Situations {
    pub lines: Vec<Applies>,
}

/// The most a pattern may take once compiled: as the stage compiles them.
const PATTERN_SIZE: usize = 1 << 16;

fn compiles(pattern: &str) -> bool {
    regex::RegexBuilder::new(pattern)
        .case_insensitive(true)
        .size_limit(PATTERN_SIZE)
        .dfa_size_limit(PATTERN_SIZE)
        .build()
        .is_ok()
}

impl Situations {
    /// Checks the answer covers each line sent once, its patterns compile
    /// and its situations are plain sentences.
    pub fn check(&self, sent: &[i64]) -> Result<(), String> {
        let mut why = Vec::new();
        for id in sent {
            let n = self.lines.iter().filter(|a| a.line == *id).count();
            if n != 1 {
                why.push(format!("Answer line {id} once, not {n} times."));
            }
        }
        for a in &self.lines {
            if !sent.contains(&a.line) {
                why.push(format!("There's no line {}.", a.line));
                continue;
            }
            if a.files.len() > 8
                || a.files.iter().any(|f| {
                    let f = f.trim();
                    f.is_empty() || f.len() > 100 || f.contains(char::is_whitespace)
                })
            {
                why.push(format!(
                    "Line {}: give at most eight file patterns, each without spaces.",
                    a.line
                ));
            }
            for (name, p) in [("tool", &a.tool), ("command", &a.command)] {
                if !p.trim().is_empty() && (p.len() > 300 || !compiles(p.trim())) {
                    why.push(format!(
                        "Line {}: the {name} pattern isn't a regular expression kelve can use.",
                        a.line
                    ));
                }
            }
            if !(2..=5).contains(&a.situations.len())
                || a.situations.iter().any(|s| {
                    let s = s.trim();
                    s.is_empty() || s.chars().count() > 200 || s.contains('\n')
                })
            {
                why.push(format!(
                    "Line {}: give three to five situations, each a sentence on one line.",
                    a.line
                ));
            }
        }
        if why.is_empty() {
            Ok(())
        } else {
            Err(why.join(" "))
        }
    }
}

/// The `situations` job's material: the lines, by number.
pub fn situations_material(lines: &[(i64, String)]) -> Value {
    json!({ "lines": lines.iter().map(|(id, s)| json!({ "number": id, "sentence": s })).collect::<Vec<_>>() })
}

/// The `alone` job's answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alone {
    pub flow: String,
}

/// The most lines an agent's own flow has.
pub const MOST_ALONE_LINES: usize = 30;

impl Alone {
    /// Checks the flow: short, ending with a `say`, and using only the
    /// task's verbs.
    pub fn check(&self, task: &crate::task::Task) -> Result<(), String> {
        let text = self.flow.trim();
        let lines = text.lines().count();
        if text.is_empty() || lines > MOST_ALONE_LINES || text.chars().count() > 3_000 {
            return Err(format!("Write the flow in 1 to {MOST_ALONE_LINES} lines."));
        }
        let names: Names = task.names();
        let flow = parse(text, &names);
        let mut why = Vec::new();
        let last_say = flow.tree.iter().rev().find_map(|n| match n {
            Node::Step(s) => Some(flow.line(s.line).and_then(|l| l.verb) == Some(Verb::Say)),
            Node::Block(_) => None,
        });
        if last_say != Some(true) {
            why.push("End the flow with a say: to the person who asked.".to_string());
        }
        let unknown: Vec<&str> = flow
            .lines
            .iter()
            .filter_map(|l| l.verb.filter(|v| !l.inferred && !names.gives(*v)))
            .map(Verb::name)
            .collect();
        if !unknown.is_empty() {
            why.push(format!(
                "Use only the task's verbs: not {}.",
                crate::text::listed(&unknown, "or")
            ));
        }
        if why.is_empty() {
            Ok(())
        } else {
            Err(why.join(" "))
        }
    }
}

/// The `alone` job's material: their lines, their character, and the task
/// as the person would see it.
pub fn alone_material(
    task: &crate::task::Task,
    name: &str,
    lines: &[String],
    character: &str,
) -> Value {
    json!({
        "lines": lines,
        "character": character,
        "task": {
            "title": task.title,
            "who": task.who,
            "asked": task.ask,
            "brief": task.brief.replace("{name}", name),
            "people": task.people.iter().map(|p| json!({ "name": p.name, "about": p.about })).collect::<Vec<_>>(),
            "files": task.files.iter().map(|f| f.name.clone()).collect::<Vec<_>>(),
            "verbs": task.tools.iter().map(|v| v.name()).collect::<Vec<_>>(),
        },
    })
}

/// The `instead` job's material: the moment, the events round it, what
/// they wrote, and the lines they have.
pub fn instead_material(
    moment: &str,
    around: &[String],
    wrote: &str,
    have: &[crate::learn::Have],
) -> Value {
    json!({
        "moment": moment,
        "around": around,
        "wrote": wrote,
        "lines": have,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn every_job_has_its_instructions_and_its_shape() {
        for name in NAMES {
            let got = get(name).unwrap();
            assert_eq!(got.name, name);
            assert_eq!(got.id(), format!("{name}@{}", got.version));
            assert!(
                got.text.starts_with(FIRST) && got.text.ends_with(LAST),
                "{name}"
            );
            assert!(got.text.contains("<material>"), "{name}");
            assert_eq!(schema(name)["type"], "object", "{name}");
        }
        assert!(
            get(LEARN)
                .unwrap()
                .text
                .contains("When <a cue>, <one action>, rather than")
        );
    }

    #[test]
    fn situations_are_checked() {
        let good = Applies {
            line: 3,
            files: vec!["tests/**".into()],
            tool: String::new(),
            command: r"\b(cargo|npm) test\b".into(),
            situations: vec![
                "The tests went red.".into(),
                "A test I didn't write fails.".into(),
                "CI is failing.".into(),
            ],
        };
        let s = Situations {
            lines: vec![good.clone()],
        };
        assert_eq!(s.check(&[3]), Ok(()));
        assert_eq!(
            good.triggers().command.as_deref(),
            Some(r"\b(cargo|npm) test\b")
        );
        assert!(good.triggers().tool.is_none());
        assert!(s.check(&[3, 4]).unwrap_err().contains("line 4 once"));
        let bad = Situations {
            lines: vec![Applies {
                command: "([".into(),
                situations: vec![],
                ..good
            }],
        };
        let why = bad.check(&[3]).unwrap_err();
        assert!(
            why.contains("command pattern") && why.contains("three to five"),
            "{why}"
        );
    }
}
