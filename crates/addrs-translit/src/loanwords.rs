//! Loanwords in Korean names that people write as in the language they come from:
//! `디지털로` is `digital-ro`, not `dijiteol-ro`.
//!
//! The decision log has the counts behind the list, and what is left out: "Korean
//! loanwords: their own spelling, with a space".

/// The loanwords, in order. Some are here only because a shorter one is in them:
/// without `스타일`, it would be `star il`. Two in a row, such as `테크노밸리`, need no
/// entry of their own.
#[rustfmt::skip]
const LOANWORDS: &[(&str, &str)] = &[
    ("갤러리", "gallery"), ("갤러리아", "galleria"), ("골프", "golf"), ("그랜드", "grand"),
    ("그린", "green"), ("글로벌", "global"), ("네스카페", "nescafe"),
    ("뉴질랜드", "new zealand"), ("뉴캐슬", "newcastle"), ("뉴타운", "new town"),
    ("다운타운", "downtown"), ("돈부리", "donburi"), ("디자인", "design"),
    ("디지털", "digital"), ("랜드", "land"), ("랜드로버", "land rover"),
    ("랜드마크", "landmark"), ("레이크", "lake"), ("로데오", "rodeo"), ("로봇", "robot"),
    ("리조트", "resort"), ("마리나", "marina"), ("마린", "marine"), ("마트", "mart"),
    ("맨션", "mansion"), ("머스타드", "mustard"), ("멀티미디어", "multimedia"),
    ("메디컬", "medical"), ("메트로", "metro"), ("메트로폴리스", "metropolis"),
    ("모닝글로리", "morning glory"), ("모텔", "motel"), ("미디어", "media"),
    ("바리스타", "barista"), ("바우하우스", "bauhaus"), ("바이오", "bio"), ("밸리", "valley"),
    ("베이커리", "bakery"), ("벡스코", "bexco"), ("벤처", "venture"), ("브랜드", "brand"),
    ("브레이크", "break"), ("비스타", "vista"), ("비즈니스", "business"),
    ("빌딩", "building"), ("빌라", "villa"), ("빌라쥬", "village"), ("빌리지", "village"),
    ("사이언스", "science"), ("삿뽀로", "sapporo"), ("삿포로", "sapporo"), ("센터", "center"),
    ("센트럴", "central"), ("슈퍼", "super"), ("슈퍼마켓", "supermarket"),
    ("슈퍼맨", "superman"), ("스마트", "smart"), ("스마트폰", "smartphone"),
    ("스시로", "sushiro"), ("스카이", "sky"), ("스퀘어", "square"), ("스타", "star"),
    ("스타디움", "stadium"), ("스타벅스", "starbucks"), ("스타일", "style"),
    ("스타일리스트", "stylist"), ("스타트", "start"), ("스타트업", "startup"),
    ("스타필드", "starfield"), ("스토리", "story"), ("스파크", "spark"), ("스포츠", "sports"),
    ("시에스타", "siesta"), ("시티", "city"), ("아울렛", "outlet"), ("아일랜드", "island"),
    ("아카데미", "academy"), ("아카데미아", "academia"), ("아쿠아마린", "aquamarine"),
    ("아트", "art"), ("아트리움", "atrium"), ("아파트", "apartment"), ("애슐리", "ashley"),
    ("야키토리", "yakitori"), ("어드벤처", "adventure"), ("에버랜드", "everland"),
    ("에어포트", "airport"), ("에코", "eco"), ("엑스포", "expo"), ("오션", "ocean"),
    ("오피스", "office"), ("오피스텔", "officetel"), ("올림픽", "olympic"),
    ("월드컵", "world cup"), ("유니버시티", "university"), ("유니클로", "uniqlo"),
    ("유엔", "un"), ("이니스프리", "innisfree"), ("인스타", "insta"),
    ("차이나타운", "chinatown"), ("카페", "cafe"), ("카페테리아", "cafeteria"),
    ("캐슬", "castle"), ("캠퍼스", "campus"), ("컨벤션", "convention"),
    ("컨벤시아", "convensia"), ("코스타", "costa"), ("코엑스", "coex"),
    ("코인워시", "coin wash"), ("킨텍스", "kintex"), ("타운", "town"), ("타워", "tower"),
    ("터미널", "terminal"), ("테크", "tech"), ("테크노", "techno"),
    ("테크노폴리스", "technopolis"), ("테크놀러지", "technology"),
    ("테크놀로지", "technology"), ("테크닉", "technic"), ("투다리", "tudari"),
    ("트윈", "twin"), ("트윈스", "twins"), ("파스타", "pasta"), ("파크", "park"),
    ("패밀리", "family"), ("패션", "fashion"), ("팩토리", "factory"), ("페스타", "festa"),
    ("플라자", "plaza"), ("피스타치오", "pistachio"), ("피에스타", "fiesta"),
    ("하버", "harbor"), ("하버드", "harvard"), ("하우스", "house"), ("하우징", "housing"),
    ("하이테크", "hi-tech"), ("호텔", "hotel"), ("히스토리", "history"), ("힐링", "healing"),
    ("힐스", "hills"), ("힐스테이트", "hillstate"), ("힐튼", "hilton"),
];

/// Loanwords only at the start of a word, or right after another one. Elsewhere
/// they are mostly something else: `빛그린` is a Korean name, `테라스파크` is a "terrace
/// park", and `샤인스타` a "shine star".
const ONLY_AT_START: [&str; 3] = ["그린", "스파크", "인스타"];

/// The length of a syllable in UTF-8.
const LEN: usize = '가'.len_utf8();

/// A part of a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part<'a> {
    Korean(&'a str),
    /// In Latin letters.
    Loanword(&'static str),
}

/// The best way to split a word up to some syllable.
#[derive(Debug, Clone, Copy, Default)]
struct Split {
    /// The syllables in loanwords.
    covered: usize,
    loanwords: usize,
    /// The loanword that ends here: its length in syllables, and its spelling.
    last: Option<(usize, &'static str)>,
}

impl Split {
    /// Whether this has more syllables in loanwords, or as many in fewer words.
    fn is_better(&self, other: &Self) -> bool {
        (self.covered, other.loanwords) > (other.covered, self.loanwords)
    }
}

/// Takes `word`, which is all syllables, apart at its loanwords. `None` if it has
/// none.
///
/// Loanwords can overlap: `에이스타워` has `스타` and `타워`. The split with the most
/// syllables in loanwords counts, then the one with the fewest loanwords, then the
/// one with the later loanword: `에이스` and `타워`.
pub(crate) fn split(word: &str) -> Option<Vec<Part<'_>>> {
    let syllables = word.len() / LEN;
    let start = (0..syllables).find(|&at| starting(word, at).next().is_some())?;
    // The best split of the text before each syllable, and of all of it.
    let mut best = vec![Split::default(); syllables + 1];
    for at in start..=syllables {
        // This syllable's place is reached with a loanword that ends here, or with
        // one more Korean syllable.
        if at > start && best[at - 1].is_better(&best[at]) {
            best[at] = Split {
                last: None,
                ..best[at - 1]
            };
        }
        let here = best[at];
        for (korean, latin) in starting(word, at) {
            if at > 0 && here.last.is_none() && ONLY_AT_START.contains(&korean) {
                continue;
            }
            let length = korean.len() / LEN;
            let with = Split {
                covered: here.covered + length,
                loanwords: here.loanwords + 1,
                last: Some((length, latin)),
            };
            // The starts come in order, so of two equal ones the later stays.
            let end = &mut best[at + length];
            if !end.is_better(&with) {
                *end = with;
            }
        }
    }
    parts(word, &best)
}

/// The loanwords that start at a syllable of `word`.
fn starting(word: &str, at: usize) -> impl Iterator<Item = (&'static str, &'static str)> {
    let rest = word.get(at * LEN..).unwrap_or("");
    let first = rest.get(..LEN);
    let from = first.map_or(LOANWORDS.len(), |first| {
        LOANWORDS.partition_point(|(korean, _)| *korean < first)
    });
    let same_first = LOANWORDS[from..]
        .iter()
        .take_while(move |(korean, _)| first.is_some_and(|first| korean.starts_with(first)));
    same_first
        .filter(move |(korean, _)| rest.starts_with(korean))
        .copied()
}

/// Reads the best split from its end. `None` if it has no loanword.
fn parts<'a>(word: &'a str, best: &[Split]) -> Option<Vec<Part<'a>>> {
    let mut parts = Vec::new();
    let mut at = best.len() - 1;
    // Where the Korean part that is not written yet ends.
    let mut end = at;
    let push_korean = |parts: &mut Vec<_>, range: std::ops::Range<usize>| {
        let korean = word.get(range.start * LEN..range.end * LEN);
        parts.extend(korean.filter(|part| !part.is_empty()).map(Part::Korean));
    };
    while at > 0 {
        let Some((length, latin)) = best[at].last else {
            at -= 1;
            continue;
        };
        push_korean(&mut parts, at..end);
        parts.push(Part::Loanword(latin));
        at -= length;
        end = at;
    }
    push_korean(&mut parts, 0..end);
    parts.reverse();
    let has_loanword = parts.iter().any(|part| matches!(part, Part::Loanword(_)));
    has_loanword.then_some(parts)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn show(word: &str) -> String {
        let parts = split(word).unwrap_or_else(|| vec![Part::Korean(word)]);
        let parts = parts.iter().map(|part| match part {
            Part::Korean(text) => *text,
            Part::Loanword(latin) => latin,
        });
        parts.collect::<Vec<_>>().join("|")
    }

    /// In order, each word once, and none that the others give anyway.
    #[test]
    fn list_is_consistent() {
        assert!(LOANWORDS.is_sorted_by(|a, b| a.0 < b.0));
        for (korean, latin) in LOANWORDS {
            assert!(korean.chars().all(|c| matches!(c, '가'..='힣')), "{korean}");
            assert!(korean.chars().count() > 1, "{korean}");
            let is_plain = |c: char| c.is_ascii_lowercase() || c == ' ' || c == '-';
            assert!(latin.chars().all(is_plain), "{latin}");
            assert_eq!(show(korean), *latin);
        }
        for word in ONLY_AT_START {
            assert!(LOANWORDS.iter().any(|(korean, _)| *korean == word));
        }
    }

    /// The most syllables, then the fewest words, then the later word.
    #[test]
    fn overlaps() {
        for (word, expected) in [
            ("에이스타워", "에이스|tower"),
            ("퀸스타운", "퀸스|town"),
            ("캠퍼스타운", "campus|town"),
            ("스타타워", "star|tower"),
            ("테크노밸리", "techno|valley"),
        ] {
            assert_eq!(show(word), expected, "{word}");
        }
    }

    /// Longer words that have a shorter one in them.
    #[test]
    fn longer_words_win() {
        for (word, expected) in [
            ("갤러리아", "galleria"),
            ("하버드", "harvard"),
            ("브레이크", "break"),
            ("바리스타", "barista"),
            ("히스토리", "history"),
            ("유니버시티", "university"),
            ("머스타드", "mustard"),
            ("피스타치오", "pistachio"),
            ("스타트", "start"),
            ("랜드로버", "land rover"),
            ("스타일", "style"),
            ("스파크", "spark"),
        ] {
            assert_eq!(show(word), expected, "{word}");
        }
    }

    #[test]
    fn some_only_at_the_start_or_after_a_loanword() {
        assert_eq!(show("그린공원"), "green|공원");
        assert_eq!(show("에코그린"), "eco|green");
        assert_eq!(split("빛그린산단"), None);
        assert_eq!(show("빛그린타운"), "빛그린|town");
        assert_eq!(show("스파크플러스"), "spark|플러스");
        assert_eq!(show("테라스파크"), "테라스|park");
        assert_eq!(show("인스타헤어"), "insta|헤어");
        assert_eq!(show("샤인스타의원"), "샤인|star|의원");
    }

    proptest! {
        /// The parts give the word back, and no two Korean ones are next to each
        /// other.
        #[test]
        fn parts_cover_the_word(
            word in "([가-힣]|스타|타워|테크노|그린|에코|파크|디지털){0,10}",
        ) {
            let Some(parts) = split(&word) else {
                return Ok(());
            };
            let mut rest = word.as_str();
            let mut was_korean = false;
            for part in parts {
                let is_korean = matches!(part, Part::Korean(_));
                prop_assert!(!(is_korean && was_korean));
                was_korean = is_korean;
                let next = match part {
                    Part::Korean(korean) => rest.strip_prefix(korean),
                    Part::Loanword(latin) => LOANWORDS
                        .iter()
                        .filter(|(_, other)| *other == latin)
                        .find_map(|(korean, _)| rest.strip_prefix(korean)),
                };
                prop_assert!(next.is_some(), "{word}: {rest}");
                rest = next.unwrap_or("");
            }
            prop_assert_eq!(rest, "");
        }
    }
}
