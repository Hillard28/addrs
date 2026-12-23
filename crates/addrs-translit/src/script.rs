//! The scripts address text is transliterated from, or could be.

use std::fmt;
use std::str::FromStr;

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
}
