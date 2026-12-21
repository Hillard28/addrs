use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use addrs_core::Label;
use proptest::prelude::*;

use super::place::SEARCH_LIMIT;
use super::*;
use crate::testset::{Record, SetRecord, Span, Text, check_spans, read_records};

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/eval")
}

/// A scratch `$ADDRS_EVAL_DIR` holding a copy of the fixture.
struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let from = fixture_dir();
        fs::create_dir(dir.path().join(SET_ID)).expect("set dir");
        for name in ["eval-data.toml", "senzing-test/test_data.csv"] {
            fs::copy(from.join(name), dir.path().join(name)).expect("copy fixture");
        }
        Self { dir }
    }

    fn eval_dir(&self) -> &Path {
        self.dir.path()
    }

    fn input(&self) -> PathBuf {
        self.eval_dir().join(SET_ID).join("test_data.csv")
    }

    fn options(&self, set_version: u32) -> Options {
        Options {
            eval_dir: self.eval_dir().to_owned(),
            eval_data: self.eval_dir().join("eval-data.toml"),
            set_version,
        }
    }

    fn run(&self, set_version: u32) -> anyhow::Result<Summary> {
        run(&self.options(set_version))
    }

    fn version_dir(&self, set_version: u32) -> PathBuf {
        self.eval_dir()
            .join("test-sets")
            .join(SET_ID)
            .join(set_version.to_string())
    }
}

/// One block per record, with each span's text, for snapshots.
fn render(records: &[Record]) -> String {
    let mut out = String::new();
    for r in records {
        let country = r.country.as_deref().unwrap_or("-");
        writeln!(
            out,
            "{} [{country}] origin={} flags={:?}",
            r.record_id, r.origin, r.flags
        )
        .unwrap();
        writeln!(out, "  raw: {:?}", r.raw).unwrap();
        for span in &r.spans {
            let text = r.span_text(span).unwrap_or("<out of bounds>");
            writeln!(
                out,
                "  {:<14} {:>2}..{:<2} {text:?}",
                span.label.as_str(),
                span.start,
                span.end
            )
            .unwrap();
        }
    }
    out
}

#[test]
fn converts_the_fixture() {
    let fx = Fixture::new();
    let summary = fx.run(1).expect("converts");
    let dir = fx.version_dir(1);
    assert_eq!(summary.dir, dir);
    insta::assert_snapshot!("summary", summary.to_string());

    let records = read_records(&dir.join(testset::RECORDS_FILE)).expect("reads back");
    for record in &records {
        assert_eq!(record.set_id, SET_ID);
        assert_eq!(record.set_version, 1);
        assert_eq!(record.license, "MIT OR Apache-2.0 (made-up fixture rows).");
        assert!(!record.publishable);
        assert_eq!(record.language, None);
    }
    insta::assert_snapshot!("records", render(&records));

    // The Parquet file's bytes depend on the parquet crate's version, so its
    // size and hash are checked here and left out of the snapshot.
    let mut set_record = SetRecord::load(&dir.join(testset::SET_RECORD_FILE)).expect("loads");
    let parquet = fs::read(dir.join(testset::RECORDS_FILE)).expect("parquet");
    assert_eq!(set_record.output.size, parquet.len() as u64);
    assert_eq!(set_record.output.sha256, sha256_hex(&parquet));
    set_record.output.size = 0;
    set_record.output.sha256 = "<checked above>".into();
    insta::assert_snapshot!("test-set.toml", set_record.render().expect("renders"));

    let names: Vec<_> = fs::read_dir(dir.parent().expect("set dir"))
        .expect("list")
        .map(|e| e.expect("entry").file_name())
        .collect();
    assert_eq!(names, ["1"], "no staging folder is left behind");
}

#[test]
fn set_record_lists_ids_and_reasons_only() {
    let fx = Fixture::new();
    fx.run(1).expect("converts");
    let text = fs::read_to_string(fx.version_dir(1).join(testset::SET_RECORD_FILE)).unwrap();
    let rows = read_rows(&fs::read(fx.input()).unwrap()).unwrap();
    for row in &rows {
        assert!(
            !text.contains(&row.full_address),
            "address text of {} leaked",
            row.record_id
        );
    }
}

#[test]
fn refuses_an_existing_version() {
    let fx = Fixture::new();
    fx.run(1).expect("converts");
    let before = fs::read(fx.version_dir(1).join(testset::SET_RECORD_FILE)).unwrap();
    let err = fx.run(1).unwrap_err();
    assert!(err.to_string().contains("frozen"), "{err}");
    let after = fs::read(fx.version_dir(1).join(testset::SET_RECORD_FILE)).unwrap();
    assert_eq!(before, after);

    fx.run(2).expect("a new version is written beside it");
    assert!(fx.version_dir(2).join(testset::RECORDS_FILE).is_file());
}

#[test]
fn refuses_an_input_that_differs_from_the_pin() {
    let fx = Fixture::new();
    let original = fs::read(fx.input()).unwrap();

    let mut longer = original.clone();
    longer.push(b'\n');
    fs::write(fx.input(), &longer).unwrap();
    let err = format!("{:#}", fx.run(1).unwrap_err());
    assert!(err.contains("size"), "{err}");

    let mut same_size = original.clone();
    let last = same_size.len() - 2;
    same_size[last] = b'x';
    fs::write(fx.input(), &same_size).unwrap();
    let err = format!("{:#}", fx.run(1).unwrap_err());
    assert!(err.contains("SHA-256"), "{err}");

    assert!(!fx.version_dir(1).exists());
}

#[test]
fn missing_input_names_the_fetch_command() {
    let fx = Fixture::new();
    fs::remove_file(fx.input()).unwrap();
    let err = format!("{:#}", fx.run(1).unwrap_err());
    assert!(err.contains("fetch-eval-data"), "{err}");
}

const HEADER: &str = "record_id,full_address,house,house_number,road,po_box,unit,level,\
staircase,suburb,city_district,city,state_district,state,postcode,country,world_region,\
category,near,country_code,source\n";

#[test]
fn reads_rows_in_label_order() {
    let csv = format!("{HEADER}7,\"5 Ash Way, Elmton\",,5,ash way,,,,,,,elmton,,,,,,,,gb,osm\n");
    let rows = read_rows(csv.as_bytes()).expect("parses");
    assert_eq!(
        rows,
        [Row {
            record_id: "7".into(),
            full_address: "5 Ash Way, Elmton".into(),
            labels: vec![
                (Label::HouseNumber, "5".into()),
                (Label::Road, "ash way".into()),
                (Label::City, "elmton".into()),
            ],
            country_code: "gb".into(),
            source: "osm".into(),
        }]
    );
}

#[test]
fn rejects_bad_files() {
    let other_header = HEADER.replace("near,", "nearby,");
    let err = read_rows(other_header.as_bytes()).unwrap_err();
    assert!(err.to_string().contains("header"), "{err}");

    let row = "1,a,,,,,,,,,,a,,,,,,,,gb,osm\n";
    let repeated = format!("{HEADER}{row}{row}");
    let err = read_rows(repeated.as_bytes()).unwrap_err();
    assert!(err.to_string().contains("repeats"), "{err}");

    let short = format!("{HEADER}1,a,,a\n");
    assert!(read_rows(short.as_bytes()).is_err());

    let mut invalid = HEADER.as_bytes().to_vec();
    invalid.extend_from_slice(b"1,\xff,,,,,,,,,,a,,,,,,,,gb,osm\n");
    assert!(read_rows(&invalid).is_err());
}

fn spans(placed: &Placed) -> Vec<(Label, u32, u32)> {
    placed
        .spans
        .iter()
        .map(|s| (s.label, s.start, s.end))
        .collect()
}

#[test]
fn prefers_word_aligned_matches() {
    let placed = place(
        "12 Oak St, 41205",
        &[(Label::HouseNumber, "12"), (Label::Postcode, "41205")],
    )
    .unwrap();
    assert_eq!(
        spans(&placed),
        [(Label::HouseNumber, 0, 2), (Label::Postcode, 11, 16)]
    );
    assert!(!placed.tie_filled);

    // Only an unaligned match: it is used.
    let placed = place("Kerbstrasse4", &[(Label::HouseNumber, "4")]).unwrap();
    assert_eq!(spans(&placed), [(Label::HouseNumber, 11, 12)]);
}

#[test]
fn ties_follow_label_order() {
    let placed = place(
        "Madridejo Madridejo",
        &[(Label::State, "madridejo"), (Label::City, "madridejo")],
    )
    .unwrap();
    assert_eq!(
        spans(&placed),
        [(Label::City, 0, 9), (Label::State, 10, 19)]
    );
    assert!(placed.tie_filled);
}

#[test]
fn exclusion_reasons() {
    assert_eq!(
        place("1 Elm Rd", &[(Label::Road, "oak rd")]),
        Err(Reason::LabelNotFound)
    );
    assert_eq!(
        place(
            "Elm Rd 1",
            &[(Label::HouseNumber, "1"), (Label::Level, "1")]
        ),
        Err(Reason::LabelsOverlap)
    );
    assert_eq!(
        place("1 2 1 2", &[(Label::HouseNumber, "1"), (Label::Unit, "2")]),
        Err(Reason::Ambiguous)
    );
    assert_eq!(place("Elm", &[]), Err(Reason::InvalidField));
    assert_eq!(
        place("Elm", &[(Label::Road, "elm"), (Label::Road, "elm")]),
        Err(Reason::InvalidField)
    );
}

#[test]
fn ranges_stay_on_grapheme_boundaries_and_skip_whitespace() {
    // "e" followed by a combining acute accent: "rene" ends inside a cluster.
    assert_eq!(
        place("Rene\u{301} 9", &[(Label::Road, "rene")]),
        Err(Reason::LabelNotFound)
    );
    assert_eq!(
        place("Rene\u{301} 9", &[(Label::Road, "rene\u{301}")]).map(|p| spans(&p)),
        Ok(vec![(Label::Road, 0, 5)])
    );
    assert_eq!(
        place("Elm Rd", &[(Label::Road, " elm")]),
        Err(Reason::LabelNotFound)
    );
}

#[test]
fn lowercasing_keeps_ranges_on_raw_code_points() {
    // "İ" lowercases to "i" + U+0307: the range covers the one raw code point.
    let placed = place("İzdere 4", &[(Label::City, "i\u{307}zdere")]).unwrap();
    assert_eq!(spans(&placed), [(Label::City, 0, 6)]);
    // "i" alone would end inside "İ"'s lowercase form.
    assert_eq!(
        place("İ 4", &[(Label::City, "i")]),
        Err(Reason::LabelNotFound)
    );
    // Final sigma counts as sigma.
    let placed = place("ΟΔΟΣ 1", &[(Label::Road, "οδος")]).unwrap();
    assert_eq!(spans(&placed), [(Label::Road, 0, 4)]);
}

#[test]
fn a_runaway_search_is_ambiguous() {
    let raw = vec!["a"; 40].join(" ");
    let labels: Vec<(Label, &str)> = Label::ALL[..8].iter().map(|&l| (l, "a")).collect();
    assert_eq!(place(&raw, &labels), Err(Reason::Ambiguous));
    const { assert!(SEARCH_LIMIT == 100_000) };
}

fn fold_eq(text: &str, value: &str) -> bool {
    let fold = |s: &str| -> String {
        s.chars()
            .flat_map(char::to_lowercase)
            .map(|c| if c == 'ς' { 'σ' } else { c })
            .collect()
    };
    fold(text) == fold(value)
}

/// Characters that exercise the rules: ASCII, separators, case changes that
/// expand, combining marks, CJK and a ZWJ emoji part.
fn raw_char() -> impl Strategy<Value = char> {
    prop::sample::select(vec![
        'a', 'b', 'A', 'B', '1', '2', ' ', ',', '-', '\n', 'İ', 'Σ', 'ς', 'é', '\u{301}', '東',
        '京', '\u{200d}', '👩', 'ß',
    ])
}

proptest! {
    #[test]
    fn place_never_panics_and_keeps_the_span_rules(
        raw in prop::collection::vec(raw_char(), 0..24).prop_map(|c| c.into_iter().collect::<String>()),
        picks in prop::collection::vec((0usize..20, 0usize..24, 0usize..6, any::<bool>()), 0..5),
    ) {
        let chars: Vec<char> = raw.chars().collect();
        let mut labels: Vec<(Label, String)> = Vec::new();
        for (label, start, len, from_raw) in picks {
            let label = Label::ALL[label];
            if labels.iter().any(|(l, _)| *l == label) {
                continue;
            }
            let value: String = if from_raw && !chars.is_empty() {
                let start = start % chars.len();
                let end = (start + len).min(chars.len());
                chars[start..end].iter().flat_map(|c| c.to_lowercase()).collect()
            } else {
                "ab".repeat(len)
            };
            if !value.is_empty() {
                labels.push((label, value));
            }
        }
        let refs: Vec<(Label, &str)> = labels.iter().map(|(l, v)| (*l, v.as_str())).collect();
        if let Ok(placed) = place(&raw, &refs) {
            check_spans(&Text::new(&raw), &placed.spans).expect("span rules hold");
            prop_assert_eq!(placed.spans.len(), labels.len());
            for span in &placed.spans {
                let value = &labels.iter().find(|(l, _)| *l == span.label).unwrap().1;
                let text = Text::new(&raw).slice(span.start, span.end).unwrap();
                prop_assert!(fold_eq(text, value), "{text:?} vs {value:?}");
            }
        }
    }

    #[test]
    fn distinct_words_are_placed_exactly(
        words in prop::collection::btree_set("[a-z]{2,6}", 1..8),
        seps in prop::collection::vec(prop::sample::select(vec![" ", ", ", " - ", "\n"]), 8),
        upper in prop::collection::vec(any::<bool>(), 8),
        labels in Just(Label::ALL).prop_shuffle(),
    ) {
        let mut raw = String::new();
        let mut expected = Vec::new();
        let mut values = Vec::new();
        for (i, word) in words.iter().enumerate() {
            if i > 0 {
                raw.push_str(seps[i]);
            }
            let start = raw.chars().count() as u32;
            raw.push_str(&if upper[i] { word.to_uppercase() } else { word.clone() });
            let end = raw.chars().count() as u32;
            expected.push(Span { label: labels[i], start, end });
            values.push((labels[i], word.as_str()));
        }
        let placed = place(&raw, &values).expect("placed");
        prop_assert_eq!(placed.spans, expected);
        prop_assert!(!placed.tie_filled);
    }
}
