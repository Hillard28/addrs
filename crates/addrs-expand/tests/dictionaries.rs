//! What the entries of the repository's `dictionaries/` give: the forms that
//! people type, and checks over every phrase.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::LazyLock;

use addrs_core::Normalized;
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

/// No variant has one of `words`, in any place.
#[track_caller]
fn assert_no_words(language: &str, address: &str, words: &[&str]) {
    for variant in variants(language, address) {
        let has = |word: &&str| format!(" {variant} ").contains(&format!(" {word} "));
        assert!(!words.iter().any(has), "{address}: {variant}");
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

/// Words for buildings and areas, against their full forms.
#[test]
fn russian_and_ukrainian_buildings_and_areas() {
    for (language, short, full, latin) in [
        (
            "ru",
            "ул. Ленина 5, стр. 1",
            "улица Ленина 5 строение 1",
            "ulitsa Lenina 5 stroenie 1",
        ),
        (
            "ru",
            "ул. Ленина 5 корп. 1",
            "улица Ленина 5 корпус 1",
            "ul. Lenina 5 korp. 1",
        ),
        (
            "ru",
            "ул. Ленина зд. 5",
            "улица Ленина здание 5",
            "ul. Lenina zd. 5",
        ),
        (
            "ru",
            "ш. Киевское, влд. 5",
            "шоссе Киевское владение 5",
            "shosse Kiyevskoye vl. 5",
        ),
        (
            "ru",
            "ш. Киевское, вл. 5",
            "шоссе Киевское владение 5",
            "shosse Kiyevskoye vladenie 5",
        ),
        (
            "ru",
            "пр. Ленина, соор. 5",
            "проспект Ленина сооружение 5",
            "pr. Lenina soor. 5",
        ),
        (
            "ru",
            "ул. Мира, двлд 5",
            "улица Мира домовладение 5",
            "ul. Mira dvld 5",
        ),
        ("ru", "с. Кошки", "село Кошки", "selo Koshki"),
        ("ru", "п. Шушары", "посёлок Шушары", "pos. Shushary"),
        (
            "ru",
            "ст-ца Динская",
            "станица Динская",
            "stanitsa Dinskaya",
        ),
        (
            "ru",
            "Респ. Карелия",
            "Республика Карелия",
            "Respublika Kareliya",
        ),
        (
            "ru",
            "тер. Восток",
            "территория Восток",
            "territoriya Vostok",
        ),
        ("ru", "м-н Кедровка", "микрорайон Кедровка", "mkr. Kedrovka"),
        (
            "ru",
            "р. п. Маркова",
            "рабочий посёлок Маркова",
            "rp Markova",
        ),
        ("ru", "г.п. Мга", "городской посёлок Мга", "gp Mga"),
        ("ru", "г.п. Мга", "городское поселение Мга", "g. p. Mga"),
        (
            "ru",
            "с.п. Ершово",
            "сельское поселение Ершово",
            "s.p. Yershovo",
        ),
        ("ru", "г. о. Химки", "городской округ Химки", "g.o. Khimki"),
        (
            "ru",
            "м.о. Химки",
            "муниципальный округ Химки",
            "m.o. Khimki",
        ),
        ("ru", "МКАД 23 км", "МКАД 23 километр", "MKAD 23 km"),
        (
            "uk",
            "вул. Садова 5 корп. 2",
            "вулиця Садова 5 корпус 2",
            "vul. Sadova 5 korp. 2",
        ),
        ("uk", "с. Зубра", "село Зубра", "selo Zubra"),
        (
            "uk",
            "смт Рокитне",
            "селище міського типу Рокитне",
            "smt Rokytne",
        ),
        (
            "uk",
            "вул. Садова 5 прим. 2",
            "вулиця Садова 5 приміщення 2",
            "vul. Sadova 5 prym. 2",
        ),
        ("uk", "Одеса, 7 км", "Одеса 7 кілометр", "Odesa 7 km"),
        (
            "uk",
            "вул. Садова 5, кім. 7",
            "вулиця Садова 5 кімната 7",
            "vul. Sadova 5 kim. 7",
        ),
    ] {
        assert_match(language, &[short, full]);
        assert_match(language, &[short, latin]);
        assert_match(language, &[full, latin]);
    }
    // A person's initials.
    assert_all_give("ru", &["ул. С.П. Титова"], "улица сп титова");
    // Companies, or the Moscow region: only with periods are they areas.
    for address in ["АО Ромашка", "Лента СП", "МО Истра"] {
        assert_no_words("ru", address, &["округ", "поселение"]);
    }
    // `км` was a room.
    assert_no_words("uk", "7 км", &["кімната", "kimnata"]);
}

/// `с` is a building only before a number: in both scripts.
#[test]
fn russian_letter_of_a_building() {
    assert_match(
        "ru",
        &[
            "15 с 2",
            "15 с. 2",
            "15 стр. 2",
            "15 строение 2",
            "15 stroyeniye 2",
        ],
    );
    assert_match(
        "ru",
        &["15 s 2", "15 стр. 2", "15 строение 2", "15 stroyeniye 2"],
    );
    assert_match("ru", &["Арбат 36, с1", "Арбат 36 стр. 1", "Arbat 36, s1"]);
    for address in ["с. Кошки", "s. Koshki", "Кошки с.", "ул. С. Перовской 5"]
    {
        assert_no_words("ru", address, &["строение", "stroyeniye"]);
    }
    for address in ["15 с 2", "с. Кошки", "15с2"] {
        let typed = address.replace('.', "").to_lowercase();
        assert!(variants("ru", address).contains(&typed), "{address}");
    }
}

/// `15с2` and `5к1`: a letter between two numbers is only a building.
#[test]
fn letters_of_buildings_between_numbers() {
    for (letter, short, full, latin) in [
        ("с", "стр.", "строение", "stroyeniye"),
        ("s", "str.", "строение", "stroyeniye"),
        ("к", "корп.", "корпус", "korpus"),
        ("k", "korp.", "корпус", "korpus"),
    ] {
        for number in ["15", "15/3"] {
            let joined = format!("Арбат {number}{letter}2");
            assert_match(
                "ru",
                &[
                    &joined,
                    &joined.to_uppercase(),
                    &format!("Арбат {number} {letter} 2"),
                ],
            );
            for word in [short, full, latin] {
                assert_match("ru", &[&joined, &format!("Арбат {number} {word} 2")]);
            }
        }
        // The house number has a letter of its own.
        for word in [letter, short, full, latin] {
            let apart = format!("Арбат 23А {word} 1");
            assert_match("ru", &[&format!("Арбат 23А{letter}1"), &apart]);
        }
        // As typed, its letters are together too.
        let joined = format!("Арбат 23А{letter}1");
        assert_match("ru", &[&joined, &format!("Арбат 23 А{letter} 1")]);
    }
    assert_match("ru", &["Арбат 97к1с2", "Арбат 97 корп. 1 стр. 2"]);
    assert_match(
        "uk",
        &[
            "вул. Садова 5к1",
            "вул. Садова 5 корп. 1",
            "vul. Sadova 5k1",
        ],
    );
    // Not a room, a village or the north, and nothing without numbers on both sides.
    let others = ["кабинет", "село", "север", "корпус", "строение", "kabinet"];
    assert_no_words("ru", "15с2", &others[..4]);
    assert_no_words("ru", "15к2", &others[..3]);
    for address in ["15абс2", "2с", "15д2"] {
        assert_no_words("ru", address, &["корпус", "строение", "дом"]);
    }
    // Codes, in other languages.
    assert_no_words("en", "W1K3", &["korpus"]);
    assert_eq!(variants("en", "15k2"), ["15k2", "15 k 2"]);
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

/// `g.` is "gata" and "gatan", inside a word and as a word of its own.
#[test]
fn street_abbreviations_give_every_form() {
    for (language, short, full) in [
        ("sv", "Kungsg. 5", &["Kungsgatan 5", "Kungsgata 5"][..]),
        ("sv", "Sveav. 5", &["Sveavägen 5", "Sveaväg 5"]),
        (
            "sv",
            "Idrottspl. 5",
            &["Idrottsplatsen 5", "Idrottsplats 5"],
        ),
        ("sv", "Tjäderst. 5", &["Tjäderstigen 5", "Tjäderstig 5"]),
        ("sv", "Skolgr. 5", &["Skolgränden 5", "Skolgränd 5"]),
        ("sv", "Stora g. 5", &["Stora gatan 5", "Stora gata 5"]),
        ("sv", "Norra v. 5", &["Norra vägen 5", "Norra väg 5"]),
        ("sv", "Södra pl. 5", &["Södra platsen 5", "Södra plats 5"]),
        ("sv", "Södra st. 5", &["Södra stigen 5", "Södra stig 5"]),
        ("sv", "Stora gr. 5", &["Stora gränden 5", "Stora gränd 5"]),
        ("sv", "Stora gr 5", &["Stora gränden 5", "Stora gr. 5"]),
        (
            "nb",
            "Storgt. 5",
            &["Storgaten 5", "Storgata 5", "Storgate 5"],
        ),
        ("nb", "Storg. 5", &["Storgaten 5", "Storgata 5"]),
        ("nb", "Store gt. 5", &["Store gaten 5", "Store gate 5"]),
        ("nb", "Store g. 5", &["Store gaten 5", "Store gate 5"]),
        ("da", "Rådhuspl. 5", &["Rådhuspladsen 5", "Rådhusplads 5"]),
        ("da", "Højbro Pl. 10", &["Højbro Plads 10"]),
        ("nl", "Stationspln. 5", &["Stationsplein 5"]),
    ] {
        for full in full {
            assert_match(language, &[short, full]);
        }
    }
    // `plain` was a mistake.
    let variants = variants("nl", "Stationspln. 5");
    assert!(!variants.iter().any(|v| v.contains("plain")));
}

#[test]
fn suffixes_without_a_period() {
    for spellings in [
        &["de", "Hauptstr 5", "Hauptstr. 5", "Hauptstraße 5"][..],
        &["nl", "Kerkstr 5", "Kerkstr. 5", "Kerkstraat 5"],
        &["nl", "Veenwg 5", "Veenwg. 5", "Veenweg 5"],
        &["nl", "Batenburgln 5", "Batenburgln. 5", "Batenburglaan 5"],
        &["nl", "Zuidsngl 5", "Zuidsngl. 5", "Zuidsingel 5"],
        &["nl", "Stationspln 5", "Stationspln. 5", "Stationsplein 5"],
        // Not `naamsest` and `wg`.
        &["nl", "Naamsestwg 5", "Naamsestwg. 5", "Naamsesteenweg 5"],
        &["af", "Kerkstr 5", "Kerkstr. 5", "Kerkstraat 5"],
        &["af", "Hoofwg 5", "Hoofwg. 5", "Hoofweg 5"],
        &["af", "Prellerpln 5", "Prellerpln. 5", "Prellerplein 5"],
        &["af", "Vraagomsngl 5", "Vraagomsngl. 5", "Vraagomsingel 5"],
        &["af", "Gentsestwg 5", "Gentsestwg. 5", "Gentsesteenweg 5"],
        &["sv", "Flygpl 5", "Flygpl. 5", "Flygplatsen 5"],
        &["da", "Rådhuspl 5", "Rådhuspl. 5", "Rådhuspladsen 5"],
        &["sv", "Skolgr 5", "Skolgr. 5", "Skolgränden 5"],
        &["sv", "Skolgr 5", "Skolgr. 5", "Skolgränd 5"],
    ] {
        assert_match(spellings[0], &spellings[1..]);
    }
    // Left out, because words and names end like this.
    for (language, word) in [
        ("af", "lincoln"),
        ("de", "köppl"),
        ("nb", "bengt"),
        ("nb", "lufthavn"),
        ("sv", "gustav"),
        ("sv", "camping"),
    ] {
        let variants = variants(language, word);
        assert!(variants.iter().all(|v| !v.contains(' ')), "{variants:?}");
        assert!(
            variants.iter().all(|v| v.len() <= word.len() + 1),
            "{variants:?}"
        );
    }
    // Köln, Lincoln, and the union BUPL: kept as typed too.
    assert_all_give("nl", &["Lincoln 5"], "lincoln 5");
    assert_all_give("da", &["BUPL"], "bupl");
}

#[test]
fn suffixes_that_people_also_write_apart() {
    for spellings in [
        &[
            "nb",
            "St. Olavs gate 5",
            "St. Olavsgate 5",
            "St. Olavsgt. 5",
        ][..],
        &["nb", "St. Olavs gt. 5", "St. Olavsgate 5"],
        &["nb", "Sjø gata 5", "Sjøgata 5"],
        &["nb", "Fjord gaten 5", "Fjordgaten 5"],
        &["nb", "Klones bakken 5", "Klonesbakken 5"],
        &["nb", "Åmunds svingen 5", "Åmundssvingen 5"],
        &["sv", "Solna Torg 5", "Solnatorg 5"],
        &["sv", "Torpe gränd 5", "Torpegränd 5"],
        &["sv", "Torpe gränden 5", "Torpegränden 5"],
        &["sv", "Central plan 5", "Centralplan 5"],
        &["is", "Digranes vegur 5", "Digranesvegur 5"],
        &["is", "Víkur braut 5", "Víkurbraut 5"],
        &["is", "Suður gata 5", "Suðurgata 5"],
        &["is", "Eiðis torg 5", "Eiðistorg 5"],
        &["is", "Aðal stræti 5", "Aðalstræti 5", "Aðalstraeti 5"],
        &["is", "Reykja hlíð 5", "Reykjahlíð 5", "Reykjahlid 5"],
        &["is", "Stóra gerði 5", "Stóragerði 5"],
        &["nl", "Vondel Park 5", "Vondelpark 5", "Vondelpk. 5"],
        &["da", "Fælled Parken 5", "Fælledparken 5"],
        &["da", "Rådhus Pladsen 5", "Rådhuspladsen 5"],
    ] {
        assert_match(spellings[0], &spellings[1..]);
    }
    // Known limit: inseparable, since few people write these apart.
    assert!(!share("da", "Ørsteds Park 5", "Ørstedspark 5"));
    assert!(!share("de", "Ham Burg", "Hamburg"));
}

/// Street words that libpostal's lists of suffixes lack.
#[test]
fn common_street_words_joined_and_apart() {
    for (language, streets) in [
        (
            "de",
            &[
                "Ellen Bogen",
                "Havel Chaussee",
                "Oster Deich",
                "Schlüchter Graben",
                "Turracher Höhe",
                "Gisela Kai",
                "Königs Kamp",
                "Lamberts Mühle",
                "Süd Park",
                "Rathaus Passage",
                "Bauern Pfad",
                "Hafen Promenade",
                "Nord Ring",
                "Kirch Steig",
                "Muse Stieg",
                "Holsten Twiete",
                "Adenauer Ufer",
                "Kloster Wall",
                "Hasen Winkel",
                "Garten Zeile",
            ][..],
        ),
        (
            "nl",
            &[
                "Gentse Baan",
                "Beijers Bos",
                "Arena Boulevard",
                "Kesselse Dijk",
                "Korte Dreef",
                "Waalse Kaai",
                "Nieuwe Kade",
                "Lange Kamp",
                "Julia Laantje",
                "Zwarte Pad",
                "Noord Passage",
                "Oude Steeg",
                "Brugse Vaart",
                "Friese Wal",
                "Hoge Werf",
                "Smalle Zijde",
            ],
        ),
        ("sv", &["Söder Leden", "Kungs Torget"]),
        ("nb", &["Carl Berners Plass", "Rådhus Torget"]),
        ("da", &["Vester Allé", "Øster Vænget"]),
    ] {
        for street in streets {
            let (start, word) = street.rsplit_once(' ').expect("has two words");
            let joined = format!("{start}{} 5", word.to_lowercase());
            assert_match(language, &[&format!("{street} 5"), &joined]);
        }
    }
    for spellings in [
        &["de", "Südprom 5", "Südprom. 5", "Südpromenade 5"][..],
        &["de", "Südprom 5", "Süd Promenade 5"],
        &["de", "Bloch-Bauer-Prom 5", "Bloch-Bauer-Promenade 5"],
        &["de", "An der Prom. 5", "An der Promenade 5"],
        &["nl", "Sumatrakd 5", "Sumatrakd. 5", "Sumatrakade 5"],
        &["nl", "Sumatrakd 5", "Sumatra Kade 5"],
        &["nl", "Havendk 5", "Havendk. 5", "Havendijk 5"],
        &["nl", "Havendk 5", "Haven Dijk 5"],
        &["da", "Vester Alle 5", "Vesteralle 5", "Vesterallé 5"],
    ] {
        assert_match(spellings[0], &spellings[1..]);
    }
}

/// `pl.` is "plass" and "plassen", and `plassen` stays inseparable.
#[test]
fn norwegian_squares_and_avenues() {
    for short in ["Rådhus pl. 1", "Rådhus pl 1", "Rådhuspl. 1", "Rådhuspl 1"] {
        assert_match("nb", &[short, "Rådhus plass 1"]);
    }
    for short in ["Rådhuspl. 1", "Rådhuspl 1"] {
        assert_match("nb", &[short, "Rådhusplass 1"]);
        assert_match("nb", &[short, "Rådhusplassen 1"]);
    }
    for short in ["Rådhus pl. 1", "Rådhus pl 1"] {
        assert_match("nb", &[short, "Rådhus plassen 1"]);
    }
    // libpostal has only `allè`, a misspelling.
    for word in ["allé", "alléen"] {
        let plain = word.replace('é', "e");
        let grave = word.replace('é', "è");
        let spellings = [
            format!("Kirke{word} 5"),
            format!("Kirke {word} 5"),
            format!("Kirke{plain} 5"),
            format!("Kirke {plain} 5"),
            format!("Kirke{grave} 5"),
        ];
        assert_match("nb", &spellings.each_ref().map(String::as_str));
        for spelling in &spellings {
            assert_all_give("nb", &[spelling], &format!("kirke {word} 5"));
        }
    }
}

/// Left out of the suffixes, because towns, names and other words end like
/// this.
#[test]
fn words_that_only_look_like_streets() {
    for (language, words) in [
        (
            "de",
            &[
                "Bielefeld",
                "Offenbach",
                "Wuppertal",
                "Bodensee",
                "Viktor",
                "Wolfgang",
                "Weingarten",
            ][..],
        ),
        ("nl", &["Nieuwpoort"]),
        ("sv", &["Hunnebostrand", "Trädgård"]),
    ] {
        for word in words {
            let variants = variants(language, word);
            assert!(variants.iter().all(|v| !v.contains(' ')), "{variants:?}");
        }
    }
}

/// Known limit: an address has one form of the marks for all its words. The
/// name has a suffix, so `Friedhof` apart from `Straße` is divided with it.
#[test]
fn a_suffix_in_the_name_can_hide_a_match_of_the_street() {
    for (language, name, joined, apart) in [
        (
            "de",
            "Einkaufspassage",
            "Friedhofstraße 5",
            "Friedhof Straße 5",
        ),
        (
            "de",
            "Müller-Catering",
            "Stadtparkstraße 5",
            "Stadtpark Straße 5",
        ),
        ("nl", "Hotel Zeedijk", "Kerkhofstraat 5", "Kerkhof Straat 5"),
    ] {
        assert_match(language, &[joined, apart]);
        let [joined, apart] = [joined, apart].map(|street| format!("{name}, {street}"));
        assert!(!share(language, &joined, &apart), "{joined} and {apart}");
    }
}

#[test]
fn elisions() {
    for spellings in [
        &["ca", "Carrer d'Aragó 5", "Carrer d Aragó 5"][..],
        &["ca", "Carrer d'Aragó 5", "Carrer dAragó 5"],
        &["ca", "Carrer de s'Escola 5", "Carrer de s Escola 5"],
        &["ca", "Carrer Ca n'Alòs 5", "Carrer Ca n Alòs 5"],
        &["oc", "Carrièra d'Aran 5", "Carrièra d Aran 5"],
        &["it", "Via L'Avana 5", "Via L Avana 5"],
        &["it", "Via all'Uscita 5", "Via all Uscita 5"],
        &["it", "Via nell'Orto 5", "Via nell Orto 5"],
        &["it", "Santa Croce sull'Arno", "Santa Croce sull Arno"],
        &["it", "Bar coll'Orto", "Bar coll Orto"],
        &["it", "Bar un'Altra Volta", "Bar un Altra Volta"],
        &["it", "Via S'Antonio 8", "Via S. Antonio 8"],
        // A phrase of its own, so its apostrophe is not an elision's.
        &["it", "L'Aquila", "L Aquila", "L' Aquila", "L’Aquila"],
        &["it", "L'Aquila", "Laquila"],
    ] {
        assert_match(spellings[0], &spellings[1..]);
    }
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

/// `S.` and `S'` are "sant'" too, before a vowel or a `j`.
#[test]
fn italian_saints() {
    for spellings in [
        &[
            "Via Sant'Antonio 8",
            "Via Sant’Antonio 8",
            "Via Sant' Antonio 8",
            "Via Sant Antonio 8",
            "Via S. Antonio 8",
            "Via S.Antonio 8",
            "Via S Antonio 8",
            "Via S'Antonio 8",
            "Via S' Antonio 8",
        ][..],
        &["Via Sant'Anna 4", "Via S. Anna 4"],
        &["Via Sant'Angelo 2", "Via S. Àngelo 2", "Via S'Àngelo 2"],
        &["Via Sant'Jacopo 3", "Via S. Jacopo 3", "Via S'Jacopo 3"],
        &["Via San Giovanni 8", "Via S. Giovanni 8"],
        &["Via Santa Anna 4", "Via S. Anna 4"],
    ] {
        assert_match("it", spellings);
    }
    // Known limit: only `Sant'Antonio` matches the name in one word.
    assert_match("it", &["Via Santantonio 8", "Via Sant'Antonio 8"]);
    assert!(!share("it", "Via Santantonio 8", "Via S. Antonio 8"));

    // Before anything else, the variants are those without "sant'".
    assert_eq!(
        variants("it", "Via S. Giovanni 8"),
        [
            "via strada giovanni 8",
            "via sud giovanni 8",
            "via san giovanni 8",
            "via santa giovanni 8",
            "via santo giovanni 8",
            "via s giovanni 8",
        ]
    );
    assert_eq!(
        variants("it", "Scala S - Edificio A"),
        [
            "scala strada edificio a",
            "scala sud edificio a",
            "scala san edificio a",
            "scala santa edificio a",
            "scala santo edificio a",
            "scala s edificio a",
        ]
    );
    // The article of Sardinian names stays as typed.
    assert_all_give("it", &["Via S'Arrulloni 5"], "via s'arrulloni 5");
    assert_match("it", &["Via S'Arrulloni 5", "Via S Arrulloni 5"]);
}

/// A phrase or its abbreviation, written in Latin letters in either of the two
/// spellings, matches it in its own script, whichever one the rest is in:
/// `vulytsya` is common next to `Kyiv`.
#[test]
fn phrases_match_in_both_latin_spellings() {
    const CYRILLIC: RangeInclusive<char> = '\u{400}'..='\u{52F}';
    const GREEK: RangeInclusive<char> = '\u{370}'..='\u{3FF}';
    const DEVANAGARI: RangeInclusive<char> = '\u{900}'..='\u{97F}';
    let mut no_match = BTreeSet::new();
    // The two spellings of each name differ.
    for (language, letters, name, at_least) in [
        ("bg", CYRILLIC, "Търново", 50),
        ("uk", CYRILLIC, "Київ", 100),
        ("el", GREEK, "Κύπρου", 250),
        ("hi", DEVANAGARI, "शिमला", 400),
        ("mr", DEVANAGARI, "शिमला", 200),
        ("ne", DEVANAGARI, "शिमला", 100),
    ] {
        let both = |text: &str| {
            let latin = addrs_translit::transliterate_both(text, Some(language), None);
            let latin = latin.expect("is in another script");
            let usual = latin.usual.without_marks.unwrap_or(latin.usual.text);
            let other = latin
                .other
                .map_or_else(|| usual.clone(), |other| other.text);
            // Hardly anyone types the marks of these two standards.
            let usual = match language {
                "el" | "hi" | "mr" | "ne" => {
                    Normalized::visible(&usual).accent_free().text().to_owned()
                }
                _ => usual,
            };
            BTreeSet::from([usual, other])
        };
        let names = both(name);
        assert_eq!(names.len(), 2);
        let files = DICTIONARIES.files.iter();
        let phrases: BTreeSet<&str> = files
            .filter(|file| file.directory == language)
            .flat_map(|file| file.entries.iter().flat_map(Entry::phrases))
            .filter(|phrase| phrase.chars().any(|c| letters.contains(&c)))
            .collect();
        let mut count = 0;
        for phrase in phrases {
            let original = format!("{phrase} {name}");
            for latin in both(phrase) {
                count += 1;
                let mut latins = names.iter().map(|name| format!("{latin} {name}"));
                if !latins.all(|latin| share(language, &original, &latin)) {
                    no_match.insert((language, phrase, latin));
                }
            }
        }
        assert!(count >= at_least, "{language}: {count}");
    }
    assert!(no_match.is_empty(), "no variant in common: {no_match:?}");
}

#[test]
fn ukrainian_and_bulgarian_in_latin() {
    let uk = "вул. Хрещатик 5, Київ";
    for latin in [
        "vul. Khreshchatyk 5, Kyiv",
        "vulytsya Khreshchatyk 5, Kyiv",
        "vulytsia Khreshchatyk 5, Kyiv",
        "vul. Khreshchatyk 5, Kyyiv",
        "vulytsya Khreshchatyk 5, Kyyiv",
    ] {
        assert_match("uk", &[uk, latin]);
    }
    assert_match("uk", &["Запоріжжя", "Zaporizhzhia"]);
    assert_match("uk", &["вул. Кам’янецька 5", "vulytsia Kamianetska 5"]);
    for latin in ["Shevchenkivskyi r-n", "Shevchenkivskyi raion"] {
        for cyrillic in ["Шевченківський р-н", "Шевченківський район"]
        {
            assert_match("uk", &[cyrillic, latin]);
        }
    }
    assert_match(
        "uk",
        &["мкр. Київський", "mikroraion Kyivskyi", "mkr. Kyivskyi"],
    );
    // Known limit: a name by one system next to a place by the other. Variants
    // for every mixture would use up the limit.
    assert!(!share(
        "uk",
        "вулиця Сагайдачного, Київ",
        "vulytsya Sahaydachnoho, Kyiv"
    ));

    for (cyrillic, latin) in [
        ("Велико Търново", "Veliko Tarnovo"),
        ("Велико Търново", "Veliko Turnovo"),
        ("София", "Sofia"),
        ("бул. Христо Ботев 5", "bul. Hristo Botev 5"),
        ("Синьо", "Sinyo"),
        ("бул. България 5, София", "bul. Bulgaria 5, Sofia"),
        (
            "ж.к. Люлин, вх. А, Търговище",
            "zh.k. Lyulin, vh. A, Targovishte",
        ),
    ] {
        assert_match("bg", &[cyrillic, latin]);
    }
}

#[test]
fn greek_in_latin() {
    for (greek, standard, everyday) in [
        ("Ηράκλειο", "Irakleio", "Iraklio"),
        ("Πειραιάς", "Peiraias", "Pireas"),
        ("Κύπρου", "Kyprou", "Kiprou"),
        ("Χαλκιδική", "Chalkidiki", "Halkidiki"),
        ("Χερσόνησος", "Chersonisos", "Hersonissos"),
        (
            "Πλατεία Αγγέλου 5, Πειραιάς",
            "Plateia Angelou 5, Peiraias",
            "Platia Aggelou 5, Pireas",
        ),
        (
            "Μπότσαρη 5, Τ.Κ. 11741",
            "Botsari 5, T.K. 11741",
            "Mpotsari 5, TK 11741",
        ),
        ("Τ.Θ. 5, Κύπρου", "T.Th. 5, Kyprou", "T.Th. 5, Kiprou"),
    ] {
        assert_match("el", &[greek, standard]);
        assert_match("el", &[greek, everyday]);
        assert_match("el", &[&greek.to_uppercase(), everyday]);
    }
    // Two Latin spellings of a street type meet, also in either name.
    assert_match("el", &["Plateia Kiprou 5", "Platia Kiprou 5"]);
    // Known limits: two Latin spellings of a name do not match each other, nor do
    // both in one address, nor a change that is not in the everyday spelling.
    assert!(!share("el", "Kyprou 5", "Kiprou 5"));
    assert!(!share("el", "Κύπρου 5, Πειραιάς", "Kyprou 5, Pireas"));
    assert!(!share("el", "Θάσος", "Thassos"));
}

#[test]
fn devanagari_in_latin() {
    for (language, devanagari, standard, everyday) in [
        ("hi", "चंडीगढ़", "Candigarh", "Chandigarh"),
        ("hi", "शिमला", "Simla", "Shimla"),
        ("hi", "चौक", "Cauk", "Chowk"),
        ("hi", "विहार", "Vihar", "Vihar"),
        (
            "hi",
            "स्वामी विवेकानंद मार्ग ५, जयपुर",
            "Svami Vivekanand Marg 5, Jaypur",
            "Swami Vivekanand Marg 5, Jaipur",
        ),
        (
            "hi",
            "पश्चिम विहार, चंडीगढ़",
            "Pascim Vihar, Candigarh",
            "Paschim Vihar, Chandigarh",
        ),
        (
            "mr",
            "शिवाजी चौक, गोरेगाव",
            "Sivaji Cauk, Goregav",
            "Shivaji Chowk, Goregaon",
        ),
        (
            "ne",
            "वार्ड ५, रत्न चौक",
            "Vard 5, Ratna Cauk",
            "Ward 5, Ratna Chowk",
        ),
    ] {
        assert_match(language, &[devanagari, standard]);
        assert_match(language, &[devanagari, everyday]);
    }
    // Two Latin spellings of a phrase meet, also next to either name.
    assert_match("hi", &["Purv Vihar", "Poorva Vihar", "Purva Vihar"]);
    // Known limits: two Latin spellings of a name do not match each other, nor do
    // both in one address, nor a change that is not in the everyday spelling.
    assert!(!share("hi", "Simla", "Shimla"));
    assert!(!share("hi", "शिव चौक, चंडीगढ़", "Siv Chowk, Chandigarh"));
    assert!(!share("hi", "पूजा", "Pooja"));
}

/// Words and names whose Latin form follows no rule of letters.
#[test]
fn devanagari_entries() {
    for (languages, spellings) in [
        // Streets and numbers.
        (
            &["hi", "mr", "ne"][..],
            &["गांधी रोड", "Gandhi Road", "Gandhi Rd.", "Gandhi Rod"][..],
        ),
        (
            &["hi", "mr"],
            &["वार्ड नं. ५", "वार्ड क्र. ५", "Ward No. 5", "Ward Number 5"],
        ),
        (
            &["hi"],
            &[
                "एमजी रोड",
                "एम. जी. रोड",
                "M.G. Road",
                "MG Rd",
                "Mahatma Gandhi Road",
            ],
        ),
        (
            &["hi"],
            &[
                "प्लॉट नं. ५, सेक्टर ७",
                "Plot No 5, Sector 7",
                "Plot No. 5, Sec. 7",
            ],
        ),
        (&["mr"], &["शिवाजी चौक, बीड", "Shivaji Chowk, Beed"]),
        (&["mr"], &["वाकड रोड", "Wakad Road", "Wakad Rd"]),
        (&["mr"], &["पुणे", "Pune", "Poona"]),
        // Areas. In Latin letters people write the English word.
        (
            &["hi"],
            &["जि. सीतापुर", "ज़िला सीतापुर", "Dist. Sitapur", "Zila Sitapur"],
        ),
        (
            &["mr"],
            &[
                "ता. कराड जि. सातारा",
                "तालुका कराड जिल्हा सातारा",
                "Tal. Karad Dist. Satara",
            ],
        ),
        (&["ne"], &["कास्की जिल्ला", "Kaski District", "Kaski Jilla"]),
        (
            &["ne"],
            &[
                "वडा नं. ५, विराटनगर",
                "वार्ड नं. ५, बिराटनगर",
                "Ward No. 5, Biratnagar",
                "Wada No. 5, Biratnagar",
                "Woda No. 5, Biratnagar",
            ],
        ),
        // Places.
        (&["hi", "mr"], &["दिल्ली", "Dilli", "Delhi"]),
        (&["hi"], &["नई दिल्ली", "Nai Dilli", "New Delhi"]),
        (&["hi"], &["चार बाग, लखनऊ", "Char Bagh, Lucknow"]),
        (&["hi"], &["नरसिंहपुर", "Narsinghpur", "Narsimhapur"]),
        (
            &["hi"],
            &["सीकर (राज.)", "Sikar, Rajasthan", "Sikar (Raj.)"],
        ),
        (
            &["hi"],
            &["वाराणसी, उ.प्र.", "Varanasi, UP", "Varanasi, Uttar Pradesh"],
        ),
        (
            &["ne"],
            &["नयाँ बानेश्वर, काठमाडौं", "Naya Baneshwor, Kathmandu"],
        ),
        (
            &["ne"],
            &["सिंह दरबार", "सिंहदरबार", "Singha Durbar", "Singh Darbar"],
        ),
        // Many in Nepal write the last vowel.
        (&["ne"], &["पृथ्वी मार्ग", "Prithvi Marg", "Prithvi Marga"]),
        (
            &["ne"],
            &["शिव मार्ग", "Shiva Marga", "Shiv Marg", "Siv Marg"],
        ),
        (&["ne"], &["बुद्ध चोक", "Buddha Chowk", "Buddh Chok"]),
        // An entry with a Latin spelling has the Devanagari spelling that gives it, or
        // the two would no longer match.
        (
            &["hi", "mr", "ne"],
            &["गली नं ५", "गल्ली नं ५", "Gali No 5", "Galli No 5"],
        ),
        (&["ne"], &["पृथ्वी मार्गा", "पृथ्वी मार्ग", "Prithvi Marga"]),
        (&["mr"], &["नासिक", "नाशिक", "Nasik", "Nashik"]),
        // So do words that only share a Latin form with a phrase.
        (&["hi", "mr", "ne"], &["नाम", "Nam"]),
        (&["ne"], &["वाडा", "Vada"]),
    ] {
        for language in languages {
            assert_match(language, spellings);
        }
    }
    // Known limits: words that are often written as they sound, but also in English,
    // and renamed cities.
    for (language, one, other) in [
        ("mr", "वांद्रे पश्चिम", "Bandra West"),
        ("ne", "धरान नगरपालिका", "Dharan Municipality"),
        ("hi", "मकान नं 5", "House No 5"),
        ("hi", "Allahabad", "Prayagraj"),
    ] {
        assert!(!share(language, one, other), "{one} and {other}");
    }
}

/// Short forms that are also ordinary words or names stay as typed too.
#[test]
fn devanagari_short_forms_that_may_be_literal() {
    for (language, address, as_typed) in [
        ("hi", "Hanuman Ji Mandir", "hanuman ji mandir"),
        ("hi", "Raj Nagar", "raj nagar"),
        ("hi", "Lal Bag", "lal bag"),
        ("hi", "Ist Floor", "ist floor"),
        ("hi", "Nam 5", "nam 5"),
        ("mr", "Tal Naka", "tal naka"),
        ("ne", "St Xavier", "st xavier"),
        ("ne", "Vada 5", "vada 5"),
    ] {
        assert_all_give(language, &[address], as_typed);
    }
}

/// The abbreviation, the full form, and both in Latin letters, all in the
/// standard spelling and so with one variant in common.
#[test]
fn greek_abbreviations() {
    for spellings in [
        // Streets.
        [
            "Λεωφ. Συγγρού 5",
            "Λεωφόρος Συγγρού 5",
            "Leof. Syngrou 5",
            "Leoforos Syngrou 5",
        ],
        [
            "Λ. Αθηνών 5",
            "Λεωφόρος Αθηνών 5",
            "L. Athinon 5",
            "Leoforos Athinon 5",
        ],
        ["Οδ. Ερμού 5", "Οδός Ερμού 5", "Od. Ermou 5", "Odos Ermou 5"],
        [
            "Πλ. Βικτωρίας 5",
            "Πλατεία Βικτωρίας 5",
            "Pl. Viktorias 5",
            "Plateia Viktorias 5",
        ],
        [
            "Πάρ. Ερμού 5",
            "Πάροδος Ερμού 5",
            "Par. Ermou 5",
            "Parodos Ermou 5",
        ],
        [
            "5ο χλμ. Ε.Ο. Λαμίας",
            "5ο χιλιόμετρο Εθνικής Οδού Λαμίας",
            "5o km E.O. Lamias",
            "5o chiliometro Ethnikis Odou Lamias",
        ],
        [
            "Επ.Ο. Λαμίας",
            "Επαρχιακή Οδός Λαμίας",
            "Ep. Odos Lamias",
            "Eparchiaki Odos Lamias",
        ],
        [
            "Επαρ.Οδ. Λαμίας",
            "Επαρχιακή Οδός Λαμίας",
            "Epar.Od. Lamias",
            "Eparchiaki Odos Lamias",
        ],
        [
            "Επαρ. Οδού Λαμίας",
            "Επαρχιακής Οδού Λαμίας",
            "Epar Odou Lamias",
            "Eparchiakis Odou Lamias",
        ],
        [
            "Π.Ε.Ο. Λαμίας",
            "Παλαιά Εθνική Οδός Λαμίας",
            "P.E.O. Lamias",
            "Palaia Ethniki Odos Lamias",
        ],
        [
            "ΠΕΟ Λαμίας",
            "Παλαιάς Εθνικής Οδού Λαμίας",
            "PEO Lamias",
            "Paleas Ethnikis Odou Lamias",
        ],
        // Titles.
        [
            "Στρ. Μακρυγιάννη 5",
            "Στρατηγού Μακρυγιάννη 5",
            "Str. Makrygianni 5",
            "Stratigou Makrygianni 5",
        ],
        [
            "Βασ. Σοφίας 5",
            "Βασιλίσσης Σοφίας 5",
            "Vas. Sofias 5",
            "Vasilissis Sofias 5",
        ],
        [
            "Αρχ. Μακαρίου 5",
            "Αρχιεπισκόπου Μακαρίου 5",
            "Arch. Makariou 5",
            "Archiepiskopou Makariou 5",
        ],
        // Common words of street names.
        [
            "Εθν. Αντιστάσεως 5",
            "Εθνικής Αντίστασης 5",
            "Ethn. Antistaseos 5",
            "Ethnikis Antistasis 5",
        ],
        [
            "Μεγ. Αλεξάνδρου 5",
            "Μεγάλου Αλεξάνδρου 5",
            "Meg. Alexandrou 5",
            "Megalou Alexandrou 5",
        ],
        [
            "Ηρ. Πολυτεχνείου 5",
            "Ηρώων Πολυτεχνείου 5",
            "Ir. Polytechneiou 5",
            "Iroon Polytechneiou 5",
        ],
        // Places.
        [
            "ΒΙ.ΠΕ. Λαμίας",
            "Βιομηχανική Περιοχή Λαμίας",
            "VI.PE. Lamias",
            "Viomichaniki Periochi Lamias",
        ],
        [
            "Ερμού 5, Θεσ/νίκη",
            "Ερμού 5, Θεσσαλονίκη",
            "Ermou 5, Thes/niki",
            "Ermou 5, Thessaloniki",
        ],
        // Given names.
        [
            "Κων/νου Καραμανλή 5",
            "Κωνσταντίνου Καραμανλή 5",
            "Kon/nou Karamanli 5",
            "Konstantinou Karamanli 5",
        ],
        [
            "Γεωρ. Σεφέρη 5",
            "Γεωργίου Σεφέρη 5",
            "Geor. Seferi 5",
            "Georgiou Seferi 5",
        ],
        [
            "Θεοδ. Κολοκοτρώνη 5",
            "Θεοδώρου Κολοκοτρώνη 5",
            "Theod. Kolokotroni 5",
            "Theodorou Kolokotroni 5",
        ],
        [
            "Χαρ. Τρικούπη 5",
            "Χαριλάου Τρικούπη 5",
            "Char. Trikoupi 5",
            "Charilaou Trikoupi 5",
        ],
        [
            "Ελ. Βενιζέλου 5",
            "Ελευθερίου Βενιζέλου 5",
            "El. Venizelou 5",
            "Eleftheriou Venizelou 5",
        ],
    ] {
        assert_match("el", &spellings);
        let capitals = spellings.map(str::to_uppercase);
        for (capitals, spelling) in capitals.iter().zip(spellings) {
            assert_match("el", &[capitals, spelling]);
        }
    }
    // Both spellings of "building".
    assert_match("el", &["Κτίριο 5", "Κτήριο 5", "Ktirio 5"]);
}

/// People leave out the last period, the space or both.
#[test]
fn greek_abbreviations_with_periods_inside() {
    for (forms, full) in [
        (
            ["ε.ο", "ε.ο.", "ε. ο", "ε. ο.", "εο"],
            &["εθνική οδός", "εθνικής οδού"][..],
        ),
        (
            ["επ.ο", "επ.ο.", "επ. ο", "επ. ο.", "επο"],
            &["επαρχιακή οδός", "επαρχιακής οδού"],
        ),
        (
            ["επ.οδ", "επ.οδ.", "επ. οδ", "επ. οδ.", "εποδ"],
            &["επαρχιακή οδός", "επαρχιακής οδού"],
        ),
        (
            ["επαρ.οδ", "επαρ.οδ.", "επαρ. οδ", "επαρ. οδ.", "επαρ οδ"],
            &["επαρχιακή οδός", "επαρχιακής οδού"],
        ),
        (
            ["π.ε.ο", "π.ε.ο.", "π. ε. ο", "π. ε. ο.", "πεο"],
            &["παλαιά εθνική οδός", "παλαιάς εθνικής οδού"],
        ),
        (
            ["βι.πε", "βι.πε.", "βι. πε", "βι. πε.", "βιπε"],
            &["βιομηχανική περιοχή"],
        ),
        (["ι.ν", "ι.ν.", "ι. ν", "ι. ν.", "ιν"], &["ιερός ναός"]),
        (["e.o", "e.o.", "e. o", "e. o.", "eo"], &["ethniki odos"]),
        (
            ["ep.o", "ep.o.", "ep. o", "ep. o.", "epo"],
            &["eparchiaki odos"],
        ),
        (
            ["epar.od", "epar.od.", "epar. od", "epar. od.", "epar od"],
            &["eparchiaki odos", "eparchiakis odou"],
        ),
        (
            ["p.e.o", "p.e.o.", "p. e. o", "p. e. o.", "peo"],
            &[
                "palaia ethniki odos",
                "palea ethniki odos",
                "palaias ethnikis odou",
                "paleas ethnikis odou",
            ],
        ),
        (
            ["vi.pe", "vi.pe.", "vi. pe", "vi. pe.", "vipe"],
            &["viomichaniki periochi"],
        ),
        (["i.n", "i.n.", "i. n", "i. n.", "in"], &["ieros naos"]),
    ] {
        for form in forms {
            for full in full {
                for name in ["λαμίας", "5"] {
                    let expected = format!("{full} {name}");
                    let typed = format!("{form} {name}");
                    assert_all_give("el", &[&typed, &typed.to_uppercase()], &expected);
                }
            }
        }
    }
}

#[test]
fn greek_saints() {
    for (abbreviated, full) in [
        ("Αγ. Δημητρίου 5", "Αγίου Δημητρίου 5"),
        ("Αγ. Σοφίας 5", "Αγίας Σοφίας 5"),
        ("Αγ. Αναργύρων 5", "Αγίων Αναργύρων 5"),
        ("Αγ. Νικόλαος", "Άγιος Νικόλαος"),
        ("Αγ. Παρασκευή", "Αγία Παρασκευή"),
        ("Αγ. Θεόδωροι", "Άγιοι Θεόδωροι"),
        ("Άγ. Νικόλαος", "Αγ. Νικόλαος"),
        ("Άγ. Νικόλαος", "Άγιος Νικόλαος"),
        ("Αγ. Θεόδωροι", "Agii Theodori"),
        ("Ag. Theodori", "Άγιοι Θεόδωροι"),
        ("Ag. Theodoroi", "Agioi Theodoroi"),
        ("Ag. Dimitriou 5", "Αγίου Δημητρίου 5"),
        ("Ayiou Andreou 5", "Agiou Andreou 5"),
        ("Ayia Napa", "Αγ. Νάπα"),
    ] {
        assert_match("el", &[abbreviated, full]);
    }
    // Known limit: a saint's street in a town named after a saint, both
    // abbreviated, has more variants than fit.
    let options = Options {
        languages: &["el"],
        ..Options::default()
    };
    let address = "Αγ. Δημητρίου 5, Αγ. Παρασκευή";
    assert!(EXPANDER.expand(address, &options).is_truncated());
}

/// A short form that is also an ordinary word stays as typed too. Single letters
/// are mostly initials, so only `Λ.` has a meaning.
#[test]
fn greek_short_forms_that_may_be_literal() {
    for (address, as_typed) in [
        ("Λ. Αθηνών 5", "λ αθηνών 5"),
        ("El Alamein 5", "el alamein 5"),
        ("Ermou Str. 5", "ermou str 5"),
        ("Ap. 5", "ap 5"),
        ("Ermou 5 in Athina", "ermou 5 in athina"),
    ] {
        assert_all_give("el", &[address], as_typed);
    }
    assert_match("el", &["Ελ Αλαμέιν 5", "El Alamein 5"]);
    for initial in ["Κ", "Ν", "Δ", "Π", "Γ"] {
        let given = variants("el", &format!("{initial}. Παλαμά 5"));
        let letter = initial.to_lowercase();
        let greek = given.iter().filter(|v| !v.is_ascii());
        let mut greek = greek.filter(|v| v.starts_with(|c| ('α'..='ω').contains(&c)));
        assert!(
            greek.all(|v| v.starts_with(&format!("{letter} "))),
            "{given:?}"
        );
    }
}

/// Short forms against the full form, in an address and by themselves.
#[test]
fn japanese_short_forms() {
    for (short, full) in [
        ("東通", "東通り"),
        ("大通", "大通り"),
        ("芝ビル", "芝ビルディング"),
        ("芝ビルヂング", "芝ビルディング"),
        ("サンビル", "サンビルディング"),
        ("芝センタ", "芝センター"),
        ("芝コミセン", "芝コミュニティセンター"),
        ("芝SC", "芝ショッピングセンター"),
        ("芝ショッピングセンタ", "芝ショッピングセンター"),
        ("芝IC", "芝インターチェンジ"),
        ("芝ＩＣ", "芝インターチェンジ"),
        ("芝JCT", "芝ジャンクション"),
        ("芝SA", "芝サービスエリア"),
        ("芝PA", "芝パーキングエリア"),
        ("芝SS", "芝サービスステーション"),
        ("芝高校", "芝高等学校"),
        ("芝短大", "芝短期大学"),
        ("芝子ども園", "芝こども園"),
        ("芝バス停留所", "芝バス停"),
        ("芝農協", "芝農業協同組合"),
        ("芝信金", "芝信用金庫"),
        ("芝信組", "芝信用組合"),
        ("芝城址", "芝城跡"),
        ("首都高", "首都高速道路"),
        ("首都高速", "首都高速道路"),
        ("芝アヴェニュー", "芝アベニュー"),
    ] {
        assert_match("ja", &[short, full]);
        let [short, full] = [short, full].map(|p| format!("港区芝5丁目7番1号 {p} 3階"));
        assert_match("ja", &[&short, &full]);
    }
    for (address, as_typed) in [
        ("流通団地", "流通団地"),
        ("芝ビル", "芝ビル"),
        ("ビルマ通り", "ビルマ通り"),
        ("SCビル", "scビル"),
    ] {
        assert_all_give("ja", &[address], as_typed);
    }
}

/// Every kana is a token of its own, so a short form is also found at the start
/// of a longer word. These would mostly be wrong there, or mostly are the name of
/// a company or a building.
#[test]
fn japanese_words_that_are_no_short_forms() {
    for address in [
        "インターナショナルスクール",
        "つくばインターパーク",
        "コンビニエンス",
        "スーパー三和",
        "阪神高速鉄道",
        "GSビル",
        "GCハイム",
        "YHプラザ",
        "JAバンク",
    ] {
        let given = variants("ja", address);
        let words = [
            "チェンジ",
            "ストア",
            "マーケット",
            "高速道路",
            "スタンド",
            "クラブ",
            "ホステル",
            "組合",
        ];
        let is_wrong = |v: &String| words.iter().any(|word| v.contains(word));
        assert!(!given.iter().any(is_wrong), "{address}: {given:?}");
    }
}

#[test]
fn japanese_in_latin() {
    for spellings in [
        // The English word is the standard form.
        &["Shiba Bldg. 5F", "Shiba Building 5F", "Shiba Biru 5F"][..],
        &["サン ビル", "San Biru"],
        &["サン ビルディング", "San Birudingu"],
        &["サンビル", "sambiru"],
        &["アサヒビルヂング", "asahibirujingu"],
        &["けやきコミセン", "keyakikomisen"],
        &["ショッピングセンター", "shoppingusentā", "Shoppingu Senta"],
        &["Meiji-dōri", "Meiji-dori", "Meiji Dori"],
        &["Meiji-dōri", "Meijidōri", "Meijidori"],
        &["Meiji-doori", "Meiji-dori"],
        &["Meiji-doori", "Meijidoori"],
        &["Shiba Kōen", "Shiba Koen", "Shiba Kouen"],
        &["Shiba-kouen", "Shibakouen"],
        &["Shiba Kōtō Gakkō", "Shiba Koto Gakko", "Shiba Kotogakko"],
        // The entry had `kōzoku` for 高速.
        &["Kōsoku Dōro 5", "Kosoku Doro 5", "Kōsokudōro 5"],
        &["Kosokudoro 5", "Kozokudoro 5"],
        &["Toshi Kōsokudōro 5", "Toshi Kosokudoro 5"],
    ] {
        assert_match("ja", spellings);
    }
    // Known limit: the Latin form of a kana text has no English word.
    assert!(!share("ja", "サン ビル", "San Bldg"));
    assert!(!share("ja", "サン ビルディング", "San Biru"));
    assert_all_give("ja", &["Tōmei Kōsokudōro"], "tōmei kōsokudōro");
}

/// `条` and `jō` are only recognized: nothing is written otherwise.
#[test]
fn japanese_numbered_lines() {
    let given = |address| variants("ja", address);
    assert_eq!(given("北1条西5丁目"), ["北1条西5丁目"]);
    assert_eq!(given("Kita 10-jo"), ["kita 10-jo", "kita 10 jo"]);
    assert_eq!(given("Kita 10 jō"), ["kita 10 jō", "kita 10 jo"]);
    // Known limit: a kanji numeral before `条`.
    assert!(!share("ja", "北一条西5丁目", "北1条西5丁目"));
}

/// Short forms of places, in capitals as they are mostly typed, against the
/// full form, in Cyrillic and in Latin letters.
#[test]
fn russian_place_names() {
    for (short, latin_short, full, latin_full) in [
        ("ТЦ", "TTs", "Торговый центр", "Torgovyy tsentr"),
        (
            "ТРЦ",
            "TRTs",
            "Торгово-развлекательный центр",
            "Torgovo-razvlekatelnyy tsentr",
        ),
        ("БЦ", "BTs", "Бизнес-центр", "Biznes-tsentr"),
        ("ЖК", "ZhK", "Жилой комплекс", "Zhiloy kompleks"),
        ("Ж/К", "Zh/K", "Жилой комплекс", "Zhiloy kompleks"),
        ("КП", "KP", "Коттеджный посёлок", "Kottedzhnyy poselok"),
        (
            "СНТ",
            "SNT",
            "Садоводческое некоммерческое товарищество",
            "Sadovodcheskoye nekommercheskoye tovarishchestvo",
        ),
        (
            "ГСК",
            "GSK",
            "Гаражно-строительный кооператив",
            "Garazhno-stroitelnyy kooperativ",
        ),
        (
            "Ж/д вокзал",
            "Zh/d vokzal",
            "Железнодорожный вокзал",
            "Zheleznodorozhnyy vokzal",
        ),
        (
            "Ж.д. вокзал",
            "Zhd vokzal",
            "Железнодорожный вокзал",
            "Zheleznodorozhnyy vokzal",
        ),
        ("Ст. м.", "St. m.", "Станция метро", "Stantsiya metro"),
        ("Ст.м.", "St m", "Станция метро", "Stantsiya metro"),
        ("Ост.", "Ost.", "Остановка", "Ostanovka"),
        (
            "АЗС",
            "AZS",
            "Автозаправочная станция",
            "Avtozapravochnaya stantsiya",
        ),
        ("Пав.", "Pav.", "Павильон", "Pavilon"),
        ("Оз.", "Oz.", "Озеро", "Ozero"),
        ("Д/с", "D/s", "Детский сад", "Detskiy sad"),
        ("ДК", "DK", "Дом культуры", "Dom kultury"),
        ("ДК", "DK", "Дворец культуры", "Dvorets kultury"),
        ("П/о", "P/o", "Почтовое отделение", "Pochtovoye otdeleniye"),
    ] {
        let [short, full] = [short, full].map(|p| format!("{p} Мир, ул. Ленина 5"));
        let latin = [latin_short, latin_full].map(|p| format!("{p} Mir, ul. Lenina 5"));
        for (one, other) in [
            (&short, &full),
            (&short, &latin[1]),
            (&latin[0], &full),
            (&latin[0], &latin[1]),
            (&short, &latin[0]),
        ] {
            assert_match("ru", &[one, other]);
        }
    }
    assert_match("ru", &["TC Mega", "ТЦ Мега", "Торговый центр Мега"]);
    assert_match("ru", &["Business Center Mir", "БЦ Мир"]);
    // Without the dots of `ё`.
    assert_match("ru", &["КП Мир", "Коттеджный поселок Мир"]);
}

#[test]
fn ukrainian_place_names() {
    for (short, full) in [
        ("ТЦ", "Торговий центр"),
        ("ТРЦ", "Торгово-розважальний центр"),
        ("БЦ", "Бізнес-центр"),
        ("ЖК", "Житловий комплекс"),
        ("Ж/М", "Житловий масив"),
        ("Ст. м.", "Станція метро"),
        ("Ст.м.", "Станція метро"),
        ("Зуп.", "Зупинка"),
        ("АЗС", "Автозаправна станція"),
        ("Маг.", "Магазин"),
        ("М-н", "Магазин"),
        ("М-н", "Мікрорайон"),
        ("ЗОШ", "Загальноосвітня школа"),
        ("ДНЗ", "Дошкільний навчальний заклад"),
        ("С/р", "Сільська рада"),
        ("Ур.", "Урочище"),
    ] {
        let [short, full] = [short, full].map(|p| format!("{p} Київ, вул. Шевченка 5"));
        assert_match("uk", &[&short, &full]);
        // In both Latin spellings, with the street word in the same one.
        for (from, to) in [(&short, &full), (&full, &short)] {
            let latin = addrs_translit::transliterate_both(to, Some("uk"), None);
            let latin = latin.expect("has Cyrillic");
            let usual = latin.usual.without_marks.unwrap_or(latin.usual.text);
            let national = latin.other.expect("has a national spelling").text;
            assert_match("uk", &[from, &usual]);
            assert_match("uk", &[from, &national]);
        }
    }
    assert_match("uk", &["TC Київ", "ТЦ Київ", "Торговий центр Київ"]);
}

/// `этаж` has a letter that Ukrainian lacks, so the generic table reads the
/// whole text, and writes the Ukrainian full form otherwise than its Latin
/// entry. The short forms match because they are kept as typed too.
#[test]
fn russian_text_read_as_ukrainian() {
    for (cyrillic, latin) in [
        ("ТРЦ Дафи, 2 этаж", "TRTs Dafi, 2 etazh"),
        ("ЖК Мир, 2 этаж", "ZhK Mir, 2 etazh"),
        ("ст. м. Мир, 2 этаж", "st. m. Mir, 2 etazh"),
        ("Спорткомплекс Мир, 2 этаж", "Sportkompleks Mir, 2 etazh"),
    ] {
        assert_match("uk", &[cyrillic, latin]);
    }
    // Known limit: only the first combination has `248Е` joined, and that one
    // has the full form.
    assert!(!share(
        "uk",
        "ТЦ Экватор, 248Е, 2 этаж",
        "TTs Ekvator, 248E, 2 etazh"
    ));
}

#[test]
fn cyrillic_short_forms_that_may_be_literal() {
    for (language, address, as_typed) in [
        ("ru", "ТК Вега", "тк вега"),
        ("ru", "МЦ Вега", "мц вега"),
        ("ru", "Сто Ручьёв", "сто ручьёв"),
        ("ru", "Зелёный Дол", "зелёный дол"),
        ("ru", "Оз Молл", "оз молл"),
        ("uk", "ТРК Вега", "трк вега"),
        ("uk", "М-н Пробка", "м н пробка"),
    ] {
        assert_all_give(language, &[address], as_typed);
    }
    // Letters with too many meanings: `ст.` is a stanitsa, a building, an
    // allotment or a station, `м.` is mostly an initial.
    for (language, address, expected) in [
        ("ru", "ст. Калистово", "ст калистово"),
        ("ru", "ул. М. Горького", "улица м горького"),
        ("ru", "ГК Вега", "гк вега"),
        ("ru", "Адм. Лобова", "адм лобова"),
        ("uk", "ст. Лиманська", "ст лиманська"),
    ] {
        let given = variants(language, address);
        let is_cyrillic = |v: &&String| v.contains(|c| ('а'..='я').contains(&c));
        let cyrillic: Vec<_> = given.iter().filter(is_cyrillic).collect();
        assert_eq!(cyrillic, [expected], "{address}");
    }
}

#[test]
fn german_places() {
    for (short, full) in [
        ("Frankfurt a.M.", "Frankfurt am Main"),
        ("Frankfurt a. M", "Frankfurt am Main"),
        ("Frankfurt/M.", "Frankfurt am Main"),
        ("Frankfurt/Main", "Frankfurt am Main"),
        ("Frankfurt (Main)", "Frankfurt am Main"),
        ("FFM", "Frankfurt am Main"),
        ("Frankfurt/Oder", "Frankfurt an der Oder"),
        ("Frankfurt (Oder)", "Frankfurt an der Oder"),
        ("Frankfurt (Oder)", "Frankfurt/O."),
        ("Halle (Saale)", "Halle/S."),
        ("Prien a. Chiemsee", "Prien am Chiemsee"),
        ("Prien a.Chiemsee", "Prien a Chiemsee"),
        ("Horb a.N.", "Horb am Neckar"),
        // Not in the dictionary: `a.` is "am".
        ("Murnau a. Staffelsee", "Murnau am Staffelsee"),
        ("Bad Homburg v.d.H.", "Bad Homburg vor der Höhe"),
        ("Bad Homburg v. d. Höhe", "Bad Homburg vor der Höhe"),
        ("Bad Homburg v d H", "Bad Homburg vor der Höhe"),
        ("Bad Homburg v d H", "Bad Homburg v.d.H."),
        ("Rothenburg o.d.T.", "Rothenburg ob der Tauber"),
        ("Rothenburg o d T", "Rothenburg ob der Tauber"),
        ("Affoltern a.A.", "Affoltern am Albis"),
        ("Affoltern a A", "Affoltern a.A."),
        ("Freiburg i.Br.", "Freiburg im Breisgau"),
        ("Neumarkt i.d.OPf.", "Neumarkt in der Oberpfalz"),
        ("Neumarkt i d OPf", "Neumarkt in der Oberpfalz"),
        ("Weilheim i. OB", "Weilheim in Oberbayern"),
        ("Michelau i. Ofr.", "Michelau in Oberfranken"),
        ("Neustadt i. Sa.", "Neustadt in Sachsen"),
        ("Schwarzenberg/Erzgeb.", "Schwarzenberg/Erzgebirge"),
        ("Weißwasser/O.L.", "Weißwasser/Oberlausitz"),
        ("Gronau (Westf.)", "Gronau (Westfalen)"),
        ("Königstein/Sächs. Schw.", "Königstein/Sächsische Schweiz"),
        ("Hann. Münden", "Hannoversch Münden"),
        ("Hann. Münden", "Hann Münden"),
        ("Hess. Oldendorf", "Hessisch Oldendorf"),
        ("Herborn/Hess.", "Herborn/Hessen"),
        ("Schw. Gmünd", "Schwäbisch Gmünd"),
        ("Schwäb. Gmünd", "Schwäbisch Gmünd"),
        ("Lahr/Schw.", "Lahr/Schwarzwald"),
        ("Lutherstadt Wittenberg", "Wittenberg"),
        ("Klagenfurt", "Klagenfurt am Wörthersee"),
        ("NRW", "Nordrhein-Westfalen"),
        ("BaWü", "Baden-Württemberg"),
    ] {
        assert_match("de", &[short, full]);
        let [short, full] = [short, full].map(|p| format!("Hauptstr. 5, {p}"));
        assert_match("de", &[&short, &full]);
    }
    // `burgenländ` is no word.
    for address in ["Burgenland", "Bgld."] {
        assert_eq!(variants("de", address), ["burgenland"]);
    }
    assert_no_words("de", "Schw. Gmünd", &["schweiz"]);
}

/// The codes of the Swiss cantons are other words and names too.
#[test]
fn swiss_cantons() {
    for (short, full) in [
        ("Wil SG", "Wil (Sankt Gallen)"),
        ("Wil SG", "Wil (St. Gallen)"),
        ("Wetzikon ZH", "Wetzikon (Zürich)"),
        ("Reinach AG", "Reinach Aargau"),
        ("Hergiswil NW", "Hergiswil (Nidwalden)"),
        ("Romont FR", "Romont (Freiburg)"),
    ] {
        assert_match("de", &[short, full]);
    }
    for (address, expected) in [
        ("Siemens AG", "siemens ag"),
        ("Fr. Müller", "frau müller"),
        ("Romont FR", "romont fr"),
        ("Hergiswil NW", "hergiswil nw"),
        ("Gr. Burgstr. 5", "große burgstraße 5"),
    ] {
        assert_all_give("de", &[address], expected);
    }
}

/// Short forms with a period that are surnames without it, and letters that are
/// more often something else.
#[test]
fn german_words_that_are_no_places() {
    for (address, words) in [
        ("Autohaus Hess", &["hessen", "hessisch"][..]),
        ("Metzgerei Bayer", &["bayerisch", "bayerische"]),
        ("Sandra Hann", &["hannoversch"]),
        ("Musikhaus Holst", &["holstein"]),
        // "Hinterhaus".
        ("Littstr. 7 HH", &["hamburg"]),
        // On the Rhine, the Rigi or the Rübenberge.
        ("Neustadt a.R.", &["rhein"]),
    ] {
        assert_no_words("de", address, words);
    }
    // The letter of a house number is not "am".
    assert_no_words("de", "Hauptstr. 5 a", &["am"]);
    // As typed too: also initials.
    assert_all_give("de", &["A.M. Umzüge"], "a m umzüge");
}

#[test]
fn care_of() {
    assert_match(
        "en",
        &[
            "c/o Smith",
            "C/O Smith",
            "c / o Smith",
            "℅ Smith",
            "care of Smith",
        ],
    );
    // As typed too.
    assert_match("en", &["c/o Smith", "C O Smith"]);
    assert_no_words("en", "c/o Smith", &["center", "office"]);
}
