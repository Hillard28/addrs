//! Compiles the tables in `tables/` (its README describes them) and writes
//! `tables.rs`, which embeds them. A mistake in a table stops the build.

#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

#[path = "src/table/compile.rs"]
mod compile;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/table/compile.rs");
    println!("cargo::rerun-if-changed=tables");
    if let Err(problem) = run() {
        // One line per directive.
        for line in problem.lines() {
            println!("cargo::error={line}");
        }
    }
}

fn run() -> Result<(), String> {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").ok_or("no CARGO_MANIFEST_DIR")?);
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("no OUT_DIR")?);
    let mut paths = Vec::new();
    for entry in fs::read_dir(root.join("tables")).map_err(|e| format!("tables: {e}"))? {
        let path = entry.map_err(|e| format!("tables: {e}"))?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "toml")
        {
            paths.push(path);
        } else if path.file_name().is_none_or(|name| name != "README.md") {
            return Err(format!("{} is not a table", path.display()));
        }
    }
    paths.sort();

    let mut list = String::from("pub(super) static TABLES: &[(&str, &[u8])] = &[\n");
    for path in &paths {
        let name = path.file_stem().and_then(|name| name.to_str());
        let name = name.ok_or_else(|| format!("{}: not a name in UTF-8", path.display()))?;
        let bytes = compile_file(path)?;
        fs::write(out.join(format!("{name}.table")), bytes).map_err(|e| e.to_string())?;
        writeln!(
            list,
            "    ({name:?}, include_bytes!(concat!(env!(\"OUT_DIR\"), {:?}))),",
            format!("/{name}.table")
        )
        .map_err(|e| e.to_string())?;
    }
    list.push_str("];\n");
    fs::write(out.join("tables.rs"), list).map_err(|e| e.to_string())
}

fn compile_file(path: &Path) -> Result<Vec<u8>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    compile::compile(&text).map_err(|error| {
        let problems = error.problems.iter();
        let lines: Vec<String> = problems
            .map(|problem| format!("{}: {problem}", path.display()))
            .collect();
        lines.join("\n")
    })
}
