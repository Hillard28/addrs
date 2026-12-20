//! Transliteration for addrs: ICU4X wrapper with table-based fallbacks
//!
//! ICU4X's transliterator is still experimental, so it stays behind this
//! crate's own types: callers never see an ICU4X type, and an ICU4X upgrade
//! (or a switch to our own tables for a script) changes only this crate.
//!
//! Transforms are named by BCP 47 transform IDs, for example
//! `ru-Latn-t-ru-m0-bgn` (Russian to Latin, BGN/PCGN) or `und-Latn-t-und-hans`
//! (Simplified Han to pinyin).

#![forbid(unsafe_code)]

use std::fmt;
use std::str::FromStr;

use icu_experimental::transliterate::Transliterator as IcuTransliterator;
use icu_locale_core::Locale;

/// Errors from building a transliterator.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The transform ID is not a valid BCP 47 locale with a `-t-` extension.
    #[error("invalid transform ID {id:?}: {source}")]
    InvalidId {
        /// The ID as given.
        id: String,
        /// Why it did not parse.
        #[source]
        source: icu_locale_core::ParseError,
    },
    /// The compiled-in data has no transliterator with this ID, or it is one
    /// that may only be used inside other transliterators.
    #[error("no transliterator for {id:?}: {reason}")]
    Unavailable {
        /// The ID as given.
        id: String,
        /// ICU4X's explanation.
        reason: String,
    },
}

/// A writing system that address text comes in, by its ISO 15924 code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Script {
    /// Cyrillic (`Cyrl`).
    Cyrillic,
    /// Greek (`Grek`).
    Greek,
    /// Arabic (`Arab`).
    Arabic,
    /// Hebrew (`Hebr`).
    Hebrew,
    /// Han ideographs (`Hani`), whether Chinese or Japanese.
    Han,
    /// Hiragana and Katakana (`Hrkt`).
    Kana,
    /// Hangul (`Hang`).
    Hangul,
    /// Devanagari (`Deva`).
    Devanagari,
    /// Thai (`Thai`).
    Thai,
    /// Lao (`Laoo`).
    Lao,
    /// Khmer (`Khmr`).
    Khmer,
    /// Myanmar, used for Burmese (`Mymr`).
    Myanmar,
}

impl Script {
    /// Every script, in a fixed order.
    pub const ALL: [Script; 12] = [
        Script::Cyrillic,
        Script::Greek,
        Script::Arabic,
        Script::Hebrew,
        Script::Han,
        Script::Kana,
        Script::Hangul,
        Script::Devanagari,
        Script::Thai,
        Script::Lao,
        Script::Khmer,
        Script::Myanmar,
    ];

    /// The ISO 15924 code, for example `Cyrl`.
    pub fn iso15924(self) -> &'static str {
        match self {
            Script::Cyrillic => "Cyrl",
            Script::Greek => "Grek",
            Script::Arabic => "Arab",
            Script::Hebrew => "Hebr",
            Script::Han => "Hani",
            Script::Kana => "Hrkt",
            Script::Hangul => "Hang",
            Script::Devanagari => "Deva",
            Script::Thai => "Thai",
            Script::Lao => "Laoo",
            Script::Khmer => "Khmr",
            Script::Myanmar => "Mymr",
        }
    }

    /// The English name, for example `Cyrillic`.
    pub fn name(self) -> &'static str {
        match self {
            Script::Cyrillic => "Cyrillic",
            Script::Greek => "Greek",
            Script::Arabic => "Arabic",
            Script::Hebrew => "Hebrew",
            Script::Han => "Han",
            Script::Kana => "Kana",
            Script::Hangul => "Hangul",
            Script::Devanagari => "Devanagari",
            Script::Thai => "Thai",
            Script::Lao => "Lao",
            Script::Khmer => "Khmer",
            Script::Myanmar => "Myanmar",
        }
    }
}

impl fmt::Display for Script {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.iso15924())
    }
}

/// The ISO 15924 code is not one of [`Script::ALL`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown or unsupported script code {0:?}")]
pub struct UnknownScript(pub String);

impl FromStr for Script {
    type Err = UnknownScript;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Script::ALL
            .into_iter()
            .find(|script| script.iso15924().eq_ignore_ascii_case(s))
            .ok_or_else(|| UnknownScript(s.to_owned()))
    }
}

/// A transliterator to Latin built from ICU4X's compiled-in CLDR rules.
///
/// Building one takes microseconds, but it is neither `Send` nor `Sync`
/// (ICU4X keeps trait objects without those bounds inside), so each thread
/// builds its own.
#[derive(Debug)]
pub struct Transliterator {
    id: String,
    inner: IcuTransliterator,
}

impl Transliterator {
    /// Builds the transliterator named by a BCP 47 transform ID.
    pub fn new(id: &str) -> Result<Self, Error> {
        let locale = Locale::try_from_str(id).map_err(|source| Error::InvalidId {
            id: id.to_owned(),
            source,
        })?;
        let inner = IcuTransliterator::try_new(&locale).map_err(|e| Error::Unavailable {
            id: id.to_owned(),
            reason: e.to_string(),
        })?;
        Ok(Self {
            id: id.to_owned(),
            inner,
        })
    }

    /// The transform ID this transliterator was built from.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Transliterates `input`. Text the rules do not cover is left as it is.
    pub fn transliterate(&self, input: &str) -> String {
        self.inner.transliterate(input.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_codes_round_trip() {
        for script in Script::ALL {
            assert_eq!(script.iso15924().parse::<Script>(), Ok(script));
        }
        assert!("Latn".parse::<Script>().is_err());
    }

    #[test]
    fn transliterates_cyrillic() {
        let t = Transliterator::new("ru-Latn-t-ru-m0-bgn").unwrap();
        assert_eq!(t.id(), "ru-Latn-t-ru-m0-bgn");
        assert_eq!(t.transliterate("Москва"), "Moskva");
    }

    #[test]
    fn rejects_bad_and_missing_ids() {
        assert!(matches!(
            Transliterator::new("not a locale"),
            Err(Error::InvalidId { .. })
        ));
        assert!(matches!(
            Transliterator::new("und-Latn-t-und-thai"),
            Err(Error::Unavailable { .. })
        ));
    }
}
