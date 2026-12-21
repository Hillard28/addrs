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

/// The transliterator behind [`Transliterator`] and its version, for
/// reports. `icu_experimental` is pinned exactly in the workspace manifest.
pub const ICU4X: &str = "icu_experimental 0.7.0 (ICU4X 2.4 data, CLDR rules)";

/// Cyrillic languages with their own BGN/PCGN transform in ICU4X's data.
const CYRILLIC_BGN: &[&str] = &["ru", "uk", "bg", "sr", "mk", "be", "kk", "ky", "mn"];

/// The ICU4X transform kept for text in `script` and language `lang`, as a
/// BCP 47 transform ID, or `None` where ICU4X is not used: Han, Hangul,
/// Arabic, Hebrew, Thai, Lao, Khmer and Myanmar (decision log: "ICU4X
/// transliteration and segmentation: partial go"). Only the primary subtag
/// of `lang` is read.
///
/// | Script | Transform |
/// | --- | --- |
/// | Cyrillic | `{lang}-Latn-t-{lang}-m0-bgn` for ru, uk, bg, sr, mk, be, kk, ky and mn; `und-Latn-t-und-cyrl` otherwise |
/// | Greek | `und-Latn-t-und-grek-m0-ungegn` |
/// | Kana | `ja-Latn-t-ja-hrkt-m0-bgn` |
/// | Devanagari | `und-Latn-t-und-deva` |
pub fn kept_transform(script: Script, lang: &str) -> Option<String> {
    let primary = lang.split(['-', '_']).next().unwrap_or(lang);
    let primary = primary.to_ascii_lowercase();
    match script {
        Script::Cyrillic if CYRILLIC_BGN.contains(&primary.as_str()) => {
            Some(format!("{primary}-Latn-t-{primary}-m0-bgn"))
        }
        Script::Cyrillic => Some("und-Latn-t-und-cyrl".to_owned()),
        Script::Greek => Some("und-Latn-t-und-grek-m0-ungegn".to_owned()),
        Script::Kana => Some("ja-Latn-t-ja-hrkt-m0-bgn".to_owned()),
        Script::Devanagari => Some("und-Latn-t-und-deva".to_owned()),
        Script::Arabic
        | Script::Hebrew
        | Script::Han
        | Script::Hangul
        | Script::Thai
        | Script::Lao
        | Script::Khmer
        | Script::Myanmar => None,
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
    fn every_kept_transform_builds() {
        for lang in CYRILLIC_BGN.iter().chain(&["tt", "ru-RU", "SR_Cyrl"]) {
            let id = kept_transform(Script::Cyrillic, lang).unwrap();
            Transliterator::new(&id).unwrap_or_else(|e| panic!("{lang}: {e}"));
        }
        assert_eq!(
            kept_transform(Script::Cyrillic, "ru-RU").as_deref(),
            Some("ru-Latn-t-ru-m0-bgn")
        );
        assert_eq!(
            kept_transform(Script::Cyrillic, "tt").as_deref(),
            Some("und-Latn-t-und-cyrl")
        );
        for script in [Script::Greek, Script::Kana, Script::Devanagari] {
            let id = kept_transform(script, "und").unwrap();
            Transliterator::new(&id).unwrap_or_else(|e| panic!("{script}: {e}"));
        }
        for script in [
            Script::Arabic,
            Script::Hebrew,
            Script::Han,
            Script::Hangul,
            Script::Thai,
            Script::Lao,
            Script::Khmer,
            Script::Myanmar,
        ] {
            assert_eq!(kept_transform(script, "und"), None, "{script}");
        }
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
