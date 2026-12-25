use std::fmt::Write as _;

use proptest::prelude::*;

use super::*;
use crate::table::tests::test_table;

/// Arbitrary text, and text of the scripts that matter here.
pub(crate) fn any_text() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        "[a-zà-ÿа-яЁёЄєЇї\u{370}-\u{3FF}\u{1F00}-\u{1FFF}\u{3040}-\u{30FF}\u{FF61}-\u{FF9F}\u{4E00}-\u{4E40}\u{AC00}-\u{AC40}\u{900}-\u{97F}\u{10D0}-\u{10FF}\u{300}-\u{345}0-9½ ,.·’-]{0,40}",
    ]
}

/// The data in `testdata/translit/samples.tsv`: script, language, text.
fn samples() -> impl Iterator<Item = (Script, &'static str, &'static str)> {
    include_str!("../../../testdata/translit/samples.tsv")
        .lines()
        .filter(|line| !line.starts_with('#') && !line.starts_with("id\t"))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            (
                fields[1].parse().expect("is a script"),
                fields[2],
                fields[3],
            )
        })
}

/// Everything public can be shared between threads.
#[test]
fn everything_public_is_send_and_sync() {
    const fn check<T: Send + Sync>() {}
    const {
        check::<Transform>();
        check::<TransformKind>();
        check::<Script>();
        check::<Table>();
    };
}

#[test]
fn constants_are_in_order_and_consistent() {
    assert!(CYRILLIC_LANGUAGES.is_sorted_by(|a, b| a < b));
    assert!(DEVANAGARI_LANGUAGES.is_sorted_by(|a, b| a < b));
    for language in ["hi", "mr", "ne", "sa"] {
        assert!(DEVANAGARI_LANGUAGES.contains(&language), "{language}");
    }
    for (language, table) in CYRILLIC_TABLES {
        assert!(CYRILLIC_LANGUAGES.contains(language), "{language}");
        assert!(find_table(table).is_some(), "{table}");
    }
    assert!(find_table(CYRILLIC_GENERIC).is_some());
    for (country, language) in CYRILLIC_COUNTRIES {
        let has_table = find(CYRILLIC_TABLES, language).is_some();
        assert!(has_table || *language == "ru", "{country}");
    }
}

/// No route uses it. It goes in #133.
#[test]
fn icu4x_can_still_run() {
    let icu4x = Transform(Runs::Icu4x("und-Latn-t-und-deva"));
    assert_eq!(icu4x.kind(), TransformKind::Icu4x);
    let form = transliterate_with("पुणे 5", |_| Some(icu4x));
    assert_eq!(form.as_deref(), Some("puṇē 5"));
    for script in Script::ALL {
        let kind = route(script, None, None).map(|transform| transform.kind());
        assert_ne!(kind, Some(TransformKind::Icu4x), "{script}");
    }
}

fn cyrillic(language: Option<&str>, country: Option<&str>) -> &'static str {
    let transform = route(Script::Cyrillic, language, country).expect("always has a route");
    assert_eq!(transform.kind(), TransformKind::Table);
    transform.name()
}

#[test]
fn cyrillic_routes() {
    let bgn = |language: &str| find(CYRILLIC_TABLES, language).unwrap_or(CYRILLIC_GENERIC);
    // The language's own, whatever the country.
    for language in ["be", "bg", "kk", "ky", "mk", "mn", "ru", "sr", "uk"] {
        for country in [None, Some("RU"), Some("KZ"), Some("US")] {
            assert_eq!(cyrillic(Some(language), country), bgn(language));
        }
    }
    assert_eq!(cyrillic(Some("ru-RU"), None), bgn("ru"));
    assert_eq!(cyrillic(Some("SR_Cyrl"), None), bgn("sr"));
    assert_eq!(cyrillic(Some("sr-Latn"), None), bgn("sr"));
    // Another language written in Cyrillic, whatever the country.
    for language in ["tt", "tt-RU", "ba", "uz-Cyrl", "uz-Cyrl-UZ"] {
        for country in [None, Some("RU"), Some("UA")] {
            assert_eq!(cyrillic(Some(language), country), CYRILLIC_GENERIC);
        }
    }
    // No language, or one not written in Cyrillic.
    for language in [
        None,
        Some(""),
        Some("und"),
        Some("en"),
        Some("uz"),
        Some("de-DE"),
    ] {
        for (country, expected) in [
            ("RU", bgn("ru")),
            ("ua", bgn("uk")),
            ("BG", bgn("bg")),
            ("RS", bgn("sr")),
            ("MK", bgn("mk")),
            ("MN", bgn("mn")),
            ("KZ", CYRILLIC_GENERIC),
            ("BY", CYRILLIC_GENERIC),
            ("KG", CYRILLIC_GENERIC),
            ("US", CYRILLIC_GENERIC),
        ] {
            assert_eq!(
                cyrillic(language, Some(country)),
                expected,
                "{language:?} {country}"
            );
        }
        assert_eq!(cyrillic(language, None), CYRILLIC_GENERIC);
    }
    // The region of the tag stands in for a country that is not given.
    assert_eq!(cyrillic(Some("en-RU"), None), bgn("ru"));
    assert_eq!(cyrillic(Some("en-RU"), Some("UA")), bgn("uk"));
}

#[test]
fn devanagari_routes() {
    let reading = |language, country| Place::new(language, country).devanagari_reading();
    let (common, nepali) = (Some(Reading::Common), Some(Reading::Nepali));
    for country in [None, Some("IN"), Some("NP"), Some("US")] {
        // The language's own, whatever the country.
        for language in ["ne", "ne-NP", "NE_Deva"] {
            assert_eq!(reading(Some(language), country), nepali, "{language}");
        }
        for language in ["hi", "hi-IN", "mai", "bho", "sd-Deva"] {
            assert_eq!(reading(Some(language), country), common, "{language}");
        }
        assert_eq!(reading(Some("mr"), country), Some(Reading::Marathi));
        assert_eq!(reading(Some("mr-IN"), country), Some(Reading::Marathi));
        assert_eq!(reading(Some("sa"), country), None);
        assert_eq!(reading(Some("sa-IN"), country), None);
    }
    // No language, or one not written in Devanagari.
    for language in [None, Some(""), Some("und"), Some("en"), Some("sd")] {
        assert_eq!(reading(language, Some("np")), nepali, "{language:?}");
        for country in [None, Some("IN"), Some("US")] {
            assert_eq!(reading(language, country), common, "{language:?}");
        }
    }
    // The region of the tag stands in for a country that is not given.
    assert_eq!(reading(Some("en-NP"), None), nepali);
    assert_eq!(reading(Some("en-NP"), Some("IN")), common);

    for (language, country, name) in [("ne", None, "saharī"), ("hi", Some("NP"), "sahrī")] {
        let form = transliterate("सहरी", Some(language), country);
        assert_eq!(form.as_deref(), Some(name));
    }
    for language in ["hi", "ne", "sa"] {
        let transform = route(Script::Devanagari, Some(language), None).expect("has a route");
        assert_eq!(transform.kind(), TransformKind::Table);
        assert_eq!(transform.name(), "devanagari");
    }
}

#[test]
fn chinese_or_not() {
    let is_chinese = |language, country| Place::new(language, country).is_chinese();
    for (language, country) in [
        (Some("zh"), None),
        (Some("zh-Hans"), None),
        (Some("zh-Hant"), None),
        (Some("zh-Hant-TW"), None),
        (Some("ZH_cn"), None),
        (Some("zh"), Some("JP")),
        (None, Some("CN")),
        (None, Some("tw")),
        (Some("en"), Some("CN")),
        (Some("en-CN"), None),
        (Some("und"), Some("TW")),
    ] {
        assert!(is_chinese(language, country), "{language:?} {country:?}");
    }
    for (language, country) in [
        (None, None),
        (Some("en"), None),
        (Some("en"), Some("JP")),
        (Some("ja"), None),
        (Some("ja"), Some("CN")),
        (Some("ko"), Some("CN")),
        (Some("yue"), Some("CN")),
        (Some("zh-yue"), None),
        (Some("yue-Hans-CN"), None),
        (Some("zh"), Some("HK")),
        (Some("zh"), Some("MO")),
        (Some("zh-HK"), None),
        (Some("zh-Hant-MO"), None),
        (Some("zh-HK"), Some("CN")),
        (Some("zh-CN"), Some("HK")),
        (None, Some("HK")),
        (Some("en"), Some("MO")),
    ] {
        assert!(!is_chinese(language, country), "{language:?} {country:?}");
    }
}

#[test]
fn han_gets_pinyin_only_if_it_is_chinese() {
    let transform = route(Script::Han, Some("zh"), Some("CN")).expect("has a route");
    assert_eq!(transform.kind(), TransformKind::Table);
    assert_eq!(transform.name(), "han");
    for (language, country) in [
        (Some("zh"), None),
        (None, Some("TW")),
        (Some("en"), Some("CN")),
    ] {
        let form = transliterate("北京市", language, country);
        assert_eq!(
            form.as_deref(),
            Some("běi jīng shì"),
            "{language:?} {country:?}"
        );
    }
    for (language, country) in [
        (None, None),
        (Some("ja"), None),
        (Some("ja"), Some("JP")),
        (Some("ko"), Some("KR")),
        (Some("yue"), Some("CN")),
        (Some("zh-HK"), None),
        (Some("zh"), Some("MO")),
    ] {
        assert!(route(Script::Han, language, country).is_none());
        assert_eq!(transliterate("北京市", language, country), None);
    }
    // With kana it is Japanese, whatever the caller says.
    assert_eq!(transliterate("東京タワー", Some("zh"), Some("CN")), None);
}

/// Until #20.
#[test]
fn hangul_has_no_route_yet() {
    assert!(route(Script::Hangul, Some("ko"), Some("KR")).is_none());
    assert_eq!(transliterate("종로", Some("ko"), None), None);
}

#[test]
fn scripts_without_a_route() {
    for script in [
        Script::Arabic,
        Script::Hebrew,
        Script::Thai,
        Script::Lao,
        Script::Khmer,
        Script::Myanmar,
    ] {
        assert!(route(script, None, None).is_none(), "{script}");
    }
}

#[test]
fn routes_and_forms_of_the_samples() {
    let mut out = String::new();
    for (script, language, text) in samples() {
        let route = route(script, Some(language), None);
        let route = route.map_or("none".to_owned(), |route| format!("{route:?}"));
        let form = transliterate(text, Some(language), None);
        let form = form.unwrap_or("none".to_owned());
        writeln!(out, "{script} {language} {text} | {route} | {form}").expect("writes");
    }
    insta::assert_snapshot!(out);
}

#[test]
fn whole_texts() {
    let ru = |text: &str| transliterate(text, Some("ru"), None);
    // Latin passes through.
    assert_eq!(
        ru("Hotel Москва, Moscow").as_deref(),
        Some("Hotel Moskva, Moscow")
    );
    assert_eq!(
        ru("Café Москва 12½, № 5").as_deref(),
        Some("Café Moskva 12½, № 5")
    );
    // Several scripts with a route.
    assert_eq!(ru("Москва Αθήνα").as_deref(), Some("Moskva Athí\u{331}na"));
    // Nothing to transliterate.
    for text in ["", " ", "Main St 5", "Große Straße 5½", "12-3, №"] {
        assert_eq!(ru(text), None, "{text:?}");
    }
    // Nothing is left of it.
    let nothing = Transform(Runs::Rules {
        name: "nothing",
        apply: |_, _| {},
    });
    assert_eq!(transliterate_with("ь", |_| Some(nothing)), None);
    // A script without a route, first or last, in `Script` or not.
    for text in [
        "ул. Руставели, თბილისი",
        "თბილისი, ул. Руставели",
        "Москва القاهرة",
        "Москва, 서울",
        "Rustaveli 5, თბილისი",
    ] {
        assert_eq!(ru(text), None, "{text:?}");
    }
    let ja = |text: &str| transliterate(text, Some("ja"), None);
    assert_eq!(ja("新宿区ギンザビル"), None);
    assert_eq!(ja("きょうと").as_deref(), Some("kyōto"));
    assert_eq!(ja("ｷﾞﾝｻﾞﾋﾞﾙ").as_deref(), Some("ginzabiru"));
    assert_eq!(ja("ギンザ 12½").as_deref(), Some("ginza 12½"));
}

#[test]
fn without_the_marks_that_were_added() {
    let both = |text: &str, language| {
        let latin = transliterate_both(text, Some(language), None).expect("has a form");
        assert_eq!(
            Some(&latin.text),
            transliterate(text, Some(language), None).as_ref()
        );
        (latin.text, latin.without_marks)
    };
    for (text, language, marked, unmarked) in [
        ("пл. Большая", "ru", "pl. Bolʹshaya", Some("pl. Bolshaya")),
        ("подъезд 2", "ru", "podʺyezd 2", Some("podyezd 2")),
        ("Советская", "ru", "Sovet·skaya", Some("Sovetskaya")),
        ("Братська", "uk", "Brat·sʹka", Some("Bratska")),
        ("Синьо", "bg", "Sin’o", Some("Sino")),
        ("しんいち", "ja", "shin’ichi", Some("shinichi")),
        // Accents are not such marks.
        ("きょうと", "ja", "kyōto", None),
        ("Москва", "ru", "Moskva", None),
        // What the text itself has stays.
        ("O'Connell, Москва", "ru", "O'Connell, Moskva", None),
        ("O’Connell, Москва", "ru", "O’Connell, Moskva", None),
        (
            "O’Connell, Paral·lel 5ʹ 3ʺ, Большая",
            "ru",
            "O’Connell, Paral·lel 5ʹ 3ʺ, Bolʹshaya",
            Some("O’Connell, Paral·lel 5ʹ 3ʺ, Bolshaya"),
        ),
        // U+0374 and U+0387 are these marks in NFC.
        (
            "5\u{374}\u{387} Казань",
            "ru",
            "5ʹ· Kazanʹ",
            Some("5ʹ· Kazan"),
        ),
        // Characters that look like the marks do not get in the way.
        (
            "O’Connell ”, Казань",
            "ru",
            "O’Connell ”, Kazanʹ",
            Some("O’Connell ”, Kazan"),
        ),
        // Nor do private-use characters, which stand in for the text's marks.
        (
            "’\u{E000}\u{E002}, Казань",
            "ru",
            "’\u{E000}\u{E002}, Kazanʹ",
            Some("’\u{E000}\u{E002}, Kazan"),
        ),
        // Transforms that change a mark of the text: it stays as typed.
        ("Кам’янець", "uk", "Kamʺyanetsʹ", Some("Kam’yanets")),
        ("Сім’я", "uk", "Simʺya", Some("Sim’ya")),
        ("Кам'янець", "uk", "Kam'yanetsʹ", Some("Kam'yanets")),
        ("Камʼянець", "uk", "Kamʼyanetsʹ", Some("Kamʼyanets")),
        (
            "Кам’янець, “Дружба”",
            "uk",
            "Kamʺyanetsʹ, “Druzhba”",
            Some("Kam’yanets, “Druzhba”"),
        ),
        ("Сям’я", "be", "Syamʺya", Some("Syam’ya")),
        // A Greek semicolon is a mark of the text, which stays.
        ("Αθήνα· 5", "el", "Athí\u{331}na· 5", None),
        // Both kinds next to each other.
        ("Синьо’", "bg", "Sin’o’", Some("Sino’")),
        // Nothing would be left.
        ("ь", "ru", "ʹ", None),
    ] {
        assert_eq!(
            both(text, language),
            (marked.to_owned(), unmarked.map(str::to_owned)),
            "{text}"
        );
    }
    assert_eq!(transliterate_both("Main’s St", Some("ru"), None), None);
}

/// A text with every private-use character has no room for stand-ins. Its own
/// marks go then too, but it still has a form.
#[test]
fn without_marks_if_nothing_can_stand_in() {
    let private: String = ('\u{E000}'..='\u{F8FF}').collect();
    let text = format!("O’Connell {private}, Казань");
    let latin = transliterate_both(&text, Some("ru"), None).expect("has a form");
    let expected = format!("OConnell {private}, Kazan");
    assert_eq!(latin.without_marks, Some(expected));
}

proptest! {
    /// There is a form without marks whenever some were added, and it has
    /// exactly those of the text.
    #[test]
    fn the_marks_that_stay_are_those_of_the_text(
        pieces in prop::collection::vec(
            prop_oneof![
                3 => prop::sample::select(vec![
                    "ь", "ъ", "е", "м", "я", "т", "с", "й", "ы", "а", "σ", "α", "し", "ん", "い",
                ]),
                2 => prop::sample::select(vec![
                    "’", "ʹ", "ʺ", "·", "\u{374}", "\u{387}", "'", "”", "ˀ", "\u{E000}", " ", "O", "5",
                ]),
            ],
            0..12,
        ),
        language in prop::sample::select(vec!["be", "bg", "kk", "mn", "ru", "uk", "tt", "ja"]),
    ) {
        let text = to_nfc(pieces.concat());
        if let Some(latin) = transliterate_both(&text, Some(language), None) {
            let count = |text: &str, mark: char| text.matches(mark).count();
            let is_added = MARKS.iter().any(|&m| count(&latin.text, m) > count(&text, m));
            match latin.without_marks {
                Some(unmarked) => {
                    prop_assert!(is_added);
                    for mark in MARKS {
                        prop_assert_eq!(count(&unmarked, mark), count(&text, mark));
                    }
                }
                None => prop_assert!(!is_added || latin.text.replace(MARKS, "").trim().is_empty()),
            }
        }
    }
}

/// A letter that no rule covers would leave the text half transliterated.
#[test]
fn a_letter_left_over_means_no_form() {
    for (text, language) in [
        ("アィヌㇷ゚", "ja"),
        ("ゝや", "ja"),
        ("Йӹлме", "ru"),
        ("этаж ӹ", "uk"),
    ] {
        assert_eq!(transliterate(text, Some(language), None), None, "{text}");
    }
    // Our own tables too: this one has no `ж`.
    let table = Transform(Runs::Table(test_table()));
    let run = |text: &str| transliterate_with(text, |_| Some(table));
    assert_eq!(run("сад").as_deref(), Some("sad"));
    assert_eq!(run("сад ж"), None);
    // Marks, digits and punctuation of any script do not count, nor do
    // letters that belong to no script, like the prime for `ь`.
    assert_eq!(
        run("сад\u{483} ५ ・、").as_deref(),
        Some("sad\u{483} ५ ・、")
    );
    let ru = transliterate("Казань", Some("ru"), None);
    assert_eq!(ru.as_deref(), Some("Kazanʹ"));
}

/// Written apart from the code it checks.
fn letters_outside_latin(text: &str) -> String {
    use icu_properties::CodePointMapData;
    use icu_properties::props::{GeneralCategory, GeneralCategoryGroup, Script};
    let is_foreign = |c: &char| {
        GeneralCategoryGroup::Letter.contains(CodePointMapData::<GeneralCategory>::new().get(*c))
            && !matches!(
                CodePointMapData::<Script>::new().get(*c),
                Script::Latin | Script::Common | Script::Inherited
            )
    };
    text.chars().filter(is_foreign).collect()
}

/// Han next to kana is never Chinese, although Han has a route.
#[test]
fn han_with_kana_has_no_form() {
    let to_x = Transform(Runs::Rules {
        name: "x",
        apply: |_, out| out.push('x'),
    });
    let run = |text: &str| transliterate_with(text, |_| Some(to_x));
    assert_eq!(run("長安").as_deref(), Some("x"));
    assert_eq!(run("ギンザ").as_deref(), Some("x"));
    assert_eq!(run("長安ギンザ"), None);
    assert_eq!(run("ギンザ, Main St, 長安"), None);
}

#[test]
fn a_table_runs_through_the_same_code() {
    let run = |text: &str| {
        transliterate_with(text, |script| {
            let has_table = matches!(script, Script::Cyrillic | Script::Kana);
            has_table.then_some(Transform(Runs::Table(test_table())))
        })
    };
    assert_eq!(run("Hotel Ере, 5").as_deref(), Some("Hotel Yere, 5"));
    // The conditions see past the end of the run: no start of a word here.
    assert_eq!(run("xере").as_deref(), Some("xere"));
    assert_eq!(run("ｷﾞﾝｻﾞﾋﾞﾙ").as_deref(), Some("ginzabiru"));
    assert_eq!(run("тата Αθήνα"), None);
}

/// Letter by letter, except for one rule across syllables: `ㅇ` before `ㄹ`
/// makes it an n. Enough for the interface, and nothing more (#20).
fn hangul(run: &RunText<'_>, out: &mut String) {
    const FIRST: [&str; 19] = [
        "g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t",
        "p", "h",
    ];
    const VOWELS: [&str; 21] = [
        "a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo",
        "we", "wi", "yu", "eu", "ui", "i",
    ];
    const RIEUL: usize = 5;
    const IEUNG_LAST: usize = 21;
    let parts = |c: char| {
        let index = u32::from(c).checked_sub(0xAC00).filter(|&i| i < 11172)? as usize;
        Some((index / 588, index % 588 / 28, index % 28))
    };
    let mut previous = run.before.chars().next_back();
    let mut chars = run.text.chars().peekable();
    while let Some(c) = chars.next() {
        let Some((first, vowel, last)) = parts(c) else {
            out.push(c);
            previous = Some(c);
            continue;
        };
        let after_ng = previous.and_then(parts).is_some_and(|p| p.2 == IEUNG_LAST);
        out.push_str(if first == RIEUL && after_ng {
            "n"
        } else {
            FIRST[first]
        });
        out.push_str(VOWELS[vowel]);
        let next = chars.peek().copied().or(run.after.chars().next());
        match last {
            0 => {}
            // A last `ㄱ` is nasal before `ㄹ`, `ㅁ` and `ㄴ`.
            1 if matches!(next.and_then(parts), Some((2 | RIEUL | 6, _, _))) => out.push_str("ng"),
            1 => out.push('k'),
            IEUNG_LAST => out.push_str("ng"),
            _ => out.push('?'),
        }
        previous = Some(c);
    }
}

/// What a Rust function makes of a syllable can depend on the next one.
#[test]
fn rules_in_rust_see_the_next_syllable() {
    let rules = Transform(Runs::Rules {
        name: "hangul-test",
        apply: hangul,
    });
    assert_eq!(rules.kind(), TransformKind::Rules);
    let run =
        |text: &str| transliterate_with(text, |script| (script == Script::Hangul).then_some(rules));
    assert_eq!(run("종로").as_deref(), Some("jongno"));
    assert_eq!(run("종 로").as_deref(), Some("jong ro"));
    // The next syllable changes the last letter of this one.
    assert_eq!(run("국").as_deref(), Some("guk"));
    assert_eq!(run("국무").as_deref(), Some("gungmu"));
    // Decomposed, and split into runs.
    let nfd = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd();
    assert_eq!(run(&nfd.normalize("종로")).as_deref(), Some("jongno"));
    assert_eq!(
        run("Seoul 종로 5 Tower").as_deref(),
        Some("Seoul jongno 5 Tower")
    );
    assert_eq!(run("종로 Москва"), None);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn any_text_is_nfc_and_changed_or_none(
        text in any_text(),
        language in proptest::option::of("[a-zA-Z]{0,3}([-_][A-Za-z]{1,4}){0,2}"),
        country in proptest::option::of("[A-Za-z]{0,3}"),
    ) {
        let nfc = ComposingNormalizerBorrowed::new_nfc();
        let form = |text: &str| transliterate(text, language.as_deref(), country.as_deref());
        let expected = form(&text);
        if let Some(form) = &expected {
            prop_assert!(nfc.is_normalized(form));
            prop_assert!(!form.trim().is_empty());
            prop_assert_eq!(letters_outside_latin(form), "");
            prop_assert_ne!(form.as_str(), &*nfc.normalize(&text));
        }
        let nfd = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd();
        prop_assert_eq!(form(&nfd.normalize(&text)), expected);
    }

    #[test]
    fn latin_text_has_no_form(text in "[a-zA-Zà-ÿ0-9½№ ,./()-]{0,40}") {
        prop_assert_eq!(transliterate(&text, Some("ru"), Some("RU")), None);
    }
}
