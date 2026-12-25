use std::collections::BTreeSet;

use proptest::prelude::*;

use super::*;

/// The words of a text that is all in Han, with `|` between them.
fn split(text: &str) -> String {
    let run = RunText {
        before: "",
        text,
        after: "",
    };
    let starts = word_starts(&run);
    let mut out = String::new();
    for (at, c) in text.char_indices() {
        if at > 0 && starts.contains(&at) {
            out.push('|');
        }
        out.push(c);
    }
    out
}

/// Each is given as its words.
fn check(expected: &[&str]) {
    for words in expected {
        assert_eq!(split(&words.replace('|', "")), *words);
    }
}

#[test]
fn a_generic_word_ends_a_name() {
    check(&[
        "北京|市|朝阳|区|建国|路",
        "臺北|市|中山|區|民生|東|路",
        "单|县",
        "赵村",
        "里仁|路",
        "陶公|路",
        "京沪|高速|公路",
        "北京|经济|技术|开发区",
        "东大|街道",
        // Without a name.
        "大街",
        "公路",
        "成都|市|高新区|石羊|街道",
        "金海湾|花园|小区|北辰|路",
    ]);
}

#[test]
fn a_generic_word_can_be_part_of_a_name() {
    check(&[
        "中关村|大街",
        "赵村|镇",
        "中山路|街道",
        "石油|新村|街道|天山|路",
        // The next name starts with one.
        "苏州|市|镇湖|街道",
        "台州|市|路桥|区|路南|街道",
        "济南|市|市中|区|经二|路",
        "北兴|镇|市政|路",
        "南华|镇|花园|街",
        "金安|镇|省府|路",
        // Its name has one character.
        "沙市|区",
        "珠市口|西|大街",
    ]);
}

#[test]
fn words_that_count_only_at_the_end() {
    check(&[
        "三里屯|路",
        "八里岔|乡",
        "幸福|里",
        "解放|道",
        "解放|道|一|段",
        "道外|区",
        "滨海|新村|街道",
        "张家|村|道口",
        "省|道",
        "机关|大|院",
        "大院子",
    ]);
}

#[test]
fn directions_and_numerals_before_a_road() {
    check(&[
        "庆春|东|路",
        "中山|北|一|路",
        "城东|路",
        "经二|路",
        "山东|路",
        "五十六|路",
        "朝阳门|外|大街",
        "芥园|西|道",
        "海德|一|道",
        // After a village or a town.
        "龍田|村|北|二|路",
        "黄村|东|大街",
        "杨舍|镇|东|街",
    ]);
}

/// At the start of the text `村` is part of the name, as `城` is in `城北二路`.
#[test]
fn a_village_without_a_name() {
    check(&["村北|二|路", "城北|二|路"]);
    for (text, words) in [
        ("李家 村北二路5号", "李家 |村北|二|路5|号"),
        ("李家庄(村南一街)", "李家庄(|村南|一|街)"),
        ("村东一巷3号", "村东|一|巷3|号"),
    ] {
        assert_eq!(split(text), words);
    }
}

#[test]
fn fixed_names() {
    let firsts = FIXED_NAMES.map(|name| name.chars().next());
    assert!(
        firsts
            .iter()
            .all(|first| matches!(first, Some('中' | '景')))
    );
    check(&[
        "中关村",
        "中關村|南|大街",
        "中关村|南|大街",
        "中关村|南|一|街",
        "中关村|大街",
        "中关村|街道",
        "中关村|软件园",
        "海淀|区|中关村|东|路",
        "景德镇",
        "景德镇|市|珠山|区",
        "景德镇|陶溪川",
    ]);
}

#[test]
fn ethnic_groups() {
    check(&[
        "峨山|彝族|自治县",
        "德宏|傣族|景颇族|自治州",
        "小金湾|东乡族|乡",
        "瀍河|回族|区",
        "金坪|民族|乡",
        "新疆|维吾尔|自治区",
        "新疆|維吾爾|自治區",
        "伊犁|哈萨克|自治州",
        "克孜勒苏|柯尔克孜|自治州",
        "塔什库尔干|塔吉克|自治县",
        "察布查尔|锡伯|自治县",
        "巴音郭楞|蒙古|自治州",
        "内蒙古|自治区",
        // Without `族`, only before those.
        "新蒙古|镇",
    ]);
}

#[test]
fn numbers_in_characters_and_their_units() {
    check(&[
        "民生|東|路|三|段|十|號",
        "二十三|號",
        "永安百货|一|楼",
        // Names.
        "七号|镇",
        "六号|街道",
        "八一|路",
    ]);
}

#[test]
fn units_after_digits() {
    let starts = |before, text| {
        word_starts(&RunText {
            before,
            text,
            after: "",
        })
    };
    let len = '号'.len_utf8();
    assert_eq!(starts("88", "号楼"), [0, len]);
    assert_eq!(starts("88 ", "号楼"), [0, len]);
    assert_eq!(
        starts("", "88 号院3号楼"),
        [3, 3 + len, 4 + 2 * len, 4 + 3 * len]
    );
    assert_eq!(starts("12", "巷"), [0]);
    // A name, not the unit `里`.
    assert_eq!(starts("5", "里店"), [0]);
    assert_eq!(starts("", "号楼"), [0]);
}

#[test]
fn known_limits() {
    check(&[
        // Words outside the lists.
        "北孟中心|社区",
        "新华|路|与中山|路",
        // A name of one character and `市`, with more after it.
        "冷市解放|街",
        // A generic word inside a name.
        "谢|旗|营|镇",
        "西|乡|塘|区",
    ]);
}

#[test]
fn no_generic_word_is_there_twice() {
    let all = || BY_FIRST.iter().flat_map(|(_, words)| words);
    let words: BTreeSet<&[char]> = all().map(|word| word.chars.as_slice()).collect();
    assert_eq!(words.len(), all().count());
    let groups: BTreeSet<_> = ETHNIC_GROUPS.iter().collect();
    assert_eq!(groups.len(), ETHNIC_GROUPS.len());
}

/// A stretch that starts with a generic word, with what the rules look at after
/// it: directions, numerals and road words. Most start with a word of one
/// character, which has rules of its own.
fn starts_with_a_generic_word() -> impl Strategy<Value = String> {
    let words = GENERICS
        .iter()
        .flat_map(|(_, _, words)| words.split_whitespace());
    let words: Vec<String> = words.map(|word| word.replace('|', "")).collect();
    let word = prop_oneof![
        3 => "[村镇乡市区县路街道里号]",
        1 => prop::sample::select(words),
    ];
    let after = "([东南西北中外]{0,2}[一二十]{0,2}(路|街|巷|大街|大道|道|村|镇|号|族|里)){1,2}";
    ("[a5 (]{0,2}", word, after).prop_map(|(before, word, after)| format!("{before}{word}{after}"))
}

/// The starts are in order, each is on Han, and every stretch of Han has one.
fn check_starts(before: &str, text: &str) -> Result<(), TestCaseError> {
    let starts = word_starts(&RunText {
        before,
        text,
        after: "",
    });
    prop_assert!(starts.windows(2).all(|pair| pair[0] < pair[1]));
    for (at, c) in text.char_indices() {
        let previous = text[..at].chars().next_back();
        if starts.binary_search(&at).is_ok() {
            prop_assert!(is_han(c));
        } else if is_han(c) {
            prop_assert!(previous.is_some_and(is_han));
        }
    }
    Ok(())
}

proptest! {
    #[test]
    fn starts_are_in_order_and_on_han(
        before in "\\PC{0,3}",
        text in "([市区县镇乡村路街道里大新东南北一二号楼族自治州中山]|\\p{Han}|\\PC){0,24}",
    ) {
        check_starts(&before, &text)?;
    }
}

proptest! {
    // Enough to find a mistake in the rule for one word and what follows it.
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn starts_after_a_generic_word_at_the_start(text in starts_with_a_generic_word()) {
        check_starts("", &text)?;
    }
}
