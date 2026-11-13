//! A task made to tell on itself: a copy in which every rule also sets a
//! flag of its own, so a run in the real world (`core::world::run`) says
//! exactly which rules it fired. Nothing reads those flags, so the copy
//! runs as the task does.

use crate::flags::rule_name;
use kelve_core::task::{Task, rule_lists};
use kelve_core::world::{Event, What};

/// What starts a marker flag. No flag a task writes starts so.
pub const MARK: &str = "@";

/// A rule, as the explorer and the word checks name it, with where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleRef {
    /// `asks/rate`, or `searches/2` for one with no id.
    pub name: String,
    /// The list it's in, and its place there.
    pub list: &'static str,
    pub index: usize,
    /// Its JSON pointer.
    pub at: String,
    /// The flag it sets in the marked copy.
    pub mark: String,
}

/// Every rule in a task, in order, with the say rules inside happenings'
/// blocks last.
pub fn rules(t: &Task) -> Vec<RuleRef> {
    let mut out = Vec::new();
    for (list, rules) in rule_lists(t) {
        for (i, r) in rules.iter().enumerate() {
            out.push(RuleRef {
                name: rule_name(list, i, r),
                list,
                index: i,
                at: format!("/{list}/{i}"),
                mark: format!("{MARK}{list}/{i}"),
            });
        }
    }
    for (i, e) in t.happens.iter().enumerate() {
        if e.inside.say.is_some() {
            out.push(RuleRef {
                name: format!("happens/{}/inside/say", e.id),
                list: "inside",
                index: i,
                at: format!("/happens/{i}/inside/say"),
                mark: format!("{MARK}happens/{i}/inside/say"),
            });
        }
    }
    out
}

/// The task, with every rule setting its marker too.
pub fn marked(t: &Task) -> Task {
    let mut m = t.clone();
    let add = |gives: &mut String, mark: String| {
        if gives.is_empty() {
            *gives = mark;
        } else {
            gives.push(' ');
            gives.push_str(&mark);
        }
    };
    for (list, rules) in [
        ("searches", &mut m.searches),
        ("asks", &mut m.asks),
        ("hands", &mut m.hands),
        ("says", &mut m.says),
        ("thinks", &mut m.thinks),
        ("edits", &mut m.edits),
        ("runs", &mut m.runs),
    ] {
        for (i, r) in rules.iter_mut().enumerate() {
            add(&mut r.gives, format!("{MARK}{list}/{i}"));
        }
    }
    for (i, e) in m.happens.iter_mut().enumerate() {
        if let Some(s) = &mut e.inside.say {
            add(&mut s.gives, format!("{MARK}happens/{i}/inside/say"));
        }
    }
    m
}

/// The flags without the markers.
pub fn unmarked(flags: &[String]) -> impl Iterator<Item = &String> {
    flags.iter().filter(|f| !f.starts_with(MARK))
}

/// Everything a run showed: every step's output, every happening's words,
/// and the reply.
pub fn shown(events: &[Event]) -> Vec<&str> {
    let mut out = Vec::new();
    for e in events {
        match &e.what {
            What::Step { out: o, .. } => out.extend(o.iter().map(String::as_str)),
            What::Happening { says, .. } => out.push(says.as_str()),
            What::Reply { text, .. } => out.push(text.as_str()),
            What::Hook { .. } => {}
        }
    }
    out
}

/// A text of the task, made plain, as the pieces between its `{file}` and
/// `{who}`: it was shown when one thing shown has every piece.
pub fn pieces(text: &str) -> Vec<String> {
    kelve_core::flow::norm(text)
        .split(['{', '}'])
        .enumerate()
        .filter(|(i, p)| i % 2 == 0 && !p.trim().is_empty())
        .map(|(_, p)| p.to_string())
        .collect()
}
