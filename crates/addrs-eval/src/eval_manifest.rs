//! Reads `$ADDRS_EVAL_DIR/manifest.toml`, written by
//! `cargo xtask fetch-eval-data` (docs/spec/eval-data.md): where each model
//! is installed, its versions and license, and the libpostal build.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use serde::Deserialize;
use toml::value::Datetime;

/// The only manifest format this code reads.
pub const FORMAT: u32 = 1;

/// The manifest's file name in the eval directory.
pub const FILE: &str = "manifest.toml";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvalManifest {
    pub format: u32,
    #[serde(default)]
    pub libpostal: Option<Libpostal>,
    #[serde(rename = "set")]
    pub sets: Vec<ManifestSet>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Libpostal {
    /// `libpostal <version> (built from <built_from>, commit <commit>)`.
    pub description: String,
    pub version: String,
    pub built_from: String,
    pub commit: String,
    pub modified: bool,
    pub recorded: Datetime,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestSet {
    pub id: String,
    pub name: String,
    pub homepage: String,
    pub version: String,
    pub license: String,
    /// Relative to the eval directory, `/`-separated.
    pub dir: String,
    #[serde(rename = "file")]
    pub files: Vec<ManifestFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestFile {
    pub name: String,
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub retrieved: Datetime,
    pub path: String,
    pub unpacked: bool,
}

impl EvalManifest {
    /// Reads the manifest of the eval directory `eval_dir`.
    pub fn load(eval_dir: &Path) -> anyhow::Result<Self> {
        let path = eval_dir.join(FILE);
        let text = std::fs::read_to_string(&path).with_context(|| {
            format!(
                "failed to read {}; run `cargo xtask fetch-eval-data` first",
                path.display()
            )
        })?;
        Self::parse(&text).with_context(|| format!("invalid eval manifest {}", path.display()))
    }

    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let manifest: Self = toml::from_str(text)?;
        if manifest.format != FORMAT {
            bail!("format is {}, expected {FORMAT}", manifest.format);
        }
        Ok(manifest)
    }

    pub fn set(&self, id: &str) -> anyhow::Result<&ManifestSet> {
        self.sets
            .iter()
            .find(|set| set.id == id)
            .with_context(|| format!("no set `{id}` is installed in the eval directory"))
    }
}

impl ManifestSet {
    /// The installed folder.
    pub fn path(&self, eval_dir: &Path) -> PathBuf {
        self.dir
            .split('/')
            .fold(eval_dir.to_path_buf(), |p, part| p.join(part))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"
format = 1

[libpostal]
description = "libpostal 1.1.4 (built from master, commit abc)"
version = "1.1.4"
built_from = "master"
commit = "abc"
modified = false
recorded = 2026-12-20

[[set]]
id = "libpostal-default"
name = "libpostal default model"
homepage = "https://example.org"
version = "v1.0.0"
license = "Stated license."
dir = "libpostal-default"

[[set.file]]
name = "parser.tar.gz"
version = "v1.0.0"
url = "https://example.org/parser.tar.gz"
sha256 = "00"
size = 1
retrieved = 2026-12-20
path = "downloads/libpostal-default/parser.tar.gz"
unpacked = true
"#;

    #[test]
    fn reads_a_manifest() {
        let manifest = EvalManifest::parse(MANIFEST).expect("parses");
        let set = manifest.set("libpostal-default").expect("set");
        assert_eq!(set.files[0].version, "v1.0.0");
        assert_eq!(
            set.path(Path::new("/e")),
            Path::new("/e").join("libpostal-default")
        );
        assert_eq!(
            manifest.libpostal.map(|l| l.description).as_deref(),
            Some("libpostal 1.1.4 (built from master, commit abc)")
        );
        assert!(manifest_set_missing(
            &EvalManifest::parse(MANIFEST).expect("parses")
        ));
    }

    fn manifest_set_missing(manifest: &EvalManifest) -> bool {
        manifest.set("nope").is_err()
    }

    #[test]
    fn refuses_other_formats_and_unknown_fields() {
        let other = MANIFEST.replacen("format = 1", "format = 2", 1);
        assert!(EvalManifest::parse(&other).is_err());
        let unknown = MANIFEST.replacen("format = 1", "format = 1\nextra = true", 1);
        assert!(EvalManifest::parse(&unknown).is_err());
    }
}
