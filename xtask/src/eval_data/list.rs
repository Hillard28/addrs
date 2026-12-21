//! The committed list of evaluation data, `configs/eval-data.toml`.
//!
//! Each `[[set]]` is one thing the harness evaluates with (a libpostal data
//! directory, a test set), installed into `$ADDRS_EVAL_DIR/<id>/`. Each
//! `[[set.file]]` is one download. `sha256`, `size` and `retrieved` are
//! written together by `--pin` / `--repin` and checked on every fetch.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use anyhow::{Context as _, bail, ensure};
use serde::{Deserialize, Serialize};
use toml::value::Datetime;

/// The only list format this code reads and writes.
pub const FORMAT: u32 = 1;

/// The comment block written at the top of the list. `--pin` and `--repin`
/// rewrite the whole file, so this is the only comment that survives.
pub const HEADER: &str = "\
# Evaluation-only third-party data, fetched into $ADDRS_EVAL_DIR by
# `cargo xtask fetch-eval-data`. Nothing listed here is ever used for
# training, committed, shipped or published, test-set rows included.
#
# sha256, size and retrieved (the download date) are written by `--pin`, for
# files that have no hash yet, and by `--repin`, for every file. Review changes
# to them in a pull request. Those commands rewrite this file, so comments
# other than this header are not kept.
";

/// Set ids that would collide with the eval directory's own entries.
const RESERVED_IDS: &[&str] = &["downloads", "test-sets"];

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvalList {
    pub format: u32,
    #[serde(rename = "set")]
    pub sets: Vec<Set>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Set {
    pub id: String,
    pub name: String,
    pub homepage: String,
    pub version: String,
    /// The license exactly as the source states it.
    pub license: String,
    #[serde(rename = "file")]
    pub files: Vec<File>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub name: String,
    pub version: String,
    pub url: String,
    /// Unpack this `.tar.gz` into the set's directory instead of copying it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub unpack: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retrieved: Option<Datetime>,
}

/// What `--pin` recorded for a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub sha256: String,
    pub size: u64,
    pub retrieved: Datetime,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde's signature")]
fn is_false(value: &bool) -> bool {
    !*value
}

impl File {
    /// The recorded hash, size and date, if the file has been pinned.
    /// Validation guarantees the three are present together.
    pub fn pin(&self) -> Option<Pin> {
        match (&self.sha256, self.size, self.retrieved) {
            (Some(sha256), Some(size), Some(retrieved)) => Some(Pin {
                sha256: sha256.clone(),
                size,
                retrieved,
            }),
            _ => None,
        }
    }

    pub fn set_pin(&mut self, pin: Pin) {
        self.sha256 = Some(pin.sha256);
        self.size = Some(pin.size);
        self.retrieved = Some(pin.retrieved);
    }
}

impl EvalList {
    /// Reads and validates the list at `path`.
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = fs::read_to_string(path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("invalid eval data list {}", path.display()))
    }

    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let list: Self = toml::from_str(text)?;
        list.validate()?;
        Ok(list)
    }

    /// The file's full text: the header, then the list.
    pub fn render(&self) -> anyhow::Result<String> {
        let body = toml::to_string(self).context("failed to serialize the eval data list")?;
        Ok(format!("{HEADER}\n{body}"))
    }

    /// Writes the list to `path`, replacing it in one step.
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        super::write_atomic(path, self.render()?.as_bytes())
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        ensure!(
            self.format == FORMAT,
            "format is {}, expected {FORMAT}",
            self.format
        );
        ensure!(!self.sets.is_empty(), "the list has no sets");
        let mut ids = HashSet::new();
        for set in &self.sets {
            set.validate()
                .with_context(|| format!("set `{}`", set.id))?;
            ensure!(
                ids.insert(set.id.as_str()),
                "set `{}` is listed twice",
                set.id
            );
        }
        Ok(())
    }
}

impl Set {
    fn validate(&self) -> anyhow::Result<()> {
        ensure!(
            !self.id.is_empty()
                && self
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                && !self.id.starts_with('-'),
            "id must be lowercase ASCII letters, digits and `-`, not starting with `-`"
        );
        ensure!(
            !RESERVED_IDS.contains(&self.id.as_str()),
            "id `{}` is reserved",
            self.id
        );
        for (field, value) in [
            ("name", &self.name),
            ("homepage", &self.homepage),
            ("version", &self.version),
            ("license", &self.license),
        ] {
            ensure!(!value.trim().is_empty(), "{field} is empty");
        }
        ensure!(!self.files.is_empty(), "the set has no files");
        let mut names = HashSet::new();
        for file in &self.files {
            file.validate()
                .with_context(|| format!("file `{}`", file.name))?;
            ensure!(
                names.insert(file.name.as_str()),
                "file `{}` is listed twice",
                file.name
            );
        }
        Ok(())
    }
}

impl File {
    fn validate(&self) -> anyhow::Result<()> {
        ensure!(
            !self.name.is_empty()
                && self.name != "."
                && self.name != ".."
                && self
                    .name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-')),
            "name must be a plain file name of ASCII letters, digits, `.`, `_` and `-`"
        );
        ensure!(!self.version.trim().is_empty(), "version is empty");
        ensure!(
            self.url.starts_with("https://") || self.url.starts_with("file://"),
            "url must start with https:// (or file:// in tests)"
        );
        ensure!(
            !self.unpack || self.name.ends_with(".tar.gz"),
            "only .tar.gz files can be unpacked"
        );
        match (&self.sha256, self.size, &self.retrieved) {
            (None, None, None) => {}
            (Some(sha256), Some(_), Some(retrieved)) => {
                ensure!(
                    sha256.len() == 64
                        && sha256
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
                    "sha256 must be 64 lowercase hex digits"
                );
                if retrieved.date.is_none()
                    || retrieved.time.is_some()
                    || retrieved.offset.is_some()
                {
                    bail!("retrieved must be a plain date (YYYY-MM-DD)");
                }
            }
            _ => bail!("sha256, size and retrieved must be given together"),
        }
        Ok(())
    }
}
