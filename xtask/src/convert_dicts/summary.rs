//! The conversion summary, `dictionaries/libpostal-conversion.toml`.

use std::fs;
use std::path::Path;

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

pub const FILE_NAME: &str = "libpostal-conversion.toml";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Summary {
    pub libpostal_commit: String,
    /// One per libpostal file read, sorted by `upstream`.
    #[serde(rename = "file")]
    pub files: Vec<FileRecord>,
}

/// What was read from one libpostal file, and what became of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FileRecord {
    pub upstream: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_sha256: Option<String>,
    pub lines_read: usize,
    pub phrases_read: usize,
    pub lines_dropped: usize,
    pub lines_merged: usize,
    pub entries_written: usize,
    pub phrases_written: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped: Vec<Dropped>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub merged: Vec<Merged>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<Changed>,
}

/// Why phrases were not written. In the order of the spec's table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DropReason {
    ShareAlikeSource,
    OsmDerived,
    RepeatedPhrase,
    NoEntry,
}

impl DropReason {
    /// Whether the reason is where the text came from, which the exclusion
    /// list states.
    pub fn is_exclusion(self) -> bool {
        matches!(self, Self::ShareAlikeSource | Self::OsmDerived)
    }
}

/// Phrases dropped for one reason.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Dropped {
    pub reason: DropReason,
    pub count: usize,
}

/// An entry made from several lines.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Merged {
    pub canonical: String,
    pub lines: usize,
}

/// A phrase that the text fixes changed.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Changed {
    pub from: String,
    pub to: String,
}

impl Summary {
    /// Reads the summary in a dictionaries folder.
    pub fn load(dictionaries: &Path) -> anyhow::Result<Self> {
        let path = dictionaries.join(FILE_NAME);
        let text = fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("invalid summary {}", path.display()))
    }
}

impl FileRecord {
    /// Counts phrases as dropped. Nothing is recorded for a count of 0.
    pub fn drop_phrases(&mut self, reason: DropReason, count: usize) {
        if count > 0 {
            self.dropped.push(Dropped { reason, count });
        }
    }
}
