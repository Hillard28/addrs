//! Lines up a parser's output parts (label plus normalized text, no
//! offsets, as libpostal returns them) with the record's `raw` string, to
//! get code point ranges.
//!
//! Text is compared after [`fold`] (NFKC plus full case folding), one
//! grapheme cluster of `raw` at a time, so a parser's own lowercasing and
//! compatibility folding are not counted as errors. Two characters that
//! are both neither letters, digits nor whitespace also match each other:
//! libpostal rewrites punctuation and symbols one for one (`’` → `'`,
//! `–` → `-`) before parsing.
//!
//! Parts are placed left to right. Each is split at whitespace into pieces
//! (libpostal joins a part's tokens with a space where the input had a
//! gap). After a placed part, the next piece may only skip characters that
//! are not letters or digits: libpostal drops separators and stray
//! punctuation, never words. After a part that could not be placed, the
//! next piece is searched for further on, starting at a word boundary.

use addrs_core::Label;

use crate::testset::{Span, Text};
use crate::unicode::{fold, is_han_or_kana, is_letter_or_digit};

/// One part of a parser's output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    pub label: Label,
    pub text: String,
}

/// The ranges found for a record's parts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Aligned {
    /// Placed parts, sorted by `start`, not overlapping.
    pub spans: Vec<Span>,
    /// Labels of parts that could not be placed, in output order.
    pub unplaced: Vec<Label>,
}

/// `raw` after [`fold`], one grapheme cluster at a time, with the
/// grapheme each folded character came from.
struct Folded {
    chars: Vec<char>,
    /// Code point range in `raw` of the grapheme behind each folded char.
    origin: Vec<(u32, u32)>,
}

impl Folded {
    fn new(raw: &str) -> Self {
        let text = Text::new(raw);
        let mut chars = Vec::with_capacity(text.len());
        let mut origin = Vec::with_capacity(text.len());
        let bounds: Vec<usize> = text.boundaries().collect();
        for pair in bounds.windows(2) {
            let (start, end) = (pair[0], pair[1]);
            let grapheme: String = text.chars()[start..end].iter().collect();
            let range = (to_u32(start), to_u32(end));
            for c in fold(&grapheme).chars() {
                chars.push(c);
                origin.push(range);
            }
        }
        Self { chars, origin }
    }
}

/// Lines up `components` with `raw`.
pub fn align(raw: &str, components: &[Component]) -> Aligned {
    let folded = Folded::new(raw);
    let mut out = Aligned::default();
    let mut cursor = 0;
    let mut strict = true;
    for component in components {
        match place(&folded, cursor, strict, &component.text) {
            Some((start, end)) => {
                let mut range = (folded.origin[start].0, folded.origin[end - 1].1);
                // Two parts can end inside one grapheme whose folded form
                // is longer than one character (`ß` → `ss`); keep the
                // spans apart.
                if let Some(last) = out.spans.last() {
                    range.0 = range.0.max(last.end);
                }
                if range.0 < range.1 {
                    out.spans.push(Span {
                        label: component.label,
                        start: range.0,
                        end: range.1,
                    });
                    cursor = end;
                    strict = true;
                } else {
                    out.unplaced.push(component.label);
                    strict = false;
                }
            }
            None => {
                out.unplaced.push(component.label);
                strict = false;
            }
        }
    }
    out
}

/// Finds one part at or after `cursor`: the folded range from its first
/// piece's start to its last piece's end.
fn place(folded: &Folded, cursor: usize, strict: bool, text: &str) -> Option<(usize, usize)> {
    let text = fold(text);
    let pieces: Vec<Vec<char>> = text
        .split_whitespace()
        .map(|piece| piece.chars().collect())
        .collect();
    let mut at = cursor;
    let mut start = None;
    for (index, piece) in pieces.iter().enumerate() {
        let found = if index == 0 && !strict {
            find_at_boundary(&folded.chars, at, piece)
        } else {
            find_skipping_separators(&folded.chars, at, piece)
        }?;
        start.get_or_insert(found);
        at = found + piece.len();
    }
    start.map(|start| (start, at))
}

/// The first match of `piece` at or after `from`, skipping only
/// characters that are not letters or digits.
fn find_skipping_separators(chars: &[char], from: usize, piece: &[char]) -> Option<usize> {
    let mut pos = from;
    while pos + piece.len() <= chars.len() {
        if matches_at(chars, pos, piece) {
            return Some(pos);
        }
        if is_letter_or_digit(chars[pos]) {
            return None;
        }
        pos += 1;
    }
    None
}

/// The first match of `piece` at or after `from` that starts a word: at
/// `from`, after a character that is not a letter or digit, or next to a
/// Han or kana character (written without spaces).
fn find_at_boundary(chars: &[char], from: usize, piece: &[char]) -> Option<usize> {
    let first = *piece.first()?;
    (from..=chars.len().checked_sub(piece.len())?).find(|&pos| {
        let starts_word = pos == from
            || !is_letter_or_digit(chars[pos - 1])
            || !is_letter_or_digit(first)
            || is_han_or_kana(chars[pos - 1])
            || is_han_or_kana(first);
        starts_word && matches_at(chars, pos, piece)
    })
}

fn matches_at(chars: &[char], pos: usize, piece: &[char]) -> bool {
    !piece.is_empty()
        && chars.get(pos..pos + piece.len()).is_some_and(|window| {
            window
                .iter()
                .zip(piece)
                .all(|(&a, &b)| a == b || (is_mark(a) && is_mark(b)))
        })
}

/// Punctuation or a symbol: neither a letter, a digit nor whitespace.
fn is_mark(c: char) -> bool {
    !is_letter_or_digit(c) && !c.is_whitespace()
}

fn to_u32(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use Label::*;

    fn parts(list: &[(Label, &str)]) -> Vec<Component> {
        list.iter()
            .map(|&(label, text)| Component {
                label,
                text: text.to_owned(),
            })
            .collect()
    }

    /// The text each placed span covers, with its label.
    fn placed(raw: &str, list: &[(Label, &str)]) -> (Vec<(Label, String)>, Vec<Label>) {
        let aligned = align(raw, &parts(list));
        let text = Text::new(raw);
        let spans = aligned
            .spans
            .iter()
            .map(|s| {
                let covered = text.slice(s.start, s.end).unwrap_or_default();
                (s.label, covered.to_owned())
            })
            .collect();
        (spans, aligned.unplaced)
    }

    fn owned(list: &[(Label, &str)]) -> Vec<(Label, String)> {
        list.iter().map(|&(l, t)| (l, t.to_owned())).collect()
    }

    #[test]
    fn lowercased_parts_with_dropped_commas() {
        let (spans, unplaced) = placed(
            "12 Oak St., Elmton, CA 90210",
            &[
                (HouseNumber, "12"),
                (Road, "oak st."),
                (City, "elmton"),
                (State, "ca"),
                (Postcode, "90210"),
            ],
        );
        assert_eq!(
            spans,
            owned(&[
                (HouseNumber, "12"),
                (Road, "Oak St."),
                (City, "Elmton"),
                (State, "CA"),
                (Postcode, "90210"),
            ])
        );
        assert!(unplaced.is_empty());
    }

    #[test]
    fn compatibility_forms_and_case_folding() {
        let (spans, unplaced) = placed(
            "ＭＡＩＮ Straße 7",
            &[(Road, "main strasse"), (HouseNumber, "7")],
        );
        assert_eq!(
            spans,
            owned(&[(Road, "ＭＡＩＮ Straße"), (HouseNumber, "7")])
        );
        assert!(unplaced.is_empty());
    }

    #[test]
    fn rewritten_punctuation_matches() {
        let (spans, _) = placed("O’Brien Rd – North", &[(Road, "o'brien rd - north")]);
        assert_eq!(spans, owned(&[(Road, "O’Brien Rd – North")]));
    }

    #[test]
    fn han_parts_touch_without_gaps() {
        let (spans, unplaced) = placed(
            "東京都港区六本木1-2",
            &[
                (City, "東京都"),
                (Suburb, "港区六本木"),
                (HouseNumber, "1-2"),
            ],
        );
        assert_eq!(
            spans,
            owned(&[
                (City, "東京都"),
                (Suburb, "港区六本木"),
                (HouseNumber, "1-2"),
            ])
        );
        assert!(unplaced.is_empty());
    }

    #[test]
    fn a_part_that_differs_is_unplaced_and_the_rest_still_place() {
        // Folding never turns æ into ae, so this part can't be placed.
        let (spans, unplaced) = placed(
            "Ærøvej 3, Odense",
            &[(Road, "aerovej"), (HouseNumber, "3"), (City, "odense")],
        );
        assert_eq!(spans, owned(&[(HouseNumber, "3"), (City, "Odense")]));
        assert_eq!(unplaced, [Road]);
    }

    #[test]
    fn a_strict_search_never_skips_a_word() {
        // "oak" follows "12" directly; "st" may not jump over "Oak".
        let (spans, unplaced) = placed("12 Oak St", &[(HouseNumber, "12"), (Road, "st")]);
        assert_eq!(spans, owned(&[(HouseNumber, "12")]));
        assert_eq!(unplaced, [Road]);
    }

    #[test]
    fn after_an_unplaced_part_the_search_starts_at_a_word() {
        // "st" must not match inside "Elmstead".
        let (spans, unplaced) = placed(
            "Elmstead St 4",
            &[(Road, "elm road"), (Road, "st"), (HouseNumber, "4")],
        );
        assert_eq!(spans, owned(&[(Road, "St"), (HouseNumber, "4")]));
        assert_eq!(unplaced, [Road]);
    }

    #[test]
    fn empty_or_whitespace_parts_are_unplaced() {
        let (spans, unplaced) = placed("Oak", &[(Road, " "), (City, "oak")]);
        assert_eq!(spans, owned(&[(City, "Oak")]));
        assert_eq!(unplaced, [Road]);
    }

    #[test]
    fn parts_inside_one_expanded_grapheme_never_overlap() {
        // "ß" folds to "ss"; two parts claiming one "s" each share the
        // grapheme, so the second has nothing left.
        let aligned = align("ß", &parts(&[(Road, "s"), (City, "s")]));
        assert_eq!(aligned.spans.len(), 1);
        assert_eq!(aligned.unplaced, [City]);
    }

    proptest! {
        #[test]
        fn never_panics_and_spans_are_sorted_in_bounds(
            raw in "\\PC{0,40}",
            texts in proptest::collection::vec("\\PC{0,12}", 0..6),
        ) {
            let components: Vec<Component> = texts
                .into_iter()
                .zip(Label::ALL.iter().cycle())
                .map(|(text, &label)| Component { label, text })
                .collect();
            let aligned = align(&raw, &components);
            let len = raw.chars().count() as u32;
            prop_assert_eq!(aligned.spans.len() + aligned.unplaced.len(), components.len());
            for span in &aligned.spans {
                prop_assert!(span.start < span.end && span.end <= len);
            }
            prop_assert!(aligned.spans.windows(2).all(|w| w[0].end <= w[1].start));
        }

        #[test]
        fn lowercased_words_of_the_string_always_place(
            words in proptest::collection::vec("[A-Za-zÀ-ÿ0-9]{1,8}", 1..8),
            seps in proptest::collection::vec("(, | |; | - )", 8),
        ) {
            let mut raw = String::new();
            for (i, word) in words.iter().enumerate() {
                if i > 0 {
                    raw.push_str(&seps[i]);
                }
                raw.push_str(word);
            }
            let components: Vec<Component> = words
                .iter()
                .map(|w| Component { label: Road, text: w.to_lowercase() })
                .collect();
            let aligned = align(&raw, &components);
            prop_assert!(aligned.unplaced.is_empty(), "{:?}", aligned);
            prop_assert_eq!(aligned.spans.len(), words.len());
        }
    }
}
