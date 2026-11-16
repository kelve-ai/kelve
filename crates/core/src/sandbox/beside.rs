//! A flow beside Standard Co.'s, as code is diffed: lines matched by what they
//! are (the verb and what it's used on, and the task's rule it is; a block
//! and what it's about), the longest run in common first. A line inside a
//! block is that block's: the same step under another block is another
//! line.

use crate::flow::{Keyword, Line, LineKind, Verb, norm, parse};
use crate::task::{Rule, Task};
use crate::world::trigger_of;
use serde::Serialize;
use ts_rs::TS;

/// A row of the two: a line of each, alike, or a line only one has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BesideRow {
    pub mine: Option<BesideLine>,
    pub standard: Option<BesideLine>,
    pub same: bool,
}

/// A line of a flow: its number, from 1, and the line as written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BesideLine {
    pub line: u32,
    pub text: String,
}

/// The most lines either side is matched over: longer flows are set side
/// by side as they are, unmatched past it.
const MOST: usize = 1000;

/// A person's flow and Standard Co.'s for the same task, lines matched.
pub fn beside(task: &Task, mine: &str) -> Vec<BesideRow> {
    let a = lines(task, mine);
    let b = lines(task, &standard(task, mine));
    let (ka, kb) = (keys(task, &a), keys(task, &b));
    let (n, m) = (a.len().min(MOST), b.len().min(MOST));
    // The longest run in common, from each pair of places to the end.
    let mut lcs = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if ka[i] == kb[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let row = |l: Option<&&Line>| {
        l.map(|l| BesideLine {
            line: l.number.unwrap_or(0),
            text: l.raw.clone(),
        })
    };
    let mut rows = Vec::new();
    let (mut pa, mut pb): (Vec<&Line>, Vec<&Line>) = (Vec::new(), Vec::new());
    let flush = |rows: &mut Vec<BesideRow>, pa: &mut Vec<&Line>, pb: &mut Vec<&Line>| {
        for x in 0..pa.len().max(pb.len()) {
            rows.push(BesideRow {
                mine: row(pa.get(x)),
                standard: row(pb.get(x)),
                same: false,
            });
        }
        pa.clear();
        pb.clear();
    };
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        let matched = i < n && j < m && ka[i] == kb[j];
        if matched {
            flush(&mut rows, &mut pa, &mut pb);
            rows.push(BesideRow {
                mine: row(Some(&&a[i])),
                standard: row(Some(&&b[j])),
                same: true,
            });
            i += 1;
            j += 1;
        } else if j >= b.len()
            || (i < a.len() && (i >= n || j >= m || lcs[i + 1][j] >= lcs[i][j + 1]))
        {
            pa.push(&a[i]);
            i += 1;
        } else {
            pb.push(&b[j]);
            j += 1;
        }
    }
    flush(&mut rows, &mut pa, &mut pb);
    rows
}

/// Standard Co.'s flow, set beside one of the person's: with Standard Co.'s own
/// block, before its last line, for anything that happens only in a what-if
/// that the person's flow has a block for, so the two can be seen together.
fn standard(task: &Task, mine: &str) -> String {
    let own: Vec<&str> = parse(mine, &task.names())
        .lines
        .iter()
        .filter(|l| l.kind == LineKind::Head && l.keyword == Some(Keyword::When))
        .filter_map(|l| task.happening_for(&l.condition))
        .map(|e| e.id.as_str())
        .collect();
    let blocks: Vec<String> = task
        .happens
        .iter()
        .filter(|e| e.whatif.is_some() && own.contains(&e.id.as_str()))
        .map(|e| {
            let (head, body) = task.offer(e);
            let body: Vec<String> = body.iter().map(|s| format!("    {s}")).collect();
            format!("{head}\n{}", body.join("\n"))
        })
        .collect();
    if blocks.is_empty() {
        return task.standard.clone();
    }
    let lines: Vec<&str> = task.standard.split('\n').collect();
    let last = lines
        .iter()
        .rposition(|l| !l.trim().is_empty() && !l.starts_with([' ', '\t']));
    let (head, tail) = lines.split_at(last.unwrap_or(lines.len()));
    let mut out = head.join("\n").trim_end().to_string();
    for b in blocks {
        out.push_str("\n\n");
        out.push_str(&b);
    }
    if !tail.is_empty() {
        out.push_str("\n\n");
        out.push_str(&tail.join("\n"));
    }
    out
}

/// A flow's lines that say something: not blank, and not a comment alone.
fn lines(task: &Task, text: &str) -> Vec<Line> {
    parse(text, &task.names())
        .lines
        .into_iter()
        .filter(|l| !matches!(l.kind, LineKind::Blank | LineKind::Note))
        .collect()
}

/// What a block is about: the happening a `when` names, the kind of step a
/// `before` or `after` is about, or its words.
fn head_key(task: &Task, l: &Line) -> String {
    let kw = l.keyword.map_or("", |k| k.name());
    let about = match l.keyword {
        Some(Keyword::When) => task.happening_for(&l.condition).map(|e| e.id.clone()),
        _ => None,
    }
    .or_else(|| trigger_of(&l.condition).map(|t| format!("{t:?}").to_lowercase()))
    .unwrap_or_else(|| norm(&l.condition).to_lowercase());
    format!("{kw}|{about}")
}

/// The rules of a list whose words fit.
fn fits<'r>(rules: &'r [Rule], words: &str) -> impl Iterator<Item = &'r Rule> {
    rules.iter().filter(move |r| {
        r.pattern
            .as_deref()
            .is_some_and(|p| crate::flow::pattern::test(p, words))
    })
}

/// What a line is, to be matched: the blocks it's in, and its verb, what
/// it's used on and the rule it is.
fn key(task: &Task, l: &Line, up: &str) -> String {
    if l.kind == LineKind::Head {
        return format!("{up}>{}", head_key(task, l));
    }
    let w = norm(&l.rest);
    let ids = |rules: &[Rule]| fits(rules, &w).map(|r| r.id.clone()).collect::<Vec<_>>();
    let rule = match (l.kind, l.verb) {
        (LineKind::Stage, _) => "stage".to_string(),
        (LineKind::Thought, _) => "thought".to_string(),
        (_, Some(Verb::Think)) => "step".to_string(),
        (_, Some(Verb::Edit)) => fits(&task.edits, &w)
            .filter(|r| l.file.is_none() || r.file == l.file)
            .map(|r| r.id.clone())
            .collect::<Vec<_>>()
            .join("+"),
        (_, Some(Verb::Run)) => if ids(&task.runs).is_empty() {
            "tests"
        } else {
            "hand"
        }
        .to_string(),
        (_, Some(Verb::Ask)) => ids(&task.asks).into_iter().next().unwrap_or_default(),
        (_, Some(Verb::Hand)) => ids(&task.hands).into_iter().next().unwrap_or_default(),
        (_, Some(Verb::Say)) if l.stop => "stop".to_string(),
        (_, Some(Verb::Say)) => ids(&task.says)
            .into_iter()
            .filter(|x| x != "test")
            .collect::<Vec<_>>()
            .join("+"),
        _ => String::new(),
    };
    let on = l.file.as_deref().or(l.who.as_deref()).unwrap_or("");
    format!(
        "{up}>{}|{}|{rule}",
        l.verb.map_or("", |v| v.name()),
        on.to_lowercase()
    )
}

/// Each line's key, with the blocks it's in.
fn keys(task: &Task, lines: &[Line]) -> Vec<String> {
    let mut ups: Vec<(usize, String)> = Vec::new();
    lines
        .iter()
        .map(|l| {
            while ups.last().is_some_and(|(indent, _)| *indent >= l.indent) {
                ups.pop();
            }
            let up: Vec<&str> = ups.iter().map(|(_, k)| k.as_str()).collect();
            let k = key(task, l, &up.join("/"));
            if l.kind == LineKind::Head {
                ups.push((l.indent, head_key(task, l)));
            }
            k
        })
        .collect()
}
