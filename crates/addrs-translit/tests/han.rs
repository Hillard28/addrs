//! The Han table against ICU4X, its reference, and what it changes. How our own
//! readings were chosen is in the decision log, "Han table: CLDR's readings, with
//! our own for addresses".

mod common;
#[path = "common/han.rs"]
mod han;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use addrs_translit::{Script, Transform, TransformKind, route, transliterate, transliterate_both};
use proptest::prelude::*;

fn table() -> Transform {
    let table = route(Script::Han, Some("zh"), None).expect("has a route");
    assert_eq!(table.kind(), TransformKind::Table);
    assert_eq!(table.name(), "han");
    table
}

/// The file of the table: `[letters]`, which are ours, and `[readings]` by
/// character, which are CLDR's.
struct File {
    letters: BTreeMap<String, String>,
    readings: BTreeMap<char, String>,
}

impl File {
    fn read() -> Self {
        let toml: toml::Table = include_str!("../tables/han.toml").parse().expect("parses");
        let part = |name: &str| {
            let part = toml[name].as_table().expect("is a table").iter();
            part.map(|(key, value)| (key.clone(), value.as_str().expect("is a text").to_owned()))
        };
        assert!(!toml.contains_key("rules"));
        Self {
            letters: part("letters").collect(),
            readings: part("readings")
                .flat_map(|(reading, chars)| {
                    let chars: Vec<char> = chars.chars().collect();
                    chars.into_iter().map(move |c| (c, reading.clone()))
                })
                .collect(),
        }
    }

    /// The reading of one character: ours if there is one.
    fn single(&self, c: char) -> Option<&String> {
        let ours = self.letters.get(c.to_string().as_str());
        ours.or_else(|| self.readings.get(&c))
    }
}

/// Every reading is ICU4X's, and every character of the BMP that ICU4X reads has
/// one. The rest without a reading are rare, and there are 50,000 of them. One
/// character takes ICU4X about 1 ms in a debug build, so this is in parts.
fn readings_are_icu4x(part: usize) {
    let (file, icu4x, table) = (File::read(), han::icu4x(), table());
    let mut wrong = Vec::new();
    let checked = han::characters().filter(|&c| c <= '\u{FFFF}' || file.single(c).is_some());
    for c in checked.skip(part).step_by(PARTS) {
        let expected = han::reading(&icu4x, c);
        let is_ours = file.letters.contains_key(c.to_string().as_str());
        if !is_ours && file.readings.get(&c) != expected.as_ref() {
            wrong.push((c, expected.clone()));
        }
        // What the engine makes of it, so that the two can't drift apart.
        let text = c.to_string();
        let latin = file.single(c).unwrap_or(&text);
        assert_eq!(table.transliterate(&text), *latin);
    }
    assert!(wrong.is_empty(), "not as in ICU4X: {wrong:?}");
}

const PARTS: usize = 12;

macro_rules! parts {
    ($($name:ident $part:literal)*) => {$(
        #[test]
        fn $name() {
            readings_are_icu4x($part);
        }
    )*
    #[test]
    fn no_part_is_missing() {
        assert_eq!([$($part),*], std::array::from_fn::<usize, PARTS, _>(|part| part));
    }};
}

parts! {
    readings_00 0 readings_01 1 readings_02 2 readings_03 3 readings_04 4 readings_05 5
    readings_06 6 readings_07 7 readings_08 8 readings_09 9 readings_10 10 readings_11 11
}

/// ICU4X writes `⓶` for `々`, a placeholder of its own rules.
#[test]
fn readings_have_only_latin_letters() {
    let file = File::read();
    for reading in file.readings.values() {
        assert!(han::is_latin(reading), "{reading}");
    }
    for (key, reading) in &file.letters {
        let syllables: Vec<&str> = reading.split(' ').collect();
        assert_eq!(syllables.len(), key.chars().count(), "{key}");
        assert!(syllables.into_iter().all(han::is_latin), "{key}: {reading}");
    }
    assert_eq!(file.single('々'), None);
}

/// The single characters in `[letters]` are the differences from ICU4X: one that
/// no longer differs has to go. A word has to differ from what its characters
/// give, so `重庆` has no entry, with `重` as chóng. It may be as in ICU4X: `重工`
/// puts CLDR's reading back.
#[test]
fn every_entry_of_ours_changes_something() {
    let (file, icu4x) = (File::read(), han::icu4x());
    for (key, ours) in &file.letters {
        if key.chars().count() == 1 {
            assert_ne!(icu4x.transliterate(key), *ours, "{key} is as in ICU4X");
        } else {
            let singles: Vec<&str> = key
                .chars()
                .map(|c| file.single(c).expect("has a reading").as_str())
                .collect();
            assert_ne!(singles.join(" "), *ours, "{key} needs no entry");
        }
    }
}

/// The fixtures of the ICU4X check (#4) next to what ICU4X makes of them.
#[test]
fn fixtures() {
    let names = addrs_translit::Transliterator::new("und-Latn-t-und-hani-m0-prprname");
    let names = names.expect("builds");
    let mut out = String::new();
    for sample in common::load_samples() {
        if sample.script != Script::Han || !sample.lang.starts_with("zh") {
            continue;
        }
        let latin = transliterate(&sample.text, Some(&sample.lang), None).expect("has a form");
        assert!(common::score(&latin, &sample.expected).exact, "{latin}");
        writeln!(out, "{}\n    {latin}", sample.text).expect("writes");
        let icu4x = names.transliterate(&sample.text);
        // Only the readings: ICU4X writes each syllable apart.
        if icu4x.replace(' ', "") != latin.replace([' ', '’'], "") {
            writeln!(out, "    ICU4X, names: {icu4x}").expect("writes");
        }
    }
    insta::assert_snapshot!(out);
}

fn lines(texts: &[&str]) -> String {
    let mut out = String::new();
    for text in texts {
        let latin = transliterate(text, Some("zh"), None);
        let latin = latin.as_deref().unwrap_or("(no form)");
        writeln!(out, "{text}\n    {latin}").expect("writes");
    }
    out
}

#[test]
fn addresses() {
    insta::assert_snapshot!(lines(&[
        "北京市朝阳区建国路88号",
        "上海市闵行区莘庄镇莘松路12弄3号楼401室",
        "重庆市渝中区重庆路5幢2单元",
        "福建省厦门市思明区厦禾路大厦A座",
        "臺北市中山區民生東路三段10號2樓",
        "新北市三重區重新路四段12巷3弄5號",
        "台中市西屯區長安路一段二〇號之1",
        "成都市都江堰市地铁2号线",
        "梅州市大埔县三一重工校长大厦",
        "高雄市基督長老教會",
        "No. 65號, Fulong St",
    ]));
}

/// The words of `src/pinyin.rs`, whose tests have more of them, with their
/// readings.
#[test]
fn words() {
    insta::assert_snapshot!(lines(&[
        "苏州市镇湖街道",
        "庆春东路",
        "芥园西道",
        "海德一道",
        "滨海新村街道",
        "新疆维吾尔自治区",
        "内蒙古自治区",
        "峨山彝族自治县",
        "中关村大街",
        "中关村南大街",
        "中关村软件园",
        "龍田村北二路",
        "杨舍镇东街",
        "赵村",
        "京沪高速公路",
        "S202省道",
        // A key of the table has a break inside: `单县`, and `济南`.
        "单县",
        "经济南路",
        // An apostrophe before a vowel, only inside a word.
        "西安市",
        "天安门",
        "石河子市安康路",
        "哈尔滨市",
    ]));
}

/// Where a space goes, and where none does.
#[test]
fn spaces_next_to_punctuation() {
    insta::assert_snapshot!(lines(&[
        "5#楼",
        "（朝阳）区",
        "(朝阳)区",
        "朝阳区（北）",
        "88号，2楼",
        "88号,2楼",
        "1、2號",
        "中山路。北京路",
        "“银行”东",
        "5-2号",
        "3号-楼",
        "2号/3楼",
        "8 号 楼",
        "１２号Ａ座",
        "12½号",
    ]));
}

#[test]
fn known_limits() {
    insta::assert_snapshot!(lines(&[
        // One reading for each character.
        "重汽路",
        "三重機車行",
        "黄圩镇",
        "学院长",
        "石油车行",
        "东涌路",
        // `校长` matches across two words.
        "学校长安校区",
        // No reading.
        "佐々木",
        // Bopomofo, typed for `一`.
        "中山ㄧ路",
    ]));
}

/// The apostrophe is a mark that `transliterate_both` takes out. Quotation marks
/// of the text stay, with the same spaces next to them.
#[test]
fn has_a_form_without_apostrophes() {
    let both = |text| {
        let latin = transliterate_both(text, Some("zh"), None).expect("has a form");
        (latin.usual.text, latin.usual.without_marks)
    };
    let expected =
        |text: &str, without: Option<&str>| (text.to_owned(), without.map(str::to_owned));
    assert_eq!(both("西安市"), expected("xī’ān shì", Some("xīān shì")));
    assert_eq!(both("北京市"), expected("běijīng shì", None));
    assert_eq!(
        both("5‘西安’路"),
        expected("5‘xī’ān’ lù", Some("5‘xīān’ lù"))
    );
    assert_eq!(both("“西安”路"), expected("“xī’ān” lù", Some("“xīān” lù")));
}

/// Every reading that starts with a, o or e gets an apostrophe, and no other.
#[test]
fn apostrophe_before_every_vowel() {
    let nfd = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd();
    let file = File::read();
    let firsts: BTreeMap<&String, char> = file.readings.iter().map(|(c, r)| (r, *c)).collect();
    for (reading, c) in firsts {
        let first = nfd.normalize(reading).chars().next();
        let has_vowel = first.is_some_and(|first| "aoe".contains(first));
        let latin = transliterate(&format!("山{c}"), Some("zh"), None).expect("has a form");
        // Some are words of their own, such as `路`.
        assert_eq!(latin.contains('’'), has_vowel, "{latin}");
    }
}

/// The characters from `一` to `龥` that CLDR has no reading for.
const NO_READING: [char; 10] = ['兙', '兡', '嗧', '桛', '烪', '瓧', '瓰', '瓱', '瓼', '甅'];

#[test]
fn a_character_without_a_reading_gives_no_form() {
    let file = File::read();
    let without: Vec<char> = ('一'..='龥')
        .filter(|&c| file.single(c).is_none())
        .collect();
    assert_eq!(without, NO_READING);
    for c in NO_READING {
        assert_eq!(transliterate(&format!("A{c}"), Some("zh"), None), None);
        assert_eq!(transliterate(&format!("{c}路5号"), Some("zh"), None), None);
    }
}

proptest! {
    /// Any Han with a reading, and what is typed next to it: a form with single
    /// spaces, none at the ends.
    #[test]
    fn has_a_form_with_single_spaces(
        text in "([一-龥长重厦门银行〇]|[0-9A-Z#，。（）、/-]){1,24}[一-龥]",
    ) {
        let text = text.replace(NO_READING, "一");
        let latin = transliterate(&text, Some("zh"), Some("CN")).expect("has a form");
        prop_assert!(!latin.contains("  "), "{latin:?}");
        prop_assert_eq!(latin.trim(), latin.as_str());
    }

    /// Words only change the spaces and add apostrophes.
    #[test]
    fn words_keep_the_letters(text in "([一-龥]|[市区县镇村路街道里东一号]|银行|[0-9A-Z，]){1,24}") {
        let text = text.replace(NO_READING, "一");
        let bare = |latin: &str| latin.replace([' ', '’'], "");
        let latin = transliterate(&text, Some("zh"), None);
        // The table alone writes each syllable apart.
        let han = addrs_translit::tables().iter().find(|table| table.name() == "han");
        let apart = han.expect("is there").transliterate(&text);
        prop_assert_eq!(bare(&latin.unwrap_or(text)), bare(&apart));
    }

    #[test]
    fn never_panics(text in "\\PC{0,24}", han in "[\\p{Han}々〇]{0,8}") {
        for text in [format!("{text}{han}"), format!("{han}{text}")] {
            table().transliterate(&text);
            transliterate(&text, Some("zh"), Some("TW"));
        }
    }
}
