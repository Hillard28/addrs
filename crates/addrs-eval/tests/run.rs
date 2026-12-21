//! `run` end to end on the made-up fixture, with a stand-in for the
//! libpostal worker, so it needs no libpostal.

mod common;

use std::cell::Cell;
use std::path::Path;

use addrs_eval::align::Component;
use addrs_eval::libpostal::protocol::{Outcome, RecordResult, WorkerOutput};
use addrs_eval::libpostal::runner::Worker;
use addrs_eval::run::{Options, run};
use addrs_eval::testset::{Record, read_records};

/// Answers like libpostal would: each expected part, lowercased, in order,
/// with a few planted mistakes per model.
struct FakeWorker {
    calls: Cell<u64>,
}

impl FakeWorker {
    fn answer(model: &str, record: &Record) -> Outcome {
        let mut components: Vec<Component> = record
            .spans
            .iter()
            .map(|span| Component {
                label: span.label,
                text: record.span_text(span).unwrap_or_default().to_lowercase(),
            })
            .collect();
        match (model, record.record_id.as_str()) {
            // A wrong boundary: the house number swallowed into the unit.
            ("libpostal-default", "us-2") => {
                components[0].text = "apt 4b, 77".into();
                components.remove(1);
            }
            // libpostal would fold to ASCII; this can't be placed.
            ("libpostal-senzing", "xx-1") => components[0].text = "aerovej".into(),
            ("libpostal-senzing", "fr-1") => {
                return Outcome::Failed {
                    reason: "libpostal returned no response".into(),
                };
            }
            // The tie decided the other way.
            ("libpostal-senzing", "es-1") => {
                let (city, state) = (components[2].label, components[3].label);
                components[2].label = state;
                components[3].label = city;
            }
            _ => {}
        }
        Outcome::Parsed {
            nanos: 10_000 + 1_000 * record.raw.chars().count() as u64,
            components,
        }
    }
}

impl Worker for FakeWorker {
    fn run(&self, data_dir: &Path, records: Option<&Path>) -> anyhow::Result<WorkerOutput> {
        let call = self.calls.get();
        self.calls.set(call + 1);
        let model = data_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        let results = match records {
            None => Vec::new(),
            Some(path) => read_records(path)?
                .iter()
                .map(|record| RecordResult {
                    record_id: record.record_id.clone(),
                    outcome: Self::answer(&model, record),
                })
                .collect(),
        };
        Ok(WorkerOutput {
            // The first load of each model is slower than the second.
            load_nanos: if call.is_multiple_of(2) {
                2_500_000_000
            } else {
                1_250_000_000
            },
            results,
            peak_rss_bytes: records.map(|_| 1_966_071_808),
        })
    }
}

#[test]
fn writes_markdown_and_json_reports() {
    let eval = tempfile::tempdir().expect("tempdir");
    common::write_eval_dir(eval.path(), 1000);
    let set_dir = common::write_set(eval.path());
    let out_dir = eval.path().join("reports").join("fixture");
    let worker = FakeWorker {
        calls: Cell::new(0),
    };
    let summary = run(
        &Options {
            eval_dir: eval.path().to_path_buf(),
            set_dir,
            models: vec!["libpostal-default".into(), "libpostal-senzing".into()],
            out_dir: out_dir.clone(),
        },
        &worker,
    )
    .expect("run");

    // Two loads per model, in separate processes.
    assert_eq!(worker.calls.get(), 4);
    assert_eq!(summary.markdown, out_dir.join("fixture-1.md"));
    assert_eq!(summary.json, out_dir.join("fixture-1.json"));
    // One record in eight has an unplaced part: over the 1% limit.
    assert_eq!(summary.over_limit, ["libpostal-senzing"]);

    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&summary.json).expect("json"))
            .expect("parses");
    let default = &json["models"][0];
    assert_eq!(default["accuracy"]["all"]["full_parses"], 7);
    assert_eq!(default["load"]["first_run_seconds"], 2.5);
    assert_eq!(default["load"]["warm_seconds"], 1.25);
    assert_eq!(default["size"]["data_dir_bytes"], 7000);
    assert_eq!(default["size"]["parser_dir_bytes"], 4000);
    let senzing = &json["models"][1];
    assert_eq!(senzing["accuracy"]["all"]["full_parses"], 5);
    assert_eq!(senzing["accuracy"]["without_tie_filled"]["full_parses"], 5);
    assert_eq!(senzing["accuracy"]["without_tie_filled"]["records"], 7);
    assert_eq!(senzing["alignment"]["example_record_ids"][0], "xx-1");
    assert_eq!(senzing["failures"]["example_record_ids"][0], "fr-1");

    insta::assert_snapshot!(
        "report.md",
        std::fs::read_to_string(&summary.markdown).expect("md")
    );
    insta::assert_snapshot!(
        "report.json",
        std::fs::read_to_string(&summary.json).expect("json")
    );
}

#[test]
fn refuses_a_missing_model_or_a_partial_data_folder() {
    let eval = tempfile::tempdir().expect("tempdir");
    common::write_eval_dir(eval.path(), 1);
    let set_dir = common::write_set(eval.path());
    let worker = FakeWorker {
        calls: Cell::new(0),
    };
    let opts = |model: &str| Options {
        eval_dir: eval.path().to_path_buf(),
        set_dir: set_dir.clone(),
        models: vec![model.into()],
        out_dir: eval.path().join("out"),
    };
    let err = run(&opts("libpostal-other"), &worker).expect_err("unknown model");
    assert!(err.to_string().contains("libpostal-other"), "{err:#}");

    std::fs::remove_file(
        eval.path()
            .join("libpostal-default/address_parser/address_parser_crf.dat"),
    )
    .expect("remove");
    let err = run(&opts("libpostal-default"), &worker).expect_err("partial folder");
    assert!(
        format!("{err:#}").contains("address_parser_crf.dat"),
        "{err:#}"
    );
    assert_eq!(worker.calls.get(), 0, "no worker started");
}
