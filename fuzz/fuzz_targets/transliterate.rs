//! Transliteration of any string, through the routing and through the table
//! engine: no panic, a form is in NFC, not blank, not the text itself and has
//! no letter outside Latin, composed and decomposed text give the same, and
//! Latin text has no form.

#![no_main]

use std::sync::LazyLock;

use addrs_translit::{Table, tables, transliterate};
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use icu_properties::CodePointMapData;
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup, Script};
use libfuzzer_sys::fuzz_target;

static TABLES: LazyLock<[Table; 3]> = LazyLock::new(|| {
    let compile = |name, text| Table::compile(name, text).expect("compiles");
    [
        compile(
            "test",
            include_str!("../../testdata/translit/tables/test.toml"),
        ),
        compile(
            "test-nfd",
            include_str!("../../testdata/translit/tables/test-nfd.toml"),
        ),
        compile(
            "test-spaced",
            include_str!("../../testdata/translit/tables/test-spaced.toml"),
        ),
    ]
});

/// Every way through the routing.
const PLACES: [(Option<&str>, Option<&str>); 18] = [
    (None, None),
    (Some("be"), None),
    (Some("bg"), None),
    (Some("kk"), None),
    (Some("ky"), None),
    (Some("mk"), None),
    (Some("mn"), None),
    (Some("ru"), None),
    (Some("sr"), None),
    (Some("uk"), None),
    (Some("ja"), Some("JP")),
    (Some("ko"), Some("KR")),
    (Some("zh"), Some("CN")),
    (Some("zh-Hant"), Some("TW")),
    (Some("hi"), None),
    (Some("mr"), None),
    (Some("ne"), None),
    (Some("sa"), None),
];

fuzz_target!(|input: (u8, &str)| {
    let (place, text) = input;
    let (language, country) = PLACES[usize::from(place) % PLACES.len()];
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    let nfd = DecomposingNormalizerBorrowed::new_nfd();
    let (composed, decomposed) = (nfc.normalize(text), nfd.normalize(text));

    let form = transliterate(text, language, country);
    if let Some(form) = &form {
        assert!(nfc.is_normalized(form));
        assert!(!form.trim().is_empty());
        assert_ne!(*form, composed);
        assert!(!form.chars().any(is_letter_outside_latin));
    }
    if text.is_ascii() {
        assert_eq!(form, None);
    }
    assert_eq!(transliterate(&composed, language, country), form);
    assert_eq!(transliterate(&decomposed, language, country), form);

    for table in TABLES.iter().chain(tables()) {
        let form = table.transliterate(text);
        assert!(nfc.is_normalized(&form));
        assert_eq!(table.transliterate(&composed), form);
        assert_eq!(table.transliterate(&decomposed), form);
    }
});

fn is_letter_outside_latin(c: char) -> bool {
    let category = CodePointMapData::<GeneralCategory>::new().get(c);
    let script = CodePointMapData::<Script>::new().get(c);
    GeneralCategoryGroup::Letter.contains(category)
        && !matches!(script, Script::Latin | Script::Common | Script::Inherited)
}
