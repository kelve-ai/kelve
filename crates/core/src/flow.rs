//! The flow language: how a person writes the way their agent works
//! through a task, as plain steps and blocks.
//!
//! ```text
//! read terms.md
//! ask Sam: how much, and from when?
//! edit invoice.rs: add the fee; pass today's date in   # a clock can't be tested
//!
//! when a test I didn't write fails:
//!     read it and work out why
//!     fix the cause, or tell Sam
//!
//! say: Done. 2% once, after 30 days.
//! ```
//!
//! [`lex`] gives a flow's tokens, for colouring, and [`parse`] its lines and
//! the tree their indentation makes. Nothing is ever a syntax error: a line
//! that can't be read as anything else is a thought. What a step does is
//! decided in [`crate::world`]. `docs/flows.md` is the language for people;
//! the web app's own small lexer is kept in step with this one by the golden
//! files in `content/tests/lex/`.

mod line;
mod parse;
pub(crate) mod pattern;

pub(crate) use line::uncommented;
pub use line::{Keyword, Line, LineKind, Names, Token, TokenKind, Verb, about_changes, read};
pub use parse::{Block, DEEPEST, Flow, Node, Step, lex, parse};
pub use pattern::norm;

#[cfg(test)]
mod tests {
    use super::*;

    /// A small generator of lines, with no dependency: a fixed sequence of
    /// pseudo-random numbers, so a failure is the same every time.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
            from[(self.next() % from.len() as u64) as usize]
        }
    }

    const PIECES: &[&str] = &[
        "read",
        "edit",
        "run",
        "ask",
        "say",
        "think",
        "plan",
        "hand",
        "search",
        "when",
        "before",
        "after",
        "if",
        "otherwise",
        "else",
        "unless",
        "stop",
        "Sam",
        "Sam:",
        "invoice.rs",
        "tests/invoice.rs",
        "x.rs",
        ":",
        "::",
        "#",
        " # ",
        "\t",
        "    ",
        "because",
        "so that",
        "in case",
        "\"",
        "“",
        "”",
        "’",
        "?",
        ".",
        "-",
        "—",
        "£2",
        "é",
        "日本",
        "🙂",
        "\u{a0}",
        "\u{feff}",
        "\r",
        "fix",
        "try",
        "tell",
        "let Sam know",
        "it",
        "again",
        "the tests",
        "plan:",
        "when a test fails:",
        "done",
        "x",
        "",
        " ",
        "[",
        "\\",
        "\u{301}",
    ];

    fn random_line(rng: &mut Rng) -> String {
        let n = rng.next() % 9;
        let mut s = String::new();
        for _ in 0..n {
            s.push_str(rng.pick(PIECES));
            if rng.next().is_multiple_of(3) {
                s.push(' ');
            }
        }
        s
    }

    #[test]
    fn any_input_is_read_without_panicking() {
        let names = Names::new(
            &["invoice.rs", "tests/invoice.rs"],
            &["Sam", "helper-1"],
            None,
            false,
        );
        let keys = Names::new(&[], &[], None, true);
        let few = Names::new(&[], &["Sam"], Some(&[Verb::Read, Verb::Say]), false);
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        for _ in 0..3000 {
            let lines = rng.next() % 12;
            let text: Vec<String> = (0..lines).map(|_| random_line(&mut rng)).collect();
            let text = text.join("\n");
            for names in [&names, &keys, &few] {
                let flow = parse(&text, names);
                assert_eq!(flow.lines.len(), text.split('\n').count());
                // Each line's tokens cover it, end to end, on characters.
                let mut start = 0;
                for (i, raw) in text.split('\n').enumerate() {
                    assert!(raw.starts_with(uncommented(raw)));
                    let mut at = start;
                    for t in flow.tokens.iter().filter(|t| t.line as usize == i + 1) {
                        assert_eq!(t.start, at, "{text:?}");
                        assert!(text.is_char_boundary(t.start) && text.is_char_boundary(t.end));
                        at = t.end;
                    }
                    assert!(at == start || at == start + raw.len(), "{text:?}");
                    start += raw.len() + 1;
                }
            }
        }
    }

    #[test]
    fn bytes_that_are_not_text_still_read() {
        let names = Names::default();
        let all: String = (0u32..0x3000).filter_map(char::from_u32).collect();
        let _ = parse(&all, &names);
        let _ = parse(&"\t".repeat(10_000), &names);
        let _ = parse(&"a:".repeat(10_000), &names);
    }
}
