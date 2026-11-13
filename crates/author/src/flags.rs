//! A task's flags, read from its data: how a condition stands for a set of
//! flags (as `core::world` works it out), and, without running anything,
//! every place a flag is read and every place it's set.

use kelve_core::flow::Verb;
use kelve_core::task::{Rule, Task, Test, Text, rule_lists};
use std::collections::{BTreeMap, BTreeSet};

/// Flags the world sets itself, by the verb that sets them.
pub const WORLD: [(&str, Verb); 5] = [
    ("asked", Verb::Ask),
    ("handed", Verb::Hand),
    ("ran", Verb::Run),
    ("planned", Verb::Plan),
    ("stopped", Verb::Say),
];

/// The flags of a condition: each, and whether it's negated.
pub fn literals(cond: &str) -> impl Iterator<Item = (bool, &str)> {
    cond.split(' ')
        .filter(|c| !c.is_empty())
        .map(|c| match c.strip_prefix('!') {
            Some(f) => (false, f),
            None => (true, c),
        })
}

/// How conditions stand in a task, for a set of flags: `red` and `green`
/// worked out from its tests, as the world does.
#[derive(Clone, Copy, Debug)]
pub struct Eval<'t> {
    pub task: &'t Task,
}

impl<'t> Eval<'t> {
    pub fn new(task: &'t Task) -> Eval<'t> {
        Eval { task }
    }

    fn has(&self, flags: &BTreeSet<String>, flag: &str, depth: u8) -> bool {
        match flag {
            "red" | "green" if depth > 2 => false,
            "red" => !self.failing_at(flags, depth + 1).is_empty(),
            "green" => flags.contains("ran") && self.failing_at(flags, depth + 1).is_empty(),
            _ => flags.contains(flag),
        }
    }

    fn holds_at(&self, flags: &BTreeSet<String>, cond: &str, depth: u8) -> bool {
        literals(cond).all(|(yes, f)| self.has(flags, f, depth) == yes)
    }

    pub fn holds(&self, flags: &BTreeSet<String>, cond: &str) -> bool {
        self.holds_at(flags, cond, 0)
    }

    fn present_at(&self, flags: &BTreeSet<String>, depth: u8) -> Vec<&'t Test> {
        self.task.tests.as_deref().map_or(Vec::new(), |list| {
            list.iter()
                .filter(|t| {
                    self.holds_at(flags, &t.cond, depth)
                        && !t
                            .off
                            .as_ref()
                            .is_some_and(|o| !o.is_empty() && self.holds_at(flags, o, depth))
                })
                .collect()
        })
    }

    fn failing_at(&self, flags: &BTreeSet<String>, depth: u8) -> Vec<&'t Test> {
        self.present_at(flags, depth)
            .into_iter()
            .filter(|t| {
                t.red
                    .as_ref()
                    .is_some_and(|r| !r.is_empty() && self.holds_at(flags, r, depth))
            })
            .collect()
    }

    /// Flags that make a condition hold, from none: its own flags, and for
    /// `red`, those that make a test fail. None when that can't be done.
    pub fn satisfy(&self, cond: &str) -> Option<BTreeSet<String>> {
        let mut flags: BTreeSet<String> = literals(cond)
            .filter(|(yes, f)| *yes && !matches!(*f, "red" | "green"))
            .map(|(_, f)| f.to_string())
            .collect();
        let wants = |f: &str| literals(cond).any(|(yes, g)| yes && g == f);
        if wants("green") {
            flags.insert("ran".to_string());
        }
        if wants("red") {
            let tests = self.task.tests.as_deref().unwrap_or_default();
            let found = tests.iter().find_map(|t| {
                let mut try_flags = flags.clone();
                for c in [Some(&t.cond), t.red.as_ref()].into_iter().flatten() {
                    try_flags.extend(
                        literals(c)
                            .filter(|(yes, f)| *yes && !matches!(*f, "red" | "green"))
                            .map(|(_, f)| f.to_string()),
                    );
                }
                self.holds(&try_flags, cond).then_some(try_flags)
            });
            flags = found?;
        }
        self.holds(&flags, cond).then_some(flags)
    }
}

/// A place in a task's data: a JSON pointer, and what it is in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub at: String,
    pub what: String,
}

/// Every flag a task reads and sets, each with the places that do.
#[derive(Debug, Default)]
pub struct Uses {
    pub reads: BTreeMap<String, Vec<Place>>,
    pub sets: BTreeMap<String, Vec<Place>>,
    /// Flags taken (cleared), and where.
    pub takes: BTreeMap<String, Vec<Place>>,
}

impl Uses {
    fn read(&mut self, cond: &str, at: String, what: &str) {
        for (_, f) in literals(cond) {
            self.reads.entry(f.to_string()).or_default().push(Place {
                at: at.clone(),
                what: what.to_string(),
            });
        }
    }

    fn set(&mut self, flags: &str, at: String, what: &str) {
        for f in flags.split(' ').filter(|f| !f.is_empty()) {
            self.sets.entry(f.to_string()).or_default().push(Place {
                at: at.clone(),
                what: what.to_string(),
            });
        }
    }

    fn take(&mut self, flags: &str, at: String, what: &str) {
        for f in flags.split(' ').filter(|f| !f.is_empty()) {
            self.takes.entry(f.to_string()).or_default().push(Place {
                at: at.clone(),
                what: what.to_string(),
            });
        }
    }

    fn texts(&mut self, list: &[Text], at: &str, what: &str) {
        for (j, t) in list.iter().enumerate() {
            if let Text::If { cond, .. } = t {
                self.read(cond, format!("{at}/{j}/if"), what);
            }
        }
    }

    fn rule(&mut self, r: &Rule, at: &str, what: &str) {
        self.read(&r.cond, format!("{at}/if"), what);
        self.set(&r.gives, format!("{at}/gives"), what);
        self.take(&r.takes, format!("{at}/takes"), what);
        self.texts(&r.out, &format!("{at}/out"), what);
        self.texts(&r.answer, &format!("{at}/answer"), what);
    }

    /// Whether anything sets a flag: the task's data, or the world.
    pub fn is_set(&self, flag: &str) -> bool {
        matches!(flag, "red" | "green") || self.sets.contains_key(flag)
    }
}

/// Every flag a task reads and sets, and where.
pub fn uses(t: &Task) -> Uses {
    let mut u = Uses::default();
    u.set(&t.starts, "/starts".to_string(), "it starts with");
    for (i, f) in t.files.iter().enumerate() {
        let at = format!("/files/{i}");
        u.set(&format!("r.{}", f.name), format!("{at}/name"), "reading it");
        u.set(
            &f.gives,
            format!("{at}/gives"),
            &format!("reading {}", f.name),
        );
        u.texts(&f.shows, &format!("{at}/shows"), &f.name);
    }
    for (list, rules) in rule_lists(t) {
        for (i, r) in rules.iter().enumerate() {
            let at = format!("/{list}/{i}");
            let what = format!("the rule {}", rule_name(list, i, r));
            u.rule(r, &at, &what);
        }
    }
    for (flag, verb) in WORLD {
        if t.tools.contains(&verb) {
            u.set(
                flag,
                "/tools".to_string(),
                &format!("every {}", verb.name()),
            );
        }
    }
    if t.tests.is_some() && t.tools.contains(&Verb::Run) {
        u.set("ran", "/tests".to_string(), "running the tests");
    }
    if t.tools.contains(&Verb::Edit) {
        u.take("ran hand", "/tools".to_string(), "every edit");
    }
    for (i, x) in t.tests.iter().flatten().enumerate() {
        let at = format!("/tests/{i}");
        let what = format!("the test {}", x.name);
        u.read(&x.cond, format!("{at}/if"), &what);
        if let Some(r) = &x.red {
            u.read(r, format!("{at}/red"), &what);
        }
        if let Some(o) = &x.off {
            u.read(o, format!("{at}/off"), &what);
        }
    }
    for (i, c) in t.conds.iter().enumerate() {
        u.read(
            &c.cond,
            format!("/conds/{i}/if"),
            "a condition said plainly",
        );
    }
    for (i, o) in t.offers.next.iter().enumerate() {
        u.read(&o.cond, format!("/offers/next/{i}/if"), "an offer");
    }
    for (i, e) in t.happens.iter().enumerate() {
        let at = format!("/happens/{i}");
        let what = format!("the happening {}", e.id);
        u.read(&e.cond, format!("{at}/if"), &what);
        u.set(&e.gives, format!("{at}/gives"), &what);
        u.texts(&e.says, &format!("{at}/says"), &what);
        if let Some(s) = &e.inside.say {
            u.rule(s, &format!("{at}/inside/say"), &what);
        }
    }
    for (i, w) in t.whatifs.iter().enumerate() {
        u.set(
            &w.sets,
            format!("/whatifs/{i}/sets"),
            &format!("the what-if {}", w.id),
        );
    }
    for (i, e) in t.endings.iter().enumerate() {
        u.read(&e.cond, format!("/endings/{i}/if"), &format!("ending {i}"));
    }
    u
}

/// A rule as kelve-author names it: its list and its id, or its place.
pub fn rule_name(list: &str, i: usize, r: &Rule) -> String {
    if r.id.is_empty() {
        format!("{list}/{i}")
    } else {
        format!("{list}/{}", r.id)
    }
}

/// How far apart two words are, in letters changed, added or taken out.
pub fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            row[j] = (prev[j] + 1).min(row[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = row;
    }
    prev[b.len()]
}

/// The nearest of some words to one, if any is near.
pub fn nearest<'a>(word: &str, among: impl IntoIterator<Item = &'a String>) -> Option<&'a str> {
    among
        .into_iter()
        .map(|w| (distance(word, w), w))
        .filter(|(d, w)| *d > 0 && *d <= 2.max(w.len() / 4))
        .min()
        .map(|(_, w)| w.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task() -> Task {
        serde_json::from_str(
            r#"{"title":"T","size":"small","brief":"b","tools":["read","run","say"],
                "tests":[{"name":"a","red":"fee !stmt","off":"ignore"},{"name":"b","if":"feetest","red":"!fee"}],
                "endings":[{"line":"x"}]}"#,
        )
        .unwrap()
    }

    fn set(flags: &[&str]) -> BTreeSet<String> {
        flags.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn red_and_green_are_worked_out_from_the_tests() {
        let t = task();
        let e = Eval::new(&t);
        assert!(e.holds(&set(&["fee"]), "red"));
        assert!(!e.holds(&set(&["fee", "ignore"]), "red"));
        assert!(!e.holds(&set(&["fee"]), "green"));
        assert!(e.holds(&set(&["fee", "ran", "stmt"]), "green"));
        assert!(e.holds(&set(&["feetest", "ran"]), "red !fee"));
    }

    #[test]
    fn a_condition_is_satisfied_from_nothing() {
        let t = task();
        let e = Eval::new(&t);
        assert_eq!(e.satisfy("red"), Some(set(&["fee"])));
        assert_eq!(e.satisfy("rate !fee"), Some(set(&["rate"])));
        assert_eq!(e.satisfy("green"), Some(set(&["ran"])));
        assert_eq!(e.satisfy("x !x"), None);
    }

    #[test]
    fn near_words_are_found() {
        let words = vec!["told.clock".to_string(), "rate".to_string()];
        assert_eq!(nearest("told.clok", &words), Some("told.clock"));
        assert_eq!(nearest("zzzz", &words), None);
    }
}
