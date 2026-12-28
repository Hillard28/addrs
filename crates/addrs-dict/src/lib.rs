//! Address dictionaries for addrs: TOML schema, checks, FST compile and lookups
//!
//! [`Lookup`] reads a lookup file (`en.fst`), the compiled dictionaries of
//! one language, and [`find_phrases`] finds its phrases in tokenized text;
//! [`find_inside`] finds them inside a token (`Hauptstraße`, `l'Avenue`, `#5`).
//! That is all a program that uses dictionaries needs.
//!
//! The `build` feature adds the other side: `load` reads a `dictionaries/`
//! folder, checks it against the dictionary spec
//! (`docs/spec/dictionaries.md`) and gives back either every file or every
//! problem, and `compile` turns the files into lookup files and a Parquet
//! table.

#![forbid(unsafe_code)]

#[cfg(feature = "build")]
mod ambiguity;
mod category;
#[cfg(feature = "build")]
mod compile;
#[cfg(feature = "build")]
mod dictionary;
#[cfg(feature = "build")]
mod export;
#[cfg(feature = "build")]
mod layout;
#[cfg(feature = "build")]
mod load;
mod lookup;
#[cfg(feature = "build")]
mod plain;
#[cfg(feature = "build")]
mod problem;
#[cfg(feature = "build")]
mod read;
#[cfg(feature = "build")]
mod upstream;

pub use category::{Category, UnknownCategory};
#[cfg(feature = "build")]
pub use compile::{CompileError, Compiled, LookupFile, PARQUET_FILE, compile};
#[cfg(feature = "build")]
pub use dictionary::{Dictionaries, DictionaryFile, Entry, Meta, Reference, Source, Upstream};
#[cfg(feature = "build")]
pub use load::load;
pub use lookup::{
    Affix, AffixKind, Checks, Header, HeaderSource, Inside, Lookup, MAGIC, OpenError, Phrase,
    Phrases, Reading, find_inside, find_phrases,
};
#[cfg(feature = "build")]
pub use problem::{EntryName, Invalid, LoadError, Problem, Rule, Skipped};

/// The folder whose lists apply to every language.
pub const ALL: &str = "all";
