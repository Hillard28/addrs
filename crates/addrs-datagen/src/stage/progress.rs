//! The record a clean run keeps of its own progress (docs/spec/manifest.md,
//! "Resuming a clean run").

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use serde::{Deserialize, Serialize};

use super::manifest::Seed;
use crate::files;

/// This format's version.
const FORMAT: u32 = 1;

/// `runs/progress.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Progress {
    format: u32,
    /// The commit the run started from.
    pub commit: String,
    pub profiles: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub seeds: BTreeMap<String, Seed>,
    #[serde(default, skip_serializing_if = "toml::Table::is_empty")]
    pub parameters: toml::Table,
    /// The stages completed, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stage: Vec<CompletedStage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompletedStage {
    /// The output folder.
    pub folder: String,
    /// The hash of the `stage.toml` in it.
    pub stage_sha256: String,
}

/// What a clean run was started with.
#[derive(Debug, Clone, Default)]
pub struct RunSettings {
    pub profiles: Vec<String>,
    pub seeds: BTreeMap<String, Seed>,
    pub parameters: toml::Table,
}

impl Progress {
    pub(super) fn new(commit: String, settings: RunSettings) -> Self {
        Self {
            format: FORMAT,
            commit,
            profiles: settings.profiles,
            seeds: settings.seeds,
            parameters: settings.parameters,
            stage: Vec::new(),
        }
    }

    /// Reads the record in a work folder; `None` if there is none.
    pub fn load(work: &Path) -> anyhow::Result<Option<Self>> {
        let path = path(work);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err).with_context(|| format!("can't read {}", path.display())),
        };
        let table: toml::Table =
            toml::from_str(&text).with_context(|| format!("can't read {}", path.display()))?;
        if table.get("format").and_then(toml::Value::as_integer) != Some(i64::from(FORMAT)) {
            bail!("{} is not in format {FORMAT}", path.display());
        }
        let progress = toml::from_str(&text);
        progress
            .map(Some)
            .with_context(|| format!("can't read {}", path.display()))
    }

    pub(super) fn save(&self, work: &Path) -> anyhow::Result<()> {
        let path = path(work);
        let text = toml::to_string(self).context("can't write progress.toml")?;
        files::write_atomic(&path, &text).with_context(|| format!("can't write {}", path.display()))
    }

    pub(super) fn delete(work: &Path) -> anyhow::Result<()> {
        let path = path(work);
        match fs::remove_file(&path) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => {
                Err(err).with_context(|| format!("can't delete {}", path.display()))
            }
            _ => Ok(()),
        }
    }
}

fn path(work: &Path) -> PathBuf {
    work.join("runs").join("progress.toml")
}
