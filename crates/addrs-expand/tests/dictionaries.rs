//! What the entries of the repository's `dictionaries/` give: the forms that
//! people type, and checks over every phrase.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use addrs_dict::{Category, Dictionaries, Entry};
use addrs_expand::{Expander, Options};

static EXPANDER: LazyLock<Expander<Vec<u8>>> =
    LazyLock::new(|| Expander::new(common::lookups("dictionaries")).expect("has `all`"));

static DICTIONARIES: LazyLock<Dictionaries> = LazyLock::new(|| {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dictionaries");
    addrs_dict::load(&root).unwrap_or_else(|err| panic!("{err}"))
});

fn variants(language: &str, address: &str) -> Vec<String> {
    let options = Options {
        languages: &[language],
        ..Options::default()
    };
    let expansions = EXPANDER.expand(address, &options);
    assert!(!expansions.is_truncated(), "{address}");
    expansions.into_variants()
}

fn share(language: &str, one: &str, other: &str) -> bool {
    let one = variants(language, one);
    variants(language, other).iter().any(|v| one.contains(v))
}

/// Every two of `spellings` have a variant in common.
#[track_caller]
fn assert_match(language: &str, spellings: &[&str]) {
    for (at, one) in spellings.iter().enumerate() {
        for other in &spellings[at + 1..] {
            assert!(
                share(language, one, other),
                "{one} and {other}:\n{:?}\n{:?}",
                variants(language, one),
                variants(language, other)
            );
        }
    }
}

/// Each address gives `expected`, among others.
#[track_caller]
fn assert_all_give(language: &str, addresses: &[&str], expected: &str) {
    for address in addresses {
        let variants = variants(language, address);
        assert!(
            variants.iter().any(|v| v == expected),
            "{address}, no {expected}: {variants:?}"
        );
    }
}

#[test]
fn vietnamese() {
    for street in ["12 Đ. Lê Lợi", "12 Đ Lê Lợi", "12 D. Lê Lợi"] {
        assert_match("vi", &[street, "12 Đường Lê Lợi"]);
    }
    assert_match("vi", &["SVĐ Mỹ Đình", "Sân vận động Mỹ Đình"]);
    assert_match("vi", &["CĐ Sư Phạm", "Cao đẳng Sư Phạm"]);
    assert_match("vi", &["ĐH Phú Yên", "Đại học Phú Yên"]);
    // Before a number it is probably a road, not a university.
    assert_all_give("vi", &["ĐH 25"], "đh 25");
}

#[test]
fn cyrillic_streets() {
    for (language, short, full) in [
        ("ru", "пр-т Мира 5", "проспект Мира 5"),
        ("ru", "пр-т. Мира 5", "проспект Мира 5"),
        ("ru", "пр-кт Мира 5", "проспект Мира 5"),
        ("ru", "pr-t Mira 5", "проспект Мира 5"),
        ("ru", "pr-kt Mira 5", "проспект Мира 5"),
        ("ru", "пр-д Мира 5", "проезд Мира 5"),
        ("ru", "б-р Гагарина 5", "бульвар Гагарина 5"),
        ("ru", "мкр. Солнечный 5", "микрорайон Солнечный 5"),
        ("ru", "мкрн Солнечный 5", "микрорайон Солнечный 5"),
        ("ru", "мкр-н Солнечный 5", "микрорайон Солнечный 5"),
        ("uk", "пр-т Перемоги 5", "проспект Перемоги 5"),
        ("uk", "пр-кт Перемоги 5", "проспект Перемоги 5"),
        ("uk", "п-т Перемоги 5", "проспект Перемоги 5"),
        ("uk", "б-р Шевченка 5", "бульвар Шевченка 5"),
        ("uk", "b-r Shevchenka 5", "бульвар Шевченка 5"),
        ("uk", "pr-t Peremohy 5", "проспект Перемоги 5"),
        ("uk", "пр-д Шевченка 5", "проїзд Шевченка 5"),
        ("uk", "мкр. Сонячний 5", "мікрорайон Сонячний 5"),
        ("uk", "мкрн Сонячний 5", "мікрорайон Сонячний 5"),
        ("uk", "мкр-н Сонячний 5", "мікрорайон Сонячний 5"),
        ("uk", "м-р Сонячний 5", "мікрорайон Сонячний 5"),
        ("uk", "м-н Шевченка 5", "мікрорайон Шевченка 5"),
        ("be", "пр-т Перамогі 5", "праспект Перамогі 5"),
        ("be", "пр-кт Перамогі 5", "праспект Перамогі 5"),
        ("be", "пр-д Перамогі 5", "праезд Перамогі 5"),
        ("be", "б-р Шаўчэнкі 5", "бульвар Шаўчэнкі 5"),
    ] {
        assert_match(language, &[short, full]);
    }
    // `м-н` is also a shop.
    assert_all_give("uk", &["м-н Пробка"], "м н пробка");
    for (language, address) in [
        ("ru", "пр-т Мира"),
        ("uk", "пр-т Мира"),
        ("be", "пр-т Міра"),
    ] {
        let variants = variants(language, address);
        let has_rest = |v: &String| v.split([' ', '-']).any(|word| word == "т" || word == "t");
        assert!(!variants.iter().any(has_rest), "{variants:?}");
    }
}

/// `р-н` and `обл` led to words that do not exist.
#[test]
fn cyrillic_districts_and_floors() {
    let districts = ["Ленинский р-н", "Ленинский район"];
    assert_all_give("ru", &districts, "ленинский район");
    for latin in ["Leninskiy rayon", "Leninskiy raion", "Leninskiy r-n"] {
        assert_match("ru", &[districts[0], districts[1], latin]);
    }
    let regions = ["Московская обл.", "Московская область"];
    assert_all_give("ru", &regions, "московская область");
    assert_match("ru", &[regions[0], regions[1], "Moskovskaya obl."]);

    let districts = ["Ленінскі р-н", "Ленінскі раён"];
    assert_all_give("be", &districts, "ленінскі раён");
    for latin in ["Lyeninski rayon", "Lyeninski raion"] {
        assert_match("be", &[districts[0], districts[1], latin]);
    }

    assert_all_give("bg", &["ет. 3", "ет 3", "етаж 3"], "етаж 3");
    assert_match("bg", &["ет. 3", "етаж 3", "et. 3", "etazh 3"]);
    // Also a sole trader.
    assert_all_give("bg", &["ЕТ Иван Петров"], "ет иван петров");
}

#[test]
fn thai() {
    for (short, full) in [("ถ.", "ถนน"), ("ซ.", "ซอย")] {
        assert_match(
            "th",
            &[&format!("{short} สุขุมวิท 5"), &format!("{full} สุขุมวิท 5")],
        );
        assert_match(
            "th",
            &[&format!("{short}สุขุมวิท 5"), &format!("{full}สุขุมวิท 5")],
        );
        assert_match(
            "th",
            &[&format!("{short} สุขุมวิท 5"), &format!("{short}สุขุมวิท 5")],
        );
        // Known limit: only the words can tell that the space is optional (#22).
        assert!(!share(
            "th",
            &format!("{short} สุขุมวิท 5"),
            &format!("{full}สุขุมวิท 5")
        ));
    }
    // The letter inside a word is no street.
    assert_eq!(variants("th", "รถไฟ"), ["รถไฟ"]);
}

#[test]
fn korean_provinces_and_cities() {
    for spellings in [
        &["서울특별시 강남구", "서울시 강남구", "서울 강남구"][..],
        &["부산광역시 중구", "부산시 중구", "부산 중구"],
        &["경기도 수원시", "경기 수원시"],
        &["충청북도 청주시", "충북 청주시"],
        &["세종특별자치시 한누리대로", "세종시 한누리대로"],
        // Renamed in 2006, 2023 and 2024.
        &["제주특별자치도 제주시", "제주도 제주시", "제주 제주시"],
        &["강원특별자치도 춘천시", "강원도 춘천시", "강원 춘천시"],
        &["전북특별자치도 전주시", "전라북도 전주시", "전북 전주시"],
        // One since July 2026.
        &["전남광주통합특별시 북구", "광주광역시 북구", "광주 북구"],
        &[
            "전남광주통합특별시 여수시",
            "전라남도 여수시",
            "전남 여수시",
        ],
    ] {
        assert_match("ko", spellings);
    }
    // As typed too: Latin addresses have the short names, and there is another
    // city `광주시`, in `경기도`.
    assert_match("ko", &["서울시 강남구", "Seoul-si Gangnam-gu"]);
    assert_match("ko", &["서울 강남구", "Seoul Gangnam-gu"]);
    assert_match("ko", &["강원도 춘천시", "Gangwon-do Chuncheon-si"]);
    assert_all_give("ko", &["경기도 광주시"], "경기도 광주시");
}

#[test]
fn accented_abbreviations() {
    let spellings = ["sierż. Załogi 2", "sierz. Załogi 2", "sierżant Załogi 2"];
    assert_match("pl", &spellings);
    assert_match("pl", &["st. sierż. Nowak", "starszy sierżant Nowak"]);
    for short in [
        "Chée de Louvain 5",
        "Chée. de Louvain 5",
        "Chee de Louvain 5",
    ] {
        assert_match("fr", &[short, "Chaussée de Louvain 5"]);
    }
}

#[test]
fn words_that_are_also_written_apart() {
    for (short, full) in [
        ("High Rd", "High Road"),
        ("Charing Cross Rd", "Charing Cross Road"),
        ("Foot Wy", "Foot Way"),
        ("Stair Wy", "Stair Way"),
        ("Under Ps", "Under Pass"),
    ] {
        assert_match("en", &[&format!("5 {short}"), &format!("5 {full}")]);
    }
    assert_match("en", &["5 High Road", "5 Highroad"]);
    // Known limit: `Rd` is not looked at together with the word before it.
    assert!(!share("en", "5 High Rd", "5 Highroad"));
    assert_match("en", &["5 Arts Centre", "5 Arts Center"]);
}

/// A language, a phrase and the abbreviations of its last word.
type Exception = (&'static str, &'static str, &'static [&'static str]);

/// Phrases whose last word is a street type, and that share no variant with
/// the same phrase when that word is abbreviated, by the reason.
const EXCEPTIONS: &[(&str, &[Exception])] = &[
    (
        "`st` by itself is \"street\" or \"saint\", and only the common \
         abbreviations after it are listed: `st rd`, `st hwy`",
        &[
            ("en", "st highway", &["hwye", "hywy"]),
            ("en", "st road", &["r", "raod", "ro", "roa"]),
        ],
    ),
    (
        "a misspelling of \"caravan\", which by itself is \"caravan park\"",
        &[("en", "carvn park", &["pk", "prk"])],
    ),
];

/// `high road` is "highroad", and `high rd` is `high` and "road". Where a
/// phrase of several words hides its last word like this, they share a variant
/// only if the phrase is also kept as typed.
#[test]
fn phrases_match_with_their_last_word_abbreviated() {
    let is_one_word = |phrase: &str| !phrase.contains(' ');
    let mut abbreviations: BTreeMap<(&str, &str), BTreeSet<&str>> = BTreeMap::new();
    for file in &DICTIONARIES.files {
        if file.category != Category::StreetTypes {
            continue;
        }
        for entry in file.entries.iter().filter(|e| is_one_word(&e.canonical)) {
            let short = entry.variants.iter().map(String::as_str);
            abbreviations
                .entry((&file.directory, &entry.canonical))
                .or_default()
                .extend(short.filter(|variant| is_one_word(variant)));
        }
    }
    let phrases: BTreeSet<(&str, &str)> = DICTIONARIES
        .files
        .iter()
        .flat_map(|file| {
            let phrases = file.entries.iter().flat_map(Entry::phrases);
            phrases.map(|phrase| (file.directory.as_str(), phrase))
        })
        .collect();

    let mut count = 0;
    let mut no_match = BTreeSet::new();
    for (language, phrase) in phrases {
        let Some((start, last)) = phrase.rsplit_once(' ') else {
            continue;
        };
        for short in abbreviations.get(&(language, last)).into_iter().flatten() {
            count += 1;
            if !share(language, phrase, &format!("{start} {short}")) {
                no_match.insert((language, phrase, *short));
            }
        }
    }
    assert!(count > 400, "only {count} pairs");
    let listed: BTreeSet<_> = EXCEPTIONS
        .iter()
        .flat_map(|(_, phrases)| *phrases)
        .flat_map(|&(language, phrase, short)| short.iter().map(move |s| (language, phrase, *s)))
        .collect();
    let missing: Vec<_> = no_match.difference(&listed).collect();
    let stale: Vec<_> = listed.difference(&no_match).collect();
    assert!(missing.is_empty(), "no variant in common: {missing:#?}");
    assert!(stale.is_empty(), "match, but listed: {stale:#?}");
}

/// A letter that a language does not have makes the transliteration of the
/// whole address follow the Russian rules, so `этаж` in the Bulgarian
/// dictionary changed the street too.
#[test]
fn cyrillic_phrases_have_only_letters_of_their_language() {
    // A letter that the table of the language and the generic one write
    // differently. After a phrase, it shows which of them read the text.
    for (language, letter, own, generic) in [
        ("be", "г", "h", "g"),
        ("bg", "щ", "sht", "shch"),
        ("sr", "х", "h", "kh"),
        ("uk", "г", "h", "g"),
    ] {
        let last_word = |phrase: &str| {
            let text = format!("{phrase} {letter}");
            let latin = addrs_translit::transliterate(&text, Some(language), None);
            let latin = latin.expect("has Cyrillic");
            latin.rsplit(' ').next().unwrap_or("").to_owned()
        };
        // Ossetian `ӕ` is in none of the four.
        assert_eq!(last_word("а"), own, "{language}");
        assert_eq!(last_word("ӕ"), generic, "{language}");

        let files = DICTIONARIES.files.iter();
        let phrases = files
            .filter(|file| file.directory == language)
            .flat_map(|file| file.entries.iter().flat_map(Entry::phrases));
        let (mut count, mut foreign) = (0, Vec::new());
        for phrase in phrases {
            if !phrase.chars().any(|c| matches!(c, '\u{400}'..='\u{52F}')) {
                continue;
            }
            count += 1;
            if last_word(phrase) != own {
                foreign.push(phrase);
            }
        }
        assert!(count > 30, "{language}: only {count} phrases");
        assert!(foreign.is_empty(), "{language}: {foreign:?}");
    }
}
