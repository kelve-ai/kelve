//! The environment a check's runs start with: the person's own, as their
//! login shell has it, never the one kelve happened to be started with.
//!
//! kelve is most often started by the person's agent: the installer and
//! `kelve setup` run in the agent's shell, and start kelve in the
//! background. So kelve's own environment is that agent session's, with the
//! address the session reaches its model through, its ids and its switches;
//! a run started with those isn't the person's agent as they'd start it,
//! and can't sign in. kelve asks their login shell for its environment
//! instead, the way editors do, starting it with almost nothing (`base`),
//! so everything it answers with is from their own profile: the PATH their
//! agent is on, and any key they sign in with. With no answer, a run starts
//! with that almost-nothing alone.
//!
//! On top of that, the variables an agent sets on what it starts, to mark
//! its session, are always taken out (`marks_session`), for every agent
//! kelve knows: a profile never means them. What the person signs in with
//! stays (`signs_in`).
//!
//! Pure: `server::run_env` asks the shell and keeps the answer. Its values
//! are never logged.

use crate::skills::runs::Os;

/// A variable, by name, with its value.
pub type Var = (String, String);

/// Variables an agent sets on the commands, hooks and servers it starts,
/// by their whole name. From each agent's source or docs (10 November
/// 2026): Claude Code's hooks; Codex's `exec_env.rs`, `spawn.rs` and
/// `unified_exec`; Gemini CLI's `shellExecutionService.ts`, `sandbox.ts`
/// and `hookRunner.ts`; Copilot CLI's changelog and hooks reference;
/// Cursor's terminal docs; Factory's, Augment's and Qoder's hooks
/// references; Kiro's built-in tools reference. Antigravity documents none.
const MARKS: [&str; 38] = [
    // Claude Code, and what its sessions were seen to set beside these.
    "CLAUDECODE",
    "CLAUDE_PID",
    "CLAUDE_EFFORT",
    "CLAUDE_PROJECT_DIR",
    "CLAUDE_PLUGIN_ROOT",
    "CLAUDE_PLUGIN_DATA",
    "CLAUDE_ENV_FILE",
    "AI_AGENT",
    // Codex.
    "CODEX_SANDBOX",
    "CODEX_SANDBOX_NETWORK_DISABLED",
    "CODEX_THREAD_ID",
    "CODEX_SESSION_ID",
    "CODEX_VERSION",
    "CODEX_TOOL_CALL_ID",
    "CODEX_PERMISSION_PROFILE",
    "CODEX_APPLY_PATCH_PRESERVE_LINE_ENDINGS",
    "CODEX_CI",
    // Gemini CLI.
    "GEMINI_CLI",
    "GEMINI_CLI_IN_SHELL",
    "GEMINI_PROJECT_DIR",
    "GEMINI_CWD",
    "GEMINI_SESSION_ID",
    "GEMINI_PLANS_DIR",
    "SANDBOX",
    // Qwen Code: the rest are under its prefix.
    "QWEN_CODE",
    // GitHub Copilot CLI.
    "COPILOT_CLI",
    "COPILOT_AGENT_SESSION_ID",
    "COPILOT_HOOK_DEPTH",
    "COPILOT_PLUGIN_ROOT",
    "COPILOT_PLUGIN_DATA",
    // Cursor.
    "CURSOR_AGENT",
    // Factory Droid.
    "FACTORY_PROJECT_DIR",
    "DROID_PLUGIN_ROOT",
    // Kiro: the two it gives a command it drives.
    "AGENT_DISPLAY_OUT",
    "AGENT_CONTEXT_OUT",
    // Qoder.
    "QODER_PROJECT_DIR",
    "QODER_PLUGIN_ROOT",
    "QODER_PLUGIN_DATA",
];

/// And by how their names start: Claude Code's own and its SDK's, Qwen
/// Code's (`QWEN_CODE_SESSION_ID` and the rest of `shellContextEnv.ts`),
/// and what Augment gives its hooks.
const MARK_PREFIXES: [&str; 5] = [
    "CLAUDE_CODE_",
    "CLAUDE_AGENT_SDK_",
    "CLAUDE_PREVIEW_",
    "QWEN_CODE_",
    "AUGMENT_HOOK_",
];

/// Augment's other hook variables, which share a prefix with what the
/// person signs in with.
const AUGMENT_HOOKS: [&str; 3] = [
    "AUGMENT_PROJECT_DIR",
    "AUGMENT_CONVERSATION_ID",
    "AUGMENT_TOOL_NAME",
];

/// Whether a variable is one the person signs their agent in with, or
/// chooses who serves its model with: a key or a token in their own shell
/// profile, which a run keeps. Each agent's own, as its recipe names them
/// (`runs::Recipe::sign_in`), the providers' keys, and Claude Code's
/// switches for Bedrock, Vertex and Foundry.
pub fn signs_in(name: &str) -> bool {
    const KEYS: [&str; 4] = [
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "OPENAI_API_KEY",
        "GEMINI_API_KEY",
    ];
    KEYS.contains(&name)
        || name.starts_with("CLAUDE_CODE_USE_")
        || crate::skills::runs::sign_ins().any(|s| s == name)
}

/// Whether a variable marks an agent's session: one an agent sets on what
/// it starts, never one the person signs in with.
pub fn marks_session(name: &str) -> bool {
    !signs_in(name)
        && (MARKS.contains(&name)
            || AUGMENT_HOOKS.contains(&name)
            || MARK_PREFIXES.iter().any(|p| name.starts_with(p)))
}

/// An environment with every variable that marks an agent's session taken
/// out.
pub fn unmarked(vars: Vec<Var>) -> Vec<Var> {
    vars.into_iter()
        .filter(|(name, _)| !marks_session(name))
        .collect()
}

/// What kelve keeps of the environment it was started with: who the person
/// is, the language they read, and how their session reaches its agents and
/// its keyring. Nothing a session of an agent sets.
const KEPT: [&str; 12] = [
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "SSH_AUTH_SOCK",
    "XDG_RUNTIME_DIR",
    "DBUS_SESSION_BUS_ADDRESS",
    "DISPLAY",
    "WAYLAND_DISPLAY",
];

/// And on Windows, what the system itself sets for the person's session,
/// which the registry's environment doesn't hold.
const KEPT_WINDOWS: [&str; 24] = [
    "SystemRoot",
    "SystemDrive",
    "windir",
    "ComSpec",
    "PATHEXT",
    "OS",
    "COMPUTERNAME",
    "USERNAME",
    "USERDOMAIN",
    "USERPROFILE",
    "HOMEDRIVE",
    "HOMEPATH",
    "APPDATA",
    "LOCALAPPDATA",
    "ProgramData",
    "ALLUSERSPROFILE",
    "PUBLIC",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "ProgramW6432",
    "CommonProgramFiles",
    "NUMBER_OF_PROCESSORS",
    "PROCESSOR_ARCHITECTURE",
    "TEMP",
];

/// The usual places a person's agent and their tools are, from their home,
/// for a PATH when their shell gives none, and after the one it gives.
pub fn usual_path(home: &str, os: Os) -> Vec<String> {
    let home = home.trim_end_matches(['/', '\\']);
    match os {
        Os::Windows => vec![
            format!("{home}\\.local\\bin"),
            format!("{home}\\AppData\\Roaming\\npm"),
            format!("{home}\\.cargo\\bin"),
            format!("{home}\\.bun\\bin"),
        ],
        _ => {
            let mut all = vec![
                format!("{home}/.local/bin"),
                format!("{home}/.cargo/bin"),
                format!("{home}/.bun/bin"),
            ];
            if os == Os::MacOs {
                all.extend(["/opt/homebrew/bin", "/opt/homebrew/sbin"].map(String::from));
            }
            all.extend(
                ["/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"].map(String::from),
            );
            all
        }
    }
}

/// The little a run starts with when the person's shell can't be asked,
/// and what their shell itself is started with: who they are, from what
/// kelve was started with (`own`), a PATH of the usual places, and their
/// temporary folder, `tmp`, when the system has one for them. Never what
/// an agent's session set.
pub fn base(own: &[Var], os: Os, tmp: Option<&str>) -> Vec<Var> {
    let named = |name: &str| {
        own.iter()
            .find(|(n, _)| {
                if os == Os::Windows {
                    n.eq_ignore_ascii_case(name)
                } else {
                    n == name
                }
            })
            .map(|(_, v)| v.clone())
            .filter(|v| !v.is_empty())
    };
    let mut out: Vec<Var> = Vec::new();
    let kept: &[&str] = if os == Os::Windows {
        &KEPT_WINDOWS
    } else {
        &KEPT
    };
    for name in kept {
        if let Some(value) = named(name) {
            out.push(((*name).to_string(), value));
        }
    }
    let home = named(if os == Os::Windows {
        "USERPROFILE"
    } else {
        "HOME"
    })
    .unwrap_or_default();
    let mut path = usual_path(&home, os);
    if os == Os::Windows
        && let Some(root) = named("SystemRoot")
    {
        path.push(format!("{root}\\System32"));
        path.push(root);
    }
    out.push(("PATH".into(), join(&path, os)));
    if os == Os::Windows {
        if let Some(temp) = named("TEMP") {
            out.push(("TMP".into(), temp));
        }
    } else {
        if !out.iter().any(|(n, _)| n == "LANG") {
            out.push(("LANG".into(), "en_US.UTF-8".into()));
        }
        if let Some(tmp) = tmp.filter(|t| !t.trim().is_empty()) {
            out.push(("TMPDIR".into(), tmp.trim().to_string()));
        }
    }
    out
}

fn separator(os: Os) -> char {
    if os == Os::Windows { ';' } else { ':' }
}

fn join(folders: &[String], os: Os) -> String {
    folders.join(&separator(os).to_string())
}

/// A PATH with the usual places after it, each folder once: so a run finds
/// the person's agent even when their shell answered without the part of
/// their profile that adds it.
pub fn with_usual(path: &str, home: &str, os: Os) -> String {
    let mut all: Vec<String> = Vec::new();
    let usual = usual_path(home, os);
    for folder in path
        .split(separator(os))
        .map(str::to_string)
        .chain(usual.into_iter().filter(|_| !home.is_empty()))
    {
        if !folder.is_empty() && !all.contains(&folder) {
            all.push(folder);
        }
    }
    join(&all, os)
}

/// What a login shell is started with to answer: as a login shell, and,
/// when kelve has no terminal of its own, an interactive one, as editors
/// start it, so it reads all of the person's profile. In a terminal it's
/// never interactive: an interactive shell takes the terminal for itself,
/// and kelve would lose it.
pub fn shell_args(shell: &str, interactive: bool) -> Vec<&'static str> {
    let name = shell.rsplit(['/', '\\']).next().unwrap_or(shell);
    match (name, interactive) {
        // csh and tcsh take their flags together, and `-l` only alone.
        ("csh" | "tcsh", true) => vec!["-ic"],
        ("csh" | "tcsh", false) => vec!["-c"],
        (_, true) => vec!["-l", "-i", "-c"],
        (_, false) => vec!["-l", "-c"],
    }
}

/// What the login shell is asked to run: its environment, each variable
/// ended by a NUL, between two marks, so whatever the person's profile
/// prints around it is passed over. The same in zsh, bash and fish.
pub fn ask(mark: &str) -> String {
    format!("printf '%s' '{mark}'; command env -0; printf '%s' '{mark}'")
}

/// Reads what the login shell answered: the variables between the marks.
/// None when there's nothing between them to read, as when its `env` can't
/// end each with a NUL, or the shell never got that far.
pub fn read(out: &[u8], mark: &str) -> Option<Vec<Var>> {
    let mark = mark.as_bytes();
    let find = |from: usize| {
        out.get(from..)?
            .windows(mark.len())
            .position(|w| w == mark)
            .map(|at| at + from)
    };
    let start = find(0)? + mark.len();
    let end = find(start)?;
    let mut vars = Vec::new();
    for entry in out[start..end].split(|b| *b == 0) {
        let text = String::from_utf8_lossy(entry);
        let Some((name, value)) = text.split_once('=') else {
            continue;
        };
        if !name.is_empty() && !name.contains(['\n', ' ']) {
            vars.push((name.to_string(), value.to_string()));
        }
    }
    // An answer without the person's home in it isn't their environment.
    vars.iter().any(|(n, _)| n == "HOME").then_some(vars)
}

/// The variables in what `reg query` prints for one of the registry's
/// environment keys, on Windows: each a name, its kind and its value, with
/// `%NAME%` in a value that expands filled in from `known`, as far as it's
/// there.
pub fn read_registry(out: &str, known: &[Var]) -> Vec<Var> {
    let mut vars = Vec::new();
    for line in out.lines() {
        let Some(rest) = line.strip_prefix("    ") else {
            continue;
        };
        let Some((name, rest)) = rest.split_once("    ") else {
            continue;
        };
        let Some((kind, value)) = rest.split_once("    ") else {
            continue;
        };
        let value = match kind.trim() {
            "REG_SZ" => value.to_string(),
            "REG_EXPAND_SZ" => expand(value, known),
            _ => continue,
        };
        vars.push((name.trim().to_string(), value));
    }
    vars
}

/// A Windows value with each `%NAME%` kelve knows filled in.
fn expand(value: &str, known: &[Var]) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let found = after.find('%').and_then(|end| {
            let name = &after[..end];
            known
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name))
                .map(|(_, v)| (v, end))
        });
        match found {
            Some((v, end)) => {
                out.push_str(v);
                rest = &after[end + 1..];
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The person's environment on Windows: what the system sets for their
/// session (`base`), then the machine's variables, then their own, as the
/// registry keeps them; their PATH after the machine's, as Windows itself
/// joins them.
pub fn windows(base: Vec<Var>, machine: &str, user: &str) -> Vec<Var> {
    let mut all = base;
    let mut path: Vec<String> = Vec::new();
    for out in [machine, user] {
        for (name, value) in read_registry(out, &all.clone()) {
            if name.eq_ignore_ascii_case("PATH") {
                path.push(value);
                continue;
            }
            all.retain(|(n, _)| !n.eq_ignore_ascii_case(&name));
            all.push((name, value));
        }
    }
    if !path.is_empty() {
        // The usual places `base` gave, after theirs.
        let usual = all
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case("PATH"))
            .map(|(_, v)| v.clone());
        path.extend(usual);
        all.retain(|(n, _)| !n.eq_ignore_ascii_case("PATH"));
        all.push(("PATH".into(), path.join(";")));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(all: &[(&str, &str)]) -> Vec<Var> {
        all.iter()
            .map(|(n, v)| ((*n).to_string(), (*v).to_string()))
            .collect()
    }

    fn names(all: &[Var]) -> Vec<&str> {
        all.iter().map(|(n, _)| n.as_str()).collect()
    }

    #[test]
    fn what_marks_an_agents_session_goes_and_what_the_person_signs_in_with_stays() {
        // What a session of Claude Code in its desktop app sets, by name.
        for name in [
            "CLAUDECODE",
            "CLAUDE_CODE_ENTRYPOINT",
            "CLAUDE_CODE_SESSION_ID",
            "CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH",
            "CLAUDE_AGENT_SDK_VERSION",
            "CLAUDE_PID",
            "AI_AGENT",
            "CODEX_SANDBOX",
            "CODEX_THREAD_ID",
            "GEMINI_CLI",
            "QWEN_CODE",
            "QWEN_CODE_SESSION_ID",
            "COPILOT_CLI",
            "COPILOT_AGENT_SESSION_ID",
            "CURSOR_AGENT",
            "FACTORY_PROJECT_DIR",
            "AUGMENT_HOOK_EVENT",
            "AUGMENT_CONVERSATION_ID",
            "AGENT_CONTEXT_OUT",
            "QODER_PROJECT_DIR",
        ] {
            assert!(marks_session(name), "{name}");
        }
        // Keys and tokens from the person's own profile, and how they set
        // their agents up.
        for name in [
            "ANTHROPIC_API_KEY",
            "OPENAI_API_KEY",
            "GEMINI_API_KEY",
            "CLAUDE_CODE_OAUTH_TOKEN",
            "CLAUDE_CODE_USE_BEDROCK",
            "CODEX_API_KEY",
            "CODEX_HOME",
            "COPILOT_GITHUB_TOKEN",
            "GH_TOKEN",
            "CURSOR_API_KEY",
            "FACTORY_API_KEY",
            "AUGMENT_SESSION_AUTH",
            "CLAUDE_CONFIG_DIR",
            "ANTHROPIC_BASE_URL",
            "PATH",
            "HOME",
        ] {
            assert!(!marks_session(name), "{name}");
        }
        let left = unmarked(vars(&[
            ("PATH", "/usr/bin"),
            ("CLAUDECODE", "1"),
            ("ANTHROPIC_API_KEY", "sk-ant-api03-theirs"),
            ("CLAUDE_CODE_ENTRYPOINT", "claude-desktop"),
        ]));
        assert_eq!(names(&left), ["PATH", "ANTHROPIC_API_KEY"]);
    }

    #[test]
    fn with_no_shell_to_ask_a_run_starts_with_who_the_person_is_and_the_usual_places() {
        // kelve as an agent's session started it.
        let own = vars(&[
            ("HOME", "/Users/sam"),
            ("USER", "sam"),
            ("LOGNAME", "sam"),
            ("SHELL", "/bin/zsh"),
            ("PATH", "/session/bin:/usr/bin"),
            ("TMPDIR", "/tmp/claude-501"),
            ("ANTHROPIC_BASE_URL", "http://127.0.0.1:9999"),
            ("ANTHROPIC_API_KEY", "a-session's"),
            ("CLAUDECODE", "1"),
            ("CLAUDE_CODE_ENTRYPOINT", "claude-desktop"),
            ("NODE_OPTIONS", "--a-session's"),
            ("SSH_AUTH_SOCK", "/private/tmp/agent.sock"),
        ]);
        let base = base(&own, Os::MacOs, Some("/var/folders/ab/T/\n"));
        assert_eq!(
            base,
            vars(&[
                ("HOME", "/Users/sam"),
                ("USER", "sam"),
                ("LOGNAME", "sam"),
                ("SHELL", "/bin/zsh"),
                ("SSH_AUTH_SOCK", "/private/tmp/agent.sock"),
                (
                    "PATH",
                    "/Users/sam/.local/bin:/Users/sam/.cargo/bin:/Users/sam/.bun/bin:/opt/homebrew/bin:/opt/homebrew/sbin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
                ),
                ("LANG", "en_US.UTF-8"),
                ("TMPDIR", "/var/folders/ab/T/"),
            ])
        );
        // On Linux, no Homebrew, and the system's own temporary folder.
        let linux = super::base(&own, Os::Linux, None);
        assert!(!names(&linux).contains(&"TMPDIR"));
        assert!(!linux.iter().any(|(_, v)| v.contains("homebrew")));
        // On Windows, what the system sets for the session, by any case.
        let windows = super::base(
            &vars(&[
                ("USERPROFILE", "C:\\Users\\sam"),
                ("SYSTEMROOT", "C:\\Windows"),
                ("TEMP", "C:\\Users\\sam\\AppData\\Local\\Temp"),
                ("CLAUDECODE", "1"),
                ("Path", "C:\\session"),
            ]),
            Os::Windows,
            None,
        );
        assert_eq!(
            names(&windows),
            ["SystemRoot", "USERPROFILE", "TEMP", "PATH", "TMP"]
        );
        assert_eq!(
            windows[3].1,
            "C:\\Users\\sam\\.local\\bin;C:\\Users\\sam\\AppData\\Roaming\\npm;C:\\Users\\sam\\.cargo\\bin;C:\\Users\\sam\\.bun\\bin;C:\\Windows\\System32;C:\\Windows"
        );
    }

    #[test]
    fn a_login_shells_answer_is_read_between_the_marks_whatever_its_profile_prints() {
        let mark = "kelve-0a1b";
        assert_eq!(
            ask(mark),
            "printf '%s' 'kelve-0a1b'; command env -0; printf '%s' 'kelve-0a1b'"
        );
        let mut out = b"Welcome back, sam\n\x1b[32mkelve-0a1b".to_vec();
        out.extend(b"HOME=/Users/sam\0PATH=/Users/sam/bin:/usr/bin\0NOTE=two\nlines = here\0\0");
        out.extend(b"kelve-0a1bgoodbye\n");
        assert_eq!(
            read(&out, mark),
            Some(vars(&[
                ("HOME", "/Users/sam"),
                ("PATH", "/Users/sam/bin:/usr/bin"),
                ("NOTE", "two\nlines = here"),
            ]))
        );
        // Nothing between the marks, one mark, or no home: no answer.
        assert_eq!(read(b"kelve-0a1bkelve-0a1b", mark), None);
        assert_eq!(read(b"kelve-0a1bHOME=/h\0", mark), None);
        assert_eq!(read(b"kelve-0a1bPATH=/bin\0kelve-0a1b", mark), None);
        assert_eq!(read(b"", mark), None);
        // As editors start it; in a terminal, never interactive.
        assert_eq!(shell_args("/bin/zsh", true), ["-l", "-i", "-c"]);
        assert_eq!(
            shell_args("/opt/homebrew/bin/fish", true),
            ["-l", "-i", "-c"]
        );
        assert_eq!(shell_args("/bin/bash", false), ["-l", "-c"]);
        assert_eq!(shell_args("/bin/tcsh", true), ["-ic"]);
    }

    #[test]
    fn the_usual_places_come_after_the_shells_own_path_each_once() {
        assert_eq!(
            with_usual("/Users/sam/bin:/usr/bin:", "/Users/sam", Os::Linux),
            "/Users/sam/bin:/usr/bin:/Users/sam/.local/bin:/Users/sam/.cargo/bin:/Users/sam/.bun/bin:/usr/local/bin:/bin:/usr/sbin:/sbin"
        );
        assert_eq!(with_usual("/usr/bin", "", Os::Linux), "/usr/bin");
    }

    #[test]
    fn on_windows_the_persons_environment_is_the_registrys_theirs_over_the_machines() {
        let machine = "\r\nHKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment\r\n    Path    REG_EXPAND_SZ    %SystemRoot%\\system32;C:\\Program Files\\Git\\cmd\r\n    TEMP    REG_EXPAND_SZ    %SystemRoot%\\TEMP\r\n    NUMBER    REG_DWORD    0x1\r\n";
        let user = "\r\nHKEY_CURRENT_USER\\Environment\r\n    Path    REG_EXPAND_SZ    %USERPROFILE%\\.local\\bin;%NOT_KNOWN%\\x\r\n    OPENAI_API_KEY    REG_SZ    sk-theirs\r\n    TEMP    REG_EXPAND_SZ    %USERPROFILE%\\AppData\\Local\\Temp\r\n";
        let base = vars(&[
            ("SystemRoot", "C:\\Windows"),
            ("USERPROFILE", "C:\\Users\\sam"),
            ("PATH", "C:\\usual"),
        ]);
        let all = windows(
            base,
            &machine.replace("\r\n", "\n"),
            &user.replace("\r\n", "\n"),
        );
        assert_eq!(
            all,
            vars(&[
                ("SystemRoot", "C:\\Windows"),
                ("USERPROFILE", "C:\\Users\\sam"),
                ("OPENAI_API_KEY", "sk-theirs"),
                ("TEMP", "C:\\Users\\sam\\AppData\\Local\\Temp"),
                (
                    "PATH",
                    "C:\\Windows\\system32;C:\\Program Files\\Git\\cmd;C:\\Users\\sam\\.local\\bin;%NOT_KNOWN%\\x;C:\\usual"
                ),
            ])
        );
    }
}
