//! The conversion summary, and the checks that everything read from libpostal
//! was written, or dropped for a stated reason (`docs/spec/number-words.md`,
//! D1 to D3).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context as _, bail};
use serde::{Deserialize, Serialize};

use super::convert::Rules;
use crate::eval_data::tools::hash_bytes;

pub const FILE_NAME: &str = "libpostal-conversion.toml";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Summary {
    pub libpostal_commit: String,
    /// One per libpostal file, sorted by `upstream`.
    #[serde(default, rename = "file")]
    pub files: Vec<FileRecord>,
}

/// What was read from one libpostal file, and what became of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FileRecord {
    pub upstream: String,
    pub output: String,
    pub output_sha256: String,
    pub names_read: usize,
    pub words_written: usize,
    pub rules_written: usize,
    pub endings_read: usize,
    pub endings_written: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped: Vec<Dropped>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<LeftOut>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DropReason {
    RepeatedWord,
    NoLetters,
    RepeatedEnding,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Dropped {
    pub reason: DropReason,
    pub count: usize,
}

/// A field that only matters for writing numbers in words.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LeftOut {
    pub field: String,
    pub count: usize,
}

/// The parts of a number file that the checks need.
#[derive(Deserialize)]
struct NumberFile {
    meta: Meta,
    #[serde(flatten)]
    rules: Rules,
}

#[derive(Deserialize)]
struct Meta {
    sources: Vec<String>,
    upstream_commit: Option<String>,
}

impl Summary {
    /// Reads the summary in the folder of the number files.
    pub fn load(numbers: &Path) -> anyhow::Result<Self> {
        let path = numbers.join(FILE_NAME);
        let text = fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("invalid summary {}", path.display()))
    }
}

/// Runs D1 to D3 on the folder of the number files. Fails with every problem
/// found. Gives the files that were edited since the conversion.
pub fn check(numbers: &Path) -> anyhow::Result<Vec<String>> {
    let summary = Summary::load(numbers)?;
    let mut problems = Vec::new();
    let mut edited = Vec::new();
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(numbers).context("failed to list the number files")? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.ends_with(".toml") && name != FILE_NAME {
            let text = fs::read_to_string(&path)
                .with_context(|| format!("failed to read {}", path.display()))?;
            files.insert(name.into_owned(), text);
        }
    }
    for record in &summary.files {
        let mut report = |rule: &str, message: String| {
            problems.push(format!("{}: {rule}: {message}", record.upstream));
        };
        let dropped = |reason| {
            let of_reason = record.dropped.iter().filter(|d| d.reason == reason);
            of_reason.map(|dropped| dropped.count).sum::<usize>()
        };
        for (what, read, written, reasons) in [
            (
                "names",
                record.names_read,
                record.words_written,
                &[DropReason::RepeatedWord][..],
            ),
            (
                "endings",
                record.endings_read,
                record.endings_written,
                &[DropReason::NoLetters, DropReason::RepeatedEnding][..],
            ),
        ] {
            let dropped: usize = reasons.iter().map(|&reason| dropped(reason)).sum();
            if read != written + dropped {
                let message = format!("{read} {what} read, {written} written, {dropped} dropped");
                report("D1", message);
            }
        }
        let Some(text) = files.get(&record.output) else {
            report("D2", format!("{} is missing", record.output));
            continue;
        };
        let file: NumberFile =
            toml::from_str(text).with_context(|| format!("invalid {}", record.output))?;
        if hash_bytes(text.as_bytes()) == record.output_sha256 {
            let rules = &file.rules.rules;
            let words: usize = rules.iter().map(|rule| rule.words.len()).sum();
            if (rules.len(), words) != (record.rules_written, record.words_written) {
                report("D2", format!("{} rules, {words} words", rules.len()));
            }
        } else {
            edited.push(record.output.clone());
            if !file.meta.sources.iter().any(|source| source == "addrs") {
                let message = "edited since the conversion, so `sources` must include \"addrs\"";
                report("D2", message.to_owned());
            }
        }
    }
    for (name, text) in &files {
        let file: NumberFile = toml::from_str(text).with_context(|| format!("invalid {name}"))?;
        if !file.meta.sources.iter().any(|source| source == "libpostal") {
            continue;
        }
        let count = summary.files.iter().filter(|r| r.output == *name).count();
        if count != 1 {
            problems.push(format!(
                "{name}: D3: the output of {count} files, not of one"
            ));
        }
        if file.meta.upstream_commit.as_ref() != Some(&summary.libpostal_commit) {
            problems.push(format!("{name}: D3: not from the summary's commit"));
        }
    }
    if !problems.is_empty() {
        bail!("{} problems:\n{}", problems.len(), problems.join("\n"));
    }
    Ok(edited)
}
