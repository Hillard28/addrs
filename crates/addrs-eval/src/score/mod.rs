//! Scores a model's predictions on a test set (decision log: "How
//! evaluation reports score parses and measure speed").
//!
//! - Expected and predicted spans are both trimmed of leading and trailing
//!   whitespace, punctuation (except the number signs `#` and `＃`, which are
//!   [content](crate::unicode::KEPT_PUNCTUATION)) and
//!   [postal marks](crate::unicode::POSTAL_MARKS) (`〒`, `〶`); a span with
//!   nothing left is dropped.
//! - A predicted span counts only if its label, start and end all equal an
//!   expected span's.
//! - A record is a full parse when its predicted spans equal its expected
//!   spans, nothing was left unplaced and the parser did not fail.
//! - Token-level accuracy compares the label of each [token](tokens) (the
//!   label of the span holding its first code point, or none).

mod tokens;

use std::collections::BTreeMap;

use addrs_core::Label;
use serde::Serialize;

pub use self::tokens::tokens;
use crate::testset::{Record, Span, TIE_FILLED, Text};
use crate::unicode::is_trimmed;

/// What a model returned for one record.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prediction {
    /// Placed spans, sorted by `start`, not overlapping.
    pub spans: Vec<Span>,
    /// Labels of output parts that could not be placed in `raw`. Each
    /// counts as a false positive.
    pub unplaced: Vec<Label>,
    /// The parser returned nothing for this record.
    pub failed: bool,
}

/// Span counts for one label.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct LabelCounts {
    pub true_positives: u64,
    pub false_positives: u64,
    pub false_negatives: u64,
}

impl LabelCounts {
    /// Expected spans of this label.
    pub fn support(&self) -> u64 {
        self.true_positives + self.false_negatives
    }

    /// `None` when nothing was predicted.
    pub fn precision(&self) -> Option<f64> {
        ratio(
            self.true_positives,
            self.true_positives + self.false_positives,
        )
    }

    /// `None` when nothing was expected.
    pub fn recall(&self) -> Option<f64> {
        ratio(self.true_positives, self.support())
    }

    /// `2·TP / (2·TP + FP + FN)`; `None` when nothing was predicted or
    /// expected.
    pub fn f1(&self) -> Option<f64> {
        ratio(
            2 * self.true_positives,
            2 * self.true_positives + self.false_positives + self.false_negatives,
        )
    }

    fn add(&mut self, other: &Self) {
        self.true_positives += other.true_positives;
        self.false_positives += other.false_positives;
        self.false_negatives += other.false_negatives;
    }
}

/// Totals over a group of records.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally {
    pub records: u64,
    pub full_parses: u64,
    pub tokens: u64,
    pub tokens_correct: u64,
    /// Indexed like [`Label::ALL`].
    pub labels: [LabelCounts; 20],
}

impl Tally {
    pub fn full_parse_accuracy(&self) -> Option<f64> {
        ratio(self.full_parses, self.records)
    }

    pub fn token_accuracy(&self) -> Option<f64> {
        ratio(self.tokens_correct, self.tokens)
    }

    /// Counts summed over all labels (micro average).
    pub fn overall(&self) -> LabelCounts {
        let mut total = LabelCounts::default();
        for counts in &self.labels {
            total.add(counts);
        }
        total
    }

    pub fn label(&self, label: Label) -> &LabelCounts {
        &self.labels[label_index(label)]
    }

    fn add(&mut self, record: &RecordScore) {
        self.records += 1;
        self.full_parses += u64::from(record.full_parse);
        self.tokens += record.tokens;
        self.tokens_correct += record.tokens_correct;
        for (total, counts) in self.labels.iter_mut().zip(&record.labels) {
            total.add(counts);
        }
    }
}

/// Scores of one record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordScore {
    pub full_parse: bool,
    pub tokens: u64,
    pub tokens_correct: u64,
    pub labels: [LabelCounts; 20],
}

/// Scores of a whole set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetScores {
    pub all: Tally,
    /// The set without records flagged `tie_filled`.
    pub without_tie_filled: Tally,
    /// By country code; records without one under [`NO_COUNTRY`].
    pub countries: BTreeMap<String, Tally>,
}

/// The country key of records with no country.
pub const NO_COUNTRY: &str = "none";

/// Scores `predictions[i]` against `records[i]`.
///
/// # Panics
///
/// Never: the two slices are zipped, and the caller checks they have the
/// same length.
pub fn score_set(records: &[Record], predictions: &[Prediction]) -> SetScores {
    let mut scores = SetScores::default();
    for (record, prediction) in records.iter().zip(predictions) {
        let score = score_record(record, prediction);
        scores.all.add(&score);
        if !record.flags.iter().any(|f| f == TIE_FILLED) {
            scores.without_tie_filled.add(&score);
        }
        let country = record.country.as_deref().unwrap_or(NO_COUNTRY);
        scores
            .countries
            .entry(country.to_owned())
            .or_default()
            .add(&score);
    }
    scores
}

/// Scores one record.
pub fn score_record(record: &Record, prediction: &Prediction) -> RecordScore {
    let text = Text::new(&record.raw);
    let expected = trimmed(&text, &record.spans);
    let predicted = trimmed(&text, &prediction.spans);

    let mut labels = [LabelCounts::default(); 20];
    for span in &predicted {
        let counts = &mut labels[label_index(span.label)];
        if expected.contains(span) {
            counts.true_positives += 1;
        } else {
            counts.false_positives += 1;
        }
    }
    for span in &expected {
        if !predicted.contains(span) {
            labels[label_index(span.label)].false_negatives += 1;
        }
    }
    for &label in &prediction.unplaced {
        labels[label_index(label)].false_positives += 1;
    }

    let full_parse = !prediction.failed && prediction.unplaced.is_empty() && expected == predicted;

    let toks = tokens(&text);
    let tokens_correct = toks
        .iter()
        .filter(|&&(start, _)| label_at(&expected, start) == label_at(&predicted, start))
        .count();

    RecordScore {
        full_parse,
        tokens: toks.len() as u64,
        tokens_correct: tokens_correct as u64,
        labels,
    }
}

/// Spans trimmed of leading and trailing whitespace, punctuation and postal
/// marks, empty ones dropped, sorted by start.
pub fn trimmed(text: &Text<'_>, spans: &[Span]) -> Vec<Span> {
    let chars = text.chars();
    let mut out: Vec<Span> = spans
        .iter()
        .filter_map(|span| {
            let mut start = (span.start as usize).min(chars.len());
            let mut end = (span.end as usize).min(chars.len());
            while start < end && is_trimmed(chars[start]) {
                start += 1;
            }
            while end > start && is_trimmed(chars[end - 1]) {
                end -= 1;
            }
            (start < end).then_some(Span {
                label: span.label,
                start: start as u32,
                end: end as u32,
            })
        })
        .collect();
    out.sort_by_key(|s| (s.start, s.end));
    out
}

/// The label of the span holding code point `at`, if any.
fn label_at(spans: &[Span], at: u32) -> Option<Label> {
    spans
        .iter()
        .find(|s| s.start <= at && at < s.end)
        .map(|s| s.label)
}

/// The position of `label` in [`Label::ALL`].
pub fn label_index(label: Label) -> usize {
    Label::ALL
        .iter()
        .position(|&l| l == label)
        .unwrap_or_default()
}

fn ratio(numerator: u64, denominator: u64) -> Option<f64> {
    (denominator > 0).then_some(numerator as f64 / denominator as f64)
}

#[cfg(test)]
mod tests;
