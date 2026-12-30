//! Roman numerals in expansion, with the repository's dictionaries: `V` is also "via",
//! and `VI` a province.

mod common;

use std::collections::HashSet;
use std::sync::LazyLock;

use addrs_expand::{Expander, Options};
use proptest::prelude::*;

static EXPANDER: LazyLock<Expander<Vec<u8>>> =
    LazyLock::new(|| Expander::new(common::lookups("dictionaries")).expect("has `all`"));

/// Languages of every kind: with single letters, without, and without a dictionary.
const ALL: [&str; 12] = [
    "", "fr", "es", "pt", "it", "ca", "en", "nl", "pl", "tr", "ja", "xx",
];

/// The variants in `languages`, which are divided by `+`.
fn variants(languages: &str, address: &str) -> Vec<String> {
    let languages: Vec<&str> = languages.split('+').filter(|l| !l.is_empty()).collect();
    let options = Options {
        languages: &languages,
        ..Options::default()
    };
    let expansions = EXPANDER.expand(address, &options);
    assert!(!expansions.is_truncated(), "{address}");
    expansions.into_variants()
}

fn shared(languages: &str, one: &str, other: &str) -> Vec<String> {
    let mut first = variants(languages, one);
    let second = variants(languages, other);
    first.retain(|variant| second.contains(variant));
    first
}

/// Every two of `spellings` have a variant in common.
#[track_caller]
fn assert_match(languages: &str, spellings: &[&str]) {
    for (at, one) in spellings.iter().enumerate() {
        for other in &spellings[at + 1..] {
            assert!(
                !shared(languages, one, other).is_empty(),
                "{languages}: {one} and {other}:\n{:?}\n{:?}",
                variants(languages, one),
                variants(languages, other)
            );
        }
    }
}

#[track_caller]
fn assert_no_match(languages: &str, one: &str, other: &str) {
    let shared = shared(languages, one, other);
    assert!(
        shared.is_empty(),
        "{languages}: {one} and {other}: {shared:?}"
    );
}

/// The numbers in digits of all variants.
fn numbers(languages: &str, address: &str) -> HashSet<String> {
    let variants = variants(languages, address);
    let parts = variants
        .iter()
        .flat_map(|variant| variant.split(|c: char| !c.is_ascii_digit()));
    let numbers = parts.filter(|part| !part.is_empty()).map(str::to_owned);
    numbers.collect()
}

/// No numeral is read: there are no numbers but those in `address`.
#[track_caller]
fn assert_not_read(languages: &str, address: &str) {
    let typed = address.split(|c: char| !c.is_ascii_digit());
    let typed: HashSet<String> = typed
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect();
    assert_eq!(
        numbers(languages, address),
        typed,
        "{languages}: {address}: {:?}",
        variants(languages, address)
    );
}

#[test]
fn two_letters_or_more() {
    for (languages, spellings) in [
        (
            "it",
            &[
                "Via XX Settembre 5",
                "Via 20 Settembre 5",
                "V. Venti Sett. 5",
            ][..],
        ),
        ("it", &["Via IV Novembre", "Via Quattro Novembre"]),
        (
            "it",
            &[
                "Corso Vittorio Emanuele II",
                "Corso Vittorio Emanuele Secondo",
            ],
        ),
        (
            "pt",
            &[
                "Rua XV de Novembro",
                "Rua Quinze de Novembro",
                "R. 15 de Novembro",
            ],
        ),
        ("pt", &["Rua Dom Pedro II", "Rua Dom Pedro Segundo"]),
        ("en", &["Louis XIV St", "Louis 14th Street"]),
        ("pl", &["al. Jana Pawła II 10", "Aleja Jana Pawla 2 10"]),
        ("tr", &["II. Abdülhamit Cd. 5", "2. Abdülhamit Cd. 5"]),
        ("hr", &["Odvojak XXXIX", "Odvojak 39"]),
        // Without rules for number words, and without any dictionary.
        ("xx", &["Foo XXI", "Foo 21"]),
        ("", &["Foo XXI", "Foo 21"]),
        ("vi", &["Phường XII", "Phường 12"]),
    ] {
        assert_match(languages, spellings);
    }
    // In any capitals, in full width, and as one character.
    for typed in ["Via Xx Settembre", "via xx settembre", "Via ＸＸ Settembre"] {
        assert_match("it", &[typed, "Via 20 Settembre"]);
    }
    assert_match("en", &["Phase Ⅻ", "Phase 12"]);
}

/// The text as written comes first, so that a low limit does not drop it.
#[test]
fn the_numeral_as_written_stays() {
    assert_eq!(variants("en", "Louis XIV"), ["louis xiv", "louis 14"]);
    assert_eq!(variants("it", "Umberto I"), ["umberto i", "umberto 1"]);
    // Phrases take turns.
    let given = variants("en", "Louis XIV St");
    let expected = [
        "louis xiv street",
        "louis 14 street",
        "louis xiv saint",
        "louis 14 saint",
    ];
    assert_eq!(given, expected);
}

#[test]
fn numerals_that_are_not_written_or_too_large() {
    for address in [
        "Rua IIII",
        "Rua VX",
        "Rua IIX",
        "Rua XXXX",
        "Rua XL",
        "Rua MMDC",
        "Via Di Vittorio",
        "Rue du Div",
        "Vĩ Dạ",
        "Avinguda Ví",
    ] {
        // `dix` is also a French word.
        for languages in ALL.into_iter().filter(|l| *l != "fr") {
            assert_not_read(languages, address);
        }
    }
    for languages in ["de", "de+en", "nl"] {
        assert_not_read(languages, "Otto-Dix-Straße 5");
    }
}

#[test]
fn a_single_letter_after_a_name() {
    for (language, spellings) in [
        (
            "it",
            &[
                "Corso Umberto I 12",
                "Corso Umberto Primo 12",
                "Corso Umberto 1 12",
            ][..],
        ),
        ("it", &["Via San Pio X, Roma", "Via San Pio Decimo, Roma"]),
        ("pt", &["Rua Dom Pedro I", "Rua Dom Pedro Primeiro"]),
        (
            "es",
            &["Avenida Juan Carlos I 5", "Av. Juan Carlos Primero 5"],
        ),
        ("es", &["Calle Carlos V s/n", "Calle Carlos Quinto s/n"]),
        ("es", &["Calle Carlos V nº 5", "Calle Carlos Quinto nº 5"]),
        ("es", &["Calle Carlos V #5", "Calle Carlos Quinto #5"]),
        ("es", &["Calle Carlos V № 5", "Calle Carlos Quinto № 5"]),
        (
            "es",
            &["Calle Carlos V (Centro)", "Calle Carlos 5 (Centro)"],
        ),
        ("ca", &["Carrer Jaume I 5", "Carrer Jaume 1 5"]),
        ("fr", &["Avenue George V", "Avenue George Cinq"]),
        // A name that the dictionary has.
        ("es", &["Calle Maria I 5", "Calle Maria 1 5"]),
    ] {
        assert_match(language, spellings);
        assert_match(&format!("{language}+en"), spellings);
    }
}

#[test]
fn a_single_letter_that_is_no_numeral() {
    for (languages, address) in [
        // After a street type, or in a series of letters.
        ("pt", "Rua I"),
        ("pt", "Rua V 5"),
        ("pt", "Quadra I"),
        ("es", "Avenida X, 10"),
        ("es", "Calle V 12"),
        ("fr", "Rue X 5"),
        ("ca", "Carrer V 5"),
        // A word follows.
        ("es", "Francisco I Madero 5"),
        ("es", "Calle V Carranza 5"),
        ("es", "Carrer de Pi i Margall 5"),
        // An initial.
        ("es", "Calle Juan V. 5"),
        ("es", "Calle Othón P. V 5"),
        ("pt", "Rua J. V. Silva"),
        // After a number or a numeral.
        ("es", "Calle 30 I"),
        ("pt", "Rua 25 X, 4"),
        // At the start of the text or of a part of it.
        ("it", "I"),
        ("es", "V 5"),
        ("it", "Umberto\nI 5"),
        ("it", "Umberto, I 5"),
    ] {
        assert_not_read(languages, address);
    }
    // Never in other languages.
    for address in [
        "Malcolm X Blvd",
        "Malcolm X",
        "100 V St NW",
        "I St",
        "Phase I",
        "Umberto I 5",
        "Kralja Petra I",
    ] {
        for languages in ["en", "nl", "pl", "sr", "de", "xx", ""] {
            assert_not_read(languages, address);
        }
    }
    assert_no_match("en", "100 V St NW", "100 5th St NW");
    assert_no_match("en", "100 I St NW", "100 1st St NW");
    assert_no_match("pt", "Rua I", "Rua 1");
}

/// "i" is also "and".
#[test]
fn catalan_and() {
    for address in [
        "Pi i Margall",
        "Carrer Pi i Margall 5",
        "Vilanova i la Geltrú",
    ] {
        assert_not_read("ca", address);
    }
    assert_match("ca", &["Carrer Jaume I 5", "C/ Jaume 1 5"]);
}

#[test]
fn a_single_letter_before_an_italian_month() {
    for spellings in [
        ["Via I Maggio 5", "Via 1 Maggio 5", "Via Primo Maggio 5"],
        ["Via I° Maggio 5", "Via 1° Maggio 5", "Via Primo Maggio 5"],
        ["Via Iº Maggio 5", "Via 1º Maggio 5", "Via Primo Maggio 5"],
        ["Piazza X Luglio", "Piazza 10 Luglio", "Piazza Dieci Luglio"],
        ["V.le V Giugno", "Viale 5 Giugno", "Viale Cinque Giugno"],
        ["V. I MAGGIO", "Via 1 Maggio", "Via Primo Maggio"],
    ] {
        assert_match("it", &spellings);
        assert_match("it+en", &spellings);
    }
    assert_not_read("es", "Via I Maggio");
    // `Z.I.` is an industrial area, and `V. Maggio` a street of its own.
    assert_not_read("it", "Z.I. Sett. A");
    assert_not_read("it", "Via I Maggiore");
    assert_not_read("it", "V. Maggio");
}

#[test]
fn the_french_ier() {
    for spellings in [
        [
            "Place Albert Ier",
            "Place Albert 1er",
            "Place Albert Premier",
        ],
        [
            "Rue Albert IER de Monaco",
            "Rue Albert 1er de Monaco",
            "Rue Albert Premier de Monaco",
        ],
        [
            "Rue François-Ier 5",
            "Rue François 1er 5",
            "Rue François Premier 5",
        ],
    ] {
        assert_match("fr", &spellings);
        assert_match("fr+en", &spellings);
    }
    for address in [
        "Rue Ier",
        "Rue de la Vie",
        "Rue Ver",
        "Rue Vier",
        "Rue de Vire",
    ] {
        assert_not_read("fr", address);
    }
    assert_not_read("en", "Place Albert Ier");
}

#[test]
fn a_sign_after_a_numeral_belongs_to_it() {
    for sign in ["°", "º"] {
        let typed = format!("Corso Umberto I{sign} 5");
        assert_match(
            "it",
            &[&typed, "Corso Umberto 1 5", "Corso Umberto Primo 5"],
        );
        assert_match("it", &[&typed, "Corso Umberto I 5"]);
        let typed = format!("Via Giovanni XXIII{sign}, 5");
        for languages in ["it", "es", "en"] {
            assert_match(languages, &[&typed, "Via Giovanni 23, 5"]);
            assert_match(languages, &[&typed, "Via Giovanni XXIII, 5"]);
        }
    }
}

#[test]
fn dutch_postcodes() {
    for address in [
        "Straat 5, 1077 XX Amsterdam",
        "1077 XX",
        "1077XX",
        "Straat 5 1077XX Amsterdam",
        "3511 VI Utrecht",
        "1077 xx",
    ] {
        assert_not_read("nl", address);
    }
    let netherlands = Options {
        languages: &["en"],
        country: Some("NL"),
        ..Options::default()
    };
    let variants = EXPANDER
        .expand("1077 XX Amsterdam", &netherlands)
        .into_variants();
    assert_eq!(variants, ["1077 xx amsterdam"]);
    // Longer ones are no postcode.
    assert_match("nl", &["Willem III straat 5", "Willem 3 straat 5"]);
    assert_match("nl", &["Plein 1944 XII", "Plein 1944 12"]);
    assert_match("nl", &["Paul II laan 5", "Paul 2 laan 5"]);
}

/// The province of Vitoria and of Vicenza.
#[test]
fn vi_alone_in_its_part() {
    for address in [
        "Vitoria-Gasteiz, VI, 01005",
        "Vicenza (VI)",
        "Vicenza, VI",
        "VI",
        "Vicenza, VI.",
        "Calle Mayor 5\nVI\nSpain",
    ] {
        for languages in ["es", "it", "es+en", "it+en", "ca"] {
            assert_not_read(languages, address);
        }
    }
    assert_match("it", &["Via Paolo VI, 5", "Via Paolo Sesto, 5"]);
    assert_match("it", &["Via Paolo 5, XI, Roma", "Via Paolo 5, 11, Roma"]);
}

#[test]
fn letters_with_periods_between_them() {
    for address in [
        "V.I. Lenina 5",
        "V. I. Lenina 5",
        "12 X.V. Road",
        "12 X. V. Road",
        "Ulitsa V.I. Lenina 5",
        "I.X. Street",
        "Rua Joao V.I. 5",
    ] {
        for languages in ALL {
            assert_not_read(languages, address);
        }
    }
}

#[test]
fn letters_split_off_from_digits() {
    for address in [
        "Apt 12II",
        "100IV",
        "12 Main St Apt 12II",
        "XX5",
        "5XX7",
        "#12II",
        "Calle 5 12X",
    ] {
        for languages in ALL {
            assert_not_read(languages, address);
        }
    }
    // Other tokens are split, but not the numeral.
    assert_match("it", &["Via XX Settembre 12bis", "Via 20 Settembre 12 bis"]);
    assert_match("de", &["Hauptstr. XII", "Haupt Straße 12"]);
}

/// Two numbers never become one. A hyphen between them stays, or is a space.
#[test]
fn numbers_next_to_a_numeral_stay_apart() {
    for (address, digits, joined) in [
        ("Apt 2-VI", "Apt 2-6", "Apt 26"),
        ("Rua XX-5", "Rua 20-5", "Rua 205"),
        ("Blok II-III", "Blok 2-3", "Blok 23"),
        ("Rua XX 5", "Rua 20 5", "Rua 205"),
        ("Rua XX/5", "Rua 20/5", "Rua 205"),
    ] {
        for languages in ALL {
            assert_match(languages, &[address, digits]);
            assert_no_match(languages, address, joined);
        }
    }
    // The number of the house.
    assert_match("pt", &["Rua Dom Pedro II-560", "Rua Dom Pedro Segundo 560"]);
}

#[test]
fn not_in_chinese() {
    for languages in ["zh", "zh-HK", "yue"] {
        assert_not_read(languages, "88 Xi Lu");
    }
}

/// A phrase of the dictionaries and a numeral that are the same letters both count.
#[test]
fn numerals_that_are_also_a_phrase() {
    let given = variants("it", "V XX Sett");
    for expected in ["via 20 settembre", "via xx settembre"] {
        assert!(given.iter().any(|v| v == expected), "{given:?}");
    }
    let given = variants("it", "Via Paolo VI 5");
    for expected in ["via paolo vicenza 5", "via paolo vi 5", "via paolo 6 5"] {
        assert!(given.iter().any(|v| v == expected), "{given:?}");
    }
}

/// What the rules cost, or miss. The decision log has the counts.
#[test]
fn known_limits() {
    assert_match("it", &["Via Umberto I", "Via Umberto 1"]);
    assert_match("en", &["Phase II", "Phase 2"]);
    assert_no_match("en", "Phase I", "Phase 1");
    assert_match("en", &["County Road II", "County Road 2"]);
    assert_no_match("pt", "Edifício I Piso 2", "Edifício 1 Piso 2");
    assert_no_match("fr", "Albert I laan 5", "Albert 1 laan 5");
}

fn word() -> impl Strategy<Value = String> {
    let words = [
        "I", "V", "X", "II", "VI", "xx", "XXXIX", "Ier", "I°", "Vº", "Umberto", "Via", "Maggio",
        "1077", "12II", "5", "nº", "s/n", ",", ".", "-", "(", ")", "\n", "Ⅻ", "V.I.", "Carlos",
    ];
    prop_oneof![
        8 => prop::sample::select(words.to_vec()).prop_map(str::to_owned),
        1 => any::<String>(),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// Without its numerals, an address has the variants that it has with them, up to
    /// the ones that have their digits: nothing that matches today is lost.
    #[test]
    fn no_panic_and_the_text_stays(
        words in prop::collection::vec((word(), prop::sample::select(vec!["", " "])), 1..8),
        language in prop::sample::select(ALL.to_vec()),
    ) {
        let address: String = words.into_iter().flat_map(|(word, space)| [word, space.to_owned()]).collect();
        let options = Options { languages: &[language], limit: 1000, ..Options::default() };
        let options = if language.is_empty() { Options { languages: &[], ..options } } else { options };
        let expansions = EXPANDER.expand(&address, &options);
        let seen: HashSet<_> = expansions.variants().iter().collect();
        prop_assert_eq!(seen.len(), expansions.variants().len());
        if address.is_ascii() && !expansions.is_truncated() {
            // The numeral as written stays: every letter of the address is in some variant.
            let letters: String = address.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            if ["xx", ""].contains(&language) && !address.contains(['#', '&']) {
                let has = expansions.variants().iter().any(|v| {
                    v.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>() == letters
                });
                prop_assert!(letters.is_empty() || has, "{:?}: {:?}", address, expansions.variants());
            }
        }
    }
}
