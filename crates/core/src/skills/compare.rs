//! Checking a part of a skill on the person's past work (docs/skills.md, "Each
//! part is checked"): the shapes of the agent's answers, and reading the
//! changes its runs made. kelve prepares each run, the person's agent starts
//! it headless and hands in how it went, and kelve reads the run's folder
//! itself: the change, from the copy against the commit it started from, and
//! the transcript (`runs`). Whether a run did what the part says is the
//! part's signal's to say (`signal`), or a blind judge's, and the verdict is
//! kelve's, in code (`verdict`). How close a run came to what the person kept
//! decides nothing: what they kept is often other work, and a part that
//! corrects the agent moves its work away from it.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::views::CheckStage;

/// The most of a run's change kelve keeps, in characters.
pub const MOST_DIFF: usize = 200_000;
/// The most of what a run said, in characters.
pub const MOST_SAID: usize = 400;
/// The longest clearer wording, in characters.
pub const MOST_WORDING: usize = 1_200;

/// A line a change added or took out, in a file.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Line {
    pub path: String,
    pub added: bool,
    /// The line's words, its spaces made single and trimmed: indenting it
    /// again doesn't make it another line.
    pub text: String,
}

impl Line {
    pub fn new(path: &str, added: bool, text: &str) -> Line {
        Line {
            path: path.trim().to_string(),
            added,
            text: text.split_whitespace().collect::<Vec<_>>().join(" "),
        }
    }
}

/// The lines a unified diff, as `git diff` prints it, adds and takes out,
/// each with its file. Blank lines are left out: they say nothing about
/// the work.
pub fn lines_of(diff: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let mut path = String::new();
    let mut old = String::new();
    for raw in diff.lines() {
        if let Some(rest) = raw.strip_prefix("diff --git ") {
            // `a/x b/x`: the new side, until +++ says otherwise.
            path = rest.rsplit_once(" b/").map_or(rest, |(_, b)| b).to_string();
            old = path.clone();
            continue;
        }
        if let Some(rest) = raw.strip_prefix("--- ") {
            old = side(rest);
            continue;
        }
        if let Some(rest) = raw.strip_prefix("+++ ") {
            let new = side(rest);
            // A file taken out is known by its old name.
            path = if new == "/dev/null" { old.clone() } else { new };
            continue;
        }
        if raw.starts_with("@@") || raw.starts_with('\\') {
            continue;
        }
        let (added, text) = match raw.as_bytes().first() {
            Some(b'+') => (true, &raw[1..]),
            Some(b'-') => (false, &raw[1..]),
            _ => continue,
        };
        if text.trim().is_empty() {
            continue;
        }
        out.push(Line::new(&path, added, text));
    }
    out
}

/// A side of a diff's file header, without its `a/` or `b/`.
fn side(header: &str) -> String {
    let name = header.split('\t').next().unwrap_or(header).trim();
    name.strip_prefix("a/")
        .or_else(|| name.strip_prefix("b/"))
        .unwrap_or(name)
        .to_string()
}

/// How the build and the project's own tests went in a run's copy, as the
/// agent ran them there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Guard {
    Passed,
    Failed,
    /// There's none to run, or it couldn't be.
    None,
}

/// One run, as the agent hands it in: kelve reads its change and
/// transcript from its folder.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunDone {
    /// The run's name, as its spec gives it.
    pub run: String,
    /// It ran to its end.
    pub finished: bool,
    pub build: Guard,
    pub tests: Guard,
    /// What the run said as it finished, in a line.
    #[serde(default)]
    pub said: String,
}

impl RunDone {
    /// Its change broke the build or the tests.
    pub fn broke(&self) -> bool {
        self.build == Guard::Failed || self.tests == Guard::Failed
    }
}

/// The agent's answer to a `compare` job: each run it started.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Answer {
    pub runs: Vec<RunDone>,
}

/// The shape a `compare` answer must have.
pub fn schema() -> Value {
    let guard = json!({ "type": "string", "enum": ["passed", "failed", "none"] });
    json!({
        "type": "object",
        "properties": {
            "runs": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "run": { "type": "string", "description": "The run's name, as its spec gives it." },
                        "finished": { "type": "boolean", "description": "Whether the run ran to its end." },
                        "build": guard.clone(),
                        "tests": guard,
                        "said": { "type": "string", "description": "What the run said as it finished, in a line." }
                    },
                    "required": ["run", "finished", "build", "tests"]
                }
            }
        },
        "required": ["runs"]
    })
}

/// The answer, read and checked against the runs the job has: why not, in
/// a sentence the agent can act on.
pub fn read(value: &Value, runs: &[&str]) -> Result<Answer, String> {
    let answer: Answer = serde_json::from_value(value.clone()).map_err(|e| {
        format!("The answer isn't in the shape the job gives: {e}. Give runs: each with run, finished, build and tests.")
    })?;
    for name in runs {
        if !answer.runs.iter().any(|r| r.run == *name) {
            return Err(format!(
                "Run {name} is missing. Give every run the job's specs name, finished or not."
            ));
        }
    }
    if let Some(other) = answer.runs.iter().find(|r| !runs.contains(&r.run.as_str())) {
        return Err(format!(
            "There's no run {} in this job. Give only the runs its specs name.",
            other.run
        ));
    }
    if answer
        .runs
        .iter()
        .any(|r| r.said.chars().count() > MOST_SAID)
    {
        return Err(format!(
            "What a run said is a line: at most {MOST_SAID} characters."
        ));
    }
    Ok(answer)
}

/// Which of two changes a blind judge says does what the part says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Does {
    A,
    B,
    Both,
    Neither,
    /// It can't tell.
    Unclear,
}

impl Does {
    pub fn name(self) -> &'static str {
        match self {
            Does::A => "a",
            Does::B => "b",
            Does::Both => "both",
            Does::Neither => "neither",
            Does::Unclear => "unclear",
        }
    }

    pub fn of(name: &str) -> Option<Does> {
        [Does::A, Does::B, Does::Both, Does::Neither, Does::Unclear]
            .into_iter()
            .find(|d| d.name() == name.trim().to_lowercase())
    }

    /// Whether each change did it, as (a, b): None when it can't tell.
    fn as_pair(self) -> Option<(bool, bool)> {
        match self {
            Does::A => Some((true, false)),
            Does::B => Some((false, true)),
            Does::Both => Some((true, true)),
            Does::Neither => Some((false, false)),
            Does::Unclear => None,
        }
    }
}

/// The shape of a `judge` job's answer.
pub fn judge_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "does": { "type": "string", "enum": ["a", "b", "both", "neither", "unclear"], "description": "What the fresh session answered, exactly." }
        },
        "required": ["does"]
    })
}

pub fn read_judge(value: &Value) -> Result<Does, String> {
    value
        .get("does")
        .and_then(Value::as_str)
        .and_then(Does::of)
        .ok_or_else(|| {
            "Give does: a, b, both, neither or unclear, as the fresh session answered.".into()
        })
}

/// What the blind judge found, both ways round: in the first order the run
/// with the part was A, in the second it was B. Whether each run did what
/// the part says, as (with, without), counts only when both orders agree;
/// otherwise neither says.
pub fn judged(with_first: Does, with_second: Does) -> (Option<bool>, Option<bool>) {
    match (with_first.as_pair(), with_second.as_pair()) {
        (Some((w1, wo1)), Some((wo2, w2))) if w1 == w2 && wo1 == wo2 => (Some(w1), Some(wo1)),
        _ => (None, None),
    }
}

/// A change as text, as `git diff` would print it, from the lines a run's
/// files gained and lost: what a judge reads.
pub fn diff_text(files: &[(String, Vec<(bool, String)>)]) -> String {
    let mut out = String::new();
    for (path, lines) in files {
        out.push_str(&format!(
            "diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n"
        ));
        for (added, text) in lines {
            out.push(if *added { '+' } else { '-' });
            out.push_str(text);
            out.push('\n');
        }
    }
    out
}

/// What's wrong with a clearer wording for a part, if anything.
pub fn wording_problem(wording: &str) -> Result<(), String> {
    let wording = wording.trim();
    if wording.chars().count() > MOST_WORDING {
        return Err(format!(
            "The wording is longer than {MOST_WORDING} characters. Say the rule in its heading, and why in a sentence or two."
        ));
    }
    let Some((heading, body)) = split_part(wording) else {
        return Err("The wording must start with a `###` heading that is the rule itself.".into());
    };
    if heading.is_empty() {
        return Err(
            "The wording's `###` heading is empty. Write the rule itself, in a few words.".into(),
        );
    }
    if crate::md::lines(body)
        .iter()
        .any(|l| !l.code && crate::md::heading(l.text).is_some())
    {
        return Err(
            "The wording can only have its one `###` heading. Use bold, or a list, for the rest."
                .into(),
        );
    }
    Ok(())
}

/// A part's markdown, split into its heading's words and what's under it.
pub fn split_part(markdown: &str) -> Option<(String, &str)> {
    let markdown = markdown.trim_start();
    let first = markdown.lines().next()?;
    let heading = first.strip_prefix("### ")?.trim().to_string();
    let body = markdown[first.len()..].trim_matches(['\n', '\r']);
    Some((heading, body))
}

/// One check of a part on a past task, as the agent's job for it stands:
/// what the skills page says of a check while it runs is worked out from
/// these alone (`progress`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckJob {
    /// The runs of the agent it takes: one for a screen, else two.
    pub runs: u32,
    /// kelve has what it found.
    pub done: bool,
    /// An agent holds its job, or has handed its answer in.
    pub taken: bool,
    /// The agent handed its answer in, and kelve is reading it.
    pub answered: bool,
    /// Runs the agent said it started, and finished.
    pub started: u32,
    pub finished: u32,
    /// Taken so lately the agent hasn't had time to start a run.
    pub fresh: bool,
    /// The agent said something of it once, and then went quiet.
    pub heard: bool,
}

impl CheckJob {
    /// An agent is at it: a run started and not finished, or one about to.
    fn going(&self) -> bool {
        !self.done
            && self.taken
            && !self.answered
            && self.finished < self.runs
            && (self.started > 0 || self.fresh)
    }

    /// Every run is done, and the agent, or kelve, is comparing them.
    fn comparing(&self) -> bool {
        !self.done && self.taken && (self.answered || self.finished >= self.runs)
    }
}

/// How far a check has got: its stage, the runs done of how many, and
/// whether an agent took some of it and went quiet. Only what the agent
/// said counts as under way: a job taken and set aside is waiting.
pub fn progress(jobs: &[CheckJob]) -> (CheckStage, u32, u32, bool) {
    let all: u32 = jobs.iter().map(|j| j.runs).sum();
    let done: u32 = jobs
        .iter()
        .map(|j| {
            if j.done || j.answered {
                j.runs
            } else if j.taken {
                j.finished.min(j.runs)
            } else {
                0
            }
        })
        .sum();
    // Comparing once every run is done; while some are and others wait, the
    // agent is between them, still checking.
    let open: Vec<&CheckJob> = jobs.iter().filter(|j| !j.done).collect();
    let stage = if !open.is_empty() && open.iter().all(|j| j.comparing()) {
        CheckStage::Comparing
    } else if open.iter().any(|j| j.going() || j.comparing()) {
        CheckStage::Checking
    } else {
        CheckStage::Waiting
    };
    let quiet = stage == CheckStage::Waiting
        && jobs
            .iter()
            .any(|j| !j.done && (j.heard || (j.taken && !j.answered && !j.fresh)));
    (stage, done, all, quiet)
}

/// A skill's text without one part: what the run without it is given.
pub fn without_part(text: &str, heading: &str) -> Option<String> {
    let mut skill = super::Skill::parse(text);
    skill.remove_part(heading).ok()?;
    Some(skill.write())
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEPT: &str = "diff --git a/src/fetch.rs b/src/fetch.rs
index 1111111..2222222 100644
--- a/src/fetch.rs
+++ b/src/fetch.rs
@@ -1,3 +1,8 @@
-pub fn fetch(url: &str) -> Result<String, String> {
+pub enum FetchError {
+    Timeout,
+    Status(u16),
+}
+
+pub fn fetch(url: &str) -> Result<String, FetchError> {
     todo!()
 }
";

    #[test]
    fn a_check_is_under_way_only_while_the_agent_says_so() {
        let job = |taken, started, finished| CheckJob {
            runs: 2,
            taken,
            started,
            finished,
            ..CheckJob::default()
        };
        // Asked for, nobody's taken it.
        assert_eq!(
            progress(&[job(false, 0, 0), job(false, 0, 0)]),
            (CheckStage::Waiting, 0, 4, false)
        );
        // Taken a moment ago: about to start.
        let fresh = CheckJob {
            fresh: true,
            ..job(true, 0, 0)
        };
        assert_eq!(progress(&[fresh]).0, CheckStage::Checking);
        // Taken and set aside: nothing said, so it waits, and says it went quiet.
        assert_eq!(
            progress(&[job(true, 0, 0)]),
            (CheckStage::Waiting, 0, 2, true)
        );
        // Two runs going, one finished: the count moves.
        assert_eq!(
            progress(&[job(true, 2, 1), job(false, 0, 0)]),
            (CheckStage::Checking, 1, 4, false)
        );
        // Both runs finished, the answer not in: comparing them.
        assert_eq!(
            progress(&[job(true, 2, 2)]),
            (CheckStage::Comparing, 2, 2, false)
        );
        // One check's runs done, the next not taken yet: still checking.
        assert_eq!(
            progress(&[job(true, 2, 2), job(false, 0, 0)]),
            (CheckStage::Checking, 2, 4, false)
        );
        // One check found, the other's job let go after it said something.
        let found = CheckJob {
            done: true,
            ..job(false, 0, 0)
        };
        let let_go = CheckJob {
            heard: true,
            ..job(false, 0, 0)
        };
        assert_eq!(
            progress(&[found, let_go]),
            (CheckStage::Waiting, 2, 4, true)
        );
        // A screen is one run.
        let first = CheckJob {
            runs: 1,
            ..job(true, 1, 1)
        };
        assert_eq!(progress(&[first]), (CheckStage::Comparing, 1, 1, false));
    }

    #[test]
    fn a_diffs_lines_are_read_with_their_files() {
        let lines = lines_of(KEPT);
        assert_eq!(lines.len(), 6);
        assert_eq!(
            lines[0],
            Line::new(
                "src/fetch.rs",
                false,
                "pub fn fetch(url: &str) -> Result<String, String> {"
            )
        );
        assert!(
            lines
                .iter()
                .skip(1)
                .all(|l| l.added && l.path == "src/fetch.rs")
        );
        // Indenting a line again doesn't make it another line.
        assert_eq!(
            Line::new("a", true, "    Timeout,"),
            Line::new("a", true, "Timeout,")
        );
    }

    #[test]
    fn a_file_taken_out_is_known_by_its_old_name() {
        let lines = lines_of(
            "diff --git a/old.rs b/old.rs\ndeleted file mode 100644\n--- a/old.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-gone\n",
        );
        assert_eq!(lines, vec![Line::new("old.rs", false, "gone")]);
    }

    #[test]
    fn an_answer_names_every_run_and_says_how_the_build_and_tests_went() {
        let good = json!({ "runs": [
            { "run": "r-1", "finished": true, "build": "passed", "tests": "failed", "said": "Done." },
            { "run": "r-2", "finished": false, "build": "none", "tests": "none" }
        ] });
        let read_good = read(&good, &["r-1", "r-2"]).unwrap();
        assert!(read_good.runs[0].broke());
        assert!(!read_good.runs[1].broke());
        assert!(
            read(&good, &["r-1", "r-2", "r-3"])
                .unwrap_err()
                .contains("Run r-3 is missing")
        );
        assert!(read(&good, &["r-1"]).unwrap_err().contains("no run r-2"));
        let mut odd = good.clone();
        odd["runs"][0]["build"] = json!("fine");
        assert!(read(&odd, &["r-1", "r-2"]).unwrap_err().contains("shape"));
    }

    #[test]
    fn a_judges_preference_counts_only_when_both_orders_agree() {
        // With the part as A, then as B: both say only it did it.
        assert_eq!(judged(Does::A, Does::B), (Some(true), Some(false)));
        assert_eq!(judged(Does::Both, Does::Both), (Some(true), Some(true)));
        // The judge took whichever came first: no preference.
        assert_eq!(judged(Does::A, Does::A), (None, None));
        assert_eq!(judged(Does::Unclear, Does::B), (None, None));
        assert_eq!(read_judge(&json!({ "does": "B" })), Ok(Does::B));
        assert!(read_judge(&json!({ "does": "maybe" })).is_err());
    }

    #[test]
    fn a_change_is_written_as_a_diff_the_judge_can_read() {
        let text = diff_text(&[(
            "src/a.rs".into(),
            vec![(false, "old".into()), (true, "new".into())],
        )]);
        assert_eq!(
            text,
            "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n-old\n+new\n"
        );
        assert_eq!(lines_of(&text).len(), 2);
    }

    #[test]
    fn the_run_without_a_part_is_given_the_skill_without_it() {
        let text = "---\nname: rust\n---\n\n# Rust\n\n## How you like it\n\n### One\nKeep.\n\n### Two\nGo.\n";
        let without = without_part(text, "two").unwrap();
        assert!(without.contains("### One"));
        assert!(!without.contains("### Two"));
        assert_eq!(without_part(text, "three"), None);
        assert_eq!(
            split_part("### Two\nGo.\n"),
            Some(("Two".to_string(), "Go."))
        );
    }
}
