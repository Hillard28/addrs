//! Numbers written as words, ordinals, and letters after a number, in
//! expansion. With the repository's dictionaries, because the letters are
//! looked up there.

mod common;

use std::path::Path;
use std::sync::LazyLock;

use addrs_expand::{Expander, Options};

static EXPANDER: LazyLock<Expander<Vec<u8>>> =
    LazyLock::new(|| Expander::new(common::lookups("dictionaries")).expect("has `all`"));

/// The variants in `languages`, which are divided by `+`.
fn variants(languages: &str, address: &str) -> Vec<String> {
    let languages: Vec<&str> = languages.split('+').collect();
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
                "{one} and {other}:\n{:?}\n{:?}",
                variants(languages, one),
                variants(languages, other)
            );
        }
    }
}

#[track_caller]
fn assert_no_match(languages: &str, one: &str, other: &str) {
    let shared = shared(languages, one, other);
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

/// Only these variants, in this order.
#[track_caller]
fn assert_all(languages: &str, address: &str, expected: &[&str]) {
    assert_eq!(variants(languages, address), expected, "{address}");
}

#[test]
fn spellings_of_an_ordinal_meet() {
    let spellings = [
        "12 Twenty-Third Ave",
        "12 twenty third avenue",
        "12 TWENTYTHIRD AVE.",
        "12 23rd Ave",
        "12 23RD Avenue",
        "12 23 Ave",
    ];
    assert_match("en", &spellings);
    assert_match("en", &["Fifth Ave", "5th Ave", "5 Ave"]);
    assert_match("en", &["One Hundred and First Ave", "101st Avenue"]);
    let german = ["Dritte Straße 5", "3. Straße 5", "3te Straße 5", "3 Str. 5"];
    assert_match("de", &german);
    assert_match("de", &["Zum Ersten Sportplatz 3", "Zum 1. Sportplatz 3"]);
    assert_match("de-AT", &["Siebente Gasse 4", "7. Gasse 4"]);
    assert_match("de", &["Dreiundzwanzigste Str. 1", "23. Straße 1"]);
}

#[test]
fn spellings_of_a_cardinal_meet() {
    assert_match("en", &["One Microsoft Way", "1 Microsoft Way"]);
    assert_match("en", &["Highway Sixty-Eight", "Hwy 68"]);
    assert_match("de", &["Haus Zwölf", "Haus 12", "Haus Zwoelf"]);
    assert_gives(
        "en",
        "Nineteen oh one W El Segundo Blvd",
        &["1901 west el segundo boulevard"],
    );
}

/// The ending is a loose mark: as typed in the first combination, and gone in
/// all others.
#[test]
fn the_forms_of_an_ordinal() {
    assert_all("en", "23rd Ave", &["23rd avenue", "23 avenue"]);
    assert_all(
        "en",
        "Third Ave",
        &["3rd avenue", "3 avenue", "third avenue"],
    );
    assert_all("de", "Dritte Gasse", &["3 gasse", "dritte gasse"]);
    // What it costs.
    assert_match("en", &["Third Ave", "Three Ave"]);
}

#[test]
fn the_words_as_written_stay() {
    assert_gives(
        "en",
        "Four Seasons Dr",
        &["4 seasons drive", "four seasons drive"],
    );
    assert_gives(
        "de",
        "Achter de Kark 3",
        &["8 de kark 3", "achter de kark 3"],
    );
    // Digits never become words.
    assert_all("en", "5 Ave", &["5 avenue"]);
    // An article is no number.
    assert_all("de", "Der Eine Weg", &["der eine weg"]);
}

#[test]
fn numbers_next_to_each_other() {
    assert_gives(
        "en",
        "One Twenty-First Ave",
        &["1 21st avenue", "1 21 avenue"],
    );
    assert_gives("en", "One First Ave", &["1 1st avenue"]);
    let mile = ["One Ten Mile Rd", "1 Ten Mile Rd"];
    assert_match("en", &mile);
    assert_match("en", &[mile[0], "110 Mile Rd"]);
    assert_match("en", &["Seventeen Eighty Ave", "1780 Ave"]);

    assert_no_match("en", "1 21st St", "121st St");
    assert_no_match("en", "One Twenty-First St", "121st St");
    assert_no_match("en", "20 Third St", "23rd St");
    assert_no_match("en", mile[1], "110 Mile Rd");
    // The hyphen stays, or is a space.
    assert_match("en", &["5-Three Mile Rd", "5-3 Mile Rd"]);
    assert_match("en", &["5-Three Mile Rd", "5 Three Mile Rd"]);
    assert_no_match("en", "5-Three Mile Rd", "53 Mile Rd");
    assert_match("pt", &["Avenida Vinte e Um-599", "Avenida 21 599"]);
}

/// Letters after a number are read as if a space had been typed.
#[test]
fn letters_after_a_number() {
    for (language, joined, spaced) in [
        ("fr", "12bis Rue de Rivoli", "12 bis Rue de Rivoli"),
        ("de", "Seestr. 12bis", "Seestr. 12 bis"),
        ("da", "Nygade 5, 4th", "Nygade 5, 4 th"),
        ("da", "Nygade 5, 2tv", "Nygade 5, 2 tv"),
        ("sv", "Storgatan 5, 3tr", "Storgatan 5, 3 tr"),
        ("nb", "Storgata 5, 2etg", "Storgata 5, 2 etg"),
        ("nl", "1071ST Amsterdam", "1071 ST Amsterdam"),
        ("nl", "1234AB", "1234 AB"),
        ("de", "Berliner Allee 28B-C", "Berliner Allee 28BC"),
        ("fi", "Lapuan 4H-yhdistys", "Lapuan 4Hyhdistys"),
        ("en", "12 Main, 3FL", "12 Main, 3 FL"),
        ("en", "SW1A1AA", "SW1A 1AA"),
        ("en", "SW1A1ST", "SW1A 1ST"),
        ("en", "12 4St", "12 4 St"),
    ] {
        assert_match(language, &[joined, spaced]);
    }
    // Typed in Latin, it is split as the transliterated text is.
    let korean = ["종로3가 2층", "Jongno 3ga 2cheung", "Jongno 3-ga 2 cheung"];
    assert_match("ko", &korean);
    assert_gives("da", "4th", &["4 til højre"]);
    assert_gives("fr", "12bis", &["12bis", "12 bis"]);
}

/// Only the endings of the language itself stay with the number.
#[test]
fn ordinals_stay_whole() {
    assert_all("en", "25th", &["25th", "25"]);
    assert_all("en", "3rd", &["3rd", "3"]);
    assert_all("de", "3te", &["3te", "3"]);
    assert_gives("fr", "3rd", &["3 rd"]);
    assert_all("fr", "3ème", &["3ème", "3eme", "3"]);
    assert_all("es", "2da", &["2da", "2"]);
    // A wrong ending is none: 41st, but 4 Street.
    assert_gives("en", "12 4St", &["12 4 street"]);
}

/// Only the ending goes, not what touches it.
#[test]
fn text_right_after_an_ordinal_stays() {
    assert_gives("en", "2nd樓", &["2nd樓", "2樓"]);
    assert_gives("en", "Second樓", &["2nd樓", "2樓"]);
    assert_gives("en", "Third(rear)", &["3rd rear", "3 rear"]);
}

/// The French reading of an English address does not lose the match.
#[test]
fn several_languages() {
    assert_match("en+fr", &["1st Ave", "First Avenue", "1 Ave"]);
}

#[test]
fn numbers_in_words_of_the_other_languages() {
    for (language, spellings) in [
        (
            "fr",
            &["Rue du Quatre Septembre 5", "Rue du 4 Septembre 5"][..],
        ),
        ("fr", &["12 Rue Soixante-Quinze", "12 Rue 75"]),
        ("fr", &["Rue des Trente et Un", "Rue des 31"]),
        ("fr", &["5 Soixante et Onze", "5 71"]),
        ("es", &["C/ Ocho", "Calle 8"]),
        ("es", &["Calle Treinta y Tres", "Calle 33"]),
        ("es", &["Avenida Quinta 3", "Avenida 5ª 3", "Avenida 5 3"]),
        (
            "es",
            &[
                "Primero de Mayo 3",
                "1o de Mayo 3",
                "1º de Mayo 3",
                "1ro de Mayo 3",
                "1 de Mayo 3",
            ],
        ),
        (
            "es",
            &[
                "Quinta Avenida",
                "5a Avenida",
                "5a. Av.",
                "5ta Avenida",
                "5ª Avenida",
                "5 Avenida",
            ],
        ),
        (
            "es",
            &[
                "Novena Sur Oriente",
                "9a Sur Oriente",
                "9a. Sur Ote.",
                "9 Sur Oriente",
            ],
        ),
        (
            "es",
            &["Décima Primera Calle 3", "11 Calle 3", "11va Calle 3"],
        ),
        (
            "es",
            &[
                "Calle Sol 5, 3er piso",
                "Calle Sol 5, 3º piso",
                "Calle Sol 5, tercer piso",
            ],
        ),
        ("pt", &["Rua Vinte e Cinco de Março", "Rua 25 de Março"]),
        ("pt", &["Rua Um", "Rua 1"]),
        (
            "pt",
            &[
                "Primeira Travessa do Sol",
                "1a Travessa do Sol",
                "1ª Tv. do Sol",
            ],
        ),
        (
            "pt",
            &[
                "Rua Sol 5, 3o andar",
                "Rua Sol 5, 3º andar",
                "Rua Sol 5, terceiro andar",
            ],
        ),
        (
            "it",
            &["Via Primo Maggio 3", "Via 1° Maggio 3", "Via 1 Maggio 3"],
        ),
        ("it", &["Corso Novantotto", "Corso 98"]),
        (
            "nl",
            &[
                "Eerste Straat 5",
                "1e Straat 5",
                "1ste Str. 5",
                "1 Straat 5",
            ],
        ),
        (
            "nl",
            &["Zevende Kade 5", "7e Kade 5", "7de Kade 5", "7 Kade 5"],
        ),
    ] {
        assert_match(language, spellings);
    }
}

/// `º` and `ª` are always the ending of an ordinal, and `°` is typed for them. What
/// follows them is read as if a space had been typed.
#[test]
fn ordinal_signs() {
    for language in ["es", "pt", "it"] {
        assert_match(language, &["3º", "3°", "3ª", "3.º", "3.ª", "3"]);
        assert_match(
            language,
            &["Sol 12, 3º B", "Sol 12, 3ºB", "Sol 12, 3°B", "Sol 12, 3.ºB"],
        );
        assert_match(language, &["Sol 12, 3º2ª", "Sol 12, 3º 2ª", "Sol 12, 3 2"]);
        // Where a word is not read by itself, `o` is a letter.
        assert_no_match(language, "3o", "3");
        // Not digits before it.
        assert_no_match(language, "Mª 5", "M 5");
        assert_match(language, &["Nº 5", "N° 5", "Nº5"]);
    }
    assert_match(
        "pt",
        &[
            "Rua Sol 5, 3.º andar",
            "Rua Sol 5, 3º andar",
            "Rua Sol 5, 3 andar",
        ],
    );
    assert_match("pt", &["Rua Sol 5, 3ºandar", "Rua Sol 5, 3º andar"]);
    assert_gives("es", "3ºB", &["3ºb", "3 b"]);
    // French has no rule for the sign, and it stays there.
    assert_all("fr", "3º", &["3º", "3o"]);
}

/// The letter of a house number is no ending.
#[test]
fn houses_with_a_letter_do_not_match_those_without() {
    for (language, letter, plain) in [
        ("it", "Via Roma 12a", "Via Roma 12"),
        ("es", "Calle Mayor 12a", "Calle Mayor 12"),
        ("es", "Calle 7A # 12-34", "Calle 7 # 12-34"),
        ("es", "Calle Mayor 12A piso 3", "Calle Mayor 12 piso 3"),
        ("es", "Calle Mayor 12A planta 3", "Calle Mayor 12 planta 3"),
        ("es", "Calle Sol 12A Pl. España", "Calle Sol 12 Pl. España"),
        ("es", "12A Pl. Mayor", "12 Pl. Mayor"),
        ("es", "Calle Sol 12O P.I. Norte", "Calle Sol 12 P.I. Norte"),
        ("pt", "Rua do Sol 12O PI", "Rua do Sol 12 PI"),
        ("es", "Avenida 6A Calle 22", "Avenida 6 Calle 22"),
        ("es", "Calle 46 607A Calle 103", "Calle 46 607 Calle 103"),
        ("es", "Carrera 21 20A Sur-64", "Carrera 21 20 Sur-64"),
        ("pt", "Rua do Sol 12A andar 3", "Rua do Sol 12 andar 3"),
        ("pt", "Rua do Sol 12A", "Rua do Sol 12"),
        ("fr", "12E rue de Paris", "12 rue de Paris"),
        ("fr", "12 bis rue de Paris", "12 rue de Paris"),
        ("fr", "12E étage 3", "12 étage 3"),
        ("nl", "Dorpsstraat 12e", "Dorpsstraat 12"),
        ("nl", "Dorpsstraat 12e Utrecht", "Dorpsstraat 12 Utrecht"),
        ("nl", "Dorpsstraat 12e etage 3", "Dorpsstraat 12 etage 3"),
    ] {
        assert_no_match(language, letter, plain);
        assert_no_match(&format!("{language}+en"), letter, plain);
    }
}

/// An ending that depends on what is around it is never read after four digits, which
/// can be a postcode.
#[test]
fn dutch_postcodes() {
    for [joined, apart, other, none] in [
        [
            "Dorpsstraat 5, 1012DE Amsterdam",
            "Dorpsstraat 5, 1012 DE Amsterdam",
            "Dorpsstraat 5, 1012STE Amsterdam",
            "Dorpsstraat 5, 1012 Amsterdam",
        ],
        [
            "Dorpsstraat 5 1012DE Amsterdam",
            "Dorpsstraat 5 1012 DE Amsterdam",
            "Dorpsstraat 5 1012STE Amsterdam",
            "Dorpsstraat 5 1012 Amsterdam",
        ],
        [
            "1012DE Amsterdam",
            "1012 DE Amsterdam",
            "1012STE Amsterdam",
            "1012 Amsterdam",
        ],
    ] {
        assert_match("nl", &[joined, apart]);
        assert_no_match("nl", joined, other);
        assert_no_match("nl", joined, none);
        assert_no_match("nl", other, none);
    }
}

/// Digits get no ending, and words do in French and Dutch, whatever follows.
#[test]
fn endings_that_are_written() {
    assert_match("fr", &["Cinquième Rue Rouleau", "5e Rue Rouleau"]);
    assert_gives(
        "fr",
        "Cinquième Rue Rouleau",
        &["5e rue rouleau", "5 rue rouleau"],
    );
    assert_match(
        "fr",
        &["123 12e Avenue", "123 12 Avenue", "123 Douzième Avenue"],
    );
    assert_match("fr", &["12e Rue Nord", "12 Rue Nord", "12ème Rue N"]);
    assert_match(
        "fr",
        &["2 Rue X 3e étage", "2 Rue X 3ème étage", "2 Rue X 3 étage"],
    );
    assert_match(
        "fr",
        &["1re Avenue", "1ère Avenue", "Première Avenue", "1 Avenue"],
    );
}

/// Abbreviations in the dictionaries that are not listed with their word in
/// `before_words`: the language, the word, the abbreviation and why.
const NOT_LISTED: &[(&str, &str, &str, &str)] = &[
    ("es", "calle", "c", "a door: `Mayor, 12A C`"),
    ("es", "calle", "ca", "also \"casa\", a house on its own"),
    ("es", "norte", "n", "a door, or \"número\": `12A N 5`"),
    ("es", "sur", "s", "a door, or `s/n`"),
    ("es", "planta", "p", "also \"puerta\" and \"piso\""),
    ("es", "planta", "pl", "also \"plaza\": `12A Pl. España`"),
    ("es", "piso", "p", "also \"puerta\" and \"planta\""),
    ("es", "piso", "pi", "also \"polígono industrial\""),
    ("pt", "piso", "p", "also \"porta\""),
    ("pt", "piso", "pi", "also the state of Piauí"),
];

#[derive(serde::Deserialize)]
struct NumberFile {
    ordinal_ending: Vec<Ending>,
}

#[derive(serde::Deserialize)]
struct Ending {
    #[serde(default)]
    before_words: Vec<String>,
}

#[derive(serde::Deserialize)]
struct Dictionary {
    #[serde(default)]
    entry: Vec<Entry>,
}

#[derive(serde::Deserialize)]
struct Entry {
    canonical: String,
    #[serde(default)]
    variants: Vec<String>,
}

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> T {
    let text = std::fs::read_to_string(path).expect("reads");
    toml::from_str(&text).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

/// An ending that counts before a word also counts before each of its abbreviations
/// in the dictionaries, or `NOT_LISTED` says why not.
#[test]
fn words_after_an_ordinal_are_listed_with_their_abbreviations() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut problems = Vec::new();
    let mut unused: Vec<_> = NOT_LISTED.iter().collect();
    let mut checked = 0;
    for language in ["es", "fr", "it", "nl", "pt"] {
        let mut entries = Vec::new();
        let folder = root.join("../../dictionaries").join(language);
        for file in std::fs::read_dir(folder).expect("lists") {
            entries.extend(read::<Dictionary>(&file.expect("is read").path()).entry);
        }
        let numbers = root.join("numbers").join(format!("{language}.toml"));
        for ending in read::<NumberFile>(&numbers).ordinal_ending {
            let listed = ending.before_words;
            let known = entries.iter().filter(|e| listed.contains(&e.canonical));
            for (word, short) in known.flat_map(|e| e.variants.iter().map(|v| (&e.canonical, v))) {
                let short = short.trim_end_matches('.');
                // `c/` and phrases of several words can't be listed.
                if !short.chars().all(char::is_alphabetic) {
                    continue;
                }
                checked += 1;
                let is_it = |(l, w, s, _): &(&str, &str, &str, &str)| {
                    (*l, *w, *s) == (language, word.as_str(), short)
                };
                unused.retain(|entry| !is_it(entry));
                match (
                    listed.iter().any(|w| w == short),
                    NOT_LISTED.iter().any(is_it),
                ) {
                    (false, false) => problems.push(format!("{language}: {short} for {word}")),
                    (true, true) => problems.push(format!("{language}: {short} is listed")),
                    _ => {}
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
    assert!(unused.is_empty(), "not needed: {unused:?}");
    assert!(checked > 50, "only {checked} abbreviations");
}
