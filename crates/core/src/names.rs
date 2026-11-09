//! Names in code, for exploring the code beside a debrief: where a name is
//! defined, the places it's used, and finding a file or a name by a few of
//! its letters. kelve runs nothing to know this. A definition is a line that
//! looks like one in its language (`fn`, `def`, `class`, a constant at the top
//! of a file and the like), and a use is the name as a whole word. So it can
//! miss one, or find another thing with the same name, and the app says it
//! goes by the name.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use crate::text::re;

/// What a definition defines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NameKind {
    Function,
    Type,
    Constant,
    Variable,
    Module,
}

impl NameKind {
    /// The word the app shows for it.
    pub fn word(self) -> &'static str {
        match self {
            NameKind::Function => "function",
            NameKind::Type => "type",
            NameKind::Constant => "constant",
            NameKind::Variable => "variable",
            NameKind::Module => "module",
        }
    }
}

/// A name defined in a file: what it is, and its line, from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Defined {
    pub name: String,
    pub kind: NameKind,
    pub line: u32,
}

use NameKind::{Constant as K, Function as F, Module as M, Type as T, Variable as V};

/// A top-level constant or variable: upper case reads as a constant.
const TOP: NameKind = V;

/// What a definition looks like in each family of languages: a pattern for a
/// line, the name its first group, and what it defines. A pattern starting
/// `^\S` or `^(?:export` matches only at the top of a file, unindented, as a
/// variable there is the file's own and one indented is a local.
const C_LIKE_TYPES: &str = r"^\s*(?:typedef\s+)?(?:struct|class|union|enum(?:\s+class)?|namespace)\s+([A-Za-z_]\w*)\s*(?:[:{;]|$|final\b)";
static RUST: &[(&str, NameKind)] = &[
    (
        r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:(?:default|async|const|unsafe|extern(?:\s+[^\s]+)?)\s+)*fn\s+([A-Za-z_]\w*)",
        F,
    ),
    (
        r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(?:struct|enum|trait|union|type)\s+([A-Za-z_]\w*)",
        T,
    ),
    (
        r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const|static(?:\s+mut)?)\s+([A-Za-z_]\w*)\s*:",
        K,
    ),
    (r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_]\w*)", M),
    (r"^\s*macro_rules!\s*([A-Za-z_]\w*)", F),
];
static PYTHON: &[(&str, NameKind)] = &[
    (r"^\s*(?:async\s+)?def\s+([A-Za-z_]\w*)", F),
    (r"^\s*class\s+([A-Za-z_]\w*)", T),
    (r"^([A-Za-z_]\w*)\s*(?::[^=]+)?=[^=]", TOP),
];
static JS: &[(&str, NameKind)] = &[
    (
        r"^\s*(?:export\s+)?(?:default\s+)?(?:async\s+)?function\s*\*?\s*([A-Za-z_$][\w$]*)",
        F,
    ),
    (
        r"^\s*(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:abstract\s+)?class\s+([A-Za-z_$][\w$]*)",
        T,
    ),
    (
        r"^\s*(?:export\s+)?(?:declare\s+)?(?:interface|type|enum|namespace)\s+([A-Za-z_$][\w$]*)",
        T,
    ),
    (
        r"^(?:export\s+)?(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*(?::[^=]+)?=\s*(?:async\s+)?(?:function\b|\([^)]*\)\s*(?::[^=]+)?=>|[A-Za-z_$][\w$]*\s*=>)",
        F,
    ),
    (
        r"^(?:export\s+)?(?:const|let|var)\s+([A-Za-z_$][\w$]*)",
        TOP,
    ),
    (
        r"^\s+(?:(?:public|private|protected|static|async|readonly|override|abstract|get|set)\s+)*\*?([A-Za-z_$][\w$]*)\s*(?:<[^>]*>)?\([^)]*\)\s*(?::\s*[^{=]+)?\{\s*$",
        F,
    ),
];
static GO: &[(&str, NameKind)] = &[
    (r"^func\s+(?:\([^)]*\)\s*)?([A-Za-z_]\w*)", F),
    (r"^type\s+([A-Za-z_]\w*)", T),
    (r"^\s*([A-Za-z_]\w*)\s+(?:struct|interface)\s*\{", T),
    (r"^(?:const|var)\s+([A-Za-z_]\w*)", TOP),
];
/// Java, C#, Kotlin, Scala, Groovy, Dart, Swift, D: classes and the like, then methods.
static JVM_LIKE: &[(&str, NameKind)] = &[
    (
        r"\b(?:class|interface|enum|record|struct|object|trait|protocol|extension|actor)\s+([A-Za-z_]\w*)",
        T,
    ),
    (
        r"^\s*(?:@\w+(?:\([^)]*\))?\s+)*(?:(?:public|private|protected|internal|open|override|static|final|abstract|suspend|inline|operator|infix|async|virtual|sealed|partial|extern|unsafe|mutating|fileprivate|lazy|implicit)\s+)*(?:fun|def|func)\s+(?:<[^>]*>\s*)?(?:[A-Za-z_][\w.]*\.)?([A-Za-z_]\w*)",
        F,
    ),
    (
        r"^\s*(?:@\w+(?:\([^)]*\))?\s+)*(?:(?:public|private|protected|internal|static|final|abstract|override|virtual|async|synchronized|native|sealed|partial|extern|unsafe|new|default)\s+)+[\w<>\[\],.?]+(?:\s*<[^>]*>)?\s+([A-Za-z_]\w*)\s*\([^;]*$",
        F,
    ),
    (
        r"^\s*(?:(?:public|private|protected|internal)\s+)?(?:static\s+)?(?:const|final|val|let)\s+(?:[\w<>\[\]?]+\s+)?([A-Z][A-Z0-9_]+)\b",
        K,
    ),
    (r"^(?:val|var|let)\s+([A-Za-z_]\w*)", TOP),
];
static C_LIKE: &[(&str, NameKind)] = &[
    (C_LIKE_TYPES, T),
    (
        r"^[A-Za-z_][\w\s\*&:<>,]*?[\s\*&]\**(?:[A-Za-z_]\w*::)*~?([A-Za-z_]\w*)\s*\([^;]*$",
        F,
    ),
    (r"^\s*#\s*define\s+([A-Za-z_]\w*)", K),
    (r"^\s*typedef\b[^;]*?\b([A-Za-z_]\w*)\s*;", T),
];
static OBJECTIVE_C: &[(&str, NameKind)] = &[
    (
        r"^\s*@(?:interface|protocol|implementation)\s+([A-Za-z_]\w*)",
        T,
    ),
    (r"^\s*[-+]\s*\([^)]*\)\s*([A-Za-z_]\w*)", F),
    (C_LIKE_TYPES, T),
    (
        r"^[A-Za-z_][\w\s\*&]*?[\s\*&]\**([A-Za-z_]\w*)\s*\([^;]*$",
        F,
    ),
    (r"^\s*#\s*define\s+([A-Za-z_]\w*)", K),
];
static RUBY: &[(&str, NameKind)] = &[
    (r"^\s*def\s+(?:self\.)?([A-Za-z_]\w*[?!=]?)", F),
    (
        r"^\s*(?:class|module|struct|enum|lib)\s+(?:[A-Z]\w*::)*([A-Z]\w*)",
        T,
    ),
    (r"^\s*([A-Z][A-Z0-9_]*)\s*=[^=]", K),
    (r"^\s*macro\s+([a-z_]\w*)", F),
];
static PHP: &[(&str, NameKind)] = &[
    (r"\bfunction\s+&?([A-Za-z_]\w*)", F),
    (
        r"^\s*(?:(?:abstract|final|readonly)\s+)*(?:class|interface|trait|enum)\s+([A-Za-z_]\w*)",
        T,
    ),
    (
        r"^\s*(?:(?:public|private|protected)\s+)?const\s+([A-Za-z_]\w*)",
        K,
    ),
];
static LUA: &[(&str, NameKind)] = &[
    (
        r"^\s*(?:local\s+)?function\s+(?:[\w.]+[.:])?([A-Za-z_]\w*)",
        F,
    ),
    (
        r"^\s*(?:local\s+)?(?:[\w.]+\.)?([A-Za-z_]\w*)\s*=\s*function\b",
        F,
    ),
    (r"^local\s+([A-Za-z_]\w*)\s*=", TOP),
];
static PERL: &[(&str, NameKind)] = &[
    (r"^\s*sub\s+([A-Za-z_]\w*)", F),
    (r"^\s*package\s+(?:\w+::)*(\w+)", M),
    (r"^\s*use\s+constant\s+([A-Za-z_]\w*)", K),
];
static SHELL: &[(&str, NameKind)] = &[
    (r"^\s*(?:function\s+)?([A-Za-z_][\w-]*)\s*\(\)", F),
    (r"^\s*function\s+([A-Za-z_][\w-]*)", F),
    (
        r"^(?:export\s+|readonly\s+|declare\s+(?:-\w+\s+)?)?([A-Za-z_]\w*)=",
        TOP,
    ),
];
static POWERSHELL: &[(&str, NameKind)] = &[
    (
        r"(?i)^\s*(?:function|filter)\s+(?:global:|script:)?([A-Za-z_][\w-]*)",
        F,
    ),
    (r"(?i)^\s*class\s+([A-Za-z_]\w*)", T),
    (r"(?i)^\s*enum\s+([A-Za-z_]\w*)", T),
];
static HASKELL: &[(&str, NameKind)] = &[
    (r"^([a-z_][\w']*)\s*::", F),
    (
        r"^(?:data|newtype|type(?:\s+family)?|class)\s+(?:\([^)]*\)\s*=>\s*)?([A-Z][\w']*)",
        T,
    ),
    (r"^module\s+(?:[A-Z]\w*\.)*([A-Z]\w*)", M),
];
static ELM: &[(&str, NameKind)] = &[
    (r"^([a-z_]\w*)\s*:", F),
    (r"^type\s+(?:alias\s+)?([A-Z]\w*)", T),
    (r"^port\s+([a-z_]\w*)", F),
    (r"^module\s+(?:[A-Z]\w*\.)*([A-Z]\w*)", M),
];
static ML: &[(&str, NameKind)] = &[
    (
        r"^\s*(?:let|and|member|static\s+member|override\s+member|abstract\s+member)\s+(?:rec\s+|inline\s+|private\s+|mutable\s+)*(?:[a-z_]\w*\.)?([A-Za-z_][\w']*)",
        F,
    ),
    (
        r"^\s*(?:type|and)\s+(?:'?\w+\s+|\([^)]*\)\s+)?([A-Za-z_]\w*)\s*(?:<[^>]*>)?\s*(?:=|\(|$)",
        T,
    ),
    (r"^\s*module\s+(?:type\s+)?([A-Z]\w*)", M),
    (r"^\s*exception\s+([A-Z]\w*)", T),
];
static ERLANG: &[(&str, NameKind)] = &[
    (r"^([a-z][\w@]*)\s*\(", F),
    (r"^-record\(\s*([a-z][\w@]*)", T),
    (r"^-define\(\s*([A-Za-z_]\w*)", K),
    (r"^-type\s+([a-z][\w@]*)", T),
];
static LISP: &[(&str, NameKind)] = &[
    (
        r"\((?:defn-?|defmacro|defun|defmulti|define-syntax|define|defgeneric|defmethod|cl-defun)\s+\(?([^\s()\[\]{}]+)",
        F,
    ),
    (
        r"\((?:defstruct|defclass|defrecord|defprotocol|deftype|define-record-type|definterface)\s+\(?([^\s()\[\]{}]+)",
        T,
    ),
    (
        r"\((?:def|defvar|defparameter|defconst|defconstant|defonce|defcustom)\s+([^\s()\[\]{}]+)",
        V,
    ),
    (r"\((?:ns|defpackage|define-module)\s+([^\s()\[\]{}]+)", M),
];
static JULIA: &[(&str, NameKind)] = &[
    (r"^\s*function\s+(?:[\w.]+\.)?([A-Za-z_]\w*!?)", F),
    (r"^\s*(?:mutable\s+)?struct\s+([A-Za-z_]\w*)", T),
    (r"^\s*(?:abstract|primitive)\s+type\s+([A-Za-z_]\w*)", T),
    (r"^\s*macro\s+([A-Za-z_]\w*)", F),
    (r"^\s*module\s+([A-Za-z_]\w*)", M),
    (r"^([A-Za-z_]\w*!?)\([^)]*\)\s*=[^=]", F),
    (r"^const\s+([A-Za-z_]\w*)", K),
];
static R: &[(&str, NameKind)] = &[
    (r"^\s*([A-Za-z_.][\w.]*)\s*(?:<-|<<-|=)\s*function\b", F),
    (r"^([A-Za-z_.][\w.]*)\s*(?:<-|=)", TOP),
];
static FORTRAN: &[(&str, NameKind)] = &[
    (
        r"(?i)^\s*(?:(?:pure|elemental|recursive|impure|module)\s+)*(?:(?:integer|real|logical|character|complex|double\s+precision|type\s*\([^)]*\))(?:\([^)]*\))?\s+)?(?:subroutine|function)\s+([A-Za-z_]\w*)",
        F,
    ),
    (r"(?i)^\s*(?:program|module|submodule)\s+([A-Za-z_]\w*)", M),
    (r"(?i)^\s*type\s*(?:,[^:]*)?(?:::)?\s*([A-Za-z_]\w*)\s*$", T),
];
static PASCAL: &[(&str, NameKind)] = &[
    (
        r"(?i)^\s*(?:class\s+)?(?:procedure|function|constructor|destructor)\s+(?:\w+\.)?([A-Za-z_]\w*)",
        F,
    ),
    (
        r"(?i)^\s*([A-Za-z_]\w*)\s*=\s*(?:packed\s+)?(?:class|record|interface|object)\b",
        T,
    ),
    (r"(?i)^\s*(?:unit|program|library)\s+([A-Za-z_][\w.]*)", M),
];
static TCL: &[(&str, NameKind)] = &[
    (r"^\s*proc\s+(?:[\w:]*::)?([A-Za-z_]\w*)", F),
    (r"^\s*namespace\s+eval\s+(?:[\w:]*::)?([A-Za-z_]\w*)", M),
];
static COFFEE: &[(&str, NameKind)] = &[
    (
        r"^\s*(?:@|this\.)?([A-Za-z_$][\w$]*)\s*[:=]\s*(?:\([^)]*\)\s*)?[-=~]>",
        F,
    ),
    (r"^\s*class\s+(?:[\w$]+\.)*([A-Za-z_$][\w$]*)", T),
    (r"^([A-Za-z_$][\w$]*)\s*=[^=]", TOP),
];
static SQL: &[(&str, NameKind)] = &[
    (
        r#"(?i)\bcreate\s+(?:or\s+replace\s+)?(?:temp(?:orary)?\s+|unique\s+|materialized\s+)?(?:table|view|index|type|sequence|schema)\s+(?:if\s+not\s+exists\s+)?(?:[\w"`\[\]]+\.)?["`\[]?([A-Za-z_]\w*)"#,
        T,
    ),
    (
        r#"(?i)\bcreate\s+(?:or\s+replace\s+)?(?:function|procedure|trigger)\s+(?:[\w"`\[\]]+\.)?["`\[]?([A-Za-z_]\w*)"#,
        F,
    ),
];
static PROTOBUF: &[(&str, NameKind)] = &[
    (r"^\s*(?:message|enum|service)\s+([A-Za-z_]\w*)", T),
    (r"^\s*rpc\s+([A-Za-z_]\w*)", F),
];
static HCL: &[(&str, NameKind)] = &[
    (r#"^\s*(?:resource|data)\s+"[\w-]+"\s+"([\w-]+)""#, T),
    (r#"^\s*(?:variable|output|module|provider)\s+"([\w-]+)""#, V),
];
static CSS: &[(&str, NameKind)] = &[
    (r"^\s*(--[A-Za-z_][\w-]*)\s*:", V),
    (r"^\s*\$([A-Za-z_][\w-]*)\s*:", V),
    (r"^\s*@(?:mixin|function)\s+([A-Za-z_][\w-]*)", F),
];
static STYLUS: &[(&str, NameKind)] = &[
    (r"^\$?([A-Za-z_][\w-]*)\s*=", V),
    (r"^([A-Za-z_][\w-]*)\(.*\)\s*$", F),
];
static CMAKE: &[(&str, NameKind)] = &[
    (r"(?i)^\s*(?:function|macro)\s*\(\s*([A-Za-z_]\w*)", F),
    (r"(?i)^\s*set\s*\(\s*([A-Za-z_]\w*)", V),
];
static DOCKERFILE: &[(&str, NameKind)] = &[
    (r"(?i)^\s*FROM\s+\S+\s+AS\s+([A-Za-z_][\w.-]*)", M),
    (r"(?i)^\s*(?:ARG|ENV)\s+([A-Za-z_]\w*)", V),
];
static VBNET: &[(&str, NameKind)] = &[
    (
        r"(?i)^\s*(?:(?:public|private|protected|friend|shared|overrides|overridable|async)\s+)*(?:sub|function)\s+([A-Za-z_]\w*)",
        F,
    ),
    (
        r"(?i)^\s*(?:(?:public|private|protected|friend|partial)\s+)*(?:class|module|structure|interface|enum)\s+([A-Za-z_]\w*)",
        T,
    ),
];
static VERILOG: &[(&str, NameKind)] = &[
    (
        r"^\s*(?:module|interface|package|program)\s+([A-Za-z_]\w*)",
        M,
    ),
    (
        r"^\s*(?:function|task)\s+(?:automatic\s+)?(?:[\w\[\]:]+\s+)?([A-Za-z_]\w*)\s*[(;]",
        F,
    ),
];
static VHDL: &[(&str, NameKind)] = &[
    (
        r"(?i)^\s*(?:entity|package|architecture)\s+([A-Za-z_]\w*)",
        M,
    ),
    (r"(?i)^\s*(?:function|procedure)\s+([A-Za-z_]\w*)", F),
    (r"(?i)^\s*type\s+([A-Za-z_]\w*)", T),
];

/// The patterns for a language, by the name `code::language` gives it.
/// None for one that defines nothing to go to: data, prose, a diff.
fn family(lang: &str) -> Option<&'static [(&'static str, NameKind)]> {
    Some(match lang {
        "rust" => RUST,
        "python" => PYTHON,
        "javascript" | "typescript" => JS,
        "go" => GO,
        "java" | "kotlin" | "scala" | "groovy" | "dart" | "swift" | "csharp" | "d" => JVM_LIKE,
        "c" | "cpp" => C_LIKE,
        "objectivec" => OBJECTIVE_C,
        "ruby" | "crystal" => RUBY,
        "php" => PHP,
        "lua" => LUA,
        "perl" => PERL,
        "bash" => SHELL,
        "powershell" => POWERSHELL,
        "haskell" => HASKELL,
        "elm" => ELM,
        "ocaml" | "fsharp" => ML,
        "erlang" => ERLANG,
        "clojure" | "lisp" | "scheme" => LISP,
        "julia" => JULIA,
        "r" => R,
        "fortran" => FORTRAN,
        "pascal" => PASCAL,
        "tcl" => TCL,
        "coffeescript" | "livescript" => COFFEE,
        "sql" => SQL,
        "protobuf" => PROTOBUF,
        "hcl" | "terraform" => HCL,
        "css" => CSS,
        "stylus" => STYLUS,
        "cmake" => CMAKE,
        "dockerfile" => DOCKERFILE,
        "vbnet" => VBNET,
        "verilog" => VERILOG,
        "vhdl" => VHDL,
        _ => return None,
    })
}

/// Every family's patterns, compiled once.
static COMPILED: LazyLock<HashMap<usize, Vec<(Regex, NameKind)>>> = LazyLock::new(|| {
    let all: [&[(&str, NameKind)]; 34] = [
        RUST,
        PYTHON,
        JS,
        GO,
        JVM_LIKE,
        C_LIKE,
        OBJECTIVE_C,
        RUBY,
        PHP,
        LUA,
        PERL,
        SHELL,
        POWERSHELL,
        HASKELL,
        ELM,
        ML,
        ERLANG,
        LISP,
        JULIA,
        R,
        FORTRAN,
        PASCAL,
        TCL,
        COFFEE,
        SQL,
        PROTOBUF,
        HCL,
        CSS,
        STYLUS,
        CMAKE,
        DOCKERFILE,
        VBNET,
        VERILOG,
        VHDL,
    ];
    all.iter()
        .map(|f| {
            (
                f.as_ptr() as usize,
                f.iter().map(|(p, k)| (re(p), *k)).collect(),
            )
        })
        .collect()
});

/// Words that a pattern can catch where a name would be, and never are one.
const NOT_NAMES: &[&str] = &[
    "if",
    "else",
    "elif",
    "for",
    "foreach",
    "while",
    "do",
    "switch",
    "case",
    "match",
    "return",
    "catch",
    "try",
    "finally",
    "sizeof",
    "typeof",
    "throw",
    "throws",
    "await",
    "yield",
    "when",
    "with",
    "using",
    "lock",
    "fixed",
    "unless",
    "until",
    "loop",
    "then",
    "end",
    "begin",
    "function",
    "constructor",
    "super",
    "this",
    "self",
    "operator",
    "import",
    "from",
    "export",
    "default",
    "static",
    "const",
    "let",
    "var",
    "val",
    "and",
    "or",
    "not",
    "in",
    "is",
    "of",
    "as",
    "defined",
    "assert",
    "print",
    "require",
    "include",
    "goto",
    "break",
    "continue",
    "typedef",
    "struct",
    "class",
    "enum",
    "union",
    "public",
    "private",
    "protected",
];

/// The names a file defines, in order, from its lines and their numbers: a
/// file read whole, or a change's lines, with gaps where it kept none. The
/// language is `code::language`'s name for it.
pub fn defined<'a>(lang: &str, lines: impl IntoIterator<Item = (u32, &'a str)>) -> Vec<Defined> {
    let Some(f) = family(lang) else {
        return Vec::new();
    };
    let Some(patterns) = COMPILED.get(&(f.as_ptr() as usize)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (line, text) in lines {
        // A comment never defines anything; long lines are data, not definitions.
        if comment(lang, text) {
            continue;
        }
        for (p, kind) in patterns {
            let Some(name) = p.captures(text).and_then(|c| c.get(1)) else {
                continue;
            };
            let name = name.as_str();
            if !is_name(name) || NOT_NAMES.contains(&name) {
                continue;
            }
            let kind = if *kind == TOP && is_constant(name) {
                K
            } else {
                *kind
            };
            out.push(Defined {
                name: name.to_string(),
                kind,
                line,
            });
            break;
        }
    }
    out
}

/// Whether a line is a comment, or too long to be a definition: data.
fn comment(lang: &str, text: &str) -> bool {
    let t = text.trim_start();
    let hash = !matches!(lang, "c" | "cpp" | "objectivec" | "csharp");
    t.len() > 400
        || t.starts_with("//")
        || t.starts_with("/*")
        || t.starts_with('*')
        || t.starts_with(';')
        || (hash && t.starts_with('#'))
        || (lang != "css" && t.starts_with("--"))
}

/// Whether a name is all upper case, as constants are written.
fn is_constant(name: &str) -> bool {
    name.chars().any(|c| c.is_ascii_uppercase()) && !name.chars().any(|c| c.is_lowercase())
}

/// Whether some text could be a name to look for: one word, with a letter
/// or an underscore in it, no longer than a line could hold.
pub fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 120
        && text.chars().any(|c| c.is_alphabetic() || c == '_')
        && !text.chars().next().is_some_and(|c| c.is_ascii_digit())
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || "_$-?!*<>=/.:'".contains(c))
        && !text.chars().all(|c| "-?!*<>=/.:'".contains(c))
}

/// What a name's letters run into, so a whole word can be told from part of
/// a longer one: letters, digits and `_` and `$`, and for a name with a `-`
/// in it, as Lisp and CSS write them, a `-` too.
fn joins(c: char, name: &str) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$' || (c == '-' && name.contains('-'))
}

/// Where a name is, as a whole word, in a line: the start of each, in bytes.
pub fn at(name: &str, line: &str) -> Vec<usize> {
    let mut out = Vec::new();
    if name.is_empty() {
        return out;
    }
    let mut from = 0;
    while let Some(i) = line[from..].find(name) {
        let start = from + i;
        let end = start + name.len();
        let before = line[..start].chars().next_back();
        let after = line[end..].chars().next();
        if !before.is_some_and(|c| joins(c, name)) && !after.is_some_and(|c| joins(c, name)) {
            out.push(start);
        }
        from = start + name.len().max(1);
    }
    out
}

/// The names in a line: each run of letters, digits and `_` or `$` that
/// could be one, for telling which a file uses.
pub fn words(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .filter(|w| is_name(w))
}

/// How well a few letters match a file's path or a name, in order but not
/// together (`rtr` matches `src/retry.rs`), with the places they matched, in
/// characters: none when they don't all match. Letters at the start of a
/// word, one after another, and in a file's own name rather than its folders
/// count most; case doesn't matter.
pub fn fuzzy(query: &str, text: &str) -> Option<(i64, Vec<usize>)> {
    let q: Vec<char> = query
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    if q.is_empty() {
        return Some((0, Vec::new()));
    }
    let t: Vec<char> = text.chars().collect();
    let lower: Vec<char> = t
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    // Its own name starts after the last `/`: the letters are tried there first.
    let own = t.iter().rposition(|&c| c == '/').map_or(0, |i| i + 1);
    let mut best: Option<(i64, Vec<usize>)> = None;
    for start in [own, 0] {
        let Some(places) = matched(&q, &lower, start) else {
            continue;
        };
        let score = scored(&places, &t, own);
        if best.as_ref().is_none_or(|(b, _)| score > *b) {
            best = Some((score, places));
        }
        if start == 0 {
            break;
        }
    }
    best
}

/// The places the letters match from `start`, preferring the start of a word
/// for each one when there is one before the next letter is needed.
fn matched(q: &[char], t: &[char], start: usize) -> Option<Vec<usize>> {
    let mut places = Vec::with_capacity(q.len());
    let mut i = start;
    for (k, &c) in q.iter().enumerate() {
        let first = (i..t.len()).find(|&j| t[j] == c)?;
        // A word's start further on is better, if every letter after can still match.
        let at = (first..t.len())
            .filter(|&j| t[j] == c && starts_word(t, j))
            .find(|&j| fits(&q[k + 1..], t, j + 1))
            .filter(|&j| j != first && !places.last().is_some_and(|&p| p + 1 == first))
            .unwrap_or(first);
        places.push(at);
        i = at + 1;
    }
    Some(places)
}

/// Whether the letters all match, in order, from `from`.
fn fits(q: &[char], t: &[char], from: usize) -> bool {
    let mut i = from;
    for &c in q {
        match (i..t.len()).find(|&j| t[j] == c) {
            Some(j) => i = j + 1,
            None => return false,
        }
    }
    true
}

fn starts_word(t: &[char], j: usize) -> bool {
    j == 0
        || matches!(t[j - 1], '/' | '_' | '-' | '.' | ' ' | ':')
        || (t[j].is_uppercase() && t[j - 1].is_lowercase())
}

fn scored(places: &[usize], t: &[char], own: usize) -> i64 {
    let mut score = 0i64;
    for (k, &p) in places.iter().enumerate() {
        score += 1;
        if starts_word(t, p) {
            score += 8;
        }
        if k > 0 && places[k - 1] + 1 == p {
            score += 6;
        }
        if p >= own {
            score += 3;
        }
    }
    let gaps = places
        .windows(2)
        .map(|w| (w[1] - w[0] - 1) as i64)
        .sum::<i64>();
    score - gaps.min(40) - (t.len() as i64 / 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defs(lang: &str, text: &str) -> Vec<(String, &'static str, u32)> {
        defined(
            lang,
            text.lines().enumerate().map(|(i, l)| (i as u32 + 1, l)),
        )
        .into_iter()
        .map(|d| (d.name, d.kind.word(), d.line))
        .collect()
    }

    fn names(lang: &str, text: &str) -> Vec<String> {
        defs(lang, text).into_iter().map(|d| d.0).collect()
    }

    #[test]
    fn every_pattern_compiles() {
        assert_eq!(COMPILED.len(), 34);
    }

    #[test]
    fn every_language_kelve_colours_has_a_family_or_defines_nothing() {
        let none = [
            "diff",
            "gherkin",
            "ini",
            "json",
            "markdown",
            "properties",
            "xml",
            "yaml",
        ];
        for lang in crate::code::LANGUAGES {
            assert!(family(lang).is_some() || none.contains(&lang), "{lang}");
        }
    }

    #[test]
    fn rust_definitions_and_not_their_uses() {
        let text = "use std::time::Duration;\n\nconst MOST_TRIES: u32 = 5;\npub(crate) static mut SEEN: u8 = 0;\n\n/// Waits.\npub async fn fetch_with_retry(url: &str) {\n    let x = wait_before(1);\n}\n\nfn wait_before(attempt: u32) -> Duration {}\npub struct Bar { total: u64 }\nimpl Bar {\n    pub const fn new(total: u64) -> Bar {}\n}\nenum FetchError { GaveUp }\nmod tests {}\nmacro_rules! log {}\n";
        assert_eq!(
            defs("rust", text),
            vec![
                ("MOST_TRIES".into(), "constant", 3),
                ("SEEN".into(), "constant", 4),
                ("fetch_with_retry".into(), "function", 7),
                ("wait_before".into(), "function", 11),
                ("Bar".into(), "type", 12),
                ("new".into(), "function", 14),
                ("FetchError".into(), "type", 16),
                ("tests".into(), "module", 17),
                ("log".into(), "function", 18),
            ]
        );
    }

    #[test]
    fn python_top_level_names_but_not_locals() {
        let text = "MOST = 5\nretries: int = 3\n\nclass Fetcher:\n    async def get(self, url):\n        body = None\n        if body == None:\n            pass\n\ndef main():\n    x = 1\n";
        assert_eq!(
            defs("python", text),
            vec![
                ("MOST".into(), "constant", 1),
                ("retries".into(), "variable", 2),
                ("Fetcher".into(), "type", 4),
                ("get".into(), "function", 5),
                ("main".into(), "function", 10),
            ]
        );
    }

    #[test]
    fn typescript_functions_arrows_types_and_methods() {
        let text = "export function Viewer({ from }: Props) {\n  const [find, setFind] = useState('')\n  if (x) {\n  }\n}\nexport const hotKey = (h: Hot) => `${h.path}`\nconst AROUND = 4\nexport type Zoom = 'lines' | 'file'\ninterface Props {}\nclass Index {\n  find(q: string): Hit[] {\n  }\n}\nexport default async function* walk() {}\n";
        assert_eq!(
            names("typescript", text),
            [
                "Viewer", "hotKey", "AROUND", "Zoom", "Props", "Index", "find", "walk"
            ]
        );
    }

    #[test]
    fn go_java_c_and_ruby() {
        assert_eq!(
            names(
                "go",
                "package fetch\n\nfunc (c *Client) Get(url string) error {\n\tx := 1\n}\nfunc Retry() {}\ntype Client struct {\n}\nconst Most = 5\n"
            ),
            ["Get", "Retry", "Client", "Most"]
        );
        assert_eq!(
            names(
                "java",
                "public class Fetcher {\n    private static final int MOST_TRIES = 5;\n    public List<String> lines(String url) {\n        return read(url);\n    }\n    if (x) {\n}\n"
            ),
            ["Fetcher", "MOST_TRIES", "lines"]
        );
        assert_eq!(
            names(
                "c",
                "#define MOST 5\nstruct bar {\n};\nstatic int wait_before(int attempt)\n{\n    return sleep(attempt);\n}\ntypedef unsigned long size;\n"
            ),
            ["MOST", "bar", "wait_before", "size"]
        );
        assert_eq!(
            names(
                "ruby",
                "module Fetch\n  MOST = 5\n  class Client\n    def get?(url)\n      fetch(url)\n    end\n    def self.build\n    end\n  end\nend\n"
            ),
            ["Fetch", "MOST", "Client", "get?", "build"]
        );
    }

    #[test]
    fn lisp_names_keep_their_dashes() {
        assert_eq!(
            names(
                "clojure",
                "(ns fetch.core)\n(defn wait-before [attempt]\n  (* 2 attempt))\n(def most-tries 5)\n"
            ),
            ["fetch.core", "wait-before", "most-tries"]
        );
    }

    #[test]
    fn data_and_prose_define_nothing() {
        assert!(defs("json", "{\"a\": 1}").is_empty());
        assert!(defs("markdown", "# Heading\n").is_empty());
        assert!(defs("nothing-kelve-knows", "fn x() {}").is_empty());
    }

    #[test]
    fn a_comment_defines_nothing() {
        assert!(defs("rust", "// fn not_this() {}\n/// fn nor_this()\n").is_empty());
        assert!(defs("python", "# def not_this():\n").is_empty());
    }

    #[test]
    fn a_name_as_a_whole_word() {
        assert_eq!(
            at("retry", "retry(retrying, self.retry, retry_after) + retry"),
            vec![0, 21, 43]
        );
        assert_eq!(
            at("wait-before", "(wait-before 1) (wait-before-long)"),
            vec![1]
        );
        assert_eq!(at("$x", "echo $x $xs"), vec![5]);
        assert!(at("", "anything").is_empty());
        assert!(at("é", "café é").len() == 1);
    }

    #[test]
    fn the_words_in_a_line() {
        assert_eq!(
            words("let x2 = foo(3, bar_baz);").collect::<Vec<_>>(),
            ["let", "x2", "foo", "bar_baz"]
        );
    }

    #[test]
    fn what_could_be_a_name() {
        assert!(is_name("wait_before"));
        assert!(is_name("get?"));
        assert!(!is_name(""));
        assert!(!is_name("12"));
        assert!(!is_name("a b"));
        assert!(!is_name("->"));
    }

    #[test]
    fn fuzzy_prefers_a_files_own_name_and_the_starts_of_words() {
        let retry = fuzzy("ret", "src/retry.rs")
            .map(|x| x.0)
            .unwrap_or(i64::MIN);
        let deep = fuzzy("ret", "crates/server/src/pipeline/feature.rs")
            .map(|x| x.0)
            .unwrap_or(i64::MIN);
        assert!(retry > deep, "{retry} {deep}");
        assert_eq!(
            fuzzy("ret", "src/retry.rs").map(|x| x.1),
            Some(vec![4, 5, 6])
        );
        assert_eq!(fuzzy("rb", "random_between").map(|x| x.1), Some(vec![0, 7]));
        assert_eq!(
            fuzzy("RET", "src/retry.rs").map(|x| x.1),
            Some(vec![4, 5, 6])
        );
        assert!(fuzzy("zzq", "src/retry.rs").is_none());
        assert_eq!(fuzzy("", "src/retry.rs"), Some((0, Vec::new())));
        assert!(fuzzy("é", "café").is_some());
    }
}
