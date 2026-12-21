//! Converts Senzing's test set into the test-set format
//! (docs/spec/test-sets.md, "Senzing test set").

mod place;

#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::path::PathBuf;

use addrs_core::{LABEL_SET, Label};
use anyhow::{Context as _, bail};
use sha2::{Digest as _, Sha256};

pub use place::{Placed, place};

use crate::eval_data::{self, PinnedFile};
use crate::testset::{
    self, Counts, ExcludedCounts, ExcludedRecord, Input, Output, Reason, Record, SetRecord,
};

/// The set's ID, here and in `configs/eval-data.toml`.
pub const SET_ID: &str = "senzing-test";

/// The CSV's header, in order.
pub const COLUMNS: [&str; 21] = [
    "record_id",
    "full_address",
    "house",
    "house_number",
    "road",
    "po_box",
    "unit",
    "level",
    "staircase",
    "suburb",
    "city_district",
    "city",
    "state_district",
    "state",
    "postcode",
    "country",
    "world_region",
    "category",
    "near",
    "country_code",
    "source",
];

const RECORD_ID: usize = 0;
const FULL_ADDRESS: usize = 1;
const FIRST_LABEL: usize = 2;
const COUNTRY_CODE: usize = 19;
const SOURCE: usize = 20;

#[derive(Debug, Clone)]
pub struct Options {
    /// `$ADDRS_EVAL_DIR`: holds the input, and the set is written under it.
    pub eval_dir: PathBuf,
    /// `configs/eval-data.toml`.
    pub eval_data: PathBuf,
    pub set_version: u32,
}

/// What a conversion did, for the one-line report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub set_version: u32,
    pub dir: PathBuf,
    pub counts: Counts,
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let c = &self.counts;
        write!(
            f,
            "{SET_ID} {}: {} read, {} written, {} excluded",
            self.set_version,
            c.read,
            c.written,
            c.excluded.total()
        )?;
        let reasons: Vec<String> = c
            .excluded
            .iter()
            .map(|(reason, n)| format!("{n} {}", reason.as_str()))
            .collect();
        if !reasons.is_empty() {
            write!(f, " ({})", reasons.join(", "))?;
        }
        write!(
            f,
            ", {} tie_filled, {} countries",
            c.tie_filled, c.countries
        )
    }
}

/// Converts the pinned Senzing test set into
/// `$ADDRS_EVAL_DIR/test-sets/senzing-test/<version>/`.
pub fn run(opts: &Options) -> anyhow::Result<Summary> {
    let pinned = eval_data::pinned_file(&opts.eval_data, SET_ID)?;
    let path = opts.eval_dir.join(&pinned.set_id).join(&pinned.name);
    let set_dir = testset::set_dir(&opts.eval_dir, SET_ID);
    let version_dir = set_dir.join(opts.set_version.to_string());
    if version_dir.exists() {
        bail!(
            "{} already exists: set versions are frozen; pass a new --set-version",
            version_dir.display()
        );
    }
    let bytes = std::fs::read(&path).with_context(|| {
        format!(
            "failed to read {}; run `cargo xtask fetch-eval-data` first",
            path.display()
        )
    })?;
    check_pin(&pinned, &bytes).with_context(|| path.display().to_string())?;
    let rows = read_rows(&bytes).with_context(|| format!("invalid {}", path.display()))?;
    let (records, excluded) = convert(&rows, &pinned.license, opts.set_version);

    let parquet = testset::write_records(&records)?;
    let countries: BTreeSet<&str> = records
        .iter()
        .filter_map(|r| r.country.as_deref())
        .collect();
    let counts = Counts {
        read: rows.len() as u64,
        written: records.len() as u64,
        tie_filled: records.iter().filter(|r| is_tie_filled(r)).count() as u64,
        countries: countries.len() as u64,
        excluded: ExcludedCounts::of(&excluded),
    };
    let set_record = SetRecord {
        format: testset::FORMAT,
        id: SET_ID.to_owned(),
        version: opts.set_version,
        label_set: LABEL_SET,
        tool: concat!("addrs-eval ", env!("CARGO_PKG_VERSION")).to_owned(),
        publishable: false,
        input: Input {
            eval_set: pinned.set_id.clone(),
            file: pinned.relative_path(),
            source_version: pinned.set_version.clone(),
            size: pinned.size,
            sha256: pinned.sha256.clone(),
            license: pinned.license.clone(),
        },
        output: Output {
            file: testset::RECORDS_FILE.to_owned(),
            size: parquet.len() as u64,
            sha256: sha256_hex(&parquet),
        },
        counts: counts.clone(),
        excluded,
    };
    let dir = testset::write_set(&set_dir, opts.set_version, &parquet, &set_record.render()?)?;
    // Read the set back as any reader would: the records must survive the
    // round trip unchanged and pass the reader's checks.
    let written = testset::read_records(&dir.join(testset::RECORDS_FILE))?;
    if written != records {
        bail!(
            "{}: records read back differ from those written",
            dir.display()
        );
    }
    Ok(Summary {
        set_version: opts.set_version,
        dir,
        counts,
    })
}

fn is_tie_filled(record: &Record) -> bool {
    record.flags.iter().any(|f| f == testset::TIE_FILLED)
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn check_pin(pinned: &PinnedFile, bytes: &[u8]) -> anyhow::Result<()> {
    if bytes.len() as u64 != pinned.size {
        bail!(
            "size {} differs from the pinned {} in configs/eval-data.toml",
            bytes.len(),
            pinned.size
        );
    }
    let sha256 = sha256_hex(bytes);
    if sha256 != pinned.sha256 {
        bail!(
            "SHA-256 {sha256} differs from the pinned {} in configs/eval-data.toml",
            pinned.sha256
        );
    }
    Ok(())
}

/// One CSV row: the record's fields, unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub record_id: String,
    pub full_address: String,
    /// Non-empty label values, in libpostal's label order.
    pub labels: Vec<(Label, String)>,
    pub country_code: String,
    pub source: String,
}

/// Parses the CSV. Fails on a different header, a malformed row or a
/// repeated `record_id`.
pub fn read_rows(bytes: &[u8]) -> anyhow::Result<Vec<Row>> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bytes);
    let header = reader.headers().context("failed to read the header")?;
    if header.iter().ne(COLUMNS) {
        bail!(
            "header differs from the expected columns: {}",
            COLUMNS.join(",")
        );
    }
    let labels: Vec<Label> = COLUMNS[FIRST_LABEL..COUNTRY_CODE]
        .iter()
        .map(|name| name.parse::<Label>())
        .collect::<Result<_, _>>()?;
    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    for (index, result) in reader.records().enumerate() {
        let line = index + 2;
        let fields = result.with_context(|| format!("row on line {line}"))?;
        let field = |i: usize| fields.get(i).unwrap_or_default().to_owned();
        let record_id = field(RECORD_ID);
        if !seen.insert(record_id.clone()) {
            bail!("record_id {record_id:?} repeats (line {line})");
        }
        let mut values: Vec<(Label, String)> = labels
            .iter()
            .enumerate()
            .map(|(i, &label)| (label, field(FIRST_LABEL + i)))
            .filter(|(_, value)| !value.is_empty())
            .collect();
        values.sort_by_key(|&(label, _)| label);
        rows.push(Row {
            record_id,
            full_address: field(FULL_ADDRESS),
            labels: values,
            country_code: field(COUNTRY_CODE),
            source: field(SOURCE),
        });
    }
    Ok(rows)
}

/// Converts rows into records, in input order, and lists the rows left out.
pub fn convert(
    rows: &[Row],
    license: &str,
    set_version: u32,
) -> (Vec<Record>, Vec<ExcludedRecord>) {
    let mut records = Vec::new();
    let mut excluded = Vec::new();
    for row in rows {
        match convert_row(row) {
            Ok(placed) => records.push(Record {
                set_id: SET_ID.to_owned(),
                set_version,
                record_id: row.record_id.clone(),
                raw: row.full_address.clone(),
                spans: placed.spans,
                country: Some(row.country_code.to_ascii_uppercase()),
                language: None,
                origin: row.source.clone(),
                license: license.to_owned(),
                publishable: false,
                flags: if placed.tie_filled {
                    vec![testset::TIE_FILLED.to_owned()]
                } else {
                    Vec::new()
                },
            }),
            Err(reason) => excluded.push(ExcludedRecord {
                record_id: row.record_id.clone(),
                reason,
            }),
        }
    }
    (records, excluded)
}

fn convert_row(row: &Row) -> Result<Placed, Reason> {
    let code = row.country_code.as_bytes();
    if row.full_address.is_empty()
        || row.labels.is_empty()
        || !(code.len() == 2 && code.iter().all(u8::is_ascii_alphabetic))
    {
        return Err(Reason::InvalidField);
    }
    let labels: Vec<(Label, &str)> = row
        .labels
        .iter()
        .map(|(label, value)| (*label, value.as_str()))
        .collect();
    place(&row.full_address, &labels)
}
