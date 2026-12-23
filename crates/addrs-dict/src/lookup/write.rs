//! Writes lookup files. The layout is in the documentation of
//! [`lookup`](super).

use std::collections::BTreeMap;
use std::num::TryFromIntError;

use addrs_core::normalize::MATCH_FORM_VERSION;
use toml::Value;

use super::{
    ALSO_LITERAL, BODY_VERSION, CONTAINER_VERSION, Header, IS_CANONICAL, MAGIC, PLAIN_FORM_VERSION,
    Reading,
};

/// Why a lookup file can't be written.
#[derive(Debug, thiserror::Error)]
pub(crate) enum WriteError {
    #[error("a table is too large for the format")]
    TooLarge,
    #[error(transparent)]
    Fst(#[from] fst::Error),
}

impl From<TryFromIntError> for WriteError {
    fn from(_: TryFromIntError) -> Self {
        Self::TooLarge
    }
}

/// Writes a lookup file with the readings of each key. The header's `keys`
/// must be their number, and its `categories` must have every category used.
pub(crate) fn write(
    header: &Header,
    readings: &BTreeMap<String, Vec<Reading<'_>>>,
) -> Result<Vec<u8>, WriteError> {
    let mut ends = Vec::new();
    let mut records = Vec::new();
    let mut reading_count: u32 = 0;
    let mut text = String::new();
    // A canonical form is stored once, however many keys have it.
    let mut stored: BTreeMap<&str, u32> = BTreeMap::new();
    let mut map = fst::MapBuilder::memory();
    for (position, (key, readings)) in (0..).zip(readings) {
        map.insert(key, position)?;
        for reading in readings {
            let start = match stored.get(reading.canonical) {
                Some(&start) => start,
                None => {
                    let start = u32::try_from(text.len())?;
                    text.push_str(reading.canonical);
                    stored.insert(reading.canonical, start);
                    start
                }
            };
            let len = u32::try_from(reading.canonical.len())?;
            // `categories` is sorted by name.
            let category = header
                .categories
                .partition_point(|c| c.as_str() < reading.category.as_str());
            let flags = [
                (reading.is_canonical, IS_CANONICAL),
                (reading.also_literal, ALSO_LITERAL),
            ];
            records.extend(start.to_le_bytes());
            records.extend(len.to_le_bytes());
            records.push(u8::try_from(category)?);
            records.push(
                flags
                    .iter()
                    .filter(|(set, _)| *set)
                    .map(|(_, bit)| bit)
                    .sum(),
            );
        }
        reading_count = reading_count
            .checked_add(u32::try_from(readings.len())?)
            .ok_or(WriteError::TooLarge)?;
        ends.extend(reading_count.to_le_bytes());
    }

    let header = header.to_toml();
    let mut out = Vec::new();
    out.extend(MAGIC);
    out.extend(CONTAINER_VERSION.to_le_bytes());
    out.extend(u32::try_from(header.len())?.to_le_bytes());
    out.extend(header.as_bytes());
    out.extend(u32::try_from(readings.len())?.to_le_bytes());
    out.extend(reading_count.to_le_bytes());
    out.extend(u32::try_from(text.len())?.to_le_bytes());
    out.extend(ends);
    out.extend(records);
    out.extend(text.as_bytes());
    out.extend(map.into_inner()?);
    Ok(out)
}

impl Header {
    /// The header's TOML, with the fields in the spec's order.
    fn to_toml(&self) -> String {
        let quoted = |text: &str| Value::from(text).to_string();
        let categories: Vec<_> = self.categories.iter().map(|c| quoted(c.as_str())).collect();
        let mut out = format!(
            "language = {}\n\
             license = {}\n\
             categories = [{}]\n\
             entries = {}\n\
             keys = {}\n\
             inputs_sha256 = {}\n\
             built_by = {}\n\
             body_version = {BODY_VERSION}\n\
             match_form_version = {MATCH_FORM_VERSION}\n\
             plain_form_version = {PLAIN_FORM_VERSION}\n",
            quoted(&self.language),
            quoted(&self.license),
            categories.join(", "),
            self.entries,
            self.keys,
            quoted(&self.inputs_sha256),
            quoted(&self.built_by),
        );
        for source in &self.sources {
            out.push_str(&format!(
                "\n[[source]]\nname = {}\nlicense = {}\n",
                quoted(&source.name),
                quoted(&source.license)
            ));
            if let Some(commit) = &source.upstream_commit {
                out.push_str(&format!("upstream_commit = {}\n", quoted(commit)));
            }
        }
        out
    }
}
