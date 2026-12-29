//! The everyday spelling of Devanagari, which `transliterate_both` gives next to
//! the standard one. The decision log has the counts behind each choice, in
//! "Everyday Devanagari: one more spelling, chosen by counts".
//!
//! The words were written by hand, from general knowledge.

use addrs_translit::{Latin, Table, tables, transliterate, transliterate_both};
use icu_normalizer::DecomposingNormalizerBorrowed;
use proptest::prelude::*;

fn both(language: &str, text: &str) -> Latin {
    let latin = transliterate_both(text, Some(language), None);
    latin.unwrap_or_else(|| panic!("no form: {text}"))
}

/// The everyday spelling, which is the usual one if there is no other.
fn everyday(language: &str, text: &str) -> String {
    let latin = both(language, text);
    let spelling = latin.other.unwrap_or(latin.usual);
    assert_eq!(spelling.without_marks, None, "{text}");
    spelling.text
}

/// Without accents and the marks below, as most people type the standard one.
fn plain(text: &str) -> String {
    let nfd = DecomposingNormalizerBorrowed::new_nfd().normalize(text);
    let is_mark = |c| matches!(c, '\u{300}'..='\u{36F}');
    nfd.chars().filter(|&c| !is_mark(c)).collect()
}

/// Composed and decomposed.
#[track_caller]
fn assert_everyday(language: &str, words: &[(&str, &str)]) {
    for &(text, latin) in words {
        assert_eq!(everyday(language, text), latin, "{text}");
        let decomposed = DecomposingNormalizerBorrowed::new_nfd().normalize(text);
        assert_eq!(everyday(language, &decomposed), latin, "{text}, decomposed");
    }
}

fn table(name: &str) -> &'static Table {
    let table = tables().iter().find(|table| table.name() == name);
    table.expect("is there")
}

#[test]
fn both_spellings_of_the_issue() {
    for (text, usual, other) in [
        ("चंडीगढ़", "candigarh", "chandigarh"),
        ("शिमला", "simla", "shimla"),
        ("चौक", "cauk", "chowk"),
        ("कृष्णा", "krsna", "krishna"),
        ("लक्ष्मी", "laksmi", "laxmi"),
        ("वार्ड", "vard", "ward"),
    ] {
        let latin = both("hi", text);
        assert_eq!(plain(&latin.usual.text), usual);
        assert_eq!(
            transliterate(text, Some("hi"), None),
            Some(latin.usual.text)
        );
        assert_eq!(latin.other.expect("has another").text, other);
    }
    // The two differ only in the accents.
    assert_eq!(both("hi", "विहार").usual.text, "vihār");
    assert_eq!(everyday("hi", "विहार"), "vihar");
}

#[test]
fn consonants() {
    assert_everyday(
        "hi",
        &[
            ("चंपारण चाँदनी", "champaran chandni"),
            ("छतरपुर छपरा", "chhatarpur chhapra"),
            ("अच्छा कच्छ", "achha kachh"),
            ("आशा भाषा", "asha bhasha"),
            ("श्री रामेश्वर", "shri rameshwar"),
            ("अष्टविनायक", "ashtavinayak"),
            // Not `pashchim` and `shreshth`.
            ("पश्चिम", "paschim"),
            ("श्रेष्ठ", "shresth"),
            ("अक्षय शिक्षा", "akshay shiksha"),
            ("महालक्ष्मी लक्ष्मण", "mahalaxmi laxman"),
            ("ज्ञान विज्ञान", "gyan vigyan"),
            ("फतेहपुर फ़तेहपुर", "fatehpur fatehpur"),
            ("बाग़ ख़ान", "bagh khan"),
            ("ऋषिकेश कृपा", "rishikesh kripa"),
            ("झाँसी चाँपा", "jhansi champa"),
            ("संभल गंगा", "sambhal ganga"),
            ("कलां", "kalan"),
            ("बॅंक", "bank"),
        ],
    );
}

#[test]
fn w_before_a_inside_a_word_only() {
    assert_everyday(
        "hi",
        &[
            ("स्वामी तिवारी जवाहर", "swami tiwari jawahar"),
            ("भवन विश्व ईश्वर", "bhawan vishwa ishwar"),
            // But `Shiv` keeps its v in every name that starts with it.
            ("शिवाजी शिवम शिवालय", "shivaji shivam shivalaya"),
            // At the start of a word.
            ("वाराणसी वसंत विकास", "varanasi vasant vikas"),
            ("व", "va"),
            // Before other vowels, and with none.
            ("देवी रवि नवीन", "devi ravi navin"),
            ("शिव शिवपुर देव", "shiv shivpur dev"),
            ("वर्मा,वन 5/व", "varma,van 5/va"),
        ],
    );
}

#[test]
fn y_after_i_and_before_consonants() {
    assert_everyday(
        "hi",
        &[
            ("जयपुर उदयपुर रायपुर", "jaipur udaipur raipur"),
            ("रायगढ़", "raigarh"),
            ("ग़ाज़ियाबाद देवरिया", "ghaziabad dewaria"),
            ("पूर्णिया लोहिया", "purnia lohia"),
            // The first syllable keeps it, and so do these two words.
            ("सिया मिया जिया दिया", "siya miya jiya diya"),
            ("मियां सियाराम ज़िया", "miyan siyaram ziya"),
            ("प्रिया सुप्रिया हरिप्रिया", "priya supriya haripriya"),
            ("प्रियांशु क्रिया", "priyanshu kriya"),
            // No long vowel after it, or no `i` before it.
            ("राष्ट्रीय भारतीय", "rashtriya bharatiya"),
            ("यादव माया", "yadav maya"),
            ("जय विजय", "jay vijay"),
        ],
    );
}

/// Whole words only, apart from the one for village.
#[test]
fn words_that_follow_no_rule() {
    assert_everyday(
        "hi",
        &[
            ("चांदनी चौक", "chandni chowk"),
            ("चौकी नं 5", "chowki nan 5"),
            ("वाला वाली वाले", "wala wali wale"),
            ("वार्ड५", "ward5"),
            ("गांव गाँव गुड़गाँव", "gaon gaon gurgaon"),
            // Longer words.
            ("चौराहा चौकीदार", "chauraha chaukidar"),
            ("वार्डन", "vardan"),
            ("गांवड़ी", "ganwari"),
        ],
    );
    assert_everyday("mr", &[("गोरेगाव वाडी", "goregaon wadi")]);
}

/// At the end of a word, and before the letters of the lips.
#[test]
fn singh() {
    assert_everyday(
        "hi",
        &[
            ("सिंह रामसिंह", "singh ramsingh"),
            ("सिंह५ सिंह, नरसिंह", "singh5 singh, narsingh"),
            ("नरसिंहपुर सिंहभूम", "narsinghpur singhbhum"),
            // Before other letters, and with a vowel.
            ("सिंहगढ़ सिंहासन", "sinhgarh sinhasan"),
        ],
    );
    assert_everyday("mr", &[("सिंहगड प्रतापसिंह", "sinhgad pratapsingh")]);
    assert_everyday("ne", &[("सिंह", "singh")]);
    // The standard spelling is as before, and so is Sanskrit.
    assert_eq!(both("hi", "सिंह").usual.text, "sinh");
    assert_eq!(everyday("sa", "सिंह"), "sinha");
}

#[test]
fn marathi_and_nepali() {
    assert_everyday(
        "mr",
        &[
            ("नाशिक पुणे", "nashik pune"),
            ("शिवाजी चौक", "shivaji chowk"),
            ("विद्यालय", "vidyalay"),
            // One table for all: many write `Krupa` and `Dnyaneshwar`.
            ("कृपा ज्ञानेश्वर", "kripa gyaneshwar"),
        ],
    );
    assert_everyday(
        "ne",
        &[
            ("पोखरा काठमाडौं", "pokhara kathmadaun"),
            ("बानेश्वर चोक", "baneshwar chok"),
            ("विद्यालय", "vidyalaya"),
        ],
    );
    let latin = transliterate_both("शिमला", None, Some("IN")).expect("has a form");
    assert_eq!(latin.other.expect("has another").text, "shimla");
}

/// Sanskrit says every vowel, so the table reads the text as it is.
#[test]
fn sanskrit_keeps_every_vowel() {
    for (text, usual, other) in [
        ("शिव", "śiva", "shiva"),
        ("मार्ग", "mārga", "marga"),
        ("चौक", "cauka", "chauka"),
        ("देवालय", "dēvālaya", "dewalaya"),
        ("कृष्ण", "kr\u{325}ṣṇa", "krishna"),
        ("लक्ष्मण", "lakṣmaṇa", "laxmana"),
        ("जयपुर", "jayapura", "jayapura"),
    ] {
        let latin = both("sa", text);
        assert_eq!(latin.usual.text, usual);
        let other = Some(other).filter(|other| *other != usual);
        assert_eq!(latin.other.map(|other| other.text).as_deref(), other);
    }
}

#[test]
fn texts_without_another_spelling() {
    // The same, letter for letter.
    assert_eq!(both("hi", "नगर ५").other, None);
    assert_eq!(transliterate_both("Main St 5", Some("hi"), None), None);
}

#[test]
fn the_license() {
    let license = "(MIT OR Apache-2.0) AND Unicode-3.0";
    assert_eq!(table("devanagari-everyday").license(), license);
    assert_eq!(table("devanagari").license(), "Unicode-3.0");
}

proptest! {
    /// Both tables read the same letters: a text has the everyday spelling
    /// whenever it has the standard one. It is in plain ASCII.
    #[test]
    fn both_tables_read_the_same(
        text in "[\u{900}-\u{97F}\u{200C}\u{200D}5 .-]{0,12}",
    ) {
        let left = |name: &str| {
            let latin = table(name).transliterate(&text);
            let is_left = |c: &char| matches!(c, '\u{900}'..='\u{97F}');
            latin.chars().filter(is_left).collect::<String>()
        };
        let not_read = left("devanagari");
        prop_assert_eq!(&not_read, &left("devanagari-everyday"), "{}", text);
        if not_read.is_empty() {
            prop_assert!(table("devanagari-everyday").transliterate(&text).is_ascii());
        }
    }

    /// Without the letters that the two write differently, only the marks differ.
    #[test]
    fn the_other_letters_are_the_same(
        text in "([कखगघजझटठडढणतथदधनपबभमरलसहळ][ािीुूेैोौ\u{94D}]?|[अआइईउऊएऐओऔ]| ){1,8}",
    ) {
        let usual = plain(&table("devanagari").transliterate(&text));
        prop_assert_eq!(usual, table("devanagari-everyday").transliterate(&text), "{}", text);
    }
}
