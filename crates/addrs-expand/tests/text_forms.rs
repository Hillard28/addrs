//! The forms of what is in no phrase: punctuation, hyphens, apostrophes,
//! initials, slashes, letters with digits, and case. With the repository's
//! dictionaries, because what is a phrase matters here.

mod common;

use std::collections::BTreeSet;
use std::sync::LazyLock;

use addrs_expand::{DEFAULT_LIMIT, Expander, Options};
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;

static EXPANDER: LazyLock<Expander<Vec<u8>>> =
    LazyLock::new(|| Expander::new(common::lookups("dictionaries")).expect("has `all`"));

/// The variants in `languages`, which are divided by `+`.
fn variants_up_to(limit: usize, languages: &str, address: &str) -> Vec<String> {
    let languages: Vec<&str> = languages.split('+').filter(|l| !l.is_empty()).collect();
    let options = Options {
        languages: &languages,
        limit,
        ..Options::default()
    };
    EXPANDER.expand(address, &options).into_variants()
}

fn variants(languages: &str, address: &str) -> Vec<String> {
    variants_up_to(DEFAULT_LIMIT, languages, address)
}

/// Every two of `spellings` have a variant in common.
#[track_caller]
fn assert_match(languages: &str, spellings: &[&str]) {
    let all: Vec<_> = spellings.iter().map(|a| variants(languages, a)).collect();
    for (at, one) in all.iter().enumerate() {
        for (other_at, other) in all.iter().enumerate().skip(at + 1) {
            assert!(
                one.iter().any(|variant| other.contains(variant)),
                "{} and {}:\n{one:?}\n{other:?}",
                spellings[at],
                spellings[other_at],
            );
        }
    }
}

#[track_caller]
fn assert_no_match(languages: &str, one: &str, other: &str) {
    let (first, second) = (variants(languages, one), variants(languages, other));
    let shared: Vec<_> = first.iter().filter(|v| second.contains(v)).collect();
    assert!(shared.is_empty(), "{one} and {other}: {shared:?}");
}

#[track_caller]
fn assert_gives(languages: &str, address: &str, expected: &[&str]) {
    let variants = variants(languages, address);
    for expected in expected {
        assert!(
            variants.iter().any(|v| v == expected),
            "{address}, no {expected}: {variants:?}"
        );
    }
}

/// No variant has one of these words.
#[track_caller]
fn assert_no_words(languages: &str, address: &str, words: &[&str]) {
    let variants = variants(languages, address);
    assert!(!variants.is_empty());
    for variant in &variants {
        let has = |word: &&str| format!(" {variant} ").contains(&format!(" {word} "));
        assert!(!words.iter().any(has), "{address}: {variant}");
    }
}

#[test]
fn hyphens() {
    for loose in ["avenue des champs elysees", "AVENUE DES CHAMPSELYSEES"] {
        assert_match("fr", &["av. des Champs-Élysées", loose]);
    }
    assert_match("de", &["Karl-Marx-Allee 5", "Karl Marx Allee 5"]);
    assert_match("de", &["Dr.-Karl-Renner-Ring 3", "Dr Karl Renner Ring 3"]);
    assert_match("fr", &["J.-P. Sartre", "J.P. Sartre", "JP Sartre"]);
    // Between a letter and a digit.
    assert_match("fr", &["B-1050", "B 1050", "B1050"]);
    assert_match("es", &["Calle 52 431-D", "Calle 52 431 D", "Calle 52 431D"]);
    assert_match("fi", &["Itäkatu 1 2-kerros", "Itäkatu 1 2 kerros"]);
    assert_match(
        "en",
        &["932 HWY-1, Saint-Constant", "932 HWY1 Saintconstant"],
    );
    // One letter in Cyrillic, but two in Latin, which stay whole after a number.
    for latin in ["5-ya ulitsa", "5 ya ulitsa", "5ya ulitsa"] {
        assert_match("ru", &["5-я улица", latin]);
    }
}

#[test]
fn ranges() {
    for range in [
        "12–14", "12—14", "12−14", "12－14", "12 - 14", "12 -14", "12- 14",
    ] {
        assert_match("en", &["12-14 Main St", &format!("{range} Main St")]);
        for address in [range, "12-14", "12A-14B", "5-7-1"] {
            for variant in variants("en", &format!("{address} Main St")) {
                assert!(!variant.contains("1214") && !variant.contains("571"));
            }
        }
    }
    assert_match("en", &["12A - 14B Main St", "12A-14B Main St"]);
    assert_no_match("en", "12-14 Main St", "1214 Main St");
    assert_no_match("en", "12-14 Main St", "12 14 Main St");
    // Next to every loose form of the other marks.
    assert_match("en", &["12 - 14 O'Connell St", "12-14 OConnell St"]);
    assert_match(
        "de",
        &["Friedrich-Ebert-Str. 23 - 25", "Friedrich Ebert Str. 23-25"],
    );
    assert_match(
        "fr",
        &[
            "12 - 14 av. des Champs-Élysées",
            "12-14 avenue des Champs Elysees",
        ],
    );
    // In Brazil, what follows is mostly the apartment.
    assert_match("pt", &["Rua D'Ávila, 335 - 105", "Rua Dávila 335 105"]);
}

#[test]
fn floors_below_the_ground() {
    for (language, below, above) in [
        ("en", "Level -1", "Level 1"),
        ("en", "-1 floor", "1 floor"),
        ("de", "-1. OG", "1. OG"),
        ("es", "Piso -1", "Piso 1"),
        ("es", "Piso: −1", "Piso: 1"),
    ] {
        assert_no_match(language, below, above);
    }
    assert_match("es", &["Calle Mayor 5, piso -1", "C/ Mayor 5 piso −1"]);
    // Not next to a floor.
    assert_match("en", &["No -12 Main St", "No 12 Main St"]);
}

#[test]
fn apostrophes() {
    let spellings = ["'", "’", "‘", "`", "´", "ʼ", "′", ""].map(|a| format!("5 O{a}Connell St"));
    assert_match("en", &spellings.each_ref().map(String::as_str));
    assert_match("en", &["John's Rd", "Johns Road"]);
    assert_match("en", &["James' St", "James Street"]);
    assert_match(
        "fr",
        &["12 rue d`Artois", "12 rue d'Artois", "12 rue dArtois"],
    );
    assert_match("it", &["Via dell`Edilizia", "Via dell'Edilizia"]);
    assert_match("it", &["VIA NICOLA CAMILLO`", "Via Nicola Camillò"]);
    assert_match("nl", &["'s-Gravenhage", "s Gravenhage", "'s Gravenhage"]);
    assert_match(
        "el",
        &[
            "Γ΄ Σεπτεμβρίου 5",
            "Γ' Σεπτεμβρίου 5",
            "Γ’ Σεπτεμβρίου 5",
            "Γ´ Σεπτεμβρίου 5",
        ],
    );
    assert_match("uk", &["вул. Кам’янецька 5", "vul. Kamyanetska 5"]);
}

#[test]
fn letters_with_digits() {
    assert_gives("en", "4B Main St", &["4b main street", "4 b main street"]);
    assert_gives("en", "PH1", &["ph1", "penthouse 1"]);
    assert_gives("en", "Apt4B", &["apartment 4 b"]);
    assert_match("en", &["Apt4B", "Apt 4B", "Apartment 4 B"]);
    assert_match("de", &["Hauptplatz 5a", "Hauptplatz 5 A", "Hauptplatz 5/A"]);
    // Ordinals (`tests/numbers.rs`) and map codes stay whole.
    assert_eq!(variants("en", "F8M7+C9"), ["f8m7+c9"]);
    assert_match("pt", &["Rua Sá N.º16", "Rua Sá n.º 16"]);

    // A single letter after the number is only looked up as a direction, and
    // only in English.
    assert_match("en", &["214E Hemlock Ln", "214 East Hemlock Lane"]);
    assert_no_words("en", "12C Main Rd", &["center", "centre", "central"]);
    assert_no_words("en", "12S Main Rd", &["san"]);
    for address in ["12B", "12D"] {
        assert_no_words("tr", address, &["batı", "bati", "doğu", "dogu", "daire"]);
    }
    for address in ["3e étage", "3e Avenue"] {
        assert_no_words("fr", address, &["est"]);
    }
    // Nor in a code.
    assert_no_words(
        "en+fr",
        "L5B 3N4",
        &["lane", "level", "left", "north", "nord"],
    );
    assert_match("en+fr", &["L5B 3N4", "L5B3N4", "l5b 3n4"]);
    assert_no_words("en", "W0V5", &["west"]);
    assert_gives("en", "4b2", &["4b2", "4 b 2"]);
}

#[test]
fn slashes() {
    assert_match(
        "en",
        &[
            "U3/25 Smith St",
            "Unit 3, 25 Smith St",
            "Unit 3/25 Smith St",
        ],
    );
    assert_match("en", &["Unit 1/2 Main St", "Unit 1, 2 Main St"]);
    assert_gives(
        "pl",
        "ul. Długa 1/2",
        &["ulica dluga 1/2", "ulica dluga 1 2"],
    );
    // A fraction right after a number stays one.
    assert_match("en", &["12½ Main St", "12 1/2 Main St", "12 ½ Main St"]);
    assert_no_match("en", "12½ Main St", "121/2 Main St");
    assert_no_words("en", "5 1/2 Main St", &["5 1 2"]);
    assert_match("en", &["½ Main St", "1/2 Main St"]);
}

#[test]
fn punctuation_and_symbols() {
    assert_match("en", &["12 Main St., (rear)", "12 Main St rear"]);
    assert_match("en", &["St.Louis", "St. Louis", "Saint Louis"]);
    assert_match("en", &["A&B Rd", "A & B Rd", "A and B Rd"]);
    assert_match("en", &["📍12 Main St", "«12» Main St!", "12_Main St"]);
    assert_match("es", &["1° piso", "1º piso"]);
    assert_match("es", &["Calle Sol N° 5", "Calle Sol Nº 5", "Calle Sol nº5"]);
    assert_match("ca", &["Carrer Paral·lel 5", "Carrer Parallel 5"]);
    assert_match(
        "ru",
        &["Советская ул.", "Sovet·skaya ul.", "Sovetskaya ul."],
    );
    assert_gives("tr", "No:5 D:B", &["numara 5 daire b"]);
    assert_gives("sv", "S:t Eriksgatan 5", &["sankt eriksgatan 5"]);
    assert_gives("en", "Km 3.5", &["km 3.5"]);
    // Nothing is left to compare.
    for address in ["", " ", "?!", "- (.) -", "📍"] {
        assert!(variants("en", address).is_empty(), "{address}");
    }
}

#[test]
fn initials() {
    assert_match("en", &["A.B. Smith", "A. B. Smith", "AB Smith"]);
    // One of them is a phrase of its own.
    assert_match("de", &["J. S. Bach-Str.", "JS Bach-Str.", "J.S. Bach Str."]);
    assert_match("en", &["E. B. White Ave", "EB White Ave", "E.B. White Ave"]);
    assert_gives("en", "100 N. W. 5th Ave", &["100 northwest 5th avenue"]);
    assert_match("en", &["J.R. Smith", "J. R. Smith"]);
    // One of them is a phrase whose canonical form is the letter itself: `И.`
    // ("and") in Bulgarian and Russian, and `S.` and `K.` in Slovak.
    assert_match("bg", &["бул. Е. И. Тотлебен 36", "бул. ЕИ Тотлебен 36"]);
    assert_match("sk", &["S. K. Neumanna 5", "SK Neumanna 5"]);
    let all = variants("en", "A. B. O'Connor Rd");
    assert_eq!(all[0], "ab o'connor road");
    assert!(all.contains(&"a b oconnor road".to_owned()), "{all:?}");
    assert_gives("en", "John F. Kennedy Blvd", &["john f kennedy boulevard"]);
    // Without periods they are not initials.
    assert_no_words("en", "Block A B", &["ab"]);
}

#[test]
fn turkish_case() {
    for language in ["tr", "az"] {
        assert_match(language, &["İSTİKLAL", "ISTIKLAL", "istiklal"]);
        assert_gives(language, "ISPARTA", &["ısparta", "isparta"]);
        assert_eq!(variants(language, "I\u{307}zmir"), ["izmir"]);
    }
    assert_eq!(variants("en", "ISPARTA"), ["isparta"]);
}

#[test]
fn arabic_letters() {
    for languages in ["ar", "fa", "ur", "en", ""] {
        for spellings in [
            &["شَارِع الإمام أحمد", "شارع الامام احمد", "ﺷﺎﺭﻉ الأمام أحمد"][..],
            &["مستشفى المنورة", "مستشفي المنوره"],
            &["مؤسسة حدائق", "موسسه حدايق"],
            &["محـافظة قنـا 5", "محافظة قنا 5"],
            &["خیابان آزادی ۱۲", "خيابان ازادي ۱۲"],
            &["طبقه\u{654} ۲", "طبقۀ ۲", "طبقه ۲"],
            &["لاہور", "لاھور", "لاهور"],
            &["Café أحمد", "Cafe احمد", "café احمد"],
        ] {
            assert_match(languages, spellings);
        }
    }
    // As typed, and in plain letters. No mixtures.
    assert_eq!(
        variants("ar", "مستشفى القاهرة"),
        ["مستشفى القاهرة", "مستشفي القاهره"]
    );
    assert_gives("ru", "Невский أحمد", &["невский احمد"]);
    assert_no_match("ar", "سينا", "سيناء");
    assert_no_match("ar", "١٢ـ١٤ شارع", "١٢١٤ شارع");
    assert_no_match("ar", "12ـ14 شارع", "1214 شارع");
    // Known limit: two words that differ only in these letters.
    assert_match("ar", &["على", "علي"]);
}

#[test]
fn hebrew_points() {
    for languages in ["he", "he+en", ""] {
        assert_match(languages, &["שְׁדֵרוֹת הֶרְצֵל 5", "שדרות הרצל 5"]);
        assert_match(languages, &["\u{FB2A}ד\u{FB4B}ת 5", "שדות 5"]);
    }
    assert_match("he", &["קוֹמָה 2", "קומה 2"]);
    // Nothing to change, so no more variants.
    assert_eq!(variants("he", "רחוב הרצל"), ["רחוב הרצל"]);
}

#[test]
fn scripts_without_spaces_keep_their_hyphens() {
    assert_gives(
        "zh",
        "建国路7楼-甲",
        &["建国路7楼-甲", "jianguo lu 7 lou jia"],
    );
    assert_gives("ja", "銀座5-7-1", &["銀座5-7-1"]);
}

/// The first combination as typed, then its loosest form, then its other loose
/// ones. Mixtures are left out, and so is the form as typed of the other
/// combinations.
#[test]
fn order() {
    assert_eq!(
        variants("fr", "Rue de l'Hay-les-Roses 4B"),
        [
            "rue de l'hay-les-roses 4b",
            "rue de l hay les roses 4 b",
            "rue de lhaylesroses 4 b",
        ]
    );
    let all = variants("en", "4B Smith-Jones St");
    assert_eq!(
        all,
        [
            "4b smith-jones street",
            "4 b smith jones street",
            "4 b smithjones street",
            "4 b smith jones saint",
            "4 b smithjones saint",
        ]
    );
}

/// Phrases inside a token: prefixes, suffixes, elisions and the number sign.
#[test]
fn phrases_inside_a_token() {
    assert_gives("de", "Marktstrasse", &["marktstrasse", "markt strasse"]);
    assert_gives("de", "Hauptstr. 5", &["hauptstrasse 5", "haupt strasse 5"]);
    assert_gives("en", "#2f", &["number 2f", "number 2 f"]);
    assert_gives("en", "#PH", &["number ph", "number penthouse"]);
    assert_gives("fr", "l'Église", &["l'eglise", "l eglise", "leglise"]);
    assert_gives("fr", "l’Église", &["l'eglise", "l eglise", "leglise"]);
    // An inseparable suffix stays joined, with each of its meanings.
    assert_gives("de", "Hambg.", &["hamburg", "hamberg"]);
    assert_no_words("de", "Hambg.", &["burg", "berg"]);
    // The text as typed is kept where it may be meant.
    assert_gives("nl", "Weth.", &["weth", "wet hof"]);
    assert_gives("de", "Distr.", &["distr", "di strasse"]);
    // The rest is never looked up.
    assert_no_words("de", "Oberst", &["straße", "strasse", "sankt"]);
    // Too short a rest.
    assert_no_words("nl", "Mgr. Nolenslaan", &["gracht"]);
    // One form of hyphens for the whole address, elisions included.
    assert_gives(
        "fr",
        "Rue de l'Hay-les-Roses",
        &["rue de l hay les roses", "rue de lhaylesroses"],
    );
}

/// What people type for a phrase inside a token, short or in full, joined or
/// apart.
#[test]
fn phrases_inside_a_token_match() {
    assert_match(
        "de",
        &["Austr. 3", "Austraße 3", "Au Straße 3", "Au-Str. 3"],
    );
    assert_match(
        "de",
        &[
            "Hauptstr. 5",
            "Hauptstraße 5",
            "Haupt Straße 5",
            "HAUPTSTRASSE 5",
        ],
    );
    assert_match(
        "fi",
        &[
            "Mannerheimint. 1",
            "Mannerheimintie 1",
            "Mannerheimin tie 1",
        ],
    );
    // Swedish `g.` is only `gata`, not `gatan`.
    assert_match("sv", &["Storg. 4", "Storgata 4", "Stor gata 4"]);
    assert_match("nb", &["Storg. 4", "Storgata 4"]);
    for other in ["Rue de l Eglise", "Rue de Leglise", "rue de l’église"] {
        assert_match("fr", &["Rue de l'Église", other]);
    }
    assert_match(
        "de",
        &["Oberdorfstr. 2", "Oberdorf Str. 2", "Ober Dorfstraße 2"],
    );
    assert_match("nl", &["Hoofdstr. 4B", "Hoofdstraat 4 b", "Hoofdstraat 4B"]);
    assert_match("en", &["Apt #5", "Apt # 5", "Apt Number 5"]);
    // What follows a number sign is looked up, but a single letter only as the
    // start of a longer phrase.
    assert_match("en", &["12 Main St #PH", "12 Main St # PH"]);
    assert_match("en", &["12 Main St #STE 5", "12 Main St # STE 5"]);
    assert_match("en", &["12 Main St #BSMT", "12 Main St # BSMT"]);
    assert_match("es", &["Cra. 17 #N° 9 - 31", "Cra. 17 # N° 9 - 31"]);
    assert_no_words("en", "12 Main St #C", &["center"]);
    assert_match("da", &["Bygade 3", "By Gade 3"]);
    // Plain forms: the suffix typed without its accents.
    assert_match("sv", &["Storvagen 1", "Storvägen 1", "Stor vägen 1"]);
}

/// Known limits of phrases inside a token.
#[test]
fn phrases_inside_a_token_known_limits() {
    // A rest of one letter is too short.
    assert_no_match("da", "Åvej 3", "Å Vej 3");
    // The rest is not looked up.
    assert_no_words("fr", "l'Av. Foch", &["avenue"]);
}

/// Two ways to write an address meet in the loosest form of the first
/// combination, so a low limit must not leave it out.
#[test]
fn a_low_limit_keeps_the_loosest_form() {
    let one = "4B St. O'Neil-Smith Dr, Unit 3/25";
    let other = "4 b St ONeil Smith Dr Unit 3 25";
    let [first, second] = [one, other].map(|a| variants_up_to(2, "en", a));
    assert_eq!(first.len(), 2);
    assert!(
        first.iter().any(|v| second.contains(v)),
        "{first:?} {second:?}"
    );
}

/// Every variant is a way to write the address, so it has a variant in common
/// with it.
#[test]
fn every_variant_matches_its_address() {
    for (languages, address) in [
        ("en", "Unit 3/25 O'Connell-Smith St., Apt4B"),
        ("en", "12 - 14 St. John's Rd (rear), Level -1"),
        ("en", "A.B. Smith Dr 12½, HWY-1"),
        ("en+fr", "825 3e Avenue, Val-d'Or, QC J9P 1T2"),
        ("de", "Dr.-Karl-Renner-Str. 23 - 25a, 3. OG"),
        ("fr", "12 bis, av. des Champs-Élysées, B-1050"),
        ("es", "C/ Mayor s/n, 1° piso, Pta. 4-B"),
        ("it", "VIA DELL`EDILIZIA 12/A"),
        ("pt", "Rua D'Ávila, 335 - 105"),
        ("ru", "5-я Советская ул. 12к3, кв. 4"),
        ("uk", "вул. Кам’янецька 5-Б"),
        ("tr", "İSTİKLAL CAD. NO:5 D:B"),
        ("el", "Γ΄ Σεπτεμβρίου 5-7"),
        ("ko", "종로구 세종대로 209-1, 101동"),
        ("zh", "北京市朝阳区建国路88号-3"),
    ] {
        let all = variants(languages, address);
        for variant in &all {
            let again = variants(languages, variant);
            assert!(
                again.iter().any(|v| all.contains(v)),
                "{address}: {variant}: {again:?}"
            );
        }
    }
}

/// Digits, marks and words that touch in any way.
fn marked_text() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        3 => prop::sample::select(vec!["1", "12", "214", "0", "½"]),
        3 => prop::sample::select(vec!["a", "E", "St", "Main", "PH", "floor", "Level", "d'", "I"]),
        5 => prop::sample::select(vec![
            "-", "–", "−", "/", ".", "'", "’", "`", ",", ":", "(", ")", "&", "+", "#", "°", "\"",
        ]),
        3 => Just(" "),
    ];
    prop::collection::vec(piece, 0..14).prop_map(|pieces| pieces.concat())
}

fn numbers(text: &str) -> BTreeSet<&str> {
    let parts = text.split(|c: char| !c.is_ascii_digit());
    parts.filter(|part| !part.is_empty()).collect()
}

/// The values of the words in `text` that are Roman numerals: `II` and `III`, and a
/// single `I` if French is one of the languages. [`marked_text`] has no `V` or `X`.
fn roman_numerals(languages: &str, text: &str) -> Vec<&'static str> {
    let reads_single = languages.split('+').any(|language| language == "fr");
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(|word| match word {
            "I" if reads_single => Some("1"),
            "II" => Some("2"),
            "III" => Some("3"),
            _ => None,
        })
        .collect()
}

/// The numbers in the variants are those of the address, and no punctuation is
/// left but what has to stay.
fn check_numbers_and_punctuation(languages: &str, address: &str) -> Result<(), TestCaseError> {
    let mut typed = numbers(address);
    if address.contains('½') {
        typed.extend(["1", "2"]);
    }
    typed.extend(roman_numerals(languages, address));
    for variant in variants(languages, address) {
        prop_assert!(numbers(&variant).is_subset(&typed), "{:?}", variant);
        prop_assert!(
            !variant.contains([',', ':', '(', ')', '"', '`', '’', '–', '−', '°']),
            "{:?}",
            variant
        );
        let inside: Vec<char> = variant.chars().collect();
        for (at, _) in inside.iter().enumerate().filter(|(_, c)| **c == '.') {
            let is_digit = |at: Option<usize>| {
                at.and_then(|at| inside.get(at))
                    .is_some_and(char::is_ascii_digit)
            };
            prop_assert!(
                is_digit(at.checked_sub(1)) && is_digit(Some(at + 1)),
                "{:?}",
                variant
            );
        }
    }
    Ok(())
}

/// Roman numerals are numbers that were typed, too.
#[test]
fn roman_numerals_are_typed_numbers() {
    for languages in ["en", "tr", "en+fr"] {
        for address in ["II", "II-"] {
            assert_gives(languages, address, &["2"]);
            check_numbers_and_punctuation(languages, address).expect("2 was typed");
        }
    }
    // Only French reads a single letter.
    assert!(roman_numerals("en", "I St").is_empty());
    assert_eq!(roman_numerals("en+fr", "I St"), ["1"]);
}

proptest! {
    /// Whatever stands between two numbers, they never become one. And no
    /// punctuation is left but what has to stay.
    #[test]
    fn numbers_never_join_and_punctuation_goes(
        address in marked_text(),
        languages in prop::sample::select(vec!["en", "tr", "en+fr"]),
    ) {
        check_numbers_and_punctuation(languages, &address)?;
    }
}
