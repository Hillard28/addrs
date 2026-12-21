//! Runs both libpostal models from `$ADDRS_EVAL_DIR` on the made-up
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

#[test]
fn both_models_parse_the_fixture() {
    // Like the programs, read ADDRS_EVAL_DIR from the environment or .env.
    let _ = dotenvy::dotenv();
    let eval_dir = PathBuf::from(
        std::env::var_os("ADDRS_EVAL_DIR")
            .expect("set ADDRS_EVAL_DIR (or .env) to the evaluation data folder"),
    );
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
        &WorkerCommand {
            exe: PathBuf::from(env!("CARGO_BIN_EXE_addrs-eval")),
        },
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
