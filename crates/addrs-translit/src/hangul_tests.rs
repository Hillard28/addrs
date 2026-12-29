use super::*;

/// The lists in order, each word once, and none that another entry covers.
#[test]
fn lists_are_consistent() {
    assert!(PROVINCES.is_sorted_by(|a, b| a < b));
    for unit in "가길구군도동로리면시읍".chars() {
        let Some(ordinary) = ordinary(unit) else {
            assert!(matches!(unit, '가' | '도'));
            continue;
        };
        let lists = [ordinary.words, ordinary.compounds, ordinary.endings];
        for list in lists {
            assert!(list.is_sorted_by(|a, b| a < b), "{list:?}");
        }
        for word in lists.into_iter().flatten() {
            assert!(word.ends_with(unit) && word.chars().all(is_syllable));
            assert!(is_ordinary(word, unit), "{word}");
            assert_eq!(split(word), None, "{word} never gets here");
            let is_covered = |ends: &[&str], least: usize| {
                let mut before = ends.iter().filter_map(|end| word.strip_suffix(end));
                before.any(|before| !before.is_empty() && before.len() >= least * LEN)
            };
            assert!(!is_covered(ordinary.compounds, 2), "{word}");
            assert!(!is_covered(ordinary.endings, 0), "{word}");
            let times = lists.into_iter().flatten().filter(|other| *other == word);
            assert_eq!(times.count(), 1, "{word}");
        }
    }
}

/// Names of places that end like an ordinary word.
#[test]
fn places_that_end_like_a_word_keep_their_unit() {
    for (word, unit) in [
        ("평택시", '시'),
        ("대전시", '시'),
        ("분당구", '구'),
        ("영도구", '구'),
        ("영등포구", '구'),
        ("기장군", '군'),
        ("의관리", '리'),
        ("송라면", '면'),
        ("경기도", '도'),
        ("대한민국제주도", '도'),
    ] {
        assert!(!is_ordinary(word, unit), "{word}");
    }
}

/// Every syllable by itself, and between two others: only Latin letters.
#[test]
fn every_syllable_has_a_reading() {
    for c in '가'..='힣' {
        for text in [c.to_string(), format!("각{c}학"), format!("흙{c}이")] {
            let mut out = String::new();
            read(&text, &mut out);
            assert!(out.bytes().all(|b| b.is_ascii_lowercase()), "{text}: {out}");
            assert!(out.len() >= text.chars().count(), "{text}: {out}");
        }
    }
}
