//! Reads libpostal's dictionary files.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use addrs_dict::Category;
use anyhow::{Context as _, bail, ensure};

/// Where the dictionaries are in the libpostal repository.
pub const UPSTREAM_DIR: &str = "resources/dictionaries";
/// libpostal's file for phrases that may also be ordinary text. Its other 39
/// file names are the categories.
pub const AMBIGUOUS_EXPANSIONS: &str = "ambiguous_expansions";

/// The text of every dictionary file, by path from the repository root.
pub fn read_all(libpostal: &Path) -> anyhow::Result<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    for (directory, path) in list(&libpostal.join(UPSTREAM_DIR))? {
        if !path.is_dir() {
            ensure!(
                directory == "README.md",
                "{} is not a language folder",
                path.display()
            );
            continue;
        }
        for (name, path) in list(&path)? {
            let bytes =
                fs::read(&path).with_context(|| format!("failed to read {}", path.display()))?;
            let text = String::from_utf8(bytes)
                .with_context(|| format!("{} is not UTF-8", path.display()))?;
            files.insert(format!("{UPSTREAM_DIR}/{directory}/{name}"), text);
        }
    }
    ensure!(
        !files.is_empty(),
        "there are no dictionaries in {}",
        libpostal.display()
    );
    Ok(files)
}

fn list(folder: &Path) -> anyhow::Result<Vec<(String, std::path::PathBuf)>> {
    let read = || format!("failed to list {}", folder.display());
    fs::read_dir(folder)
        .with_context(read)?
        .map(|entry| {
            let entry = entry.with_context(read)?;
            let name = entry.file_name();
            let name = name
                .to_str()
                .with_context(|| format!("{} is not a Unicode name", entry.path().display()))?;
            Ok((name.to_owned(), entry.path()))
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Category(Category),
    AmbiguousExpansions,
}

/// One libpostal file.
#[derive(Debug, Clone)]
pub struct SourceFile<'a> {
    pub directory: &'a str,
    pub kind: Kind,
    /// Without the empty ones.
    pub lines: Vec<Line<'a>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line<'a> {
    /// From 1, empty lines included.
    pub number: usize,
    pub text: &'a str,
    /// Exactly as written.
    pub phrases: Vec<&'a str>,
}

impl<'a> SourceFile<'a> {
    pub fn parse(upstream: &'a str, text: &'a str) -> anyhow::Result<Self> {
        let (directory, stem) = upstream
            .strip_prefix(UPSTREAM_DIR)
            .and_then(|path| path.strip_prefix('/'))
            .and_then(|path| path.strip_suffix(".txt"))
            .and_then(|path| path.split_once('/'))
            .with_context(|| format!("{upstream} is not {UPSTREAM_DIR}/<language>/<name>.txt"))?;
        let kind = if stem == AMBIGUOUS_EXPANSIONS {
            Kind::AmbiguousExpansions
        } else {
            let category = stem
                .parse()
                .with_context(|| format!("{upstream} is not one of libpostal's file names"))?;
            Kind::Category(category)
        };
        let mut lines = Vec::new();
        for (index, line) in text.split('\n').enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let number = index + 1;
            let phrases: Vec<_> = line.split('|').collect();
            if phrases.iter().any(|phrase| phrase.trim().is_empty()) {
                bail!("{upstream}, line {number}: an empty phrase");
            }
            lines.push(Line {
                number,
                text: line,
                phrases,
            });
        }
        Ok(Self {
            directory,
            kind,
            lines,
        })
    }

    pub fn phrase_count(&self) -> usize {
        self.lines.iter().map(|line| line.phrases.len()).sum()
    }
}
