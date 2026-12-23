//! The stage manifest, `stage.toml` (docs/spec/manifest.md, "Stage outputs").

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{hash, relpath};

/// This format's version.
pub const FORMAT: u32 = 1;

/// The manifest's file name inside an output folder.
pub const FILE_NAME: &str = "stage.toml";

/// Everything `stage.toml` holds, in the order it is written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageManifest {
    pub format: u32,
    pub stage: String,
    pub folder: String,
    pub revision: u32,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub dirty: bool,
    pub outputs_sha256: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub seeds: BTreeMap<String, Seed>,
    #[serde(default, skip_serializing_if = "toml::Table::is_empty")]
    pub parameters: toml::Table,
    #[serde(default)]
    pub input: InputRecords,
    #[serde(default)]
    pub output: Vec<OutputRecord>,
}

/// A seed: a whole number from 0 to 2^63 − 1, the range of a TOML integer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "i64", into = "i64")]
pub struct Seed(i64);

impl TryFrom<i64> for Seed {
    type Error = &'static str;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        if value < 0 {
            return Err("a seed can't be negative");
        }
        Ok(Self(value))
    }
}

impl From<Seed> for i64 {
    fn from(seed: Seed) -> Self {
        seed.0
    }
}

impl fmt::Display for Seed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The inputs of a stage, each list sorted as the spec says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputRecords {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dataset: Vec<DatasetRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stage: Vec<UpstreamRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub file: Vec<PathRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folder: Vec<PathRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<PathRecord>,
}

/// An adopted dataset: `license`, or `per_record = true`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatasetRecord {
    pub id: String,
    pub files_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_record: Option<bool>,
}

/// An upstream stage's output folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpstreamRecord {
    pub folder: String,
    pub outputs_sha256: String,
}

/// A file or folder below one of the roots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathRecord {
    pub root: Root,
    pub path: String,
    pub sha256: String,
}

/// What a path is relative to. In byte order of the names, so that sorting
/// by it sorts as the spec says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Root {
    /// `ADDRS_EVAL_DIR`.
    Eval,
    /// The repository datagen is run from.
    Repository,
    /// `ADDRS_WORK_DIR`.
    Work,
}

impl fmt::Display for Root {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Eval => "eval",
            Self::Repository => "repository",
            Self::Work => "work",
        })
    }
}

/// One file of the output folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutputRecord {
    pub path: String,
    pub size: u64,
    /// Only for Parquet files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<u64>,
    pub sha256: String,
}

/// Why an output folder can't be used.
#[derive(Debug, thiserror::Error)]
pub enum Unusable {
    #[error("it has no {FILE_NAME}")]
    NoManifest,
    #[error("its {FILE_NAME} can't be read: {0}")]
    Unreadable(String),
    #[error("its {FILE_NAME} has format {0}, not {FORMAT}")]
    Format(i64),
    #[error("{path} {reason}")]
    Output { path: String, reason: String },
}

impl StageManifest {
    /// Reads the manifest of an output folder and checks that every output
    /// it lists is a regular file of the recorded size: rules 1 and 3 of
    /// "When a stage is skipped". File contents are not read.
    pub fn load(folder: &Path) -> Result<Self, Unusable> {
        let text = match fs::read_to_string(folder.join(FILE_NAME)) {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Err(Unusable::NoManifest),
            Err(err) => return Err(Unusable::Unreadable(err.to_string())),
        };
        let manifest = Self::parse(&text)?;
        for output in &manifest.output {
            let problem = match regular_file_size(folder, &output.path) {
                Ok(size) if size == output.size => continue,
                Ok(size) => format!("has {size} bytes, not {}", output.size),
                Err(reason) => reason,
            };
            return Err(Unusable::Output {
                path: output.path.clone(),
                reason: problem,
            });
        }
        Ok(manifest)
    }

    /// Parses a manifest. The format is checked before the other fields, which
    /// another format may not have.
    pub fn parse(text: &str) -> Result<Self, Unusable> {
        let unreadable = |err: toml::de::Error| Unusable::Unreadable(err.to_string());
        let table: toml::Table = toml::from_str(text).map_err(unreadable)?;
        match table.get("format").and_then(toml::Value::as_integer) {
            Some(format) if format == i64::from(FORMAT) => {}
            Some(format) => return Err(Unusable::Format(format)),
            None => return Err(Unusable::Unreadable("it has no format".to_owned())),
        }
        let manifest: Self = toml::from_str(text).map_err(unreadable)?;
        for output in &manifest.output {
            if let Err(reason) = relpath::validate(&output.path) {
                return Err(Unusable::Output {
                    path: output.path.clone(),
                    reason: reason.to_owned(),
                });
            }
        }
        if manifest.outputs_sha256 != outputs_digest(&manifest.output) {
            return Err(Unusable::Unreadable(
                "outputs_sha256 is not the digest of its outputs".to_owned(),
            ));
        }
        Ok(manifest)
    }

    /// What differs between an earlier manifest and the one the stage would
    /// write now, in the fields that decide a skip. Empty exactly when all of
    /// them are equal.
    pub fn differences(&self, now: &Self) -> Vec<String> {
        let mut found = Vec::new();
        if self.stage != now.stage {
            found.push(format!("stage: {} -> {}", self.stage, now.stage));
        }
        if self.folder != now.folder {
            found.push(format!("folder: {} -> {}", self.folder, now.folder));
        }
        if self.revision != now.revision {
            found.push(format!("revision: {} -> {}", self.revision, now.revision));
        }
        compare(&mut found, "seeds", &self.seeds, &now.seeds);
        let parameters = |manifest: &Self| -> BTreeMap<String, toml::Value> {
            manifest.parameters.clone().into_iter().collect()
        };
        compare(
            &mut found,
            "parameters",
            &parameters(self),
            &parameters(now),
        );
        let before = found.len();
        compare_inputs(&mut found, &self.input, &now.input);
        if found.len() == before && self.input != now.input {
            // Entries repeated or out of order, in a file edited by hand.
            found.push("input: listed differently".to_owned());
        }
        found
    }
}

fn compare_inputs(found: &mut Vec<String>, old: &InputRecords, new: &InputRecords) {
    fn keyed<T: Clone>(records: &[T], key: impl Fn(&T) -> String) -> BTreeMap<String, Quiet<T>> {
        records
            .iter()
            .map(|record| (key(record), Quiet(record.clone())))
            .collect()
    }
    let id = |record: &DatasetRecord| record.id.clone();
    let folder = |record: &UpstreamRecord| record.folder.clone();
    let path = |record: &PathRecord| format!("{}:{}", record.root, record.path);
    compare(
        found,
        "input.dataset",
        &keyed(&old.dataset, id),
        &keyed(&new.dataset, id),
    );
    compare(
        found,
        "input.stage",
        &keyed(&old.stage, folder),
        &keyed(&new.stage, folder),
    );
    for (name, old, new) in [
        ("input.file", &old.file, &new.file),
        ("input.folder", &old.folder, &new.folder),
        ("input.values", &old.values, &new.values),
    ] {
        compare(found, name, &keyed(old, path), &keyed(new, path));
    }
}

/// A value whose change is reported without showing it: two hashes side by
/// side tell a reader nothing.
#[derive(PartialEq)]
struct Quiet<T>(T);

trait Shown {
    fn change(&self, new: &Self) -> String;
}

impl<T> Shown for Quiet<T> {
    fn change(&self, _: &Self) -> String {
        "changed".to_owned()
    }
}

impl Shown for Seed {
    fn change(&self, new: &Self) -> String {
        format!("{self} -> {new}")
    }
}

impl Shown for toml::Value {
    fn change(&self, new: &Self) -> String {
        format!("{self} -> {new}")
    }
}

fn compare<T: PartialEq + Shown>(
    found: &mut Vec<String>,
    section: &str,
    old: &BTreeMap<String, T>,
    new: &BTreeMap<String, T>,
) {
    for (key, value) in old {
        match new.get(key) {
            None => found.push(format!("{section} {key}: no longer used")),
            Some(now) if now != value => {
                found.push(format!("{section} {key}: {}", value.change(now)));
            }
            Some(_) => {}
        }
    }
    for key in new.keys().filter(|key| !old.contains_key(*key)) {
        found.push(format!("{section} {key}: new"));
    }
}

/// The digest of several files ("Digest of several files"): SHA-256 over
/// `sha256sum`'s output for them, sorted by path.
pub fn digest<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let mut files: Vec<_> = files.into_iter().collect();
    files.sort_unstable();
    let text: String = files
        .iter()
        .map(|(path, sha256)| format!("{sha256}  {path}\n"))
        .collect();
    hash::sha256_bytes(text.as_bytes())
}

/// `outputs_sha256` for a list of outputs.
pub fn outputs_digest(outputs: &[OutputRecord]) -> String {
    digest(
        outputs
            .iter()
            .map(|output| (output.path.as_str(), output.sha256.as_str())),
    )
}

/// The size of a regular file, reached without following a symlink. `rel`
/// must be a valid relative path.
pub(super) fn regular_file_size(folder: &Path, rel: &str) -> Result<u64, String> {
    let mut current = folder.to_path_buf();
    let mut components = rel.split('/').peekable();
    while let Some(component) = components.next() {
        current.push(component);
        let metadata = fs::symlink_metadata(&current).map_err(|err| match err.kind() {
            io::ErrorKind::NotFound => "is missing".to_owned(),
            _ => format!("can't be checked: {err}"),
        })?;
        if components.peek().is_none() {
            if metadata.file_type().is_file() {
                return Ok(metadata.len());
            }
            return Err("is not a regular file".to_owned());
        }
        if !metadata.file_type().is_dir() {
            return Err("is not inside a regular folder".to_owned());
        }
    }
    Err("has no path".to_owned())
}
