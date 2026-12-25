use icu_normalizer::ComposingNormalizerBorrowed;
use proptest::prelude::*;

use super::*;

const READINGS: [Reading; 3] = [Reading::Common, Reading::Marathi, Reading::Nepali];

fn nfc(text: &str) -> String {
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    nfc.normalize(text).into_owned()
}

fn common(text: &str) -> String {
    silence(text, Reading::Common).into_owned()
}

#[test]
fn constants_are_in_order_and_consistent() {
    assert!(EXCEPTIONS.is_sorted_by(|a, b| a.0 < b.0));
    for (word, read) in EXCEPTIONS {
        assert_eq!(nfc(word), *word);
        assert_eq!(nfc(read), *read);
        assert!(word.chars().all(is_in_word), "{word}");
        // Only silent vowels differ.
        assert_eq!(read.replace(VIRAMA, ""), word.replace(VIRAMA, ""), "{word}");
        // The rules alone read it differently in some language, or it would
        // not have to be here.
        let differs = |reading| {
            let mut units = Vec::new();
            read_units(word, &mut units);
            silence_word(word, &mut units, reading);
            let silent = |units: &[Unit]| -> Vec<bool> {
                units.iter().map(|unit| unit.vowel == Vowel::None).collect()
            };
            let by_rules = silent(&units);
            read_units(read, &mut units);
            by_rules != silent(&units)
        };
        assert!(READINGS.into_iter().any(differs), "{word}");
    }
    for (at, ending) in ENDINGS.iter().enumerate() {
        assert_eq!(nfc(ending), *ending);
        assert!(ending.starts_with(is_consonant), "{ending}");
        assert!(ENDINGS.iter().skip(at + 1).all(|other| other != ending));
    }
}

#[test]
fn a_virama_goes_after_all_of_a_letter() {
    for (text, expected) in [
        ("जयपुर", "जय्पुर्"),
        // After a nukta, and after a joiner.
        ("सड़क", "सड़क्"),
        ("गढ़", "गढ़्"),
        ("घर\u{200D}", "घर\u{200D}्"),
        // Before an accent, which would hold the vowel, nothing changes.
        ("घर\u{951}", "घर\u{951}"),
        // Signs that need the vowel, and a virama that is already there.
        ("घरं", "घरं"),
        ("घरः", "घरः"),
        ("घरं्", "घरं्"),
        ("घर्", "घर्"),
        // No letter before the sign.
        ("ा", "ा"),
        ("्", "्"),
        ("", ""),
    ] {
        assert_eq!(common(text), expected, "{text:?}");
    }
}

#[test]
fn a_word_ends_at_anything_but_a_letter() {
    let marg = "मार्ग्";
    for (before, after) in [
        ("", ""),
        ("", "५"),
        ("", "5"),
        ("५", ""),
        ("", "।"),
        ("", "॰"),
        ("(", ")"),
        ("A", "B"),
        ("", "-५/२, "),
    ] {
        let expected = format!("{before}{marg}{after}");
        assert_eq!(common(&format!("{before}मार्ग{after}")), expected);
    }
    assert_eq!(common("उ.प्र. व 5"), "उ.प्र. व 5");
}

#[test]
fn endings_need_a_word_before_them() {
    for (text, expected) in [
        ("रामनगर", "राम्नगर्"),
        // Two of them.
        ("महानगरपालिका", "महानगर्पालिका"),
        ("शिवनगरभवन", "शिव्नगर्भवन्"),
        // The ending alone, one letter before it, and a cluster around it.
        ("नगर", "नगर्"),
        ("सनगर", "सनगर्"),
        ("स्नगर", "स्नगर्"),
        ("स्\u{200D}नगर", "स्\u{200D}नगर्"),
        // An exception is a whole word: here the rules read it.
        ("वाराणसी", "वाराणसी"),
        ("वाराणसीनगर", "वाराण्सीनगर्"),
    ] {
        assert_eq!(common(text), expected, "{text:?}");
    }
}

#[test]
fn alaya_needs_all_of_its_letters() {
    let read = |text, reading| silence(text, reading).into_owned();
    for reading in [Reading::Common, Reading::Nepali] {
        assert_eq!(read("हिमालय", reading), "हिमालय");
        // Also before an ending, and before a digit.
        assert_eq!(read("विद्यालयभवन", reading), "विद्यालयभवन्");
        assert_eq!(read("विद्यालय५", reading), "विद्यालय५");
    }
    assert_eq!(read("हिमालय", Reading::Marathi), "हिमालय्");
    // Not these.
    assert_eq!(common("समय"), "समय्");
    assert_eq!(common("मलय"), "मलय्");
    assert_eq!(common("माल्य"), "माल्य");
    assert_eq!(common("मालंय"), "मालंय्");
}

/// Anything of the script, in no sensible order, and what is around it.
const ANY: &str = "[\u{900}-\u{97F}\u{200C}\u{200D}a-z0-9 .-]{0,30}";
/// Mostly consonants, so that there are long rows of implied vowels.
const DENSE: &str = "([कगनपमयरलवसह]|[ािी्ं़]|नगर|पुरा|पालिका| ){0,20}";

proptest! {
    /// It adds viramas, each after a consonant that had none, and does nothing
    /// else. The result is in NFC, as the table needs it.
    #[test]
    fn adds_only_viramas(text in prop_oneof![ANY, DENSE]) {
        let text = nfc(&text);
        for reading in READINGS {
            let silenced = silence(&text, reading);
            prop_assert_eq!(nfc(&silenced), &*silenced);
            let mut rest = text.chars().peekable();
            let mut before = None;
            for c in silenced.chars() {
                if rest.peek() == Some(&c) {
                    rest.next();
                } else {
                    prop_assert_eq!(c, VIRAMA, "{:?} {:?}", text, silenced);
                    let after_letter = |c| {
                        is_consonant(c) || matches!(c, NUKTA | '\u{200C}' | '\u{200D}')
                    };
                    prop_assert!(before.is_some_and(after_letter), "{:?} {:?}", text, silenced);
                }
                before = Some(c);
            }
            prop_assert_eq!(rest.next(), None);
        }
    }

    /// What stands next to a word does not change it.
    #[test]
    fn words_do_not_see_each_other(one in DENSE, other in DENSE, between in "[ ५0,.।-]") {
        for reading in READINGS {
            let (one, other) = (nfc(&one), nfc(&other));
            let both = nfc(&format!("{one}{between}{other}"));
            // A mark at the start of `other` would go on what is before it.
            prop_assume!(both == format!("{one}{between}{other}"));
            let apart = format!("{}{between}{}", silence(&one, reading), silence(&other, reading));
            prop_assert_eq!(&*silence(&both, reading), apart);
        }
    }
}
