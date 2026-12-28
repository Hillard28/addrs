//! The Greek table against ICU4X, its reference, and where it differs on
//! purpose. The differences are listed in the decision log, "Greek table: the
//! UN system, and where it differs from ICU4X".

mod common;

use std::fmt::Write as _;

use addrs_translit::{
    Script, Transform, TransformKind, Transliterator, route, transliterate, transliterate_both,
};
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use proptest::prelude::*;

const ALPHABET: &str = "αβγδεζηθικλμνξοπρσςτυφχψω";

fn table() -> Transform {
    let table = route(Script::Greek, Some("el"), None).expect("has a route");
    assert_eq!(table.kind(), TransformKind::Table);
    assert_eq!(table.name(), "greek");
    table
}

fn icu4x() -> Transliterator {
    Transliterator::new("und-Latn-t-und-grek-m0-ungegn").expect("builds")
}

fn nfc(text: &str) -> String {
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    nfc.normalize(text).into_owned()
}

/// What ICU4X makes of a text in NFC, with every listed difference put right.
/// Punctuation and breathings have tests of their own: the text must have none
/// of `: ? ; ·`, no `'`, and only modern accents.
fn reference(icu4x: &Transliterator, text: &str) -> String {
    let nfd = DecomposingNormalizerBorrowed::new_nfd();
    let mut latin = nfd.normalize(&icu4x.transliterate(text)).into_owned();
    let mut replace = |pairs: &[(&str, &str)]| {
        for (from, to) in pairs {
            latin = latin.replace(from, to);
        }
    };
    // `υ` with a diaeresis is read by itself.
    replace(&[
        ("f\u{331}\u{308}", "y\u{308}"),
        ("U\u{331}\u{308}", "Y\u{308}"),
        ("u\u{308}", "y\u{308}"),
        ("U\u{308}", "Y\u{308}"),
    ]);
    // And after `ι`. After `η` there is a mark on the i.
    for i in ["i", "I"] {
        for (consonant, y) in [("v", "y"), ("f", "y"), ("V", "Y"), ("U", "Y")] {
            for accent in ["", "\u{301}"] {
                let from = format!("{i}{accent}{consonant}\u{331}");
                replace(&[(&from, &format!("{i}{y}{accent}"))]);
            }
        }
    }
    // A capital `Υ` is a consonant too, with its accent on the vowel before.
    for voiced in "avgndezilmobryAVGNDEZILMOBRY".chars() {
        let from = format!("U\u{331}\u{301}{voiced}");
        replace(&[(&from, &format!("\u{301}V\u{331}{voiced}"))]);
    }
    replace(&[
        ("U\u{331}\u{301}", "\u{301}F\u{331}"),
        ("U\u{331}", "F\u{331}"),
        // `γκ`. For `νκ` ICU4X has an apostrophe, so this must come first.
        ("nk", "gk"),
        ("nK", "gK"),
        ("Nk", "Gk"),
        ("NK", "GK"),
        // Marks that only make the text reversible.
        ("s\u{331}", "s"),
        ("'", ""),
    ]);
    nfc(&latin)
}

/// The same with the first letter in a capital.
fn with_a_capital(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + chars.as_str()
}

/// Letter by letter: `ς` is `Σ`, and a mark stays a mark.
fn in_capitals(text: &str) -> String {
    let upper = |c: char| c.to_uppercase().next().unwrap_or(c);
    text.chars().map(upper).collect()
}

#[test]
fn equals_icu4x_on_the_fixtures() {
    let (table, icu4x) = (table(), icu4x());
    let mut out = String::new();
    let samples = common::load_samples();
    for sample in samples.iter().filter(|s| s.script == Script::Greek) {
        let latin = table.transliterate(&sample.text);
        assert_eq!(latin, icu4x.transliterate(&sample.text), "{}", sample.text);
        writeln!(out, "{} | {latin}", sample.text).expect("writes");
    }
    insta::assert_snapshot!(out);
}

/// Every string of one to three characters of the alphabet, a space, a digit,
/// a period, an accent and a diaeresis, in small letters, in capitals and with
/// one capital. ICU4X takes long in a debug build, so a test can take only the
/// strings whose first character is number `part` of every `of`.
fn equals_icu4x_on_short_strings(part: usize, of: usize) {
    let (table, icu4x) = (table(), icu4x());
    let more = [' ', '5', '.', '\u{301}', '\u{308}'];
    let chars: Vec<char> = ALPHABET.chars().chain(more).collect();
    let mut compared = 0;
    let mut check = |text: &str| {
        for text in [text, &in_capitals(text), &with_a_capital(text)] {
            let text = nfc(text);
            let expected = reference(&icu4x, &text);
            assert_eq!(table.transliterate(&text), expected, "{text}");
            compared += 1;
        }
    };
    let mut strings = 0;
    for &a in chars.iter().skip(part).step_by(of) {
        check(&String::from(a));
        strings += 1;
        for &b in &chars {
            check(&String::from_iter([a, b]));
            strings += 1;
            for &c in &chars {
                // Nobody types the accent first, and Unicode has no letter for it.
                if (b, c) != ('\u{301}', '\u{308}') {
                    check(&String::from_iter([a, b, c]));
                    strings += 1;
                }
            }
        }
    }
    assert_eq!(compared, 3 * strings);
    assert_eq!(strings, chars.len().div_ceil(of) * (1 + 30 + 899));
}

#[test]
fn short_strings_1() {
    equals_icu4x_on_short_strings(0, 5);
}

#[test]
fn short_strings_2() {
    equals_icu4x_on_short_strings(1, 5);
}

#[test]
fn short_strings_3() {
    equals_icu4x_on_short_strings(2, 5);
}

#[test]
fn short_strings_4() {
    equals_icu4x_on_short_strings(3, 5);
}

#[test]
fn short_strings_5() {
    equals_icu4x_on_short_strings(4, 5);
}

fn form(text: &str) -> String {
    transliterate(text, Some("el"), None).unwrap_or_else(|| panic!("no form: {text}"))
}

#[test]
fn listed_differences() {
    let icu4x = icu4x();
    for (text, ours, icu4x_has) in [
        // `γκ` is converted letter by letter. `γγ`, `γξ` and `γχ` are not.
        ("Γκύζη", "Gkýzi\u{331}", "Nkýzi\u{331}"),
        ("ΛΑΓΚΑΔΑ", "LAGKADA", "LANKADA"),
        ("Άγγελος", "Ángelos", "Ángelos"),
        // A capital `Υ` is a consonant as a small one is.
        ("ΛΕΥΚΑΔΑ", "LEF\u{331}KADA", "LEU\u{331}KADA"),
        ("ΕΎΒΟΙΑ", "ÉV\u{331}VOIA", "EÚ\u{331}VOIA"),
        ("ΓΛΑΎΚΗ", "GLÁF\u{331}KI\u{331}", "GLAÚ\u{331}KI\u{331}"),
        ("ΣΤΑΥΡΟΥ", "STAV\u{331}ROU", "STAV\u{331}ROU"),
        // With a diaeresis, or after `ι`, `υ` is read by itself.
        ("Ταϋγέτου", "Taÿgétou", "Taf\u{331}\u{308}gétou"),
        ("ΤΑΫΓΕΤΟΥ", "TAŸGETOU", "TAÜ\u{331}GETOU"),
        (
            "Ταΰγετος",
            "Taÿ\u{301}getos",
            "Taf\u{331}\u{308}\u{301}getos",
        ),
        (
            "θερμοϋδραυλικά",
            "thermoÿdrav\u{331}liká",
            "thermoüdrav\u{331}liká",
        ),
        (
            "Διυλιστηρίων",
            "Diylisti\u{331}río\u{331}n",
            "Div\u{331}listi\u{331}río\u{331}n",
        ),
        // No marks that only make the text reversible.
        ("Κωσ/νου", "Ko\u{331}s/nou", "Ko\u{331}s\u{331}/nou"),
        ("Αριστοτέλουσ", "Aristotélous", "Aristotélous\u{331}"),
        ("Φλέμινγκ", "Flémingk", "Flémin'nk"),
        ("Στανκίδης", "Stankídi\u{331}s", "Stan'kídi\u{331}s"),
        ("ΑΠΣ", "APS", "AP'S"),
        // Breathings have no form after `ευ` either.
        (
            "Εὐαγγελιστρίας",
            "Ev\u{331}angelistrías",
            "E\u{313}v\u{331}angelistrías",
        ),
        ("εὖ", "éf\u{331}", "e\u{342}f\u{331}"),
        // Punctuation stays as typed.
        ("Αθήνα: 5", "Athí\u{331}na: 5", "Athí\u{331}na:\u{331} 5"),
        ("ΟΔΟΣ: 5", "ODOS: 5", "ODOS:\u{331} 5"),
        ("οδός; 5?", "odós; 5?", "odós? 5?\u{331}"),
        (
            "Βάρη · Αττική",
            "Vári\u{331} · Attikí\u{331}",
            "Vári\u{331} : Attikí\u{331}",
        ),
    ] {
        assert_eq!(form(text), ours, "{text}");
        assert_eq!(nfc(&icu4x.transliterate(text)), icu4x_has, "{text}");
    }
}

/// What the UN's table says, in words that people write.
#[test]
fn the_un_system() {
    for (text, expected) in [
        // `μπ` is b at the start and the end of a word.
        ("Μπότσαρη, Λαμπράκη", "Bótsari\u{331}, Lampráki\u{331}"),
        ("ΜΠΟΤΣΑΡΗ ΚΛΟΥΜΠ", "BOTSARI\u{331} KLOUB"),
        ("ΑΜΠ½ 5μπ", "AB½ 5b"),
        ("Κέντρο", "Kéntro"),
        ("Άγχος Σφίγξ", "Ánchos Sfínx"),
        // v before vowels and voiced consonants, and f elsewhere.
        (
            "Σταύρου Λεύκη Ηύρα",
            "Stáv\u{331}rou Léf\u{331}ki\u{331} Í\u{331}v\u{331}ra",
        ),
        // Read apart: the accent is on the first vowel.
        ("άυλος", "áylos"),
        ("Βουλή ΟΥΖΟ Ουζερί", "Voulí\u{331} OUZO Ouzerí"),
        (
            "Χίος ΧΙΟΣ Θάσος ΘΑΣΟΣ Ψαρά ΨΑΡΑ",
            "Chíos CHIOS Thásos THASOS Psará PSARA",
        ),
        ("Μαΐου καΐκι", "Maḯou kaḯki"),
        // Old accents are an acute, and breathings have no form.
        (
            "Ἅγιος Ἰωάννης τοῦ ᾠδείου",
            "Ágios Io\u{331}ánni\u{331}s toú o\u{331}deíou",
        ),
        // The micro sign, which is not a Greek letter.
        ("Παπαµιχαήλ", "Papamichaí\u{331}l"),
        ("Αγ. Κων/νου 5Α, Β΄ ορ.", "Ag. Ko\u{331}n/nou 5A, V΄ or."),
    ] {
        assert_eq!(form(text), expected, "{text}");
        let decomposed = DecomposingNormalizerBorrowed::new_nfd().normalize(text);
        assert_eq!(form(&decomposed), expected, "{text}, decomposed");
    }
    // The table writes no mark between letters that people leave out.
    let latin = transliterate_both("Ταϋγέτου · Κωσ/νου", Some("el"), None);
    assert_eq!(latin.expect("has a form").usual.without_marks, None);
}

/// Words of the alphabet, each in small letters, in capitals or with one
/// capital, with digits and punctuation between them.
fn greek_text() -> impl Strategy<Value = String> {
    let letters: Vec<String> = ALPHABET
        .chars()
        .map(String::from)
        .chain(["ά", "έ", "ή", "ί", "ό", "ύ", "ώ", "ϊ", "ϋ", "ΐ", "ΰ"].map(str::to_owned))
        .chain(["αυ", "ευ", "ού", "εύ", "γκ", "μπ", "ντ"].map(str::to_owned))
        .collect();
    let word = prop::collection::vec(prop::sample::select(letters), 0..8)
        .prop_map(|letters| letters.concat());
    let word = (word, 0..3).prop_map(|(word, case)| match case {
        0 => nfc(&in_capitals(
            &DecomposingNormalizerBorrowed::new_nfd().normalize(&word),
        )),
        1 => with_a_capital(&word),
        _ => word,
    });
    let between = prop::sample::select(vec![" ", "-", ". ", ", ", " 5", "½ ", "’ ", " №", "/"]);
    prop::collection::vec((word, between), 0..5).prop_map(|words| {
        words
            .into_iter()
            .map(|(word, after)| word + after)
            .collect()
    })
}

proptest! {
    #[test]
    fn equals_icu4x(text in greek_text()) {
        prop_assert_eq!(table().transliterate(&text), reference(&icu4x(), &text), "{}", text);
    }

    #[test]
    fn every_letter_has_a_form(text in greek_text()) {
        let has_letters = text.chars().any(char::is_alphabetic);
        prop_assert_eq!(transliterate(&text, Some("el"), None).is_some(), has_letters, "{}", text);
    }

    /// Any character of the Greek blocks, also in no sensible order.
    #[test]
    fn never_panics(text in "[\u{370}-\u{3FF}\u{1F00}-\u{1FFF}\u{300}-\u{345}µa-z0-9 ,.:;?'·/-]{0,40}") {
        table().transliterate(&text);
        transliterate_both(&text, Some("el"), None);
    }
}
