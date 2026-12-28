//! The Devanagari table against ICU4X, its reference, and where it differs on
//! purpose. The differences are listed in the decision log, "Devanagari table:
//! ISO 15919, and where it differs from ICU4X".
//!
//! This is the table alone, which reads every vowel, as for Sanskrit. What other
//! languages leave out is in `silent_vowels.rs`.

mod common;

use std::fmt::Write as _;

use addrs_translit::{
    Script, Table, Transliterator, route, tables, transliterate, transliterate_both,
};
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use proptest::prelude::*;

const NUKTA: char = '\u{93C}';
const VIRAMA: char = '\u{94D}';
const NON_JOINER: char = '\u{200C}';
const JOINER: char = '\u{200D}';

/// The consonants, those with a nukta in NFC.
const CONSONANTS: &[&str] = &[
    "क", "ख", "ग", "घ", "ङ", "च", "छ", "ज", "झ", "ञ", "ट", "ठ", "ड", "ढ", "ण", "त", "थ", "द", "ध",
    "न", "प", "फ", "ब", "भ", "म", "य", "र", "ल", "व", "श", "ष", "स", "ह", "ळ", "क़", "ख़", "ग़", "ज़",
    "ड़", "ढ़", "ऩ", "फ़", "य़", "ऱ", "ल़", "स़", "ऴ",
];

/// The consonants for which ICU4X has a form with a nukta.
const WITH_NUKTA: &str = "कखगजडढनफयरलसळ";

const SIGNS: &str = "ािीुूृॄॢॣॅॆेैॉॊोौ";

/// Vowels typed as two or three characters, and the one they look like.
const JOINED: &[(&str, &str)] = &[
    ("अाे", "ओ"),
    ("अाै", "औ"),
    ("अाॅ", "ऑ"),
    ("अा", "आ"),
    ("अॅ", "ॲ"),
    ("अ\u{200D}ॅ", "ॲ"),
    ("अॉ", "ऑ"),
    ("अे", "ए"),
    ("अै", "ऐ"),
    ("अो", "ओ"),
    ("अौ", "औ"),
    ("आॅ", "ऑ"),
    ("आे", "ओ"),
    ("आै", "औ"),
    ("एे", "ऐ"),
    ("ाे", "ो"),
    ("ाै", "ौ"),
    ("ाॅ", "ॉ"),
    ("ाॕ", "ॉ"),
    ("ॅा", "ॉ"),
    ("ेा", "ो"),
];

fn table() -> &'static Table {
    let mut tables = tables().iter();
    tables
        .find(|table| table.name() == "devanagari")
        .expect("is there")
}

fn icu4x() -> Transliterator {
    Transliterator::new("und-Latn-t-und-deva").expect("builds")
}

fn nfc(text: &str) -> String {
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    nfc.normalize(text).into_owned()
}

fn nfd(text: &str) -> String {
    let nfd = DecomposingNormalizerBorrowed::new_nfd();
    nfd.normalize(text).into_owned()
}

/// What ICU4X makes of a text, with every listed difference put right. The
/// text must have no `'`.
fn reference(icu4x: &Transliterator, text: &str) -> String {
    // What the table reads differently is given to ICU4X as what it stands for.
    let decomposed = nfd(text);
    let mut rest = decomposed.as_str();
    let mut spelled = String::new();
    let mut before = None;
    while let Some(c) = rest.chars().next() {
        let joined = JOINED.iter().find(|(typed, _)| rest.starts_with(typed));
        if let Some((typed, vowel)) = joined {
            spelled.push_str(vowel);
            before = None;
            rest = &rest[typed.len()..];
            continue;
        }
        match c {
            NUKTA if !before.is_some_and(|c| WITH_NUKTA.contains(c)) => {}
            JOINER | NON_JOINER => {}
            'ॕ' => spelled.push('ॅ'),
            'ऄ' => spelled.push('अ'),
            c => spelled.push(c),
        }
        before = Some(c);
        rest = &rest[c.len_utf8()..];
    }
    // And marks that it adds are taken away.
    let latin = nfd(&icu4x.transliterate(&spelled));
    let latin = latin
        .replace(['\'', '\u{314}'], "")
        .replace("n\u{304}", "n\u{303}")
        .replace('\u{315}', "’");
    nfc(&latin)
}

/// The form of the table, through the routing.
fn form(text: &str) -> String {
    transliterate(text, Some("sa"), None).unwrap_or_else(|| panic!("no form: {text}"))
}

/// Sanskrit has the table alone.
#[test]
fn sanskrit_reads_every_vowel() {
    let sanskrit = route(Script::Devanagari, Some("sa"), None).expect("has a route");
    for text in ["जयपुर", "मार्ग५", "रामनगर", "वाराणसी"]
    {
        assert_eq!(sanskrit.transliterate(text), table().transliterate(text));
    }
    assert_eq!(form("जयपुर मार्ग"), "jayapura mārga");
}

#[test]
fn equals_icu4x_on_the_fixtures() {
    let (table, icu4x) = (table(), icu4x());
    let mut out = String::new();
    let samples = common::load_samples();
    for sample in samples.iter().filter(|s| s.script == Script::Devanagari) {
        let latin = table.transliterate(&sample.text);
        // Only the apostrophe between vowels differs in these.
        let expected = icu4x.transliterate(&sample.text).replace('\'', "");
        assert_eq!(latin, expected, "{}", sample.text);
        writeln!(out, "{} | {latin}", sample.text).expect("writes");
    }
    insta::assert_snapshot!(out);
}

/// Everything the table has a rule for, apart from the joiners, and some
/// characters around it.
fn alphabet() -> Vec<String> {
    let signs = ('\u{904}'..='\u{939}')
        .chain('\u{93C}'..='\u{94D}')
        .chain('\u{950}'..='\u{955}')
        .chain('\u{960}'..='\u{970}')
        .chain(['ॲ', 'ॽ', ' ', '5', '.', '-', 'a']);
    let with_nukta = CONSONANTS.iter().filter(|c| nfd(c).contains(NUKTA));
    let mut all: Vec<String> = signs.map(String::from).collect();
    all.extend(with_nukta.map(|c| nfc(c)));
    all.sort();
    all.dedup();
    all
}

/// Every string of one or two of the alphabet, and every one of three of some
/// that stand for the others. ICU4X takes long in a debug build, so a test can
/// take only the strings that start with number `part` of every `of`.
fn equals_icu4x_on_short_strings(part: usize, of: usize) {
    let (table, icu4x) = (table(), icu4x());
    let check = |text: &str| {
        let expected = reference(&icu4x, text);
        assert_eq!(table.transliterate(text), expected, "{text:?}");
    };
    let all = alphabet();
    assert_eq!(all.len(), 112);
    for a in all.iter().skip(part).step_by(of) {
        check(a);
        for b in &all {
            check(&format!("{a}{b}"));
        }
    }
    let some = [
        "क", "च", "ढ़", "न", "म", "ह", "अ", "आ", "ई", "ए", "ा", "ि", "े", "ॅ", "ं", "ँ", "ः", "्", "़",
        "५", "।", " ",
    ];
    for a in some.iter().skip(part).step_by(of) {
        for b in some {
            for c in some {
                // Known limits: a nukta after a nasal hides what is next, and
                // three in a row are read as one and two.
                if b != "़" || !["ं", "ँ", "़"].contains(a) {
                    check(&format!("{a}{b}{c}"));
                }
            }
        }
    }
}

#[test]
fn short_strings_1() {
    equals_icu4x_on_short_strings(0, 4);
}

#[test]
fn short_strings_2() {
    equals_icu4x_on_short_strings(1, 4);
}

#[test]
fn short_strings_3() {
    equals_icu4x_on_short_strings(2, 4);
}

#[test]
fn short_strings_4() {
    equals_icu4x_on_short_strings(3, 4);
}

/// A digit without a rule would stay as typed: it is no letter, so the text
/// would still have a form.
#[test]
fn digits_and_punctuation_equal_icu4x() {
    let icu4x = icu4x();
    for (text, expected) in [
        ("०१२३४५६७८९", "0123456789"),
        ("१२ मार्ग", "12 mārga"),
        ("मार्ग५", "mārga5"),
        ("मार्ग ५/२-अ", "mārga 5/2-a"),
        ("नं॰ ५", "naṁ. 5"),
        ("डॉ॰ मार्ग", "ḍŏ. mārga"),
        ("मार्ग।", "mārga."),
        ("मार्ग ५। पुणे॥", "mārga 5. puṇē."),
        ("१२½, ५ (५)", "12½, 5 (5)"),
    ] {
        assert_eq!(form(text), expected, "{text}");
        assert_eq!(nfc(&icu4x.transliterate(text)), expected, "{text}");
    }
    // In Latin text ICU4X only ever saw the part in Devanagari.
    assert_eq!(form("Sector ५"), "Sector 5");
    assert_eq!(form("Sector ५, मार्ग १२"), "Sector 5, mārga 12");
}

/// A zero-width joiner between a consonant and what takes its `a` away does
/// not bring the `a` back.
#[test]
fn joiners_change_nothing_after_a_consonant() {
    let (table, icu4x) = (table(), icu4x());
    let latin = |text: &str| table.transliterate(text);
    let joiners = [
        "\u{200C}",
        "\u{200D}",
        "\u{200D}\u{200C}",
        "\u{200D}\u{200D}",
    ];
    for consonant in CONSONANTS {
        for joiner in joiners {
            for next in SIGNS.chars().chain([VIRAMA, 'ॕ']) {
                let expected = latin(&format!("{consonant}{next}"));
                assert_eq!(expected, reference(&icu4x, &format!("{consonant}{next}")));
                for text in [
                    format!("{consonant}{joiner}{next}"),
                    format!("{consonant}{next}{joiner}"),
                    // The nukta is not next to its letter, so it is dropped.
                    format!("{consonant}{joiner}{NUKTA}{next}"),
                ] {
                    assert_eq!(latin(&text), expected, "{text:?}");
                }
            }
            // The `a` stays if nothing takes it away.
            let expected = latin(consonant);
            assert!(expected.ends_with('a'), "{consonant}");
            for next in ["", " ", "5", "म", "ं", "ई"] {
                let text = format!("{consonant}{joiner}{next}");
                assert_eq!(
                    latin(&text),
                    latin(&format!("{consonant}{next}")),
                    "{text:?}"
                );
            }
            // Known limit: three in a row, with the nukta, lose the `a`.
            if joiner.chars().count() == 1 {
                let text = format!("{consonant}{joiner}{NUKTA}");
                assert_eq!(latin(&text), expected, "{text:?}");
            }
        }
    }
    assert_eq!(form("क\u{200D}ा"), "kā");
    assert_eq!(form("स्\u{200D}टेशन"), "sṭēśana");
    assert_eq!(form("अ\u{200D}ॅग्रो"), "ægrō");
}

#[test]
fn listed_differences() {
    let icu4x = icu4x();
    for (text, ours, icu4x_has) in [
        // No marks that only make the text reversible.
        ("नई दिल्ली", "naī dillī", "na'ī dillī"),
        ("न्यू", "nyū", "n'yū"),
        ("अम्मा", "ammā", "am'mā"),
        ("ॐ", "om", "'om"),
        // In ICU4X the vowel sign after this apostrophe has a mark too.
        ("डीह", "ḍīha", "ḍ'\u{314}īha"),
        // The nasal before `च छ ज झ`.
        ("पंजाब", "pañjāba", "pan\u{304}jāba"),
        ("पञ्जाब", "pañjāba", "pañjāba"),
        // Vowels typed as two signs.
        ("फाेटाे", "phōṭō", "phāēṭāē"),
        ("हाॅटेल", "hŏṭēla", "hāĕṭēla"),
        ("अॅग्रो", "ægrō", "a\u{314}ĕgrō"),
        ("ॲग्रो", "ægrō", "ægrō"),
        // A nukta on a letter that has no form with one.
        ("म़", "ma", "mạ"),
        ("मा़", "mā", "mạ\u{304}"),
        ("म़ा", "mā", "mạā"),
        ("गढ़़", "gaṛha", "gaṛhạ"),
        // Zero-width joiners.
        ("स्\u{200D}टेशन", "sṭēśana", "s\u{200D}ṭēśana"),
        // A sign with no letter, the avagraha, and signs that ICU4X lacks.
        ("5 िम", "5 ima", "5 \u{314}ima"),
        ("सोऽहम्", "sō’ham", "sō\u{315}ham"),
        ("ट्रॕक", "ṭrĕka", "ṭra\u{955}ka"),
        ("ऄकता", "akatā", "katā"),
    ] {
        assert_eq!(form(text), ours, "{text}");
        assert_eq!(nfc(&icu4x.transliterate(text)), icu4x_has, "{text}");
    }
    for (typed, vowel) in JOINED {
        for before in ["", "क"] {
            let (typed, vowel) = (format!("{before}{typed}"), format!("{before}{vowel}"));
            assert_eq!(form(&typed), form(&vowel), "{typed:?}");
        }
    }
}

/// What ISO 15919 has, in words that people write.
#[test]
fn the_standard() {
    for (text, expected) in [
        ("महात्मा गांधी मार्ग", "mahātmā gāndhī mārga"),
        ("ज्ञानेश्वर क्षेत्र", "jñānēśvara kṣētra"),
        // The nasal of the consonant after it.
        ("गंगा झंडा संत मुंबई", "gaṅgā jhaṇḍā santa mumbaī"),
        ("संसद सिंह", "sansada sinha"),
        ("काठमाडौं", "kāṭhamāḍauṁ"),
        ("चाँद दुःख", "cām\u{310}da duḥkha"),
        ("कृष्ण ऋषि", "kr\u{325}ṣṇa r\u{325}ṣi"),
        ("सड़क गढ़ बाज़ार फ़ोन", "saṛaka gaṛha bāzāra fōna"),
        ("कऱ्हाड मिसळ", "kaṟhāḍa misaḷa"),
        ("डॉक्टर बॅंक", "ḍŏkṭara bĕṅka"),
        ("Hotel पुणे, O'Brien", "Hotel puṇē, O'Brien"),
    ] {
        assert_eq!(form(text), nfc(expected), "{text}");
        assert_eq!(form(&nfd(text)), nfc(expected), "{text}, decomposed");
    }
    // The apostrophe of the avagraha is a mark that people leave out.
    let latin = transliterate_both("सोऽहम्", Some("sa"), None).expect("has a form");
    assert_eq!(latin.usual.without_marks.as_deref(), Some("sōham"));
}

/// Letters of Sindhi, Kashmiri and other languages have no rule, so a text with
/// one has no form.
#[test]
fn letters_without_a_rule() {
    let without: String = ('\u{900}'..='\u{97F}')
        .filter(|&c| transliterate(&format!("क {c}"), Some("hi"), None).is_none())
        .collect();
    assert_eq!(without, "ॱॳॴॵॶॷॸॹॺॻॼॾॿ");
}

/// Words of syllables, with digits and punctuation between them.
fn devanagari_text() -> impl Strategy<Value = String> {
    let pick = |chars: &str| {
        let chars: Vec<String> = chars.chars().map(String::from).collect();
        prop::sample::select(chars)
    };
    let consonant = prop_oneof![
        8 => prop::sample::select(CONSONANTS.to_vec()).prop_map(str::to_owned),
        1 => prop::sample::select(vec!["म़", "व़", "ढ़़"]).prop_map(str::to_owned),
    ];
    let virama = prop::sample::select(vec!["्", "्", "्\u{200D}", "\u{200D}्", "्\u{200C}"]);
    let end = prop_oneof![
        3 => Just(String::new()),
        5 => pick(SIGNS),
        1 => prop::sample::select(JOINED[15..].to_vec()).prop_map(|(typed, _)| typed.to_owned()),
        1 => pick(SIGNS).prop_map(|sign| format!("\u{200D}{sign}")),
        1 => Just("्".to_owned()),
    ];
    let vowel = prop_oneof![
        5 => pick("अआइईउऊऋएऐओऔऑऍॲ"),
        1 => prop::sample::select(JOINED[..15].to_vec()).prop_map(|(typed, _)| typed.to_owned()),
    ];
    let syllable = prop_oneof![
        5 => (prop::collection::vec((consonant.clone(), virama), 0..3), consonant, end).prop_map(
            |(cluster, last, end)| {
                let cluster: String = cluster.into_iter().map(|(c, v)| c + v).collect();
                cluster + &last + &end
            }
        ),
        1 => vowel,
    ];
    let nasal = prop::sample::select(vec!["", "", "", "ं", "ँ", "ः"]);
    let word = prop::collection::vec((syllable, nasal), 0..5)
        .prop_map(|parts| parts.into_iter().map(|(s, n)| s + n).collect::<String>());
    let between = prop::sample::select(vec![
        " ", "-", ". ", ", ", " ५", "१२ ", "5", "½ ", "।", "॰ ", " №", "/",
    ]);
    prop::collection::vec((word, between), 0..4).prop_map(|words| {
        words
            .into_iter()
            .map(|(word, after)| word + after)
            .collect()
    })
}

proptest! {
    #[test]
    fn equals_icu4x(text in devanagari_text()) {
        prop_assert_eq!(table().transliterate(&text), reference(&icu4x(), &text), "{}", text);
    }

    /// Nothing of the script is left, digits included.
    #[test]
    fn everything_has_a_form(text in devanagari_text()) {
        let is_ours = |c: char| ('\u{900}'..='\u{97F}').contains(&c);
        let latin = table().transliterate(&text);
        prop_assert!(!latin.contains(is_ours), "{}: {}", text, latin);
        if text.contains(|c| is_ours(c) && c.is_alphabetic()) {
            prop_assert_eq!(transliterate(&text, Some("sa"), None), Some(nfc(&latin)));
        }
    }

    /// Any character of the block, also in no sensible order.
    #[test]
    fn never_panics(text in "[\u{900}-\u{97F}\u{200C}\u{200D}\u{300}-\u{345}a-z0-9 ,.:;'·/-]{0,40}") {
        table().transliterate(&text);
        transliterate_both(&text, Some("hi"), None);
    }
}
