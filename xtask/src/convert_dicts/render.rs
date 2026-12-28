//! Writes dictionary files as TOML, and runs taplo on them.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use addrs_dict::{ALL, Entry};
use anyhow::{Context as _, ensure};

use super::convert::Output;

/// The version CI checks the layout with (rule F1).
const TAPLO_VERSION: &str = "0.10.0";

/// The text of a dictionary file, valid but not formatted.
pub fn dictionary(output: &Output, commit: &str) -> String {
    let mut text = String::from("[meta]\n");
    let mut field = |name: &str, value: String| {
        let _ = writeln!(text, "{name} = {value}");
    };
    field("language", quote(&output.directory));
    field("category", quote(output.category.as_str()));
    field("sources", array(["libpostal"]));
    field("license", quote("MIT"));
    field("upstream_commit", quote(commit));
    field("upstream_files", array(&output.upstream_files));
    for entry in &output.entries {
        text.push('\n');
        text.push_str(&render_entry(entry));
    }
    text
}

fn render_entry(entry: &Entry) -> String {
    let mut text = format!("[[entry]]\ncanonical = {}\n", quote(&entry.canonical));
    for (name, phrases) in [
        ("variants", &entry.variants),
        ("also_literal", &entry.also_literal),
    ] {
        if !phrases.is_empty() {
            let _ = writeln!(text, "{name} = {}", array(phrases));
        }
    }
    if !entry.ambiguous_with.is_empty() {
        let references: Vec<_> = entry
            .ambiguous_with
            .iter()
            .map(|reference| {
                let category = quote(reference.category.as_str());
                let canonical = quote(&reference.canonical);
                let language = if reference.in_all {
                    format!(", language = {}", quote(ALL))
                } else {
                    String::new()
                };
                format!("{{ category = {category}, canonical = {canonical}{language} }}")
            })
            .collect();
        let _ = writeln!(text, "ambiguous_with = [{}]", references.join(", "));
    }
    text
}

pub fn array<S: AsRef<str>>(items: impl IntoIterator<Item = S>) -> String {
    let items: Vec<_> = items.into_iter().map(|item| quote(item.as_ref())).collect();
    format!("[{}]", items.join(", "))
}

/// A basic string. The dictionary checks reject control characters, so
/// nothing else needs an escape.
pub fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Formats TOML with taplo and the configuration at `config`.
///
/// Goes through standard input: given files outside the folder of its
/// configuration, taplo formats none of them and still succeeds.
pub fn taplo(config: &Path, text: &str) -> anyhow::Result<String> {
    let mut child = Command::new("taplo")
        .args(["fmt", "--config"])
        .arg(config)
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("failed to run taplo; is it installed?")?;
    // taplo reads everything before it writes. Dropping the handle ends its
    // input.
    child
        .stdin
        .take()
        .context("taplo has no standard input")?
        .write_all(text.as_bytes())
        .context("failed to write to taplo")?;
    let output = child.wait_with_output().context("failed to run taplo")?;
    ensure!(
        output.status.success(),
        "taplo failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    String::from_utf8(output.stdout).context("taplo's output is not UTF-8")
}

/// Refuses any taplo but the one CI uses.
pub fn check_taplo() -> anyhow::Result<()> {
    let output = Command::new("taplo")
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .context("failed to run taplo; is it installed?")?;
    let version = String::from_utf8_lossy(&output.stdout);
    ensure!(
        version.split_whitespace().last() == Some(TAPLO_VERSION),
        "taplo {TAPLO_VERSION} is needed, not {:?}: another version may format differently",
        version.trim()
    );
    Ok(())
}
