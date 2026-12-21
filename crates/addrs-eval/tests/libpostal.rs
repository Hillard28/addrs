//! Runs both libpostal models from `$ADDRS_EVAL_DIR` on the made-up
//! fixture, and libpostal's transliterators on the transliteration
//! fixture, through the real worker processes. Built only with the
//! `libpostal` feature, which CI never turns on:
//!
//! ```sh
//! cargo nextest run -p addrs-eval --features libpostal --no-capture -E 'binary(libpostal)'
//! ```

#![cfg(feature = "libpostal")]

mod common;

use std::path::PathBuf;

use addrs_eval::libpostal::runner::WorkerCommand;
use addrs_eval::run::{Options, run};
use addrs_eval::translit_speed;
use addrs_eval::translit_speed::timing::Timing;

fn eval_dir() -> PathBuf {
    // Like the programs, read ADDRS_EVAL_DIR from the environment or .env.
    let _ = dotenvy::dotenv();
    PathBuf::from(
        std::env::var_os("ADDRS_EVAL_DIR")
            .expect("set ADDRS_EVAL_DIR (or .env) to the evaluation data folder"),
    )
}

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_addrs-eval"))
}

#[test]
fn both_models_parse_the_fixture() {
    let eval_dir = eval_dir();
    let scratch = tempfile::tempdir().expect("tempdir");
    let set_dir = common::write_set(scratch.path());
    let out_dir = scratch.path().join("reports");
    let summary = run(
        &Options {
            eval_dir,
            set_dir,
            models: vec!["libpostal-default".into(), "libpostal-senzing".into()],
            out_dir,
        },
        &WorkerCommand { exe: exe() },
    )
    .expect("run");

    let markdown = std::fs::read_to_string(&summary.markdown).expect("markdown");
    println!("{markdown}");
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&summary.json).expect("json"))
            .expect("parses");
    for model in json["models"].as_array().expect("models") {
        let id = model["id"].as_str().unwrap_or_default();
        assert_eq!(model["failures"]["records"], 0, "{id} failed on a record");
        assert_eq!(model["speed"]["records"], 8, "{id}");
        assert_eq!(
            model["alignment"]["records_with_unplaced"], 0,
            "{id}: a part of libpostal's output could not be placed"
        );
        assert!(model["load"]["warm_seconds"].as_f64().unwrap_or_default() > 0.0);
        assert!(model["peak_memory_bytes"].as_u64().unwrap_or_default() > 100_000_000);
        // The model parses: most of the made-up addresses come out right.
        let accuracy = model["accuracy"]["all"]["overall"]["f1"]
            .as_f64()
            .unwrap_or_default();
        assert!(accuracy > 0.5, "{id}: F1 {accuracy}");
    }
}

/// The worker checks `transliterate` on a known input before timing (a
/// wrong declaration fails there); this checks the outputs on every sample.
#[test]
fn libpostal_transliterates_the_fixture() {
    let scratch = tempfile::tempdir().expect("tempdir");
    let summary = translit_speed::run(
        &translit_speed::Options {
            eval_dir: eval_dir(),
            model: "libpostal-default".into(),
            samples: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../testdata/translit/samples.tsv"),
            out_dir: scratch.path().to_path_buf(),
            timing: Timing {
                batch_micros: 10,
                rounds: 1,
            },
        },
        &translit_speed::runner::WorkerCommand { exe: exe() },
    )
    .expect("translit-speed");
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&summary.json).expect("json"))
            .expect("parses");
    let samples = json["samples"].as_array().expect("samples");
    assert_eq!(samples.len(), 42);
    let output = |id: &str| {
        samples
            .iter()
            .find(|s| s["id"] == id)
            .and_then(|s| s["libpostal_output"].as_str())
            .unwrap_or_default()
            .to_owned()
    };
    assert_eq!(output("cyrl-01"), "Moskva");
    assert_eq!(output("cyrl-12"), "Beograd, Kneza Mihaila 10");
    assert_eq!(output("grek-07"), "Pátra");
    assert_eq!(output("hrkt-02"), "shinjuku");
    assert_eq!(output("deva-04"), "jayapura");
    for s in samples {
        assert!(s["libpostal_nanos"].as_f64().unwrap_or_default() > 0.0);
        assert!(s["libpostal_expansions"].as_u64().unwrap_or_default() > 0);
    }
}
