//! Tokens for token-level accuracy: UAX #29 word segments holding a letter
//! or digit, with Han, Hiragana and Katakana split one character per token.
//! Thai, Lao, Khmer and Burmese go through ICU4X's dictionary segmenter.

use icu_segmenter::WordSegmenter;
use icu_segmenter::options::WordBreakInvariantOptions;

use crate::testset::Text;
use crate::unicode::{is_han_or_kana, is_letter_or_digit};

/// The tokens of `text`, as code point ranges `(start, end)`, in order.
pub fn tokens(text: &Text<'_>) -> Vec<(u32, u32)> {
    let chars = text.chars();
    let mut out = Vec::new();
    let segmenter = WordSegmenter::new_dictionary(WordBreakInvariantOptions::default());
    let mut previous: Option<usize> = None;
    for at in segmenter.segment_str(text.raw()) {
        let Some(end) = text.char_offset(at) else {
            continue;
        };
        if let Some(start) = previous
            && start < end
        {
            split_segment(chars, start, end, &mut out);
        }
        previous = Some(end);
    }
    out
}

/// Adds the tokens of one word segment: each Han or kana letter on its own,
/// and each run of other characters that holds a letter or digit.
fn split_segment(chars: &[char], start: usize, end: usize, out: &mut Vec<(u32, u32)>) {
    let mut run_start = start;
    let mut run_has_word = false;
    let flush = |from: usize, to: usize, has_word: bool, out: &mut Vec<(u32, u32)>| {
        if has_word && from < to {
            out.push((offset(from), offset(to)));
        }
    };
    for (at, &c) in chars.iter().enumerate().take(end).skip(start) {
        if is_han_or_kana(c) {
            flush(run_start, at, run_has_word, out);
            if is_letter_or_digit(c) {
                out.push((offset(at), offset(at + 1)));
            }
            run_start = at + 1;
            run_has_word = false;
        } else if is_letter_or_digit(c) {
            run_has_word = true;
        }
    }
    flush(run_start, end, run_has_word, out);
}

fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(raw: &str) -> Vec<String> {
        let text = Text::new(raw);
        tokens(&text)
            .into_iter()
            .map(|(s, e)| text.slice(s, e).unwrap_or_default().to_owned())
            .collect()
    }

    #[test]
    fn latin_words_without_punctuation() {
        assert_eq!(
            words("12 Oak St., Elmton, 4B"),
            ["12", "Oak", "St", "Elmton", "4B"]
        );
        assert!(words(" , - ").is_empty());
    }

    #[test]
    fn han_and_kana_split_per_character() {
        assert_eq!(
            words("東京都港区1-2 アパート"),
            [
                "東", "京", "都", "港", "区", "1", "2", "ア", "パ", "ー", "ト"
            ]
        );
    }

    #[test]
    fn han_and_kana_are_defined_as_in_the_tokenizer() {
        for c in char::MIN..=char::MAX {
            assert_eq!(
                is_han_or_kana(c),
                addrs_core::tokenize::is_han_or_kana(c),
                "U+{:04X}",
                u32::from(c)
            );
        }
    }

    #[test]
    fn thai_uses_the_dictionary_segmenter() {
        let thai = words("ถนนสุขุมวิท");
        assert!(thai.len() >= 2, "{thai:?}");
        assert_eq!(thai.concat(), "ถนนสุขุมวิท");
    }

    #[test]
    fn tokens_are_sorted_and_disjoint() {
        let text = Text::new("Rue de l'Église 5, 75001 Paris 東京");
        let toks = tokens(&text);
        assert!(toks.windows(2).all(|w| w[0].1 <= w[1].0));
        assert!(toks.iter().all(|&(s, e)| s < e));
    }
}
