//! What a stage reads. A stage names its inputs before it runs, and can then
//! open only those: an input it forgot to name is an error, not an output
//! that is wrongly skipped later.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;

use anyhow::{Context as _, bail, ensure};

use super::manifest::{
    DatasetRecord, InputRecords, PathRecord, Root, StageManifest, UpstreamRecord, digest,
    regular_file_size,
};
use crate::{hash, relpath};

/// The folders a stage's paths are relative to. A root that a command doesn't
/// need is `None`, and using it is an error.
#[derive(Debug, Clone)]
pub struct Roots {
    /// `ADDRS_WORK_DIR`.
    pub work: PathBuf,
    /// The repository datagen is run from: see
    /// [`repository_root`](super::repository_root).
    pub repository: PathBuf,
    /// `ADDRS_RAW_DIR`.
    pub raw: Option<PathBuf>,
    /// `ADDRS_EVAL_DIR`.
    pub eval: Option<PathBuf>,
}

impl Roots {
    fn get(&self, root: Root) -> anyhow::Result<&Path> {
        match root {
            Root::Work => Ok(&self.work),
            Root::Repository => Ok(&self.repository),
            Root::Eval => self.eval.as_deref().context("ADDRS_EVAL_DIR is not set"),
        }
    }
}

/// An adopted dataset, after the checks of docs/spec/data-layout.md ("Checks
/// before a later stage reads a dataset").
#[derive(Debug, Clone)]
pub struct Dataset {
    /// `<pipeline>/<product>/<version>`.
    pub id: String,
    pub license: DatasetLicense,
    /// The adopted manifest's `file` entries.
    pub files: Vec<DatasetFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatasetLicense {
    /// One SPDX license expression for the whole dataset.
    Fixed(String),
    /// Each record has its own license.
    PerRecord,
}

#[derive(Debug, Clone)]
pub struct DatasetFile {
    /// Relative to `ADDRS_RAW_DIR`, as in the adopted manifest.
    pub path: String,
    pub sha256: String,
}

/// A file's bytes and the hash of exactly those bytes.
#[derive(Debug)]
struct Loaded {
    sha256: String,
    bytes: Vec<u8>,
}

#[derive(Debug)]
struct ByPath {
    sha256: String,
    path: PathBuf,
}

/// The inputs of one stage: named in [`Stage::inputs`](super::Stage::inputs),
/// read in [`Stage::run`](super::Stage::run).
#[derive(Debug)]
pub struct Inputs<'a> {
    roots: &'a Roots,
    datasets: BTreeMap<String, Dataset>,
    stages: BTreeMap<String, StageManifest>,
    files: BTreeMap<(Root, String), Loaded>,
    files_by_path: BTreeMap<(Root, String), ByPath>,
    folders: BTreeMap<(Root, String), BTreeMap<String, Loaded>>,
    values: BTreeMap<(Root, String), Loaded>,
}

/// Naming inputs.
impl<'a> Inputs<'a> {
    pub(super) fn new(roots: &'a Roots) -> Self {
        Self {
            roots,
            datasets: BTreeMap::new(),
            stages: BTreeMap::new(),
            files: BTreeMap::new(),
            files_by_path: BTreeMap::new(),
            folders: BTreeMap::new(),
            values: BTreeMap::new(),
        }
    }

    /// An adopted dataset. Its files are not hashed again; that was
    /// `datagen adopt`'s job.
    pub fn add_dataset(&mut self, dataset: Dataset) -> anyhow::Result<()> {
        check_path(&dataset.id)?;
        for file in &dataset.files {
            check_path(&file.path)?;
            ensure!(
                strip_folder(&file.path, &dataset.id).is_some(),
                "{} is not a file of dataset {}",
                file.path,
                dataset.id
            );
        }
        let id = dataset.id.clone();
        ensure!(
            self.datasets.insert(id.clone(), dataset).is_none(),
            "input dataset {id} is named twice"
        );
        Ok(())
    }

    /// The output folder of an earlier stage, called `stage`.
    pub fn add_stage(&mut self, folder: &str, stage: &str) -> anyhow::Result<()> {
        check_path(folder)?;
        let manifest = StageManifest::load(&relpath::join(&self.roots.work, folder))
            .map_err(|err| anyhow::anyhow!("can't read {folder}: {err}; run `{stage}` first"))?;
        ensure!(
            self.stages.insert(folder.to_owned(), manifest).is_none(),
            "input folder {folder} is named twice"
        );
        Ok(())
    }

    /// A file that is read into memory now: a config file. The stage gets
    /// the very bytes that were hashed, whatever happens to the file later.
    pub fn add_file(&mut self, root: Root, path: &str) -> anyhow::Result<()> {
        self.check_new(root, path)?;
        let loaded = load(&self.resolve(root, path)?, path)?;
        self.files.insert((root, path.to_owned()), loaded);
        Ok(())
    }

    /// A file the stage opens by path, because it is large or DuckDB reads
    /// it. It is hashed again after the stage, which fails if it changed.
    pub fn add_file_by_path(&mut self, root: Root, path: &str) -> anyhow::Result<()> {
        self.check_new(root, path)?;
        let full = self.resolve(root, path)?;
        regular_file_size(self.roots.get(root)?, path)
            .map_err(|reason| anyhow::anyhow!("input file {path} {reason}"))?;
        let sha256 = hash_file(&full)?;
        self.files_by_path
            .insert((root, path.to_owned()), ByPath { sha256, path: full });
        Ok(())
    }

    /// Every file in a folder, read into memory now. A symlink in it is an
    /// error.
    pub fn add_folder(&mut self, root: Root, path: &str) -> anyhow::Result<()> {
        self.check_new(root, path)?;
        let folder = self.resolve(root, path)?;
        let mut files = BTreeMap::new();
        for file in list_files(&folder)? {
            let loaded = load(&relpath::join(&folder, &file), &file)?;
            files.insert(file, loaded);
        }
        self.folders.insert((root, path.to_owned()), files);
        Ok(())
    }

    /// A file that counts by a hash of its parsed values, which `hash` works
    /// out from the file's bytes. Only for `configs/upstream-sources.toml`.
    pub fn add_values(
        &mut self,
        root: Root,
        path: &str,
        hash: impl FnOnce(&[u8]) -> anyhow::Result<String>,
    ) -> anyhow::Result<()> {
        self.check_new(root, path)?;
        let mut loaded = load(&self.resolve(root, path)?, path)?;
        loaded.sha256 = hash(&loaded.bytes).with_context(|| format!("can't hash {path}"))?;
        ensure!(
            hash::is_sha256_hex(&loaded.sha256),
            "the hash of the values of {path} is not a SHA-256"
        );
        self.values.insert((root, path.to_owned()), loaded);
        Ok(())
    }

    fn check_new(&self, root: Root, path: &str) -> anyhow::Result<()> {
        let key = (root, path.to_owned());
        ensure!(
            !self.files.contains_key(&key)
                && !self.files_by_path.contains_key(&key)
                && !self.folders.contains_key(&key)
                && !self.values.contains_key(&key),
            "input {root}:{path} is named twice"
        );
        Ok(())
    }

    fn resolve(&self, root: Root, path: &str) -> anyhow::Result<PathBuf> {
        check_path(path)?;
        Ok(relpath::join(self.roots.get(root)?, path))
    }
}

/// Reading inputs. Each of these fails for an input that was not named.
impl Inputs<'_> {
    /// A file of an adopted dataset, by its path relative to the dataset's
    /// folder.
    pub fn dataset_file(&self, id: &str, path: &str) -> anyhow::Result<PathBuf> {
        let full = format!("{id}/{path}");
        let dataset = self.dataset(id)?;
        ensure!(
            dataset.files.iter().any(|file| file.path == full),
            "dataset {id} has no file {path}"
        );
        Ok(relpath::join(self.raw()?, &full))
    }

    /// Every file of an adopted dataset, sorted by path relative to the
    /// dataset's folder.
    pub fn dataset_files(&self, id: &str) -> anyhow::Result<BTreeMap<String, PathBuf>> {
        let raw = self.raw()?;
        let files = self.dataset(id)?.files.iter();
        Ok(files
            .filter_map(|file| {
                let rel = strip_folder(&file.path, id)?;
                Some((rel.to_owned(), relpath::join(raw, &file.path)))
            })
            .collect())
    }

    /// The files of one table of an earlier stage, in order.
    pub fn stage_table(&self, folder: &str, table: &str) -> anyhow::Result<Vec<PathBuf>> {
        let base = relpath::join(&self.roots.work, folder);
        let files: Vec<_> = self
            .stage(folder)?
            .output
            .iter()
            .filter(|output| strip_folder(&output.path, table).is_some())
            .map(|output| relpath::join(&base, &output.path))
            .collect();
        ensure!(!files.is_empty(), "{folder} has no table {table}");
        Ok(files)
    }

    /// One file of an earlier stage's output.
    pub fn stage_file(&self, folder: &str, path: &str) -> anyhow::Result<PathBuf> {
        let manifest = self.stage(folder)?;
        ensure!(
            manifest.output.iter().any(|output| output.path == path),
            "{folder} has no file {path}"
        );
        Ok(relpath::join(
            &relpath::join(&self.roots.work, folder),
            path,
        ))
    }

    /// The bytes of a file named with [`add_file`](Self::add_file) or
    /// [`add_values`](Self::add_values).
    pub fn file(&self, root: Root, path: &str) -> anyhow::Result<&[u8]> {
        let key = (root, path.to_owned());
        let loaded = self.files.get(&key).or_else(|| self.values.get(&key));
        match loaded {
            Some(loaded) => Ok(&loaded.bytes),
            None => bail!("{root}:{path} is not an input file of this stage"),
        }
    }

    /// The path of a file named with
    /// [`add_file_by_path`](Self::add_file_by_path).
    pub fn file_path(&self, root: Root, path: &str) -> anyhow::Result<&Path> {
        match self.files_by_path.get(&(root, path.to_owned())) {
            Some(file) => Ok(&file.path),
            None => bail!("{root}:{path} is not an input this stage opens by path"),
        }
    }

    /// The files of a folder and their bytes, sorted by path.
    pub fn folder(
        &self,
        root: Root,
        path: &str,
    ) -> anyhow::Result<impl Iterator<Item = (&str, &[u8])>> {
        match self.folders.get(&(root, path.to_owned())) {
            Some(files) => Ok(files
                .iter()
                .map(|(path, loaded)| (path.as_str(), loaded.bytes.as_slice()))),
            None => bail!("{root}:{path} is not an input folder of this stage"),
        }
    }

    fn raw(&self) -> anyhow::Result<&Path> {
        let raw = self.roots.raw.as_deref();
        raw.context("ADDRS_RAW_DIR is not set")
    }

    fn dataset(&self, id: &str) -> anyhow::Result<&Dataset> {
        let dataset = self.datasets.get(id);
        dataset.with_context(|| format!("{id} is not an input dataset of this stage"))
    }

    fn stage(&self, folder: &str) -> anyhow::Result<&StageManifest> {
        let stage = self.stages.get(folder);
        stage.with_context(|| format!("{folder} is not an input folder of this stage"))
    }
}

impl Inputs<'_> {
    /// The `input` entries of `stage.toml`.
    pub(super) fn records(&self) -> InputRecords {
        let record = |(root, path): &(Root, String), sha256: String| PathRecord {
            root: *root,
            path: path.clone(),
            sha256,
        };
        let mut file: Vec<PathRecord> = self
            .files
            .iter()
            .map(|(key, file)| record(key, file.sha256.clone()))
            .chain(
                self.files_by_path
                    .iter()
                    .map(|(key, file)| record(key, file.sha256.clone())),
            )
            .collect();
        file.sort_by(|a, b| (a.root, &a.path).cmp(&(b.root, &b.path)));
        InputRecords {
            dataset: self
                .datasets
                .values()
                .map(|dataset| {
                    let files = dataset.files.iter();
                    let (license, per_record) = match &dataset.license {
                        DatasetLicense::Fixed(license) => (Some(license.clone()), None),
                        DatasetLicense::PerRecord => (None, Some(true)),
                    };
                    DatasetRecord {
                        id: dataset.id.clone(),
                        files_sha256: digest(
                            files.map(|file| (file.path.as_str(), file.sha256.as_str())),
                        ),
                        license,
                        per_record,
                    }
                })
                .collect(),
            stage: self
                .stages
                .iter()
                .map(|(folder, manifest)| UpstreamRecord {
                    folder: folder.clone(),
                    outputs_sha256: manifest.outputs_sha256.clone(),
                })
                .collect(),
            file,
            folder: self
                .folders
                .iter()
                .map(|(key, files)| {
                    let files = files.iter();
                    let sha256 =
                        digest(files.map(|(path, file)| (path.as_str(), file.sha256.as_str())));
                    record(key, sha256)
                })
                .collect(),
            values: self
                .values
                .iter()
                .map(|(key, file)| record(key, file.sha256.clone()))
                .collect(),
        }
    }

    /// Fails if a file the stage opened by path is no longer the one that
    /// was hashed.
    pub(super) fn check_unchanged(&self) -> anyhow::Result<()> {
        for ((root, path), file) in &self.files_by_path {
            ensure!(
                hash_file(&file.path)? == file.sha256,
                "{root}:{path} changed while the stage was running; run it again"
            );
        }
        Ok(())
    }
}

/// `path` without the folder in front of it, if it is inside that folder.
fn strip_folder<'p>(path: &'p str, folder: &str) -> Option<&'p str> {
    path.strip_prefix(folder)?.strip_prefix('/')
}

pub(super) fn check_path(path: &str) -> anyhow::Result<()> {
    relpath::validate(path).map_err(|reason| anyhow::anyhow!("path {path:?} {reason}"))
}

fn load(full: &Path, path: &str) -> anyhow::Result<Loaded> {
    let bytes = fs::read(full).with_context(|| format!("can't read input file {path}"))?;
    Ok(Loaded {
        sha256: hash::sha256_bytes(&bytes),
        bytes,
    })
}

fn hash_file(path: &Path) -> anyhow::Result<String> {
    File::open(path)
        .and_then(|mut file| hash::sha256_open(&mut file, &AtomicU64::new(0)))
        .map(|hashed| hashed.sha256)
        .with_context(|| format!("can't read {}", path.display()))
}

/// Every file below a folder, by path relative to it, sorted by bytes.
/// Anything that is neither a folder nor a regular file is an error.
pub(super) fn list_files(folder: &Path) -> anyhow::Result<Vec<String>> {
    fn walk(folder: &Path, prefix: &str, files: &mut Vec<String>) -> anyhow::Result<()> {
        let shown = folder.display();
        let entries = fs::read_dir(folder).with_context(|| format!("can't list {shown}"))?;
        for entry in entries {
            let entry = entry.with_context(|| format!("can't list {shown}"))?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                bail!("{} has a name that isn't UTF-8", entry.path().display());
            };
            let path = format!("{prefix}{name}");
            check_path(&path)?;
            // Does not follow symlinks.
            let kind = entry
                .file_type()
                .with_context(|| format!("can't check {}", entry.path().display()))?;
            if kind.is_dir() {
                walk(&entry.path(), &format!("{path}/"), files)?;
            } else if kind.is_file() {
                files.push(path);
            } else {
                bail!("{} is not a regular file", entry.path().display());
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(folder, "", &mut files)?;
    files.sort_unstable();
    Ok(files)
}
