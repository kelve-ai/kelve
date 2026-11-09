//! What the stand-ins offer and take, the open one here and the hosted
//! service's own in memory, so both fake runs alike: the kinds of work,
//! agents and models on offer, the skill that makes a run come out better,
//! and the provider keys they take.

use super::{
    AgentOffer, Credential, ExampleCheck, ExampleFile, ExampleTask, KindOffer, ModelOffer, Offer,
};

/// The skill that makes a stand-in's runs come out better, as the runner's
/// stand-in agent does.
pub const EXPERT: &str = "standin-expert";

/// What the stand-ins offer: every way to pay has models to pay for. A
/// model's provider pays for it, and an OpenRouter key for nearly any; the
/// open models only through OpenRouter, in OpenCode.
pub fn the_offer() -> Offer {
    let model = |model: &str, name: &str| {
        let (provider, provider_name) = if model.starts_with("gpt") || model.starts_with("o5") {
            ("openai", "OpenAI")
        } else if model.starts_with("gemini") {
            ("google", "Google")
        } else if model.contains('/') {
            ("openrouter", "OpenRouter")
        } else {
            ("anthropic", "Anthropic")
        };
        ModelOffer {
            model: model.into(),
            name: name.into(),
            provider: provider.into(),
            provider_name: provider_name.into(),
            also_paid_by: if provider == "openrouter" {
                Vec::new()
            } else {
                vec!["openrouter".into()]
            },
        }
    };
    Offer {
        kinds: vec![
            KindOffer {
                kind: "rust".into(),
                name: "Rust".into(),
                about:
                    "Command-line tools, libraries, and fixing bugs in code that already exists."
                        .into(),
                tasks: 12,
                scored: "Hidden tests check each task, and a fixed judge scores what tests can’t."
                    .into(),
                bank: "rust-1".into(),
                examples: vec![greet_name()],
            },
            KindOffer {
                kind: "words".into(),
                name: "Words".into(),
                about: "The words in an app: buttons, errors, settings and empty screens.".into(),
                tasks: 10,
                scored: "A fixed judge scores each task against what it looks for.".into(),
                bank: "words-1".into(),
                examples: Vec::new(),
            },
        ],
        agents: vec![
            AgentOffer {
                agent: "claude-code".into(),
                name: "Claude Code".into(),
                models: vec![
                    model("claude-sonnet-5-6", "Sonnet 5.6"),
                    model("claude-opus-5-5", "Opus 5.5"),
                    model("claude-haiku-5", "Haiku 5"),
                ],
                credentials: vec![Credential::ApiKey, Credential::Subscription],
            },
            AgentOffer {
                agent: "codex".into(),
                name: "Codex".into(),
                models: vec![
                    model("gpt-5.5", "GPT-5.5"),
                    model("gpt-5.5-mini", "GPT-5.5 mini"),
                ],
                credentials: vec![Credential::ApiKey],
            },
            AgentOffer {
                agent: "gemini-cli".into(),
                name: "Gemini CLI".into(),
                models: vec![
                    model("gemini-3-pro", "Gemini 3 Pro"),
                    model("gemini-3-flash", "Gemini 3 Flash"),
                ],
                credentials: vec![Credential::ApiKey],
            },
            AgentOffer {
                agent: "opencode".into(),
                name: "OpenCode".into(),
                models: vec![
                    model("qwen/qwen4-coder", "Qwen 4 Coder"),
                    model("deepseek/deepseek-v4", "DeepSeek V4"),
                    model("moonshotai/kimi-k3", "Kimi K3"),
                ],
                credentials: vec![Credential::ApiKey],
            },
        ],
    }
}

/// A retired Rust task, shown as an example of what the live ones are like.
fn greet_name() -> ExampleTask {
    let check = |kind: &str, about: &str| ExampleCheck {
        kind: kind.into(),
        about: about.into(),
    };
    let file = |path: &str, text: &str| ExampleFile {
        path: path.into(),
        text: text.into(),
    };
    ExampleTask {
        name: "greet-name".into(),
        area: "cli".into(),
        instruction: "Add a --name option to greet, so `greet --name Sam` prints \"Hello, Sam.\" With no name, it still prints \"Hello.\"".into(),
        checks: vec![
            check("test", "`greet --name Sam` prints \"Hello, Sam.\""),
            check("test", "`greet` with no name still prints \"Hello.\""),
            check("static", "No unwrap outside tests."),
            check("judge", "The option's help says what it's for."),
        ],
        files: vec![
            file(
                "Cargo.toml",
                "[package]\nname = \"greet\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
            ),
            file("src/main.rs", "fn main() {\n    println!(\"Hello.\");\n}\n"),
            file("tests/cli.rs", "// The hidden tests.\n"),
        ],
    }
}

/// Whether a stand-in takes a provider's key: only a test's, starting
/// `sk-test`. The key itself is never kept.
pub fn takes_key(key: &str) -> bool {
    key.starts_with("sk-test")
}

/// Whether a run's skills hold the expert skill: a folder of its own, or,
/// as a run sends only the parts that held in one skill, a part named for
/// it.
pub fn expert(files: &[super::tar::File]) -> bool {
    files.iter().any(|f| {
        f.path.split('/').next() == Some(EXPERT)
            || String::from_utf8_lossy(&f.bytes).contains(EXPERT)
    })
}

/// A provider's name as people read it, for whoever pays: `openrouter` is
/// OpenRouter.
pub fn provider_name(provider: &str) -> String {
    match provider {
        "anthropic" => "Anthropic",
        "openai" => "OpenAI",
        "google" => "Google",
        "openrouter" => "OpenRouter",
        other => other,
    }
    .into()
}

/// A score's image as the stand-in has it: a small blank PNG, so what asks
/// for one gets a picture.
pub const IMAGE: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x0c, 0x00, 0x00, 0x00, 0x06, 0x08, 0x02, 0x00, 0x00, 0x00, 0x78, 0x8c, 0xe8,
    0xd6, 0x00, 0x00, 0x00, 0x12, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xfd, 0xeb, 0x3b,
    0x41, 0xc4, 0x30, 0x54, 0x15, 0x01, 0x00, 0x3e, 0xf3, 0xd2, 0x61, 0x07, 0x3b, 0x78, 0xda, 0x00,
    0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];
