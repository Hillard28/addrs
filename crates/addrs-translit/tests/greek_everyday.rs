//! The everyday spelling of Greek, which `transliterate_both` gives next to the
//! standard one. The decision log has the counts behind each choice, in "Everyday
//! Greek: one more spelling, chosen by counts".

use addrs_translit::{Latin, Table, tables, transliterate, transliterate_both};
use icu_normalizer::DecomposingNormalizerBorrowed;
use proptest::prelude::*;

fn both(text: &str) -> Latin {
    let latin = transliterate_both(text, Some("el"), None);
    latin.unwrap_or_else(|| panic!("no form: {text}"))
}

/// The everyday spelling, which is the usual one if there is no other.
fn everyday(text: &str) -> String {
    let latin = both(text);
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

/// In the case of the text, in small letters and in capitals, each also
/// decomposed.
#[track_caller]
fn assert_everyday(names: &[(&str, &str)]) {
    for &(text, latin) in names {
        for (text, latin) in [
            (text.to_owned(), latin.to_owned()),
            (text.to_lowercase(), latin.to_lowercase()),
            (text.to_uppercase(), latin.to_uppercase()),
        ] {
            assert_eq!(everyday(&text), latin, "{text}");
            let decomposed = DecomposingNormalizerBorrowed::new_nfd().normalize(&text);
            assert_eq!(everyday(&decomposed), latin, "{text}, decomposed");
        }
    }
}

fn table(name: &str) -> &'static Table {
    let table = tables().iter().find(|table| table.name() == name);
    table.expect("is there")
}

#[test]
fn both_spellings_of_the_issue() {
    for (text, usual, other) in [
        ("Ηράκλειο", "Irakleio", "Iraklio"),
        ("Πειραιάς", "Peiraias", "Pireas"),
        ("Κύπρου", "Kyprou", "Kiprou"),
        ("Χαλκιδική", "Chalkidiki", "Halkidiki"),
    ] {
        let latin = both(text);
        assert_eq!(plain(&latin.usual.text), usual);
        assert_eq!(
            transliterate(text, Some("el"), None),
            Some(latin.usual.text)
        );
        assert_eq!(latin.other.expect("has another").text, other);
    }
}

#[test]
fn what_differs_from_the_standard() {
    assert_everyday(&[
        ("Ειρήνης Ηρακλείου", "Irinis Irakliou"),
        ("Αιγαίου Παλαιολόγου", "Egeou Paleologou"),
        ("Οινόης Ομονοίας", "Inois Omonias"),
        ("Υψηλάντη Σμύρνης", "Ipsilanti Smirnis"),
        ("Αγγέλου Συγγρού", "Aggelou Siggrou"),
        ("Μπότσαρη Μπουμπουλίνας", "Mpotsari Mpoumpoulinas"),
    ]);
}

/// `μπ` is mp wherever it is. In the standard spelling it is b at the edges of a
/// word and next to a number.
#[test]
fn m_and_p_at_the_edges() {
    for (text, standard, other) in [
        ("Λαμπράκη", "Lampraki", "Lampraki"),
        ("Κλουμπ", "Kloub", "Kloump"),
        ("ΕΜΠ", "EB", "EMP"),
        ("5μπ", "5b", "5mp"),
        ("μπ5", "b5", "mp5"),
    ] {
        assert_eq!(plain(&both(text).usual.text), standard, "{text}");
        assert_eq!(everyday(text), other, "{text}");
    }
}

#[test]
fn what_stays_as_in_the_standard() {
    assert_everyday(&[
        ("Χανιά Χίος Αχαρνών", "Chania Chios Acharnon"),
        ("Θάσος Κηφισίας", "Thasos Kifisias"),
        ("Λαμπράκη", "Lampraki"),
        ("Ντίνα Κέντρο", "Ntina Kentro"),
        ("Γκύζη Λαγκαδά", "Gkizi Lagkada"),
        ("Άγχος Σφίγξ", "Anchos Sfinx"),
        ("Σταύρου Λεύκη Εύβοια Ηύρα", "Stavrou Lefki Evvia Ivra"),
        ("Βουλή Ουζερί", "Vouli Ouzeri"),
        ("Ψαρά", "Psara"),
    ]);
}

/// Whole words only: most people write their genitives with ch.
#[test]
fn halkidiki_and_hersonissos() {
    for (text, expected) in [
        // With and without the accent, each in three cases of letters.
        ("χαλκιδική", "halkidiki"),
        ("Χαλκιδική", "Halkidiki"),
        ("ΧΑΛΚΙΔΙΚΉ", "HALKIDIKI"),
        ("χαλκιδικη", "halkidiki"),
        ("Χαλκιδικη", "Halkidiki"),
        ("ΧΑΛΚΙΔΙΚΗ", "HALKIDIKI"),
        ("χερσόνησος", "hersonissos"),
        ("Χερσόνησος", "Hersonissos"),
        ("ΧΕΡΣΌΝΗΣΟΣ", "HERSONISSOS"),
        ("χερσονησος", "hersonissos"),
        ("Χερσονησος", "Hersonissos"),
        ("ΧΕΡΣΟΝΗΣΟΣ", "HERSONISSOS"),
        // Typed with the wrong sigma.
        ("χερσόνησοσ", "hersonissos"),
        ("Χερσονησοσ", "Hersonissos"),
        ("Νέα Μουδανιά,Χαλκιδική 5", "Nea Moudania,Halkidiki 5"),
        // The genitives, and longer words.
        ("Χαλκιδικής", "Chalkidikis"),
        ("χαλκιδικης", "chalkidikis"),
        ("ΧΑΛΚΙΔΙΚΗΣ", "CHALKIDIKIS"),
        ("Χερσονήσου", "Chersonisou"),
        ("χερσονησου", "chersonisou"),
        ("ΧΕΡΣΟΝΗΣΟΥ", "CHERSONISOU"),
        ("Μεγαλοχερσόνησος", "Megalochersonisos"),
    ] {
        assert_eq!(everyday(text), expected, "{text}");
        let decomposed = DecomposingNormalizerBorrowed::new_nfd().normalize(text);
        assert_eq!(everyday(&decomposed), expected, "{text}, decomposed");
    }
}

/// Two vowels are read apart with a diaeresis on the second or an accent on the
/// first.
#[test]
fn vowels_read_apart() {
    for (text, expected) in [
        ("Μαΐου ΜΑΪΟΥ Καϊμακλί", "Maiou MAIOU Kaimakli"),
        ("Σεΐχ Βοϊδοκοιλιά", "Seich Voidokilia"),
        ("Ταϋγέτου Ταΰγετος", "Taigetou Taigetos"),
        ("τσάι ρόιδο", "tsai roido"),
        ("άυλος Διυλιστηρίων", "ailos Diilistirion"),
        // Old accents and breathings.
        ("Ἅγιος Ἰωάννης, Αἰγαῖον", "Agios Ioannis, Egeon"),
        ("Εὐαγγελιστρίας", "Evaggelistrias"),
        ("Αγ. Κων/νου 5Α, Παπαµιχαήλ", "Ag. Kon/nou 5A, Papamichail"),
    ] {
        assert_eq!(everyday(text), expected, "{text}");
    }
}

#[test]
fn texts_without_another_spelling() {
    // The same, letter for letter.
    assert_eq!(both("Αγ.").other, None);
    assert_eq!(transliterate_both("Main St 5", Some("el"), None), None);
    // Whatever the language: the script is enough.
    let latin = transliterate_both("Πειραιάς", None, Some("GR")).expect("has a form");
    assert_eq!(latin.other.expect("has another").text, "Pireas");
}

#[test]
fn the_license() {
    let license = "(MIT OR Apache-2.0) AND Unicode-3.0";
    assert_eq!(table("greek-everyday").license(), license);
    assert_eq!(table("greek").license(), "Unicode-3.0");
}

proptest! {
    /// Both tables read the same letters: a text has the everyday spelling
    /// whenever it has the standard one.
    #[test]
    fn both_tables_read_the_same(
        text in "[\u{370}-\u{3FF}\u{1F00}-\u{1FFF}\u{300}-\u{345}µ5 .-]{0,12}",
    ) {
        let left = |name: &str| {
            let latin = table(name).transliterate(&text);
            let is_greek = |c: &char| {
                c.is_alphabetic() && matches!(c, '\u{370}'..='\u{3FF}' | '\u{1F00}'..='\u{1FFF}')
            };
            latin.chars().filter(is_greek).collect::<String>()
        };
        prop_assert_eq!(left("greek"), left("greek-everyday"), "{}", text);
    }

    /// Without the letters that the two write differently, only the marks differ.
    #[test]
    fn the_other_letters_are_the_same(
        text in "[αάβγδεέζηήθικλμνξοόρσςτφχψωώΑΒΔΕΖΗΘΚΛΜΝΞΟΡΣΤΦΧΨΩ ]{1,12}",
    ) {
        let differs = ["αι", "ει", "οι", "Οι", "Αι", "Ει", "γγ"];
        prop_assume!(!differs.iter().any(|two| text.contains(two)));
        let usual = plain(&table("greek").transliterate(&text));
        prop_assert_eq!(usual, table("greek-everyday").transliterate(&text), "{}", text);
    }
}
