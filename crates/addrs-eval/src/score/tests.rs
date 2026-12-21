use proptest::prelude::*;

use super::*;
use Label::*;

fn span(label: Label, start: u32, end: u32) -> Span {
    Span { label, start, end }
}

fn record(id: &str, raw: &str, spans: Vec<Span>, country: Option<&str>, tie: bool) -> Record {
    Record {
        set_id: "fixture".into(),
        set_version: 1,
        record_id: id.into(),
        raw: raw.into(),
        spans,
        country: country.map(str::to_owned),
        language: None,
        origin: "made-up".into(),
        license: "CC0-1.0".into(),
        publishable: true,
        flags: if tie { vec![TIE_FILLED.into()] } else { vec![] },
    }
}

fn predicted(spans: Vec<Span>) -> Prediction {
    Prediction {
        spans,
        ..Prediction::default()
    }
}

/// "12 Oak St., Elmton"
fn oak() -> Record {
    record(
        "r1",
        "12 Oak St., Elmton",
        vec![
            span(HouseNumber, 0, 2),
            span(Road, 3, 10),
            span(City, 12, 18),
        ],
        Some("US"),
        false,
    )
}

#[test]
fn trimming_applies_to_both_sides() {
    let text = Text::new("12 Oak St., Elmton");
    // A predicted road that takes the comma and space along, and an
    // expected road that ends with a period, trim to the same range.
    assert_eq!(trimmed(&text, &[span(Road, 3, 12)]), [span(Road, 3, 9)]);
    assert_eq!(trimmed(&text, &[span(Road, 3, 10)]), [span(Road, 3, 9)]);
    // Nothing left: dropped.
    assert!(trimmed(&text, &[span(Road, 9, 12)]).is_empty());
}

#[test]
fn postal_marks_are_trimmed_but_other_symbols_are_content() {
    // A model that keeps 〒 in the postcode matches an expected postcode
    // without it, and the other way round.
    let jp = record(
        "jp",
        "〒150-0001 東京都",
        vec![span(Postcode, 1, 9), span(State, 10, 13)],
        Some("JP"),
        false,
    );
    let with_mark = predicted(vec![span(Postcode, 0, 9), span(State, 10, 13)]);
    assert!(score_record(&jp, &with_mark).full_parse);
    let circled = Text::new("〶123-4567");
    assert_eq!(
        trimmed(&circled, &[span(Postcode, 0, 9)]),
        [span(Postcode, 1, 9)]
    );

    // "#", "＃" and "№" are content: "#5" is a unit, not "5". "#" is
    // punctuation (Po), kept by name; "№" is a symbol, never trimmed.
    let text = Text::new("#5 ＃6 №7");
    assert_eq!(trimmed(&text, &[span(Unit, 0, 2)]), [span(Unit, 0, 2)]);
    assert_eq!(trimmed(&text, &[span(Unit, 3, 5)]), [span(Unit, 3, 5)]);
    assert_eq!(trimmed(&text, &[span(Unit, 6, 8)]), [span(Unit, 6, 8)]);
    // A model that drops the "#" misses the span.
    let unit = record("u", "#5", vec![span(Unit, 0, 2)], None, false);
    assert!(!score_record(&unit, &predicted(vec![span(Unit, 1, 2)])).full_parse);
}

#[test]
fn a_perfect_prediction_is_a_full_parse() {
    let r = oak();
    let score = score_record(&r, &predicted(r.spans.clone()));
    assert!(score.full_parse);
    assert_eq!(score.tokens, 4);
    assert_eq!(score.tokens_correct, 4);
    assert_eq!(score.labels[label_index(Road)].true_positives, 1);
}

#[test]
fn punctuation_differences_do_not_count() {
    let r = oak();
    let p = predicted(vec![
        span(HouseNumber, 0, 2),
        span(Road, 3, 11),
        span(City, 12, 18),
    ]);
    assert!(score_record(&r, &p).full_parse);
}

#[test]
fn a_wrong_boundary_is_one_false_positive_and_one_false_negative() {
    let r = oak();
    // "12 Oak" as house number, "St." as road.
    let p = predicted(vec![
        span(HouseNumber, 0, 6),
        span(Road, 7, 10),
        span(City, 12, 18),
    ]);
    let score = score_record(&r, &p);
    assert!(!score.full_parse);
    let hn = score.labels[label_index(HouseNumber)];
    assert_eq!(
        (hn.true_positives, hn.false_positives, hn.false_negatives),
        (0, 1, 1)
    );
    let road = score.labels[label_index(Road)];
    assert_eq!(
        (
            road.true_positives,
            road.false_positives,
            road.false_negatives
        ),
        (0, 1, 1)
    );
    // Tokens: 12 ✓, Oak ✗ (house_number vs road), St ✓, Elmton ✓.
    assert_eq!((score.tokens, score.tokens_correct), (4, 3));
}

#[test]
fn labelling_unlabelled_text_is_an_extra_span() {
    let r = record(
        "r2",
        "Attn Bo, 4 Elm Rd",
        vec![span(HouseNumber, 9, 10), span(Road, 11, 17)],
        None,
        false,
    );
    let mut spans = r.spans.clone();
    spans.insert(0, span(House, 0, 7));
    let score = score_record(&r, &predicted(spans));
    assert!(!score.full_parse);
    assert_eq!(score.labels[label_index(House)].false_positives, 1);
}

#[test]
fn unplaced_parts_and_failures_are_never_full_parses() {
    let r = oak();
    let mut p = predicted(r.spans.clone());
    p.unplaced = vec![State];
    let score = score_record(&r, &p);
    assert!(!score.full_parse);
    assert_eq!(score.labels[label_index(State)].false_positives, 1);

    let failed = Prediction {
        failed: true,
        ..Prediction::default()
    };
    let score = score_record(&r, &failed);
    assert!(!score.full_parse);
    assert_eq!(score.tokens_correct, 0);
}

#[test]
fn set_scores_split_ties_and_countries() {
    let r1 = oak();
    let r2 = record(
        "r2",
        "Madrid Madrid",
        vec![span(City, 0, 6), span(State, 7, 13)],
        Some("ES"),
        true,
    );
    let r3 = record("r3", "Elm", vec![span(Road, 0, 3)], None, false);
    let records = vec![r1.clone(), r2.clone(), r3];
    let predictions = vec![
        predicted(r1.spans.clone()),
        predicted(vec![span(State, 0, 6), span(City, 7, 13)]),
        Prediction::default(),
    ];
    let scores = score_set(&records, &predictions);
    assert_eq!(scores.all.records, 3);
    assert_eq!(scores.all.full_parses, 1);
    assert_eq!(scores.without_tie_filled.records, 2);
    assert_eq!(scores.without_tie_filled.full_parses, 1);
    assert_eq!(
        scores.countries.keys().collect::<Vec<_>>(),
        ["ES", "US", NO_COUNTRY]
    );
    assert_eq!(scores.countries["US"].full_parse_accuracy(), Some(1.0));
    assert_eq!(
        scores.countries[NO_COUNTRY].full_parse_accuracy(),
        Some(0.0)
    );

    let overall = scores.all.overall();
    assert_eq!(overall.true_positives, 3);
    assert_eq!(overall.false_positives, 2);
    assert_eq!(overall.false_negatives, 3);
    assert_eq!(overall.precision(), Some(0.6));
    assert_eq!(overall.recall(), Some(0.5));
    assert_eq!(overall.f1(), Some(6.0 / 11.0));
}

#[test]
fn undefined_ratios_are_none() {
    let empty = LabelCounts::default();
    assert_eq!(empty.precision(), None);
    assert_eq!(empty.recall(), None);
    assert_eq!(empty.f1(), None);
    assert_eq!(Tally::default().full_parse_accuracy(), None);
}

fn arb_record() -> impl Strategy<Value = (Record, Vec<Span>)> {
    // Words separated by single spaces; each word may get a label.
    (
        proptest::collection::vec(("[a-zA-Z0-9]{1,6}", proptest::option::of(0usize..20)), 1..8),
        proptest::collection::vec((0usize..20, 0u32..40, 0u32..40), 0..6),
    )
        .prop_map(|(words, noise)| {
            let mut raw = String::new();
            let mut spans = Vec::new();
            for (word, label) in &words {
                if !raw.is_empty() {
                    raw.push(' ');
                }
                let start = raw.chars().count() as u32;
                raw.push_str(word);
                if let Some(index) = label {
                    let end = raw.chars().count() as u32;
                    spans.push(span(Label::ALL[*index], start, end));
                }
            }
            if spans.is_empty() {
                let end = words[0].0.chars().count() as u32;
                spans.push(span(Road, 0, end));
            }
            let noisy = noise
                .into_iter()
                .map(|(index, a, b)| span(Label::ALL[index], a.min(b), a.max(b)))
                .collect();
            (record("p", &raw, spans, Some("US"), false), noisy)
        })
}

proptest! {
    #[test]
    fn perfect_predictions_score_one((r, _) in arb_record()) {
        let scores = score_set(std::slice::from_ref(&r), &[predicted(r.spans.clone())]);
        prop_assert_eq!(scores.all.full_parse_accuracy(), Some(1.0));
        prop_assert_eq!(scores.all.token_accuracy(), Some(1.0));
        prop_assert_eq!(scores.all.overall().f1(), Some(1.0));
    }

    #[test]
    fn scores_stay_between_zero_and_one((r, noisy) in arb_record()) {
        let scores = score_set(std::slice::from_ref(&r), &[predicted(noisy)]);
        let overall = scores.all.overall();
        for value in [
            scores.all.full_parse_accuracy(),
            scores.all.token_accuracy(),
            overall.precision(),
            overall.recall(),
            overall.f1(),
        ]
        .into_iter()
        .flatten()
        {
            prop_assert!((0.0..=1.0).contains(&value));
        }
        prop_assert!(scores.all.tokens_correct <= scores.all.tokens);
    }
}
