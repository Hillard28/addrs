//! `tables/kana.toml` against ICU4X, its reference, and what it adds. The
//! differences are listed in the decision log, "Kana table: every kana gets a
//! form; six differences from ICU4X".

mod common;

use std::fmt::Write as _;

use addrs_translit::{
    Script, Transform, TransformKind, Transliterator, route, transliterate, transliterate_both,
};
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use proptest::prelude::*;

const SMALL: &str = "ァィゥェォャュョヮ";

fn table() -> Transform {
    let table = route(Script::Kana, Some("ja"), None).expect("has a route");
    assert_eq!((table.kind(), table.name()), (TransformKind::Table, "kana"));
    table
}

fn icu4x() -> Transliterator {
    Transliterator::new("ja-Latn-t-ja-hrkt-m0-bgn").expect("builds")
}

/// `ァ` to `ヺ`, and `ー`: 91 characters.
fn katakana() -> Vec<char> {
    ('ァ'..='ヺ').chain(['ー']).collect()
}

fn pairs(chars: &[char]) -> impl Iterator<Item = String> {
    let second = move |&a: &char| chars.iter().map(move |&b| String::from_iter([a, b]));
    chars.iter().flat_map(second)
}

/// A letter, apart from `ー`, which belongs to no script.
fn is_kana(c: char) -> bool {
    matches!(c,
        'ぁ'..='ゖ' | 'ゝ'..='ゟ' | 'ァ'..='ヺ' | 'ヽ'..='ヿ' | 'ㇰ'..='ㇿ' | 'ｦ'..='ｯ' | 'ｱ'..='ﾝ')
}

/// The same in hiragana, for the katakana that have one.
fn to_hiragana(text: &str) -> String {
    let shift = |c| match c {
        'ァ'..='ヶ' | 'ヽ' | 'ヾ' => {
            char::from_u32(u32::from(c) - 0x60).expect("is a character")
        }
        _ => c,
    };
    text.chars().map(shift).collect()
}

/// The same in halfwidth, for the katakana that have one.
fn to_halfwidth(text: &str) -> String {
    let nfkc = ComposingNormalizerBorrowed::new_nfkc();
    let halves: Vec<(String, char)> = ('｡'..='ﾟ')
        .map(|half| (nfkc.normalize(&half.to_string()).into_owned(), half))
        .collect();
    let nfd = DecomposingNormalizerBorrowed::new_nfd().normalize(text);
    let halve = |c: char| {
        let half = halves.iter().find(|(wide, _)| wide.starts_with(c));
        half.map_or(c, |&(_, half)| half)
    };
    nfd.chars().map(halve).collect()
}

/// What ICU4X makes of a text, apart from the listed differences. `None` if
/// it leaves a kana, or if the text has one that the table reads otherwise.
fn reference(icu4x: &Transliterator, text: &str) -> Option<String> {
    let nfkc = ComposingNormalizerBorrowed::new_nfkc();
    let wide = nfkc.normalize(text);
    // `ヴ` is v only in `ヴー`, and `ワ` with a voicing mark is not `ヷ`.
    let without_long = wide.replace("ヴー", "").replace("ゔー", "");
    if without_long.contains(['ヴ', 'ゔ', 'ヷ', 'ヸ', 'ヹ', 'ヺ']) {
        return None;
    }
    // A `ー` with no kana before it is a hyphen.
    let mut before = None;
    let with_hyphens: String = text
        .chars()
        .map(|c| {
            let is_after_kana = before.is_some_and(|c| {
                is_kana(c) || matches!(c, 'ー' | 'ｰ' | '\u{3099}' | '\u{309A}' | 'ﾞ' | 'ﾟ')
            });
            before = Some(c);
            match c {
                'ー' | 'ｰ' if !is_after_kana => '-',
                _ => c,
            }
        })
        .collect();
    let latin = icu4x.transliterate(&with_hyphens);
    (!latin.contains(is_kana)).then(|| {
        let nfc = ComposingNormalizerBorrowed::new_nfc();
        nfc.normalize(&latin).into_owned()
    })
}

#[test]
fn equals_icu4x_on_the_fixtures() {
    let (table, icu4x) = (table(), icu4x());
    let samples = common::load_samples();
    let samples = samples.iter().filter(|s| s.script == Script::Kana);
    let mut out = String::new();
    for sample in samples {
        let latin = table.transliterate(&sample.text);
        assert_eq!(latin, icu4x.transliterate(&sample.text), "{}", sample.text);
        writeln!(out, "{} {latin}", sample.text).expect("writes");
    }
    insta::assert_snapshot!(out);
}

/// Every string of one or two kana, in each script and in halfwidth.
#[test]
fn equals_icu4x_on_one_and_two_kana() {
    let (table, icu4x) = (table(), icu4x());
    let katakana = katakana();
    let hiragana: Vec<char> = ('ぁ'..='ゖ').chain(['ー']).collect();
    let halfwidth: Vec<char> = ('｡'..='ﾟ').collect();
    let mut compared = Vec::new();
    for chars in [&katakana, &hiragana, &halfwidth] {
        let singles = chars.iter().map(char::to_string);
        let mut count = 0;
        for text in singles.chain(pairs(chars)) {
            if let Some(expected) = reference(&icu4x, &text) {
                assert_eq!(table.transliterate(&text), expected, "{text}");
                count += 1;
            }
        }
        compared.push((count, chars.len() * (chars.len() + 1)));
    }
    // A change here means that the comparison covers more or less than before.
    insta::assert_debug_snapshot!(compared);
}

/// No pair leaves a kana, except for the known limits.
#[test]
fn every_kana_gets_a_form() {
    let table = table();
    let chars: Vec<char> = ('\u{3041}'..='\u{3096}')
        .chain('\u{3099}'..='\u{30FF}')
        .chain('｡'..='ﾟ')
        .collect();
    let is_mark = |c| matches!(c, 'ゝ' | 'ゞ' | 'ヽ' | 'ヾ');
    for text in chars.iter().map(char::to_string).chain(pairs(&chars)) {
        let left: String = table
            .transliterate(&text)
            .chars()
            .filter(|&c| is_kana(c))
            .collect();
        // `ゟ` and `ヿ`, and an iteration mark with nothing to repeat.
        let limits: String = ComposingNormalizerBorrowed::new_nfc()
            .normalize(&text.replace('ﾞ', "\u{3099}"))
            .chars()
            .filter(|&c| matches!(c, 'ゟ' | 'ヿ') || is_mark(c))
            .collect();
        assert!(left.chars().all(|c| limits.contains(c)), "{text}: {left}");
    }
    assert_eq!(transliterate("アィヌㇷ゚", Some("ja"), None), None);
}

/// Every kana before every small one, reviewed by hand. The combinations that
/// nobody writes are read letter by letter.
#[test]
fn small_kana_combinations() {
    let table = table();
    let mut out = String::new();
    for c in katakana() {
        write!(out, "{c}").expect("writes");
        for small in SMALL.chars() {
            let text = String::from_iter([c, small]);
            write!(out, " {text} {:<5}", table.transliterate(&text)).expect("writes");
        }
        out.truncate(out.trim_end().len());
        out.push('\n');
    }
    insta::assert_snapshot!(out);
}

/// `ッ` before every kana, reviewed by hand.
#[test]
fn doubled_consonants() {
    let table = table();
    let mut out = String::new();
    for row in [
        "アイウエオ",
        "カキクケコ",
        "ガギグゲゴ",
        "サシスセソ",
        "ザジズゼゾ",
        "タチツテト",
        "ダヂヅデド",
        "ナニヌネノ",
        "ハヒフヘホ",
        "バビブベボ",
        "パピプペポ",
        "マミムメモ",
        "ヤユヨ",
        "ラリルレロ",
        "ワヰヱヲン",
        "ヴヷヸヹヺ",
        SMALL,
        "ッヵヶー・ 5",
    ] {
        for c in row.chars() {
            let text = format!("ッ{c}");
            write!(out, "{text} {:?}  ", table.transliterate(&text)).expect("writes");
        }
        out.truncate(out.trim_end().len());
        out.push('\n');
    }
    for text in [
        "ッキャ",
        "ッシュ",
        "ッジョ",
        "ッチェ",
        "ッティ",
        "ッドゥ",
        "ッファ",
        "ッヴィ",
    ] {
        write!(out, "{text} {:?}  ", table.transliterate(text)).expect("writes");
    }
    insta::assert_snapshot!(out.trim_end());
}

#[test]
fn iteration_marks() {
    let table = table();
    let mut out = String::new();
    for c in ('ぁ'..='ゔ').chain(['ッ', '5']) {
        let mut line = String::new();
        for mark in ['ゝ', 'ゞ'] {
            let text = String::from_iter([c, mark]);
            let latin = table.transliterate(&text);
            // Either script repeats the other.
            let other = to_hiragana(&text).replace('ゝ', "ヽ").replace('ゞ', "ヾ");
            assert_eq!(
                table.transliterate(&other).replace(['ヽ', 'ヾ'], "x"),
                latin.replace(['ゝ', 'ゞ'], "x")
            );
            write!(line, " {text} {latin}").expect("writes");
        }
        writeln!(out, "{}", line.trim_start()).expect("writes");
    }
    insta::assert_snapshot!(out);
}

#[test]
fn words() {
    for (text, expected) in [
        // Small kana.
        ("ビルディング", "birudingu"),
        ("シティ", "shiti"),
        ("ファミリー", "famirī"),
        ("フォレスト", "foresuto"),
        ("ウェスト", "wesuto"),
        ("ヴィラ", "vira"),
        ("チェリー", "cherī"),
        ("ジェイ", "jei"),
        ("デュオ", "dyuo"),
        ("ウィング", "wingu"),
        ("カフェ", "kafe"),
        ("パーティー", "pātī"),
        ("クォーター", "kwōtā"),
        ("ハァ", "haa"),
        // `ッ`.
        ("ビッグ", "biggu"),
        ("ベッド", "beddo"),
        ("キッズ", "kizzu"),
        ("スタッフ", "sutaffu"),
        ("マッチャ", "matcha"),
        ("アッ 5", "a 5"),
        // `ヴ`, `ヂャ`, `ヷ`.
        ("ラヴ", "ravu"),
        ("ルーヴル", "rūvuru"),
        ("ヂャヷ", "java"),
        // Iteration marks.
        ("いすゞビル", "isuzubiru"),
        ("すゝきの", "susukino"),
        ("みすヾ", "misuzu"),
        ("こゞえ", "kogoe"),
        // `ー` after a kana.
        ("ニューオータニ", "nyūōtani"),
        ("らーめん", "rāmen"),
        ("コウー カーー ンー ッー", "kō kā n "),
        // Anywhere else it was typed as a hyphen.
        ("ギンザ5ー7ー1", "ginza5-7-1"),
        ("ギンザ5ｰ7ｰ1", "ginza5-7-1"),
        ("ギンザ 5 ー 7", "ginza 5 - 7"),
        ("ハイツ１ー２０３", "haitsu１-２０３"),
        ("さくらがおか２ー３ー８", "sakuragaoka２-３-８"),
        // Halfwidth.
        ("ﾄｳｷｮｳﾄ ﾁﾖﾀﾞｸ", "tōkyōto chiyodaku"),
        ("ｶﾞｰﾃﾞﾝ ｺﾞｳﾄﾞｳ ｼﾞｬｯｸﾞ ﾝﾊﾞ", "gāden gōdō jaggu mba"),
        ("カﾞーテﾞン", "gāden"),
        ("ﾊｲﾂ 12½", "haitsu 12½"),
        // Another script is another word.
        ("レストランやまだ", "resutoranyamada"),
        ("カトウうどん", "katōudon"),
        ("しんいち", "shin’ichi"),
        // As ICU4X, until the issue on long vowels.
        ("おおどおり", "oodoori"),
        ("ゆうらくちょう", "yuurakuchō"),
        ("まるのうち", "marunōchi"),
    ] {
        let latin = transliterate(text, Some("ja"), None);
        assert_eq!(latin.as_deref(), Some(expected), "{text}");
    }
    let both = transliterate_both("コンウェイ しんいち", Some("ja"), None).expect("has a form");
    assert_eq!(both.usual.without_marks.as_deref(), Some("konwei shinichi"));
}

/// `ー` in a text with kanji, or in a Latin run. `addrs-expand` makes it a hyphen
/// before it transliterates.
#[test]
fn known_limits_of_the_hyphen() {
    let ja = |text: &str| transliterate(text, Some("ja"), None);
    assert_eq!(ja("銀座5ー7ー1"), None);
    assert_eq!(ja("ギンザB5ー7").as_deref(), Some("ginzaB5ー7"));
}

/// Words, digits and punctuation, in katakana.
fn katakana_text() -> impl Strategy<Value = String> {
    let kana: Vec<String> = ('ア'..='ン')
        .filter(|c| !"ィゥェォッャュョヮ".contains(*c))
        .map(String::from)
        .collect();
    let piece = prop_oneof![
        10 => prop::sample::select(kana),
        3 => "[キギシジチニヒビピミリ][ャュョ]ウ?",
        2 => prop::sample::select(vec!["ウ", "ー", "ウー", "ン", "ッカ", "ッシ", "ッチャ", "ッパ"])
            .prop_map(str::to_owned),
        1 => "[0-9０-９½ 、。・「」-]",
        1 => "[ァ-ヴー]",
    ];
    prop::collection::vec(piece, 0..16).prop_map(|pieces| pieces.concat())
}

proptest! {
    #[test]
    fn equals_icu4x(
        text in katakana_text(),
        wide in "[\u{3099}\u{309A}カハウー]{0,4}",
        half in "[ﾞﾟｶﾊｳｰ]{0,4}",
    ) {
        let (table, icu4x) = (table(), icu4x());
        for text in [to_hiragana(&text), to_halfwidth(&text) + &half, text + &wide] {
            if let Some(expected) = reference(&icu4x, &text) {
                prop_assert_eq!(table.transliterate(&text), expected, "{}", text);
            }
        }
    }

    #[test]
    fn hiragana_katakana_and_halfwidth_agree(text in "([ァ-ヶー]|[ ・0-9ヽヾ]){0,24}") {
        let table = table();
        let expected = table.transliterate(&text);
        prop_assert_eq!(&table.transliterate(&to_halfwidth(&text)), &expected);
        // An iteration mark that is left over stays as it is.
        let same = |latin: String| latin.replace('ゝ', "ヽ").replace('ゞ', "ヾ");
        prop_assert_eq!(same(table.transliterate(&to_hiragana(&text))), expected);
    }
}
