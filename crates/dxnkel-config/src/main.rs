//! `dxnkel-config generate`: writes the launchers' generated settings.
//! `dxnkel-config check`: fails when a committed copy is stale.
//! `dxnkel-config validate FILE`: lists what in a settings.ini is ignored.

use std::process::ExitCode;

use dxnkel_config::{generate, ini};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = generate::repo_root();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["generate"] => match generate::write(&root) {
            Ok(changed) if changed.is_empty() => {
                println!("generated settings are current");
                ExitCode::SUCCESS
            }
            Ok(changed) => {
                for path in changed {
                    println!("wrote {path}");
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e),
        },
        ["check"] => match generate::stale(&root) {
            Ok(stale) if stale.is_empty() => {
                println!("generated settings are current");
                ExitCode::SUCCESS
            }
            Ok(stale) => fail(&format!(
                "stale: {stale:?}; run `cargo run -p dxnkel-config -- generate`"
            )),
            Err(e) => fail(&e),
        },
        ["validate", file] => match std::fs::read_to_string(file) {
            Ok(text) => {
                let parsed = ini::parse(&text);
                for issue in &parsed.issues {
                    println!("{file}: {issue}");
                }
                println!(
                    "{} settings read, {} lines ignored",
                    parsed.values.len(),
                    parsed.issues.len()
                );
                if parsed.issues.is_empty() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(2)
                }
            }
            Err(e) => fail(&format!("{file}: {e}")),
        },
        _ => fail("usage: dxnkel-config generate | check | validate FILE"),
    }
}

fn fail(message: &str) -> ExitCode {
    eprintln!("dxnkel-config: {message}");
    ExitCode::FAILURE
}
