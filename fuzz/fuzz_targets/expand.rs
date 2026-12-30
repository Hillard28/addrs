//! Expansion of any string with the repository's dictionaries: no panic, no
//! more variants than the limit, each once, in NFC, lowercase and with single
//! spaces, a lower limit gives the first ones of a higher one, and variants
//! are left out only when the limit is reached. For ASCII text also: two numbers
//! never become one, except in languages with rules for numbers written as words, no
//! number is new but those of Roman numerals, and no punctuation is left but what has to stay.

#![no_main]

use std::collections::HashSet;
use std::path::Path;
use std::sync::LazyLock;

use addrs_dict::{Checks, Lookup, compile, load};
use addrs_expand::{Expander, Options};
use icu_normalizer::ComposingNormalizerBorrowed;
use libfuzzer_sys::fuzz_target;

static EXPANDER: LazyLock<Expander<Vec<u8>>> = LazyLock::new(|| {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../dictionaries");
    let files = compile(&load(&root).expect("loads")).expect("compiles");
    let lookups = files.lookups.into_iter();
    Expander::new(lookups.map(|file| Lookup::open(file.bytes, Checks::Full).expect("opens")))
        .expect("has `all`")
});

/// Languages with different dictionaries, ASCII forms and routes, and one
/// without a dictionary.
const LANGUAGES: [&[&str]; 23] = [
    &[],
    &["en"],
    &["de-AT"],
    &["es", "pt-BR"],
    &["fr", "nl"],
    &["it"],
    &["nn"],
    &["ru"],
    &["uk", "ru"],
    &["bg", "el"],
    &["ja"],
    &["ko"],
    &["zh-HK", "en"],
    &["tr", "th"],
    &["xx", "en-RU"],
    &["hi", "en"],
    &["mr"],
    &["ne"],
    &["ca"],
    &["ar"],
    &["fa", "en"],
    &["ur"],
    &["he"],
];
/// Languages in which words become numbers.
const WITH_NUMBER_WORDS: [&str; 8] = ["en", "de-AT", "en-RU", "es", "pt-BR", "fr", "nl", "it"];
const COUNTRIES: [Option<&str>; 5] = [None, Some("RU"), Some("CN"), Some("DE"), Some("JP")];

fn numbers(text: &str) -> HashSet<&str> {
    let parts = text.split(|c: char| !c.is_ascii_digit());
    parts.filter(|part| !part.is_empty()).collect()
}

/// The values of the words in `text` that are Roman numerals of `min` letters or more, of
/// I, V and X.
fn roman_numerals(text: &str, min: usize) -> HashSet<String> {
    let words = text.split(|c: char| !c.is_ascii_alphanumeric());
    let value = |word: &str| {
        let mut values = Vec::new();
        for c in word.chars() {
            values.push(match c.to_ascii_lowercase() {
                'i' => 1,
                'v' => 5,
                'x' => 10,
                _ => return None,
            });
        }
        let next = values.iter().skip(1).chain([&0]);
        let pairs = values.iter().zip(next);
        let value: i32 = pairs.map(|(v, next)| if v < next { -v } else { *v }).sum();
        Some(value.to_string())
    };
    words
        .filter(|word| word.len() >= min)
        .filter_map(value)
        .collect()
}

fuzz_target!(|input: (u8, u8, u8, &str)| {
    let (languages, country, limit, address) = input;
    let options = Options {
        languages: LANGUAGES[usize::from(languages) % LANGUAGES.len()],
        country: COUNTRIES[usize::from(country) % COUNTRIES.len()],
        limit: usize::from(limit) % 64,
    };
    let expansions = EXPANDER.expand(address, &options);
    let variants = expansions.variants();
    assert!(variants.len() <= options.limit);
    assert!(!expansions.is_truncated() || variants.len() == options.limit);
    assert_eq!(
        variants.iter().collect::<HashSet<_>>().len(),
        variants.len()
    );
    let has_number_words = options
        .languages
        .iter()
        .any(|l| WITH_NUMBER_WORDS.contains(l));
    let min = if options.languages.contains(&"ca") {
        1
    } else {
        2
    };
    let romans = roman_numerals(address, min);
    for variant in variants {
        assert!(!variant.is_empty());
        assert!(ComposingNormalizerBorrowed::new_nfc().is_normalized(variant));
        assert_eq!(variant.to_lowercase(), *variant);
        let words: Vec<_> = variant.split_whitespace().collect();
        assert_eq!(words.join(" "), *variant);
        if address.is_ascii() {
            let typed = numbers(address);
            let is_known = |number: &&str| typed.contains(number) || romans.contains(*number);
            assert!(has_number_words || numbers(variant).iter().all(is_known));
            assert!(!variant.contains(['!', '"', '$', '(', ')', '*', ',', ':', ';', '<', '=']));
            assert!(!variant.contains(['>', '?', '[', '\\', ']', '^', '_', '`', '{', '|', '}']));
        }
    }
    let more = EXPANDER.expand(
        address,
        &Options {
            limit: options.limit + 1,
            ..options
        },
    );
    assert!(more.variants().starts_with(variants));
    assert!(expansions.is_truncated() || more == expansions);
});
