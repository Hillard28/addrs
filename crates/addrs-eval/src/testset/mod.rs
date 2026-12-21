//! The test-set format (docs/spec/test-sets.md): records with character
//! ranges per label, the set record `test-set.toml`, and frozen set folders.

mod folder;
mod records;
mod set_record;
mod text;

#[cfg(test)]
mod tests;

use addrs_core::Label;

pub use folder::{set_dir, write_set};
pub use records::{read_records, write_records};
pub use set_record::{Counts, ExcludedCounts, ExcludedRecord, Input, Output, Reason, SetRecord};
pub use text::Text;

/// Version of `test-set.toml` this code reads and writes.
pub const FORMAT: u32 = 1;

/// The Parquet file in a set version folder.
pub const RECORDS_FILE: &str = "records.zstd.parquet";

/// The set record in a set version folder.
pub const SET_RECORD_FILE: &str = "test-set.toml";

/// Flag: one value sat under two or more labels, and label order decided
/// which occurrence is which.
pub const TIE_FILLED: &str = "tie_filled";

/// A labelled range of a record's `raw` string, in code points, 0-based and
/// end-exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub label: Label,
    pub start: u32,
    pub end: u32,
}

/// One test-set record: one row of `records.zstd.parquet`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub set_id: String,
    pub set_version: u32,
    pub record_id: String,
    pub raw: String,
    pub spans: Vec<Span>,
    pub country: Option<String>,
    pub language: Option<String>,
    pub origin: String,
    pub license: String,
    pub publishable: bool,
    pub flags: Vec<String>,
}

impl Record {
    /// Checks the record against the spec: a non-empty `raw`, the span rules,
    /// an uppercase two-letter country and sorted flags.
    pub fn check(&self) -> Result<(), RecordError> {
        if self.raw.is_empty() {
            return Err(RecordError::EmptyRaw);
        }
        check_spans(&Text::new(&self.raw), &self.spans)?;
        if let Some(country) = &self.country
            && !(country.len() == 2 && country.bytes().all(|b| b.is_ascii_uppercase()))
        {
            return Err(RecordError::Country(country.clone()));
        }
        if !self.flags.is_sorted() {
            return Err(RecordError::FlagsUnsorted);
        }
        Ok(())
    }

    /// The text a span covers, or `None` if the span is out of bounds.
    pub fn span_text(&self, span: &Span) -> Option<&str> {
        Text::new(&self.raw).slice(span.start, span.end)
    }
}

/// Why a record breaks the spec.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RecordError {
    #[error("raw is empty")]
    EmptyRaw,
    #[error(transparent)]
    Span(#[from] SpanError),
    #[error("country {0:?} is not an uppercase ISO 3166-1 alpha-2 code")]
    Country(String),
    #[error("flags are not sorted")]
    FlagsUnsorted,
}

/// Why a record's spans break the span rules.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SpanError {
    #[error("no spans")]
    NoSpans,
    #[error("span {index} ({label} {start}..{end}) is empty or past the end ({len} code points)")]
    OutOfBounds {
        index: usize,
        label: Label,
        start: u32,
        end: u32,
        len: usize,
    },
    #[error("span {index} ({label} {start}..{end}) does not start and end on grapheme boundaries")]
    NotGraphemeBoundary {
        index: usize,
        label: Label,
        start: u32,
        end: u32,
    },
    #[error("span {index} ({label} {start}..{end}) begins or ends with whitespace")]
    Whitespace {
        index: usize,
        label: Label,
        start: u32,
        end: u32,
    },
    #[error("span {index} starts before the previous span ends")]
    Overlap { index: usize },
}

/// Checks spans against the span rules: in bounds, on grapheme cluster
/// boundaries, no whitespace at either end, sorted, not overlapping, at
/// least one. Labels are checked by the type.
pub fn check_spans(text: &Text<'_>, spans: &[Span]) -> Result<(), SpanError> {
    if spans.is_empty() {
        return Err(SpanError::NoSpans);
    }
    let mut previous_end = 0;
    for (index, span) in spans.iter().enumerate() {
        let &Span { label, start, end } = span;
        let (s, e) = (start as usize, end as usize);
        if s >= e || e > text.len() {
            return Err(SpanError::OutOfBounds {
                index,
                label,
                start,
                end,
                len: text.len(),
            });
        }
        if !text.is_boundary(s) || !text.is_boundary(e) {
            return Err(SpanError::NotGraphemeBoundary {
                index,
                label,
                start,
                end,
            });
        }
        let space = |at: usize| text.char(at).is_none_or(char::is_whitespace);
        if space(s) || space(e - 1) {
            return Err(SpanError::Whitespace {
                index,
                label,
                start,
                end,
            });
        }
        if index > 0 && start < previous_end {
            return Err(SpanError::Overlap { index });
        }
        previous_end = end;
    }
    Ok(())
}
