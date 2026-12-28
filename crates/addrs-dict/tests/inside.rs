//! Finds phrases inside tokens, with the repository's dictionaries and the
//! fixture `testdata/dict/inside/`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use addrs_core::{normalize_tokens, tokenize};
use addrs_dict::{ALL, Affix, AffixKind, Checks, Lookup, compile, find_inside, find_phrases, load};
use proptest::prelude::*;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn open(path: &str) -> BTreeMap<String, Lookup<Vec<u8>>> {
    let dictionaries = load(&workspace().join(path)).unwrap_or_else(|err| panic!("{err}"));
    let compiled = compile(&dictionaries).expect("compiles");
    compiled
        .lookups
        .into_iter()
        .map(|file| {
            let lookup = Lookup::open(file.bytes, Checks::Full).expect("opens");
            (file.directory, lookup)
        })
        .collect()
}

static REPOSITORY: LazyLock<BTreeMap<String, Lookup<Vec<u8>>>> =
    LazyLock::new(|| open("dictionaries"));
static FIXTURE: LazyLock<BTreeMap<String, Lookup<Vec<u8>>>> =
    LazyLock::new(|| open("testdata/dict/inside"));

fn lookups(
    dictionaries: &'static BTreeMap<String, Lookup<Vec<u8>>>,
    language: &str,
) -> [&'static Lookup<Vec<u8>>; 2] {
    [&dictionaries[language], &dictionaries[ALL]]
}

fn render_affix(out: &mut String, text: &str, name: &str, affix: &Affix<'_, Vec<u8>, 2>) {
    let stored = affix.stored();
    let literal = if affix.may_be_literal() {
        ", may be literal"
    } else {
        ""
    };
    writeln!(
        out,
        "    {name} [{}] {:?}, characters {:?}{literal}",
        &text[stored.bytes],
        affix.kind(),
        stored.chars
    )
    .expect("writes");
    for reading in affix.readings() {
        writeln!(out, "        {}: {}", reading.category, reading.canonical).expect("writes");
    }
}

/// One entry per text: what is found inside each token that no phrase covers.
fn render_in(
    dictionaries: &'static BTreeMap<String, Lookup<Vec<u8>>>,
    language: &str,
    texts: &[&str],
) -> String {
    let lookups = lookups(dictionaries, language);
    let mut out = String::new();
    for text in texts {
        writeln!(out, "{text}").expect("writes");
        let tokens = tokenize(text);
        let normalized = normalize_tokens(text, &tokens);
        let covered: Vec<_> = find_phrases(lookups, &tokens, &normalized)
            .map(|phrase| phrase.tokens())
            .collect();
        for index in 0..tokens.len() {
            if covered.iter().any(|range| range.contains(&index)) {
                continue;
            }
            let Some(inside) = find_inside(lookups, &tokens, &normalized, index) else {
                continue;
            };
            writeln!(out, "  token {index}, tokens {:?}", inside.tokens()).expect("writes");
            if let Some(prefix) = inside.prefix() {
                render_affix(&mut out, text, "prefix", prefix);
            }
            if let Some(rest) = inside.rest() {
                writeln!(
                    out,
                    "    rest [{}] characters {:?}",
                    &text[rest.bytes], rest.chars
                )
                .expect("writes");
            }
            if let Some(suffix) = inside.suffix() {
                render_affix(&mut out, text, "suffix", suffix);
            }
        }
    }
    out
}

fn render(language: &str, texts: &[&str]) -> String {
    render_in(&REPOSITORY, language, texts)
}

#[test]
fn suffixes() {
    insta::assert_snapshot!(render(
        "de",
        &[
            "Marktstrasse",
            "Hauptstraße 5",
            "Hauptstr. 5",
            "HAUPTSTR.5",
            "Hauptstraße.",
            "Austr.",
            "Austraße",
            "Hambg.",
            "Hamburg",
            // A prefix in front of an inseparable suffix.
            "Oberdorf",
            "Oberdorfstr.",
            "Hinterdorfstraße",
            // Fewer letters than the rules ask for.
            "Kbg.",
            "Wstr.",
            // The rest is not looked up: never `ober` and `st` for "straße".
            "Oberst",
            // `Distr.` may be "district": the rest of an abbreviation has two
            // letters.
            "Distr.",
            // Initials are not searched.
            "J.Str.",
        ]
    ));
}

#[test]
fn suffixes_in_other_languages() {
    let mut out = String::new();
    for (language, texts) in [
        // `stwg.` (steenweg) is longer, but its rest would have two letters.
        (
            "nl",
            &["Hoofdstr. 4B", "Kerkstraat", "Mgr.", "Weth.", "Postwg."][..],
        ),
        ("sv", &["Storgatan", "Storg.", "Storvagen", "Ågatan"]),
        ("nb", &["Storgata", "Storg.", "Ludv."]),
        ("da", &["Nørregade", "Norregaard", "Åvej", "Bygade"]),
        ("fi", &["Mannerheimintie", "Mannerheimint.", "Rak."]),
    ] {
        writeln!(out, "== {language}").expect("writes");
        out.push_str(&render(language, texts));
    }
    insta::assert_snapshot!(out);
}

#[test]
fn elisions_and_number_signs() {
    let mut out = String::new();
    for (language, texts) in [
        (
            "fr",
            &["l'Avenue", "l’Avenue", "L'ÉGLISE", "d'8", "l'", "Qu'Elle"][..],
        ),
        ("it", &["dall'Orto", "Sant'Anna", "dell'8"]),
        ("en", &["#5", "Apt #4B", "#B", "##5", "＃5", "#A.B. 5"]),
        ("de", &["#5"]),
        // No dictionary of Japanese has `#`.
        ("ja", &["#5"]),
    ] {
        writeln!(out, "== {language}").expect("writes");
        out.push_str(&render(language, texts));
    }
    insta::assert_snapshot!(out);
}

#[test]
fn rules_of_the_fixture() {
    insta::assert_snapshot!(render_in(
        &FIXTURE,
        "de",
        &[
            // A short form without a period is an abbreviation too.
            "Hauptxstr",
            "Abxstr",
            // A part of one letter needs three in the rest.
            "Hausq",
            "Abcq",
            "Abq",
            // A suffix that would start inside `ß`, whose match form is `ss`.
            "Fuß",
            "Fuss",
            // The longest suffix, and the longest prefix before it.
            "Vorderhintergasse",
        ]
    ));
}

#[test]
fn the_tokens_of_a_period_are_left_out_without_a_suffix() {
    let lookups = lookups(&REPOSITORY, "fr");
    let text = "l'Av.";
    let tokens = tokenize(text);
    let normalized = normalize_tokens(text, &tokens);
    let inside = find_inside(lookups, &tokens, &normalized, 0).expect("has an elision");
    assert_eq!(inside.tokens(), 0..1);
    assert_eq!(inside.prefix().map(Affix::kind), Some(AffixKind::Elision));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// Any text: parts are inside their token, in order, and never overlap.
    #[test]
    fn never_panics_and_ranges_fit(
        text in r"(\PC|[ʼ’'#.ßẞ]|str|gasse|l'|ober|dorf|tie|g\.){0,12}",
        language in prop::sample::select(vec!["de", "fr", "sv", "nl", "fi", "en", "it", "da"]),
    ) {
        let lookups = lookups(&REPOSITORY, language);
        let tokens = tokenize(&text);
        let normalized = normalize_tokens(&text, &tokens);
        for index in 0..tokens.len() + 2 {
            let Some(inside) = find_inside(lookups, &tokens, &normalized, index) else {
                continue;
            };
            let token = &tokens[index];
            let end = tokens[inside.tokens().end - 1].chars.end;
            let mut at = token.chars.start;
            let ranges = [
                inside.prefix().map(Affix::stored),
                inside.rest(),
                inside.suffix().map(Affix::stored),
            ];
            for range in ranges.into_iter().flatten() {
                prop_assert!(at <= range.chars.start && range.chars.start < range.chars.end);
                prop_assert!(text.get(range.bytes.clone()).is_some());
                at = range.chars.end;
            }
            prop_assert!(at <= end);
            for affix in [inside.prefix(), inside.suffix()].into_iter().flatten() {
                prop_assert!(affix.readings().next().is_some());
            }
        }
    }
}
