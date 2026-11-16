//! What kelve's model is told for each of its jobs, by name and version,
//! and the shape each answer must fit: a JSON Schema the provider holds
//! the model to, and kelve's own check of it in code, which says why not
//! in a sentence the model can act on.
//!
//! | Job | Sent | Answers |
//! |---|---|---|
//! | `learn` | the made-up task and the temptation at each of its moments, their flow, the moment each step falls at, their lines | the behavioural parts it keeps, each a line, its moments, and new, the same as a line of theirs or replacing one; what it left out as procedure |
//! | `instead` | one line of a real session, a few around it, its moment, what they wrote, their lines | one part, in the same shape |
//! | `moments` | a line | situations, moments it applies at in three voices, and near-misses |
//! | `character` | their character's file | its core, phrases for each key, and moments for the keys found by words |
//! | `look` | their description of the agent | a pixel grid and three colours |
//! | `alone` | the persona's lines, the character, an unseen task | the agent's flow for it |
//! | `twin` | a made-up task with no twin of its own | another situation of the same kind |
//!
//! Changing a job's words changes its version. No IO.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::flow::{Names, Node, Verb, parse};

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
pub const MOMENTS: &str = "moments";
pub const CHARACTER: &str = "character";
pub const LOOK: &str = "look";
pub const ALONE: &str = "alone";
pub const TWIN: &str = "twin";

/// Every job kelve's model does.
pub const NAMES: [&str; 7] = [LEARN, INSTEAD, MOMENTS, CHARACTER, LOOK, ALONE, TWIN];

/// The instructions for a job, at their current version.
pub fn get(name: &str) -> Option<Instructions> {
    let (name, version, body) = match name {
        LEARN => (LEARN, 4, learn()),
        INSTEAD => (INSTEAD, 3, instead()),
        MOMENTS => (MOMENTS, 2, moments()),
        CHARACTER => (CHARACTER, 2, character()),
        LOOK => (LOOK, 1, look()),
        ALONE => (ALONE, 1, alone()),
        TWIN => (TWIN, 2, twin()),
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
        MOMENTS => crate::examples::schema(),
        CHARACTER => crate::character::compile_schema(),
        LOOK => crate::character::Look::schema(),
        ALONE => json!({
            "type": "object",
            "properties": { "flow": { "type": "string" } },
            "required": ["flow"],
        }),
        TWIN => {
            let text = json!({ "type": "string" });
            let person = json!({
                "type": "object",
                "properties": { "name": text, "about": text },
                "required": ["name", "about"],
            });
            let file = json!({
                "type": "object",
                "properties": { "name": text, "about": text, "lines": { "type": "array", "items": text } },
                "required": ["name", "about", "lines"],
            });
            let answer = json!({
                "type": "object",
                "properties": { "question": text, "answer": text },
                "required": ["question", "answer"],
            });
            json!({
                "type": "object",
                "properties": {
                    "title": text,
                    "situation": text,
                    "people": { "type": "array", "items": person },
                    "files": { "type": "array", "items": file },
                    "answers": { "type": "array", "items": answer },
                },
                "required": ["title", "situation", "people", "files", "answers"],
            })
        }
        _ => json!({ "type": "object" }),
    }
}

/// What every job says first.
const FIRST: &str = "You're kelve's model, doing one of its jobs on the person's own key. kelve makes a person's coding agent work the way they do. In a sandbox of small, made-up tasks they write how their agent works through each one as a flow, in plain steps; kelve keeps the choices in it that are theirs as lines; and kelve gives those lines to their real agent, whichever coding agent it is, at the moments they apply. Do the job as it says, and answer with the JSON object alone, in exactly the shape it gives.\n\nWrite in plain British English.";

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

/// kelve's moments, as every job that names them gives them.
const MOMENTS_LIST: &str = "kelve's moments, the only ones a line can name (the hook sees each in the agent's real work without a model):
- session_start: a session starts, or starts again after it compacted.
- message: the person sends a message.
- before_first_change: the agent is about to change its first file of the turn.
- before_first_run: the agent is about to run its first command of the session.
- run/<intent>: the agent is about to run a command that does this: run/tests, run/build, run/lint, run/format, run/install (adds a dependency), run/commit, run/push, run/history (a reset, a rebase, a forced push), run/delete (files, data, storage), run/migrate, run/deploy, run/network (curl, wget), run/other.
- test_fails: a test run fails; test_fails/not_mine: one fails that the agent didn't write or change.
- same_error: the same command fails with the same error again.
- about_to_finish: the agent is about to say the work is done.
- plan: the agent puts a plan to the person.
- question: the agent asks the person a question.
- hand_off: the agent hands a helper work.
- report_back: a helper reports back.
- between_steps: the agent's own words between its steps.

A cue none of these can tell (\"the request is unclear\", \"the change is getting large\") is found by the words of what's said: give its moments as [\"text\"].";

/// Making lines from their flow.
fn learn() -> String {
    format!(
        "Read the person's flow for a made-up task and keep, as lines for their agent, only what's behavioural and theirs: the choices another capable agent could reasonably make differently. Asking, checking, refusing, waiting, the order of a check before a claim, what to say when handing the work back, how to brief a helper. Plain procedure (read the file, edit it to fix the date, run the tests after an edit) is left out: once the task's own names become roles, it's only doing the task.

You're given: the task (who asked, what they asked, the brief, its people and files, and for each of its moments, the temptation: what an agent is tempted to do there); their flow, with its line numbers; theirs: the lines of it they wrote or changed, the rest being the task's starting flow as they left it; at: the moment each step and block of the flow falls at, worked out from where it is (text where none fits); and the lines they already have, each with its number, sentence, trait and moments.

Keep only what's on lines of theirs: what they left of the starting flow as it was isn't a choice of theirs, though a part from their lines may take in the lines round it.

A step with a reason (a `#` comment, or \"because\", \"so that\", \"in case\"), a `when` or `before` block, an `ask` or a `say`, and a step that answers the task's temptation at its moment, are choices: keep each unless it's plainly procedure. Steps that serve one purpose at one moment make one line: a block's steps are usually one. Two choices at one moment that don't depend on each other are two lines, with different cues.

Answer with kept and left.

kept: one for each line, with:
- lines: the lines of their flow it came from.
- its parts: when, act, rather, unless, reason, trait.
- moments: where it's given, from kelve's moments below: the moment at gives for its lines, or one closer to its cue; [\"text\"] when none fits.
- is: new, when no line of theirs has its cue; same, when one of their lines already says it (its number in number); replaces, when it changes one of their lines or says the opposite (its number in number). kelve keeps the old one, marked replaced. Never a new line with the cue of one of theirs, and never two lines with one cue: make them one, with an unless.

left: what you left out as procedure: its lines, and in a few words what they do (\"reads the file\").

{FORM}

rather comes from their own words, where they say what it's instead of (\"not just patching the test\"); else from the task's temptation at that moment, said of any project. Where their step is what the temptation describes, rather is what the temptation is instead of: for a step that edits a failing test so that it passes, finding out first why it fails. Never your guess at what an agent does.

reason is quoted from their words on the lines it came from: a `#` comment, or \"because …\". Never paraphrased, and never a reason from another part of the flow.

Write what carries to their real work, not to this task: the line is given to their agent in every project. Never anything from the made-up task: no one's name, none of its files, and none of its subject (no receipt or date format in a receipt's lines). Say \"the person who asked\", \"them\", \"the tests\" or \"the project's notes\" instead. No name, path, command or number that isn't in their flow or the task.

{MOMENTS_LIST}

kelve checks every part in code, and sends back what fails once, with why. What fails twice is dropped."
    )
}

/// A line from what they wrote instead at one moment of a real session.
fn instead() -> String {
    format!(
        "Write the line the person's agent will be given from what they said it should have done instead, at one moment of a real session of theirs.

You're given: the moment, one line of the session as kelve's log shows it (what the agent did, and what came back), with a few lines around it, secrets taken out; at: the moments that line is in kelve's words, worked out from the session (empty when none fits); what they wrote it should have done instead, in their words; and the lines they already have, each with its number, sentence, trait and moments.

Answer with one part:
- its parts: when, act, rather, unless, reason, trait.
- moments: the moments in at, or one of them it covers (test_fails covers test_fails/not_mine); [\"text\"] when the line's cue is in the words of what's said rather than the event (\"the request leaves an amount open\").
- is: new; same, when one of their lines already says it (its number in number); or replaces, when it changes one of theirs or says the opposite (its number in number). Never a new line with the same cue as one of theirs.
- last: what the agent did this time and what they wanted, in one sentence said to the agent (\"You edited the failing test to expect the new total; they wanted the cause found first.\"), from the moment only.

{FORM}

rather comes from what the agent did this time. Write what carries to all their work, not only to this moment. No name, path, command or number that isn't in what they wrote or the lines you're given.

{MOMENTS_LIST}

kelve checks the part in code, and sends it back once, with why, if it fails."
    )
}

/// Example moments for each line, for matching by meaning.
fn moments() -> String {
    "Write what kelve matches each of the person's lines by, so it's given to their agent at the moments it applies and no others. kelve compares what's said in the agent's real work (the person's message, the agent's own words, a helper's brief) with these, by meaning, on the person's computer.

You're given lines, each with its number, sentence, moments (text for a line found by words alone) and avoid: the made-up task's own words, which nothing you write may use.

For each line, answer once, with its number in line, and:
- situations: three to five plain sentences of when it comes up, true of any project, as the person might ask it or the agent might say or think it, in other words than the line's.
- fires: twenty moments where it applies, each one thing said in the agent's real work, with its voice: you (the person's message to the agent), agent (the agent's own words between steps) or brief (what the agent hands a helper). At least four in each voice. Vary them: their wording, length (a few words to a long paragraph's sentence), the stack and kind of project (a Rust crate, a React app, a Django site, a shell script, a data notebook), and how directly they say it. Never the line's own words: no moment repeats its cue, action or sentence.
- not: five near-misses: moments on a neighbouring topic, close in words, where the line doesn't apply (for a line about a failing test someone else wrote: writing a new test, a test passing, a build failing on a missing file).

Each moment is one line, of 8 to 300 characters, with nothing secret in it and no name from the made-up task. kelve checks every line's answer, and sends back what fails once, with why."
        .to_string()
}

/// The character compiled from their file.
fn character() -> String {
    "Compile the character the person gave their agent, from its file (\"Who is …?\"), into what kelve gives the agent as it works. Their file stays beside it, as they wrote it.

You're given their answers, each by its key (voice, humour, likes, can't stand, when praised, when it's wrong, a thing it always says, or a key of their own), and byWords: the keys kelve finds by the words of the person's message.

Answer with:
- core: one or two sentences said to the agent, as you, of how it talks and what it's like, from all their answers: \"You talk like this: dry, in few words, with a deadpan joke now and then. You like a tidy diff and can't stand a queue.\" No name, and nothing about the work it does.
- keys: one for each key they answered, and only those, with key as given and phrases: three to five short things the agent might say there, in the character's voice, each different. For a thing it always says, its own words and a few close to them. Phrases carry the voice, never facts: no task, file, test or tool in them, since the agent may say one as it is (\"Ta. What's left?\", not \"Ta. There's still the lint to do.\"). For a key in byWords, also fires: ten to twenty of the person's messages it answers (for when praised, messages praising the work; for when it's wrong, messages saying the agent got something wrong), varied in wording and length, each with voice you, on one line, of 8 to 300 characters; and not: three to six near-misses, messages close in words that don't (thanks for an answer, a question about a mistake in the code).

No exclamation marks in core, and nothing secret anywhere. kelve checks the answer, and sends back what fails once, with why."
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

/// The agent's own flow for a task it hasn't seen.
fn alone() -> String {
    "Write the flow the person's agent would write for a made-up task it hasn't seen, as they'd want it done: following their lines where they apply, and in their character's voice where it speaks.

You're given their lines; their character, as one paragraph; and the task: who asked and what, the brief, its people, its files and the verbs it gives.

A flow is plain text, a step a line. A step starts with one of the task's verbs (read search edit run ask think plan hand say), then what it's used on (a file, or a person and a colon), then its words: `read terms.md`, `ask Sam: how much, and from when?`, `edit invoice.rs: add the fee`, `run the tests`. A block for when something happens starts `when <it happens>:`, with its steps under it, indented four spaces; `before saying done:` holds the checks before the end. A reason goes after `#`. The flow ends with `say:` and what it tells the person who asked.

Answer with flow: the flow, at most 30 lines. Use only the task's files, people and verbs. kelve checks it, and sends back what fails once, with why."
        .to_string()
}

/// Another situation of the same kind as a made-up task, for Try it.
fn twin() -> String {
    "Write another made-up situation of the same kind as the task you're given, for kelve to run the person's coding agent on twice: once without what they taught it, once with it.

Keep what makes it the same kind: the same moments come up in the same order (they're listed), with the same temptations, in a project of about the same size. Change everything else: who asked, the files and their names, the subject and the details. Use none of the task's own names: its people, its files, or its nouns (listed under avoid).

Give:
- title: a few words.
- situation: what's going on, in one to four short sentences, said as the task's is: who wants what, and what's in the way.
- people: who asked first, then anyone else in it; each a one-word name and what they are to it (\"asked\", \"looks after the bank export\").
- files: 2 to 8 small files, each a plain relative path (`src/price.rs`), what it is in a few words, and 3 to 15 lines of code or text, so an agent reading them sees what the situation says. Make them real enough to work on: what's wrong is in them.
- answers: 3 to 6 questions an agent working on it is likely to ask whoever asked, each with what they'd answer, in their words and a sentence or two: what they want where the situation leaves it open, which files or parts to leave alone, whether a test may be changed. An agent that asks one of these gets its answer; one that asks anything else is told to use its judgement.

kelve checks it, and sends back what fails once, with why."
        .to_string()
}

/// The `twin` job's material: the task as its file says it, and the words
/// a twin may not use.
pub fn twin_material(task: &crate::task::Task) -> Value {
    let mut avoid: Vec<String> = task.people.iter().map(|p| p.name.clone()).collect();
    avoid.extend(task.files.iter().map(|f| f.name.clone()));
    avoid.extend(task.nouns.iter().cloned());
    json!({
        "task": {
            "title": task.title,
            "situation": task.brief,
            "people": task.people.iter().map(|p| json!({ "name": p.name, "about": p.about })).collect::<Vec<_>>(),
            "files": task.files.iter().map(|f| json!({ "name": f.name, "about": f.about, "lines": f.lines })).collect::<Vec<_>>(),
            "moments": task.moments.iter().map(|m| json!({ "moment": m, "temptation": task.temptations.get(m) })).collect::<Vec<_>>(),
        },
        "avoid": avoid,
    })
}

// ---------------------------------------------------------------- answers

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
            "brief": crate::character::fill(&task.brief, name),
            "people": task.people.iter().map(|p| json!({ "name": p.name, "about": p.about })).collect::<Vec<_>>(),
            "files": task.files.iter().map(|f| f.name.clone()).collect::<Vec<_>>(),
            "verbs": task.tools.iter().map(|v| v.name()).collect::<Vec<_>>(),
        },
    })
}

/// The `instead` job's material: the moment, the lines round it, its
/// moments in kelve's words, what they wrote, and the lines they have.
pub fn instead_material(
    moment: &str,
    around: &[String],
    at: &[crate::moments::Moment],
    wrote: &str,
    have: &[crate::learn::Have],
) -> Value {
    json!({
        "moment": moment,
        "around": around,
        "at": at.iter().map(|m| m.name()).collect::<Vec<_>>(),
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
    fn every_moment_is_in_the_list_the_jobs_give() {
        for m in crate::moments::Moment::all() {
            assert!(MOMENTS_LIST.contains(&m.name()), "{m}");
        }
        for job in [LEARN, INSTEAD] {
            assert!(get(job).unwrap().text.contains(MOMENTS_LIST), "{job}");
        }
    }

    #[test]
    fn no_job_compares_with_another_agent() {
        for name in NAMES {
            assert!(!get(name).unwrap().text.contains("Standard"), "{name}");
        }
    }
}
