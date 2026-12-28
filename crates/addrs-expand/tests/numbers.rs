//! Numbers written as words, ordinals, and letters after a number, in
//! expansion. With the repository's dictionaries, because the letters are
//! looked up there.

mod common;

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
    // Known limit, until Spanish has its ordinals (#85).
    assert_gives("es", "2da", &["2da", "2 doña"]);
    assert_gives("fr", "12bis", &["12bis", "12 bis"]);
}

/// Only the endings of the language itself stay with the number.
#[test]
fn ordinals_stay_whole() {
    assert_all("en", "25th", &["25th", "25"]);
    assert_all("en", "3rd", &["3rd", "3"]);
    assert_all("de", "3te", &["3te", "3"]);
    assert_gives("fr", "3rd", &["3 rd"]);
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
