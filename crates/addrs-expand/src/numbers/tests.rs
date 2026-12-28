use addrs_core::{normalize_tokens, tokenize};
use proptest::prelude::*;

use super::{Numbers, RULES};
use crate::marks::ORDINAL;

fn numbers(language: &str) -> &'static Numbers {
    Numbers::of(language).expect("has rules")
}

/// `text` with its numbers in digits. A pair is `[1780|17 80]`, and the ending
/// of an ordinal has a `^` before it.
fn read(language: &str, text: &str) -> String {
    let tokens = tokenize(text);
    let found = numbers(language).find(text, &tokens, &normalize_tokens(text, &tokens));
    let mut out = String::new();
    let mut done = 0;
    let typed = |range: std::ops::Range<usize>| -> String {
        let tokens = tokens[range].iter();
        tokens.filter_map(|token| token.text(text)).collect()
    };
    for number in found {
        out.push_str(&typed(done..number.tokens.start));
        match number.digits.as_slice() {
            [digits] => out.push_str(digits),
            pair => out.push_str(&format!("[{}]", pair.join("|"))),
        }
        done = number.tokens.end;
    }
    out.push_str(&typed(done..tokens.len()));
    // Every second piece is an ending.
    let pieces = out.split(ORDINAL).enumerate();
    pieces
        .flat_map(|(at, piece)| [if at % 2 == 1 { "^" } else { "" }, piece])
        .collect()
}

#[track_caller]
fn assert_read(language: &str, cases: &[(&str, &str)]) {
    for (text, expected) in cases {
        assert_eq!(read(language, text), *expected, "{text}");
    }
}

#[test]
fn english() {
    assert_read(
        "en",
        &[
            ("Third St", "3^rd St"),
            ("TWENTY-THIRD St", "23^rd St"),
            ("Twenty Third St", "23^rd St"),
            ("Twentythird St", "23^rd St"),
            ("Eleventh, Twelfth and Thirteenth", "11^th, 12^th and 13^th"),
            ("One Hundred and First St", "101^st St"),
            ("One Hundred First St", "101^st St"),
            ("hundredth", "100^th"),
            ("five hundred ninety-three", "593"),
            ("five hundred and ninety-three", "593"),
            ("one thousand two hundred", "1200"),
            ("twelve hundred", "1200"),
            ("one thousand twenty hundred", "1020 100"),
            ("three hundred thousand and five", "300005"),
            ("foo and bar", "foo and bar"),
            ("ten and four", "10 and 4"),
            ("fourth and a", "4^th and a"),
            ("five and sixth", "5 and 6^th"),
            ("thirty west twenty-sixth street", "30 west 26^th street"),
            ("Highway Sixty Eight", "Highway 68"),
            ("zero", "0"),
            // Nothing but one hyphen or space divides the words of a number.
            ("Twenty, Third St", "20, 3^rd St"),
            ("Twenty - Third St", "20 - 3^rd St"),
            ("Twenty\nThird St", "20\n3^rd St"),
            // Only whole words.
            ("Tenth Tennessee Oneida", "10^th Tennessee Oneida"),
            ("twentythirds", "twentythirds"),
        ],
    );
}

#[test]
fn numbers_next_to_each_other() {
    assert_read(
        "en",
        &[
            ("seventeen eighty", "[1780|17 80]"),
            ("One Ten Mile Rd", "[110|1 10] Mile Rd"),
            ("One Twenty-Three Main St", "[123|1 23] Main St"),
            ("Ten-Ten Rd", "[1010|10 10] Rd"),
            ("One First Street", "1 1^st Street"),
            ("One Twenty-First St", "1 21^st St"),
            ("Three Six", "3 6"),
            ("Two Four Nine North", "2 4 9 North"),
            ("One Ten Thousand", "1 10000"),
            ("20 Third St", "20 3^rd St"),
            ("20 Ten Mile Rd", "20 10 Mile Rd"),
            ("Nineteen oh one W El Segundo", "1901 W El Segundo"),
            ("one oh nine", "109"),
            ("Columbus OH", "Columbus OH"),
            ("Twenty OH", "20 OH"),
            ("Twenty oh First", "20 oh 1^st"),
            ("ten oh hundred", "10 oh 100"),
        ],
    );
    assert_read("de", &[("neunzehn achtzig", "19 80")]);
}

#[test]
fn german() {
    assert_read(
        "de",
        &[
            ("Dritte Straße", "3 Straße"),
            ("Zum Ersten Sportplatz", "Zum 1 Sportplatz"),
            ("Siebente Gasse", "7 Gasse"),
            ("dreiundzwanzigste", "23"),
            ("drei und zwanzig", "23"),
            ("sechs-und-fünfzig", "56"),
            ("SECHSUNDFUENFZIG", "56"),
            ("Dreißig Dreissig DREISSIG", "30 30 30"),
            ("hunderteinundzwanzigtausend", "121000"),
            ("tausendundeins", "1001"),
            ("eine Million", "1000000"),
            // Articles are no numbers.
            ("Der Eine Weg", "Der Eine Weg"),
            ("Von-Einem-Straße", "Von-Einem-Straße"),
            ("Eins", "1"),
            ("Achter de Kark", "8 de Kark"),
            ("drei zwanzig", "3 20"),
            (
                "Siebenbürgen Schulzehnten Achtstraße",
                "Siebenbürgen Schulzehnten Achtstraße",
            ),
        ],
    );
}

#[test]
fn endings_of_ordinals_in_digits() {
    let has = |language: &str, text: &str| numbers(language).ordinal_ending(text).is_some();
    for text in [
        "1st", "2ND", "3rd", "4th", "11th", "12th", "13th", "21st", "113th", "100th",
    ] {
        assert!(has("en", text), "{text}");
    }
    for text in [
        "4st", "11st", "12nd", "3th", "21th", "12bis", "1", "st", "12a", "1st2", "3te",
    ] {
        assert!(!has("en", text), "{text}");
    }
    for text in ["3te", "1ster", "20STEN"] {
        assert!(has("de", text), "{text}");
    }
    assert!(!has("de", "1st"));
}

/// W5.
#[test]
fn every_word_has_one_meaning() {
    for rules in RULES {
        assert_eq!(numbers(rules.language).repeated(), Vec::<String>::new());
    }
}

const ENGLISH: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const ENGLISH_TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

/// A number below 10,000 in words, for the reader to read back.
fn in_english(number: usize) -> String {
    let below_100 = |n: usize| match (n / 10, n % 10) {
        (0 | 1, _) => ENGLISH[n].to_owned(),
        (tens, 0) => ENGLISH_TENS[tens].to_owned(),
        (tens, ones) => format!("{}-{}", ENGLISH_TENS[tens], ENGLISH[ones]),
    };
    let mut parts = Vec::new();
    if number >= 1000 {
        parts.push(format!("{} thousand", ENGLISH[number / 1000]));
    }
    if number / 100 % 10 > 0 {
        parts.push(format!("{} hundred", ENGLISH[number / 100 % 10]));
    }
    if !number.is_multiple_of(100) || number == 0 {
        parts.push(below_100(number % 100));
    }
    parts.join(" ")
}

fn as_english_ordinal(words: &str) -> String {
    let start = words.rfind([' ', '-']).map_or(0, |at| at + 1);
    let (before, last) = words.split_at(start);
    let last = match last {
        "one" => "first".to_owned(),
        "two" => "second".to_owned(),
        "three" => "third".to_owned(),
        "five" => "fifth".to_owned(),
        "eight" => "eighth".to_owned(),
        "nine" => "ninth".to_owned(),
        "twelve" => "twelfth".to_owned(),
        last => match last.strip_suffix('y') {
            Some(tens) => format!("{tens}ieth"),
            None => format!("{last}th"),
        },
    };
    format!("{before}{last}")
}

const GERMAN: [&str; 20] = [
    "null",
    "ein",
    "zwei",
    "drei",
    "vier",
    "fünf",
    "sechs",
    "sieben",
    "acht",
    "neun",
    "zehn",
    "elf",
    "zwölf",
    "dreizehn",
    "vierzehn",
    "fünfzehn",
    "sechzehn",
    "siebzehn",
    "achtzehn",
    "neunzehn",
];
const GERMAN_TENS: [&str; 10] = [
    "", "", "zwanzig", "dreißig", "vierzig", "fünfzig", "sechzig", "siebzig", "achtzig", "neunzig",
];

/// The same in German, without the `s` of `eins`.
fn in_german(number: usize) -> String {
    let below_100 = |n: usize| match (n / 10, n % 10) {
        (0 | 1, _) => GERMAN[n].to_owned(),
        (tens, 0) => GERMAN_TENS[tens].to_owned(),
        (tens, ones) => format!("{}und{}", GERMAN[ones], GERMAN_TENS[tens]),
    };
    let mut out = String::new();
    if number >= 1000 {
        out.push_str(&format!("{}tausend", GERMAN[number / 1000]));
    }
    if number / 100 % 10 > 0 {
        out.push_str(&format!("{}hundert", GERMAN[number / 100 % 10]));
    }
    if !number.is_multiple_of(100) || number == 0 {
        out.push_str(&below_100(number % 100));
    }
    out
}

fn as_german_ordinal(number: usize, words: &str) -> String {
    let (last, ending) = match number % 100 {
        1 => ("ein", "erste"),
        3 => ("drei", "dritte"),
        7 => ("sieben", "siebte"),
        8 => ("acht", "achte"),
        0 if number > 0 => ("", "ste"),
        20.. => ("", "ste"),
        _ => ("", "te"),
    };
    let stem = words.strip_suffix(last).expect("ends with it");
    format!("{stem}{ending}")
}

#[test]
fn every_number_below_ten_thousand_is_read_back() {
    for number in 0..10_000 {
        let words = in_english(number);
        assert_eq!(read("en", &words), number.to_string(), "{words}");
        let ordinal = as_english_ordinal(&words);
        let ending = match (number % 10, number % 100) {
            (1, tens) if tens != 11 => "st",
            (2, tens) if tens != 12 => "nd",
            (3, tens) if tens != 13 => "rd",
            _ => "th",
        };
        if number > 0 {
            assert_eq!(
                read("en", &ordinal),
                format!("{number}^{ending}"),
                "{ordinal}"
            );
            let digits = format!("{number}{ending}");
            assert!(numbers("en").ordinal_ending(&digits).is_some(), "{digits}");
        }

        let words = in_german(number);
        let cardinal = match number % 100 {
            1 => format!("{words}s"),
            _ => words.clone(),
        };
        assert_eq!(read("de", &cardinal), number.to_string(), "{cardinal}");
        let ordinal = as_german_ordinal(number, &words);
        assert_eq!(read("de", &ordinal), number.to_string(), "{ordinal}");
    }
}

proptest! {
    /// Any sequence of number words, which reach every state of the reader.
    #[test]
    fn any_words_are_read(
        language in prop::sample::select(vec!["en", "de"]),
        words in prop::collection::vec((any::<prop::sample::Index>(), "[ -]|"), 1..12),
    ) {
        let mut all: Vec<&String> = numbers(language).words.keys().collect();
        all.sort();
        let text: String = words
            .iter()
            .flat_map(|(index, between)| [index.get(&all).as_str(), between])
            .collect();
        prop_assert_eq!(read(language, &text), read(language, &text.to_uppercase()).to_lowercase());
    }

    #[test]
    fn any_text_is_read(text in ".{0,40}") {
        for language in ["en", "de"] {
            read(language, &text);
            numbers(language).ordinal_ending(&text);
        }
    }
}
