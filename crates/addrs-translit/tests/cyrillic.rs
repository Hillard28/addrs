//! The Cyrillic tables against ICU4X, their reference, and what they add. The
//! differences are listed in the decision log, "Cyrillic tables: one generic
//! table that covers every letter; differences from ICU4X".

mod common;

use std::fmt::Write as _;

use addrs_translit::{
    Script, Transform, TransformKind, Transliterator, route, transliterate, transliterate_both,
};
use icu_normalizer::ComposingNormalizerBorrowed;
use proptest::prelude::*;

/// Each language whose rules ICU4X has, its table, and its alphabet.
#[rustfmt::skip]
const LANGUAGES: [(&str, &str, &str); 9] = [
    ("be", "cyrillic-be", "абвгґдеёжзійклмнопрстуўфхцчшыьэюя"),
    ("bg", "cyrillic-bg", "абвгдежзийклмнопрстуфхцчшщъьюяѣѫ"),
    ("kk", "cyrillic-kk", "аәбвгғдеёжзийкқлмнңоөпрстуұүфхһцчшщъыіьэюя"),
    ("ky", "cyrillic-ky", "абвгдеёжзийклмнңоөпрстуүфхцчшщъыьэюя"),
    ("mk", "cyrillic-mk", "абвгдѓежзѕијклљмнњопрстќуфхцчџш"),
    ("mn", "cyrillic-mn", "абвгдеёжзийклмноөпрстуүфхцчшщъыьэюя"),
    ("ru", "cyrillic", "абвгдеёжзийклмнопрстуфхцчшщъыьэюя"),
    ("sr", "cyrillic-sr", "абвгдђежзијклљмнњопрстћуфхцчџш"),
    ("uk", "cyrillic-uk", "абвгґдеєжзиіїйклмнопрстуфхцчшщьюя"),
];

fn table(language: &str) -> Transform {
    let table = route(Script::Cyrillic, Some(language), None).expect("has a route");
    assert_eq!(table.kind(), TransformKind::Table);
    table
}

fn icu4x(language: &str) -> Transliterator {
    Transliterator::new(&format!("{language}-Latn-t-{language}-m0-bgn")).expect("builds")
}

fn nfc(text: &str) -> String {
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    nfc.normalize(text).into_owned()
}

/// What ICU4X makes of a text in NFC, with its two rules that never apply put
/// right: `й` is y in Bulgarian, Kazakh and Kyrgyz, and a mute `ъ` at the end
/// of a Bulgarian word is dropped.
fn reference(language: &str, icu4x: &Transliterator, text: &str) -> String {
    let mut latin = nfc(&icu4x.transliterate(text));
    if matches!(language, "bg" | "kk" | "ky") {
        for (left, y) in [("ī\u{306}", "y"), ("Ī\u{306}", "Y"), ("ĭ", "y"), ("Ĭ", "Y")] {
            latin = latin.replace(left, y);
        }
    }
    if language == "bg" {
        // `ъ` and `ѫ` are ŭ, and nothing else is.
        let chars: Vec<char> = text.chars().collect();
        let mut is_mute = (0..chars.len())
            .filter(|&at| matches!(chars[at], 'ъ' | 'Ъ' | 'ѫ' | 'Ѫ'))
            .map(|at| {
                matches!(chars[at], 'ъ' | 'Ъ')
                    && at
                        .checked_sub(1)
                        .is_some_and(|at| chars[at].is_alphabetic())
                    && !chars
                        .get(at + 1)
                        .is_some_and(|&c| c.is_alphanumeric() || c == '\u{301}')
            })
            .collect::<Vec<_>>()
            .into_iter();
        latin.retain(|c| !matches!(c, 'ŭ' | 'Ŭ') || !is_mute.next().expect("one for each"));
    }
    nfc(&latin)
}

/// ICU4X reads Russian in two passes, so its rules for the letter after one
/// of `е ё ы э` can see what that has become, and ours see the text.
fn is_read_in_two_passes(language: &str, text: &str) -> bool {
    let is_changed = |c: &char| "еёыэ".contains(*c);
    let small: Vec<char> = text.to_lowercase().chars().collect();
    language == "ru" && small.windows(2).any(|pair| pair.iter().all(is_changed))
}

/// The same with the first letter in a capital.
fn with_a_capital(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + chars.as_str()
}

#[test]
fn equals_icu4x_on_the_fixtures() {
    let mut out = String::new();
    let samples = common::load_samples();
    for sample in samples.iter().filter(|s| s.script == Script::Cyrillic) {
        let (language, text) = (sample.lang.as_str(), sample.text.as_str());
        let latin = table(language).transliterate(text);
        assert_eq!(latin, icu4x(language).transliterate(text), "{text}");
        writeln!(out, "{language} {text} | {latin}").expect("writes");
    }
    insta::assert_snapshot!(out);
}

/// Every string of one to three characters of the alphabet, a space, an
/// apostrophe and a stress mark, and those of one and two also in capitals and
/// with one capital. ICU4X takes long in a debug build, so a test can take
/// only the strings whose first character is number `part` of every `of`.
fn equals_icu4x_on_short_strings(language: &str, part: usize, of: usize) {
    let (_, name, alphabet) = LANGUAGES
        .into_iter()
        .find(|(known, ..)| *known == language)
        .expect("is there");
    let (table, icu4x) = (table(language), icu4x(language));
    assert_eq!(table.name(), name);
    let chars: Vec<char> = alphabet.chars().chain([' ', '’', '\u{301}']).collect();
    let (mut compared, mut left_out) = (0, 0);
    let mut check = |text: &str| {
        let text = nfc(text);
        // `г` and `к` with an acute are Macedonian letters.
        let has_other_letters = language != "mk" && text.to_lowercase().contains(['ѓ', 'ќ']);
        if has_other_letters || is_read_in_two_passes(language, &text) {
            left_out += 1;
            return;
        }
        let mut expected = reference(language, &icu4x, &text);
        let mut latin = table.transliterate(&text);
        // ICU4X makes `KH·e` of `Хэ`, and in Mongolian `YAö` of `Яө`.
        if matches!(language, "ru" | "mn") && text == with_a_capital(&text.to_lowercase()) {
            (expected, latin) = (expected.to_lowercase(), latin.to_lowercase());
        }
        assert_eq!(latin, expected, "{language} {text}");
        compared += 1;
    };
    let mut check_cases = |text: &str| {
        for text in [text, &text.to_uppercase(), &with_a_capital(text)] {
            check(text);
        }
    };
    let firsts: Vec<char> = chars.iter().copied().skip(part).step_by(of).collect();
    for &a in &firsts {
        check_cases(&String::from(a));
        for &b in &chars {
            check_cases(&String::from_iter([a, b]));
        }
    }
    for &a in &firsts {
        for &b in &chars {
            for &c in &chars {
                check(&String::from_iter([a, b, c]));
            }
        }
    }
    let expected = firsts.len() * (3 + 3 * chars.len() + chars.len().pow(2));
    assert_eq!(compared + left_out, expected);
    assert!(left_out * 10 < expected, "{left_out} of {expected}");
}

#[test]
fn short_strings_be() {
    equals_icu4x_on_short_strings("be", 0, 1);
}

#[test]
fn short_strings_bg() {
    equals_icu4x_on_short_strings("bg", 0, 1);
}

#[test]
fn short_strings_kk_1() {
    equals_icu4x_on_short_strings("kk", 0, 3);
}

#[test]
fn short_strings_kk_2() {
    equals_icu4x_on_short_strings("kk", 1, 3);
}

#[test]
fn short_strings_kk_3() {
    equals_icu4x_on_short_strings("kk", 2, 3);
}

#[test]
fn short_strings_ky() {
    equals_icu4x_on_short_strings("ky", 0, 1);
}

#[test]
fn short_strings_mk() {
    equals_icu4x_on_short_strings("mk", 0, 1);
}

#[test]
fn short_strings_mn() {
    equals_icu4x_on_short_strings("mn", 0, 1);
}

#[test]
fn short_strings_ru_1() {
    equals_icu4x_on_short_strings("ru", 0, 3);
}

#[test]
fn short_strings_ru_2() {
    equals_icu4x_on_short_strings("ru", 1, 3);
}

#[test]
fn short_strings_ru_3() {
    equals_icu4x_on_short_strings("ru", 2, 3);
}

#[test]
fn short_strings_sr() {
    equals_icu4x_on_short_strings("sr", 0, 1);
}

#[test]
fn short_strings_uk() {
    equals_icu4x_on_short_strings("uk", 0, 1);
}

fn form(language: &str, text: &str) -> String {
    transliterate(text, Some(language), None).unwrap_or_else(|| panic!("no form: {text}"))
}

#[test]
fn capitals() {
    for (language, text, expected) in [
        ("ru", "ЩУКА Щука щука", "SHCHUKA Shchuka shchuka"),
        ("ru", "Ё ЁЖ Ёж ёж", "Ë YËZH Yëzh yëzh"),
        ("ru", "ЕЛЬ Ель Е. Ш. Жук", "YELʹ Yelʹ Ye. SH. Zhuk"),
        ("sr", "ЊЕГОШЕВА Његошева", "NJEGOŠEVA Njegoševa"),
        ("sr", "ЏОРЏА Џорџа ЉИГ Љиг", "DŽORDŽA Džordža LJIG Ljig"),
        ("mk", "ЅВЕЗДА Ѕвезда", "DZVEZDA Dzvezda"),
        ("uk", "ЇЖАК Їжак ЄВА Єва", "YIZHAK Yizhak YEVA Yeva"),
        ("be", "ЁЛКА Ёлка", "YOLKA Yolka"),
        ("bg", "ЩЪРКЕЛ Щъркел", "SHTŬRKEL Shtŭrkel"),
        ("kk", "ҢҒ Ңғ", "NGGH Nggh"),
        // ICU4X: `KH·eppi`, `YAdzguur` and `CHölööt`.
        ("ru", "Хэппи", "Kh·eppi"),
        ("mn", "Язгуур Чөлөөт", "Yadzguur Chölööt"),
    ] {
        assert_eq!(form(language, text), expected);
    }
}

#[test]
fn listed_differences() {
    for (language, text, ours, icu4x_has) in [
        // `й` is y, as in CLDR's rules, but `ё` stays as ICU4X has it.
        ("bg", "Николай", "Nikolay", "Nikolaĭ"),
        (
            "kk",
            "Абай, Королёва",
            "Abay, Korolëva",
            "Abaī\u{306}, Korolëva",
        ),
        (
            "ky",
            "Асанбай, Королёва",
            "Asanbay, Korolëva",
            "Asanbaĭ, Korolëva",
        ),
        // A mute `ъ` at the end of a word, in an old spelling.
        ("bg", "Клубъ 5", "Klub 5", "Klubŭ 5"),
        ("bg", "вход Ъ", "vkhod Ŭ", "vkhod Ŭ"),
        // ICU4X's own output, against CLDR's rules.
        (
            "mk",
            "Ѓорче Петров, Ќосев",
            "Ǵorče Petrov, Ḱosev",
            "Ǵorče Petrov, Ḱosev",
        ),
        // Conditions see the text.
        ("ru", "аеы", "aye·y", "ayey"),
        // Letters that ICU4X leaves.
        ("mk", "сѐ ѝ", "sè ì", "sѐ ѝ"),
        ("bg", "ѝ", "ì", "ѝ"),
        // An apostrophe in a Latin word is not a Ukrainian one.
        ("uk", "Кафе Men’s", "Kafe Men’s", "Kafe Menʺs"),
    ] {
        assert_eq!(form(language, text), ours);
        assert_eq!(nfc(&icu4x(language).transliterate(text)), icu4x_has);
    }
}

/// The Roman numeral, typed as the Ukrainian letter, does not switch the
/// reading: х is h and ц is c in Serbian, kh and ts in the generic table.
#[test]
fn a_roman_numeral_keeps_the_reading() {
    for (language, text, expected) in [
        ("sr", "Краља Петра І", "Kralja Petra I"),
        ("sr", "краља петра і", "kralja petra i"),
        ("sr", "цара Душана ІІ, Хан", "cara Dušana II, Han"),
        ("mk", "Цар Самоил І", "Car Samoil I"),
        ("mn", "Хан І", "Han I"),
        ("ky", "Жибек Жолу 5", "Jibek Jolu 5"),
        ("ky", "Жибек Жолу 5 І", "Jibek Jolu 5 I"),
        (
            "bg",
            "ул. Цар Борис І, България",
            "ul. Tsar Boris I, Bŭlgariya",
        ),
        ("bg", "и ѝ, България", "i ì, Bŭlgariya"),
        ("mk", "сѐ, ѝ, Цар", "sè, ì, Car"),
    ] {
        assert_eq!(form(language, text), expected);
    }
}

/// A letter that the language lacks: the generic table reads the whole text.
#[test]
fn a_foreign_letter_switches_the_whole_text() {
    for (language, text, expected) in [
        ("uk", "этаж 2", "etazh 2"),
        ("be", "улица Ленина 5", "ulitsa Lenina 5"),
        // Only the second run has a letter that Ukrainian lacks.
        ("uk", "улица Shell этаж", "ulitsa Shell etazh"),
        ("uk", "улица Αθήνα этаж", "ulitsa Athí\u{331}na etazh"),
        ("uk", "ulitsa 5, Измаил, Часы", "ulitsa 5, Izmail, Chasy"),
        ("mk", "Скопье, Македония", "Skopʹye, Makedoniya"),
        ("sr", "Чайка", "Chayka"),
        // Decomposed: `ё` is one letter that Ukrainian lacks.
        ("uk", "Киселе\u{308}ва", "Kiselëva"),
    ] {
        assert_eq!(form(language, text), expected);
    }
    // Known limit: nothing in it says that it is not Ukrainian.
    assert_eq!(form("uk", "улица Ленина"), "ulytsa Lenyna");
}

/// `Transform::transliterate` picks the table as `transliterate` does.
#[test]
fn a_transform_picks_the_table_too() {
    let uk = table("uk");
    assert_eq!(uk.name(), "cyrillic-uk");
    assert_eq!(uk.transliterate("вулиця"), "vulytsya");
    assert_eq!(uk.transliterate("улица, этаж"), "ulitsa, etazh");
    assert_eq!(uk.transliterate("Киселе\u{308}ва"), "Kiselëva");
}

#[test]
fn the_generic_table() {
    for (country, text, expected) in [
        (
            "KZ",
            "Первомайская, Жуковского",
            "Pervomayskaya, Zhukovskogo",
        ),
        ("KZ", "Әл-Фараби даңғылы", "Äl-Farabi dangghyly"),
        ("BY", "Каўказская", "Kawkazskaya"),
        (
            "UZ",
            "Интизор кўчаси, Ўзбекистон",
            "Intizor ko‘chasi, O‘zbekiston",
        ),
        ("TJ", "Кӯлоб, Ҷумҳурии Сомонӣ", "Kŭlob, Jumhurii Somoní"),
        ("RU", "Ҡазан, Ҙур Ҫәсән", "Qazan, Źur Śäsän"),
        ("RU", "Чӑваш Ӗнӗ, Ӳсӗм", "Chăvash Ĕnĕ, Üsĕm"),
        ("RU", "Дзӕуджыхъӕу", "Dzæudzhykhʺæu"),
        ("AZ", "Ҝәнҹә", "Gäncä"),
        ("GE", "Аҧсны, Ԥсоу, Аҟәа", "Apsny, Psou, Aq’äa"),
        ("RU", "Кӏыщ", "K’yshch"),
        ("RU", "Күҕэлдьин, Ҥ", "Kügh·eldʹin, NG"),
    ] {
        let latin = transliterate(text, None, Some(country));
        assert_eq!(latin.as_deref(), Some(expected), "{text}");
    }
    // No table names a value for these.
    for text in ["ӹ", "ѳ", "ӭ"] {
        assert_eq!(transliterate(text, None, Some("RU")), None, "{text}");
    }
    let uzbek = transliterate_both("кўча", Some("uz-Cyrl"), None);
    let uzbek = uzbek.expect("has a form").usual;
    assert_eq!(uzbek.text, "ko‘cha");
    assert_eq!(uzbek.without_marks.as_deref(), Some("kocha"));
}

/// Words of a language's alphabet, each in small letters, in capitals or with
/// one capital, with digits and punctuation between them.
fn text_in(alphabet: &str) -> impl Strategy<Value = String> + use<> {
    let letters: Vec<char> = alphabet.chars().collect();
    let word = prop::collection::vec(prop::sample::select(letters), 0..8)
        .prop_map(|letters| letters.into_iter().collect::<String>());
    let word = (word, 0..3).prop_map(|(word, case)| match case {
        0 => word.to_uppercase(),
        1 => with_a_capital(&word),
        _ => word,
    });
    let between = prop::sample::select(vec![" ", "-", ". ", ", ", " 5", "½ ", "’ ", " №", " \"5"]);
    prop::collection::vec((word, between), 0..5).prop_map(|words| {
        words
            .into_iter()
            .map(|(word, after)| word + after)
            .collect()
    })
}

fn language_and_text() -> impl Strategy<Value = (&'static str, String)> {
    prop::sample::select(LANGUAGES.to_vec())
        .prop_flat_map(|(language, _, alphabet)| (Just(language), text_in(alphabet)))
}

proptest! {
    /// Apart from case, which differs after a capital, as above.
    #[test]
    fn equals_icu4x((language, text) in language_and_text()) {
        if !is_read_in_two_passes(language, &text) {
            let expected = reference(language, &icu4x(language), &text);
            let latin = table(language).transliterate(&text);
            prop_assert_eq!(latin.to_lowercase(), expected.to_lowercase(), "{} {}", language, text);
        }
    }

    /// Whatever the language, no letter of the nine alphabets is left over.
    #[test]
    fn every_letter_has_a_form(
        language in prop::sample::select(LANGUAGES.to_vec()),
        (_, text) in language_and_text(),
        (_, more) in language_and_text(),
    ) {
        let text = text + " " + &more;
        let has_letters = text.chars().any(char::is_alphabetic);
        let latin = transliterate(&text, Some(language.0), None);
        prop_assert_eq!(latin.is_some(), has_letters, "{} {}", language.0, text);
    }
}
