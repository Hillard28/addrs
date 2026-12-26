use std::collections::BTreeSet;
use std::fmt::Write as _;

use proptest::prelude::*;

use super::*;
use crate::tokenize;

/// Escapes what cannot be seen, but not quotes.
pub(super) fn visible(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if matches!(c, '\'' | '"') {
            out.push(c);
        } else {
            out.extend(c.escape_debug());
        }
    }
    out
}

/// The normalized text cut where the stored range changes.
pub(super) fn mapped(normalized: &Normalized) -> Vec<(&str, StoredRange)> {
    let mut out: Vec<(Range<usize>, StoredRange)> = Vec::new();
    for (at, c) in normalized.text().char_indices() {
        let range = at..at + c.len_utf8();
        let stored = normalized.stored_range(range.clone()).expect("is mapped");
        match out.last_mut() {
            Some((last, from)) if *from == stored => last.end = range.end,
            _ => out.push((range, stored)),
        }
    }
    let text = |range: Range<usize>| &normalized.text()[range];
    out.into_iter()
        .map(|(range, stored)| (text(range), stored))
        .collect()
}

/// One entry per input: the string, its normalized form, and each part that
/// changed with its stored range in code points.
fn render(inputs: &[&str]) -> String {
    let mut out = String::new();
    for input in inputs {
        let normalized = normalize(input);
        writeln!(
            out,
            "{}\n    {}",
            visible(input),
            visible(normalized.text())
        )
        .expect("writes");
        for (text, stored) in mapped(&normalized) {
            let from = &input[stored.bytes];
            if from != text {
                let (from, text) = (visible(from), visible(text));
                writeln!(out, "      {:?} [{from}] -> [{text}]", stored.chars).expect("writes");
            }
        }
    }
    out
}

/// One entry per input: the string, then its normalized tokens.
fn render_tokens(inputs: &[&str]) -> String {
    let mut out = String::new();
    for input in inputs {
        write!(out, "{}\n   ", visible(input)).expect("writes");
        for token in normalize_tokens(input, &tokenize(input)).iter() {
            write!(out, " [{}]", visible(token)).expect("writes");
        }
        out.push('\n');
    }
    out
}

/// The match form as the dictionary schema defines it, on the whole string.
fn match_form(text: &str) -> String {
    let nfkc = ComposingNormalizerBorrowed::new_nfkc();
    let visible: String = text.chars().filter(|&c| !is_ignored(c)).collect();
    let visible = visible.replace(['\u{B4}', '\u{1FFD}'], "'");
    let folded = CaseMapper::new()
        .fold_string(&nfkc.normalize(&visible))
        .into_owned();
    let mut folded = folded.replace('ı', "i");
    while folded.contains("i\u{307}") {
        folded = folded.replace("i\u{307}", "i");
    }
    let mut out = String::new();
    for c in nfkc.normalize(&folded).chars() {
        let c = match c {
            '`' | 'ʹ' | 'ʻ' | 'ʼ' | 'ʽ' | 'ˈ' | '׳' | '‘' | '’' | '‛' | '′' => '\'',
            '־' | '‐' => '-',
            c => c,
        };
        if !c.is_whitespace() {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out
}

#[test]
fn compatibility_forms() {
    insta::assert_snapshot!(render(&[
        "１２３ Ｍａｉｎ",
        "ﬁeld oﬃce",
        "①②",
        "⑳",
        "Ⓐ",
        "№5",
        "2ª",
        "5²",
        "㈱山田",
        "ｱﾊﾟｰﾄ",
        "か\u{3099}き",
        "゛",
        "12½",
        "⒈",
        "10℀",
        "ﷺ",
    ]));
}

#[test]
fn case_folding() {
    insta::assert_snapshot!(render(&[
        "Main St",
        "Straße",
        "STRASSE",
        "STRAẞE",
        "ΟΔΟΣ",
        "οδός",
        "ᾳ",
        "ŉ",
        "E\u{301}glise",
        "УЛ. ЛЕНИНА",
    ]));
}

/// `İ`, `I`, `i` and `ı` are one letter. `SOKAGI` still differs from `sokağı`
/// by its `ğ`.
#[test]
fn dotted_and_dotless_i() {
    insta::assert_snapshot!(render(&[
        "İSTANBUL",
        "ISTANBUL",
        "istanbul",
        "SOKAĞI",
        "SOKAGI",
        "sokağı",
        "i\u{307}",
        "ı\u{307}\u{307}",
        "ı\u{301}",
        "\u{1D6A4}",
        // The dot is not directly after the i.
        "į\u{307}",
    ]));
    for spellings in [
        ["İSTANBUL", "ISTANBUL", "istanbul"],
        ["CADDESİ", "CADDESI", "caddesi"],
        ["SOKAĞI", "sokağı", "SOKAĞİ"],
    ] {
        let forms = spellings.map(|spelling| normalize(spelling).text().to_owned());
        assert!(forms.iter().all(|form| *form == forms[0]), "{forms:?}");
    }
}

/// Dropped, except the zero width non-joiner and joiner, and the variation
/// selector, which belongs to the character before it.
#[test]
fn invisible_characters() {
    insta::assert_snapshot!(render(&[
        "Haupt\u{AD}straße",
        "\u{200F}רחוב",
        "רחוב\u{200F} \u{200E}הרצל",
        "Main\u{200B}St",
        "\u{FEFF}Main",
        "\u{202B}שד\u{202C}\u{2066}5\u{2069}",
        "\u{61C}\u{2060}",
        // What is on either side of one is normalized together.
        "e\u{AD}\u{301}",
        "ㄱ\u{200B}ㅏ",
        "é \u{200F} é",
        "خیابان\u{200C}ها",
        "क्\u{200D}ष",
        "葛\u{E0100}城市",
    ]));
}

#[test]
fn invisible_characters_by_token() {
    insta::assert_snapshot!(render_tokens(&[
        "Haupt\u{AD}straße 5",
        "רחוב \u{200F}הרצל",
        "Main\u{200B}St",
        "\u{FEFF}",
    ]));
    let text = "a \u{200F}b";
    let normalized = normalize_tokens(text, &tokenize(text));
    assert_eq!(normalized.get(2), Some(""));
    assert_eq!(normalized.range(2), Some(2..2));
    assert_eq!(normalized.normalized().stored_range(2..2), None);
    let after = normalized.normalized().stored_range(2..3);
    assert_eq!(after.map(|stored| stored.chars), Some(3..4));
}

#[test]
fn whitespace() {
    insta::assert_snapshot!(render(&[
        "a  b",
        "a \t b",
        "a\tb",
        "a\r\nb",
        "東京\u{3000}\u{3000}港区",
        "é \u{A0}é",
        "  a  ",
        "é  ´",
        "é  ¨",
        "\n\u{301}",
        "\u{2028}",
    ]));
}

/// The last lines are what stays: dashes, quotation marks and letters.
#[test]
fn apostrophes_and_hyphens() {
    insta::assert_snapshot!(render(&[
        "O`Connell O´Connell O\u{1FFD}Connell",
        "Int‘l Int’l Int‛l Int′l Int＇l",
        "skrynʹka Oʻahu Intʼl ʽ ˈ",
        "L`É",
        "רח׳ בן־יהודה",
        "Nord‐Est Nord\u{2011}Est Nord－Est",
        // What NFKC gives is replaced too.
        "5″ ŉ \u{1FEF}",
        "´\u{301}",
        "12–14 a—b −5",
        "‚x‘ ‹x› ꞌ ʾ ʿ",
    ]));
}

/// U+0345 is a mark that case folding turns into a letter. The marks after it
/// are still sorted with those before it.
#[test]
fn marks_after_one_that_folds_to_a_letter() {
    let text = "\u{FC5E}\u{AD}\u{345}\u{1ADE}\u{FF9E}";
    let normalized = normalize(text);
    assert_eq!(normalized.text(), " \u{3099}\u{64C}\u{651}\u{1ADE}\u{3B9}");
    assert_eq!(normalized.text(), match_form(text));
    assert_eq!(normalize(normalized.text()).text(), normalized.text());
    let stored = normalized.stored_range(0..normalized.text().len());
    assert_eq!(stored.map(|stored| stored.chars), Some(0..5));
}

/// Of every code point: composed or not, the match form is the same, and
/// normalizing it again changes nothing.
#[test]
fn every_code_point_is_stable() {
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    for c in char::MIN..=char::MAX {
        let mut buffer = [0; 4];
        let text: &str = c.encode_utf8(&mut buffer);
        let normalized = normalize(text);
        assert_eq!(
            normalize(&nfc.normalize(text)).text(),
            normalized.text(),
            "{c:?}"
        );
        assert_eq!(
            normalize(normalized.text()).text(),
            normalized.text(),
            "{c:?}"
        );
    }
}

/// Clusters that are normalized together with the one before them.
#[test]
fn hangul_letters() {
    insta::assert_snapshot!(render(&[
        "ㄱㅏ",
        "\u{FFA1}\u{FFC2}\u{FFA4}동",
        "\u{1112}\u{1161}\u{11AB}",
        "가ㄳ",
        "㉠ㅏ",
        "ㄱㄴ",
    ]));
}

#[test]
fn fractions_by_token() {
    insta::assert_snapshot!(render_tokens(&[
        "12½ Main St",
        "12 ½ Main St",
        "12 1/2 Main St",
        "12 1／2 Main St",
        "12 1⁄2 Main St",
        "#½",
        "⅟5",
        // Not a number, so its fraction slash stays.
        "1⁄2B",
    ]));
}

#[test]
fn tokens() {
    insta::assert_snapshot!(render_tokens(&[
        "Große  Straße 12Ａ",
        "Ｎ．Ｗ． 5th",
        "№5",
        "サンプル㌔5",
        // One syllable when normalized as one string, two tokens here.
        "㉠ㅏ",
    ]));
}

#[test]
fn stored_ranges() {
    let normalized = normalize("aﬁß");
    assert_eq!(normalized.text(), "afiss");
    let chars = |range| normalized.stored_range(range).map(|stored| stored.chars);
    assert_eq!(chars(0..5), Some(0..3));
    // Part of a character's normalized form maps to all of it.
    assert_eq!(chars(2..3), Some(1..2));
    assert_eq!(chars(2..4), Some(1..3));
    // Empty, out of bounds, reversed.
    assert_eq!(chars(1..1), None);
    assert_eq!(chars(4..6), None);
    #[expect(clippy::reversed_empty_ranges)]
    let reversed = 3..1;
    assert_eq!(chars(reversed), None);
    // Inside a character.
    assert_eq!(normalize("é").stored_range(0..1), None);
    assert_eq!(normalize("").stored_range(0..0), None);

    let normalized = normalize("AB  c");
    assert_eq!(normalized.text(), "ab c");
    let bytes = |range| normalized.stored_range(range).map(|stored| stored.bytes);
    assert_eq!(bytes(1..2), Some(1..2));
    assert_eq!(bytes(2..3), Some(2..4));
    assert_eq!(bytes(3..4), Some(4..5));

    // A dropped character is in the range of what is around it, but not in
    // that of either side.
    let normalized = normalize("\u{200F}a\u{AD}ß\u{200F}");
    assert_eq!(normalized.text(), "ass");
    let chars = |range| normalized.stored_range(range).map(|stored| stored.chars);
    assert_eq!(chars(0..1), Some(1..2));
    assert_eq!(chars(1..3), Some(3..4));
    assert_eq!(chars(0..3), Some(1..4));
}

#[test]
fn token_ranges() {
    let text = "É 12½";
    let tokens = tokenize(text);
    let normalized = normalize_tokens(text, &tokens);
    assert_eq!(normalized.get(3), Some("1/2"));
    assert_eq!(normalized.get(4), None);
    let range = normalized.range(3).expect("is a token");
    let stored = normalized.normalized().stored_range(range);
    assert_eq!(stored.map(|stored| stored.chars), Some(4..5));
    // Tokens of another string give empty strings or other text, no panic.
    let other = normalize_tokens("é", &tokens);
    assert_eq!(other.iter().collect::<Vec<_>>(), ["é", "", "", ""]);
}

/// Text made of what the code treats specially, so that random strings
/// reach it often.
fn tricky() -> impl Strategy<Value = String> {
    const PARTS: &[&str] = &[
        "a",
        "A",
        "St",
        "I",
        "İ",
        "ı",
        "i",
        "į",
        "\u{307}",
        "ß",
        "ẞ",
        "Σ",
        "ς",
        "ᾳ",
        "ŉ",
        "é",
        "e",
        "5",
        "５",
        "½",
        "⁄",
        "①",
        "№",
        "ﬁ",
        "ﷺ",
        "\u{FC5E}",
        "㈱",
        "ｶ",
        "ﾞ",
        "か",
        "゛",
        "ㄱ",
        "ㅏ",
        "ㄳ",
        "가",
        "각",
        "㉠",
        "\u{FFA1}",
        "\u{FFC2}",
        "\u{FFA3}",
        "\u{1112}",
        "\u{1161}",
        "\u{11AB}",
        "\u{301}",
        "\u{323}",
        "\u{345}",
        "\u{3099}",
        "\u{1ADE}",
        "\u{1D165}",
        "\u{9C7}",
        "\u{9BE}",
        "´",
        "\u{1FFD}",
        "`",
        "’",
        "ʼ",
        "″",
        "׳",
        "‐",
        "־",
        "–",
        " ",
        "  ",
        "\t",
        "\r",
        "\n",
        "\r\n",
        "\u{A0}",
        "\u{3000}",
        "\u{2028}",
        "\u{AD}",
        "\u{200B}",
        "\u{200C}",
        "\u{200D}",
        "\u{200F}",
        "\u{600}",
        "👩",
        "🇺",
        "\u{0}",
        ".",
        "/",
        "#",
        "-",
    ];
    proptest::collection::vec(proptest::sample::select(PARTS), 0..12).prop_map(|p| p.concat())
}

pub(super) fn any_text() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => tricky(),
        1 => proptest::collection::vec(any::<char>(), 0..24).prop_map(String::from_iter),
        1 => any::<String>(),
        1 => "[ -~\t\r\n]{0,24}",
    ]
}

/// Each normalized character maps to a stored range on grapheme cluster
/// boundaries, in order; together they cover the stored string, except for
/// dropped characters.
pub(super) fn check_map(text: &str, normalized: &Normalized) -> Result<(), TestCaseError> {
    let boundaries: BTreeSet<usize> = GraphemeClusterSegmenter::new().segment_str(text).collect();
    let mut last = StoredRange {
        chars: 0..0,
        bytes: 0..0,
    };
    for (_, stored) in mapped(normalized) {
        let gap = text.get(last.bytes.end..stored.bytes.start);
        let gap = gap.expect("ranges are in order");
        prop_assert!(gap.chars().all(is_ignored), "{gap:?} is not mapped");
        prop_assert_eq!(stored.chars.start, last.chars.end + gap.chars().count());
        prop_assert!(boundaries.contains(&stored.bytes.start));
        prop_assert!(boundaries.contains(&stored.bytes.end));
        let part = text.get(stored.bytes.clone()).expect("is in the text");
        prop_assert_eq!(part.chars().count(), stored.chars.len());
        prop_assert!(!part.is_empty());
        last = stored;
    }
    let rest = text.get(last.bytes.end..).expect("is in the text");
    prop_assert!(rest.chars().all(is_ignored), "{rest:?} is not mapped");
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn equals_the_match_form_of_the_whole_string(text in any_text()) {
        let normalized = normalize(&text);
        prop_assert_eq!(normalized.text(), match_form(&text));
    }

    #[test]
    fn is_idempotent(text in any_text()) {
        let once = normalize(&text);
        let twice = normalize(once.text());
        prop_assert_eq!(twice.text(), once.text());
    }

    #[test]
    fn map_is_in_order_on_grapheme_boundaries(text in any_text()) {
        check_map(&text, &normalize(&text))?;
        check_map(&text, normalize_tokens(&text, &tokenize(&text)).normalized())?;
    }

    /// The fast path gives what the general one does, map included.
    #[test]
    fn ascii_fast_path_changes_nothing(text in "[ -~\t\r\n\u{0}\u{B}\u{1F}]{0,24}") {
        let mut slow = Normalized::default();
        Appender::new(&mut slow, 0, 0, FRACTION_SLASH).append_clusters(&text);
        let fast = normalize(&text);
        prop_assert_eq!(fast.text(), slow.text());
        prop_assert_eq!(mapped(&fast), mapped(&slow));
    }

    /// What `normalize_tokens` guarantees: each token is normalized on its
    /// own, and only the fraction slash of numbers differs.
    #[test]
    fn tokens_are_normalized_on_their_own(text in any_text()) {
        let tokens = tokenize(&text);
        let normalized = normalize_tokens(&text, &tokens);
        prop_assert_eq!(normalized.iter().count(), tokens.len());
        for (index, token) in tokens.iter().enumerate() {
            let alone = normalize(token.text(&text).expect("is in the text"));
            let expected = if token.kind == TokenKind::Number {
                alone.text().replace(FRACTION_SLASH, "/")
            } else {
                alone.text().to_owned()
            };
            prop_assert_eq!(normalized.get(index), Some(expected.as_str()));
            let stored = normalized
                .range(index)
                .and_then(|range| normalized.normalized().stored_range(range));
            // The token without the dropped characters at its ends.
            let stored_text = token.text(&text).expect("is in the text");
            let visible = stored_text.trim_matches(is_ignored);
            prop_assert_eq!(visible.is_empty(), stored.is_none());
            prop_assert_eq!(visible.is_empty(), expected.is_empty());
            if let Some(stored) = stored {
                prop_assert_eq!(text.get(stored.bytes.clone()), Some(visible));
                let before = stored_text.len() - stored_text.trim_start_matches(is_ignored).len();
                prop_assert_eq!(stored.bytes.start, token.bytes.start + before);
            }
        }
    }
}

/// 64-bit FNV-1a: short, and the same on every platform and Rust version.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    /// Adds a text and its end, so that ("ab", "c") and ("a", "bc") differ.
    fn add(&mut self, text: &str) {
        for byte in text.bytes().chain([0xFF]) {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// A hash of the match form of every code point, and of what decides how
/// characters combine.
///
/// A new letter that is composed of older ones is its own match form before
/// and after the Unicode version that adds it; what changes is the match form
/// of its parts written one after the other. The decompositions and combining
/// classes show that. The texts at the end are for the rules of this module
/// that no single character shows.
fn match_form_hash() -> u64 {
    let nfd = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd();
    let ccc = CanonicalCombiningClassMapBorrowed::new();
    let mut hash = Fnv::new();
    let mut buffer = [0; 4];
    for c in '\0'..=char::MAX {
        let text = c.encode_utf8(&mut buffer);
        hash.add(normalize(text).text());
        hash.add(&nfd.normalize(text));
        hash.add(&ccc.get_u8(c).to_string());
        hash.add(if c.is_whitespace() { "space" } else { "" });
    }
    for text in [
        "I\u{307}",
        "ı\u{307}\u{307}",
        "i\u{323}\u{307}",
        "e\u{301}\u{323}",
        "ㄱㅏㄴ",
        "a \t\u{A0}b",
        " a ",
        "12½",
        "ΟΔΟΣ",
        "e\u{AD}\u{301}",
        "a\u{AD}\u{345}\u{301}\u{3099}",
        "\u{FC5E}\u{AD}\u{345}\u{1ADE}\u{FF9E}",
        "O´C`’‐",
    ] {
        hash.add(normalize(text).text());
    }
    hash.0
}

/// If this fails, the match form of some text has changed. Lookup files built
/// before the change would miss phrases, so raise [`MATCH_FORM_VERSION`] and
/// add its hash to the list. Never change the hash of an existing version.
#[test]
fn match_form_changes_need_a_new_version() {
    const HASHES: &[(u32, u64)] = &[
        (1, 0xa8c1_5a28_2c87_2d1d),
        (2, 0x0942_b053_41de_393d),
        (3, 0xcf71_d22d_090b_65bb),
    ];
    let (version, expected) = *HASHES.last().expect("has version 1");
    assert_eq!(version, MATCH_FORM_VERSION, "add the new version's hash");
    let hash = match_form_hash();
    assert_eq!(
        hash, expected,
        "the match form has changed ({hash:#018x}): raise MATCH_FORM_VERSION"
    );
}

#[test]
fn typed_apostrophes_are_those_that_the_match_form_writes_as_one() {
    for c in '\0'..=char::MAX {
        let is_written = normalize(c.encode_utf8(&mut [0; 4])).text() == "'";
        assert_eq!(is_typed_apostrophe(c), is_written, "{c:?}");
    }
}
