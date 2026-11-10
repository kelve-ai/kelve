//! Learning from the person (docs/skills.md): which of their messages
//! correct their agent, where something new goes among their skills (the
//! three questions), the answer the `learn` job hands in, read and checked,
//! and the skill drafted for a kind of work when the person has none yet.
//! Every problem is a sentence the agent can act on.

pub mod gate;

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::skills::{self, SectionKind, Skill, WorkKind, work::one_kind};
use crate::text::re;

/// The longest message read for a correction, in characters: a long one is
/// a request, not a correction.
pub const MOST_CORRECTION: usize = 600;
/// The longest body a part has, in characters.
pub const MOST_BODY: usize = 1_500;
/// The most parts one answer adds.
pub const MOST_ADDITIONS: usize = 8;
/// How many separate pieces of work a task comes up in before its steps get
/// a skill of their own.
pub const TWICE: usize = 2;

/// Words a message can open with that say nothing yet: "ok", "also", "and
/// then".
static FILLER: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        ^\s*(?:(?:ok(?:ay)?|right|great|thanks|cool|nice|also|and|so|then|now|hey|hi|yes|yeah|sure|alright)\b[\s,.!:;-]*)+
        ")
});

/// Words that open a correction: at the start of the message, they say no
/// to what was just done.
static OPENS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        ^\s*(?:no|nope|not\s+(?:like\s+)?that|wrong|stop|undo|revert|actually|wait|hmm|instead|rather|don'?t|do\s+not|never|we\s+use|i\s+said)\b
        ")
});

/// The openings among those that say no outright, whatever follows: unlike
/// "actually" or "wait", which can open a new question as well.
static SAYS_NO: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        ^\s*(?:no|nope|not\s+(?:like\s+)?that|wrong|stop|undo|revert|don'?t|do\s+not|never|i\s+said)\b
        ")
});

/// "No, not that", wherever it falls: what was just done, said to be wrong,
/// or one thing set against another.
static NOT_THAT: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        \b(?:not\s+(?:like\s+)?(?:that|this)|put\s+it\s+back|undo|revert|why\s+did\s+you|i\s+said|that'?s\s+(?:not|wrong)|isn'?t\s+(?:how|what)|wrong)\b
        | ,\s*not\b
        | \bnot\s+\w+,\s*but\b
        ")
});

/// A message that asks for something new, wherever it says so: a question
/// about what to do ("How can we…", "Could you…", "What if…"), or a
/// request ("We need…", "Let's…", "Add…").
static ASKS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        \bhow\s+(?:can|could|do|would|should|might|shall)\s+(?:we|you|i)\b
        | \b(?:can|could|would|will)\s+you\b
        | \b(?:can|could|shall|should)\s+we\b
        | \bwhat\s+(?:if|about)\b
        | \bis\s+there\s+(?:a|any)\b
        | \bwhy\s+don'?t\s+we\b
        | \b(?:we|i)\s+(?:need|want|would\s+like)\s+(?:to|a|an|the|it)\b
        | \bi'?d\s+(?:like|love)\b
        | \blet'?s\b | \blet\s+us\b
        | \bwould\s+be\s+(?:a\s+)?(?:better|good|nice|great|best)\b
        | ^\s*(?:please\s+)?(?:add|build|create|implement|write|plan|design|research|look\s+into|find\s+out)\b
        | ^\s*(?:do|does|did|is|are|was|were|has|have|can|could|should|would|will|what|why|how|when|where|which|who)\b
        ")
});

/// Words that say a rule, wherever they fall: a correction when the message
/// also points at what was just done, and otherwise a request ("Always
/// show the date").
static RULES: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        \b(?:don'?t|do\s+not|never|always|should(?:n'?t)?|prefer|we\s+use|instead\s+of|rather\s+than|use\s+\S+\s+(?:here|instead))\b
        ")
});

/// Words that point at what the agent just did and say it was wrong, wherever
/// they fall: a correction on their own.
static WRONG: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        \b(?:why\s+did\s+you|put\s+it\s+back|change\s+(?:it|that|this)\s+to|that'?s\s+(?:not|wrong)|isn'?t\s+(?:how|what)|too\s+(?:long|short|big|small|many|much|clever|complicated)|not\s+like\s+that|i\s+said)\b
        ")
});

/// Words that point at what the agent just did, wherever they fall: with a
/// rule said too, a correction.
static POINTS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        \b(?:no|not\s+(?:like\s+)?(?:that|this)|instead|again|you\s+(?:did|added|used|put|made|wrote|changed|removed|deleted|left))\b
        | ,\s*not\b
        ")
});

/// Whether a message the person sent their agent while it worked corrects
/// it ("no, use a loop here", "that should exit 1, not 2"), rather than
/// asking for something new ("Always show the date", "How can we make
/// fewer debriefs?"). A first guess, read from its words alone: it opens
/// with a no, says what was just done was wrong, or says a rule while
/// pointing at what was just done. A message that asks for something new,
/// a question or a request, corrects only when it also says no to what was
/// done ("Make it red, not blue"); one opening as a question ("Do we…",
/// "Is…", "What…") is asking too. The learn job decides whether there's
/// anything to keep, and none is a good answer.
pub fn corrects(text: &str) -> bool {
    let t = text.trim().replace('’', "'");
    if t.is_empty() || t.chars().count() > MOST_CORRECTION {
        return false;
    }
    let opening = FILLER.replace(&t, "");
    if ASKS.is_match(&t) || ASKS.is_match(&opening) {
        return SAYS_NO.is_match(&opening) || NOT_THAT.is_match(&t);
    }
    OPENS.is_match(&opening) || WRONG.is_match(&t) || (RULES.is_match(&t) && POINTS.is_match(&t))
}

/// Where something new goes among the person's skills.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    /// True only in this repository: the project's skill.
    Project,
    /// Steps for a task that has come up in at least two separate pieces of
    /// work: the "how you do something" skill for it, by its name.
    Do(String),
    /// A default: the "how you like it" skill for the kind of work it was
    /// caught in, the kind most of the files touched are, or Everywhere
    /// when no kind is known.
    Like(WorkKind),
}

/// Past this many lines, what the person taught keeps its opening in the
/// skill and goes whole in a reference: short beats complete, for what the
/// agent reads every time, and their words are all kept.
pub const MOST_TAUGHT_LINES: usize = 20;

/// Connectives a rule can't end on without a full stop: one that ends
/// "…behind a `Mutex`, because" was left unfinished.
const DANGLING: [&str; 12] = [
    "because", "so", "and", "but", "or", "which", "when", "if", "then", "since", "unless", "as",
];

/// The ones that can't end a sentence even with a full stop: "because."
/// is cut off, where "do so." and "only then." are finished.
const NEVER_LAST: [&str; 7] = ["because", "and", "but", "or", "which", "if", "unless"];

/// The word a part was left hanging on, when its last words outside code
/// end on a connective with no full stop after it, or on one no sentence
/// ends on, as "because.". None when it ends as a sentence can: "…more
/// than that." is finished.
pub fn unfinished(words: &str) -> Option<String> {
    let mut fence = false;
    let mut last = "";
    for line in words.lines() {
        let plain = line.trim_start();
        if plain.starts_with("```") || plain.starts_with("~~~") {
            fence = !fence;
            last = "";
            continue;
        }
        if !fence && !plain.trim().is_empty() {
            last = line;
        }
    }
    let last = last.trim_end();
    let stopped = last.ends_with('.') && !last.ends_with("..");
    let end = last.trim_end_matches(|c: char| {
        c.is_whitespace() || matches!(c, ',' | ';' | ':' | '.' | '…' | '—' | '–' | '-')
    });
    let word = end
        .rsplit(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’')
        .next()
        .unwrap_or_default();
    let bare = word.to_lowercase();
    let dangles = if stopped {
        NEVER_LAST.contains(&bare.as_str())
    } else {
        DANGLING.contains(&bare.as_str())
    };
    dangles.then(|| word.to_string())
}

/// What the person wrote as a skill holds it: their words exactly, but that
/// secrets are stripped, a heading of theirs never starts a part of its own,
/// and a code block's label, which names their file, stays with kelve.
pub fn taught_text(words: &str) -> String {
    let mut out = Vec::new();
    let mut fence: Option<&str> = None;
    for line in words.trim().lines() {
        let plain = line.trim_start();
        let ticks = if plain.starts_with("```") {
            "```"
        } else if plain.starts_with("~~~") {
            "~~~"
        } else {
            ""
        };
        match fence {
            Some(open) if plain.starts_with(open) => {
                fence = None;
                out.push(line.to_string());
            }
            Some(_) => out.push(line.to_string()),
            None if !ticks.is_empty() => {
                fence = Some(ticks);
                let info = plain[ticks.len()..]
                    .split_whitespace()
                    .next()
                    .unwrap_or_default();
                out.push(format!("{ticks}{info}"));
            }
            None => {
                let hashes = plain.chars().take_while(|c| *c == '#').count();
                if (1..=3).contains(&hashes) && plain[hashes..].starts_with(' ') {
                    out.push(format!("####{}", &plain[hashes..]));
                } else {
                    out.push(line.to_string());
                }
            }
        }
    }
    crate::redact::redact(&out.join("\n"))
}

/// A part's body from what the person taught, and the whole of it for a
/// reference when it's long: where that file would be, and its text.
pub fn taught_part(words: &str, heading: &str) -> (String, Option<(String, String)>) {
    let text = taught_text(words);
    if text.lines().count() <= MOST_TAUGHT_LINES {
        return (text, None);
    }
    let slug: String = heading
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let slug: String = slug.chars().take(50).collect();
    let file = format!("references/{}.md", slug.trim_end_matches('-'));
    let opening = text.split("\n\n").next().unwrap_or_default();
    let opening =
        if opening.trim_start().starts_with("```") || opening.lines().count() > MOST_TAUGHT_LINES {
            ""
        } else {
            opening
        };
    let link = format!("In full: [{heading}]({file})");
    let body = if opening.is_empty() {
        link
    } else {
        format!("{opening}\n\n{link}")
    };
    (body, Some((file, format!("# {heading}\n\n{text}\n"))))
}

/// A new skill the person asked for, ready for its first part.
pub fn new_skill_text(name: &str, description: &str) -> String {
    let title = name.replace('-', " ");
    let mut chars = title.chars();
    let title = match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect::<String>(),
        None => title,
    };
    format!("---\nname: {name}\ndescription: {description}\n---\n\n# {title}\n")
}

/// kelve's three questions, in order. Is it true only in this repository?
/// The project's skill. Is it steps for one task that has come up in at
/// least two separate pieces of work? That task's skill. Otherwise it's a
/// default, for the kind of work it was caught in.
pub fn target(only_here: bool, task: Option<(&str, usize)>, kinds: &[WorkKind]) -> Target {
    if only_here {
        return Target::Project;
    }
    if let Some((name, times)) = task
        && times >= TWICE
        && skills::name_problem(name).is_none()
    {
        return Target::Do(name.to_string());
    }
    Target::Like(one_kind(kinds))
}

/// The "how you like it" skill kelve drafts for a kind of work the person
/// has none for yet: its front matter, title and what it's for, no parts.
/// Its description says only when it's used: "Use when reading, writing or
/// reviewing Rust."
pub fn like_draft(kind: WorkKind) -> String {
    let description = kind.when();
    let intro = match kind {
        WorkKind::Everywhere => {
            "How you want your agent to work, whatever the work is.".to_string()
        }
        other => format!("Defaults for {}, in any project.", other.label()),
    };
    Skill::new(kind.name(), &description, kind.label(), &intro).write()
}

/// The project's skill, as kelve names it for a repository: its folder's
/// name, made into a skill's name, or `project`.
pub fn project_name(root: &str) -> String {
    let last = root
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let mut name = String::new();
    for c in last.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            name.push(c);
        } else if !name.ends_with('-') && !name.is_empty() {
            name.push('-');
        }
    }
    let name: String = name
        .trim_matches('-')
        .chars()
        .take(skills::MOST_NAME)
        .collect();
    let name = name.trim_end_matches('-').to_string();
    if skills::name_problem(&name).is_none() {
        name
    } else {
        "project".into()
    }
}

/// A part to add to a skill.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Addition {
    pub skill: String,
    pub section: SectionKind,
    /// The part it goes after; none for the end of its section.
    pub after: Option<String>,
    pub heading: String,
    /// The question the correction answers, as kelve puts it to the person.
    #[serde(default)]
    pub ask: String,
    pub body: String,
    pub evidence: String,
}

/// Where what was shown is already a part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Same {
    pub skill: String,
    pub part: String,
    pub evidence: String,
}

/// Where what was shown contradicts a part, and the part that would replace
/// it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Disagrees {
    pub skill: String,
    pub part: String,
    pub heading: String,
    pub body: String,
    pub evidence: String,
}

/// A new skill to suggest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewSkill {
    pub name: String,
    pub description: String,
    /// `do` or `project`.
    pub kind: skills::SkillKind,
    pub markdown: String,
}

/// What the person taught, placed: the words stay theirs, so this is only
/// where they go and the heading a part needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    /// Which of what they taught, as given.
    pub key: String,
    pub section: SectionKind,
    pub after: Option<String>,
    pub heading: String,
    /// The heading of a part it contradicts: the person chooses.
    pub against: Option<String>,
    /// For a new skill: its name, and what it's for and when to use it.
    pub name: Option<String>,
    pub description: Option<String>,
}

/// The learn job's answer, read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Learned {
    pub additions: Vec<Addition>,
    pub taught: Vec<Placed>,
    pub same: Vec<Same>,
    pub disagrees: Vec<Disagrees>,
    pub new_skill: Option<NewSkill>,
}

impl Learned {
    pub fn is_empty(&self) -> bool {
        self.additions.is_empty()
            && self.taught.is_empty()
            && self.same.is_empty()
            && self.disagrees.is_empty()
            && self.new_skill.is_none()
    }
}

/// The shape the learn job's answer must fit, as a JSON Schema.
pub fn schema() -> Value {
    let part = json!({
        "type": "object",
        "properties": {
            "skill": { "type": "string" },
            "section": { "type": "string", "enum": ["howYouLikeIt", "steps", "watchOutFor"] },
            "after": { "type": "string" },
            "heading": { "type": "string" },
            "ask": { "type": "string" },
            "body": { "type": "string" },
            "evidence": { "type": "string" },
        },
        "required": ["skill", "section", "heading", "body", "evidence"],
    });
    json!({
        "type": "object",
        "properties": {
            "additions": { "type": "array", "items": part },
            "taught": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "key": { "type": "string" },
                        "section": { "type": "string", "enum": ["howYouLikeIt", "steps", "watchOutFor"] },
                        "after": { "type": "string" },
                        "heading": { "type": "string" },
                        "against": { "type": "string" },
                        "name": { "type": "string" },
                        "description": { "type": "string" },
                    },
                    "required": ["key", "section", "heading"],
                },
            },
            "same": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "skill": { "type": "string" },
                        "part": { "type": "string" },
                        "evidence": { "type": "string" },
                    },
                    "required": ["skill", "part", "evidence"],
                },
            },
            "disagrees": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "skill": { "type": "string" },
                        "part": { "type": "string" },
                        "heading": { "type": "string" },
                        "body": { "type": "string" },
                        "evidence": { "type": "string" },
                    },
                    "required": ["skill", "part", "heading", "body", "evidence"],
                },
            },
            "newSkill": {
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "description": { "type": "string" },
                    "kind": { "type": "string", "enum": ["do", "project"] },
                    "markdown": { "type": "string" },
                },
                "required": ["name", "description", "kind", "markdown"],
            },
        },
        "required": ["additions", "same", "disagrees"],
    })
}

/// A skill the learn job was given, whole, by its name and text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Given<'a> {
    pub name: &'a str,
    pub text: &'a str,
}

fn text(v: &Value, field: &str) -> String {
    v[field].as_str().unwrap_or_default().trim().to_string()
}

fn section(word: &str) -> Option<SectionKind> {
    match word {
        "howYouLikeIt" => Some(SectionKind::HowYouLikeIt),
        "steps" => Some(SectionKind::Steps),
        "watchOutFor" => Some(SectionKind::WatchOutFor),
        _ => None,
    }
}

/// A part's heading and body checked: what's wrong, as a sentence.
fn part_problem(what: &str, heading: &str, body: &str) -> Option<String> {
    if heading.is_empty() {
        return Some(format!(
            "{what} has no heading: give the rule itself, in a few words."
        ));
    }
    if heading.contains('\n') {
        return Some(format!("{what}'s heading is more than one line."));
    }
    if body.is_empty() {
        return Some(format!(
            "{what} (“{heading}”) has no body: say why, in a sentence or two."
        ));
    }
    if body.chars().count() > MOST_BODY {
        return Some(format!(
            "{what} (“{heading}”) is longer than {MOST_BODY} characters: keep the why to a sentence or two, and an example only where it's needed."
        ));
    }
    if crate::md::lines(body)
        .iter()
        .any(|l| !l.code && crate::md::heading(l.text).is_some())
    {
        return Some(format!(
            "{what} (“{heading}”) has a heading in its body, which would end the part: use bold, or a list."
        ));
    }
    if crate::redact::redact(body) != body || crate::redact::redact(heading) != heading {
        return Some(format!(
            "{what} (“{heading}”) seems to hold a secret. Take it out."
        ));
    }
    None
}

/// Reads the learn job's answer, against the skills it was given whole:
/// what to add and where, or every problem, as sentences the agent can act
/// on. Every skill named must be one given, and every part named must be in
/// it, as written. From what the person said while an agent worked
/// (`said`), an addition's body is their message, exactly as they said it,
/// which kelve keeps as the start of the rule whatever the agent hands in:
/// it opens as corrections do ("No, …", "Don't …"), so only its heading is
/// held to being the rule.
pub fn read(value: &Value, given: &[Given<'_>], said: bool) -> Result<Learned, Vec<String>> {
    let mut problems = Vec::new();
    if !value.is_object() {
        return Err(vec![
            "The answer must be one JSON object, with additions, same and disagrees.".into(),
        ]);
    }
    let names: Vec<&str> = given.iter().map(|g| g.name).collect();
    let skill_of = |name: &str, problems: &mut Vec<String>| -> Option<Skill> {
        match given.iter().find(|g| g.name == name) {
            Some(g) => Some(Skill::parse(g.text)),
            None => {
                problems.push(format!(
                    "There's no skill “{name}” among those given. Use one of: {}.",
                    names.join(", ")
                ));
                None
            }
        }
    };
    let list = |field: &str, problems: &mut Vec<String>| -> Vec<Value> {
        match &value[field] {
            Value::Null => Vec::new(),
            Value::Array(items) => items.clone(),
            _ => {
                problems.push(format!("{field} must be a list: empty when there's none."));
                Vec::new()
            }
        }
    };
    let mut learned = Learned::default();
    let additions = list("additions", &mut problems);
    if additions.len() > MOST_ADDITIONS {
        problems.push(format!(
            "That's {} additions, and the most is {MOST_ADDITIONS}: keep only what the person showed matters most.",
            additions.len()
        ));
    }
    for (n, a) in additions.iter().enumerate() {
        let what = format!("Addition {}", n + 1);
        let (name, heading, body) = (text(a, "skill"), text(a, "heading"), text(a, "body"));
        let Some(skill) = skill_of(&name, &mut problems) else {
            continue;
        };
        let Some(sec) = section(a["section"].as_str().unwrap_or_default()) else {
            problems.push(format!(
                "{what}'s section must be howYouLikeIt, steps or watchOutFor."
            ));
            continue;
        };
        let evidence = text(a, "evidence");
        problems.extend(part_problem(&what, &heading, &body).or_else(|| {
            if said {
                gate::heading_problem(&what, &heading)
            } else {
                gate::part_problem(&what, &heading, &body, &evidence)
            }
        }));
        if skill.part(&heading).is_some() {
            problems.push(format!(
                "{what}: {name} already has a part “{heading}”. Say so under same, or under disagrees if it says otherwise."
            ));
        }
        let after = Some(text(a, "after")).filter(|s| !s.is_empty());
        if let Some(after) = &after
            && skill.part(after).is_none()
        {
            problems.push(format!(
                "{what} goes after “{after}”, and {name} has no part with that heading. Give a heading exactly as written, or leave after empty."
            ));
        }
        // What it asks is kelve's to put: a question, or nothing.
        let ask = Some(text(a, "ask"))
            .filter(|q| q.ends_with('?') && q.chars().count() <= 200)
            .unwrap_or_default();
        learned.additions.push(Addition {
            skill: name,
            section: sec,
            after,
            heading,
            ask,
            body,
            evidence,
        });
    }
    for (n, t) in list("taught", &mut problems).iter().enumerate() {
        let what = format!("Taught {}", n + 1);
        let (key, heading) = (text(t, "key"), text(t, "heading"));
        if key.is_empty() {
            problems.push(format!("{what} has no key: give it exactly as given."));
        }
        let Some(sec) = section(t["section"].as_str().unwrap_or_default()) else {
            problems.push(format!(
                "{what}'s section must be howYouLikeIt, steps or watchOutFor."
            ));
            continue;
        };
        // Their words are the body, and kelve writes them: only the heading is the agent's.
        problems.extend(
            part_problem(&what, &heading, "Their words.")
                .or_else(|| gate::heading_problem(&what, &heading)),
        );
        let name = Some(text(t, "name")).filter(|s| !s.is_empty());
        let description = Some(text(t, "description")).filter(|s| !s.is_empty());
        if let Some(name) = &name {
            problems.extend(skills::name_problem(name));
        }
        if let Some(description) = &description {
            problems.extend(skills::description_problem(description));
        }
        learned.taught.push(Placed {
            key,
            section: sec,
            after: Some(text(t, "after")).filter(|s| !s.is_empty()),
            heading,
            against: Some(text(t, "against")).filter(|s| !s.is_empty()),
            name,
            description,
        });
    }
    for (n, s) in list("same", &mut problems).iter().enumerate() {
        let (name, part) = (text(s, "skill"), text(s, "part"));
        let Some(skill) = skill_of(&name, &mut problems) else {
            continue;
        };
        if skill.part(&part).is_none() {
            problems.push(format!(
                "Same {}: {name} has no part “{part}”. Give its heading exactly as written.",
                n + 1
            ));
        }
        learned.same.push(Same {
            skill: name,
            part,
            evidence: text(s, "evidence"),
        });
    }
    for (n, d) in list("disagrees", &mut problems).iter().enumerate() {
        let what = format!("Disagrees {}", n + 1);
        let (name, part) = (text(d, "skill"), text(d, "part"));
        let (heading, body) = (text(d, "heading"), text(d, "body"));
        let Some(skill) = skill_of(&name, &mut problems) else {
            continue;
        };
        if skill.part(&part).is_none() {
            problems.push(format!(
                "{what}: {name} has no part “{part}”. Give its heading exactly as written."
            ));
        }
        let evidence = text(d, "evidence");
        problems.extend(
            part_problem(&what, &heading, &body)
                .or_else(|| gate::part_problem(&what, &heading, &body, &evidence)),
        );
        learned.disagrees.push(Disagrees {
            skill: name,
            part,
            heading,
            body,
            evidence,
        });
    }
    match &value["newSkill"] {
        Value::Null => {}
        Value::Object(_) => {
            let s = &value["newSkill"];
            let name = text(s, "name");
            let description = text(s, "description");
            let markdown = s["markdown"].as_str().unwrap_or_default().to_string();
            let kind = match s["kind"].as_str() {
                Some("do") => Some(skills::SkillKind::Do),
                Some("project") => Some(skills::SkillKind::Project),
                _ => {
                    problems.push("newSkill's kind must be do or project.".into());
                    None
                }
            };
            if names.contains(&name.as_str()) {
                problems.push(format!(
                    "newSkill “{name}” is a skill they have: add to it under additions instead."
                ));
            }
            problems.extend(skills::name_problem(&name));
            problems.extend(skills::description_problem(&description));
            for p in skills::check(&markdown) {
                problems.push(format!("newSkill: {p}"));
            }
            let draft = Skill::parse(&markdown);
            if draft.name().as_deref().map(str::trim) != Some(name.as_str()) {
                problems.push(format!(
                    "newSkill's markdown must say `name: {name}` in its front matter."
                ));
            }
            if draft.parts().is_empty() {
                problems.push("newSkill has no parts: each is a `###` heading under `## How you like it`, `## Steps` or `## Watch out for`.".into());
            }
            if let Some(kind) = kind {
                learned.new_skill = Some(NewSkill {
                    name,
                    description,
                    kind,
                    markdown,
                });
            }
        }
        _ => problems.push("newSkill must be an object, or left out.".into()),
    }
    if problems.is_empty() {
        Ok(learned)
    } else {
        Err(problems)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    const RUST: &str = "---
name: rust
description: How Sam wants Rust written. Use when writing Rust.
---

# Rust

## How you like it

### Errors are one enum, with a message for each
Every way a function can fail is a variant.
";

    #[test]
    fn corrections_are_told_from_requests() {
        for said in [
            "no, use a loop here",
            "That should exit 1, not 2",
            "don't add #[allow], fix the warning",
            "We use thiserror for errors",
            "Not that: the breaker opens after five failures",
            "You should use a loop here instead",
            "Why did you add a config setting for that?",
            "That's not how we name tests",
            "Too clever. Write it out.",
            "I said thiserror",
            "Always show the date, not the time",
            // Real ones.
            "No, open the breaker after five failures, not three",
            "wait what that's from the old app I think that screenshot??",
            "Could you put it back the way it was?",
            "ok, no, keep the old name",
        ] {
            assert!(corrects(said), "{said}");
        }
        // A rule said with nothing pointed at is a request.
        for asked in [
            "Add retries to the fetch command",
            "Thanks, looks good",
            "Always show the date",
            "Please always run the tests before you hand over",
            "You should add a test for the empty case too",
            "We should prefer small commits in this repo",
            // Something new, a feature or a question, with no "no, not that".
            "I've realised from all our work today there are soo many debriefs and it's not good, it's too much and feels like work. How can we make it such that agents create less debriefs overall by combining related work into one debrief etc, would be a better experience",
            "How can we make it such that agents create less debriefs?",
            "Can you also add a dark mode?",
            "and we need to add just the debrief half of the screen to always have the answer input higher up the page",
            "Let's do the site next",
            "What if home showed one debrief a day?",
            "Actually, could we keep the list as it is and add a filter?",
            "Also add a test for the empty case",
            // A question, however it goes on: never a correction.
            "do we need the hook or does the hook need to be updated to say hand your work over",
            "Is the hook still needed after this?",
            "ok, what does the learn job do with this",
        ] {
            assert!(!corrects(asked), "{asked}");
        }
        assert!(!corrects(&"no ".repeat(400)));
    }

    #[test]
    fn something_new_goes_where_the_three_questions_say() {
        use WorkKind::*;
        assert_eq!(target(true, None, &[Rust]), Target::Project);
        assert_eq!(
            target(false, Some(("retrying-network-calls", 2)), &[Rust]),
            Target::Do("retrying-network-calls".into())
        );
        // Until a task has come up twice, its lines go where a default would.
        assert_eq!(
            target(false, Some(("retrying-network-calls", 1)), &[Rust]),
            Target::Like(Rust)
        );
        assert_eq!(target(false, None, &[Rust, Rust]), Target::Like(Rust));
        // A correction caught in Rust files goes to Rust, though the session
        // touched its settings too; Everywhere only when no kind is known.
        assert_eq!(
            target(false, None, &[Rust, Config, Rust]),
            Target::Like(Rust)
        );
        assert_eq!(target(false, None, &[]), Target::Like(Everywhere));
    }

    #[test]
    fn a_rule_left_hanging_is_caught() {
        assert_eq!(
            unfinished("Hold the lock behind a `Mutex`, because").as_deref(),
            Some("because")
        );
        assert_eq!(unfinished("A loop, because ").as_deref(), Some("because"));
        assert_eq!(unfinished("Use a crate and\n").as_deref(), Some("and"));
        assert_eq!(
            unfinished("Keep it short, because it's read often.\n\nThen").as_deref(),
            Some("Then")
        );
        assert_eq!(unfinished("Keep it short, because it's read often."), None);
        assert_eq!(unfinished("Name tests as sentences"), None);
        // A connective no sentence ends on is cut off, full stop or not.
        assert_eq!(
            unfinished("Keep it short because.").as_deref(),
            Some("because")
        );
        assert_eq!(unfinished("Use a crate, and…").as_deref(), Some("and"));
        assert_eq!(unfinished("Pick one, or,").as_deref(), Some("or"));
        // A sentence that ends is finished, on whatever word it ends.
        assert_eq!(
            unfinished(
                "By hand while it fits on a screen; a library once it would need more than that."
            ),
            None
        );
        assert_eq!(unfinished("Run it before you commit it."), None);
        assert_eq!(unfinished("If the tests fail, don't do so."), None);
        assert_eq!(unfinished("Commit only then."), None);
        // Code says nothing of how the words end.
        assert_eq!(
            unfinished("Like this:\n\n```rust\nlet a = b && c\n```"),
            None
        );
        assert_eq!(unfinished(""), None);
    }

    #[test]
    fn a_drafted_skill_and_a_projects_name_are_sound() {
        for kind in WorkKind::ALL {
            let draft = like_draft(kind);
            assert_eq!(skills::check(&draft), Vec::<String>::new(), "{draft}");
            assert!(
                draft.contains(&format!("description: {}\n", kind.when())),
                "{draft}"
            );
        }
        assert_eq!(
            project_name("/Users/sam/projects/Ledger_API/"),
            "ledger-api"
        );
        assert_eq!(project_name("/"), "project");
    }

    #[test]
    fn an_answer_names_only_skills_and_parts_it_was_given() {
        let given = [Given {
            name: "rust",
            text: RUST,
        }];
        let good = json!({
            "additions": [{
                "skill": "rust", "section": "howYouLikeIt",
                "after": "Errors are one enum, with a message for each",
                "heading": "Bad arguments exit 1, the tool's own failures exit 2",
                "body": "So scripts can tell a wrong call from a broken tool.",
                "evidence": "They said: that should exit 1",
            }],
            "same": [{ "skill": "rust", "part": "Errors are one enum, with a message for each", "evidence": "Kept the enum." }],
            "disagrees": [],
        });
        let learned = read(&good, &given, false).unwrap();
        assert_eq!(learned.additions.len(), 1);
        assert_eq!(learned.same.len(), 1);
        let bad = json!({
            "additions": [{
                "skill": "python", "section": "howYouLikeIt", "heading": "x", "body": "y", "evidence": "z",
            }, {
                "skill": "rust", "section": "rules", "heading": "x", "body": "y", "evidence": "z",
            }],
            "same": [{ "skill": "rust", "part": "No such part", "evidence": "" }],
            "disagrees": [],
        });
        let problems = read(&bad, &given, false).unwrap_err();
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(problems[0].contains("Use one of: rust"), "{problems:?}");
        assert!(
            read(
                &json!({"additions": [], "same": [], "disagrees": []}),
                &given,
                false
            )
            .unwrap()
            .is_empty()
        );
    }

    #[test]
    fn a_corrections_body_is_the_persons_message_as_they_said_it() {
        let given = [Given {
            name: "rust",
            text: RUST,
        }];
        // As the instructions ask: the message itself, opening as
        // corrections do.
        let answer = |heading: &str, body: &str| {
            json!({
                "additions": [{
                    "skill": "rust", "section": "watchOutFor",
                    "heading": heading,
                    "body": body,
                    "evidence": body,
                }],
                "same": [], "disagrees": [],
            })
        };
        for body in [
            "no, use walkdir",
            "don't unwrap in library code, return the error",
            "I said exit 2 for bad arguments",
        ] {
            let a = answer("Walk folders with walkdir", body);
            assert!(read(&a, &given, true).is_ok(), "{body}");
            // From an edit or a debrief, the body is the why, and isn't.
            assert!(read(&a, &given, false).is_err(), "{body}");
        }
        // The heading is the rule on either path.
        assert!(read(&answer("No, use walkdir", "no, use walkdir"), &given, true).is_err());
        assert!(
            read(
                &answer(
                    "Don't unwrap in library code",
                    "don't unwrap in library code"
                ),
                &given,
                true
            )
            .is_ok()
        );
    }

    #[test]
    fn a_new_skill_must_be_sound_and_new() {
        let given = [Given {
            name: "rust",
            text: RUST,
        }];
        let answer = |markdown: &str| {
            json!({
                "additions": [], "same": [], "disagrees": [],
                "newSkill": {
                    "name": "retrying-network-calls",
                    "description": "Retrying network calls. Use when a network call can fail.",
                    "kind": "do",
                    "markdown": markdown,
                },
            })
        };
        let sound = "---\nname: retrying-network-calls\ndescription: Retrying network calls. Use when a network call can fail.\n---\n\n# Retrying network calls\n\n## Steps\n\n### Retry only what might pass next time\nTimeouts and 5xx, never 4xx.\n";
        assert!(
            read(&answer(sound), &given, false)
                .unwrap()
                .new_skill
                .is_some()
        );
        let empty = "---\nname: retrying-network-calls\ndescription: Use when a network call can fail.\n---\n\n# Retrying\n";
        assert!(read(&answer(empty), &given, false).is_err());
    }
}
