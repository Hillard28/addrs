//! The runner every stage after `datagen adopt` goes through: it skips a
//! stage whose inputs haven't changed, puts its output folder in place in one
//! step, and writes its `stage.toml`. Contract: docs/spec/manifest.md, "Stage
//! outputs".

mod commit;
mod folder;
mod inputs;
mod manifest;
mod progress;
pub mod testing;

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context as _, bail, ensure};
use rayon::prelude::*;

pub use commit::{Commit, repository_root};
use folder::{Paths, Staging};
pub use inputs::{Dataset, DatasetFile, DatasetLicense, Inputs, Roots};
pub use manifest::{
    DatasetRecord, FILE_NAME, InputRecords, OutputRecord, PathRecord, Root, Seed, StageManifest,
    Unusable, UpstreamRecord, digest,
};
pub use progress::{CompletedStage, Progress, RunSettings};

use crate::adopt::human_bytes;
use crate::parquet_table::{Table, TableWriter};
use crate::{hash, relpath};

/// Held while a `datagen` works in a work folder.
const LOCK_FILE: &str = ".datagen.lock";

/// One stage: what it is, what it reads and how it writes its output.
pub trait Stage {
    /// Its name, for example `ingest geonames/postal_codes`.
    fn name(&self) -> String;

    /// Its output folder, relative to `ADDRS_WORK_DIR`, written with `/`.
    fn folder(&self) -> String;

    /// Raised by hand whenever the stage writes something else for the same
    /// inputs, whichever crate the change is in ("Stage revisions").
    fn revision(&self) -> u32;

    /// The seed of each kind of randomness the stage uses.
    fn seeds(&self) -> BTreeMap<String, Seed> {
        BTreeMap::new()
    }

    /// Every setting that can change the output and isn't in an input file.
    fn parameters(&self) -> toml::Table {
        toml::Table::new()
    }

    /// Names everything the stage reads. Runs on every start, before the
    /// check that may skip the stage.
    fn inputs(&self, inputs: &mut Inputs<'_>) -> anyhow::Result<()>;

    /// Reads the inputs and writes the output. Every path must come from
    /// `inputs`, also those given to DuckDB.
    fn run(&self, inputs: &Inputs<'_>, output: &Output<'_>) -> anyhow::Result<()>;
}

/// Where a running stage writes.
#[derive(Debug)]
pub struct Output<'a> {
    folder: &'a Path,
    unfinished_tables: Arc<AtomicUsize>,
}

impl Output<'_> {
    /// Starts a Parquet table in a folder of its own. The stage fails if it
    /// doesn't [finish](TableWriter::finish) the table.
    pub fn table(&self, table: Table) -> anyhow::Result<TableWriter> {
        inputs::check_path(&table.name)?;
        Ok(TableWriter::create(self.folder, table)?.count_in(&self.unfinished_tables))
    }

    /// Writes a small file, such as a report.
    pub fn file(&self, path: &str, contents: &[u8]) -> anyhow::Result<()> {
        inputs::check_path(path)?;
        let full = relpath::join(self.folder, path);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("can't create {}", parent.display()))?;
        }
        File::create_new(&full)
            .and_then(|mut file| io::Write::write_all(&mut file, contents))
            .with_context(|| format!("can't write {}", full.display()))
    }
}

/// The flags of every command that runs a stage.
#[derive(Debug, Clone, clap::Args)]
pub struct StageArgs {
    /// Intermediate Parquet, DuckDB spill, training shards and adopted-source
    /// manifests.
    #[arg(long, env = "ADDRS_WORK_DIR", value_name = "DIR")]
    pub work_dir: PathBuf,

    /// Run even if nothing changed since the output was written.
    #[arg(long)]
    pub force: bool,
}

/// Runs stages in one work folder, which it keeps locked.
#[derive(Debug)]
pub struct Runner {
    roots: Roots,
    force: bool,
    commit: Commit,
    clean_run: Option<Progress>,
    /// Unlocked when dropped, or by the operating system if the process dies.
    _lock: File,
}

impl Runner {
    /// Locks the work folder. An error if another `datagen` is working in it.
    pub fn open(roots: Roots, force: bool) -> anyhow::Result<Self> {
        ensure!(
            roots.work.is_dir(),
            "ADDRS_WORK_DIR ({}) is not a folder; create it first",
            roots.work.display()
        );
        let path = roots.work.join(LOCK_FILE);
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .with_context(|| format!("can't open {}", path.display()))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => bail!(
                "another datagen is working in {}; wait for it to finish",
                roots.work.display()
            ),
            Err(TryLockError::Error(err)) => {
                return Err(err).with_context(|| format!("can't lock {}", path.display()));
            }
        }
        let commit = Commit::of(&roots.repository)?;
        Ok(Self {
            roots,
            force,
            commit,
            clean_run: None,
            _lock: lock,
        })
    }

    pub fn commit(&self) -> &Commit {
        &self.commit
    }

    /// Starts a clean run: every stage that completes from now on is added to
    /// `runs/progress.toml`, so that the run can be resumed. Returns false if
    /// it can't be, because the working tree has uncommitted changes. Needs
    /// `--force`.
    pub fn start_clean_run(&mut self, settings: RunSettings) -> anyhow::Result<bool> {
        ensure!(self.force, "only a run with --force records its progress");
        Progress::delete(&self.roots.work)?;
        self.clean_run = None;
        if let (Some(commit), false) = (&self.commit.id, self.commit.dirty) {
            let progress = Progress::new(commit.clone(), settings);
            progress.save(&self.roots.work)?;
            self.clean_run = Some(progress);
        }
        Ok(self.clean_run.is_some())
    }

    /// Ends a clean run, once every `run.toml` is written.
    pub fn finish_clean_run(&mut self) -> anyhow::Result<()> {
        self.clean_run = None;
        Progress::delete(&self.roots.work)
    }

    /// Runs a stage, or skips it if nothing changed.
    pub fn run(&mut self, stage: &dyn Stage) -> anyhow::Result<StageReport> {
        let name = stage.name();
        self.run_stage(stage)
            .with_context(|| format!("stage `{name}` failed"))
    }

    fn run_stage(&mut self, stage: &dyn Stage) -> anyhow::Result<StageReport> {
        let start = Instant::now();
        let folder = stage.folder();
        inputs::check_path(&folder)?;
        let paths = Paths::new(&self.roots.work, &folder)?;
        paths.remove_leftovers()?;

        let mut inputs = Inputs::new(&self.roots);
        stage.inputs(&mut inputs)?;
        let mut manifest = StageManifest {
            format: manifest::FORMAT,
            stage: stage.name(),
            folder: folder.clone(),
            revision: stage.revision(),
            tool: format!("datagen {}", env!("CARGO_PKG_VERSION")),
            commit: self.commit.id.clone(),
            dirty: self.commit.dirty,
            outputs_sha256: String::new(),
            seeds: stage.seeds(),
            parameters: stage.parameters(),
            input: inputs.records(),
            output: Vec::new(),
        };

        let mut reasons = match StageManifest::load(&paths.output) {
            Ok(earlier) => {
                let reasons = earlier.differences(&manifest);
                if reasons.is_empty() && !self.force {
                    return Ok(StageReport::new(&earlier, Outcome::Skipped, start));
                }
                reasons
            }
            Err(Unusable::NoManifest) => vec!["there is no earlier output".to_owned()],
            Err(err) => vec![format!("the earlier output can't be used: {err}")],
        };
        if self.force {
            reasons.insert(0, "--force".to_owned());
        }

        // What an earlier run recorded would no longer all come from it.
        if self.clean_run.is_none() {
            Progress::delete(&self.roots.work)?;
        }
        let (staging, warning) = Staging::create(paths)?;
        let output = Output {
            folder: staging.path(),
            unfinished_tables: Arc::default(),
        };
        stage.run(&inputs, &output)?;
        ensure!(
            output.unfinished_tables.load(Ordering::Relaxed) == 0,
            "the stage did not finish every table it started"
        );
        inputs.check_unchanged()?;
        manifest.output = staging.flush()?;
        manifest.outputs_sha256 = manifest::outputs_digest(&manifest.output);
        let (text, leftover) = staging.publish(&manifest)?;

        if let Some(progress) = &mut self.clean_run {
            progress.stage.push(CompletedStage {
                folder,
                stage_sha256: hash::sha256_bytes(text.as_bytes()),
            });
            progress.save(&self.roots.work)?;
        }
        let mut report = StageReport::new(&manifest, Outcome::Ran { reasons }, start);
        report.warnings.extend(warning);
        report.warnings.extend(leftover);
        Ok(report)
    }

    /// Hashes a stage's outputs again in full and compares them with its
    /// `stage.toml`: rule 3 of resuming a clean run. Returns what is wrong.
    pub fn verify_outputs(&self, folder: &str) -> anyhow::Result<Vec<String>> {
        inputs::check_path(folder)?;
        let folder = relpath::join(&self.roots.work, folder);
        let manifest = match StageManifest::load(&folder) {
            Ok(manifest) => manifest,
            Err(err) => return Ok(vec![err.to_string()]),
        };
        let problems = manifest.output.par_iter().filter_map(|output| {
            let hashed = File::open(relpath::join(&folder, &output.path))
                .and_then(|mut file| hash::sha256_open(&mut file, &AtomicU64::new(0)));
            match hashed {
                Ok(hashed) if hashed.sha256 == output.sha256 => None,
                Ok(_) => Some(format!("{} has other contents", output.path)),
                Err(err) => Some(format!("{} can't be read: {err}", output.path)),
            }
        });
        Ok(problems.collect())
    }
}

/// What happened to a stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Skipped,
    /// Ran, and why it was not skipped.
    Ran {
        reasons: Vec<String>,
    },
}

/// The printed report of one stage. Times are here and never in the output.
#[derive(Debug)]
pub struct StageReport {
    pub stage: String,
    pub folder: String,
    pub outcome: Outcome,
    pub files: usize,
    pub bytes: u64,
    /// Rows of each table.
    pub tables: BTreeMap<String, u64>,
    pub elapsed: Duration,
    pub warnings: Vec<String>,
}

impl StageReport {
    fn new(manifest: &StageManifest, outcome: Outcome, start: Instant) -> Self {
        let mut tables = BTreeMap::new();
        for output in &manifest.output {
            if let Some(rows) = output.rows {
                let table = output.path.rsplit_once('/').map_or("", |(table, _)| table);
                *tables.entry(table.to_owned()).or_default() += rows;
            }
        }
        Self {
            stage: manifest.stage.clone(),
            folder: manifest.folder.clone(),
            outcome,
            files: manifest.output.len(),
            bytes: manifest.output.iter().map(|output| output.size).sum(),
            tables,
            elapsed: start.elapsed(),
            warnings: Vec::new(),
        }
    }

    pub fn rows(&self) -> u64 {
        self.tables.values().sum()
    }
}

impl fmt::Display for StageReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.outcome {
            Outcome::Skipped => "skipped, nothing changed",
            Outcome::Ran { .. } => "ran",
        };
        writeln!(f, "{}: {what}", self.stage)?;
        if let Outcome::Ran { reasons } = &self.outcome {
            for reason in reasons {
                writeln!(f, "  because: {reason}")?;
            }
        }
        writeln!(
            f,
            "  {}: {} files, {}, {} rows, {:.1} s",
            self.folder,
            self.files,
            human_bytes(self.bytes),
            self.rows(),
            self.elapsed.as_secs_f64()
        )?;
        for (table, rows) in &self.tables {
            writeln!(f, "  {table}: {rows} rows")?;
        }
        for warning in &self.warnings {
            writeln!(f, "  warning: {warning}")?;
        }
        Ok(())
    }
}
