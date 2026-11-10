//! A skill given in part: when the whole of it has no room in what kelve's
//! hook says at a moment, its title and what it's for, and as many whole
//! parts as fit, the most valuable first, each under its section, as the
//! skill has them. A part is never cut in the middle. No IO.
//!
//! Most valuable first: parts whose latest check found they change what the
//! agent does; then parts the person answered a question with that aren't
//! checked yet; then the rest of what's sent. Within each, "Watch out for"
//! before "How you like it" before "Steps", then the file's order.

use crate::skills::{Part, SectionKind, Skill};

/// What a part is worth giving when there's no room for all of them, the
/// most first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Worth {
    /// Its latest check found it changes what the agent does.
    Changes,
    /// The person answered a question with it, and it isn't checked yet.
    Answered,
    /// The rest of what's sent.
    Rest,
}

/// A skill's parts, as much of them as had room.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InPart {
    /// The skill as given: title, what it's for, and the parts that fit,
    /// each under its section.
    pub text: String,
    /// The keys of the parts given (`Part::key`).
    pub given: Vec<String>,
    /// How many of its parts not given before had no room.
    pub left: usize,
}

/// Where a section comes when choosing what to give: mistakes first.
fn rank(section: Option<&str>) -> u8 {
    match section.and_then(SectionKind::of) {
        Some(SectionKind::WatchOutFor) => 0,
        Some(SectionKind::HowYouLikeIt) => 1,
        Some(SectionKind::Steps) => 2,
        None => 3,
    }
}

/// The parts of the skill `text` not in `had` (by key), as many whole as
/// fit in `room` characters with its title and what it's for, the most
/// valuable first by `worth`. None when not even one part fits, or there's
/// none left to give.
pub fn in_part(
    text: &str,
    had: &[String],
    worth: impl Fn(&Part) -> Worth,
    room: usize,
) -> Option<InPart> {
    let skill = Skill::parse(text);
    let parts: Vec<Part> = skill
        .parts()
        .into_iter()
        .filter(|p| !had.contains(&p.key))
        .collect();
    if parts.is_empty() {
        return None;
    }
    let mut head = String::new();
    if let Some(title) = skill.title() {
        head.push_str(&format!("# {title}\n"));
    }
    let intro = skill.intro();
    if !intro.is_empty() {
        head.push_str(&format!("\n{intro}\n"));
    }
    let size = |s: &str| s.chars().count();
    let mut used = size(&head);
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by_key(|&i| (worth(&parts[i]), rank(parts[i].section.as_deref()), i));
    let mut chosen = vec![false; parts.len()];
    let mut opened: Vec<Option<String>> = Vec::new();
    for i in order {
        let p = &parts[i];
        let mut cost = size(&p.markdown) + 2;
        if !opened.contains(&p.section) {
            cost += p.section.as_deref().map_or(0, |s| size(s) + 5);
        }
        if used + cost > room {
            continue;
        }
        used += cost;
        chosen[i] = true;
        if !opened.contains(&p.section) {
            opened.push(p.section.clone());
        }
    }
    if !chosen.contains(&true) {
        return None;
    }
    // In the file's order, each under its section.
    let mut out = head;
    let mut section: Option<&str> = None;
    let mut given = Vec::new();
    for (p, _) in parts.iter().zip(&chosen).filter(|(_, c)| **c) {
        if let Some(s) = p.section.as_deref().filter(|s| Some(*s) != section) {
            out.push_str(&format!("\n## {s}\n"));
        }
        section = p.section.as_deref();
        out.push_str(&format!("\n{}\n", p.markdown));
        given.push(p.key.clone());
    }
    Some(InPart {
        text: out.trim_start().to_string(),
        left: parts.len() - given.len(),
        given,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SKILL: &str = "---\nname: rust\ndescription: Use for Rust.\n---\n\n# Rust\n\nHow Nathan writes Rust.\n\n## How you like it\n\n### One error enum\nPer crate.\n\n### Short names\nAlways.\n\n## Steps\n\n### Run clippy\nWith -D warnings.\n\n## Watch out for\n\n### No unwrap\nNot in library code.\n";

    fn rest(_: &Part) -> Worth {
        Worth::Rest
    }

    #[test]
    fn mistakes_come_first_and_parts_stay_under_their_sections_in_order() {
        // Room for the head and two parts with their sections.
        let given = in_part(SKILL, &[], rest, 120).unwrap();
        assert!(
            given
                .text
                .starts_with("# Rust\n\nHow Nathan writes Rust.\n")
        );
        assert!(
            given
                .text
                .contains("## Watch out for\n\n### No unwrap\nNot in library code.")
        );
        assert!(!given.text.contains("name: rust"), "no front matter");
        assert_eq!(given.given[0], "no unwrap");
        assert_eq!(given.left, 4 - given.given.len());
        // Sections in the file's order.
        if given.text.contains("How you like it") {
            assert!(given.text.find("How you like it") < given.text.find("Watch out for"));
        }
    }

    #[test]
    fn a_part_that_changes_what_the_agent_does_goes_before_mistakes() {
        let worth = |p: &Part| {
            if p.key == "run clippy" {
                Worth::Changes
            } else if p.key == "short names" {
                Worth::Answered
            } else {
                Worth::Rest
            }
        };
        let given = in_part(SKILL, &[], worth, 90).unwrap();
        assert_eq!(given.given, vec!["run clippy".to_string()]);
        let more = in_part(SKILL, &[], worth, 130).unwrap();
        assert!(more.given.contains(&"short names".to_string()));
        assert!(!more.given.contains(&"no unwrap".to_string()));
    }

    #[test]
    fn a_part_is_never_cut_and_what_was_had_isnt_given_again() {
        assert_eq!(in_part(SKILL, &[], rest, 30), None, "no room for one part");
        let all = in_part(SKILL, &[], rest, 10_000).unwrap();
        assert_eq!(all.left, 0);
        for p in Skill::parse(SKILL).parts() {
            assert!(all.text.contains(&p.markdown));
        }
        let had: Vec<String> = vec!["no unwrap".into(), "one error enum".into()];
        let rest_of = in_part(SKILL, &had, rest, 10_000).unwrap();
        assert!(!rest_of.text.contains("No unwrap"));
        assert_eq!(rest_of.given.len(), 2);
        let every: Vec<String> = all.given.clone();
        assert_eq!(in_part(SKILL, &every, rest, 10_000), None);
    }
}
