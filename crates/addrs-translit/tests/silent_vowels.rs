//! The vowels that Hindi, Marathi and Nepali leave out, in words from streets,
//! buildings, titles and places. The rules are in `src/schwa.rs`, and the
//! reasons in the decision log, "Silent vowels in Devanagari".
//!
//! The words were written by hand, from general knowledge.

use std::fmt::Write as _;

use addrs_translit::transliterate;
use icu_normalizer::ComposingNormalizerBorrowed;

fn form(language: Option<&str>, country: Option<&str>, text: &str) -> String {
    transliterate(text, language, country).unwrap_or_else(|| panic!("no form: {text}"))
}

fn check(language: &str, words: &[(&str, &str)]) {
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    for (text, expected) in words {
        let expected = nfc.normalize(expected);
        assert_eq!(form(Some(language), None, text), expected, "{text}");
    }
}

#[test]
fn the_last_vowel() {
    check(
        "hi",
        &[
            ("मार्ग", "mārg"),
            ("पार्क", "pārk"),
            ("वार्ड", "vārḍ"),
            ("रोड", "rōḍ"),
            ("धर्म", "dharm"),
            ("पूर्व", "pūrv"),
            ("फिल्म", "philm"),
            ("वसंत", "vasant"),
            ("बुद्ध", "buddh"),
            ("ट्रस्ट", "ṭrasṭ"),
            // It stays after these clusters, and in `-īya`.
            ("क्षेत्र", "kṣētra"),
            ("महाराष्ट्र", "mahārāṣṭra"),
            ("शुक्ल", "śukla"),
            ("विश्व", "viśva"),
            ("राज्य", "rājya"),
            ("आचार्य", "ācārya"),
            ("कृष्ण", "kr\u{325}ṣṇa"),
            ("रत्न", "ratna"),
            ("विशेषज्ञ", "viśēṣajña"),
            ("राष्ट्रीय", "rāṣṭrīya"),
            // One letter, and signs that need the vowel.
            ("व", "va"),
            ("नं 5", "naṁ 5"),
        ],
    );
}

#[test]
fn a_digit_ends_a_word() {
    check(
        "hi",
        &[
            ("मार्ग५", "mārg5"),
            ("मार्ग5", "mārg5"),
            ("मार्ग ५/२-अ", "mārg 5/2-a"),
            ("मार्ग।", "mārg."),
            ("वार्ड॰ ५", "vārḍ. 5"),
            ("Sector ५, मार्ग १२", "Sector 5, mārg 12"),
        ],
    );
}

#[test]
fn streets_buildings_and_titles() {
    check(
        "hi",
        &[
            ("सड़क", "saṛak"),
            ("महात्मा गांधी मार्ग", "mahātmā gāndhī mārg"),
            ("जनपथ", "janpath"),
            ("राजपथ", "rājpath"),
            ("डाकघर", "ḍākghar"),
            ("इमारत", "imārat"),
            ("मंजिल", "mañjil"),
            ("सरकारी विद्यालय", "sarkārī vidyālaya"),
            ("पुस्तकालय", "pustakālaya"),
            ("लोकसभा", "lōksabhā"),
            ("विधानसभा", "vidhānsabhā"),
            ("अस्पताल", "aspatāl"),
            ("ताजमहल", "tājmahal"),
            ("राजभवन", "rājbhavan"),
            ("सेवासदन", "sēvāsadan"),
            ("रामचरण", "rāmcaraṇ"),
            ("तिरुपति", "tirupati"),
            ("गणपति", "gaṇpati"),
            ("छत्रपति", "chatrapati"),
            ("राष्ट्रपति", "rāṣṭrapati"),
            ("श्रीमती", "śrīmatī"),
            ("सरस्वती", "sarasvatī"),
            // English words, with a vowel dropped after a cluster.
            ("अपार्टमेंट", "apārṭmēṇṭ"),
            ("गेस्टहाउस", "gēsṭhāus"),
            ("ट्रान्सपोर्ट", "ṭrānspōrṭ"),
        ],
    );
}

#[test]
fn places() {
    check(
        "hi",
        &[
            ("जयपुर", "jaypur"),
            ("लखनऊ", "lakhnaū"),
            ("कानपुर", "kānpur"),
            ("राजस्थान", "rājasthān"),
            ("रामनगर", "rāmnagar"),
            ("गांधीनगर", "gāndhīnagar"),
            ("धर्मपुरी", "dharmpurī"),
            ("अलीगढ़", "alīgaṛh"),
            ("सरदारशहर", "sardārśahar"),
            ("महानगरपालिका", "mahānagarpālikā"),
            ("भक्तपुर", "bhaktapur"),
            // A vowel after `v` is silent only before a stop of the throat or
            // the lips.
            ("शिवपुर", "śivpur"),
            ("शिवगंज", "śivgañj"),
            ("देवघर", "dēvghar"),
            ("अमरावती", "amrāvatī"),
            // Exceptions.
            ("वाराणसी", "vārāṇasī"),
            ("हिमालय", "himālaya"),
            ("केरल", "kērala"),
            ("भारतीय", "bhāratīya"),
        ],
    );
    check(
        "mr",
        &[
            (
                "छत्रपती शिवाजी महाराज मार्ग",
                "chatrapatī śivājī mahārāj mārg",
            ),
            ("सोलापूर", "sōlāpūr"),
            ("जळगाव", "jaḷgāv"),
            ("बारामती", "bārāmatī"),
            ("पंढरपूर", "paṇḍharpūr"),
            ("परभणी", "parbhaṇī"),
            // People write `-alay` as often as `-alaya` in Marathi.
            ("विद्यालय", "vidyālay"),
            ("पुस्तकालय", "pustakālay"),
            ("मेघालय", "mēghālaya"),
        ],
    );
}

/// Nepali keeps the vowel after `h`, and before a consonant with `i`.
#[test]
fn nepali() {
    check(
        "ne",
        &[
            ("मार्ग", "mārg"),
            ("काठमाडौं", "kāṭhmāḍauṁ"),
            ("भक्तपुर", "bhaktapur"),
            ("पोखरी", "pōkharī"),
            ("कार्यालय", "kāryālaya"),
            ("शहरी", "śaharī"),
            ("विराटनगर", "virāṭnagar"),
            ("वडा नं ५", "vaḍā naṁ 5"),
            ("पोखरा", "pōkharā"),
            ("इटहरी", "iṭaharī"),
            ("उपमहानगरपालिका", "upamahānagarpālikā"),
        ],
    );
    check("hi", &[("पोखरी", "pōkhrī"), ("शहरी", "śahrī")]);
    // Also in Nepal, if no language says otherwise.
    assert_eq!(form(None, Some("NP"), "शहरी"), "śaharī");
    assert_eq!(form(Some("en"), Some("NP"), "शहरी"), "śaharī");
    assert_eq!(form(Some("hi"), Some("NP"), "शहरी"), "śahrī");
    assert_eq!(form(None, Some("IN"), "शहरी"), "śahrī");
    assert_eq!(form(None, None, "शहरी"), "śahrī");
}

/// Known limits: words that come out wrong, or that people write in two ways.
#[test]
fn known_limits() {
    let mut out = String::new();
    for (language, text, usual) in [
        ("hi", "धर्मशाला", "dharmshala"),
        ("hi", "कर्मचारी", "karmchari"),
        ("hi", "रायबरेली", "raebareli"),
        ("hi", "केशवराज", "keshavraj"),
        ("hi", "पोस्टमास्टर", "postmaster"),
        ("hi", "वाराणसीनगर", "varanasinagar"),
        ("mr", "महाबळेश्वरला", "mahabaleshwarla"),
        ("mr", "चिंतामणी", "chintamani"),
        ("ne", "खर्क", "kharka"),
        ("ne", "बुद्ध", "buddha"),
        ("ne", "दोलखामा", "dolakhama"),
    ] {
        let form = form(Some(language), None, text);
        writeln!(out, "{language} {text} | {form} | {usual}").expect("writes");
    }
    insta::assert_snapshot!(out);
}
