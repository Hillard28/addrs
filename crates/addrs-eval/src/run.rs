//! `addrs-eval run`: scores libpostal models on one test set version and
//! writes the report into an output folder.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail, ensure};

use crate::align::align;
use crate::eval_manifest::EvalManifest;
use crate::libpostal::protocol::{Outcome, WorkerOutput};
use crate::libpostal::runner::Worker;
use crate::libpostal::{PARSER_DIR, check_data_dir};
use crate::report::{
    self, Accuracy, Alignment, EXAMPLES, Failures, FileVersion, Load, ModelReport, Report, Size,
    Speed, TestSetInfo, UNPLACED_LIMIT,
};
use crate::score::{Prediction, score_set};
use crate::testset::{RECORDS_FILE, Record, SET_RECORD_FILE, SetRecord, read_records};

#[derive(Debug, Clone)]
pub struct Options {
    /// `$ADDRS_EVAL_DIR`, holding `manifest.toml` and the models.
    pub eval_dir: PathBuf,
    /// The test set version folder (`.../test-sets/<id>/<version>/`).
    pub set_dir: PathBuf,
    /// Model set IDs in the eval manifest.
    pub models: Vec<String>,
    /// Where the Markdown and JSON reports are written.
    pub out_dir: PathBuf,
}

/// What a run wrote.
#[derive(Debug, Clone)]
pub struct Summary {
    pub markdown: PathBuf,
    pub json: PathBuf,
    /// Models with more than [`UNPLACED_LIMIT`] of records holding a part
    /// that could not be placed.
    pub over_limit: Vec<String>,
}

pub fn run(opts: &Options, worker: &impl Worker) -> anyhow::Result<Summary> {
    ensure!(!opts.models.is_empty(), "no model to evaluate");
    let set_record = SetRecord::load(&opts.set_dir.join(SET_RECORD_FILE))?;
    let records_path = opts.set_dir.join(RECORDS_FILE);
    let records = read_records(&records_path)?;
    check_set(&set_record, &records)?;
    let manifest = EvalManifest::load(&opts.eval_dir)?;

    let mut models = Vec::new();
    for id in &opts.models {
        let set = manifest.set(id)?;
        let data_dir = set.path(&opts.eval_dir);
        check_data_dir(&data_dir)?;
        eprintln!("{id}: loading (first run)");
        let first = worker.run(&data_dir, None)?;
        eprintln!("{id}: loading again and parsing {} records", records.len());
        let second = worker.run(&data_dir, Some(&records_path))?;
        let mut model = score_model(&records, &second).with_context(|| format!("model `{id}`"))?;
        model.id.clone_from(&set.id);
        model.name.clone_from(&set.name);
        model.version.clone_from(&set.version);
        model.license.clone_from(&set.license);
        model.files = set
            .files
            .iter()
            .map(|f| FileVersion {
                name: f.name.clone(),
                version: f.version.clone(),
            })
            .collect();
        model.size = Size {
            data_dir_bytes: dir_size(&data_dir)?,
            parser_dir_bytes: dir_size(&data_dir.join(PARSER_DIR))?,
        };
        model.load = Load {
            first_run_seconds: first.load_nanos as f64 / 1e9,
            warm_seconds: second.load_nanos as f64 / 1e9,
        };
        models.push(model);
    }

    let report = Report {
        format: report::FORMAT,
        tool: format!("addrs-eval {}", env!("CARGO_PKG_VERSION")),
        test_set: TestSetInfo {
            id: set_record.id.clone(),
            version: set_record.version,
            label_set: set_record.label_set,
            license: set_record.input.license.clone(),
            records: records.len() as u64,
            excluded: set_record
                .counts
                .excluded
                .iter()
                .map(|(reason, n)| (reason.as_str().to_owned(), n))
                .collect(),
            tie_filled: set_record.counts.tie_filled,
        },
        libpostal: manifest.libpostal.as_ref().map(|l| l.description.clone()),
        models,
    };
    write_report(&report, &opts.out_dir)
}

/// The set's files agree with each other.
fn check_set(set_record: &SetRecord, records: &[Record]) -> anyhow::Result<()> {
    ensure!(
        records.len() as u64 == set_record.counts.written,
        "{RECORDS_FILE} has {} records, but {SET_RECORD_FILE} says {} were written",
        records.len(),
        set_record.counts.written
    );
    if let Some(r) = records
        .iter()
        .find(|r| r.set_id != set_record.id || r.set_version != set_record.version)
    {
        bail!(
            "record {} belongs to {} version {}, not {} version {}",
            r.record_id,
            r.set_id,
            r.set_version,
            set_record.id,
            set_record.version
        );
    }
    Ok(())
}

/// Scores one worker's output: everything in the model's report except
/// its identity, size and load times, which the caller fills in.
pub fn score_model(records: &[Record], output: &WorkerOutput) -> anyhow::Result<ModelReport> {
    ensure!(
        output.results.len() == records.len(),
        "the worker returned {} results for {} records",
        output.results.len(),
        records.len()
    );
    let mut predictions = Vec::with_capacity(records.len());
    let mut nanos = Vec::with_capacity(records.len());
    let mut unplaced_ids = Vec::new();
    let mut components_unplaced = 0;
    let mut failed_ids = Vec::new();
    for (record, result) in records.iter().zip(&output.results) {
        ensure!(
            record.record_id == result.record_id,
            "the worker returned record {} where {} was expected",
            result.record_id,
            record.record_id
        );
        let prediction = match &result.outcome {
            Outcome::Parsed {
                nanos: n,
                components,
            } => {
                nanos.push(*n);
                let aligned = align(&record.raw, components);
                if !aligned.unplaced.is_empty() {
                    unplaced_ids.push(record.record_id.clone());
                    components_unplaced += aligned.unplaced.len() as u64;
                }
                Prediction {
                    spans: aligned.spans,
                    unplaced: aligned.unplaced,
                    failed: false,
                }
            }
            Outcome::Failed { .. } => {
                failed_ids.push(record.record_id.clone());
                Prediction {
                    failed: true,
                    ..Prediction::default()
                }
            }
        };
        predictions.push(prediction);
    }
    let scores = score_set(records, &predictions);
    let share = (!records.is_empty()).then_some(unplaced_ids.len() as f64 / records.len() as f64);
    Ok(ModelReport {
        id: String::new(),
        name: String::new(),
        version: String::new(),
        license: String::new(),
        files: Vec::new(),
        size: Size {
            data_dir_bytes: 0,
            parser_dir_bytes: 0,
        },
        load: Load {
            first_run_seconds: 0.0,
            warm_seconds: output.load_nanos as f64 / 1e9,
        },
        speed: Speed::from_nanos(&nanos),
        peak_memory_bytes: output.peak_rss_bytes,
        alignment: Alignment {
            records_with_unplaced: unplaced_ids.len() as u64,
            components_unplaced,
            records_share: share,
            over_limit: share.is_some_and(|s| s > UNPLACED_LIMIT),
            example_record_ids: unplaced_ids.into_iter().take(EXAMPLES).collect(),
        },
        failures: Failures {
            records: failed_ids.len() as u64,
            example_record_ids: failed_ids.into_iter().take(EXAMPLES).collect(),
        },
        accuracy: Accuracy::from_scores(&scores),
        countries: report::countries(&scores),
    })
}

/// Writes `<set>-<version>.md` and `.json` into `out_dir`, creating it if
/// needed.
fn write_report(report: &Report, out_dir: &Path) -> anyhow::Result<Summary> {
    fs::create_dir_all(out_dir)
        .with_context(|| format!("failed to create {}", out_dir.display()))?;
    let stem = format!("{}-{}", report.test_set.id, report.test_set.version);
    let markdown = out_dir.join(format!("{stem}.md"));
    let json = out_dir.join(format!("{stem}.json"));
    write_atomic(&json, report.to_json()?.as_bytes())?;
    write_atomic(&markdown, report.to_markdown().as_bytes())?;
    Ok(Summary {
        markdown,
        json,
        over_limit: report
            .models
            .iter()
            .filter(|m| m.alignment.over_limit)
            .map(|m| m.id.clone())
            .collect(),
    })
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, bytes).with_context(|| format!("failed to write {}", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("failed to write {}", path.display()))
}

/// Total size of the files under `dir`, not following symbolic links.
fn dir_size(dir: &Path) -> anyhow::Result<u64> {
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in
            fs::read_dir(&dir).with_context(|| format!("failed to read {}", dir.display()))?
        {
            let entry = entry.with_context(|| format!("failed to read {}", dir.display()))?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                stack.push(entry.path());
            } else if kind.is_file() {
                total += entry.metadata()?.len();
            }
        }
    }
    Ok(total)
}
