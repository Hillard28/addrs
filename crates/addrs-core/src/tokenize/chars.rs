//! What the tokenizer needs to know about characters and grapheme clusters.

use icu_properties::CodePointMapData;
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup, Script, WordBreak};
use icu_properties::script::ScriptWithExtensions;

use super::TokenKind;

/// The class of a grapheme cluster, taken from its first character that is
/// not a format character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    /// A letter of any script without a class of its own below.
    Letter,
    /// A Hangul letter or syllable.
    Hangul,
    /// A digit or other number: `5`, `５`, `½`, `Ⅳ`.
    Digit,
    /// Han, Hiragana or Katakana, with the kind its token gets: such a
    /// cluster is always a token of its own.
    HanOrKana(TokenKind),
    /// Thai, Lao, Khmer or Burmese, which write no spaces between words.
    Unspaced,
    /// Unicode `White_Space` only.
    Whitespace,
    Punctuation,
    Symbol,
    /// An invisible format character, such as a soft hyphen. The rules look
    /// past it.
    Format,
    /// Control characters, marks without a base, unassigned code points.
    Other,
}

impl Class {
    pub(super) fn of(cluster: &str) -> Self {
        if cluster.chars().all(char::is_whitespace) {
            return Class::Whitespace;
        }
        let Some(c) = base(cluster) else {
            return Class::Other;
        };
        if c.is_ascii_alphabetic() {
            return Class::Letter;
        }
        if c.is_ascii_digit() {
            return Class::Digit;
        }
        if is_han_or_kana(c) {
            return Class::HanOrKana(if c.is_alphabetic() || c.is_numeric() {
                TokenKind::Ideograph
            } else {
                match Class::by_category(c) {
                    Class::Punctuation => TokenKind::Punctuation,
                    Class::Symbol => TokenKind::Symbol,
                    _ => TokenKind::Other,
                }
            });
        }
        if c.is_numeric() {
            return Class::Digit;
        }
        let by_category = Class::by_category(c);
        let script = CodePointMapData::<Script>::new().get(c);
        if is_southeast_asian(script) && by_category == Class::Other {
            return Class::Unspaced;
        }
        if c.is_alphabetic() {
            return if script == Script::Hangul {
                Class::Hangul
            } else {
                Class::Letter
            };
        }
        by_category
    }

    /// Punctuation, symbols and format characters; anything else is `Other`.
    fn by_category(c: char) -> Self {
        let category = general_category(c);
        if GeneralCategoryGroup::Punctuation.contains(category) {
            Class::Punctuation
        } else if GeneralCategoryGroup::Symbol.contains(category) {
            Class::Symbol
        } else if category == GeneralCategory::Format {
            Class::Format
        } else {
            Class::Other
        }
    }
}

/// The first character of `cluster` that is not a format character, or its
/// first character if all are.
pub(super) fn base(cluster: &str) -> Option<char> {
    cluster
        .chars()
        .find(|&c| c.is_ascii_graphic() || general_category(c) != GeneralCategory::Format)
        .or_else(|| cluster.chars().next())
}

fn general_category(c: char) -> GeneralCategory {
    CodePointMapData::<GeneralCategory>::new().get(c)
}

/// Whether `c` is Han, Hiragana or Katakana, by `Script_Extensions`, so the
/// prolonged sound mark `ー` and the iteration mark `々` count.
///
/// The same definition as the scoring rules in `addrs-eval`, which has a
/// test that the two agree on every character.
pub fn is_han_or_kana(c: char) -> bool {
    if c.is_ascii() {
        return false;
    }
    let scripts = ScriptWithExtensions::new();
    scripts.has_script(c, Script::Han)
        || scripts.has_script(c, Script::Hiragana)
        || scripts.has_script(c, Script::Katakana)
}

/// Whether `c` is of a script written without spaces between words:
/// [Han or kana](is_han_or_kana), Thai, Lao, Khmer or Burmese. Hangul is not
/// among them.
pub fn is_unspaced(c: char) -> bool {
    !c.is_ascii()
        && (is_han_or_kana(c) || is_southeast_asian(CodePointMapData::<Script>::new().get(c)))
}

fn is_southeast_asian(script: Script) -> bool {
    matches!(
        script,
        Script::Thai | Script::Lao | Script::Khmer | Script::Myanmar
    )
}

/// A full stop, in each form UAX #29 joins words and numbers with.
pub(super) fn is_period(c: char) -> bool {
    matches!(c, '.' | '\u{2024}' | '\u{FE52}' | '\u{FF0E}')
}

/// `#` or its full-width form.
pub(super) fn is_number_sign(cluster: &str) -> bool {
    matches!(cluster, "#" | "\u{FF03}")
}

/// `/` or its full-width form.
pub(super) fn is_slash(cluster: &str) -> bool {
    matches!(cluster, "/" | "\u{FF0F}")
}

/// `-`, its full-width and small forms, and the Unicode hyphens. Dashes are
/// not hyphens.
pub(super) fn is_hyphen(cluster: &str) -> bool {
    matches!(
        cluster,
        "-" | "\u{2010}" | "\u{2011}" | "\u{FE63}" | "\u{FF0D}"
    )
}

/// A character other than a period that UAX #29 keeps inside a number, such
/// as the comma in `1,234`. The fraction slash of `1⁄2` is left out: it has
/// no other use. The characters of [`mid_letter_for`] count too, since a Roman
/// numeral such as `Ⅳ` is a letter to UAX #29 and a digit here.
pub(super) fn is_number_separator(c: char) -> bool {
    c != '\u{2044}'
        && !is_period(c)
        && (mid_letter_for(c).is_some()
            || matches!(
                CodePointMapData::<WordBreak>::new().get(c),
                WordBreak::MidNum | WordBreak::MidNumLet | WordBreak::SingleQuote
            ))
}

/// For a character that is typed for an apostrophe, but that UAX #29 does not
/// join letters across: a character with as many UTF-8 bytes that it does. All
/// of these are of the class `MidLetter`, which, unlike that of `'`, never joins
/// digits.
///
/// With the characters UAX #29 joins letters across by itself, these are all
/// that [`normalize`](crate::normalize()) writes as `'`.
pub(super) fn mid_letter_for(c: char) -> Option<char> {
    match c {
        '`' => Some(':'),
        // ´
        '\u{B4}' => Some('\u{B7}'),
        // The canonical equivalents of ` and ´, ‛, ′ and the full-width `.
        '\u{1FEF}' | '\u{1FFD}' | '\u{201B}' | '\u{2032}' | '\u{FF40}' => Some('\u{2027}'),
        _ => None,
    }
}

/// Whether `c` starts a new line.
pub(super) fn is_line_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{B}' | '\u{C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// The value of a cluster that is a single decimal digit, in any script.
pub(super) fn digit_value(cluster: &str) -> Option<u32> {
    let mut chars = cluster.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    let is_decimal = |c: char| general_category(c) == GeneralCategory::DecimalNumber;
    if !is_decimal(c) {
        return None;
    }
    // Unicode encodes decimal digits in ascending runs of ten, from zero.
    let before = (0..u32::from(c))
        .rev()
        .map_while(char::from_u32)
        .take_while(|&c| is_decimal(c))
        .count();
    u32::try_from(before % 10).ok()
}
