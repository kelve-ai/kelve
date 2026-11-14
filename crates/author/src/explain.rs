//! `kelve-author explain <code>`: the long story of each problem's code,
//! and an example of the fix.

use crate::report::{emit, misuse};
use serde::Serialize;
use std::process::ExitCode;

#[derive(Debug, Serialize)]
pub struct Code {
    pub code: &'static str,
    /// Which command finds it.
    pub from: &'static str,
    pub story: &'static str,
    pub example: &'static str,
}

const fn c(
    code: &'static str,
    from: &'static str,
    story: &'static str,
    example: &'static str,
) -> Code {
    Code {
        code,
        from,
        story,
        example,
    }
}

/// Every code, with its story.
pub const CODES: &[Code] = &[
    c(
        "unreadable",
        "check",
        "A file in content/ isn't valid JSON, or has a field the format doesn't have. Nothing else can be checked until it reads.",
        "The message says the line and column; a trailing comma or a misspelt field is the usual cause.",
    ),
    c(
        "task-listed-twice",
        "check",
        "Two entries in areas.json have the same id. A task's id is its folder's name, unique across every area.",
        "Rename one: a-flaky-test and a-flaky-build.",
    ),
    c(
        "made-but-coming",
        "check",
        "A task or episode has its files, and its entry still says coming, so the app would show it as not made.",
        "Take \"coming\": true out of the entry.",
    ),
    c(
        "listed-no-folder",
        "check",
        "areas.json or episodes.json lists something that isn't coming, and its files aren't there.",
        "kelve-author new task coding/tests/a-flaky-test, or mark it \"coming\": true.",
    ),
    c(
        "task-elsewhere",
        "check",
        "A task's folder is under a different area or theme from its entry in areas.json.",
        "Move the folder to tasks/<area>/<theme>/<id>/, or the entry to that theme.",
    ),
    c(
        "title-or-size-differs",
        "check",
        "task.json and areas.json disagree on the title or size; the areas page and the task would say different things.",
        "Copy one to the other.",
    ),
    c(
        "task-not-listed",
        "check",
        "A task has a folder and no entry in areas.json, so nobody can open it.",
        "Add { \"id\", \"title\", \"size\" } to its theme.",
    ),
    c(
        "episode-not-listed",
        "check",
        "An episode has a file and no entry in episodes.json.",
        "Add { \"id\", \"title\" } to episodes.json.",
    ),
    c(
        "no-title-or-brief",
        "check",
        "Every task needs a title and a brief.",
        "\"brief\": \"Sam wants a late fee on overdue invoices, but hasn’t said how much.\"",
    ),
    c(
        "keys-no-prompts",
        "check",
        "A task in keys mode (a file of prompts) has no prompts.",
        "\"prompts\": [\"Name\", \"Talks\"]",
    ),
    c(
        "legend-not-a-prompt",
        "check",
        "A legend entry answers a prompt the task doesn't have.",
        "Use one of the task's prompts, word for word.",
    ),
    c(
        "no-who-or-ask",
        "check",
        "A task needs who asked and their words.",
        "\"who\": \"Sam\", \"ask\": \"Add a late fee to overdue invoices.\"",
    ),
    c(
        "who-not-a-person",
        "check",
        "The person who asked isn't one of the task's people.",
        "Add { \"name\": \"Sam\", \"about\": \"asked\" } to people.",
    ),
    c(
        "no-tools",
        "check",
        "A task needs the verbs it gives.",
        "\"tools\": [\"read\", \"edit\", \"run\", \"ask\", \"think\", \"say\"]",
    ),
    c(
        "file-twice",
        "check",
        "Two files have the same name, so a step naming it can't say which.",
        "Rename one.",
    ),
    c(
        "person-twice",
        "check",
        "Two people have the same name.",
        "Rename one.",
    ),
    c(
        "pattern-doesnt-compile",
        "check",
        "A match pattern isn't a regular expression the world can read. Patterns are written the JavaScript way, case ignored, without lookarounds or back references. In JSON a backslash is written twice.",
        "\"match\": \"how much|\\\\brate\\\\b\"",
    ),
    c(
        "rule-id-twice",
        "check",
        "Two rules in one list share an id, so happenings and inside can't say which.",
        "Rename one.",
    ),
    c(
        "rule-unknown-person",
        "check",
        "A rule is for someone who isn't one of the task's people.",
        "Fix the spelling, or add them to people.",
    ),
    c(
        "rule-unknown-file",
        "check",
        "An edit rule changes a file the task hasn't got.",
        "Fix the name, or add the file.",
    ),
    c(
        "search-finds-unknown-file",
        "check",
        "A search rule finds a file the task hasn't got.",
        "Fix the name, or add the file.",
    ),
    c(
        "edit-no-file",
        "check",
        "An edit rule names no file, so it can't be matched to a step.",
        "\"file\": \"invoice.rs\"",
    ),
    c(
        "rule-no-words",
        "check",
        "An ask or hand rule has no match and isn't one person's plain answer, so nothing can reach it.",
        "Give it \"match\", or \"to\" and \"plain\": true.",
    ),
    c(
        "else-unknown-person",
        "check",
        "ask_else or hand_else answers for someone who isn't one of the people.",
        "Fix the name.",
    ),
    c(
        "verb-not-given",
        "check",
        "The task has rules for a verb it doesn't give, so no step can reach them.",
        "Add the verb to tools, or take the rules out.",
    ),
    c(
        "test-turns-on-red",
        "check",
        "A test's conditions use red or green, which are worked out from the tests themselves.",
        "Use the flags that make it fail: \"red\": \"fee !stmt\".",
    ),
    c(
        "whatif-twice",
        "check",
        "Two what-ifs share an id.",
        "Rename one.",
    ),
    c(
        "whatif-nothing-happens",
        "check",
        "A what-if has no happening of its own, so it changes nothing.",
        "Add a happening with \"whatif\": its id.",
    ),
    c(
        "happening-twice",
        "check",
        "Two happenings share an id.",
        "Rename one.",
    ),
    c(
        "happening-verb-not-given",
        "check",
        "A happening comes on a verb the task doesn't give, so it never happens.",
        "Add the verb to tools, or change \"on\".",
    ),
    c(
        "happening-unknown-file",
        "check",
        "A happening's file or it isn't one of the task's files.",
        "Fix the name.",
    ),
    c(
        "happening-unknown-person",
        "check",
        "A happening is about someone who isn't one of the people.",
        "Fix the name.",
    ),
    c(
        "happening-unknown-rule",
        "check",
        "A happening's rule isn't a rule its kind of step has (tests, for running the tests).",
        "\"rule\": \"tests\"",
    ),
    c(
        "happening-unknown-whatif",
        "check",
        "A happening is for a what-if the task hasn't got.",
        "Fix the id, or add the what-if.",
    ),
    c(
        "inside-unknown-rule",
        "check",
        "A happening's inside names a rule its list hasn't got.",
        "\"inside\": { \"ask\": \"test\" }, with an asks rule whose id is test.",
    ),
    c(
        "when-doesnt-lead-back",
        "check",
        "A flow names a happening after when; this one's own when words are taken by an earlier happening's match, or don't fit its own, so a block written with them would be for something else.",
        "Reword when, or narrow the other happening's match.",
    ),
    c(
        "standard-does-nothing",
        "check",
        "A happening has no Standard's steps, so a run that leaves it to Standard's way does nothing.",
        "\"standard\": [\"think: not what was asked. Leave it.\"]",
    ),
    c(
        "no-endings",
        "check",
        "A task needs endings: what the person who asked says at the end.",
        "Add endings, most particular first; the last with no if.",
    ),
    c(
        "last-ending-has-if",
        "check",
        "The last ending must hold always, so every run has one.",
        "Take its if out, or add one after it with none.",
    ),
    c(
        "lesson-words",
        "check",
        "A lesson needs a title of a few words, and a text of a sentence or two.",
        "\"title\": \"Make it yours\", \"text\": \"Sam never said what’s wrong. Ask instead.\"",
    ),
    c(
        "lesson-put",
        "check",
        "A lesson's put needs its lines, and at most one of after, before or instead.",
        "\"put\": { \"lines\": [\"ask Sam: what's wrong?\"], \"after\": \"read receipt.rs\" }",
    ),
    c(
        "lesson-no-done",
        "check",
        "A lesson has nothing that moves it on.",
        "\"done\": { \"step\": \"ask\" }",
    ),
    c(
        "lesson-waits-for-nothing",
        "check",
        "A lesson waits for a happening the task hasn't got.",
        "Use one of its happenings' ids.",
    ),
    c(
        "no-standard-flow",
        "check",
        "A task with a world needs standard.flow beside task.json.",
        "Write Standard's steps, a block for each happening of the main course, and a last say.",
    ),
    c(
        "offer-not-in-standard",
        "check",
        "The editor offers Standard's steps; an offer that isn't a line of standard.flow would offer something Standard never wrote.",
        "Copy the line from standard.flow, word for word.",
    ),
    c(
        "standard-no-ending",
        "check",
        "Standard's flow doesn't reach an ending in a course, so the comparison has nothing to show.",
        "End standard.flow with a say at the top.",
    ),
    c(
        "flag-never-set",
        "check",
        "A condition turns on a flag nothing sets: no rule, file, happening, start or what-if. Needed, the branch it guards is never taken; after !, it always is. Usually a typo.",
        "\"if\": \"told.clok\" → \"told.clock\", as says/clock sets it.",
    ),
    c(
        "flag-never-read",
        "check",
        "A flag is set and nothing reads it: no ending, rule or text turns on it. Usually half an idea. Flags starting k. (what the agent found out), r. and the world's own are left alone.",
        "Read frank in an ending (\"if\": \"frank\"), or take it out of gives.",
    ),
    c(
        "rule-no-examples",
        "check, words",
        "A rule with words to match has no examples of how people would say them, so nothing checks that ordinary wording reaches it.",
        "\"examples\": [\"ask Sam: how much, and from when?\", \"ask Sam: what should we charge?\"]",
    ),
    c(
        "standard-no-block",
        "check",
        "Standard's flow must have a block for each happening of the main course: it's what a standard agent does about it.",
        "when a test I didn't write fails:\n    edit tests/statement.rs: expect the new total",
    ),
    c(
        "standard-not-understood",
        "check",
        "One of Standard's own steps names nothing, falls to someone's plain answer, or matches no edit. If Standard's words aren't understood, nobody's are.",
        "Widen the rule it means, or reword the step.",
    ),
    c(
        "offer-out-of-order",
        "check",
        "An offer's if doesn't hold where someone writing Standard's flow a line at a time would reach it, so the editor wouldn't offer it there.",
        "Make its if hold just before that line.",
    ),
    c(
        "standard-undone",
        "check",
        "Standard's flow ends on an ending marked undone: the job not done. Standard should be sensible, not a straw man.",
        "Give Standard the flow a standard agent would write; kelve-author play --as standard shows one.",
    ),
    c(
        "no-undone-ending",
        "check",
        "No ending is marked undone, so the check can't tell doing nothing from doing the job.",
        "\"undone\": true on \"Done? I can’t find a fee anywhere.\"",
    ),
    c(
        "doing-nothing-passes",
        "check",
        "A flow of only say: Done. reaches an ending not marked undone: doing nothing passes.",
        "Put an ending first that holds when nothing was done: { \"if\": \"!fee\", \"undone\": true, … }",
    ),
    c(
        "whatif-unmet-by-standard",
        "check",
        "Standard's flow never meets what happens in a what-if, so for Standard that what-if shows nothing.",
        "Make the happening come on a step Standard takes, or accept that Standard never sees it.",
    ),
    c(
        "exclamation-mark",
        "check",
        "No exclamation marks in anything a person reads. (A show's emote ! is stage direction, and isn't checked.)",
        "\"Done!\" → \"Done.\"",
    ),
    c(
        "straight-quote",
        "check",
        "Shown text uses curly quotes and apostrophes. Code shown as it is keeps its own.",
        "\"it's\" → \"it’s\"",
    ),
    c(
        "american-spelling",
        "check",
        "kelve is written in British English.",
        "color → colour, organize → organise",
    ),
    c(
        "real-name",
        "check",
        "Nothing real is named: no company, product, service or person. names/deny.txt lists the ones to catch.",
        "\"Stripe\" → \"the payments library\"",
    ),
    c(
        "unknown-name",
        "check",
        "A capitalised word mid-sentence that isn't one of the task's people or files: perhaps a real name.",
        "Make it up, add it to people, or write it in lower case.",
    ),
    c(
        "dated",
        "check",
        "An episode's words have a year in them. Write the pattern, not the event.",
        "\"in 2026\" → leave it out.",
    ),
    c(
        "scaffold-text",
        "check",
        "A text still has the scaffold's TODO.",
        "Write what it says.",
    ),
    c(
        "brief-too-long",
        "check",
        "A brief is one or two short sentences, 30 words at most: what's going on, nothing more.",
        "\"Sam wants a late fee on overdue invoices, but hasn’t said how much or from when.\"",
    ),
    c(
        "brief-long",
        "check",
        "A brief over 25 words is worth another look.",
        "Cut what the legend already says.",
    ),
    c(
        "brief-about-flows",
        "check",
        "The brief and the legend say what's going on in the task's world, never how flows work.",
        "\"Write a step that…\" → say what's going on.",
    ),
    c(
        "small-too-big",
        "check",
        "A small task has one happening and one what-if at most.",
        "Make it medium, or take some out.",
    ),
    c(
        "example-missed",
        "words",
        "An example of people's wording doesn't reach its rule: it reaches no rule, or another one.",
        "Widen the rule's match (\"how much|charge|penalt\"), or move the example to not.",
    ),
    c(
        "example-shadowed",
        "words",
        "An example is taken by an earlier rule in the same list, so its own rule never sees it.",
        "Narrow the earlier rule's match or if, or move this rule above it.",
    ),
    c(
        "example-wrong-verb",
        "words",
        "An example is read as a different verb from its rule's list.",
        "\"rounding is off\" is a thought; write \"say: rounding is off\".",
    ),
    c(
        "example-state-impossible",
        "words",
        "A rule's if can't be made to hold, so its examples can't be tried.",
        "A flag and its ! can't both be needed.",
    ),
    c(
        "near-miss-reached",
        "words",
        "A near miss (not) reaches the rule it's meant to miss.",
        "Narrow the rule's match.",
    ),
    c(
        "beat-kind",
        "check",
        "An episode beat is one of a line told (say), a voice, or a fork.",
        "{ \"say\": \"Outside.\", \"show\": [] }",
    ),
    c(
        "beat-voice-unknown",
        "check",
        "A beat names a voice speaks hasn't got.",
        "One of hello, bye, likes, hates, wrong, praised.",
    ),
    c(
        "fork-needs-ways",
        "check",
        "A fork needs its named ways and Standard's.",
        "\"ways\": { \"asks\": […] }, \"standard\": […]",
    ),
    c(
        "fork-ways-are-lines",
        "check",
        "The beats in a fork's ways are lines told, each.",
        "{ \"say\": \"…\", \"show\": […] }",
    ),
    c(
        "end-unknown-fork",
        "check",
        "An episode ending turns on a fork it hasn't got.",
        "Use one of its forks' names.",
    ),
    c(
        "end-unknown-way",
        "check",
        "An episode ending turns on a way its fork hasn't got.",
        "standard, or one of the fork's ways.",
    ),
    c(
        "end-counts-too-many",
        "check",
        "An episode ending counts more forks than there are.",
        "\"standard\": the number of forks at most.",
    ),
    c(
        "last-end-has-condition",
        "check",
        "An episode's last ending must hold always.",
        "Take standard and ways out of the last one.",
    ),
    c(
        "episode-no-standard-end",
        "episode check",
        "No ending is for every fork going Standard's way: what a standard agent gets.",
        "{ \"standard\": 4, \"say\": \"…\" }",
    ),
    c(
        "episode-standard-misses-its-end",
        "episode check",
        "With every fork going Standard's way, the episode doesn't end on Standard's ending.",
        "Put Standard's ending first.",
    ),
    c(
        "episode-end-unreached",
        "episode check",
        "No way through an episode reaches this ending.",
        "Loosen what it needs, or the endings before it.",
    ),
    c(
        "episode-end-rare",
        "episode check",
        "Fewer than 2% of ways through reach this ending.",
        "Fine if meant; otherwise loosen it.",
    ),
    c(
        "episode-end-common",
        "episode check",
        "More than 70% of ways through reach this ending, so most people will only see it.",
        "Let more of what Dot learnt change how it ends.",
    ),
    c(
        "episode-fork-changes-nothing",
        "episode check",
        "However a fork goes, the same endings are reached.",
        "Fine if it only changes what's seen on the way.",
    ),
    c(
        "episode-unknown-fill",
        "episode check",
        "A {…} in an episode's words isn't one that fills in.",
        "{name}, {says}, {likes}, {hates}, {wrong} or {praised}.",
    ),
    c(
        "episode-no-flat-voice",
        "episode check",
        "hello or bye has no flat line, for Dot with no character.",
        "\"flat\": \"“I will now book a restaurant,” says {name}.\"",
    ),
    c(
        "episode-length",
        "episode check",
        "A way through takes less than 40 or more than 90 seconds, read at an easy pace.",
        "Cut beats, or add one.",
    ),
    c(
        "episode-too-many-ways",
        "episode check",
        "Too many ways through to play them all.",
        "Fewer forks, or fewer ways at each.",
    ),
];

pub fn explain(json: bool, code: Option<&str>) -> ExitCode {
    match code {
        None => {
            emit(json, &CODES, || {
                CODES
                    .iter()
                    .map(|c| format!("{:<34} {}", c.code, c.from))
                    .collect::<Vec<_>>()
                    .join("\n")
            });
            ExitCode::SUCCESS
        }
        Some(code) => match CODES.iter().find(|c| c.code == code) {
            Some(c) => {
                emit(json, c, || {
                    format!(
                        "{} (from {})\n\n{}\n\nFor example: {}",
                        c.code, c.from, c.story, c.example
                    )
                });
                ExitCode::SUCCESS
            }
            None => {
                misuse(
                    json,
                    &format!("There's no code {code}. kelve-author explain lists them all."),
                );
                ExitCode::from(2)
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Every code the checks can give is explained.
    #[test]
    fn every_code_is_explained() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let files = [
            root.join("src/check.rs"),
            root.join("src/lint.rs"),
            root.join("src/words.rs"),
            root.join("src/episode.rs"),
            root.join("../core/src/task.rs"),
            root.join("../core/src/task/episode.rs"),
        ];
        let not_codes = ["a-flaky-test", "kelve-author", "stand-in", "what-ifs"];
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            for piece in text.split('"').skip(1).step_by(2) {
                let code_like = piece.contains('-')
                    && piece.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                    && !piece.starts_with('-')
                    && !piece.ends_with('-');
                if code_like && !not_codes.contains(&piece) {
                    assert!(
                        CODES.iter().any(|c| c.code == piece),
                        "{piece} (in {}) isn't explained",
                        f.display()
                    );
                }
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for c in CODES {
            assert!(seen.insert(c.code), "{} is explained twice", c.code);
        }
    }
}
