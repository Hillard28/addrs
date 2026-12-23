//! Compiles checked dictionaries to lookup files and a Parquet table.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest as _, Sha256};

use crate::dictionary::{Dictionaries, DictionaryFile, Source};
use crate::export;
use crate::lookup::write::{WriteError, write};
use crate::lookup::{Header, HeaderSource, Reading};
use crate::plain::Written;
use crate::read::{LICENSES, match_form};

/// The name of the Parquet table.
pub const PARQUET_FILE: &str = "dictionaries.zstd.parquet";

const BUILT_BY: &str = concat!("addrs-dict ", env!("CARGO_PKG_VERSION"));

/// Why dictionaries can't be compiled.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CompileError {
    #[error("there are no dictionaries to compile")]
    Empty,

    /// [`load`](crate::load) refuses these files too (L6, L9).
    #[error("{directory}/: {problem}")]
    Sources {
        directory: String,
        problem: &'static str,
    },

    #[error("can't write the lookup file of {directory}/")]
    Lookup {
        directory: String,
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    #[error("can't write the Parquet table")]
    Parquet(#[from] parquet::errors::ParquetError),
}

/// The generated files. The same dictionaries give the same bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    /// One per directory, sorted.
    pub lookups: Vec<LookupFile>,
    /// The bytes of [`PARQUET_FILE`].
    pub parquet: Vec<u8>,
}

/// The lookup file of a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupFile {
    /// A language subtag, or [`ALL`](crate::ALL).
    pub directory: String,
    pub bytes: Vec<u8>,
}

impl LookupFile {
    /// The name the file is stored under (`en.fst`).
    pub fn file_name(&self) -> String {
        format!("{}.fst", self.directory)
    }
}

/// Compiles `dictionaries`, as [`load`](crate::load) gives them. The order of
/// the files does not matter.
pub fn compile(dictionaries: &Dictionaries) -> Result<Compiled, CompileError> {
    let mut files: Vec<_> = dictionaries.files.iter().collect();
    if files.is_empty() {
        return Err(CompileError::Empty);
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let lookups = files
        .chunk_by(|a, b| a.directory == b.directory)
        .map(lookup_file)
        .collect::<Result<_, _>>()?;
    Ok(Compiled {
        lookups,
        parquet: export::write(&files)?,
    })
}

/// Compiles the files of one directory, sorted by path.
fn lookup_file(files: &[&DictionaryFile]) -> Result<LookupFile, CompileError> {
    let directory = files.first().map_or("", |file| &file.directory).to_owned();
    let mut readings: BTreeMap<String, Vec<Reading<'_>>> = BTreeMap::new();
    let mut written = Written::default();
    let mut entries = 0;
    for file in files {
        for entry in &file.entries {
            entries += 1;
            let canonical_form = match_form(&entry.canonical);
            // By match form: whether any phrase with it is also literal.
            let mut forms: BTreeMap<String, bool> = BTreeMap::new();
            for phrase in entry.phrases() {
                *forms.entry(match_form(phrase)).or_default() |=
                    entry.also_literal.iter().any(|literal| literal == phrase);
            }
            for (form, also_literal) in forms {
                let is_canonical = form == canonical_form;
                written.add(&form, &canonical_form);
                readings.entry(form).or_default().push(Reading {
                    category: file.category,
                    canonical: &entry.canonical,
                    is_canonical,
                    also_literal,
                });
            }
        }
    }
    for file in files {
        for entry in &file.entries {
            for (form, also_literal) in written.plain_keys(entry, &directory) {
                readings.entry(form).or_default().push(Reading {
                    category: file.category,
                    canonical: &entry.canonical,
                    is_canonical: false,
                    also_literal,
                });
            }
        }
    }
    for readings in readings.values_mut() {
        readings.sort_by_key(|reading| (reading.category.as_str(), reading.canonical));
    }

    let (license, sources) = sources(files).map_err(|problem| CompileError::Sources {
        directory: directory.clone(),
        problem,
    })?;
    let categories: BTreeMap<_, _> = files
        .iter()
        .map(|file| (file.category.as_str(), file.category))
        .collect();
    let header = Header {
        language: directory.clone(),
        license: license.to_owned(),
        categories: categories.into_values().collect(),
        entries,
        keys: readings.len() as u64,
        inputs_sha256: inputs_sha256(files),
        built_by: BUILT_BY.to_owned(),
        sources,
    };
    match write(&header, &readings) {
        Ok(bytes) => Ok(LookupFile { directory, bytes }),
        Err(source @ (WriteError::TooLarge | WriteError::Fst(_))) => Err(CompileError::Lookup {
            directory,
            source: source.into(),
        }),
    }
}

/// The license of a directory's files together, and where they come from.
fn sources(files: &[&DictionaryFile]) -> Result<(&'static str, Vec<HeaderSource>), &'static str> {
    let license_of = |sources: &[Source]| {
        LICENSES
            .iter()
            .find(|(row, _)| *row == sources)
            .map(|(_, license)| *license)
            .ok_or("the sources table has no license for its sources")
    };
    // `Source` is in the order of the spec's table.
    let union: BTreeSet<_> = files
        .iter()
        .flat_map(|f| &f.meta.sources)
        .copied()
        .collect();
    let union: Vec<_> = union.into_iter().collect();
    let commits: BTreeSet<_> = files
        .iter()
        .filter_map(|file| Some(&file.meta.upstream.as_ref()?.commit))
        .collect();
    let commit = match (commits.len(), commits.first()) {
        (0 | 1, commit) => commit.map(|commit| (*commit).clone()),
        _ => return Err("its files come from different libpostal commits"),
    };
    let sources = union
        .iter()
        .map(|&source| {
            let upstream_commit = match source {
                Source::Libpostal => Some(commit.clone().ok_or("the libpostal commit is missing")?),
                Source::Addrs => None,
            };
            Ok(HeaderSource {
                name: source.as_str().to_owned(),
                license: license_of(&[source])?.to_owned(),
                upstream_commit,
            })
        })
        .collect::<Result<_, &'static str>>()?;
    Ok((license_of(&union)?, sources))
}

/// The spec's input hash, over files sorted by path.
fn inputs_sha256(files: &[&DictionaryFile]) -> String {
    let mut hash = Sha256::new();
    for file in files {
        for part in [&file.path, &file.text] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part.as_bytes());
        }
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
