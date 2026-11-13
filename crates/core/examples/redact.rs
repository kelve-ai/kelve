//! Secrets taken out of JSON, as kelve takes them out (`kelve_core::redact`):
//! a JSON value on standard input, the same value on standard output with
//! every secret replaced. For the eval's probes (`dev/eval/`), which send a
//! cut of a recorded session to a model: never shipped.
//!
//! cargo run -p kelve-core --example redact < in.json > out.json

use std::io::{Read, Write};

fn main() -> std::process::ExitCode {
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        eprintln!("Couldn't read standard input.");
        return std::process::ExitCode::FAILURE;
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&input) else {
        eprintln!("Standard input isn't JSON.");
        return std::process::ExitCode::FAILURE;
    };
    let out = kelve_core::redact::redact_value(&value);
    if std::io::stdout()
        .write_all(out.to_string().as_bytes())
        .is_err()
    {
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
