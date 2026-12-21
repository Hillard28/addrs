//! `addrs-eval translit-speed`: times the ICU4X transforms kept for
//! Cyrillic, Greek, kana and Devanagari against libpostal's matching
//! transliterators, on the same samples with the same timing loop, and
//! writes `translit-speed.md` and `.json` (decision log: "Transliteration
//! speed against libpostal").
//!
//! ICU4X runs in this process through addrs-translit. libpostal runs in a
//! child process (`addrs-eval libpostal-translit-worker`), like the parser
//! baselines, with only its base data set up.
//!
//! - [`samples`]: the sample file and the transform each side runs.
//! - [`timing`]: the shared timing loop.
//! - [`protocol`], [`runner`], `worker` (feature `libpostal`): the child
//!   process.
//! - [`report`]: the report.

#[forbid(unsafe_code)]
pub mod protocol;
#[forbid(unsafe_code)]
pub mod report;
#[forbid(unsafe_code)]
pub mod runner;
#[forbid(unsafe_code)]
pub mod samples;
#[forbid(unsafe_code)]
pub mod timing;
#[cfg(feature = "libpostal")]
#[forbid(unsafe_code)]
pub mod worker;

use std::collections::HashMap;
use std::fs;
use std::hint::black_box;
use std::path::{Path, PathBuf};

use addrs_translit::Transliterator;
use anyhow::{Context as _, ensure};

use self::report::{Context, Icu4xResult, Report, Verdict};
use self::runner::Worker;
use self::samples::{Timed, read_samples, timed};
use self::timing::{Timing, per_call_nanos};
use crate::eval_manifest::EvalManifest;
use crate::libpostal::check_data_dir;
use crate::run::write_atomic;

/// The report's file name, without extension.
pub const REPORT_STEM: &str = "translit-speed";

#[derive(Debug, Clone)]
pub struct Options {
    /// `$ADDRS_EVAL_DIR`, holding `manifest.toml` and the libpostal models.
    pub eval_dir: PathBuf,
    /// The eval manifest set whose data folder libpostal is set up from.
    /// Both libpostal models ship the same transliteration data.
    pub model: String,
    /// The tab-separated sample file.
    pub samples: PathBuf,
    /// Where the Markdown and JSON reports are written.
    pub out_dir: PathBuf,
    pub timing: Timing,
}

/// What a run wrote.
#[derive(Debug, Clone)]
pub struct Summary {
    pub markdown: PathBuf,
    pub json: PathBuf,
    /// Each script's verdict, as (ISO 15924 code, verdict).
    pub verdicts: Vec<(String, Verdict)>,
}

pub fn run(opts: &Options, worker: &impl Worker) -> anyhow::Result<Summary> {
    let all = read_samples(&opts.samples)?;
    let timed = timed(&all);
    ensure!(
        !timed.is_empty(),
        "{} has no sample in a script that stays on ICU4X",
        opts.samples.display()
    );
    let manifest = EvalManifest::load(&opts.eval_dir)?;
    let set = manifest.set(&opts.model)?;
    let data_dir = set.path(&opts.eval_dir);
    check_data_dir(&data_dir)?;

    eprintln!("ICU4X: timing {} samples", timed.len());
    let icu4x = time_icu4x(&timed, opts.timing)?;
    eprintln!("libpostal: timing {} samples", timed.len());
    let libpostal = worker.run(&data_dir, &opts.samples, opts.timing)?;

    let context = Context {
        tool: format!("addrs-eval {}", env!("CARGO_PKG_VERSION")),
        release_build: !cfg!(debug_assertions),
        cpu: cpu_name(),
        icu4x: addrs_translit::ICU4X.to_owned(),
        libpostal: manifest.libpostal.as_ref().map(|l| l.description.clone()),
        libpostal_data: set.id.clone(),
        samples_file: opts.samples.display().to_string(),
        samples_left_out: (all.len() - timed.len()) as u64,
        timing: opts.timing,
    };
    let report = Report::assemble(context, &timed, &icu4x, &libpostal)?;
    write_report(&report, &opts.out_dir)
}

/// Times each sample through addrs-translit, building each transform once.
pub fn time_icu4x(timed: &[Timed], timing: Timing) -> anyhow::Result<Vec<Icu4xResult>> {
    let mut built: HashMap<&str, Transliterator> = HashMap::new();
    let mut out = Vec::with_capacity(timed.len());
    for t in timed {
        if !built.contains_key(t.icu4x.as_str()) {
            let tr =
                Transliterator::new(&t.icu4x).with_context(|| format!("sample {}", t.sample.id))?;
            built.insert(&t.icu4x, tr);
        }
        let tr = &built[t.icu4x.as_str()];
        let text = t.sample.text.as_str();
        let output = tr.transliterate(text);
        let nanos = per_call_nanos(timing, || {
            black_box(tr.transliterate(black_box(text)));
        });
        out.push(Icu4xResult { output, nanos });
    }
    Ok(out)
}

/// The processor's name from `/proc/cpuinfo`, on Linux.
fn cpu_name() -> Option<String> {
    let info = fs::read_to_string("/proc/cpuinfo").ok()?;
    let line = info.lines().find(|l| l.starts_with("model name"))?;
    Some(line.split_once(':')?.1.trim().to_owned())
}

fn write_report(report: &Report, out_dir: &Path) -> anyhow::Result<Summary> {
    fs::create_dir_all(out_dir)
        .with_context(|| format!("failed to create {}", out_dir.display()))?;
    let markdown = out_dir.join(format!("{REPORT_STEM}.md"));
    let json = out_dir.join(format!("{REPORT_STEM}.json"));
    write_atomic(&json, report.to_json()?.as_bytes())?;
    write_atomic(&markdown, report.to_markdown().as_bytes())?;
    Ok(Summary {
        markdown,
        json,
        verdicts: report
            .scripts
            .iter()
            .map(|s| (s.script.clone(), s.verdict))
            .collect(),
    })
}
