use std::collections::BTreeSet;
use std::fmt::Write as _;

use icu_properties::CodePointMapData;
use icu_properties::props::GeneralCategory;
use proptest::prelude::*;

use super::*;

/// One line per input: the string, then its tokens other than whitespace,
/// each with its kind.
fn render(inputs: &[&str]) -> String {
    let mut out = String::new();
    for input in inputs {
        write!(out, "{}\n   ", visible(input)).expect("writes");
        for token in tokenize(input) {
            if token.kind != TokenKind::Whitespace {
                let text = token.text(input).expect("range is in the text");
                write!(out, " [{}]{}", visible(text), short(token.kind)).expect("writes");
            }
        }
        out.push('\n');
    }
    out
}

/// Escapes what cannot be seen, but not quotes.
fn visible(text: &str) -> String {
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

fn short(kind: TokenKind) -> &'static str {
    match kind {
        TokenKind::Word => "word",
        TokenKind::Number => "num",
        TokenKind::Alphanumeric => "alnum",
        TokenKind::Ideograph => "ideo",
        TokenKind::Punctuation => "punct",
        TokenKind::Symbol => "sym",
        TokenKind::Whitespace => "space",
        TokenKind::Other => "other",
    }
}

/// The tokens other than whitespace.
fn words(text: &str) -> Vec<&str> {
    tokenize(text)
        .iter()
        .filter(|token| token.kind != TokenKind::Whitespace)
        .filter_map(|token| token.text(text))
        .collect()
}

#[test]
fn periods() {
    insta::assert_snapshot!(render(&[
        "N.W.",
        "N.W. 5th Ave",
        "123 N.W 5th Ave",
        "P.O. Box 12",
        "P.O.Box 12",
        "U.S.A",
        "N. Main St.",
        "St.Louis",
        "St. Louis",
        "Main St.N.W.",
        "J.Smith",
        "J.R.Smith",
        "Ph.D.",
        "No.5",
        "Km 3.5",
        "Bldg.A",
        "12.B",
        "C.P.75001",
        "n.º 5",
        "Main St...",
    ]));
}

#[test]
fn slashes_and_fractions() {
    insta::assert_snapshot!(render(&[
        "12 1/2 Main St",
        "12-1/2 Main St",
        "12  3/4 Main St",
        "12½ Main St",
        "12 ½ Main St",
        "12 1⁄2 Main St",
        "1/2",
        "1/2 Smith St",
        "5/12 Smith St",
        "12 5/12 Smith St",
        "12 2/1 Main St",
        "12 0/2 Main St",
        "12 1/2B Main St",
        "12 1/2/3",
        "12, 1/2 Main St",
        "12\n1/2 Main St",
        "12 - 1/2 Main St",
        "12B 1/2 Main St",
        "Main 1/2",
        "c/o Smith",
        "12/4B",
        // The known limit: this can be unit 3, then unit 1, number 2.
        "Unit 3 1/2 Smith St",
    ]));
}

#[test]
fn number_signs() {
    insta::assert_snapshot!(render(&[
        "#5", "#4B", "#B", "# 5", "Apt#5", "Apt #5", "4B#5", "5#301", "5#楼", "#A.B. 5", "#5,7",
        "##5", "№5", "Nº5",
    ]));
}

#[test]
fn numbers_letters_and_hyphens() {
    insta::assert_snapshot!(render(&[
        "4B",
        "5th Ave",
        "12-14",
        "12-14B",
        "B-1050 Brussels",
        "10115-1234",
        "12,75001 Paris",
        "1,234",
        "12;14",
        "5'10",
        "10:30",
        "Ⅳ",
        "①",
        "10²",
    ]));
}

#[test]
fn full_width_follows_ascii() {
    insta::assert_snapshot!(render(&[
        "１２３",
        "４Ｂ",
        "＃５",
        "５＃３０１",
        "１２ １／２",
        "１２\u{3000}１／２",
        "１２－１／２",
        "１／２",
        "１２，７５００１",
        "３．５",
        "Ｎ．Ｗ．",
        "Ｓｔ．Ｌｏｕｉｓ",
    ]));
}

#[test]
fn latin() {
    insta::assert_snapshot!(render(&[
        "O'Brien St",
        "O’Brien St",
        "12 rue de l'Église, 75001 Paris",
        "12 rue de l’Église",
        "Rue de l'E\u{301}glise",
        "Saint-Jean-de-Luz",
        "S:t Eriksgatan 5",
        "Hauptstr.12a, 10115 Berlin",
        "Smith & Sons (rear), 4 Oak St.",
        "a_b",
        "12\u{AD}34",
    ]));
}

#[test]
fn apostrophes() {
    insta::assert_snapshot!(render(&[
        "O`Connell St",
        "L´Hospitalet",
        "O\u{1FEF}Connell O\u{1FFD}Connell",
        "O‛Connell O′Connell",
        "Ｏ｀Ｃｏｎｎｅｌｌ",
        "12 rue d`Artois",
        "Caixa d´A\u{301}gua",
        "Q`eqchi`es",
        "П′ятигори Кам`янець",
        "ג`ורג` 16",
        "가`나",
        // At the start and the end of a word.
        "`Ajman ´Arid ‛t ′t ｀t",
        "VIA NICOLA CAMILLO`",
        "Peru´ Luire‛ Cafe′ Cafe｀",
        "`Main` St",
        "´Main´ St",
        "O ´ Leary, d´ Onyar",
        // Doubled, or next to a digit.
        "O``Connell O´´Connell O`´Connell",
        "5`10 5´10 5′10 5`B B`5",
        "18°54′6″ N",
        "Ⅳ'Ⅳ Ⅳ`Ⅳ Ⅳ´Ⅳ",
        // Next to characters that can't be seen, and marks.
        "O\u{AD}`\u{AD}Connell",
        "O´\u{301}Connell",
        // With the other rules.
        "St.d`Or",
        "N.W`s",
        "#L`Alba #`5",
        "東`a",
        // The known limit: here the mark separates two words.
        "Glencoe`Road",
    ]));
}

/// Every character that the match form writes as `'` stays inside a word, like
/// `'` itself.
#[test]
fn every_apostrophe_of_the_match_form_joins_letters() {
    // Normalizing leaves unassigned and private-use characters as they are.
    let category = CodePointMapData::<GeneralCategory>::new();
    let is_assigned = |&c: &char| {
        !matches!(
            category.get(c),
            GeneralCategory::Unassigned | GeneralCategory::PrivateUse
        )
    };
    let apostrophes: Vec<char> = ('\0'..=char::MAX)
        .filter(is_assigned)
        .filter(|c| crate::normalize(c.encode_utf8(&mut [0; 4])).text() == "'")
        .collect();
    for c in [
        '\'', '`', '´', '’', '‛', '′', '\u{1FEF}', '\u{1FFD}', '｀', '＇',
    ] {
        assert!(apostrophes.contains(&c), "{c}");
    }
    for c in apostrophes {
        let text = format!("O{c}Connell");
        assert_eq!(words(&text), [&text], "{c:?}");
        if let Some(mid_letter) = chars::mid_letter_for(c) {
            assert_eq!(mid_letter.len_utf8(), c.len_utf8(), "{c:?}");
        }
    }
}

#[test]
fn cyrillic() {
    insta::assert_snapshot!(render(&[
        "ул. Ленина, д. 5, кв. 12",
        "ул.Ленина,д.5,кв.12",
        "г.Москва",
        "С.-Петербург",
        "5к2",
        "5а",
        "д.5к.2",
        "10-я линия",
        "а/я 12",
        "а.я. 12",
    ]));
}

#[test]
fn greek() {
    insta::assert_snapshot!(render(&[
        "Λεωφ. Κηφισίας 12Α, Αθήνα 115 26",
        "Λεωφ.Κηφισίας 12",
        "Τ.Θ. 1234",
        "12 1/2 Ερμού",
        "#5Α",
    ]));
}

#[test]
fn arabic() {
    insta::assert_snapshot!(render(&[
        "١٢ شارع التحرير، القاهرة",
        "ص.ب. ١٢٣",
        "١٢،٣٤",
        "١٬٢٣٤",
        "٣٫٥",
        "١٢ ١/٢ شارع",
        "٥ب",
        "شارع.التحرير",
    ]));
}

#[test]
fn hebrew() {
    insta::assert_snapshot!(render(&[
        "רח' הרצל 12",
        "רח׳ הרצל 12א",
        "ת\"ד 123",
        "ת״ד 123",
        "ת.ד. 123",
        "תל-אביב",
        "הרצל 12 1/2",
    ]));
}

#[test]
fn han_and_kana() {
    insta::assert_snapshot!(render(&[
        "東京都港区芝公園4-2-8",
        "佐々木ビル5階",
        "アパート",
        "ｱﾊﾟｰﾄ",
        "か\u{3099}き",
        "北京市朝阳区建国路88号",
        "三丁目〇番地",
        "5丁目、〒105-0011",
        "葛\u{E0100}城市",
        "㈱山田・ビル",
    ]));
}

#[test]
fn hangul() {
    insta::assert_snapshot!(render(&[
        "서울특별시 강남구 테헤란로 123",
        "테헤란로8길",
        "101동202호",
        "101동 202호",
        "A동 5층",
        "읍.면.동",
        "\u{1112}\u{1161}\u{11AB}12",
        "#101호",
    ]));
}

/// Until these scripts are split into words, each run is one token.
#[test]
fn scripts_without_spaces_are_one_token_per_run() {
    insta::assert_snapshot!(render(&[
        "ถนนสุขุมวิท 21",
        "ถนนสุขุมวิท21",
        "ນ້ຳ 5",
        "ផ្លូវ 5",
        "လမ်း ၅",
        "#ถนน",
    ]));
}

#[test]
fn unusual_characters() {
    insta::assert_snapshot!(render(&[
        "👨\u{200D}👩\u{200D}👧 🇺🇸",
        " \u{301}x",
        "\u{600}5",
        "\u{600}東",
        "\u{200B}",
        "\u{0}",
        "#\u{FE0F}\u{20E3}5",
        "क्षत्रिय मार्ग",
    ]));
}

#[test]
fn period_with_and_without_a_space_give_the_same_tokens() {
    assert_eq!(words("St.Louis"), words("St. Louis"));
    assert_eq!(words("St.Louis"), ["St", ".", "Louis"]);
    assert_eq!(words("P.O.Box"), words("P.O. Box"));
}

#[test]
fn ranges_in_code_points_and_bytes() {
    let tokens = tokenize("é \r\n東#5");
    let ranges: Vec<_> = tokens
        .iter()
        .map(|t| (t.kind, t.chars.clone(), t.bytes.clone()))
        .collect();
    assert_eq!(
        ranges,
        [
            (TokenKind::Word, 0..1, 0..2),
            (TokenKind::Whitespace, 1..4, 2..5),
            (TokenKind::Ideograph, 4..5, 5..8),
            (TokenKind::Number, 5..7, 8..10),
        ]
    );
    assert!(tokenize("").is_empty());
}

#[test]
fn digit_values() {
    for digits in [
        "0123456789",
        "０１２３４５６７８９",
        "٠١٢٣٤٥٦٧٨٩",
        "𝟎𝟏𝟐𝟑𝟒𝟓𝟔𝟕𝟖𝟗𝟘𝟙",
    ] {
        for (at, digit) in digits.chars().enumerate() {
            let expected = u32::try_from(at % 10).ok();
            assert_eq!(chars::digit_value(&digit.to_string()), expected, "{digit}");
        }
    }
    assert_eq!(chars::digit_value("½"), None);
    assert_eq!(chars::digit_value("12"), None);
    assert_eq!(chars::digit_value("a"), None);
}

/// Text made of the characters the rules look at, so that random strings
/// reach them often.
fn address_like() -> impl Strategy<Value = String> {
    const PARTS: &[&str] = &[
        "1",
        "2",
        "12",
        "5",
        "５",
        "１",
        "٣",
        "½",
        "Ⅳ",
        "a",
        "N",
        "W",
        "St",
        "é",
        "e\u{301}",
        "д",
        "ул",
        "ש",
        "ص",
        "東",
        "ー",
        "々",
        "か\u{3099}",
        "ﾊﾟ",
        "동",
        "\u{1112}\u{1161}",
        "ถนน",
        "น้ำ",
        "မ",
        ".",
        "．",
        ",",
        "，",
        "،",
        ";",
        "'",
        "’",
        "`",
        "´",
        "\u{1FFD}",
        "‛",
        "′",
        "｀",
        "\"",
        ":",
        "/",
        "／",
        "⁄",
        "-",
        "－",
        "–",
        "#",
        "＃",
        "№",
        "_",
        "&",
        " ",
        "  ",
        "\u{3000}",
        "\n",
        "\r\n",
        "\u{AD}",
        "\u{200B}",
        "\u{200D}",
        "\u{301}",
        "\u{600}",
        "\u{FE0F}",
        "👩",
        "🇺",
        "\u{0}",
    ];
    proptest::collection::vec(proptest::sample::select(PARTS), 0..16).prop_map(|p| p.concat())
}

fn any_text() -> impl Strategy<Value = String> {
    prop_oneof![
        address_like(),
        proptest::collection::vec(any::<char>(), 0..24).prop_map(String::from_iter),
        any::<String>(),
    ]
}

#[test]
fn scripts_without_spaces() {
    for c in ['路', '々', 'き', 'ー', 'ﾋ', 'ถ', 'ั', 'ລ', 'ផ', 'မ'] {
        assert!(is_unspaced(c), "{c}");
    }
    for c in ['a', '5', ' ', 'é', 'ж', '동', 'क', 'ع', '½', ',', '\u{301}'] {
        assert!(!is_unspaced(c), "{c}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    /// In order, not overlapping, covering the whole string, and on grapheme
    /// cluster boundaries, in both units.
    #[test]
    fn tokens_cover_the_text_on_grapheme_boundaries(text in any_text()) {
        let boundaries: BTreeSet<usize> =
            GraphemeClusterSegmenter::new().segment_str(&text).collect();
        let (mut char, mut byte) = (0, 0);
        for token in tokenize(&text) {
            prop_assert_eq!(token.chars.start, char);
            prop_assert_eq!(token.bytes.start, byte);
            prop_assert!(token.bytes.start < token.bytes.end);
            prop_assert!(boundaries.contains(&token.bytes.start));
            prop_assert!(boundaries.contains(&token.bytes.end));
            let part = token.text(&text).expect("range is in the text");
            prop_assert_eq!(part.chars().count(), token.chars.len());
            prop_assert_eq!(
                token.kind == TokenKind::Whitespace,
                part.chars().all(char::is_whitespace)
            );
            (char, byte) = (token.chars.end, token.bytes.end);
        }
        prop_assert_eq!(byte, text.len());
        prop_assert_eq!(char, text.chars().count());
    }

    /// The characters typed for an apostrophe give the same tokens as `’`.
    /// Without invisible characters: next to a digit, `’` can take them into
    /// another token.
    #[test]
    fn typed_apostrophes_split_like_an_apostrophe(text in address_like()) {
        let text = text.replace(['\u{AD}', '\u{200B}', '\u{600}'], "");
        let ranges = |text: &str| -> Vec<_> {
            tokenize(text).into_iter().map(|token| token.chars).collect()
        };
        let typed = |c| chars::mid_letter_for(c).is_some();
        prop_assert_eq!(ranges(&text), ranges(&text.replace(typed, "’")));
    }

    /// Han and kana are never joined to anything but their own marks.
    #[test]
    fn han_and_kana_are_single_tokens(text in any_text()) {
        for token in tokenize(&text) {
            let part = token.text(&text).expect("range is in the text");
            if chars::base(part).is_some_and(is_han_or_kana) {
                prop_assert_eq!(
                    GraphemeClusterSegmenter::new().segment_str(part).count(), 2, "{:?}", part
                );
            }
        }
    }
}
