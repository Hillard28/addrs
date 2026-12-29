//! Transliteration to Latin for addrs: tables of our own, and the routing
//! that picks one by script, language and country.
//!
//! [`transliterate_both`] is what expansion calls: it gives what
//! [`transliterate`] gives, also in another spelling that people use, if there is
//! one, and each without the marks it adds. Behind it, [`route`] picks a
//! [`Transform`] for each script of the text. What a transform runs is hidden: a
//! table from `tables/`, or a Rust function.
//!
//! Hangul has no table: `hangul` works out each syllable, and `loanwords` has the
//! words with an English spelling.
//!
//! Chinese text has no spaces: `pinyin` finds the words that the table writes.
//!
//! For Devanagari, `schwa` first takes out the vowels that nobody says.
//!
//! `tables/README.md` describes the format of the tables. `build.rs` compiles
//! them, so a table with a mistake is a build error.
//!
//! [`Transliterator`] runs ICU4X's transforms directly. It is the reference
//! the tables are tested against, and data generation may use it. Its
//! transforms are named by BCP 47 transform IDs, for example
//! `ru-Latn-t-ru-m0-bgn` (Russian to Latin, BGN/PCGN).

#![forbid(unsafe_code)]

mod hangul;
mod icu4x;
mod loanwords;
mod pinyin;
mod route;
mod runs;
mod schwa;
mod script;
mod table;

pub use icu4x::{Error, ICU4X, Transliterator};
pub use route::{
    Latin, Spelling, Transform, TransformKind, route, transliterate, transliterate_both,
};
pub use script::{Script, UnknownScript};
#[cfg(any(test, feature = "build"))]
pub use table::CompileError;
pub use table::{Table, tables};
