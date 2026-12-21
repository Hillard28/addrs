//! Reads the pinned entries of `configs/eval-data.toml`, written by
//! `cargo xtask fetch-eval-data`. Only the fields the converters need are
//! read.

use std::path::Path;

use anyhow::{Context as _, bail};
use serde::Deserialize;

const FORMAT: u32 = 1;

#[derive(Debug, Deserialize)]
struct EvalList {
    format: u32,
    #[serde(rename = "set")]
    sets: Vec<Set>,
}

#[derive(Debug, Deserialize)]
struct Set {
    id: String,
    version: String,
    license: String,
    #[serde(rename = "file")]
    files: Vec<File>,
}

#[derive(Debug, Deserialize)]
struct File {
    name: String,
    #[serde(default)]
    unpack: bool,
    sha256: Option<String>,
    size: Option<u64>,
}

/// A set made of one file, copied as is into `$ADDRS_EVAL_DIR/<set>/`, with
/// its pinned size and hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedFile {
    pub set_id: String,
    pub set_version: String,
    /// The license exactly as the source states it.
    pub license: String,
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

impl PinnedFile {
    /// The file's path relative to `ADDRS_EVAL_DIR`, with `/` separators.
    pub fn relative_path(&self) -> String {
        format!("{}/{}", self.set_id, self.name)
    }
}

/// Loads set `set_id` from the list at `path`. The set must hold exactly one
/// file, not unpacked, with a pinned size and hash.
pub fn pinned_file(path: &Path, set_id: &str) -> anyhow::Result<PinnedFile> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    parse_pinned_file(&text, set_id).with_context(|| path.display().to_string())
}

fn parse_pinned_file(text: &str, set_id: &str) -> anyhow::Result<PinnedFile> {
    let list: EvalList = toml::from_str(text)?;
    if list.format != FORMAT {
        bail!(
            "format {} is not supported (expected {FORMAT})",
            list.format
        );
    }
    let Some(set) = list.sets.into_iter().find(|s| s.id == set_id) else {
        bail!("no set {set_id:?}");
    };
    let [file] = <[File; 1]>::try_from(set.files)
        .map_err(|files| anyhow::anyhow!("set {set_id:?} has {} files, expected 1", files.len()))?;
    if file.unpack {
        bail!(
            "set {set_id:?}: {} is unpacked, expected a plain file",
            file.name
        );
    }
    if file.name.contains(['/', '\\']) || file.name.is_empty() || file.name.starts_with('.') {
        bail!(
            "set {set_id:?}: file name {:?} is not a plain name",
            file.name
        );
    }
    let (Some(sha256), Some(size)) = (file.sha256, file.size) else {
        bail!(
            "set {set_id:?}: {} is not pinned yet; run `cargo xtask fetch-eval-data --pin`",
            file.name
        );
    };
    Ok(PinnedFile {
        set_id: set.id,
        set_version: set.version,
        license: set.license,
        name: file.name,
        size,
        sha256,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"
format = 1

[[set]]
id = "model"
name = "A model"
homepage = "https://example.org"
version = "v1"
license = "Apache-2.0 (repository license)."

[[set.file]]
name = "parser.tar.gz"
version = "v1"
url = "https://example.org/parser.tar.gz"
unpack = true
sha256 = "00"
size = 1

[[set]]
id = "tests"
name = "Tests"
homepage = "https://example.org"
version = "v2"
license = "CC0-1.0 (stated)."

[[set.file]]
name = "tests.csv"
version = "v2"
url = "https://example.org/tests.csv"
sha256 = "ab"
size = 42
retrieved = 2026-12-20
"#;

    #[test]
    fn reads_a_pinned_file() {
        let pinned = parse_pinned_file(LIST, "tests").expect("parses");
        assert_eq!(
            pinned,
            PinnedFile {
                set_id: "tests".into(),
                set_version: "v2".into(),
                license: "CC0-1.0 (stated).".into(),
                name: "tests.csv".into(),
                size: 42,
                sha256: "ab".into(),
            }
        );
        assert_eq!(pinned.relative_path(), "tests/tests.csv");
    }

    #[test]
    fn refuses_unpacked_missing_and_unpinned_sets() {
        let err = parse_pinned_file(LIST, "model").unwrap_err();
        assert!(err.to_string().contains("unpacked"), "{err}");
        let err = parse_pinned_file(LIST, "nope").unwrap_err();
        assert!(err.to_string().contains("no set"), "{err}");
        let unpinned = LIST.replace("sha256 = \"ab\"\n", "");
        let err = parse_pinned_file(&unpinned, "tests").unwrap_err();
        assert!(err.to_string().contains("--pin"), "{err}");
    }

    #[test]
    fn reads_the_repository_list() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../configs/eval-data.toml");
        let pinned = pinned_file(&path, "senzing-test").expect("senzing-test is pinned");
        assert_eq!(pinned.relative_path(), "senzing-test/test_data.csv");
    }
}
