//! What the editor offers at the caret, faint, once the person pauses: the
//! rest of a word (a verb, a form, a file, a person, a happening after
//! `when`), or on an empty line Standard Co.'s next step from wherever the flow
//! has got to. That answers the blank page: tab, return, tab, return writes
//! Standard Co.'s flow, and where the person would do otherwise, they type.

use crate::flow::{Keyword, Line, LineKind, Verb, norm, parse, read};
use crate::task::Task;
use crate::world::{Course, Trigger, run, trigger_of};

/// What a line is for telling whether a step is already in the flow: its
/// verb and what it's used on, or a block's keyword.
fn sig(l: &Line) -> String {
    if l.kind == LineKind::Head {
        return l.keyword.map_or("", |k| k.name()).to_string();
    }
    let on = l.file.as_deref().or(l.who.as_deref()).unwrap_or("");
    format!("{}:{}", l.verb.map_or("", |v| v.name()), on.to_lowercase())
}

/// Whether `full` starts with `typed`, case ignored, and goes on past it:
/// what follows, if so.
fn rest_of<'a>(full: &'a str, typed: &str) -> Option<&'a str> {
    let mut f = full.char_indices();
    for t in typed.chars() {
        let (_, c) = f.next()?;
        if !c.to_lowercase().eq(t.to_lowercase()) {
            return None;
        }
    }
    let at = f.next().map(|(i, _)| i)?;
    Some(&full[at..])
}

/// The first of `list` that `word` begins, case ignored, and is longer.
fn begun<'a>(list: &[&'a str], word: &str) -> Option<&'a str> {
    list.iter().copied().find(|x| rest_of(x, word).is_some())
}

/// What to offer after the caret, on line `line` (from 1) of `text`, where
/// `before` is that line up to the caret, and the caret is at its end: the
/// letters to add, or nothing.
pub fn offer(task: &Task, text: &str, line: u32, before: &str) -> String {
    let n = (line.max(1) - 1) as usize;
    let names = task.names();
    let flow = parse(text, &names);
    let lead_len = before
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .count();
    let typed = before.trim_start_matches([' ', '\t']);
    // The block the caret is in, by indentation.
    let mut inside: Option<&Line> = None;
    if lead_len > 0 {
        for l in flow.lines.iter().take(n).rev() {
            if matches!(l.kind, LineKind::Blank | LineKind::Note) {
                continue;
            }
            if l.indent < lead_len {
                if l.kind == LineKind::Head {
                    inside = Some(l);
                }
                break;
            }
        }
    }
    let others = || {
        flow.lines
            .iter()
            .enumerate()
            .filter(move |(i, _)| *i != n)
            .map(|(_, l)| l)
    };
    let mine: Vec<String> = others()
        .filter(|l| l.kind == LineKind::Step)
        .map(sig)
        .collect();
    let next_standard = || -> String {
        if let Some(head) = inside {
            if head.keyword == Some(Keyword::When) {
                let Some(e) = task.happening_for(&head.condition) else {
                    return String::new();
                };
                let start = head.number.unwrap_or(0) as usize;
                let have: Vec<String> = flow
                    .lines
                    .iter()
                    .enumerate()
                    .skip(start)
                    .filter(|(_, l)| !matches!(l.kind, LineKind::Blank | LineKind::Note))
                    .take_while(|(_, l)| l.indent > head.indent)
                    .filter(|(i, _)| *i != n)
                    .map(|(_, l)| norm(&l.raw))
                    .collect();
                return task
                    .offer(e)
                    .1
                    .into_iter()
                    .find(|s| !have.contains(&norm(s)))
                    .unwrap_or_default();
            }
            let done = head.keyword == Some(Keyword::Before)
                && trigger_of(&head.condition) == Some(Trigger::Say);
            return if done {
                task.offers.before.clone().unwrap_or_default()
            } else {
                String::new()
            };
        }
        // The flow is run quietly without the caret's line, and the first of
        // Standard Co.'s steps that still wants doing is the one.
        let rest: Vec<&str> = text
            .split('\n')
            .enumerate()
            .map(|(i, l)| if i == n { "" } else { l })
            .collect();
        let quiet = run(task, &rest.join("\n"), &Course::default());
        let holds = |cond: &str| {
            cond.split(' ')
                .filter(|c| !c.is_empty())
                .all(|c| match c.strip_prefix('!') {
                    Some(f) => !quiet.flags.iter().any(|x| x == f),
                    None => quiet.flags.iter().any(|x| x == c),
                })
        };
        let next = task
            .offers
            .next
            .iter()
            .find(|o| holds(&o.cond) && !mine.contains(&sig(&read(&o.step, None, &names).0)));
        if let Some(o) = next {
            return o.step.clone();
        }
        // Its last line, only when nothing else is left, at the foot.
        let below = text.split('\n').skip(n + 1).any(|l| !norm(l).is_empty());
        let said = others()
            .any(|l| l.kind == LineKind::Step && l.verb == Some(Verb::Say) && l.indent == 0);
        match last_say(task) {
            Some(end) if !below && !said && !quiet.done => end,
            _ => String::new(),
        }
    };
    if typed.is_empty() {
        return next_standard();
    }
    // Standard Co.'s next step, while what's typed is how it starts.
    let standard = next_standard();
    if let Some(r) = rest_of(&standard, typed) {
        return r.to_string();
    }
    // Where work can be handed off, `at once:`, from its first two letters.
    let hands = task.tools.is_empty() || task.tools.contains(&Verb::Hand);
    if hands
        && typed.chars().count() >= 2
        && let Some(r) = rest_of("at once:", typed)
    {
        return r.to_string();
    }
    // The first word: a verb the task gives, or a form.
    if typed.chars().all(|c| c.is_ascii_alphabetic()) {
        const ORDER: [&str; 14] = [
            "read",
            "run",
            "say",
            "search",
            "edit",
            "ask",
            "think",
            "when",
            "before",
            "after",
            "plan",
            "hand",
            "if",
            "otherwise",
        ];
        let given: Vec<&str> = ORDER
            .into_iter()
            .filter(|w| {
                Verb::named(w).is_none_or(|v| task.tools.is_empty() || task.tools.contains(&v))
            })
            .collect();
        let Some(w) = begun(&given, typed) else {
            return String::new();
        };
        let tail = match w {
            "say" | "think" => ": ",
            "otherwise" => ":",
            _ => " ",
        };
        return format!("{}{tail}", rest_of(w, typed).unwrap_or(""));
    }
    let Some((head, rest)) = first_word(typed) else {
        return String::new();
    };
    let fixed = |x: &str| rest_of(x, rest).map(str::to_string).unwrap_or_default();
    match head.as_str() {
        "when" => {
            let used: Vec<&str> = others()
                .filter(|l| l.kind == LineKind::Head && l.keyword == Some(Keyword::When))
                .filter_map(|l| task.happening_for(&l.condition))
                .map(|e| e.id.as_str())
                .collect();
            // Then, where work can be handed off, the blocks about helpers.
            let helpers = ["you hand work off:", "a helper reports back:"]
                .into_iter()
                .filter(|_| hands)
                .map(str::to_string);
            return task
                .happens
                .iter()
                .filter(|e| !used.contains(&e.id.as_str()))
                .map(|e| format!("{}:", e.when))
                .chain(helpers)
                .find_map(|x| rest_of(&x, rest).map(str::to_string))
                .unwrap_or_default();
        }
        "hand" if task.helpers().next().is_none() => return fixed("a helper: "),
        "before" => return fixed("saying done:"),
        "after" => return fixed("every edit:"),
        "if" if task.tests.is_some() => return fixed("the tests pass:"),
        "if" => return String::new(),
        _ => {}
    }
    let word = rest.rsplit([' ', '\t']).next().unwrap_or(rest);
    let first = rest == word;
    let files: Vec<&str> = task.files.iter().map(|f| f.name.as_str()).collect();
    if (head == "read" || head == "edit") && first {
        if word.is_empty() {
            let unread = files
                .iter()
                .find(|f| !mine.contains(&format!("read:{}", f.to_lowercase())));
            return match unread {
                Some(f) if head == "read" => f.to_string(),
                _ => String::new(),
            };
        }
        let shortest = |pick: &dyn Fn(&str) -> bool| {
            files
                .iter()
                .copied()
                .filter(|f| pick(f))
                .min_by_key(|f| f.chars().count())
        };
        let f = shortest(&|f| rest_of(f, word).is_some() || f.eq_ignore_ascii_case(word)).or_else(
            || {
                shortest(&|f| {
                    let tail = f.rsplit('/').next().unwrap_or(f);
                    rest_of(tail, word).is_some() || tail.eq_ignore_ascii_case(word)
                })
            },
        );
        let colon = if head == "edit" { ": " } else { "" };
        return match f {
            Some(f) => match rest_of(f, word) {
                Some(r) => format!("{r}{colon}"),
                None if f.eq_ignore_ascii_case(word) => colon.to_string(),
                None => String::new(),
            },
            None => String::new(),
        };
    }
    if (head == "ask" || head == "hand") && first {
        let people: Vec<&str> = task
            .people
            .iter()
            .filter(|p| p.helper == (head == "hand"))
            .map(|p| p.name.as_str())
            .collect();
        if word.is_empty() {
            return people.first().map(|p| format!("{p}: ")).unwrap_or_default();
        }
        return begun(&people, word)
            .and_then(|p| rest_of(p, word))
            .map(|r| format!("{r}: "))
            .unwrap_or_default();
    }
    if head == "run" && first && task.tests.is_some() {
        return fixed("the tests");
    }
    if word.contains(['.', '/']) && word.chars().count() >= 2 {
        return begun(&files, word)
            .and_then(|f| rest_of(f, word))
            .map(str::to_string)
            .unwrap_or_default();
    }
    String::new()
}

/// A line's first word, in lower case, and what follows it after its spaces
/// or colon: `ask Sam: x` is `ask` and `Sam: x`.
/// What to offer after the caret in the one line of what the agent should
/// have done instead, under a line of a session in the log, as the
/// sandbox's editor offers in a task: the rest of a verb; after `read` or
/// `edit`, of a file the session read or edited; after `ask`, of `you: `.
pub fn offer_instead(files: &[String], before: &str) -> String {
    const VERBS: [&str; 9] = [
        "read", "run", "say", "search", "edit", "ask", "think", "plan", "hand",
    ];
    let typed = before.trim_start_matches([' ', '\t']);
    if typed.is_empty() {
        return String::new();
    }
    if typed.chars().all(|c| c.is_ascii_alphabetic()) {
        let Some(w) = begun(&VERBS, typed) else {
            return String::new();
        };
        let tail = if matches!(w, "say" | "think") {
            ": "
        } else {
            " "
        };
        return format!("{}{tail}", rest_of(w, typed).unwrap_or(""));
    }
    let Some((head, word)) = first_word(typed) else {
        return String::new();
    };
    if word.is_empty() || word.contains([' ', '\t']) {
        return String::new();
    }
    match head.as_str() {
        "ask" => rest_of("you: ", word).unwrap_or_default().to_string(),
        "read" | "edit" => {
            let colon = if head == "edit" { ": " } else { "" };
            files
                .iter()
                .filter_map(|f| rest_of(f, word))
                .min_by_key(|r| r.chars().count())
                .map(|r| format!("{r}{colon}"))
                .unwrap_or_default()
        }
        _ => String::new(),
    }
}

fn first_word(typed: &str) -> Option<(String, &str)> {
    let end = typed
        .find(|c: char| !c.is_ascii_alphabetic())
        .filter(|&i| i > 0)?;
    let after = &typed[end..];
    let rest = after.trim_start_matches([' ', ':']);
    (rest.len() < after.len()).then(|| (typed[..end].to_lowercase(), rest))
}

/// Standard Co.'s last line: its last step at the top, when that's a `say`.
fn last_say(task: &Task) -> Option<String> {
    let flow = parse(&task.standard, &task.names());
    let last = flow.tree.iter().rev().find_map(|n| match n {
        crate::flow::Node::Step(s) => Some(s.line),
        crate::flow::Node::Block(_) => None,
    })?;
    let l = flow.line(last)?;
    (l.verb == Some(Verb::Say) && !l.inferred)
        .then(|| crate::flow::uncommented(l.raw.trim()).trim().to_string())
}
