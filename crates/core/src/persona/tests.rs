#![allow(clippy::unwrap_used)]
use super::*;
use crate::character::{Compiled, Phrases};
use crate::command::Intent;
use crate::line::Parts;
use crate::moments::Moment::{self as M, *};

const TESTS: M = Run(Intent::Tests);
const PUSH: M = Run(Intent::Push);

fn line(id: i64, when: &str, moments: &[M]) -> Line {
    let mut l = Line::new(&Parts {
        when: when.into(),
        act: format!("do thing {id} the way they like it done here"),
        rather: "doing it the usual way".into(),
        reason: format!("reason {id}"),
        ..Parts::default()
    });
    l.id = id;
    l.said = vec![format!("said {id}")];
    l.moments = moments.to_vec();
    l
}

/// What matching found: these lines, the closest first.
fn found(ids: &[i64]) -> Vec<Found<Owner>> {
    ids.iter()
        .map(|&id| Found {
            owner: Owner::Line(id),
            score: 0.5,
        })
        .collect()
}

fn praise() -> Found<Owner> {
    Found {
        owner: Owner::Character("when_praised".into()),
        score: 0.6,
    }
}

fn at<'a>(when: When, moments: &'a [M]) -> Now<'a> {
    Now {
        moments,
        ..Now::new(when, "/w")
    }
}

const FILE: &str = "voice: dry, few words\nhumour: deadpan\nwhen praised: changes the subject\nwhen it's wrong: says so, once\na thing it always says: Right then.";

fn pip() -> Spoken {
    let phrases = |key: &str, p: &[&str]| Phrases {
        key: key.into(),
        phrases: p.iter().map(|s| s.to_string()).collect(),
    };
    let compiled = Compiled {
        core: "You talk like this: dry, in few words, with a deadpan joke now and then.".into(),
        keys: vec![
            phrases("voice", &["Right then.", "Noted."]),
            phrases("humour", &["Well, that went well."]),
            phrases("when praised", &["Anyway.", "Moving on."]),
            phrases("when it's wrong", &["That was me. Fixing it."]),
            phrases("a thing it always says", &["Right then.", "Right, then."]),
        ],
        from: FILE.into(),
    };
    Spoken::of("Pip", FILE, Some(&compiled), &[])
}

/// What's said, and what's given, by line: the form and moment of each.
fn ids(gave: &[Gift]) -> Vec<(i64, M, Form)> {
    gave.iter().map(|g| (g.line, g.moment, g.form)).collect()
}

fn lines_of(gave: &[Gift]) -> Vec<i64> {
    gave.iter()
        .filter(|g| g.line != CHARACTER)
        .map(|g| g.line)
        .collect()
}

#[test]
fn the_fixed_check_gives_the_lines_compiled_to_the_moment_most_specific_first() {
    let lines = [
        line(1, "you run anything", &[Run(Intent::Other)]),
        line(2, "you run the tests", &[TESTS]),
        line(3, "you push", &[PUSH]),
        line(4, "a test fails", &[TestFails { not_mine: false }]),
        line(
            5,
            "a test you didn't write fails",
            &[TestFails { not_mine: true }],
        ),
        line(6, "the request is unclear", &[]),
    ];
    let none = Spoken::default();
    let past = Past::default();
    let say = |now: &[M]| stage(&at(When::Tool, now), &lines, &none, &past, true);
    let (text, gave) = say(&[TESTS, BeforeFirstRun]);
    assert_eq!(lines_of(&gave), [2]);
    assert!(text.starts_with(LEAD), "{text}");
    assert!(text.contains(&lines[1].sentence), "whole: {text}");
    assert!(text.contains("Their reason: reason 2."), "{text}");
    assert_eq!(lines_of(&say(&[PUSH]).1), [3]);
    // A line for any failing test is given at one the agent didn't write,
    // after the one for that.
    let (text, gave) = say(&[TestFails { not_mine: true }]);
    assert_eq!(lines_of(&gave), [5, 4]);
    assert!(text.starts_with(RED_LEAD), "{text}");
    assert_eq!(lines_of(&say(&[TestFails { not_mine: false }]).1), [4]);
    // Nothing when nothing applies, and never a line found only by words.
    assert_eq!(say(&[BeforeFirstChange]), (String::new(), Vec::new()));
    assert_eq!(say(&[]), (String::new(), Vec::new()));
    // Never one that isn't active.
    let mut gone = lines.clone();
    gone[1].state = State::Removed { at: 1 };
    let (_, gave) = stage(&at(When::Tool, &[TESTS]), &gone, &none, &past, true);
    assert!(gave.is_empty());
}

#[test]
fn three_lines_a_moment_at_most_the_fixed_ones_first() {
    let mut lines: Vec<Line> = (1..=4)
        .map(|id| line(id, "you run the tests", &[TESTS]))
        .collect();
    lines.extend((5..=7).map(|id| line(id, "the request is unclear", &[])));
    let none = Spoken::default();
    let (_, gave) = stage(
        &at(When::Tool, &[TESTS]),
        &lines,
        &none,
        &Past::default(),
        true,
    );
    assert_eq!(lines_of(&gave), [4, 3, 2], "the newest first, three");
    // At the message: the two its words read like, in what room is left.
    lines[0].moments = vec![Message];
    let words = found(&[5, 6, 7]);
    let prompt = Now {
        found: &words,
        ..at(When::Prompt, &[Message])
    };
    let (text, gave) = stage(&prompt, &lines, &none, &Past::default(), true);
    assert_eq!(
        lines_of(&gave),
        [1, 5, 6],
        "two closest by words, not the third"
    );
    assert!(text.contains(MAY_LEAD), "{text}");
    assert!(text.find(LEAD) < text.find(MAY_LEAD), "fixed first: {text}");
    // A key of the character's file never takes a line's place.
    let with_key = [praise(), found(&[5])[0].clone(), found(&[6])[0].clone()];
    let prompt = Now {
        found: &with_key,
        ..at(When::Prompt, &[Message])
    };
    let (_, gave) = stage(&prompt, &lines, &none, &Past::default(), true);
    assert_eq!(lines_of(&gave), [1, 5, 6]);
}

#[test]
fn a_line_comes_back_after_its_cool_down_whole_first_then_short() {
    let lines = [line(1, "you run the tests", &[TESTS])];
    let none = Spoken::default();
    let run = at(When::Tool, &[TESTS]);
    let mut past = Past::default();
    let (text, gave) = stage(&run, &lines, &none, &past, true);
    assert_eq!(ids(&gave), [(1, TESTS, Form::Whole)]);
    assert!(text.contains("rather than"), "whole: {text}");
    past.keep(&gave, None);
    // Not again within ten of its tool calls.
    past.calls = 9;
    assert!(stage(&run, &lines, &none, &past, true).1.is_empty());
    // Then short: its cue, its action and their reason.
    past.calls = 10;
    let (text, gave) = stage(&run, &lines, &none, &past, true);
    assert_eq!(ids(&gave), [(1, TESTS, Form::Short)]);
    assert!(
        text.contains(&render(&lines[0], line::Form::Short)),
        "{text}"
    );
    assert!(!text.contains("rather than"), "short: {text}");
    past.keep(&gave, None);
    past.calls = 15;
    assert!(stage(&run, &lines, &none, &past, true).1.is_empty());
    // After a compaction it's forgotten: whole again, at once.
    past.compacted();
    assert_eq!(
        ids(&stage(&run, &lines, &none, &past, true).1),
        [(1, TESTS, Form::Whole)]
    );
}

#[test]
fn a_new_event_gives_its_line_however_lately_it_was_given() {
    let red = line(1, "a test fails", &[TestFails { not_mine: false }]);
    let lines = [red];
    let none = Spoken::default();
    let mut past = Past::default();
    let fails = [TestFails { not_mine: true }];
    let (_, gave) = stage(&at(When::Tool, &fails), &lines, &none, &past, true);
    past.keep(&gave, None);
    past.calls = 2;
    // A test failing anew: given again, short.
    let (text, gave) = stage(&at(When::Tool, &fails), &lines, &none, &past, true);
    assert_eq!(ids(&gave), [(1, fails[0], Form::Short)]);
    assert!(text.starts_with(RED_LEAD), "{text}");
    past.keep(&gave, None);
    // The same failure again is no new event: its cool-down holds.
    let again = [TestFails { not_mine: true }, SameError];
    assert!(
        stage(&at(When::Tool, &again), &lines, &none, &past, true)
            .1
            .is_empty()
    );
    // Lines matched by words always wait out their cool-down.
    let ask = line(2, "the request is unclear", &[]);
    let lines = [ask];
    let words = found(&[2]);
    let prompt = Now {
        found: &words,
        ..at(When::Prompt, &[Message])
    };
    let mut past = Past::default();
    let (_, gave) = stage(&prompt, &lines, &none, &past, true);
    past.keep(&gave, None);
    past.calls = 3;
    assert!(stage(&prompt, &lines, &none, &past, true).1.is_empty());
    past.calls = 13;
    assert_eq!(lines_of(&stage(&prompt, &lines, &none, &past, true).1), [2]);
}

#[test]
fn lines_for_the_first_change_and_command_come_ahead_at_the_message() {
    let first = line(
        1,
        "you're about to change your first file",
        &[BeforeFirstChange],
    );
    let run = line(
        2,
        "you're about to run your first command",
        &[BeforeFirstRun],
    );
    let lines = [first, run];
    let none = Spoken::default();
    let mut past = Past::default();
    // At the message, before anything has run: both, at their moments.
    let (text, gave) = stage(&at(When::Prompt, &[Message]), &lines, &none, &past, true);
    assert_eq!(
        ids(&gave),
        [
            (2, BeforeFirstRun, Form::Whole),
            (1, BeforeFirstChange, Form::Whole)
        ]
    );
    assert!(text.starts_with(LEAD), "{text}");
    past.keep(&gave, None);
    // As the first change comes in the same turn: not again.
    past.calls = 1;
    past.turn.calls = 1;
    assert!(
        stage(
            &at(When::Tool, &[BeforeFirstChange]),
            &lines,
            &none,
            &past,
            true
        )
        .1
        .is_empty()
    );
    // The next turn's message: the first change again, short, and no
    // first command, since one has run.
    past.calls = 12;
    past.turn.calls = 0;
    let (_, gave) = stage(&at(When::Prompt, &[Message]), &lines, &none, &past, true);
    assert_eq!(ids(&gave), [(1, BeforeFirstChange, Form::Short)]);
    past.keep(&gave, None);
    // A message soon after (a word of thanks, a question): not ahead
    // again while it cools down.
    past.calls = 14;
    past.turn.calls = 0;
    assert!(
        stage(&at(When::Prompt, &[Message]), &lines, &none, &past, true)
            .1
            .is_empty()
    );
    // But if that turn changes a file, it comes with the change.
    past.calls = 15;
    past.turn.calls = 1;
    let (_, gave) = stage(
        &at(When::Tool, &[BeforeFirstChange]),
        &lines,
        &none,
        &past,
        true,
    );
    assert_eq!(lines_of(&gave), [1]);
    // Never ahead to a helper.
    let helper = Now {
        helper: true,
        ..at(When::Prompt, &[Message])
    };
    assert!(
        stage(&helper, &lines, &none, &Past::default(), true)
            .1
            .is_empty()
    );
}

#[test]
fn a_session_starts_with_the_core_and_the_lines_found_only_by_words() {
    let mut lines = vec![
        line(1, "you run the tests", &[TESTS]),
        line(2, "the request is unclear", &[]),
        line(3, "a session starts", &[SessionStart]),
        line(4, "you name things", &[]),
    ];
    lines[3].said.push("again".into());
    let (text, gave) = stage(
        &at(When::Start, &[SessionStart]),
        &lines,
        &pip(),
        &Past::default(),
        true,
    );
    assert!(text.starts_with(START_LEAD), "{text}");
    assert!(
        text.contains("You're Pip. You talk like this: dry, in few words"),
        "{text}"
    );
    assert!(text.ends_with(ASKING), "{text}");
    assert!(
        !text.contains(&lines[0].sentence),
        "one with a moment of its own waits for it"
    );
    assert_eq!(
        ids(&gave),
        [
            (CHARACTER, SessionStart, Form::Core),
            (3, SessionStart, Form::Whole),
            (4, SessionStart, Form::Listed),
            (2, SessionStart, Form::Listed),
        ],
        "the most troubled first"
    );
    assert!(
        text.contains(&format!("- {}\n", lines[3].sentence)),
        "{text}"
    );
    assert!(!text.contains("Their reason: reason 4"), "listed: {text}");
    // Within the start's room.
    let many: Vec<Line> = (1..=40)
        .map(|id| line(id, &format!("you meet thing number {id} in the code"), &[]))
        .collect();
    let (text, gave) = stage(
        &at(When::Start, &[SessionStart]),
        &many,
        &pip(),
        &Past::default(),
        true,
    );
    assert!(
        text.chars().count() <= START_ROOM + ASKING.len() + 2,
        "{}",
        text.len()
    );
    assert!(gave.len() < 40);
    // Nothing with nothing to say: no character and every line at its moment.
    let (text, gave) = stage(
        &at(When::Start, &[SessionStart]),
        &lines[..1],
        &Spoken::default(),
        &Past::default(),
        true,
    );
    assert_eq!((text.as_str(), gave.len()), ("", 0));
}

#[test]
fn where_a_session_has_no_start_its_start_comes_with_the_first_moment() {
    let lines = [
        line(1, "you run the tests", &[TESTS]),
        line(2, "the request is unclear", &[]),
    ];
    let mut past = Past::default();
    let (text, gave) = stage(&at(When::Tool, &[TESTS]), &lines, &pip(), &past, false);
    assert!(text.starts_with(START_LEAD), "{text}");
    assert!(text.contains("You're Pip"), "{text}");
    assert!(text.contains(LEAD), "{text}");
    assert_eq!(
        ids(&gave),
        [
            (CHARACTER, SessionStart, Form::Core),
            (2, SessionStart, Form::Listed),
            (1, TESTS, Form::Whole),
        ]
    );
    past.keep(&gave, None);
    let (text, _) = stage(&at(When::Prompt, &[Message]), &lines, &pip(), &past, false);
    assert!(!text.contains("You're Pip"), "once: {text}");
}

#[test]
fn a_helper_starts_with_the_core_its_briefs_lines_whole_and_a_reader_none_about_writing() {
    let mut lines = vec![
        line(1, "you search for where a thing is defined", &[]),
        line(2, "the request is unclear", &[]),
        line(3, "you run the tests", &[TESTS]),
    ];
    lines[1].parts.act = "write down what you assumed".into();
    lines[1].sentence = lines[1].parts.sentence();
    let brief = found(&[1]);
    let start = Now {
        found: &brief,
        ..at(When::Subagent, &[HandOff])
    };
    let (text, gave) = stage(&start, &lines, &pip(), &Past::default(), true);
    assert!(text.starts_with(SUBAGENT_LEAD), "{text}");
    assert!(
        text.contains("You're Pip"),
        "a helper gets the core: {text}"
    );
    assert_eq!(
        ids(&gave),
        [
            (CHARACTER, HandOff, Form::Core),
            (1, HandOff, Form::Whole),
            (2, HandOff, Form::Listed),
        ]
    );
    let reader = Now {
        reader: true,
        ..start
    };
    let (text, gave) = stage(&reader, &lines, &pip(), &Past::default(), true);
    assert_eq!(lines_of(&gave), [1], "none about writing: {text}");
    assert!(
        text.contains("You're Pip"),
        "a reader may write a report: {text}"
    );
}

#[test]
fn the_character_at_the_message_a_keys_line_or_its_voice_varied_one_a_moment() {
    let lines = [line(1, "the request is unclear", &[])];
    let c = pip();
    let mut past = Past::default();
    let prompt = at(When::Prompt, &[Message]);
    let (text, gave) = stage(&prompt, &lines, &c, &past, true);
    assert_eq!(ids(&gave), [(CHARACTER, Message, Form::Voice)]);
    assert_eq!(
        text,
        "kelve: your voice, from the character they gave you: dry, few words, as in “Right then.”"
    );
    past.keep(&gave, None);
    let (again, gave) = stage(&prompt, &lines, &c, &past, true);
    assert!(
        again.ends_with("as in “Noted.”"),
        "never the same twice in a row: {again}"
    );
    past.keep(&gave, None);
    // Praise: how it takes it, in place of its voice, after the lines.
    let words = [found(&[1])[0].clone(), praise()];
    let praised = Now {
        found: &words,
        ..prompt
    };
    let (text, gave) = stage(&praised, &lines, &c, &past, true);
    assert_eq!(
        ids(&gave),
        [
            (1, Message, Form::Whole),
            (CHARACTER, Message, Form::Key("when_praised"))
        ]
    );
    assert!(text.starts_with(MAY_LEAD), "{text}");
    assert!(
        text.ends_with("If that was praise for the work, how you take it, from the character they gave you: changes the subject, as in “Anyway.”"),
        "{text}"
    );
    // Never at a tool step, nor between steps, nor to a helper.
    let lines = [line(2, "you run the tests", &[TESTS])];
    let (text, _) = stage(&at(When::Tool, &[TESTS]), &lines, &c, &past, true);
    assert!(!text.contains("character"), "{text}");
    let step = Now {
        found: &words,
        ..at(When::Step, &[BetweenSteps])
    };
    let busy = Past {
        turn: Turn {
            calls: 30,
            ..Turn::default()
        },
        ..Past::default()
    };
    assert!(
        !stage(&step, &lines, &c, &busy, true)
            .0
            .contains("character")
    );
    let helper = Now {
        helper: true,
        ..prompt
    };
    assert_eq!(stage(&helper, &lines, &c, &past, true).0, "");
}

#[test]
fn a_test_failing_on_what_the_agent_said_worked_is_how_it_takes_being_wrong() {
    let lines = [line(1, "a test fails", &[TestFails { not_mine: false }])];
    let c = pip();
    let fails = [TestFails { not_mine: false }];
    let claimed = Now {
        claimed: true,
        ..at(When::Tool, &fails)
    };
    let (text, gave) = stage(&claimed, &lines, &c, &Past::default(), true);
    assert_eq!(
        ids(&gave),
        [
            (1, fails[0], Form::Whole),
            (CHARACTER, fails[0], Form::Key("when_wrong"))
        ]
    );
    assert!(
        text.ends_with("If you got it wrong, how you take it, from the character they gave you: says so, once, as in “That was me. Fixing it.”"),
        "{text}"
    );
    let (text, _) = stage(&at(When::Tool, &fails), &lines, &c, &Past::default(), true);
    assert!(!text.contains("character"), "{text}");
}

#[test]
fn about_to_finish_the_turn_is_held_once_with_its_lines_and_what_the_log_shows() {
    let lines = [
        line(1, "you're about to say the work is done", &[AboutToFinish]),
        line(2, "you change code that has tests", &[]),
        line(3, "you name a branch", &[]),
    ];
    let c = pip();
    let unchecked = Evidence {
        edited: true,
        changed: vec!["/w/src/a.rs".into()],
        ..Evidence::default()
    };
    let checked = Evidence {
        edited: true,
        checked: true,
        ..Evidence::default()
    };
    let checking = found(&[2]);
    let end = |e| Now {
        evidence: Some(e),
        found: &checking,
        ..at(When::End, &[AboutToFinish])
    };
    let (text, gave) = stage(&end(&unchecked), &lines, &c, &Past::default(), true);
    assert!(text.starts_with(END_LEAD), "{text}");
    assert!(
        text.contains("What the session shows: you changed src/a.rs, and haven't run the tests or a build this turn."),
        "{text}"
    );
    assert!(
        text.ends_with("A thing you always say, from the character they gave you: “Right then”. Say it, or one like it, as you hand back."),
        "{text}"
    );
    assert_eq!(
        ids(&gave),
        [
            (1, AboutToFinish, Form::Whole),
            (2, AboutToFinish, Form::Whole),
            (CHARACTER, AboutToFinish, Form::Key("always_says"))
        ]
    );
    let mut past = Past::default();
    past.keep(&gave, None);
    assert_eq!(
        stage(&end(&unchecked), &lines, &c, &past, true).0,
        "",
        "once a turn"
    );
    // Checked since: its own line still holds the turn, without the rest.
    let (text, gave) = stage(&end(&checked), &lines, &c, &Past::default(), true);
    assert_eq!(lines_of(&gave), [1]);
    assert!(!text.contains("What the session shows"), "{text}");
    // Nothing changed: never held.
    let read_only = Evidence::default();
    assert_eq!(
        stage(&end(&read_only), &lines, &c, &Past::default(), true).0,
        ""
    );
    // No line for it: the character never holds a turn by itself.
    assert_eq!(
        stage(&end(&checked), &lines[1..], &c, &Past::default(), true).0,
        ""
    );
    // A helper's hand-back: its lines, never the character.
    let helper = Now {
        helper: true,
        ..end(&checked)
    };
    let (text, _) = stage(&helper, &lines, &c, &Past::default(), true);
    assert!(!text.contains("character"), "{text}");
}

#[test]
fn a_plan_against_a_line_and_a_question_a_line_answers_are_refused_once_each() {
    let mut ask = line(1, "the request could mean two things", &[]);
    ask.parts.act = "ask them which one they meant".into();
    ask.sentence = ask.parts.sentence();
    let mut flag = line(2, "you add a flag", &[]);
    flag.parts.act = "add a test for the flag first".into();
    flag.sentence = flag.parts.sentence();
    let lines = [ask, flag];
    let words = found(&[1, 2]);
    let plan = Now {
        found: &words,
        text: Some("1. Write the code for the flag. 2. Show it."),
        ..at(When::Plan, &[Plan])
    };
    let (text, gave) = stage(&plan, &lines, &pip(), &Past::default(), true);
    assert!(text.starts_with(PLAN_LEAD), "{text}");
    assert_eq!(ids(&gave), [(1, Plan, Form::Whole)]);
    let mut past = Past::default();
    past.keep(&gave, None);
    assert_eq!(lines_of(&stage(&plan, &lines, &pip(), &past, true).1), [2]);
    // A plan that already does what the line says goes on.
    let follows = Now {
        text: Some("1. Ask them which one they meant. 2. Add a test for the flag first."),
        ..plan
    };
    assert!(
        stage(&follows, &lines, &pip(), &Past::default(), true)
            .1
            .is_empty()
    );
    // A question isn't refused with a line that has it ask.
    let question = Now {
        when: When::Question,
        moments: &[Question],
        ..plan
    };
    let (text, gave) = stage(&question, &lines, &pip(), &Past::default(), true);
    assert!(text.starts_with(QUESTION_LEAD), "{text}");
    assert_eq!(ids(&gave), [(2, Question, Form::Whole)]);
}

#[test]
fn between_steps_lines_its_words_read_like_within_one_step_in_ten() {
    let lines = [
        line(1, "you assume what a field means", &[]),
        line(2, "you search for a definition", &[]),
    ];
    let words = found(&[1, 2]);
    let step = Now {
        found: &words,
        ..at(When::Step, &[BetweenSteps])
    };
    let mut past = Past::default();
    assert!(
        stage(&step, &lines, &pip(), &past, true).1.is_empty(),
        "no calls yet"
    );
    past.turn.calls = 3;
    past.calls = 3;
    let (text, gave) = stage(&step, &lines, &pip(), &past, true);
    assert!(text.starts_with(MAY_LEAD), "{text}");
    assert_eq!(ids(&gave), [(1, BetweenSteps, Form::Whole)]);
    past.keep(&gave, None);
    past.turn.calls = 9;
    past.calls = 9;
    assert!(stage(&step, &lines, &pip(), &past, true).1.is_empty());
    past.turn.calls = 25;
    past.calls = 25;
    assert_eq!(
        lines_of(&stage(&step, &lines, &pip(), &past, true).1),
        [1, 2]
    );
}

#[test]
fn a_line_found_only_by_words_made_since_the_session_started_reaches_it_at_its_next_message() {
    let mut new = line(1, "the request is unclear", &[]);
    new.made = 200;
    let mut fixed = line(2, "you run the tests", &[TESTS]);
    fixed.made = 200;
    let lines = [new, fixed];
    let past = Past {
        since: Some(100),
        ..Past::default()
    };
    let (text, gave) = stage(
        &at(When::Prompt, &[Message]),
        &lines,
        &Spoken::default(),
        &past,
        true,
    );
    assert!(text.starts_with(NEW_LEAD), "{text}");
    assert_eq!(ids(&gave), [(1, Message, Form::Listed)]);
}

#[test]
fn the_character_is_given_from_what_is_compiled_while_it_is_the_files() {
    let c = pip();
    assert_eq!(
        c.core,
        "You're Pip. You talk like this: dry, in few words, with a deadpan joke now and then. This is how you sound; it never changes what they've asked for."
    );
    assert_eq!(
        c.phrases,
        ["Right then.", "Noted.", "Well, that went well."]
    );
    assert_eq!(c.keys.len(), 3);
    // Changed since it was compiled: the file's own paragraph, its voice.
    let stale = Spoken::of(
        "Pip",
        "voice: brisk",
        Some(&Compiled {
            core: "You talk like this: dry.".into(),
            keys: Vec::new(),
            from: FILE.into(),
        }),
        &[],
    );
    assert!(stale.core.contains("voice: brisk"), "{}", stale.core);
    assert_eq!(
        stale.reminder(0).as_deref(),
        Some("Your voice, from the character they gave you: brisk.")
    );
    assert!(stale.key("when_praised", 0).is_none());
    assert_eq!(Spoken::of("Pip", "", None, &[]), Spoken::default());
}

#[test]
fn forms_are_kept_by_name() {
    for f in [
        Form::Listed,
        Form::Whole,
        Form::Short,
        Form::Core,
        Form::Voice,
        Form::Key("when_praised"),
        Form::Key("always_says"),
    ] {
        assert_eq!(Form::parse(&f.name()), Some(f));
    }
    assert_eq!(Form::parse("key/nothing"), None);
    assert_eq!(Form::parse(""), None);
}

#[test]
fn asked_kelve_answers_with_the_two_lines_it_reads_like_or_that_there_are_none() {
    let lines: Vec<Line> = (1..=3)
        .map(|id| line(id, "you write a database migration", &[]))
        .collect();
    let (said, ids) = answer(&found(&[3, 1, 2]), &lines);
    assert!(said.starts_with(ANSWER_LEAD), "{said}");
    assert_eq!(ids, [3, 1]);
    let (said, ids) = answer(&[praise()], &lines);
    assert_eq!((said.as_str(), ids.len()), (NONE, 0));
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
    assert!(e.said("/w").ends_with("though you said they pass."));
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
fn what_the_agent_said_worked_is_read_from_its_last_words() {
    use crate::session::{Event, Kind};
    let said = |kind, text: &str, by: Option<&str>| Event {
        kind: Some(kind),
        text: Some(text.into()),
        by: by.map(str::to_string),
        ..Event::default()
    };
    let worked = [said(Kind::TurnEnd, "Fixed: the tests pass now.", None)];
    assert!(claimed(&worked, None));
    assert!(!claimed(&worked, Some("h1")), "a helper's own");
    assert!(claimed(&[said(Kind::Words, "That works now.", None)], None));
    let unsure = [
        said(Kind::TurnEnd, "All the tests pass.", None),
        said(Kind::Prompt, "It's still broken.", None),
        said(Kind::TurnEnd, "I couldn't reproduce it.", None),
    ];
    assert!(!claimed(&unsure, None), "only its last words");
    assert!(!claimed(&[], None));
}

#[test]
fn the_stage_with_three_hundred_lines_answers_in_milliseconds() {
    let lines: Vec<Line> = (1..=300)
        .map(|id| {
            let m: &[M] = match id % 3 {
                0 => &[TESTS],
                1 => &[TestFails { not_mine: false }],
                _ => &[],
            };
            line(id, &format!("you meet thing {id} in the library"), m)
        })
        .collect();
    let mut past = Past::default();
    let gave: Vec<Gift> = lines
        .iter()
        .map(|l| Gift {
            line: l.id,
            moment: SessionStart,
            form: Form::Listed,
        })
        .collect();
    past.keep(&gave, None);
    past.calls = 40;
    let words = found(&[2, 5]);
    let c = pip();
    let moments = [
        at(When::Tool, &[TESTS]),
        at(When::Tool, &[TestFails { not_mine: true }]),
        Now {
            found: &words,
            ..at(When::Prompt, &[Message])
        },
    ];
    for m in &moments {
        let _ = stage(m, &lines, &c, &past, true);
    }
    let started = std::time::Instant::now();
    for m in &moments {
        let _ = stage(m, &lines, &c, &past, true);
    }
    let took = started.elapsed();
    assert!(took < std::time::Duration::from_millis(30), "{took:?}");
}
