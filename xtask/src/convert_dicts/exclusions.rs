//! The lines of libpostal's dictionaries that are not converted
//! (`configs/libpostal-exclusions.toml`; `docs/spec/dictionaries.md`, "Lines
//! left out").

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{Context as _, bail, ensure};
use serde::Deserialize;

use super::source::{Line, SourceFile};
use super::summary::DropReason;
use crate::eval_data::tools::hash_bytes;

/// The only list format this code reads.
const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    format: u32,
    libpostal_commit: String,
    #[serde(default, rename = "exclusion")]
    exclusions: Vec<RawExclusion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawExclusion {
    upstream: String,
    reason: DropReason,
    source: String,
    commit: String,
    #[serde(default)]
    whole_file: bool,
    #[serde(default)]
    lines: Vec<String>,
    sha256: String,
    #[serde(default)]
    trimmed: Vec<RawTrimmed>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTrimmed {
    line: usize,
    keep: Vec<String>,
}

/// The whole list, by upstream path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exclusions {
    /// The commit the line numbers belong to.
    pub libpostal_commit: String,
    pub files: BTreeMap<String, Exclusion>,
}

/// What is left out of one libpostal file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exclusion {
    pub reason: DropReason,
    pub scope: Scope,
    /// Of the lines left out or trimmed, in file order, each followed by LF.
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    WholeFile,
    Lines {
        /// Numbers of the lines left out, from 1.
        dropped: BTreeSet<usize>,
        /// Lines of which only these phrases are converted.
        trimmed: BTreeMap<usize, Vec<String>>,
    },
}

impl Exclusions {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = fs::read_to_string(path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("invalid exclusion list {}", path.display()))
    }

    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let raw: Raw = toml::from_str(text)?;
        ensure!(
            raw.format == FORMAT,
            "format is {}, expected {FORMAT}",
            raw.format
        );
        check_hex("libpostal_commit", &raw.libpostal_commit, 40)?;
        let mut files = BTreeMap::new();
        for exclusion in raw.exclusions {
            let upstream = exclusion.upstream.clone();
            let exclusion = exclusion
                .check()
                .with_context(|| format!("exclusion of {upstream}"))?;
            if files.insert(upstream.clone(), exclusion).is_some() {
                bail!("{upstream} is listed twice");
            }
        }
        Ok(Self {
            libpostal_commit: raw.libpostal_commit,
            files,
        })
    }
}

impl RawExclusion {
    fn check(self) -> anyhow::Result<Exclusion> {
        ensure!(
            self.reason.is_exclusion(),
            "the reason must be share_alike_source or osm_derived"
        );
        ensure!(!self.source.trim().is_empty(), "`source` is empty");
        check_hex("commit", &self.commit, 40)?;
        check_hex("sha256", &self.sha256, 64)?;

        let mut dropped = BTreeSet::new();
        for range in &self.lines {
            for line in parse_range(range)? {
                ensure!(dropped.insert(line), "line {line} is listed twice");
            }
        }
        let mut trimmed = BTreeMap::new();
        for RawTrimmed { line, keep } in self.trimmed {
            ensure!(line > 0, "lines are counted from 1");
            ensure!(!keep.is_empty(), "line {line} keeps nothing: drop it");
            ensure!(
                !dropped.contains(&line) && trimmed.insert(line, keep).is_none(),
                "line {line} is listed twice"
            );
        }
        let names_lines = !dropped.is_empty() || !trimmed.is_empty();
        ensure!(
            self.whole_file != names_lines,
            "either `whole_file = true` or some lines must be given, and not both"
        );
        Ok(Exclusion {
            reason: self.reason,
            scope: if self.whole_file {
                Scope::WholeFile
            } else {
                Scope::Lines { dropped, trimmed }
            },
            sha256: self.sha256,
        })
    }
}

/// `"7"` or `"7-12"`.
fn parse_range(text: &str) -> anyhow::Result<std::ops::RangeInclusive<usize>> {
    let (first, last) = text.split_once('-').unwrap_or((text, text));
    let number = |digits: &str| {
        digits
            .parse::<usize>()
            .with_context(|| format!("{text:?} is not a line or a range of lines"))
    };
    let (first, last) = (number(first)?, number(last)?);
    ensure!(
        first > 0 && first <= last,
        "{text:?} is not a range of lines counted from 1"
    );
    Ok(first..=last)
}

fn check_hex(field: &str, value: &str, length: usize) -> anyhow::Result<()> {
    let is_hex = |b| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    ensure!(
        value.len() == length && value.bytes().all(is_hex),
        "`{field}` {value:?} is not {length} lowercase hexadecimal characters"
    );
    Ok(())
}

/// The lines of a file that are converted, and what was left out of it.
#[derive(Debug, Default)]
pub struct Selected<'a> {
    pub lines: Vec<Line<'a>>,
    pub lines_dropped: usize,
    pub phrases_dropped: usize,
}

impl Exclusion {
    /// Leaves the listed lines and phrases out, after checking that they are
    /// the ones the list was written for.
    pub fn apply<'a>(&self, file: &SourceFile<'a>) -> anyhow::Result<Selected<'a>> {
        let mut selected = Selected::default();
        let mut listed = Vec::new();
        for line in &file.lines {
            let keep = match &self.scope {
                Scope::WholeFile => None,
                Scope::Lines { dropped, .. } if dropped.contains(&line.number) => None,
                Scope::Lines { trimmed, .. } => match trimmed.get(&line.number) {
                    Some(keep) => Some(keep),
                    None => {
                        selected.lines.push(line.clone());
                        continue;
                    }
                },
            };
            listed.extend_from_slice(line.text.as_bytes());
            listed.push(b'\n');
            selected.phrases_dropped += line.phrases.len();
            let Some(keep) = keep else {
                selected.lines_dropped += 1;
                continue;
            };
            let mut kept = line.clone();
            kept.phrases
                .retain(|phrase| keep.iter().any(|k| k == phrase));
            ensure!(
                kept.phrases == *keep && kept.phrases.len() < line.phrases.len(),
                "line {} does not have the phrases to keep, in that order, and others",
                line.number
            );
            selected.phrases_dropped -= kept.phrases.len();
            selected.lines.push(kept);
        }
        if let Scope::Lines { dropped, trimmed } = &self.scope {
            let exists = |number| file.lines.iter().any(|line| line.number == number);
            if let Some(missing) = dropped
                .iter()
                .chain(trimmed.keys())
                .find(|&&number| !exists(number))
            {
                bail!("line {missing} is not in the file, or is empty");
            }
        }
        let sha256 = hash_bytes(&listed);
        ensure!(
            sha256 == self.sha256,
            "the lines have SHA-256 {sha256}, not {}: they are not the ones the list was \
             written for",
            self.sha256
        );
        Ok(selected)
    }
}
