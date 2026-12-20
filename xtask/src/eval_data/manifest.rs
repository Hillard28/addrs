//! `$ADDRS_EVAL_DIR/manifest.toml`: what is installed in the eval directory,
//! where each file came from, its license and hash, and the libpostal build
//! the baselines run against. `addrs-eval` reads it to find the data
//! directories and to name versions in its reports.

use std::fs;
use std::path::Path;

use anyhow::Context as _;
use serde::{Deserialize, Serialize};
use toml::value::Datetime;

use super::list;

/// The only manifest format this code reads and writes.
pub const FORMAT: u32 = 1;

pub const HEADER: &str = "\
# Written by `cargo xtask fetch-eval-data`; do not edit.
# Evaluation-only data: never used for training, committed, shipped or
# published, test-set rows included.
";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvalManifest {
    pub format: u32,
    /// The libpostal source the baselines are built from, once recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub libpostal: Option<Libpostal>,
    #[serde(rename = "set")]
    pub sets: Vec<ManifestSet>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Libpostal {
    /// How reports name the build:
    /// `libpostal 1.1.4 (built from master, commit <hash>)`.
    pub description: String,
    /// `LIBPOSTAL_VERSION` from the checkout's `configure.ac`.
    pub version: String,
    /// `tag <name>` when HEAD is exactly a tag, otherwise the branch name.
    pub built_from: String,
    /// Full commit hash of the checkout.
    pub commit: String,
    /// Whether tracked files differed from the commit when it was recorded.
    pub modified: bool,
    pub recorded: Datetime,
}

impl Libpostal {
    pub fn describe(version: &str, built_from: &str, commit: &str) -> String {
        format!("libpostal {version} (built from {built_from}, commit {commit})")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestSet {
    pub id: String,
    pub name: String,
    pub homepage: String,
    pub version: String,
    pub license: String,
    /// The installed directory, relative to the eval directory.
    pub dir: String,
    #[serde(rename = "file")]
    pub files: Vec<ManifestFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestFile {
    pub name: String,
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub retrieved: Datetime,
    /// The verified download, relative to the eval directory.
    pub path: String,
    pub unpacked: bool,
}

impl EvalManifest {
    /// Reads the manifest at `path`, or `None` if there is none yet.
    pub fn load(path: &Path) -> anyhow::Result<Option<Self>> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => {
                return Err(err).with_context(|| format!("failed to read {}", path.display()));
            }
        };
        let manifest: Self = toml::from_str(&text).with_context(|| {
            format!(
                "invalid eval manifest {}; delete it to rebuild it",
                path.display()
            )
        })?;
        anyhow::ensure!(
            manifest.format == FORMAT,
            "{} has format {}, expected {FORMAT}; delete it to rebuild it",
            path.display(),
            manifest.format
        );
        Ok(Some(manifest))
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        let body = toml::to_string(self).context("failed to serialize the eval manifest")?;
        super::write_atomic(path, format!("{HEADER}\n{body}").as_bytes())
    }

    pub fn set(&self, id: &str) -> Option<&ManifestSet> {
        self.sets.iter().find(|set| set.id == id)
    }
}

impl ManifestSet {
    /// The manifest entry for a set whose files are all pinned.
    pub fn from_list(set: &list::Set) -> Self {
        let files = set
            .files
            .iter()
            .map(|file| {
                let pin = file
                    .pin()
                    .expect("every file is pinned before the manifest is written");
                ManifestFile {
                    name: file.name.clone(),
                    version: file.version.clone(),
                    url: file.url.clone(),
                    sha256: pin.sha256,
                    size: pin.size,
                    retrieved: pin.retrieved,
                    path: format!("downloads/{}/{}", set.id, file.name),
                    unpacked: file.unpack,
                }
            })
            .collect();
        Self {
            id: set.id.clone(),
            name: set.name.clone(),
            homepage: set.homepage.clone(),
            version: set.version.clone(),
            license: set.license.clone(),
            dir: set.id.clone(),
            files,
        }
    }
}
