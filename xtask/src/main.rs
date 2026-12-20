//! Developer chores for the addrs workspace. Run with `cargo xtask <task>`.

#![forbid(unsafe_code)]

use std::process::ExitCode;

/// Every task, with a one-line description. Empty until the first task lands.
const TASKS: &[(&str, &str)] = &[];

fn main() -> ExitCode {
    let task = std::env::args().nth(1);
    match task.as_deref() {
        None | Some("help" | "-h" | "--help") => {
            print_tasks();
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("xtask: unknown task `{other}`");
            print_tasks();
            ExitCode::FAILURE
        }
    }
}

fn print_tasks() {
    eprintln!("usage: cargo xtask <task>");
    if TASKS.is_empty() {
        eprintln!("no tasks yet");
    }
    for (name, about) in TASKS {
        eprintln!("  {name:<20} {about}");
    }
}
