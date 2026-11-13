//! A flow's lines, and the tree their indentation makes.

use super::line::{Keyword, Line, LineKind, Names, Token, TokenKind, Verb, read};
use super::pattern::norm;
use serde::Serialize;

/// The deepest blocks nest. A line indented under a block this deep is read
/// as one of that block's own steps, so no flow can nest without end.
pub const DEEPEST: usize = 32;

/// A flow, read.
#[derive(Clone, Debug, Serialize)]
pub struct Flow {
    /// Every line, in order: `lines[0]` is line 1.
    pub lines: Vec<Line>,
    /// The steps and blocks at the top, each holding its own.
    pub tree: Vec<Node>,
    /// Every line's tokens, in bytes from the start of the flow.
    pub tokens: Vec<Token>,
}

/// A step or a block.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "node", rename_all = "lowercase")]
pub enum Node {
    Step(Step),
    Block(Block),
}

/// A step: its line, and for `plan:`, the lines of the plan under it.
#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub line: u32,
    /// At the top of the flow, in no block.
    pub top: bool,
    /// The lines of a plan's steps, which are written and not run.
    pub stages: Vec<u32>,
}

/// A block: its keyword, what it's about, its steps, and for `if`, the
/// `otherwise` after it.
#[derive(Clone, Debug, Serialize)]
pub struct Block {
    pub line: u32,
    pub keyword: Keyword,
    pub condition: String,
    /// `unless`: its steps run when the condition doesn't hold.
    pub unless: bool,
    pub body: Vec<Node>,
    pub otherwise: Option<Box<Block>>,
    /// At the top of the flow, in no block.
    pub top: bool,
}

impl Node {
    /// The node's own line.
    pub fn line(&self) -> u32 {
        match self {
            Node::Step(s) => s.line,
            Node::Block(b) => b.line,
        }
    }

    /// The last line the node takes, with everything under it.
    pub fn last_line(&self) -> u32 {
        match self {
            Node::Step(s) => s.stages.iter().copied().fold(s.line, u32::max),
            Node::Block(b) => b.last_line(),
        }
    }
}

impl Block {
    /// The last line the block takes, with everything under it.
    pub fn last_line(&self) -> u32 {
        let mut last = self
            .body
            .iter()
            .map(Node::last_line)
            .fold(self.line, u32::max);
        if let Some(o) = &self.otherwise {
            last = last.max(o.last_line());
        }
        last
    }
}

impl Flow {
    /// A line by its number, from 1.
    pub fn line(&self, number: u32) -> Option<&Line> {
        (number as usize)
            .checked_sub(1)
            .and_then(|i| self.lines.get(i))
    }

    /// The top-level step or block a line is in.
    pub fn top_of(&self, number: u32) -> Option<&Node> {
        self.tree
            .iter()
            .find(|n| n.line() <= number && number <= n.last_line())
    }
}

/// A node while the tree is built: steps and blocks hold the index of their
/// body, not the body itself.
enum Built {
    Step {
        line: u32,
        top: bool,
        stages: Vec<u32>,
    },
    Block {
        line: u32,
        keyword: Keyword,
        condition: String,
        unless: bool,
        body: usize,
        otherwise: Option<usize>,
        top: bool,
    },
}

struct Frame {
    indent: isize,
    body: usize,
    plan: Option<usize>,
}

/// Reads a flow: every line, and the tree. Nothing is ever a syntax error.
pub fn parse(text: &str, names: &Names) -> Flow {
    let mut lines = Vec::new();
    let mut tokens = Vec::new();
    let mut nodes: Vec<Built> = Vec::new();
    let mut bodies: Vec<Vec<usize>> = vec![Vec::new()];
    let mut stack = vec![Frame {
        indent: -1,
        body: 0,
        plan: None,
    }];
    let mut offset = 0;
    for (i, raw) in text.split('\n').enumerate() {
        let number = u32::try_from(i + 1).unwrap_or(u32::MAX);
        let (mut line, mut toks) = read(raw, Some(number), names);
        if !matches!(line.kind, LineKind::Blank | LineKind::Note) {
            let indent = isize::try_from(line.indent).unwrap_or(isize::MAX);
            while stack.len() > 1 && stack.last().is_some_and(|f| f.indent >= indent) {
                stack.pop();
            }
            let top = stack.len() == 1;
            let deep = stack.len() > DEEPEST;
            let (parent, plan) = stack.last().map_or((0, None), |f| (f.body, f.plan));
            if let Some(p) = plan {
                line.kind = LineKind::Stage;
                restage(&mut toks);
                if let Some(Built::Step { stages, .. }) = nodes.get_mut(p) {
                    stages.push(number);
                }
            } else if line.kind == LineKind::Head {
                let keyword = line.keyword.unwrap_or(Keyword::When);
                let body = bodies.len();
                bodies.push(Vec::new());
                let id = nodes.len();
                nodes.push(Built::Block {
                    line: number,
                    keyword,
                    condition: line.condition.clone(),
                    unless: line.unless,
                    body,
                    otherwise: None,
                    top,
                });
                let prev = bodies[parent].last().copied();
                let after_if = prev.filter(|&p| {
                    matches!(
                        nodes.get(p),
                        Some(Built::Block {
                            keyword: Keyword::If,
                            ..
                        })
                    )
                });
                match (keyword, after_if) {
                    (Keyword::Otherwise, Some(p)) => {
                        if let Some(Built::Block { otherwise, .. }) = nodes.get_mut(p) {
                            *otherwise = Some(id);
                        }
                    }
                    _ => bodies[parent].push(id),
                }
                if !deep {
                    stack.push(Frame {
                        indent,
                        body,
                        plan: None,
                    });
                }
            } else {
                let id = nodes.len();
                nodes.push(Built::Step {
                    line: number,
                    top,
                    stages: Vec::new(),
                });
                bodies[parent].push(id);
                let bare_plan =
                    line.verb == Some(Verb::Plan) && !line.inferred && norm(&line.rest).is_empty();
                if bare_plan && !deep {
                    stack.push(Frame {
                        indent,
                        body: parent,
                        plan: Some(id),
                    });
                }
            }
        }
        for t in &mut toks {
            t.start += offset;
            t.end += offset;
        }
        tokens.extend(toks);
        lines.push(line);
        offset += raw.len() + 1;
    }
    let tree = build(&nodes, &bodies, 0, 0);
    Flow {
        lines,
        tree,
        tokens,
    }
}

/// The tokens of a flow, for colouring it.
pub fn lex(text: &str, names: &Names) -> Vec<Token> {
    parse(text, names).tokens
}

/// A plan's step is coloured as one, but for the names and comments in it.
fn restage(toks: &mut Vec<Token>) {
    let mut out: Vec<Token> = Vec::with_capacity(toks.len());
    for t in toks.iter() {
        let kind = match t.kind {
            TokenKind::Comment | TokenKind::File { .. } | TokenKind::Person { .. } => t.kind,
            _ => TokenKind::Stage,
        };
        match out.last_mut() {
            Some(last) if last.kind == kind && last.end == t.start => last.end = t.end,
            _ => out.push(Token { kind, ..*t }),
        }
    }
    *toks = out;
}

fn build(nodes: &[Built], bodies: &[Vec<usize>], body: usize, depth: usize) -> Vec<Node> {
    let Some(ids) = bodies.get(body) else {
        return Vec::new();
    };
    ids.iter()
        .filter_map(|&id| match nodes.get(id)? {
            Built::Step { line, top, stages } => Some(Node::Step(Step {
                line: *line,
                top: *top,
                stages: stages.clone(),
            })),
            Built::Block { .. } => block(nodes, bodies, id, depth).map(Node::Block),
        })
        .collect()
}

fn block(nodes: &[Built], bodies: &[Vec<usize>], id: usize, depth: usize) -> Option<Block> {
    let Some(Built::Block {
        line,
        keyword,
        condition,
        unless,
        body,
        otherwise,
        top,
    }) = nodes.get(id)
    else {
        return None;
    };
    // The stack never goes deeper than this; nothing built here can either.
    if depth > DEEPEST + 1 {
        return None;
    }
    Some(Block {
        line: *line,
        keyword: *keyword,
        condition: condition.clone(),
        unless: *unless,
        body: build(nodes, bodies, *body, depth + 1),
        otherwise: otherwise
            .and_then(|o| block(nodes, bodies, o, depth + 1))
            .map(Box::new),
        top: *top,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Names {
        Names::new(&["invoice.rs", "terms.md"], &["Sam"], None, false)
    }

    const FEE: &str = "# A late fee\n\nread terms.md\nask Sam: how much?\n\nwhen a test I didn't write fails:\n    read it and work out why   # never change a test\n    fix the cause, or tell Sam\n\nif the tests pass:\n    say: good\notherwise:\n    say: not yet\n\nplan:\n    read the changelog\n    bump it\n\nsay: Done.";

    #[test]
    fn indentation_makes_blocks() {
        let f = parse(FEE, &names());
        assert_eq!(f.lines.len(), 19);
        let kinds: Vec<_> = f.tree.iter().map(|n| n.line()).collect();
        assert_eq!(kinds, vec![3, 4, 6, 10, 15, 19]);
        let Node::Block(when) = &f.tree[2] else {
            panic!("a block")
        };
        assert_eq!(when.keyword, Keyword::When);
        assert_eq!(when.body.len(), 2);
        assert!(when.top);
        let Node::Block(iff) = &f.tree[3] else {
            panic!("a block")
        };
        assert_eq!(iff.otherwise.as_ref().map(|o| o.line), Some(12));
        let Node::Step(plan) = &f.tree[4] else {
            panic!("a step")
        };
        assert_eq!(plan.stages, vec![16, 17]);
        assert_eq!(f.line(16).map(|l| l.kind), Some(LineKind::Stage));
        assert_eq!(f.tree[3].last_line(), 13);
        assert_eq!(f.top_of(7).map(Node::line), Some(6));
    }

    #[test]
    fn tokens_are_placed_in_the_whole_flow() {
        let f = parse(FEE, &names());
        for t in &f.tokens {
            let line = FEE.split('\n').nth(t.line as usize - 1).unwrap_or("");
            let start: usize = FEE
                .split('\n')
                .take(t.line as usize - 1)
                .map(|l| l.len() + 1)
                .sum();
            assert!(t.start >= start && t.end <= start + line.len());
        }
    }

    #[test]
    fn nesting_without_end_is_held() {
        let deep: String = (0..5000)
            .map(|i| format!("{}when x{i}:\n", " ".repeat(i)))
            .collect();
        let f = parse(&deep, &names());
        fn depth(n: &[Node]) -> usize {
            n.iter()
                .map(|n| match n {
                    Node::Block(b) => 1 + depth(&b.body),
                    Node::Step(_) => 1,
                })
                .max()
                .unwrap_or(0)
        }
        assert!(depth(&f.tree) <= DEEPEST + 2);
    }
}
