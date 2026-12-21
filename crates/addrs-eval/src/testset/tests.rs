use std::fs;
use std::sync::Arc;

use addrs_core::Label;
use arrow::array::{RecordBatch, StringArray};
use arrow::datatypes::{DataType, Field, Schema};
use parquet::arrow::ArrowWriter;

use super::*;

fn span(label: Label, start: u32, end: u32) -> Span {
    Span { label, start, end }
}

fn check(raw: &str, spans: &[Span]) -> Result<(), SpanError> {
    check_spans(&Text::new(raw), spans)
}

#[test]
fn accepts_sorted_spans_on_boundaries() {
    let raw = "12 Oak St, Elmton";
    let spans = [
        span(Label::HouseNumber, 0, 2),
        span(Label::Road, 3, 9),
        span(Label::City, 11, 17),
    ];
    assert_eq!(check(raw, &spans), Ok(()));
    // Touching spans do not overlap.
    assert_eq!(
        check(
            "4B",
            &[span(Label::HouseNumber, 0, 1), span(Label::Unit, 1, 2)]
        ),
        Ok(())
    );
}

#[test]
fn rejects_each_broken_rule() {
    assert_eq!(check("Oak", &[]), Err(SpanError::NoSpans));
    assert!(matches!(
        check("Oak", &[span(Label::Road, 0, 4)]),
        Err(SpanError::OutOfBounds { .. })
    ));
    assert!(matches!(
        check("Oak", &[span(Label::Road, 2, 2)]),
        Err(SpanError::OutOfBounds { .. })
    ));
    assert!(matches!(
        check("Oak St", &[span(Label::Road, 0, 4)]),
        Err(SpanError::Whitespace { .. })
    ));
    assert!(matches!(
        check(" Oak", &[span(Label::Road, 0, 4)]),
        Err(SpanError::Whitespace { .. })
    ));
    assert_eq!(
        check(
            "Oak St",
            &[span(Label::Road, 0, 6), span(Label::HouseNumber, 4, 6)]
        ),
        Err(SpanError::Overlap { index: 1 })
    );
    assert_eq!(
        check(
            "Oak St",
            &[span(Label::Road, 4, 6), span(Label::HouseNumber, 0, 3)]
        ),
        Err(SpanError::Overlap { index: 1 })
    );
}

#[test]
fn rejects_ranges_inside_grapheme_clusters() {
    // e + combining acute accent.
    assert!(matches!(
        check("Rene\u{301}", &[span(Label::Road, 0, 4)]),
        Err(SpanError::NotGraphemeBoundary { .. })
    ));
    assert_eq!(check("Rene\u{301}", &[span(Label::Road, 0, 5)]), Ok(()));
    // A ZWJ emoji sequence is one cluster.
    let family = "\u{1f469}\u{200d}\u{1f467} Cafe";
    assert!(matches!(
        check(family, &[span(Label::House, 0, 1)]),
        Err(SpanError::NotGraphemeBoundary { .. })
    ));
    assert_eq!(check(family, &[span(Label::House, 0, 3)]), Ok(()));
    // A Hangul syllable written as conjoining jamo (ᄒ ᅡ ᆫ) is one cluster.
    assert!(matches!(
        check("\u{1112}\u{1161}\u{11ab}", &[span(Label::City, 0, 2)]),
        Err(SpanError::NotGraphemeBoundary { .. })
    ));
}

fn record(id: &str, raw: &str, spans: Vec<Span>) -> Record {
    Record {
        set_id: "fixture".into(),
        set_version: 3,
        record_id: id.into(),
        raw: raw.into(),
        spans,
        country: Some("GB".into()),
        language: None,
        origin: "made-up".into(),
        license: "MIT OR Apache-2.0 (made-up fixture rows).".into(),
        publishable: true,
        flags: Vec::new(),
    }
}

#[test]
fn checks_records() {
    let good = record("1", "5 Ash Way", vec![span(Label::HouseNumber, 0, 1)]);
    assert_eq!(good.check(), Ok(()));

    let mut empty = good.clone();
    empty.raw.clear();
    empty.spans.clear();
    assert_eq!(empty.check(), Err(RecordError::EmptyRaw));

    for bad in ["gb", "GBR", "G1"] {
        let mut r = good.clone();
        r.country = Some(bad.into());
        assert_eq!(r.check(), Err(RecordError::Country(bad.into())));
    }

    let mut flags = good.clone();
    flags.flags = vec!["z".into(), "a".into()];
    assert_eq!(flags.check(), Err(RecordError::FlagsUnsorted));
}

#[test]
fn parquet_round_trip() {
    let mut second = record(
        "2",
        "東京都架空区 \u{1f469}\u{200d}\u{1f467}",
        vec![span(Label::State, 0, 3), span(Label::CityDistrict, 3, 6)],
    );
    second.country = None;
    second.language = Some("ja".into());
    second.publishable = false;
    second.flags = vec![TIE_FILLED.into(), "unknown_flag".into()];
    let records = vec![
        record(
            "1",
            "5 Ash Way, Elmton",
            vec![
                span(Label::HouseNumber, 0, 1),
                span(Label::Road, 2, 9),
                span(Label::City, 11, 17),
            ],
        ),
        second,
    ];
    let bytes = write_records(&records).expect("writes");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(RECORDS_FILE);
    fs::write(&path, &bytes).unwrap();
    assert_eq!(read_records(&path).expect("reads"), records);
    // Writing is deterministic.
    assert_eq!(write_records(&records).unwrap(), bytes);
    assert_eq!(write_records(&[]).map(|b| b.is_empty()).ok(), Some(false));
}

#[test]
fn writer_refuses_broken_records() {
    let bad = record("9", "Ash", vec![span(Label::Road, 0, 9)]);
    let err = format!("{:#}", write_records(&[bad]).unwrap_err());
    assert!(err.contains("record 9"), "{err}");
}

#[test]
fn reader_refuses_other_columns_and_broken_records() {
    let dir = tempfile::tempdir().unwrap();

    let schema = Arc::new(Schema::new(vec![Field::new("raw", DataType::Utf8, false)]));
    let batch = RecordBatch::try_new(
        schema.clone(),
        vec![Arc::new(StringArray::from(vec!["5 Ash Way"]))],
    )
    .unwrap();
    let other = dir.path().join("other.parquet");
    let mut writer = ArrowWriter::try_new(fs::File::create(&other).unwrap(), schema, None).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    let err = format!("{:#}", read_records(&other).unwrap_err());
    assert!(err.contains("columns differ"), "{err}");

    // A record that breaks the span rules, written past the writer's checks.
    let bad = record("9", "Ash", vec![span(Label::Road, 0, 9)]);
    let batch = records::to_batch(&[bad]).unwrap();
    let broken = dir.path().join("broken.parquet");
    let mut writer =
        ArrowWriter::try_new(fs::File::create(&broken).unwrap(), records::schema(), None).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    let err = format!("{:#}", read_records(&broken).unwrap_err());
    assert!(err.contains("record 9"), "{err}");
}

fn set_record() -> SetRecord {
    SetRecord {
        format: FORMAT,
        id: "fixture".into(),
        version: 1,
        label_set: 1,
        tool: "addrs-eval 0.0.0".into(),
        publishable: false,
        input: Input {
            eval_set: "fixture".into(),
            file: "fixture/rows.csv".into(),
            source_version: "v1".into(),
            size: 10,
            sha256: "ab".into(),
            license: "MIT OR Apache-2.0 (made-up fixture rows).".into(),
        },
        output: Output {
            file: RECORDS_FILE.into(),
            size: 20,
            sha256: "cd".into(),
        },
        counts: Counts {
            read: 3,
            written: 1,
            tie_filled: 0,
            countries: 1,
            excluded: ExcludedCounts {
                label_not_found: Some(1),
                ambiguous: Some(1),
                ..ExcludedCounts::default()
            },
        },
        excluded: vec![
            ExcludedRecord {
                record_id: "2".into(),
                reason: Reason::LabelNotFound,
            },
            ExcludedRecord {
                record_id: "3".into(),
                reason: Reason::Ambiguous,
            },
        ],
    }
}

#[test]
fn set_record_round_trips() {
    let record = set_record();
    let text = record.render().unwrap();
    assert_eq!(SetRecord::parse(&text).unwrap(), record);
    assert_eq!(ExcludedCounts::of(&record.excluded), record.counts.excluded);
    assert_eq!(record.counts.excluded.total(), 2);
    assert!(!text.contains("labels_overlap"), "{text}");

    let other = text.replacen("format = 1", "format = 2", 1);
    assert!(SetRecord::parse(&other).is_err());
}

#[test]
fn set_folders_are_frozen() {
    let root = tempfile::tempdir().unwrap();
    let dir = set_dir(root.path(), "fixture");
    assert_eq!(dir, root.path().join("test-sets").join("fixture"));

    // A staging folder left by a failed run is replaced.
    fs::create_dir_all(dir.join(".1.staging")).unwrap();
    fs::write(dir.join(".1.staging").join("junk"), b"x").unwrap();

    let written = write_set(&dir, 1, b"parquet", "format = 1\n").expect("writes");
    assert_eq!(written, dir.join("1"));
    assert_eq!(fs::read(written.join(RECORDS_FILE)).unwrap(), b"parquet");
    assert_eq!(
        fs::read_to_string(written.join(SET_RECORD_FILE)).unwrap(),
        "format = 1\n"
    );
    assert!(!written.join("junk").exists());
    assert!(!dir.join(".1.staging").exists());

    let err = write_set(&dir, 1, b"other", "").unwrap_err();
    assert!(err.to_string().contains("frozen"), "{err}");
    assert_eq!(fs::read(written.join(RECORDS_FILE)).unwrap(), b"parquet");
}
