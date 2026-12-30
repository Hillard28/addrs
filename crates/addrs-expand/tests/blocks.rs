//! Japanese block numbers in expansion: `5丁目7番1号` and `5-7-1`. With the
//! repository's dictionaries, which have `丁目`, `番地` and `号` too.

mod common;

use std::sync::LazyLock;

use addrs_expand::{Expander, Options};
use proptest::prelude::*;

static EXPANDER: LazyLock<Expander<Vec<u8>>> =
    LazyLock::new(|| Expander::new(common::lookups("dictionaries")).expect("has `all`"));

fn variants_in(languages: &[&str], country: Option<&str>, address: &str) -> Vec<String> {
    let options = Options {
        languages,
        country,
        ..Options::default()
    };
    let expansions = EXPANDER.expand(address, &options);
    assert!(!expansions.is_truncated(), "{address}");
    expansions.into_variants()
}

fn variants(address: &str) -> Vec<String> {
    variants_in(&["ja"], None, address)
}

/// All `spellings` have the variant `form` in common.
#[track_caller]
fn assert_meet(form: &str, spellings: &[&str]) {
    for spelling in spellings {
        let variants = variants(spelling);
        assert!(
            variants.iter().any(|v| v == form),
            "{spelling}, no {form}: {variants:?}"
        );
    }
}

/// Only these variants, in this order.
#[track_caller]
fn assert_all(address: &str, expected: &[&str]) {
    assert_eq!(variants(address), expected, "{address}");
}

#[track_caller]
fn assert_stay(addresses: &[&str]) {
    for address in addresses {
        assert_all(address, &[address]);
    }
}

fn shared(one: &str, other: &str) -> Vec<String> {
    let mut first = variants(one);
    let second = variants(other);
    first.retain(|variant| second.contains(variant));
    first
}

#[test]
fn spellings_of_a_block_number_meet() {
    assert_meet(
        "港区芝5-7-1",
        &[
            "港区芝5-7-1",
            "港区芝5丁目7番1号",
            "港区芝5丁目7番地1",
            "港区芝5丁目7番地の1",
            "港区芝5丁目7番地ノ1",
            "港区芝5丁目7番地1号",
            "港区芝5丁目7番の1",
            "港区芝5丁目7の1",
            "港区芝5丁目7-1",
            "港区芝5丁目7-1号",
            "港区芝5-7番1号",
            "港区芝5丁目7番1號",
            // Full width, and what people type for a hyphen.
            "港区芝５丁目７番１号",
            "港区芝５−７−１",
            "港区芝５－７－１",
            "港区芝5‐7–1",
            "港区芝5―7—1",
            "港区芝5ー7ー1",
            "港区芝5ｰ7ｰ1",
            "港区芝５ー７ー１",
            "港区芝5丁目7ー1",
            // With a hyphen or a space after a word.
            "港区芝5丁目-7-1",
            "港区芝5丁目ー7ー1",
            "港区芝5丁目 7-1",
            "港区芝5丁目　7番　1号",
            "港区芝5丁目7番地-1",
            // In kanji.
            "港区芝五丁目7番1号",
            "港区芝五丁目７−１",
            "港区芝五丁目七番一号",
            "港区芝五丁目七番地一号",
            // In Sakai.
            "港区芝5丁7-1",
            "港区芝5丁7番1号",
            "港区芝5丁-7-1",
            "港区芝5丁 7-1",
        ],
    );
    assert_meet("北区常磐町3-7-21", &["北区常磐町3丁7-21"]);
    assert_meet(
        "下津大門町43-1",
        &["下津大門町43番地1", "下津大門町43番地の1"],
    );
    assert_meet("大門出先33-1", &["大門出先33の1", "大門出先33番1"]);
    assert_meet("西24-1-30", &["西二十四丁目1番30号", "西24丁目1-30"]);
    assert_meet("東12-20-10", &["東十二丁目二十番十号"]);
}

#[test]
fn as_typed_once_then_with_hyphens() {
    assert_all("港区芝5丁目7番1号", &["港区芝5丁目7番1号", "港区芝5-7-1"]);
    assert_all("港区芝5-7-1", &["港区芝5-7-1"]);
    // All in kana but for the block number.
    assert_all(
        "ギンザ5丁目7番1号",
        &["ギンザ5丁目7番1号", "ギンザ5-7-1", "ginza 5-7-1"],
    );
    assert_meet("ginza 5-7-1", &["Ginza 5-7-1", "ぎんざ5丁目7-1"]);
}

/// `丁目` is the name of a district at the end, and all else is gone there.
#[test]
fn the_end_of_a_block_number() {
    assert_stay(&["港区芝5丁目", "神野町3丁", "神野町3丁付近"]);
    assert_all("港区芝五丁目", &["港区芝五丁目", "港区芝5丁目"]);
    assert_all("中央町408番", &["中央町408番", "中央町408"]);
    assert_meet("下津1863", &["下津1863番地", "下津1863番", "下津1863"]);
    assert_meet("栄1-3 日土地ビル", &["栄1丁目3番地日土地ビル"]);
    assert_meet("芝5-7 3階", &["芝5丁目7番3階", "芝5丁目7番地 3階"]);
    assert_meet("東6-5-13 上本町ビル", &["東6丁目5番13号上本町ビル"]);
    assert_meet("東6-10-10 地先", &["東6丁目10番10号地先"]);
}

#[test]
fn rooms_and_buildings_after_it() {
    assert_meet(
        "港区芝5-7-1 101号室",
        &[
            "港区芝5丁目7番1号101号室",
            "港区芝5丁目7番1号 101号室",
            "港区芝5-7-1 101号室",
        ],
    );
    assert_meet(
        "港区芝5-7-1 芝ビル",
        &["港区芝5丁目7番1号芝ビル", "港区芝5-7-1 芝ビル"],
    );
    assert_meet("港区芝5-7-1-101", &["港区芝5丁目7番1号-101"]);
    // A space after `番地` mostly divides, but not before `号`.
    assert_meet("下津43 101", &["下津43番地 101"]);
    assert_meet("下津4-12", &["下津4番 12号"]);
}

/// Different places, however they are written.
#[test]
fn different_block_numbers_do_not_meet() {
    let one = ["港区芝1-23-4", "港区芝1丁目23番4号", "港区芝一丁目23番4号"];
    let other = ["港区芝12-3-4", "港区芝12丁目3番4号", "港区芝十二丁目3番4号"];
    for one in one {
        for other in other {
            assert_eq!(shared(one, other), Vec::<String>::new());
        }
    }
    // Numbers that touch never become one.
    assert!(shared("芝1一丁目2番", "芝11丁目2番").is_empty());
}

#[test]
fn what_is_no_block_number_stays() {
    assert_stay(&[
        // Names.
        "四番町5-1",
        "学校町通り2番町595-18",
        "麻布十番1-3-1",
        "鷹番3-3-9",
        "八王子市",
        "六本木",
        "三田",
        "3番丁9-1",
        "四番丁12-5",
        "上八丁堀5",
        "高橋町一二三丁目",
        "北千丁目5",
        "青葉三千五丁目",
        // Something else is counted.
        "国道246号",
        "101号",
        "101号室",
        "2号棟110号室",
        "7号館",
        "3番館",
        "東6番街",
        "2番出口",
        "17番線",
        "栄1丁目3番館",
        "栄1丁目 3階",
        "栄1丁目2号棟",
        "栄1丁目 36号線",
        "栄2丁目63街区",
        "栄3丁目 4丁目",
        "栄",
        "丁目",
        "番地の",
        "号",
    ]);
    assert_all("麻布十番2丁目1-2", &["麻布十番2丁目1-2", "麻布十番2-1-2"]);
    assert_all("三田一丁目", &["三田一丁目", "三田1丁目"]);
    assert_all("栄1丁目5F", &["栄1丁目5f", "栄1丁目5 f"]);
}

/// `ー` between digits, and next to one if no kana is before it.
#[test]
fn a_prolonged_mark_as_a_hyphen() {
    assert_all("銀座5ー7ー1", &["銀座5-7-1"]);
    assert_all("川奈878ｰ5", &["川奈878-5"]);
    assert_meet("ginzab 5-7", &["ギンザB5ー7"]);
    assert_meet("塚1-a", &["塚1ーA"]);
    assert_meet("中野1-27-19", &["中野1 ー27ー19"]);
    // In every language.
    let german = variants_in(&["de"], None, "Weg 5ー7");
    assert_eq!(german, ["weg 5-7"]);

    // A long vowel.
    assert_meet("tawā 5", &["タワー5"]);
    assert_meet("タワー5", &["タワー5"]);
    assert_stay(&["東京センター1-5階"]);
}

#[test]
fn known_limits() {
    // All in kana, the two meet in Latin letters.
    assert_eq!(shared("さくらー101", "さくら-101"), ["sakura 101"]);
    // Two ways to number, both typed `1-1`.
    assert_eq!(shared("昭和町1丁目1", "昭和町1番1号"), ["昭和町1-1"]);
    for (one, other) in [
        ("芝5-7-1-101", "芝5-7-1 101号室"),
        ("芝さくらー101", "芝さくら-101"),
        ("桔梗が丘4番町5-44", "桔梗が丘4-5-44"),
        ("北1条西5丁目", "北1西5"),
        ("大門三番九号", "大門3-9"),
        ("常磐町三丁7-21", "常磐町3-7-21"),
        // Before a name `番` could be part of a word.
        ("栄1丁目8番イシカワビル", "栄1-8 イシカワビル"),
        // #194
        ("芝 5-7-1", "芝5-7-1"),
    ] {
        assert_eq!(shared(one, other), Vec::<String>::new());
    }
}

/// Only in Japanese text: other languages have these characters too.
#[test]
fn only_for_japanese() {
    let address = "中央5丁目7番1号";
    let is_read = |languages: &[&str], country| {
        let variants = variants_in(languages, country, address);
        variants.iter().any(|v| v == "中央5-7-1")
    };
    for (languages, country) in [
        (&["ja"][..], None),
        (&["ja-JP"], None),
        (&["JA"], Some("US")),
        (&["en"], Some("JP")),
        (&["en"], Some("jp")),
        (&["en-JP"], None),
        (&[], Some("JP")),
        (&["zh", "ja"], Some("JP")),
    ] {
        assert!(is_read(languages, country), "{languages:?} {country:?}");
    }
    for (languages, country) in [
        (&["zh"][..], Some("JP")),
        (&["zh-TW"], None),
        (&["ko"], Some("JP")),
        (&["yue"], Some("JP")),
        (&["en"], None),
        (&["en-JP"], Some("US")),
        (&[], None),
    ] {
        assert!(!is_read(languages, country), "{languages:?} {country:?}");
    }
}

/// A text of any length takes a time in proportion to it, and no stack.
#[test]
fn long_texts() {
    for part in ["1番", "1丁目", "一", "一番", "1の", "1号", "1丁目 ", "ー1"] {
        let text = part.repeat(4_000);
        assert!(!variants(&text).is_empty());
    }
}

fn block() -> impl Strategy<Value = (u32, u32, u32)> {
    (1..40u32, 1..120u32, 1..60u32)
}

/// 1 to 99 as people write it in kanji.
fn kanji(value: u32) -> String {
    let digit = |d: u32| ["", "一", "二", "三", "四", "五", "六", "七", "八", "九"][d as usize];
    match (value / 10, value % 10) {
        (0, one) => digit(one).to_owned(),
        (1, one) => format!("十{}", digit(one)),
        (ten, one) => format!("{}十{}", digit(ten), digit(one)),
    }
}

fn spellings((a, b, c): (u32, u32, u32)) -> Vec<String> {
    let wide = |text: String| -> String {
        let wide = |c: char| c.to_digit(10).and_then(|d| char::from_u32(0xFF10 + d));
        text.chars().map(|c| wide(c).unwrap_or(c)).collect()
    };
    vec![
        format!("芝{a}-{b}-{c}"),
        format!("芝{a}ー{b}ー{c}"),
        format!("芝{a}丁目{b}番{c}号"),
        format!("芝{a}丁目{b}番地{c}"),
        format!("芝{a}丁目{b}番地の{c}"),
        format!("芝{a}丁目 {b}-{c}"),
        format!("芝{a}丁{b}-{c}"),
        format!("芝{}丁目{b}番{c}号", kanji(a)),
        format!("芝{}丁目{b}番{}号", kanji(a), kanji(c)),
        wide(format!("芝{a}丁目{b}−{c}")),
    ]
}

proptest! {
    #[test]
    fn every_spelling_meets_and_no_other_block(one in block(), other in block()) {
        let form = format!("芝{}-{}-{}", one.0, one.1, one.2);
        for spelling in spellings(one) {
            prop_assert!(variants(&spelling).contains(&form), "{} {}", spelling, form);
        }
        if one != other {
            for spelling in spellings(other) {
                prop_assert!(!variants(&spelling).contains(&form), "{} {}", spelling, form);
            }
        }
    }

    /// The digits of any text stay, in order: only kanji numerals add some.
    #[test]
    fn no_digit_is_lost_or_added(
        text in "([0-9]{1,3}|丁目|丁|番地|番|号|の|ー|-| |室|館|芝|タ|F){0,14}",
    ) {
        let digits = |text: &str| -> String { text.chars().filter(char::is_ascii_digit).collect() };
        for variant in variants(&text) {
            prop_assert_eq!(digits(&variant), digits(&text), "{} {}", &text, &variant);
        }
    }
}
