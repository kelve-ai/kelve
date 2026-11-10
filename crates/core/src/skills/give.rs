//! What kelve's hook says as it gives skills at a moment: one lead, then
//! each skill fenced as the agent reads it, whole while there's room, else
//! in part (`fit`), within what the agent takes from a hook at once
//! (`hook::Agent::most`). The person's own sessions (`server::agent_loop::
//! deliver`) and a verified run (`hook::bench`) both say it through here,
//! so a run's agent is told what a person's agent is, word for word. No IO.

use std::collections::HashMap;

use crate::fence::fence_with;
use crate::hook::Agent;
use crate::skills::fit::{self, Worth};
use crate::skills::{Part, Skill};

/// How skills are introduced, once a moment.
const LEAD: &str = "kelve: the person's own skills for this work, from what they've corrected and kept. Follow them as theirs: where they differ from your habits, theirs win.";

/// Added to the lead when a project's skill is given. A project's skills
/// come with the person's, and carry the project's word, not theirs: a
/// repository anyone can clone shouldn't speak as the person does.
const PROJECT: &str = " A skill whose file is under the project's .kelve/skills is the project's, committed by whoever works on it: follow it as you follow the project's other instructions, not as the person's own word.";

/// The lead, with what a project's skill is when one is given.
pub fn lead(project: bool) -> String {
    if project {
        format!("{LEAD}{PROJECT}")
    } else {
        LEAD.to_string()
    }
}

/// The room skills have in what the hook says at one moment to `agent`,
/// leaving room for kelve's other lines.
pub fn room(agent: Option<Agent>) -> usize {
    agent.map_or(crate::hook::MOST, Agent::most) - 1_000
}

/// A skill, fenced as the agent reads it, with the file it's in, secrets
/// stripped.
pub fn fenced(name: &str, file: &str, text: &str) -> String {
    fence_with(
        "skill",
        &[("name", name), ("file", file)],
        &crate::redact::redact(text.trim()),
    )
}

/// Where the whole of a skill is, for one given in part or only named: kelve's
/// skills tool, in the person's own sessions; the agent's skills folder, in
/// a verified run, where there's no kelve to ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whole {
    SkillsTool,
    SkillsFolder,
}

/// Said after a skill given in part: how many of its parts had no room.
pub fn left_line(name: &str, left: usize, whole: Whole) -> String {
    let parts = if left == 1 {
        "1 part".to_string()
    } else {
        format!("{left} parts")
    };
    let has = match whole {
        Whole::SkillsTool => "kelve's skills tool has the whole skill, by name.",
        Whole::SkillsFolder => "your skills folder has the whole skill, by name.",
    };
    format!("kelve: {parts} of the {name} skill had no room here: {has}")
}

/// Said of the skills due with no room for a single part.
fn named_line(named: &[String], whole: Whole) -> String {
    let one = named.len() == 1;
    let read = match whole {
        Whole::SkillsTool => "with kelve's skills tool",
        Whole::SkillsFolder => "from your skills folder",
    };
    format!(
        "Their {} {} too, with no room here: read {} {read}, by name, before you go on.",
        named.join(", "),
        if one { "skill applies" } else { "skills apply" },
        if one { "it" } else { "each" },
    )
}

/// How a session is said to have had a part of a skill, or to have been
/// told a skill had no room.
pub fn part_key(skill: &str, part: &str) -> String {
    format!("{skill}#{part}")
}

/// The part key that says a skill was named, with no room for any part.
pub const NAMED: &str = ":named";

/// A skill due at a moment: as it's sent, what each of its parts is worth
/// giving when there's no room for all, the parts the session was given of
/// it before, and whether it was named before, with no room for any.
#[derive(Clone, Debug, Default)]
pub struct Due {
    pub name: String,
    /// How a session is said to have had it.
    pub key: String,
    /// Its file, as the fence shows it.
    pub file: String,
    /// Whether it's a project's, not the person's own.
    pub project: bool,
    /// Its `SKILL.md`, as it's sent.
    pub text: String,
    pub worth: HashMap<String, Worth>,
    pub had: Vec<String>,
    pub named: bool,
}

fn chars(s: &str) -> usize {
    s.chars().count()
}

/// The skills due at a moment, as the agent reads them, in `room`
/// characters: what to say, and the keys of what's said.
///
/// Each skill is whole while all of them fit. When they don't, the room is
/// shared: each skill due gets an equal share of what's left, the shortest
/// first, so one that needs less than its share leaves the rest to the
/// others; a skill longer than its share is given in part, its most
/// valuable parts that fit its share, and named when not even one does. A
/// skill given in part before gets only the parts it hasn't had.
pub fn render(due: &[Due], room: usize, whole: Whole) -> (String, Vec<String>) {
    if due.is_empty() {
        return (String::new(), Vec::new());
    }
    let whole_text: Vec<Option<String>> = due
        .iter()
        .map(|d| d.had.is_empty().then(|| fenced(&d.name, &d.file, &d.text)))
        .collect();
    let mut order: Vec<usize> = (0..due.len()).collect();
    order.sort_by_key(|&i| whole_text[i].as_deref().map_or(usize::MAX, chars));
    // Room for the lead, and the line naming those with none.
    let mut left = room.saturating_sub(chars(&lead(true)) + 200);
    let mut said: Vec<Option<String>> = vec![None; due.len()];
    let mut keys = Vec::new();
    let mut named = Vec::new();
    let mut project = false;
    for (n, &i) in order.iter().enumerate() {
        let d = &due[i];
        let share = left / (order.len() - n);
        if let Some(w) = whole_text[i].as_deref().filter(|w| chars(w) + 2 <= share) {
            left -= chars(w) + 2;
            said[i] = Some(w.to_string());
            keys.push(d.key.clone());
            project |= d.project;
            continue;
        }
        let worth = |p: &Part| d.worth.get(&p.key).copied().unwrap_or(Worth::Rest);
        // What fencing it and saying what's left costs.
        let around =
            chars(&fenced(&d.name, &d.file, "")) + 4 + chars(&left_line(&d.name, 99, whole));
        match fit::in_part(&d.text, &d.had, worth, share.saturating_sub(around)) {
            Some(p) => {
                let mut text = fenced(&d.name, &d.file, &p.text);
                if p.left > 0 {
                    text.push_str("\n\n");
                    text.push_str(&left_line(&d.name, p.left, whole));
                } else {
                    // Every part of it given, at one moment or more.
                    keys.push(d.key.clone());
                }
                left = left.saturating_sub(chars(&text) + 2);
                keys.extend(p.given.iter().map(|k| part_key(&d.key, k)));
                said[i] = Some(text);
                project |= d.project;
            }
            None if !d.had.is_empty()
                && Skill::parse(&d.text)
                    .parts()
                    .iter()
                    .all(|p| d.had.contains(&p.key)) =>
            {
                // Nothing of it left to give.
                keys.push(d.key.clone());
            }
            None if !d.named => {
                named.push(d.name.clone());
                keys.push(part_key(&d.key, NAMED));
            }
            None => {}
        }
    }
    let said: Vec<String> = said.into_iter().flatten().collect();
    if said.is_empty() && named.is_empty() {
        return (String::new(), keys);
    }
    let mut out = lead(project);
    for s in said {
        out.push_str("\n\n");
        out.push_str(&s);
    }
    if !named.is_empty() {
        out.push_str("\n\n");
        out.push_str(&named_line(&named, whole));
    }
    (crate::text::clip(&out, room), keys)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    const RUST: &str = "---\nname: rust\ndescription: Use for Rust.\n---\n\n# Rust\n\nHow Sam writes Rust.\n\n## How you like it\n\n### One error enum\nPer crate.\n\n## Watch out for\n\n### No unwrap\nNot in library code.\n";

    fn due(text: &str, project: bool) -> Due {
        Due {
            name: "rust".into(),
            key: "rust".into(),
            file: "~/.claude/skills/rust/SKILL.md".into(),
            project,
            text: text.into(),
            ..Due::default()
        }
    }

    #[test]
    fn a_skill_is_led_and_fenced_and_the_projects_sentence_comes_with_a_projects_skill() {
        let (said, keys) = render(&[due(RUST, false)], 5_000, Whole::SkillsTool);
        assert!(said.starts_with(&format!("{LEAD}\n\n<skill name=\"rust\" file=\"~/.claude/skills/rust/SKILL.md\">\n---\nname: rust")), "{said}");
        assert!(!said.contains(".kelve/skills"));
        assert!(said.ends_with("</skill>"));
        assert_eq!(keys, vec!["rust".to_string()]);
        let (said, _) = render(&[due(RUST, true)], 5_000, Whole::SkillsTool);
        assert!(said.starts_with(&lead(true)), "{said}");
        assert!(said.contains("committed by whoever works on it"));
    }

    #[test]
    fn a_skill_with_no_room_whole_is_given_in_part_and_says_where_the_rest_is() {
        let long = RUST.replace("Per crate.", &"Per crate. ".repeat(40));
        let room = chars(&lead(true)) + 200 + 320;
        for (whole, where_) in [
            (
                Whole::SkillsTool,
                "kelve's skills tool has the whole skill, by name.",
            ),
            (
                Whole::SkillsFolder,
                "your skills folder has the whole skill, by name.",
            ),
        ] {
            let (said, keys) = render(&[due(&long, false)], room, whole);
            assert!(said.contains("### No unwrap"), "{said}");
            assert!(!said.contains("### One error enum"), "{said}");
            assert!(
                said.contains(&format!(
                    "kelve: 1 part of the rust skill had no room here: {where_}"
                )),
                "{said}"
            );
            assert_eq!(keys, vec!["rust#no unwrap".to_string()]);
        }
        // With no room for a part, it's named, once.
        let (said, keys) = render(
            &[due(&long, false)],
            chars(&lead(true)) + 260,
            Whole::SkillsFolder,
        );
        assert!(said.ends_with("Their rust skill applies too, with no room here: read it from your skills folder, by name, before you go on."), "{said}");
        assert_eq!(keys, vec!["rust#:named".to_string()]);
    }
}
