//! The plain-ASCII form of `addrs-core` against its reference, ICU4X's
//! Latin-ASCII transform. The snapshot lists every difference; the decision
//! log has the reasons ("Accent-free and plain-ASCII forms").

use std::collections::BTreeMap;
use std::fmt::Write as _;

use addrs_core::Normalized;
use addrs_core::normalize::is_ignored;
use addrs_translit::Transliterator;
use icu_normalizer::ComposingNormalizerBorrowed;

/// ICU4X's Latin-ASCII transform.
const LATIN_ASCII: &str = "und-t-und-latn-d0-ascii";

/// What cannot be seen is escaped.
fn shown(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '"' | '\'' | '\\' => c.to_string(),
            _ if c.is_whitespace() || is_ignored(c) => c.escape_unicode().to_string(),
            _ => c.escape_debug().to_string(),
        })
        .collect()
}

/// Compares the two on every code point of the first three planes. After them
/// come only Han, tags, variation selectors and private use. Both sides are
/// put in NFC, which ours always is: ICU4X leaves a few characters, mostly
/// CJK compatibility ideographs, as they are.
#[test]
fn differences_from_icu4x() {
    let reference = Transliterator::new(LATIN_ASCII).expect("is in ICU4X's data");
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    let (mut other, mut only_icu4x) = (Vec::new(), Vec::new());
    let mut only_ours: BTreeMap<String, String> = BTreeMap::new();
    let (mut same, mut dropped) = (0, String::new());
    for c in '\0'..='\u{2FFFF}' {
        let text = c.to_string();
        let unchanged = nfc.normalize(&text);
        let ours = Normalized::visible(&text).ascii();
        let ours = ours.text();
        let theirs = reference.transliterate(&text);
        let theirs = nfc.normalize(&theirs).into_owned();
        if ours == theirs {
            same += usize::from(ours != unchanged);
        } else if is_ignored(c) {
            assert_eq!(ours, "");
            write!(dropped, " {}[{}]", shown(&text), shown(&theirs)).expect("writes");
        } else if theirs == unchanged {
            only_ours.entry(shown(ours)).or_default().push(c);
        } else if ours == unchanged {
            only_icu4x.push(format!("{c} {}", shown(&theirs)));
        } else {
            other.push(format!("{c} {} | {}", shown(&theirs), shown(ours)));
        }
    }
    let mut out = format!("changed by both, in the same way: {same} code points\n");
    writeln!(out, "\ninvisible, dropped [ICU4X]:\n{}", dropped.trim()).expect("writes");
    writeln!(out, "\nICU4X | ours:\n{}", other.join("\n")).expect("writes");
    writeln!(out, "\nchanged by ICU4X only:\n{}", only_icu4x.join("\n")).expect("writes");
    writeln!(out, "\nchanged by us only:").expect("writes");
    for (ours, chars) in only_ours {
        writeln!(out, "{ours}: {chars}").expect("writes");
    }
    insta::assert_snapshot!(out);
}

/// On whole addresses in Latin script the two agree.
#[test]
fn same_as_icu4x_on_addresses() {
    let reference = Transliterator::new(LATIN_ASCII).expect("is in ICU4X's data");
    for text in [
        "Große Straße 5, 10115 Köln",
        "12 bis, Avenue de l’Opéra – 75001 Paris",
        "ul. Świętokrzyska 14, 00-050 Łódź",
        "Nørrebrogade 12, 2200 København N",
        "Đường Nguyễn Huệ, Quận 1",
        "İstiklal Caddesi, Beyoğlu, sokağı",
        "Þórsgata 1, Reykjavík",
        "Žižkova třída 7, Plzeň",
        "e\u{301}glise 12½",
    ] {
        let ours = Normalized::visible(text).ascii();
        assert_eq!(ours.text(), reference.transliterate(text), "{text}");
    }
}
