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

/// What span trimming removes from either end: Unicode `White_Space` or
/// punctuation.
pub fn is_trimmed(c: char) -> bool {
    c.is_whitespace() || is_punctuation(c)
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
