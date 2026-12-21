//! Builds a test set and an eval directory from the made-up fixture in
//! `testdata/eval/records.toml`.

#![allow(dead_code, reason = "each test binary uses part of this module")]

use std::path::{Path, PathBuf};

use addrs_core::{LABEL_SET, Label};
use addrs_eval::testset::{
    self, Counts, ExcludedCounts, Input, Output, Record, SetRecord, Span, TIE_FILLED,
};
use serde::Deserialize;

pub const SET_ID: &str = "fixture";

#[derive(Deserialize)]
struct Fixture {
    license: String,
    origin: String,
    record: Vec<FixtureRecord>,
}

#[derive(Deserialize)]
struct FixtureRecord {
    id: String,
    raw: String,
    country: Option<String>,
    #[serde(default)]
    flags: Vec<String>,
    spans: Vec<(String, String)>,
}

pub fn fixture_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/eval/records.toml")
}

/// The fixture's records, each span found in `raw` left to right.
pub fn records() -> Vec<Record> {
    let text = std::fs::read_to_string(fixture_path()).expect("fixture");
    let fixture: Fixture = toml::from_str(&text).expect("fixture parses");
    fixture
        .record
        .into_iter()
        .map(|r| {
            let mut from = 0;
            let spans = r
                .spans
                .iter()
                .map(|(label, value)| {
                    let at = from
                        + r.raw[from..]
                            .find(value.as_str())
                            .expect("span text in raw");
                    from = at + value.len();
                    let start = r.raw[..at].chars().count() as u32;
                    Span {
                        label: label.parse::<Label>().expect("label"),
                        start,
                        end: start + value.chars().count() as u32,
                    }
                })
                .collect();
            let record = Record {
                set_id: SET_ID.into(),
                set_version: 1,
                record_id: r.id,
                raw: r.raw,
                spans,
                country: r.country,
                language: None,
                origin: fixture.origin.clone(),
                license: fixture.license.clone(),
                publishable: true,
                flags: r.flags,
            };
            record.check().expect("fixture record keeps the span rules");
            record
        })
        .collect()
}

/// Writes the fixture as `<root>/test-sets/fixture/1/` and returns that
/// folder.
pub fn write_set(root: &Path) -> PathBuf {
    let records = records();
    let bytes = testset::write_records(&records).expect("parquet");
    let set_record = SetRecord {
        format: testset::FORMAT,
        id: SET_ID.into(),
        version: 1,
        label_set: LABEL_SET,
        tool: "addrs-eval tests".into(),
        publishable: true,
        input: Input {
            eval_set: SET_ID.into(),
            file: "testdata/eval/records.toml".into(),
            source_version: "1".into(),
            size: 0,
            sha256: "0".repeat(64),
            license: records[0].license.clone(),
        },
        output: Output {
            file: testset::RECORDS_FILE.into(),
            size: bytes.len() as u64,
            sha256: "0".repeat(64),
        },
        counts: Counts {
            read: records.len() as u64 + 2,
            written: records.len() as u64,
            tie_filled: records
                .iter()
                .filter(|r| r.flags.iter().any(|f| f == TIE_FILLED))
                .count() as u64,
            countries: 6,
            excluded: ExcludedCounts {
                label_not_found: Some(1),
                labels_overlap: Some(1),
                ..ExcludedCounts::default()
            },
        },
        excluded: Vec::new(),
    };
    testset::write_set(
        &testset::set_dir(root, SET_ID),
        1,
        &bytes,
        &set_record.render().expect("toml"),
    )
    .expect("set written")
}

/// The eval manifest naming the libpostal build and both model sets.
pub fn manifest() -> String {
    let mut text = String::from(
        r#"format = 1

[libpostal]
description = "libpostal 1.1.4 (built from master, commit 25099c506612b34b23b1bfe286ca6321fcf06f35)"
version = "1.1.4"
built_from = "master"
commit = "25099c506612b34b23b1bfe286ca6321fcf06f35"
modified = false
recorded = 2026-12-20
"#,
    );
    for (id, name, version, license) in [
        (
            "libpostal-default",
            "libpostal default model",
            "v1.0.0",
            "Stated license (fixture).",
        ),
        (
            "libpostal-senzing",
            "Senzing model for libpostal",
            "v1.2.0",
            "Apache-2.0 (fixture).",
        ),
    ] {
        text.push_str(&format!(
            r#"
[[set]]
id = "{id}"
name = "{name}"
homepage = "https://example.org/{id}"
version = "{version}"
license = "{license}"
dir = "{id}"

[[set.file]]
name = "parser.tar.gz"
version = "{version}"
url = "https://example.org/{id}/parser.tar.gz"
sha256 = "{zeros}"
size = 1
retrieved = 2026-12-20
path = "downloads/{id}/parser.tar.gz"
unpacked = true
"#,
            zeros = "0".repeat(64)
        ));
    }
    text
}

/// A stand-in eval directory: the manifest, and each model folder holding
/// the files parsing loads, each `size` bytes long.
pub fn write_eval_dir(root: &Path, size: usize) {
    std::fs::write(root.join("manifest.toml"), manifest()).expect("manifest");
    for id in ["libpostal-default", "libpostal-senzing"] {
        for file in addrs_eval::libpostal::PARSER_FILES {
            let path = root.join(id).join(file);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
            std::fs::write(path, vec![0u8; size]).expect("model file");
        }
    }
}
