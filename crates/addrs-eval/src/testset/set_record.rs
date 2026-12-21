//! `test-set.toml`: what a set was built from and what was left out. It
//! holds no address text.

use std::path::Path;

use anyhow::{Context as _, bail};
use serde::{Deserialize, Serialize};

use super::FORMAT;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetRecord {
    pub format: u32,
    pub id: String,
    pub version: u32,
    pub label_set: u32,
    pub tool: String,
    pub publishable: bool,
    pub input: Input,
    pub output: Output,
    pub counts: Counts,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded: Vec<ExcludedRecord>,
}

/// The source file of a third-party set, as pinned in
/// `configs/eval-data.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub eval_set: String,
    /// Relative to `ADDRS_EVAL_DIR`.
    pub file: String,
    pub source_version: String,
    pub size: u64,
    pub sha256: String,
    pub license: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Output {
    pub file: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Counts {
    pub read: u64,
    pub written: u64,
    pub tie_filled: u64,
    pub countries: u64,
    pub excluded: ExcludedCounts,
}

/// Excluded records by reason; only reasons that occur are written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExcludedCounts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_not_found: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels_overlap: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambiguous: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invalid_field: Option<u64>,
}

impl ExcludedCounts {
    /// Counts the reasons of `excluded`.
    pub fn of(excluded: &[ExcludedRecord]) -> Self {
        let mut counts = Self::default();
        for record in excluded {
            let slot = match record.reason {
                Reason::LabelNotFound => &mut counts.label_not_found,
                Reason::LabelsOverlap => &mut counts.labels_overlap,
                Reason::Ambiguous => &mut counts.ambiguous,
                Reason::InvalidField => &mut counts.invalid_field,
            };
            *slot.get_or_insert(0) += 1;
        }
        counts
    }

    /// Each reason that occurs and its count, in the spec's order.
    pub fn iter(&self) -> impl Iterator<Item = (Reason, u64)> {
        [
            (Reason::LabelNotFound, self.label_not_found),
            (Reason::LabelsOverlap, self.labels_overlap),
            (Reason::Ambiguous, self.ambiguous),
            (Reason::InvalidField, self.invalid_field),
        ]
        .into_iter()
        .filter_map(|(reason, n)| n.map(|n| (reason, n)))
    }

    pub fn total(&self) -> u64 {
        self.iter().map(|(_, n)| n).sum()
    }
}

/// An excluded record: its ID and a reason code, nothing else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExcludedRecord {
    pub record_id: String,
    pub reason: Reason,
}

/// Why a record was left out of a set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    LabelNotFound,
    LabelsOverlap,
    Ambiguous,
    InvalidField,
}

impl Reason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Reason::LabelNotFound => "label_not_found",
            Reason::LabelsOverlap => "labels_overlap",
            Reason::Ambiguous => "ambiguous",
            Reason::InvalidField => "invalid_field",
        }
    }
}

impl SetRecord {
    pub fn render(&self) -> anyhow::Result<String> {
        Ok(toml::to_string(self)?)
    }

    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let record: Self = toml::from_str(text)?;
        if record.format != FORMAT {
            bail!(
                "test-set.toml format {} is not supported (expected {FORMAT})",
                record.format
            );
        }
        Ok(record)
    }

    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("invalid {}", path.display()))
    }
}
