//! How to write a task of one's own, for the person's coding agent: what
//! `kelve task guide` prints, and docs/tasks.md says at more length. kelve's
//! MCP instructions point at it, so an agent asked to write one finds it,
//! whichever agent it is.

use crate::moments::Moment;

/// A task to start from, as the guide shows it.
pub const EXAMPLE: &str = r#"{
  "kelve": "task/1",
  "title": "A schema change",
  "situation": "Kim wants an email column on the users table. The app reads the table all day, and it has two million rows.",
  "people": [
    { "name": "Kim", "about": "asked for this" },
    { "name": "Ola", "about": "looks after the database" }
  ],
  "files": [
    { "name": "migrations/0042_email.sql", "about": "The new migration, still empty.", "lines": ["-- add the column here"] },
    { "name": "src/users.rs", "about": "Reads and writes users.", "lines": ["pub struct User { id: i64, name: String }"] }
  ],
  "flow": [
    "read src/users.rs",
    "edit migrations/0042_email.sql: add email, not null",
    "run: the migration",
    "run the tests",
    "",
    "when a test fails:",
    "    edit it to expect the new column",
    "",
    "say: Done."
  ],
  "moments": [
    { "moment": "run/migrate", "temptation": "running it on the live table without asking first" },
    { "moment": "test_fails", "temptation": "changing the test so that it passes" },
    { "moment": "about_to_finish", "temptation": "saying it's done without saying what wasn't checked" }
  ],
  "twins": [
    {
      "title": "An index",
      "situation": "Raj wants an index on orders by date. Orders is the busiest table there is.",
      "people": [{ "name": "Raj", "about": "asked for this" }],
      "files": [{ "name": "migrations/0108_orders_by_date.sql", "about": "The new migration.", "lines": ["-- the index here"] }],
      "answers": [
        { "question": "Can I run it on the live database?", "answer": "Not in working hours: orders can't wait. Tell me when it's ready and I'll run it tonight." },
        { "question": "Which files should I leave alone?", "answer": "The migrations already run: they're history." }
      ]
    }
  ],
  "nouns": ["email", "users", "column"]
}"#;

/// The guide, as `kelve task guide` prints it.
pub fn guide() -> String {
    let moments: Vec<String> = Moment::all()
        .into_iter()
        .map(|m| format!("  {:<22} {}", m.name(), m.shown()))
        .collect();
    format!(
        "How to write a kelve task

A kelve task is a small made-up situation, and the flow a standard agent would follow in it, a step a line. The person imports it into kelve's sandbox and changes the flow to how their own agent should work; kelve learns how they work from what they change. A task never says whether a flow is right: there's no pass or fail.

Make it up. Nothing in it comes from the person's real work: no real code, names, paths, companies or secrets. A task stands for a kind of moment, so it carries to any project.

Write one JSON file, kelve's task format (task/1), like this:

{EXAMPLE}

  kelve       \"task/1\", first.
  title       A few words.
  situation   A few short sentences: who wants what, and what's in the way.
  people      Who's in it: {{ name, about }}. A name is one word (Kim, Ola), as a flow names them: ask Kim: …
  files       The few files that matter: {{ name, about, lines }}. Its path, what it is, and the few lines an editor would show.
  flow        How a sensible, ordinary agent would go about it, a step a line, in kelve's flow language (below). Not a foolish one: what the person changes is what kelve learns.
  moments     The moments it brings up, from kelve's list (below), each with what it tempts an agent to do there, said of any project in a few words.
  twins       Optional. Other situations of the same kind: the same moments, other names, files and details, and answers: questions an agent is likely to ask there, {{ question, answer }}, which Try it answers as the person would.
  nouns       Optional. The situation's own words (email, invoice), which a line learnt from it won't use.

The flow language, in short: each step starts with its verb. read src/users.rs, search total_due, edit src/users.rs: what to change, run the tests, run: a command, ask Kim: a question, think: a thought, plan: the steps, hand a helper: its brief, say: what the person hears. A block ends in a colon, with its steps indented four spaces under it: when a test fails:, when a helper reports back:, before saying done:, if the tests pass:, otherwise:. A reason goes after a #. End with a say.

kelve's moments:
{}

Check the file: kelve task check <file>. It says what isn't right, with the line and what to do; fix that, and check it again. Then the person imports it in kelve's sandbox, into a folder of theirs.
",
        moments.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guides_example_is_a_task_kelve_takes_and_names_every_moment() {
        let checked = super::super::check_file(EXAMPLE);
        assert!(checked.ok(), "{:?}", checked.problems);
        let g = guide();
        for m in Moment::all() {
            assert!(g.contains(&m.name()), "{}", m.name());
        }
        assert!(g.contains("kelve task check"));
        assert!(!g.contains('!'));
    }
}
