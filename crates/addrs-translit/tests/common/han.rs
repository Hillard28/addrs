//! ICU4X's readings of single Han characters, for `tests/han.rs` and for
//! `examples/han_readings.rs`, which includes this file by path.

use addrs_translit::Transliterator;
use icu_normalizer::ComposingNormalizerBorrowed;
use icu_properties::CodePointMapData;
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup, Script};

/// CLDR's general Han-Latin rules. They cover Simplified and Traditional.
pub fn icu4x() -> Transliterator {
    Transliterator::new("und-Latn-t-und-hans").expect("builds")
}

/// Every Han letter that text in NFC can have, in order. `々` is one too.
pub fn characters() -> impl Iterator<Item = char> {
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    let scripts = CodePointMapData::<Script>::new();
    let categories = CodePointMapData::<GeneralCategory>::new();
    ('\u{2E80}'..=char::MAX).filter(move |&c| {
        scripts.get(c) == Script::Han
            && GeneralCategoryGroup::Letter
                .union(GeneralCategoryGroup::Number)
                .contains(categories.get(c))
            && nfc.is_normalized(c.encode_utf8(&mut [0; 4]))
    })
}

/// The reading of `c`. `None` if there is none: ICU4X leaves the character as it
/// is, or, for `々`, writes `⓶`, which it uses inside its rules.
pub fn reading(icu4x: &Transliterator, c: char) -> Option<String> {
    let latin = icu4x.transliterate(&c.to_string());
    is_latin(&latin).then_some(latin)
}

/// Whether `text` has only Latin letters.
pub fn is_latin(text: &str) -> bool {
    let scripts = CodePointMapData::<Script>::new();
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_alphabetic() && scripts.get(c) == Script::Latin)
}
