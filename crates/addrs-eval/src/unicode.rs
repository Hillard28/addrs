//! Character classes and folding used by the scoring rules (decision log:
//! "How evaluation reports score parses and measure speed").

use icu_casemap::CaseMapper;
use icu_normalizer::ComposingNormalizerBorrowed;
use icu_properties::CodePointMapData;
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup, Script};
use icu_properties::script::ScriptWithExtensions;

/// A letter or digit: Unicode `Alphabetic`, or general category `Nd`, `Nl`
/// or `No`.
pub fn is_letter_or_digit(c: char) -> bool {
    c.is_alphabetic() || c.is_numeric()
}

/// General category `P*` (any punctuation).
pub fn is_punctuation(c: char) -> bool {
    GeneralCategoryGroup::Punctuation.contains(CodePointMapData::<GeneralCategory>::new().get(c))
}

/// Postal marks: symbols written before a postcode by convention, not part
/// of it. Trimmed like punctuation. Each addition needs a decision-log
/// entry naming the characters, why they are a writing convention rather
/// than content, and how many test records it changes (first entry:
/// "Postal marks trimmed in scoring; the number sign kept").
///
/// - U+3012 `〒` POSTAL MARK
/// - U+3036 `〶` CIRCLED POSTAL MARK
pub const POSTAL_MARKS: &[char] = &['\u{3012}', '\u{3036}'];

/// Punctuation that is address content and is never trimmed: `#5` is a
/// unit, not `5`. Changes follow the same rule as [`POSTAL_MARKS`].
///
/// - U+0023 `#` NUMBER SIGN
/// - U+FF03 `＃` FULLWIDTH NUMBER SIGN
pub const KEPT_PUNCTUATION: &[char] = &['#', '\u{FF03}'];

/// What span trimming removes from either end: Unicode `White_Space`,
/// punctuation other than [`KEPT_PUNCTUATION`], or a
/// [postal mark](POSTAL_MARKS).
pub fn is_trimmed(c: char) -> bool {
    c.is_whitespace()
        || (is_punctuation(c) && !KEPT_PUNCTUATION.contains(&c))
        || POSTAL_MARKS.contains(&c)
}

/// Han, Hiragana or Katakana, by `Script_Extensions` (so the prolonged
/// sound mark `ー` and iteration marks count).
pub fn is_han_or_kana(c: char) -> bool {
    let scripts = ScriptWithExtensions::new();
    scripts.has_script(c, Script::Han)
        || scripts.has_script(c, Script::Hiragana)
        || scripts.has_script(c, Script::Katakana)
}

/// NFKC, then full case folding, then NFKC again, so the result is stable
/// under both.
pub fn fold(text: &str) -> String {
    let nfkc = ComposingNormalizerBorrowed::new_nfkc();
    let first = nfkc.normalize(text);
    let folded = CaseMapper::new().fold_string(&first);
    nfkc.normalize(&folded).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They differ in one way by design: `addrs_core::normalize` writes `İ`,
    /// `I`, `i` and `ı` all as `i`, and scoring does not. (It also turns
    /// whitespace into a space, which this test leaves out.)
    #[test]
    fn fold_agrees_with_normalization_in_addrs_core() {
        let differing: Vec<(char, String, String)> = (char::MIN..=char::MAX)
            .filter_map(|c| {
                let mut buffer = [0; 4];
                let text: &str = c.encode_utf8(&mut buffer);
                let scoring = fold(text).replace(char::is_whitespace, " ");
                let normalized = addrs_core::normalize(text);
                (scoring != normalized.text()).then(|| (c, scoring, normalized.text().to_owned()))
            })
            .collect();
        let expected = [
            ('İ', "i\u{307}", "i"),
            ('ı', "ı", "i"),
            // MATHEMATICAL ITALIC SMALL DOTLESS I, which NFKC turns into ı.
            ('\u{1D6A4}', "ı", "i"),
        ]
        .map(|(c, scoring, normalized)| (c, scoring.to_owned(), normalized.to_owned()));
        assert_eq!(differing, expected);
    }
}
