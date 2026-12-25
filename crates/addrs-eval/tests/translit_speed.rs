//! `translit-speed` on the hand-written transliteration fixture, with a
//! stand-in for the libpostal worker, so it needs no libpostal. addrs-translit
//! runs for real, with very short timings.

mod common;

use std::path::{Path, PathBuf};

use addrs_eval::translit_speed::protocol::{Outcome, SampleResult, WorkerOutput};
use addrs_eval::translit_speed::report::{AddrsResult, Context, Report, Verdict};
use addrs_eval::translit_speed::runner::Worker;
use addrs_eval::translit_speed::samples::{Timed, read_samples, timed};
use addrs_eval::translit_speed::timing::Timing;
use addrs_eval::translit_speed::{Options, icu4x_version, run};

fn samples_file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/translit/samples.tsv")
}

const QUICK: Timing = Timing {
    batch_micros: 1,
    rounds: 1,
};

/// libpostal's nanoseconds per character in the stand-in.
const LIBPOSTAL_NS: f64 = 150.0;

fn chars(t: &Timed) -> f64 {
    t.sample.text.chars().count() as f64
}

/// Answers like the real worker, with made-up times: `ns_per_char` per
/// character of each sample.
struct FakeWorker {
    ns_per_char: f64,
}

impl FakeWorker {
    fn output(timed: &[Timed], ns_per_char: f64) -> WorkerOutput {
        WorkerOutput {
            load_nanos: 400_000_000,
            results: timed
                .iter()
                .map(|t| SampleResult {
                    sample_id: t.sample.id.clone(),
                    outcome: Outcome::Timed {
                        transform: t.libpostal.to_owned(),
                        output: format!("libpostal {}", t.sample.id),
                        transliterate_nanos: ns_per_char * chars(t),
                        expand_nanos: 10_000.0 + 500.0 * chars(t),
                        expansions: 2,
                    },
                })
                .collect(),
        }
    }
}

impl Worker for FakeWorker {
    fn run(&self, data_dir: &Path, samples: &Path, timing: Timing) -> anyhow::Result<WorkerOutput> {
        assert!(data_dir.ends_with("libpostal-default"));
        assert_eq!(timing, QUICK);
        Ok(Self::output(
            &timed(&read_samples(samples)?),
            self.ns_per_char,
        ))
    }
}

#[test]
fn times_the_scripts_with_a_route_and_writes_reports() {
    let eval = tempfile::tempdir().expect("tempdir");
    common::write_eval_dir(eval.path(), 1);
    let out_dir = eval.path().join("reports");
    // libpostal a second per character: addrs meets the target even in a
    // debug build.
    let worker = FakeWorker { ns_per_char: 1e9 };
    let summary = run(
        &Options {
            eval_dir: eval.path().to_path_buf(),
            model: "libpostal-default".into(),
            samples: samples_file(),
            out_dir: out_dir.clone(),
            timing: QUICK,
        },
        &worker,
    )
    .expect("run");
    assert_eq!(summary.markdown, out_dir.join("translit-speed.md"));
    assert_eq!(summary.json, out_dir.join("translit-speed.json"));
    let scripts: Vec<&str> = summary.verdicts.iter().map(|(s, _)| s.as_str()).collect();
    assert_eq!(scripts, ["Cyrl", "Grek", "Hani", "Hrkt", "Hang", "Deva"]);
    assert!(summary.verdicts.iter().all(|(_, v)| *v == Verdict::Meets));

    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&summary.json).expect("json"))
            .expect("parses");
    let samples = json["samples"].as_array().expect("samples");
    assert_eq!(samples.len(), 61);
    assert_eq!(json["samples_left_out"], 43);
    assert_eq!(json["libpostal_data"], "libpostal-default");
    assert_eq!(json["release_build"], !cfg!(debug_assertions));
    assert_eq!(samples[0]["id"], "cyrl-01");
    assert_eq!(samples[0]["addrs_output"], "Moskva");
    assert_eq!(samples[0]["addrs_engine"], "table");
    assert_eq!(samples[0]["addrs_transform"], "cyrillic");
    // No sample runs an ICU4X transform.
    assert!(json["icu4x"].is_null());
    assert_eq!(samples[0]["libpostal_transform"], "russian-latin-bgn");
    assert!(
        samples
            .iter()
            .all(|s| s["addrs_nanos"].as_f64().unwrap_or_default() > 0.0)
    );
}

#[test]
fn refuses_a_missing_model() {
    let eval = tempfile::tempdir().expect("tempdir");
    common::write_eval_dir(eval.path(), 1);
    let err = run(
        &Options {
            eval_dir: eval.path().to_path_buf(),
            model: "libpostal-other".into(),
            samples: samples_file(),
            out_dir: eval.path().join("out"),
            timing: QUICK,
        },
        &FakeWorker { ns_per_char: 1.0 },
    )
    .expect_err("unknown model");
    assert!(err.to_string().contains("libpostal-other"), "{err:#}");
}

fn context() -> Context {
    Context {
        tool: "addrs-eval 0.0.0".into(),
        release_build: true,
        cpu: Some("Test CPU".into()),
        icu4x: None,
        libpostal: Some("libpostal 1.1.4 (test build)".into()),
        libpostal_data: "libpostal-default".into(),
        samples_file: "testdata/translit/samples.tsv".into(),
        samples_left_out: 43,
        timing: Timing::default(),
    }
}

/// addrs-translit's real outputs with made-up times per character: Cyrillic faster
/// than libpostal, Greek a near miss, kana a miss, Han, Hangul and Devanagari equal.
fn fake_addrs(timed: &[Timed]) -> Vec<AddrsResult> {
    timed
        .iter()
        .map(|t| {
            let ns = match t.sample.script.iso15924() {
                "Cyrl" => 100.0,
                "Grek" => 200.0,
                "Hrkt" => 300.0,
                _ => LIBPOSTAL_NS,
            };
            AddrsResult {
                output: t.addrs.transliterate(&t.sample.text),
                nanos: ns * chars(t),
            }
        })
        .collect()
}

#[test]
fn report_snapshots() {
    let timed = timed(&read_samples(&samples_file()).expect("samples"));
    let report = Report::assemble(
        context(),
        &timed,
        &fake_addrs(&timed),
        &FakeWorker::output(&timed, LIBPOSTAL_NS),
    )
    .expect("assembles");
    let verdicts: Vec<Verdict> = report.scripts.iter().map(|s| s.verdict).collect();
    assert_eq!(
        verdicts,
        [
            Verdict::Meets,
            Verdict::NearMiss,
            Verdict::Meets,
            Verdict::Misses,
            Verdict::Meets,
            Verdict::Meets
        ]
    );
    insta::assert_snapshot!("translit_speed.md", report.to_markdown());
    insta::assert_snapshot!("translit_speed.json", report.to_json().expect("json"));

    // The version is only there if an ICU4X transform is timed.
    assert!(!report.to_markdown().contains("- ICU4X:"));
    assert_eq!(icu4x_version(&timed), None);
    let debug = Report {
        release_build: false,
        icu4x: Some(addrs_translit::ICU4X.into()),
        ..report
    };
    let debug = debug.to_markdown();
    assert!(debug.contains("Debug build"));
    assert!(debug.contains(&format!("- ICU4X: {}", addrs_translit::ICU4X)));
}

#[test]
fn refuses_worker_output_that_does_not_match() {
    let timed = timed(&read_samples(&samples_file()).expect("samples"));
    let addrs = fake_addrs(&timed);
    let good = FakeWorker::output(&timed, LIBPOSTAL_NS);
    let assemble = |output: &WorkerOutput| Report::assemble(context(), &timed, &addrs, output);
    assemble(&good).expect("matches");

    let mut failed = good.clone();
    failed.results[3].outcome = Outcome::Failed {
        reason: "libpostal returned no expansions".into(),
    };
    let err = assemble(&failed).expect_err("failed sample");
    assert!(err.to_string().contains("cyrl-04"), "{err:#}");

    let mut reordered = good.clone();
    reordered.results.swap(0, 1);
    assert!(assemble(&reordered).is_err());

    let mut short = good.clone();
    short.results.pop();
    assert!(assemble(&short).is_err());

    let mut other_transform = good;
    if let Outcome::Timed { transform, .. } = &mut other_transform.results[0].outcome {
        *transform = "cyrillic-latin".into();
    }
    assert!(assemble(&other_transform).is_err());
}
