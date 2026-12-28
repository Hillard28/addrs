//! Reads lookup files (`docs/spec/dictionaries.md`, "Lookup files").
//!
//! # Body, version 1
//!
//! After the header, with all integers little-endian and nothing aligned:
//!
//! | Size | Content |
//! | --- | --- |
//! | 4 | Number of keys `K`, `u32` |
//! | 4 | Number of readings `R`, `u32` |
//! | 4 | Length of the text `T` in bytes, `u32` |
//! | 4 × `K` | For each key, in byte order, where its readings end in the list of readings, `u32`. They start where those of the key before end |
//! | 10 × `R` | The readings: where the canonical form starts in the text, `u32`; its length, `u32`; the position of the category in the header's `categories`, `u8`; flags, `u8` (1: the key is the canonical form's match form, 2: also literal) |
//! | `T` | The canonical forms, UTF-8 |
//! | to end | The FST. A key's value is its position among the keys |

mod inside;
mod phrases;
#[cfg(test)]
mod tests;
#[cfg(feature = "build")]
pub(crate) mod write;

use std::fmt;
use std::ops::Range;

use addrs_core::normalize::MATCH_FORM_VERSION;
use fst::Streamer as _;
use toml::{Table, Value};

use crate::category::Category;
pub use inside::{Affix, AffixKind, Inside, find_inside};
pub use phrases::{Phrase, Phrases, find_phrases};

/// The first bytes of every lookup file.
pub const MAGIC: &[u8; 8] = b"ADDRSDIC";

const CONTAINER_VERSION: u16 = 1;
const BODY_VERSION: u32 = 1;
/// The version of the keys for phrases typed without their accents or in
/// plain ASCII.
///
/// Raise it whenever a phrase gets other such keys, or other readings for
/// them: through a change of `Normalized::accent_free`, `ascii` or `ascii_in`
/// in `addrs-core`, the ASCII table and new Unicode data included, or of the
/// rules in `plain`. A file with another version is refused; without that,
/// some phrases would silently never be found. The test
/// `plain_form_changes_need_a_new_version` fails until this is done.
pub(crate) const PLAIN_FORM_VERSION: u32 = 1;
/// The magic, the container version and the header's length.
const PREFIX_LEN: usize = 14;
/// The three counts at the start of the body.
const COUNTS_LEN: usize = 12;
const END_LEN: usize = 4;
const READING_LEN: usize = 10;

const IS_CANONICAL: u8 = 1;
const ALSO_LITERAL: u8 = 2;

/// Why a lookup file can't be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum OpenError {
    #[error("not a dictionary lookup file: it does not start with ADDRSDIC")]
    Magic,

    #[error(
        "the lookup file has container version {found}, but this program reads version {expected}"
    )]
    ContainerVersion { found: u16, expected: u16 },

    #[error("the lookup file is cut short: its header runs past the end of the file")]
    HeaderLength,

    #[error("the lookup file's header is not valid TOML: {0}")]
    HeaderToml(String),

    #[error("the lookup file's header has no valid `{0}`")]
    HeaderField(&'static str),

    #[error("the lookup file has body version {found}, but this program reads version {expected}")]
    BodyVersion { found: u32, expected: u32 },

    /// Its keys were normalized by other rules, so some lookups would find
    /// nothing.
    #[error(
        "the lookup file was built with match form version {found}, but this program uses \
         version {expected}: build it again, or use a matching release"
    )]
    MatchFormVersion { found: u32, expected: u32 },

    /// Its keys for phrases typed without accents were made by other rules,
    /// so some lookups would find nothing.
    #[error(
        "the lookup file was built with plain form version {found}, but this program uses \
         version {expected}: build it again, or use a matching release"
    )]
    PlainFormVersion { found: u32, expected: u32 },

    #[error("the lookup file is damaged: {0}")]
    Damaged(String),
}

/// How much of a lookup file [`Lookup::open`] checks. The prefix, the header
/// and its versions, and the size of the tables are always checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checks {
    /// Everything: the FST's checksum, every position in the tables, and
    /// every key. Reads the whole file, so it takes longer the more keys
    /// there are.
    Full,
    /// Nothing more, so opening takes the same time for a file of any size.
    ///
    /// Only for bytes that were already checked, against the SHA-256 in a
    /// trusted manifest for example. A lookup never reads outside the tables
    /// either way, but in a damaged file it can find the wrong readings or
    /// none, and a damaged FST can make it panic.
    Trusted,
}

/// What a lookup file says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// The directory it was built from: a language subtag, or
    /// [`ALL`](crate::ALL).
    pub language: String,
    /// SPDX license expression for the whole file.
    pub license: String,
    /// Sorted by name.
    pub categories: Vec<Category>,
    pub entries: u64,
    pub keys: u64,
    /// The input hash: SHA-256 over the TOML files, lowercase hexadecimal.
    pub inputs_sha256: String,
    pub built_by: String,
    pub sources: Vec<HeaderSource>,
}

/// A source of the entries in a lookup file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderSource {
    pub name: String,
    pub license: String,
    /// Always there for `libpostal`.
    pub upstream_commit: Option<String>,
}

/// What a phrase can stand for: one entry of the dictionaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading<'a> {
    pub category: Category,
    /// The entry's canonical form, as it is written in the dictionary.
    pub canonical: &'a str,
    /// Whether the phrase is the canonical form, by match form. Not set when
    /// it is the canonical form without its accents.
    pub is_canonical: bool,
    /// Whether the phrase may also be ordinary text, to be kept as written
    /// as well as expanded. Always set for a phrase of three letters that is
    /// only found because its accents were left out.
    pub also_literal: bool,
}

/// The dictionaries of one directory, for looking up phrases.
///
/// Works on any bytes, in memory or memory-mapped, without copying them.
pub struct Lookup<D> {
    header: Header,
    tables: Tables,
    map: fst::Map<FstPart<D>>,
}

/// Only the header: the FST would print every key.
impl<D> fmt::Debug for Lookup<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lookup")
            .field("header", &self.header)
            .finish_non_exhaustive()
    }
}

/// The file's bytes. As a reference, only its FST.
struct FstPart<D> {
    file: D,
    start: usize,
}

impl<D: AsRef<[u8]>> AsRef<[u8]> for FstPart<D> {
    fn as_ref(&self) -> &[u8] {
        self.file.as_ref().get(self.start..).unwrap_or_default()
    }
}

impl<D: AsRef<[u8]>> Lookup<D> {
    /// Opens the bytes of a lookup file.
    ///
    /// Refuses a file that is not one, or that was built for another version
    /// of the format or of the match form. With [`Checks::Full`], also one
    /// that is damaged.
    ///
    /// # Known limit
    ///
    /// The checksum finds damage, not intent. A file made to deceive can have
    /// a correct checksum over an FST that makes the `fst` crate panic, here
    /// or in a lookup, or that keeps [`Checks::Full`] from finishing. So open
    /// only files from a source that is trusted, and catch panics where one
    /// must not get through.
    pub fn open(file: D, checks: Checks) -> Result<Self, OpenError> {
        let bytes = file.as_ref();
        let (header, body) = read_header(bytes)?;
        let tables = Tables::locate(bytes, body)?;
        let map = fst::Map::new(FstPart {
            start: tables.text.end,
            file,
        })
        .map_err(damaged)?;
        let lookup = Self {
            header,
            tables,
            map,
        };
        if checks == Checks::Full {
            // First, because walking a damaged FST can panic.
            lookup.verify_checksum()?;
            lookup.check_tables()?;
            lookup.check_values()?;
        }
        Ok(lookup)
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// What the phrase with this match form can stand for, sorted by the
    /// category's name and then the canonical form. Nothing if it is in no
    /// dictionary.
    ///
    /// `match_form` is the text [`normalize`](addrs_core::normalize()) gives.
    pub fn get(&self, match_form: &str) -> impl Iterator<Item = Reading<'_>> {
        let value = self.map.get(match_form);
        value
            .into_iter()
            .flat_map(|value| self.readings_with_value(value))
    }

    /// Every key, in order.
    #[cfg(all(test, feature = "build"))]
    pub(crate) fn keys(&self) -> Vec<String> {
        self.map.stream().into_str_keys().expect("are UTF-8")
    }

    /// The readings of the key with this value.
    fn readings_with_value(&self, value: u64) -> impl Iterator<Item = Reading<'_>> {
        let range = usize::try_from(value)
            .ok()
            .and_then(|key| self.readings_of(key));
        range
            .unwrap_or_default()
            .filter_map(|index| self.reading(index))
    }

    fn bytes(&self) -> &[u8] {
        self.map.as_fst().as_inner().file.as_ref()
    }

    /// Compares the FST with its own checksum.
    fn verify_checksum(&self) -> Result<(), OpenError> {
        self.map.as_fst().verify().map_err(damaged)
    }

    /// Checks everything the tables point to, and the counts.
    fn check_tables(&self) -> Result<(), OpenError> {
        let (keys, readings) = (self.tables.key_count(), self.tables.reading_count());
        if self.header.keys != keys as u64 || self.map.len() != keys {
            return Err(damaged("the numbers of keys differ"));
        }
        let mut last = 0;
        for key in 0..keys {
            match self.readings_of(key) {
                Some(range) if !range.is_empty() => last = range.end,
                _ => return Err(damaged("a key has no readings")),
            }
        }
        if last != readings {
            return Err(damaged("a reading belongs to no key"));
        }
        if (0..readings).any(|index| self.reading(index).is_none()) {
            return Err(damaged("a reading points outside the tables"));
        }
        Ok(())
    }

    /// Checks that the FST's values are the positions of its keys, so that
    /// none is outside the tables. Visits every key, and stops at the first
    /// one more than the header has: a crafted FST can return keys forever.
    fn check_values(&self) -> Result<(), OpenError> {
        let mut stream = self.map.stream();
        let mut expected = 0;
        while let Some((_, value)) = stream.next() {
            if expected == self.header.keys {
                return Err(damaged("the FST has more keys than the header says"));
            }
            if value != expected {
                return Err(damaged("a key's value is not its position"));
            }
            expected += 1;
        }
        if expected != self.header.keys {
            return Err(damaged("the FST does not have all its keys"));
        }
        Ok(())
    }

    /// Where the readings of the key at `key` are in the list of readings.
    /// `None` if that is past its end, so that a wrong position does not make
    /// a lookup go through billions of readings that are not there.
    fn readings_of(&self, key: usize) -> Option<Range<usize>> {
        let ends = self.bytes().get(self.tables.ends.clone())?;
        let end = |key: usize| read_u32(ends, key.checked_mul(END_LEN)?);
        let start = match key.checked_sub(1) {
            Some(before) => end(before)?,
            None => 0,
        };
        let end = end(key)?;
        (end <= self.tables.reading_count()).then_some(start..end)
    }

    fn reading(&self, index: usize) -> Option<Reading<'_>> {
        let bytes = self.bytes();
        let readings = bytes.get(self.tables.readings.clone())?;
        let at = index.checked_mul(READING_LEN)?;
        let start = read_u32(readings, at)?;
        let end = start.checked_add(read_u32(readings, at + 4)?)?;
        let canonical = bytes.get(self.tables.text.clone())?.get(start..end)?;
        let category = *readings.get(at + 8)?;
        let flags = *readings.get(at + 9)?;
        if canonical.is_empty() || flags & !(IS_CANONICAL | ALSO_LITERAL) != 0 {
            return None;
        }
        Some(Reading {
            category: *self.header.categories.get(usize::from(category))?,
            canonical: std::str::from_utf8(canonical).ok()?,
            is_canonical: flags & IS_CANONICAL != 0,
            also_literal: flags & ALSO_LITERAL != 0,
        })
    }
}

/// Where the tables are in the file, in bytes. They follow each other, and
/// the FST follows the text.
struct Tables {
    ends: Range<usize>,
    readings: Range<usize>,
    text: Range<usize>,
}

impl Tables {
    fn locate(bytes: &[u8], body: usize) -> Result<Self, OpenError> {
        let locate = || {
            let counts = bytes.get(body..)?;
            let table = |start: usize, count_at: usize, size: usize| {
                let len = read_u32(counts, count_at)?.checked_mul(size)?;
                Some(start..start.checked_add(len)?)
            };
            let ends = table(body.checked_add(COUNTS_LEN)?, 0, END_LEN)?;
            let readings = table(ends.end, 4, READING_LEN)?;
            let text = table(readings.end, 8, 1)?;
            (text.end <= bytes.len()).then_some(Self {
                ends,
                readings,
                text,
            })
        };
        locate().ok_or_else(|| damaged("its tables run past the end of the file"))
    }

    fn key_count(&self) -> usize {
        self.ends.len() / END_LEN
    }

    fn reading_count(&self) -> usize {
        self.readings.len() / READING_LEN
    }
}

/// Reads the header, and gives where the body starts.
fn read_header(bytes: &[u8]) -> Result<(Header, usize), OpenError> {
    if !bytes.starts_with(MAGIC) {
        return Err(OpenError::Magic);
    }
    let version = bytes
        .get(MAGIC.len()..)
        .and_then(<[u8]>::first_chunk)
        .map(|chunk| u16::from_le_bytes(*chunk))
        .ok_or(OpenError::HeaderLength)?;
    if version != CONTAINER_VERSION {
        return Err(OpenError::ContainerVersion {
            found: version,
            expected: CONTAINER_VERSION,
        });
    }
    let header = || {
        let end = PREFIX_LEN.checked_add(read_u32(bytes, MAGIC.len() + 2)?)?;
        Some((bytes.get(PREFIX_LEN..end)?, end))
    };
    let (header, body) = header().ok_or(OpenError::HeaderLength)?;
    let header = std::str::from_utf8(header)
        .map_err(|err| OpenError::HeaderToml(err.to_string()))?
        .parse::<Table>()
        .map_err(|err| OpenError::HeaderToml(err.message().to_owned()))?;
    Ok((Header::from_table(&header)?, body))
}

impl Header {
    fn from_table(table: &Table) -> Result<Self, OpenError> {
        // Another version may have other fields, so the versions come first.
        let found = version(table, "body_version")?;
        if found != BODY_VERSION {
            return Err(OpenError::BodyVersion {
                found,
                expected: BODY_VERSION,
            });
        }
        let found = version(table, "match_form_version")?;
        if found != MATCH_FORM_VERSION {
            return Err(OpenError::MatchFormVersion {
                found,
                expected: MATCH_FORM_VERSION,
            });
        }
        let found = version(table, "plain_form_version")?;
        if found != PLAIN_FORM_VERSION {
            return Err(OpenError::PlainFormVersion {
                found,
                expected: PLAIN_FORM_VERSION,
            });
        }
        let categories = array(table, "categories")?
            .iter()
            .map(|name| name.as_str()?.parse().ok())
            .collect::<Option<_>>()
            .ok_or(OpenError::HeaderField("categories"))?;
        let sources = array(table, "source")?
            .iter()
            .map(|source| {
                let source = source.as_table().ok_or(OpenError::HeaderField("source"))?;
                HeaderSource::from_table(source)
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            language: string(table, "language", "language")?,
            license: string(table, "license", "license")?,
            categories,
            entries: count(table, "entries")?,
            keys: count(table, "keys")?,
            inputs_sha256: string(table, "inputs_sha256", "inputs_sha256")?,
            built_by: string(table, "built_by", "built_by")?,
            sources,
        })
    }
}

impl HeaderSource {
    fn from_table(table: &Table) -> Result<Self, OpenError> {
        let name = string(table, "name", "source.name")?;
        let upstream_commit = if name == "libpostal" || table.contains_key("upstream_commit") {
            Some(string(table, "upstream_commit", "source.upstream_commit")?)
        } else {
            None
        };
        Ok(Self {
            name,
            license: string(table, "license", "source.license")?,
            upstream_commit,
        })
    }
}

/// Reads a string that is not empty. Errors call it `name`.
fn string(table: &Table, field: &str, name: &'static str) -> Result<String, OpenError> {
    table
        .get(field)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .ok_or(OpenError::HeaderField(name))
}

/// Reads an array that is not empty.
fn array<'a>(table: &'a Table, field: &'static str) -> Result<&'a [Value], OpenError> {
    table
        .get(field)
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
        .map(Vec::as_slice)
        .ok_or(OpenError::HeaderField(field))
}

fn count(table: &Table, field: &'static str) -> Result<u64, OpenError> {
    table
        .get(field)
        .and_then(Value::as_integer)
        .and_then(|number| u64::try_from(number).ok())
        .ok_or(OpenError::HeaderField(field))
}

fn version(table: &Table, field: &'static str) -> Result<u32, OpenError> {
    u32::try_from(count(table, field)?).map_err(|_| OpenError::HeaderField(field))
}

fn read_u32(bytes: &[u8], at: usize) -> Option<usize> {
    let chunk = bytes.get(at..)?.first_chunk()?;
    usize::try_from(u32::from_le_bytes(*chunk)).ok()
}

fn damaged(problem: impl ToString) -> OpenError {
    OpenError::Damaged(problem.to_string())
}
