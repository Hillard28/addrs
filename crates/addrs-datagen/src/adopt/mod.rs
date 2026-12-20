//! `datagen adopt`: check raw datasets that the Python pipeline (or
//! `datagen fetch`) downloaded, and register them under `ADDRS_WORK_DIR`.
//! Contract: docs/spec/data-layout.md and docs/spec/manifest.md.
//!
//! Each dataset goes through two phases. **Prepare** reads the raw manifest
//! and runs every check that needs no file contents (format, location,
//! paths, totals, registry entry, each file's type and size, the scan for
//! unlisted files). Only a dataset that passes all of them is **hashed**:
//! its files are read in parallel, largest first. A dataset that passes
//! both gets its `manifest.toml`; one that fails writes nothing.

mod hash;
mod output;
mod paths;
mod problem;
mod raw;
mod registry;

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context as _, bail};
use rayon::prelude::*;

pub use problem::{Problem, Warning};
use raw::RawManifest;
use registry::{Entry, Registry};

/// What to adopt and where.
#[derive(Debug, Clone)]
pub struct Options {
    /// `ADDRS_RAW_DIR`.
    pub raw_dir: PathBuf,
    /// `ADDRS_WORK_DIR`.
    pub work_dir: PathBuf,
    /// The source registry, `configs/sources.toml`.
    pub sources: PathBuf,
    /// Raw `_manifest.json` files to adopt. A relative path is taken
    /// relative to `raw_dir`.
    pub manifests: Vec<PathBuf>,
    /// Hashing threads; `None` uses one per CPU thread.
    pub threads: Option<usize>,
    /// Print hashing progress to stderr every few seconds.
    pub progress: bool,
}

/// The outcome of one run.
#[derive(Debug)]
pub struct Report {
    pub datasets: Vec<DatasetReport>,
    pub elapsed: Duration,
}

/// The outcome for one dataset.
#[derive(Debug)]
pub struct DatasetReport {
    /// The raw manifest as given on the command line.
    pub manifest: PathBuf,
    /// `pipeline/product/version`, once the manifest could be read.
    pub dir: Option<String>,
    /// Empty if the dataset was adopted.
    pub problems: Vec<Problem>,
    pub warnings: Vec<Warning>,
    pub files: usize,
    pub bytes: u64,
    /// Files whose hash was read and matched.
    pub verified: usize,
    /// Time spent hashing this dataset.
    pub elapsed: Duration,
    /// The `manifest.toml` written, if adopted.
    pub output: Option<PathBuf>,
}

impl DatasetReport {
    pub fn adopted(&self) -> bool {
        self.problems.is_empty() && self.output.is_some()
    }
}

impl Report {
    pub fn failed(&self) -> usize {
        self.datasets.iter().filter(|d| !d.adopted()).count()
    }
}

/// A dataset that passed every check that needs no file contents.
struct Prepared {
    manifest: RawManifest,
    /// The version folder, canonical.
    folder: PathBuf,
    /// The version folder relative to `ADDRS_RAW_DIR`.
    dir: String,
    manifest_sha256: String,
    entry: Entry,
    /// Metadata of each listed file from the symlink-free check, in
    /// `manifest.files` order.
    checked: Vec<fs::Metadata>,
}

/// Adopts every dataset in `options.manifests`. Returns an error only when
/// nothing can be adopted at all (a missing root, an invalid registry);
/// per-dataset failures are in the report.
pub fn run(options: &Options) -> anyhow::Result<Report> {
    let start = Instant::now();
    let raw_dir = fs::canonicalize(&options.raw_dir).with_context(|| {
        format!(
            "ADDRS_RAW_DIR ({}) can't be opened; is the drive mounted?",
            options.raw_dir.display()
        )
    })?;
    if !options.work_dir.is_dir() {
        bail!(
            "ADDRS_WORK_DIR ({}) is not a folder; create it first",
            options.work_dir.display()
        );
    }
    let registry = Registry::load(&options.sources)?;
    let mut pool = rayon::ThreadPoolBuilder::new();
    if let Some(threads) = options.threads {
        pool = pool.num_threads(threads);
    }
    let pool = pool.build().context("can't start hashing threads")?;

    let mut seen = HashSet::new();
    let mut datasets = Vec::with_capacity(options.manifests.len());
    for given in &options.manifests {
        // Relative paths name a dataset under ADDRS_RAW_DIR, so the root
        // comes from the flag, environment or .env, never the command line.
        let manifest_path = &options.raw_dir.join(given);
        let mut report = DatasetReport {
            manifest: manifest_path.clone(),
            dir: None,
            problems: Vec::new(),
            warnings: Vec::new(),
            files: 0,
            bytes: 0,
            verified: 0,
            elapsed: Duration::ZERO,
            output: None,
        };
        let prepared = prepare(manifest_path, &raw_dir, &registry, &mut report);
        let prepared = match prepared {
            Some(p) if !seen.insert(p.dir.clone()) => {
                report.problems.push(Problem::GivenTwice { dir: p.dir });
                None
            }
            other => other,
        };
        if let Some(prepared) = prepared {
            let hash_start = Instant::now();
            pool.install(|| hash_dataset(&prepared, options.progress, &mut report));
            report.elapsed = hash_start.elapsed();
            if report.problems.is_empty() {
                write_output(&prepared, &options.work_dir, &mut report);
            }
        }
        datasets.push(report);
    }
    Ok(Report {
        datasets,
        elapsed: start.elapsed(),
    })
}

/// Runs every check that needs no file contents. Problems and warnings go
/// into `report`; returns the dataset only if there were no problems.
fn prepare(
    manifest_path: &Path,
    raw_dir: &Path,
    registry: &Registry,
    report: &mut DatasetReport,
) -> Option<Prepared> {
    let problems = &mut report.problems;

    // The manifest itself: a regular file named _manifest.json.
    match fs::symlink_metadata(manifest_path) {
        Ok(meta) if meta.file_type().is_file() => {}
        Ok(_) => {
            problems.push(Problem::ManifestNotRegular {
                path: manifest_path.to_owned(),
            });
            return None;
        }
        Err(err) => {
            problems.push(Problem::ManifestRead {
                path: manifest_path.to_owned(),
                message: err.to_string(),
            });
            return None;
        }
    }
    if manifest_path.file_name().and_then(|n| n.to_str()) != Some("_manifest.json") {
        problems.push(Problem::ManifestName {
            path: manifest_path.to_owned(),
        });
        return None;
    }
    let bytes = match fs::read(manifest_path) {
        Ok(bytes) => bytes,
        Err(err) => {
            problems.push(Problem::ManifestRead {
                path: manifest_path.to_owned(),
                message: err.to_string(),
            });
            return None;
        }
    };
    let manifest_sha256 = hash::sha256_bytes(&bytes);
    let manifest = match raw::parse(&bytes) {
        Ok(manifest) => manifest,
        Err(problem) => {
            problems.push(problem);
            return None;
        }
    };
    let expected_dir = manifest.dir();
    report.dir = Some(expected_dir.clone());
    report.files = manifest.files.len();
    report.bytes = manifest
        .files
        .iter()
        .map(|f| f.size)
        .fold(0, u64::saturating_add);

    // Location: the folder's path under ADDRS_RAW_DIR matches the fields.
    let folder = match manifest_path.parent().map(fs::canonicalize) {
        Some(Ok(folder)) => folder,
        Some(Err(err)) => {
            problems.push(Problem::ManifestRead {
                path: manifest_path.to_owned(),
                message: err.to_string(),
            });
            return None;
        }
        None => {
            problems.push(Problem::OutsideRawDir {
                raw_dir: raw_dir.to_owned(),
            });
            return None;
        }
    };
    match folder.strip_prefix(raw_dir) {
        Ok(rel) => {
            let found = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            // Byte comparison; a non-UTF-8 folder name never matches.
            if rel.to_str().is_none() || found != expected_dir {
                problems.push(Problem::LocationMismatch {
                    found,
                    expected: expected_dir.clone(),
                });
            }
        }
        Err(_) => problems.push(Problem::OutsideRawDir {
            raw_dir: raw_dir.to_owned(),
        }),
    }

    problems.extend(raw::check(&manifest));

    let entry = registry
        .find(&manifest.pipeline, &manifest.product)
        .cloned();
    match &entry {
        None => problems.push(Problem::NoRegistryEntry {
            pipeline: manifest.pipeline.clone(),
            product: manifest.product.clone(),
        }),
        Some(entry) => {
            let listed: HashSet<&str> = manifest.files.iter().map(|f| f.path.as_str()).collect();
            for notice in &entry.notice {
                for file in &notice.files {
                    if !listed.contains(file.as_str()) {
                        problems.push(Problem::NoticeFileNotInDataset { path: file.clone() });
                    }
                }
            }
        }
    }

    // Walk the folder first: it names every file exactly as stored.
    let listed: HashSet<&str> = manifest.files.iter().map(|f| f.path.as_str()).collect();
    let scan = paths::scan(&folder, &listed);

    // Each listed file: type and size, without following symlinks, under
    // its exact name. Only paths that passed the path rules are touched.
    let mut checked = Vec::with_capacity(manifest.files.len());
    for file in &manifest.files {
        if paths::validate(&file.path).is_err() {
            continue;
        }
        match paths::check_listed(&folder, &file.path) {
            // Opened under a name that isn't stored byte for byte (a
            // normalization- or case-insensitive file system).
            Ok(_) if !scan.files.contains(&file.path) => problems.push(Problem::Missing {
                path: file.path.clone(),
            }),
            Ok(meta) if meta.len() != file.size => problems.push(Problem::SizeMismatch {
                path: file.path.clone(),
                expected: file.size,
                actual: meta.len(),
            }),
            Ok(meta) => checked.push(meta),
            Err(problem) => problems.push(problem),
        }
    }
    report.warnings = scan.warnings;

    if !report.problems.is_empty() {
        return None;
    }
    Some(Prepared {
        dir: expected_dir,
        manifest,
        folder,
        manifest_sha256,
        entry: entry?,
        checked,
    })
}

/// Hashes every file of a prepared dataset on the current thread pool,
/// largest first, and records mismatches in `report`.
fn hash_dataset(prepared: &Prepared, progress: bool, report: &mut DatasetReport) {
    let mut order: Vec<usize> = (0..prepared.manifest.files.len()).collect();
    order.sort_by(|&a, &b| {
        let (fa, fb) = (&prepared.manifest.files[a], &prepared.manifest.files[b]);
        fb.size.cmp(&fa.size).then_with(|| fa.path.cmp(&fb.path))
    });
    let done = AtomicU64::new(0);
    let stop = AtomicBool::new(false);
    let total = report.bytes;
    let name = prepared.dir.as_str();

    let results: Vec<Result<(), Problem>> = std::thread::scope(|scope| {
        if progress {
            scope.spawn(|| show_progress(name, total, &done, &stop));
        }
        let results = order
            .par_iter()
            .map(|&i| {
                let file = &prepared.manifest.files[i];
                let path = folder_join(&prepared.folder, &file.path);
                let hashed = hash::sha256_file(&path, &prepared.checked[i], &done).map_err(
                    |err| match err {
                        hash::HashError::Io(err) => Problem::Io {
                            path: file.path.clone(),
                            message: err.to_string(),
                        },
                        hash::HashError::Replaced => Problem::Changed {
                            path: file.path.clone(),
                        },
                    },
                )?;
                if hashed.bytes != file.size {
                    return Err(Problem::Changed {
                        path: file.path.clone(),
                    });
                }
                let expected = file.sha256.as_deref().unwrap_or_default();
                if hashed.sha256 != expected {
                    return Err(Problem::HashMismatch {
                        path: file.path.clone(),
                        expected: expected.to_owned(),
                        actual: hashed.sha256,
                    });
                }
                Ok(())
            })
            .collect();
        stop.store(true, Ordering::Relaxed);
        results
    });

    for result in results {
        match result {
            Ok(()) => report.verified += 1,
            Err(problem) => report.problems.push(problem),
        }
    }
}

fn write_output(prepared: &Prepared, work_dir: &Path, report: &mut DatasetReport) {
    let path = folder_join(&work_dir.join("sources"), &prepared.dir).join(output::FILE_NAME);
    let rendered = output::render(
        &prepared.manifest,
        &prepared.dir,
        &prepared.manifest_sha256,
        &prepared.entry,
    );
    let result = rendered
        .map_err(|message| Problem::Write {
            path: path.clone(),
            message,
        })
        .and_then(|text| {
            output::write_atomic(&path, &text).map_err(|err| Problem::Write {
                path: path.clone(),
                message: err.to_string(),
            })
        });
    match result {
        Ok(()) => report.output = Some(path),
        Err(problem) => report.problems.push(problem),
    }
}

/// Joins a `/`-separated relative path onto a folder, one component at a
/// time, so the platform's own separator is used.
fn folder_join(folder: &Path, rel: &str) -> PathBuf {
    let mut path = folder.to_path_buf();
    path.extend(rel.split('/'));
    path
}

fn show_progress(name: &str, total: u64, done: &AtomicU64, stop: &AtomicBool) {
    const EVERY: Duration = Duration::from_secs(5);
    const TICK: Duration = Duration::from_millis(100);
    let start = Instant::now();
    let mut next = EVERY;
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(TICK);
        let elapsed = start.elapsed();
        if elapsed >= next {
            next += EVERY;
            let bytes = done.load(Ordering::Relaxed);
            let _ = writeln!(
                io::stderr(),
                "  {name}: {} of {} hashed, {}",
                human_bytes(bytes),
                human_bytes(total),
                human_rate(bytes, elapsed)
            );
        }
    }
}

/// Bytes in decimal units, as eltr's CATALOG.md writes them.
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "kB", "MB", "GB", "TB", "PB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn human_rate(bytes: u64, elapsed: Duration) -> String {
    let secs = elapsed.as_secs_f64();
    if secs <= 0.0 {
        return "-".to_owned();
    }
    // Display only: precision loss doesn't matter, and the value is finite
    // and non-negative, so the cast back saturates at worst.
    let per_sec = (bytes as f64 / secs) as u64;
    format!("{}/s", human_bytes(per_sec))
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let adopted = self.datasets.len() - self.failed();
        writeln!(
            f,
            "datagen adopt: {} dataset(s), {adopted} adopted, {} failed",
            self.datasets.len(),
            self.failed()
        )?;
        for d in &self.datasets {
            writeln!(f)?;
            let name = d
                .dir
                .clone()
                .unwrap_or_else(|| d.manifest.display().to_string());
            let status = if d.adopted() { "adopted" } else { "FAILED" };
            writeln!(f, "{name}: {status}")?;
            writeln!(f, "  manifest: {}", d.manifest.display())?;
            writeln!(
                f,
                "  {} files, {}, {} hashes verified, {} warning(s), {:.1} s, {}",
                d.files,
                human_bytes(d.bytes),
                d.verified,
                d.warnings.len(),
                d.elapsed.as_secs_f64(),
                human_rate(if d.verified > 0 { d.bytes } else { 0 }, d.elapsed),
            )?;
            for problem in &d.problems {
                writeln!(f, "  error: {problem}")?;
            }
            for warning in &d.warnings {
                writeln!(f, "  warning: {warning}")?;
            }
            if let Some(output) = &d.output {
                writeln!(f, "  wrote {}", output.display())?;
            }
        }
        let files: usize = self.datasets.iter().map(|d| d.files).sum();
        let verified: usize = self.datasets.iter().map(|d| d.verified).sum();
        let warnings: usize = self.datasets.iter().map(|d| d.warnings.len()).sum();
        let bytes: u64 = self
            .datasets
            .iter()
            .filter(|d| d.verified > 0)
            .map(|d| d.bytes)
            .sum();
        let hashing: Duration = self.datasets.iter().map(|d| d.elapsed).sum();
        writeln!(f)?;
        writeln!(
            f,
            "total: {files} files, {} hashed, {verified} hashes verified, {warnings} warning(s), {:.1} s ({} while hashing)",
            human_bytes(bytes),
            self.elapsed.as_secs_f64(),
            human_rate(bytes, hashing),
        )
    }
}

#[cfg(test)]
mod tests;
