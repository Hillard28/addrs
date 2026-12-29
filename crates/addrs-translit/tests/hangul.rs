//! Hangul in Latin letters. The rules, and how good they are on the names in
//! Overture, are in the decision log, "Hangul: Revised Romanization".

mod common;

use std::fmt::Write as _;

use addrs_translit::{Script, transliterate, transliterate_both};
use proptest::prelude::*;

fn latin(text: &str) -> String {
    transliterate(text, Some("ko"), Some("KR")).unwrap_or_else(|| "none".to_owned())
}

fn lines(texts: &[&str]) -> String {
    let mut out = String::new();
    for text in texts {
        writeln!(out, "{text} | {}", latin(text)).expect("writes");
    }
    out
}

fn check(pairs: &[(&str, &str)]) {
    for (text, expected) in pairs {
        assert_eq!(latin(text), *expected, "{text}");
    }
}

/// Lowercase, only letters and digits, as the check of #4 compares.
fn folded(text: &str) -> String {
    let text = text.to_lowercase();
    text.chars().filter(char::is_ascii_alphanumeric).collect()
}

/// The fixtures of #4.
#[test]
fn samples_match_their_usual_spelling() {
    let samples = common::load_samples();
    let hangul: Vec<_> = samples
        .iter()
        .filter(|sample| sample.script == Script::Hangul)
        .collect();
    assert_eq!(hangul.len(), 10);
    for sample in hangul {
        let latin = folded(&latin(&sample.text));
        let mut expected = sample.expected.iter().map(|text| folded(text));
        assert!(expected.any(|text| text == latin), "{}: {latin}", sample.id);
    }
}

/// Examples of the standard itself, without capitals: each letter, and the
/// sounds that change. Its tense sounds are not written.
#[test]
fn examples_of_the_standard() {
    check(&[
        ("구미", "gumi"),
        ("백암", "baegam"),
        ("옥천", "okcheon"),
        ("합덕", "hapdeok"),
        ("호법", "hobeop"),
        ("월곶", "wolgot"),
        ("벚꽃", "beotkkot"),
        ("한밭", "hanbat"),
        ("설악", "seorak"),
        ("칠곡", "chilgok"),
        ("임실", "imsil"),
        ("울릉", "ulleung"),
        ("대관령", "daegwallyeong"),
        ("백마", "baengma"),
        ("왕십리", "wangsimni"),
        ("별내", "byeollae"),
        ("신라", "silla"),
        ("해돋이", "haedoji"),
        ("같이", "gachi"),
        ("맞히다", "machida"),
        ("좋고", "joko"),
        ("놓다", "nota"),
        ("낳지", "nachi"),
        // Nouns keep the h.
        ("묵호", "mukho"),
        ("집현전", "jiphyeonjeon"),
        ("압구정", "apgujeong"),
        ("낙동강", "nakdonggang"),
        ("죽변", "jukbyeon"),
        ("낙성대", "nakseongdae"),
        ("합정", "hapjeong"),
        ("팔당", "paldang"),
        ("샛별", "saetbyeol"),
        ("울산", "ulsan"),
        ("속리산", "songnisan"),
        ("독도", "dokdo"),
        ("극락전", "geungnakjeon"),
        ("안압지", "anapji"),
        ("독립문", "dongnimmun"),
        ("오죽헌", "ojukheon"),
        ("촉석루", "chokseongnu"),
        ("다보탑", "dabotap"),
        // Units.
        ("충청북도", "chungcheongbuk-do"),
        ("제주도", "jeju-do"),
        ("의정부시", "uijeongbu-si"),
        ("양주군", "yangju-gun"),
        ("도봉구", "dobong-gu"),
        ("신창읍", "sinchang-eup"),
        ("삼죽면", "samjuk-myeon"),
        ("인왕리", "inwang-ri"),
        ("당산동", "dangsan-dong"),
        ("봉천1동", "bongcheon 1-dong"),
        ("종로2가", "jongno 2-ga"),
        ("퇴계로3가", "toegyero 3-ga"),
    ]);
}

/// No sound changes across the hyphen, and all of them before it.
#[test]
fn units() {
    insta::assert_snapshot!(lines(&[
        "강남구 테헤란로 152",
        "서울특별시 종로구 세종대로 209",
        "부산광역시 해운대구 우동",
        "경기도 성남시 분당구 판교역로 235",
        "을지로",
        "학동로",
        "경복궁길",
        "목포시 옥암동",
        "한림읍 협재리",
        // The road of `하대`, and the road of `강남`.
        "하대로",
        "강남대로",
        // The unit in the middle of a word is a part of the name.
        "신림동길",
        "종로구청",
        "수리산로",
        // Every unit is also a word.
        "로 길 동 리",
    ]));
}

/// `종로` is a road by itself and before a building or a side street, and a
/// part of the name in `종로구` and `종로3가`.
#[test]
fn jongno() {
    check(&[
        ("종로", "jong-ro"),
        ("종로 12", "jong-ro 12"),
        ("종로12", "jong-ro 12"),
        ("종로12길", "jong-ro 12-gil"),
        ("종로 12길", "jong-ro 12-gil"),
        ("종로 12 길 5", "jong-ro 12-gil 5"),
        ("종로구", "jongno-gu"),
        ("종로3가", "jongno 3-ga"),
        ("종로 3가", "jongno 3-ga"),
        ("종로3 가", "jongno 3-ga"),
        ("종로 3 가", "jongno 3-ga"),
        ("종로1·2·3·4가동", "jongno 1·2·3·4-ga-dong"),
        ("신문로2가", "sinmunno 2-ga"),
        ("신문로 2가", "sinmunno 2-ga"),
        ("신문로", "sinmun-ro"),
        ("을지로 3가", "euljiro 3-ga"),
    ]);
}

/// Before a number, only a road is a unit, and a dong before `가`.
#[test]
fn names_before_a_number() {
    check(&[
        ("둔내로15길", "dunnae-ro 15-gil"),
        ("송곡길87번길", "songgok-gil 87beon-gil"),
        ("고길3길", "gogil 3-gil"),
        ("서중리4길", "seojungni 4-gil"),
        ("명동10길", "myeongdong 10-gil"),
        ("명동 10길", "myeongdong 10-gil"),
        ("우동1로85번길", "udong 1-ro 85beon-gil"),
        ("답십리2동", "dapsimni 2-dong"),
        ("평리2동", "pyeongni 2-dong"),
        ("보문동4가", "bomun-dong 4-ga"),
        ("수성4가동", "suseong 4-ga-dong"),
        ("뚝섬로52다길", "ttukseom-ro 52da-gil"),
        ("월드컵북로4안길", "world cup buk-ro 4an-gil"),
        // A building, not a side street.
        ("신촌리 123", "sinchon-ri 123"),
        ("신촌리123-4", "sinchon-ri 123-4"),
        ("신촌리 123번지", "sinchon-ri 123beonji"),
        ("신림동 101동 202호", "sillim-dong 101-dong 202-ho"),
        ("강북구 4.19로 12", "gangbuk-gu 4.19-ro 12"),
    ]);
}

/// A unit that stands alone after a number and a space reads as if joined.
#[test]
fn a_space_before_a_unit_makes_no_difference() {
    for (spaced, joined) in [
        ("세종대로 14 길", "세종대로14길"),
        ("세종대로 14 길 7", "세종대로14길 7"),
        ("와우산로 21 번길 3", "와우산로21번길 3"),
        ("첨단 3 로", "첨단 3로"),
        ("첨단 3 대로 9", "첨단 3대로 9"),
        ("을지로 4 가", "을지로4가"),
        ("창신 2 동", "창신2동"),
        ("은하아파트 103 동 1204 호", "은하아파트 103동 1204호"),
        ("한밭대로 88, 6 층", "한밭대로 88, 6층"),
        ("신촌리 45 번지", "신촌리 45번지"),
        ("Tower 7 층", "Tower 7층"),
    ] {
        assert_eq!(latin(spaced), latin(joined), "{spaced}");
    }
    check(&[
        ("세종대로 14 길", "sejong-daero 14-gil"),
        ("와우산로 21 번길 3", "wausan-ro 21beon-gil 3"),
        (
            "은하아파트 103 동 1204 호",
            "eunha apartment 103-dong 1204-ho",
        ),
        // Only if it stands alone, and only after a number.
        ("한밭대로 88 동아빌딩", "hanbat-daero 88 donga building"),
        ("한밭대로 88 가동", "hanbat-daero 88 ga-dong"),
        ("세종대로 길", "sejong-daero gil"),
    ]);
}

/// Ordinary words that end like a unit, alone and in compounds.
#[test]
fn ordinary_words() {
    check(&[
        ("입구", "ipgu"),
        ("출구", "chulgu"),
        ("3번출구", "3beonchulgu"),
        ("거리", "geori"),
        ("카페거리", "cafe geori"),
        ("상가", "sangga"),
        ("지하상가", "jihasangga"),
        ("가구", "gagu"),
        ("관리", "gwalli"),
        ("시설관리", "siseolgwalli"),
        ("먹자골목거리", "meokjagolmokgeori"),
        ("도시락델리", "dosirakdelli"),
        ("개인택시", "gaeintaeksi"),
        ("강화도", "ganghwado"),
        ("대구", "daegu"),
        ("대구시 중구", "daegu-si jung-gu"),
        // Real places that end the same.
        ("평택시", "pyeongtaek-si"),
        ("분당구", "bundang-gu"),
        ("의관리", "uigwan-ri"),
        ("송라면", "songna-myeon"),
    ]);
}

/// Loanwords have the spelling of their own language, with a space next to them,
/// and units keep their hyphen.
#[test]
fn loanwords() {
    check(&[
        ("디지털로 300", "digital-ro 300"),
        ("디지털로26길 5", "digital-ro 26-gil 5"),
        ("가산디지털1로 168", "gasan digital 1-ro 168"),
        ("월드컵로", "world cup-ro"),
        ("월드컵대로", "world cup-daero"),
        ("월드컵북로 396", "world cup buk-ro 396"),
        ("올림픽로35길", "olympic-ro 35-gil"),
        ("88올림픽로", "88 olympic-ro"),
        ("테크노밸리로", "techno valley-ro"),
        ("센트럴파크로", "central park-ro"),
        ("차이나타운로", "chinatown-ro"),
        ("명지오션시티8로", "myeongji ocean city 8-ro"),
        ("디지털단지로", "digital danji-ro"),
        // No unit before a loanword.
        ("종로타워", "jongno tower"),
        ("서초동아파트", "seochodong apartment"),
        ("에이스타워 3층", "eiseu tower 3cheung"),
        ("퀸스타운", "kwinseu town"),
        ("캠퍼스타운", "campus town"),
        ("스타타워", "star tower"),
        ("롯데마트A", "rotde mart A"),
        ("SK빌딩", "SK building"),
        ("시티동 101호", "city-dong 101-ho"),
        // Brands that end like a unit.
        ("유니클로", "uniqlo"),
        ("애슐리", "ashley"),
        ("삿뽀로", "sapporo"),
        ("투다리", "tudari"),
        // Korean, or a word of its own.
        ("빛그린로", "bitgeurin-ro"),
        ("테라스파크", "teraseu park"),
    ]);
}

/// Only the road is `Yonsei`, with or without a number. The rest is by sound.
#[test]
fn yonsei_ro() {
    check(&[
        ("연세로", "yonsei-ro"),
        ("연세로 50", "yonsei-ro 50"),
        ("연세로2길 5", "yonsei-ro 2-gil 5"),
        ("연세대길", "yeonsedae-gil"),
        ("연세빌딩", "yeonse building"),
        ("신연세로", "sinyeonse-ro"),
    ]);
}

/// Buildings, blocks and floors.
#[test]
fn building_parts() {
    insta::assert_snapshot!(lines(&[
        "A동",
        "A동 101호",
        "가동",
        "가동 101호",
        "3가동",
        "B1층",
        "지하1층",
        "5층",
        "101동202호",
        "상가동 2층",
        "LG로",
        "KBS가",
    ]));
}

#[test]
fn spaces_next_to_numbers_letters_and_punctuation() {
    insta::assert_snapshot!(lines(&[
        "신림동123-4",
        "제2롯데월드",
        "SK빌딩",
        "롯데마트A",
        "화정동(상무대로)",
        "(화정동)상무대로",
        "우동,중동",
        "읍.면.동",
        "동·서",
        "Seoul 종로구 5 Tower",
        " 종로구  12 ",
    ]));
}

#[test]
fn known_limits() {
    insta::assert_snapshot!(lines(&[
        // Loanwords that no entry has: Energy, Harmony-ro.
        "에너지",
        "하모니로",
        // Official by sound, `Asanbaelli-ro`, and two that overlap: Dos Tacos.
        "아산밸리로",
        "도스타코스",
        // Names of companies, some of them official on roads: Samsung-ro.
        "삼성로",
        // An added n: Hangnyeoul.
        "학여울",
        // A road and another name in one word: Gyeongchun-ro yanggol 2-gil.
        "경춘로양골2길",
        // No spaces: only the last unit has a hyphen.
        "서울시강남구테헤란로 152",
        // A Korean word that ends like a unit, and is in no list.
        "막걸리",
        // A real village, read as the word.
        "관리 12",
        // Letters that are not a syllable give no form, and the sign stays.
        "ㄱ동",
        "㈜한빛",
    ]));
}

/// None of the hyphens counts as a mark: `transliterate_both` would take out
/// those that the kana table writes for `ー` too.
#[test]
fn has_no_form_without_marks() {
    let latin = transliterate_both("종로구 5-7", Some("ko"), None).expect("has a form");
    assert_eq!(latin.usual.text, "jongno-gu 5-7");
    assert_eq!(latin.usual.without_marks, None);
}

proptest! {
    /// Any syllables, and what is typed next to them.
    #[test]
    fn has_a_form_in_ascii(
        text in "([가-힣]|[가동로길리구시도호층]|[0-9A-Z,.()/ -]){0,24}[가-힣]",
    ) {
        let form = transliterate(&text, Some("ko"), Some("KR")).expect("has a form");
        prop_assert!(form.is_ascii(), "{form:?}");
    }

    /// A number and its unit give the same with and without a space.
    #[test]
    fn a_space_after_a_number_is_ignored(
        name in "[가-힣]{1,5}[로길동리구]?",
        number in 1_u32..2000,
        unit in "길|번길|로|대로|가|동|호|층",
        rest in "( [0-9]{1,3})?",
    ) {
        let form = |text: String| transliterate(&text, Some("ko"), None);
        let joined = form(format!("{name} {number}{unit}{rest}"));
        prop_assert_eq!(form(format!("{name} {number} {unit}{rest}")), joined);
    }

    /// Loanwords next to each other, to numbers and to units.
    #[test]
    fn has_a_form_in_ascii_with_loanwords(
        text in "(디지털|월드컵|스타|타워|에코|그린|아트|센터|[가-힣]|[로길동]|[0-9A-Z ·]){1,12}[가-힣]",
    ) {
        let form = transliterate(&text, Some("ko"), None).expect("has a form");
        prop_assert!(form.chars().all(|c| c.is_ascii() || c == '·'), "{form:?}");
        prop_assert!(!form.contains("--"), "{form:?}");
    }

    #[test]
    fn never_panics(text in "\\PC{0,24}", hangul in "[\\p{Hangul}0-9 ·]{0,12}") {
        for text in [format!("{text}{hangul}"), format!("{hangul}{text}")] {
            transliterate(&text, Some("ko"), Some("KR"));
        }
    }
}
