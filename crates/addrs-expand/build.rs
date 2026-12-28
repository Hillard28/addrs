//! Checks the number rules in `numbers/` and writes `numbers.rs`, which has them
//! as Rust. A mistake in a file stops the build.

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::{env, fs};

#[path = "src/numbers/compile.rs"]
mod compile;

/// What is in the folder besides the rules.
const OTHER_FILES: [&str; 2] = ["README.md", "libpostal-conversion.toml"];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/numbers/compile.rs");
    println!("cargo::rerun-if-changed=numbers");
    if let Err(problems) = run() {
        // One line per directive.
        for line in problems.lines() {
            println!("cargo::error={line}");
        }
    }
}

fn run() -> Result<(), String> {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").ok_or("no CARGO_MANIFEST_DIR")?);
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("no OUT_DIR")?);
    let mut names = Vec::new();
    for entry in fs::read_dir(root.join("numbers")).map_err(|e| format!("numbers: {e}"))? {
        let name = entry.map_err(|e| format!("numbers: {e}"))?.file_name();
        let name = name.into_string().map_err(|_| "a name is not Unicode")?;
        if !OTHER_FILES.contains(&name.as_str()) {
            names.push(name);
        }
    }
    names.sort();

    let mut list = String::from("static RULES: &[Rules] = &[\n");
    let mut problems = Vec::new();
    for name in &names {
        let is_language = |stem: &&str| {
            matches!(stem.len(), 2 | 3) && stem.bytes().all(|b| b.is_ascii_lowercase())
        };
        let Some(language) = name.strip_suffix(".toml").filter(is_language) else {
            problems.push(format!("numbers/{name}: W1: not <language>.toml"));
            continue;
        };
        let text = fs::read_to_string(root.join("numbers").join(name))
            .map_err(|e| format!("numbers/{name}: {e}"))?;
        match compile::compile(language, &text) {
            Ok(rules) => {
                list.push_str(&rules);
                list.push_str(",\n");
            }
            Err(found) => {
                problems.extend(found.iter().map(|p| format!("numbers/{name}: {p}")));
            }
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    list.push_str("];\n");
    fs::write(out.join("numbers.rs"), list).map_err(|e| e.to_string())
}
