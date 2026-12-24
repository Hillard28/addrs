//! Evaluation reports, as JSON and Markdown.
//!
//! A report holds numbers, set and model versions, and record IDs only:
//! never address text. The JSON format (`format = 1`) is described by the
//! types below; it becomes a spec in `docs/spec/` before a quality gate
//! reads it (#42).
//!
//! JSON fields:
//!
//! - `format`, `tool`: this format's version (`1`) and the program that
//!   wrote the report.
//! - `test_set`: the set and version scored, its license, how many records
//!   were scored, excluded (by reason) and flagged `tie_filled`.
//! - `libpostal`: the libpostal build, as the eval manifest names it.
//! - `models[]`: per model, its versions and license, `size` (bytes on
//!   disk), `load` (seconds: `first_run`, cache state unknown, and `warm`),
//!   `speed` (one thread, time inside the parse call), `peak_memory_bytes`,
//!   `alignment` (records with a part that could not be placed), `failures`
//!   (records the parser returned nothing for), `accuracy` (`all` and
//!   `without_tie_filled`) and `countries`.
//!
//! Ratios are between 0 and 1, or null when undefined (nothing predicted or
//! expected).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use addrs_core::Label;
use serde::Serialize;

use crate::score::{LabelCounts, SetScores, Tally};

/// The JSON report format written by this code.
pub const FORMAT: u32 = 1;

/// Share of records with an unplaced part above which the alignment must be
/// investigated before a baseline is recorded.
pub const UNPLACED_LIMIT: f64 = 0.01;

/// How many example record IDs a report lists.
pub const EXAMPLES: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub format: u32,
    pub tool: String,
    pub test_set: TestSetInfo,
    pub libpostal: Option<String>,
    pub models: Vec<ModelReport>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TestSetInfo {
    pub id: String,
    pub version: u32,
    pub label_set: u32,
    pub license: String,
    /// Records scored: the set's written records.
    pub records: u64,
    /// Records left out of the set, by reason code.
    pub excluded: BTreeMap<String, u64>,
    pub tie_filled: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelReport {
    /// The model's set ID in the eval manifest.
    pub id: String,
    pub name: String,
    pub version: String,
    pub license: String,
    pub files: Vec<FileVersion>,
    pub size: Size,
    pub load: Load,
    pub speed: Speed,
    pub peak_memory_bytes: Option<u64>,
    pub alignment: Alignment,
    pub failures: Failures,
    pub accuracy: Accuracy,
    pub countries: Vec<CountryScores>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileVersion {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Size {
    /// The whole installed data folder.
    pub data_dir_bytes: u64,
    /// Its `address_parser/` folder.
    pub parser_dir_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Load {
    /// The first load, in its own process; page cache state unknown.
    pub first_run_seconds: f64,
    /// The second load, in another process, straight after the first.
    pub warm_seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Speed {
    /// Records the parser returned a result for.
    pub records: u64,
    /// Total time inside the parse call.
    pub parse_seconds: f64,
    pub records_per_second: Option<f64>,
    pub median_microseconds: Option<f64>,
    pub p99_microseconds: Option<f64>,
}

impl Speed {
    /// From the time of each parse, in nanoseconds. Percentiles use the
    /// nearest-rank method.
    pub fn from_nanos(nanos: &[u64]) -> Self {
        let mut sorted = nanos.to_vec();
        sorted.sort_unstable();
        let total: u64 = sorted.iter().sum();
        let rank = |p: f64| -> Option<f64> {
            if sorted.is_empty() {
                return None;
            }
            let index = ((p * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len()) - 1;
            Some(sorted[index] as f64 / 1e3)
        };
        let parse_seconds = total as f64 / 1e9;
        Self {
            records: sorted.len() as u64,
            parse_seconds,
            records_per_second: (total > 0).then_some(sorted.len() as f64 / parse_seconds),
            median_microseconds: rank(0.5),
            p99_microseconds: rank(0.99),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Alignment {
    pub records_with_unplaced: u64,
    pub components_unplaced: u64,
    /// `records_with_unplaced` over the records scored.
    pub records_share: Option<f64>,
    /// `records_share` is above [`UNPLACED_LIMIT`].
    pub over_limit: bool,
    pub example_record_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failures {
    pub records: u64,
    pub example_record_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Accuracy {
    pub all: Scores,
    pub without_tie_filled: Scores,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Scores {
    pub records: u64,
    pub full_parses: u64,
    pub full_parse_accuracy: Option<f64>,
    pub tokens: u64,
    pub tokens_correct: u64,
    pub token_accuracy: Option<f64>,
    /// Summed over all labels (micro average).
    pub overall: LabelScores,
    /// Every label, in label-set order.
    pub labels: Vec<LabelScores>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LabelScores {
    /// A label, or `all` for the overall row.
    pub label: String,
    pub support: u64,
    pub true_positives: u64,
    pub false_positives: u64,
    pub false_negatives: u64,
    pub precision: Option<f64>,
    pub recall: Option<f64>,
    pub f1: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CountryScores {
    /// ISO 3166-1 alpha-2 code, or `none`.
    pub country: String,
    pub records: u64,
    pub full_parse_accuracy: Option<f64>,
    pub token_accuracy: Option<f64>,
    pub f1: Option<f64>,
}

impl LabelScores {
    fn new(label: &str, counts: &LabelCounts) -> Self {
        Self {
            label: label.to_owned(),
            support: counts.support(),
            true_positives: counts.true_positives,
            false_positives: counts.false_positives,
            false_negatives: counts.false_negatives,
            precision: counts.precision(),
            recall: counts.recall(),
            f1: counts.f1(),
        }
    }
}

impl Scores {
    pub fn from_tally(tally: &Tally) -> Self {
        Self {
            records: tally.records,
            full_parses: tally.full_parses,
            full_parse_accuracy: tally.full_parse_accuracy(),
            tokens: tally.tokens,
            tokens_correct: tally.tokens_correct,
            token_accuracy: tally.token_accuracy(),
            overall: LabelScores::new("all", &tally.overall()),
            labels: Label::ALL
                .iter()
                .map(|&label| LabelScores::new(label.as_str(), tally.label(label)))
                .collect(),
        }
    }
}

impl Accuracy {
    pub fn from_scores(scores: &SetScores) -> Self {
        Self {
            all: Scores::from_tally(&scores.all),
            without_tie_filled: Scores::from_tally(&scores.without_tie_filled),
        }
    }
}

/// Countries by record count, largest first, then by code.
pub fn countries(scores: &SetScores) -> Vec<CountryScores> {
    let mut out: Vec<CountryScores> = scores
        .countries
        .iter()
        .map(|(country, tally)| CountryScores {
            country: country.clone(),
            records: tally.records,
            full_parse_accuracy: tally.full_parse_accuracy(),
            token_accuracy: tally.token_accuracy(),
            f1: tally.overall().f1(),
        })
        .collect();
    out.sort_by(|a, b| b.records.cmp(&a.records).then(a.country.cmp(&b.country)));
    out
}

impl Report {
    pub fn to_json(&self) -> anyhow::Result<String> {
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        Ok(text)
    }

    pub fn to_markdown(&self) -> String {
        let mut md = String::new();
        let set = &self.test_set;
        let _ = writeln!(md, "# Evaluation on {} version {}\n", set.id, set.version);
        let excluded_total: u64 = set.excluded.values().sum();
        let reasons = set
            .excluded
            .iter()
            .map(|(reason, n)| format!("{n} {reason}"))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            md,
            "- Test set: `{}` version {}, label set {}. {} records scored; {} excluded{}; {} flagged `tie_filled`.",
            set.id,
            set.version,
            set.label_set,
            set.records,
            excluded_total,
            if reasons.is_empty() {
                String::new()
            } else {
                format!(" ({reasons})")
            },
            set.tie_filled
        );
        let _ = writeln!(md, "- Test set license: {}", set.license);
        if let Some(libpostal) = &self.libpostal {
            let _ = writeln!(md, "- libpostal: {libpostal}");
        }
        let _ = writeln!(md, "- Written by {}.", self.tool);

        md.push_str("\n## Models\n\n| Model | Name | Version | Files | License |\n| --- | --- | --- | --- | --- |\n");
        for m in &self.models {
            let files = m
                .files
                .iter()
                .map(|f| format!("{} {}", f.name, f.version))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(
                md,
                "| `{}` | {} | {} | {} | {} |",
                m.id,
                m.name,
                m.version,
                files,
                m.license.replace('|', "\\|")
            );
        }

        md.push_str(
            "\n## Accuracy\n\nSpans match on label and exact range, after trimming whitespace, punctuation (except # and ＃) and postal marks (〒 〶) from both ends.\n\n\
             | Model | Full parse | Full parse, without `tie_filled` | Precision | Recall | F1 | Token accuracy |\n\
             | --- | ---: | ---: | ---: | ---: | ---: | ---: |\n",
        );
        for m in &self.models {
            let (all, no_ties) = (&m.accuracy.all, &m.accuracy.without_tie_filled);
            let _ = writeln!(
                md,
                "| `{}` | {} ({}/{}) | {} ({}/{}) | {} | {} | {} | {} |",
                m.id,
                pct(all.full_parse_accuracy),
                all.full_parses,
                all.records,
                pct(no_ties.full_parse_accuracy),
                no_ties.full_parses,
                no_ties.records,
                pct(all.overall.precision),
                pct(all.overall.recall),
                pct(all.overall.f1),
                pct(all.token_accuracy),
            );
        }

        md.push_str(
            "\n## Speed and size\n\nOne thread; time inside the parse call. Load times come from two processes run one after the other.\n\n\
             | Model | Records/s | Median | p99 | Load, first run (cache state unknown) | Load, warm | Peak memory | Data folder | Parser folder |\n\
             | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n",
        );
        for m in &self.models {
            let _ = writeln!(
                md,
                "| `{}` | {} | {} | {} | {:.2} s | {:.2} s | {} | {} | {} |",
                m.id,
                m.speed
                    .records_per_second
                    .map_or_else(dash, |r| format!("{r:.0}")),
                micros(m.speed.median_microseconds),
                micros(m.speed.p99_microseconds),
                m.load.first_run_seconds,
                m.load.warm_seconds,
                m.peak_memory_bytes.map_or_else(dash, bytes),
                bytes(m.size.data_dir_bytes),
                bytes(m.size.parser_dir_bytes),
            );
        }

        md.push_str(
            "\n## Alignment and failures\n\nParts of a model's output that could not be lined up with the address count as false positives and make the record wrong.\n\n\
             | Model | Records with an unplaced part | Parts unplaced | Share of records | Records the parser failed on |\n\
             | --- | ---: | ---: | ---: | ---: |\n",
        );
        for m in &self.models {
            let _ = writeln!(
                md,
                "| `{}` | {} | {} | {} | {} |",
                m.id,
                m.alignment.records_with_unplaced,
                m.alignment.components_unplaced,
                pct(m.alignment.records_share),
                m.failures.records,
            );
        }
        for m in &self.models {
            if m.alignment.over_limit {
                let _ = writeln!(
                    md,
                    "\n**Warning:** more than {:.0}% of records have a part of `{}`'s output that could not be placed. Investigate the alignment before recording a baseline.",
                    UNPLACED_LIMIT * 100.0,
                    m.id
                );
            }
            if !m.alignment.example_record_ids.is_empty() {
                let _ = writeln!(
                    md,
                    "\nRecords with an unplaced part, `{}` (examples): {}",
                    m.id,
                    ids(&m.alignment.example_record_ids)
                );
            }
            if !m.failures.example_record_ids.is_empty() {
                let _ = writeln!(
                    md,
                    "\nRecords `{}` failed on (examples): {}",
                    m.id,
                    ids(&m.failures.example_record_ids)
                );
            }
        }

        self.label_table(&mut md);
        self.country_table(&mut md);
        md
    }

    fn label_table(&self, md: &mut String) {
        md.push_str("\n## Per label (whole set)\n\nPrecision / recall / F1. Support is the number of expected spans.\n\n| Label | Support |");
        for m in &self.models {
            let _ = write!(md, " `{}` |", m.id);
        }
        md.push_str("\n| --- | ---: |");
        md.push_str(&" ---: |".repeat(self.models.len()));
        md.push('\n');
        for (index, label) in Label::ALL.iter().enumerate() {
            let rows: Vec<&LabelScores> = self
                .models
                .iter()
                .map(|m| &m.accuracy.all.labels[index])
                .collect();
            let support = rows.first().map_or(0, |r| r.support);
            if support == 0 && rows.iter().all(|r| r.false_positives == 0) {
                continue;
            }
            let _ = write!(md, "| {} | {support} |", label.as_str());
            for row in rows {
                let _ = write!(
                    md,
                    " {} / {} / {} |",
                    pct(row.precision),
                    pct(row.recall),
                    pct(row.f1)
                );
            }
            md.push('\n');
        }
    }

    fn country_table(&self, md: &mut String) {
        md.push_str("\n## Per country (whole set)\n\nFull-parse accuracy, then F1.\n\n| Country | Records |");
        for m in &self.models {
            let _ = write!(md, " `{}` |", m.id);
        }
        md.push_str("\n| --- | ---: |");
        md.push_str(&" ---: |".repeat(self.models.len()));
        md.push('\n');
        let Some(first) = self.models.first() else {
            return;
        };
        for country in &first.countries {
            let _ = write!(md, "| {} | {} |", country.country, country.records);
            for m in &self.models {
                let row = m.countries.iter().find(|c| c.country == country.country);
                let _ = write!(
                    md,
                    " {} / {} |",
                    pct(row.and_then(|r| r.full_parse_accuracy)),
                    pct(row.and_then(|r| r.f1))
                );
            }
            md.push('\n');
        }
    }
}

fn dash() -> String {
    "—".to_owned()
}

fn pct(value: Option<f64>) -> String {
    value.map_or_else(dash, |v| format!("{:.2}%", v * 100.0))
}

fn micros(value: Option<f64>) -> String {
    value.map_or_else(dash, |v| format!("{v:.1} µs"))
}

/// Decimal units, as libpostal states its model size.
fn bytes(n: u64) -> String {
    let n = n as f64;
    if n >= 1e9 {
        format!("{:.2} GB", n / 1e9)
    } else if n >= 1e6 {
        format!("{:.1} MB", n / 1e6)
    } else if n >= 1e3 {
        format!("{:.1} kB", n / 1e3)
    } else {
        format!("{n} B")
    }
}

fn ids(list: &[String]) -> String {
    list.iter()
        .map(|id| format!("`{id}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_percentiles_use_nearest_rank() {
        let nanos: Vec<u64> = (1..=100).map(|n| n * 1000).collect();
        let speed = Speed::from_nanos(&nanos);
        assert_eq!(speed.records, 100);
        assert_eq!(speed.median_microseconds, Some(50.0));
        assert_eq!(speed.p99_microseconds, Some(99.0));
        assert!((speed.parse_seconds - 0.00505).abs() < 1e-12);
        let empty = Speed::from_nanos(&[]);
        assert_eq!(empty.records_per_second, None);
        assert_eq!(empty.median_microseconds, None);
    }

    #[test]
    fn byte_units() {
        assert_eq!(bytes(999), "999 B");
        assert_eq!(bytes(752_483_239), "752.5 MB");
        assert_eq!(bytes(1_840_000_000), "1.84 GB");
    }
}
