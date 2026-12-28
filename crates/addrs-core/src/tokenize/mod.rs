//! The tokenizer: Unicode word boundaries plus address rules.
//!
//! A token gets one label from the parser. Two tokens of one part can still
//! get the same label, but one token covering two parts can never be
//! labelled right. So the rules join only what is never two parts, and split
//! what UAX #29 joins when it can be.
//!
//! # Rules
//!
//! Text is cut at the word boundaries of [UAX #29], keeping only those that
//! are also grapheme cluster boundaries. UAX #29 keeps `'`, `‘` and `’` inside
//! a word when they stand between two letters: `O'Brien`. The backtick, `´`,
//! `‛` and `′`, which are typed for them, follow the same rule: ``O`Brien``
//! and `L´Hospitalet` are one token. At the start or the end of a word,
//! doubled, or next to a digit, each of them is its own token: `` `Main` `` is
//! three. Then:
//!
//! 1. **Whitespace.** A run of whitespace is one token.
//! 2. **Han, Hiragana and Katakana** ([`is_han_or_kana`]) are one token per
//!    character, with any marks on it.
//! 3. **Periods.** A period between two digits stays inside the number
//!    (`3.5`). A run of at least two single letters with a period between
//!    each is one token, with the period after the last letter if there is
//!    one: `N.W.`, `P.O.`, `U.S.A`. A single letter has no other letter or
//!    digit right next to it, so `P.O.Box` is `P.O.` and `Box`.
//!    Hangul syllables are not single letters. Every other period is its own
//!    token: `St.Louis` and `St. Louis` have the same word and punctuation
//!    tokens, and `N.` is two tokens.
//! 4. **Number separators.** Any other character UAX #29 joins two digits
//!    with is its own token: the comma, semicolon, apostrophe and their
//!    full-width and Arabic forms. `12,75001` is three tokens. The fraction
//!    slash U+2044 is the exception: `1⁄2` is one token.
//! 5. **Digits next to Hangul** are split from it: `101동` is `101` and `동`.
//! 6. **Number sign.** `#` is joined to a letter or digit right after it
//!    (`#5`, `#4B`), unless a digit comes right before the `#` (`5#301` is
//!    three tokens) or what follows is Han, kana, Thai, Lao, Khmer or
//!    Burmese.
//! 7. **Fractions.** Digit, slash, digit is one token when it is a proper
//!    fraction (`1/2`, not `2/1`), is not followed by another slash, and
//!    comes after a number and one hyphen or a run of whitespace without a
//!    line break: `12 1/2`, `12-1/2`. Any other slash is its own token, since
//!    `5/12 Smith St` can be unit 5, number 12.
//!
//! Digits are decimal digits of any script, and full-width digits, letters,
//! periods, slashes, hyphens, backticks and number signs follow the same rules
//! as ASCII.
//!
//! Known limit: `Unit 3 1/2 Smith St` reads `1/2` as a fraction, although
//! it can be unit 3, then unit 1, number 2. And a mark that separates two
//! words without a space is read as an apostrophe: ``Glencoe`Road``.
//!
//! Thai, Lao, Khmer and Burmese runs are not split into words yet: each run
//! is one token.
//!
//! [UAX #29]: https://www.unicode.org/reports/tr29/

mod chars;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::ops::Range;

use icu_segmenter::options::WordBreakInvariantOptions;
use icu_segmenter::{GraphemeClusterSegmenter, WordSegmenter};

use chars::Class;
pub use chars::{is_han_or_kana, is_line_break, is_unspaced};

/// What a token is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    /// Letters and no digit: `Main`, `O'Brien`, `N.W.`, `#B`.
    Word,
    /// Digits or other numbers and no letter: `12`, `3.5`, `1/2`, `½`, `#5`.
    Number,
    /// Letters and digits: `4B`, `5th`, `#4B`.
    Alphanumeric,
    /// One Han, Hiragana or Katakana character that is a letter or a number.
    Ideograph,
    Punctuation,
    Symbol,
    Whitespace,
    /// Control and format characters, marks without a base, unassigned code
    /// points.
    Other,
}

/// A piece of a string, with its range in code points and in bytes. Both
/// ranges are 0-based, end-exclusive and on grapheme cluster boundaries.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Token {
    pub kind: TokenKind,
    /// The range in Unicode code points, the unit of stored ranges.
    pub chars: Range<usize>,
    /// The range in UTF-8 bytes, for slicing in Rust.
    pub bytes: Range<usize>,
}

impl Token {
    /// The token's text, or `None` if `text` is not the string it came from
    /// and does not have the token's byte range.
    pub fn text<'a>(&self, text: &'a str) -> Option<&'a str> {
        text.get(self.bytes.clone())
    }
}

/// Splits `text` into tokens. The tokens are in order and cover all of
/// `text`, whitespace included, without overlapping. See the
/// [module documentation](self) for the rules.
///
/// ```
/// use addrs_core::tokenize;
///
/// let text = "12 1/2 N.W. Main St #5";
/// let tokens: Vec<_> = tokenize(text)
///     .iter()
///     .filter_map(|token| token.text(text))
///     .filter(|text| *text != " ")
///     .collect();
/// assert_eq!(tokens, ["12", "1/2", "N.W.", "Main", "St", "#5"]);
/// ```
pub fn tokenize(text: &str) -> Vec<Token> {
    let clusters = clusters(text);
    let pieces = Pieces {
        ranges: split(text, &clusters),
        clusters: &clusters,
    };
    pieces.join()
}

/// A grapheme cluster and where it is.
#[derive(Debug)]
struct Cluster<'a> {
    text: &'a str,
    class: Class,
    chars: Range<usize>,
    bytes: Range<usize>,
}

fn clusters(text: &str) -> Vec<Cluster<'_>> {
    let mut out: Vec<Cluster<'_>> = Vec::with_capacity(text.len());
    let (mut byte, mut char) = (0, 0);
    for end in GraphemeClusterSegmenter::new().segment_str(text) {
        let Some(cluster) = text.get(byte..end).filter(|c| !c.is_empty()) else {
            continue;
        };
        let char_end = char + cluster.chars().count();
        out.push(Cluster {
            text: cluster,
            class: Class::of(cluster),
            chars: char..char_end,
            bytes: byte..end,
        });
        (byte, char) = (end, char_end);
    }
    out
}

/// Cuts the text into pieces, as ranges of clusters: UAX #29 and every rule
/// that splits (1 to 5).
fn split(text: &str, clusters: &[Cluster<'_>]) -> Vec<Range<usize>> {
    // Han, kana, Thai, Lao, Khmer and Burmese runs don't go through the
    // segmenter, so it needs no dictionary or LSTM model for them. What still
    // reaches it (a Thai mark on a Latin letter, five Burmese symbols) makes
    // ICU4X report a missing model in debug builds, then carry on without it.
    let segmenter =
        WordSegmenter::new_for_non_complex_scripts(WordBreakInvariantOptions::default());
    let is_segmented = |class| {
        !matches!(
            class,
            Class::Whitespace | Class::HanOrKana(_) | Class::Unspaced
        )
    };
    let mut pieces = Vec::with_capacity(clusters.len());
    let mut start = 0;
    while let Some(first) = clusters.get(start) {
        let run = |belongs: &dyn Fn(Class) -> bool| {
            let rest = clusters.iter().skip(start);
            start + rest.take_while(|c| belongs(c.class)).count()
        };
        let end = match first.class {
            Class::HanOrKana(_) => start + 1,
            Class::Whitespace | Class::Unspaced => run(&|class| class == first.class),
            _ => run(&is_segmented),
        };
        if is_segmented(first.class) {
            let offset = first.bytes.start;
            let run_text = text.get(offset..clusters[end - 1].bytes.end).unwrap_or("");
            let (mut from, mut at) = (start, start);
            for boundary in segmenter.segment_str(&with_mid_letters(run_text)) {
                while at < end && clusters[at].bytes.end <= offset + boundary {
                    at += 1;
                }
                // A word boundary inside a cluster is not a token boundary.
                if at > from && clusters[at - 1].bytes.end == offset + boundary {
                    split_segment(clusters, from..at, &mut pieces);
                    from = at;
                }
            }
            if from < end {
                split_segment(clusters, from..end, &mut pieces);
            }
        } else {
            pieces.push(start..end);
        }
        start = end;
    }
    pieces
}

/// `text` with each character that is typed for an apostrophe, but that UAX #29
/// does not join letters across, replaced by one that it does. Every
/// replacement has as many bytes as the character, so boundaries are the same
/// in both.
fn with_mid_letters(text: &str) -> Cow<'_, str> {
    if !text.contains(|c| chars::mid_letter_for(c).is_some()) {
        return Cow::Borrowed(text);
    }
    let replaced = text.chars().map(|c| chars::mid_letter_for(c).unwrap_or(c));
    Cow::Owned(replaced.collect())
}

/// Splits one UAX #29 word segment at periods, number separators and between
/// digits and Hangul (rules 3 to 5).
fn split_segment(clusters: &[Cluster<'_>], segment: Range<usize>, pieces: &mut Vec<Range<usize>>) {
    let mut from = segment.start;
    let mut left = None;
    for at in segment.clone() {
        let class = clusters[at].class;
        if class == Class::Format {
            continue;
        }
        let right = clusters[at + 1..segment.end]
            .iter()
            .map(|c| c.class)
            .find(|&class| class != Class::Format);
        if left.is_some() && right.is_some() && is_split_out(&clusters[at], left, right) {
            if from < at {
                pieces.push(from..at);
            }
            pieces.push(at..at + 1);
            from = at + 1;
        } else if from < at
            && matches!(
                (left, class),
                (Some(Class::Digit), Class::Hangul) | (Some(Class::Hangul), Class::Digit)
            )
        {
            pieces.push(from..at);
            from = at;
        }
        left = Some(class);
    }
    if from < segment.end {
        pieces.push(from..segment.end);
    }
}

/// Whether a cluster inside a word segment is a token of its own, given the
/// classes on either side of it.
fn is_split_out(cluster: &Cluster<'_>, left: Option<Class>, right: Option<Class>) -> bool {
    if !matches!(cluster.class, Class::Punctuation | Class::Symbol) {
        return false;
    }
    let between_digits = left == Some(Class::Digit) && right == Some(Class::Digit);
    chars::base(cluster.text).is_some_and(|c| {
        if chars::is_period(c) {
            !between_digits
        } else {
            between_digits && chars::is_number_separator(c)
        }
    })
}

/// The pieces of a text, as ranges of its clusters.
struct Pieces<'a> {
    ranges: Vec<Range<usize>>,
    clusters: &'a [Cluster<'a>],
}

impl Pieces<'_> {
    /// Turns pieces into tokens: the rules that join (3, 6 and 7).
    fn join(&self) -> Vec<Token> {
        let mut tokens = Vec::with_capacity(self.ranges.len());
        let mut at = 0;
        while at < self.ranges.len() {
            let end = if self.is_joined_number_sign(at) {
                self.initials_end(at + 1).unwrap_or(at + 2)
            } else if let Some(end) = self.initials_end(at) {
                end
            } else if self.is_fraction(at) {
                at + 3
            } else {
                at + 1
            };
            tokens.extend(self.token(at..end));
            at = end;
        }
        tokens
    }

    fn token(&self, pieces: Range<usize>) -> Option<Token> {
        let start = self.ranges.get(pieces.start)?.start;
        let end = self.ranges.get(pieces.end.checked_sub(1)?)?.end;
        let clusters = self.clusters.get(start..end)?;
        let (first, last) = (clusters.first()?, clusters.last()?);
        Some(Token {
            kind: kind(clusters),
            chars: first.chars.start..last.chars.end,
            bytes: first.bytes.start..last.bytes.end,
        })
    }

    fn piece(&self, at: usize) -> &[Cluster<'_>] {
        self.ranges
            .get(at)
            .and_then(|range| self.clusters.get(range.clone()))
            .unwrap_or(&[])
    }

    /// The piece's cluster, if it is a single one.
    fn single(&self, at: usize) -> Option<&Cluster<'_>> {
        match self.piece(at) {
            [cluster] => Some(cluster),
            _ => None,
        }
    }

    /// Whether the piece at `at` is a number sign joined to the next piece.
    fn is_joined_number_sign(&self, at: usize) -> bool {
        let is_sign = self
            .single(at)
            .is_some_and(|c| chars::is_number_sign(c.text));
        let after_digit = at
            .checked_sub(1)
            .and_then(|before| self.piece(before).last())
            .is_some_and(|c| c.class == Class::Digit);
        let before_word = self
            .piece(at + 1)
            .first()
            .is_some_and(|c| matches!(c.class, Class::Letter | Class::Hangul | Class::Digit));
        is_sign && !after_digit && before_word
    }

    /// If at least two single letters with periods between them start at
    /// `at`, the end of that run, including a last period.
    fn initials_end(&self, at: usize) -> Option<usize> {
        let (mut end, mut letters) = (at, 0);
        while self.single(end).is_some_and(|c| c.class == Class::Letter) {
            letters += 1;
            end += 1;
            let is_period = self
                .single(end)
                .and_then(|c| chars::base(c.text))
                .is_some_and(chars::is_period);
            if !is_period {
                break;
            }
            end += 1;
        }
        (letters >= 2).then_some(end)
    }

    /// Whether the three pieces from `at` are a proper single-digit fraction
    /// right after a number.
    fn is_fraction(&self, at: usize) -> bool {
        let digit = |at| self.single(at).and_then(|c| chars::digit_value(c.text));
        let is_slash = |at| self.single(at).is_some_and(|c| chars::is_slash(c.text));
        let (Some(numerator), Some(denominator)) = (digit(at), digit(at + 2)) else {
            return false;
        };
        let is_proper = 0 < numerator && numerator < denominator;
        is_proper && is_slash(at + 1) && !is_slash(at + 3) && self.is_right_after_number(at)
    }

    /// Whether a number, then one hyphen or whitespace on the same line,
    /// comes before the piece at `at`.
    fn is_right_after_number(&self, at: usize) -> bool {
        let Some(number) = at.checked_sub(2) else {
            return false;
        };
        let gap = self.piece(at - 1);
        let is_space = gap
            .iter()
            .all(|c| c.class == Class::Whitespace && !c.text.contains(chars::is_line_break));
        let is_hyphen = matches!(gap, [c] if chars::is_hyphen(c.text));
        (is_space || is_hyphen) && kind(self.piece(number)) == TokenKind::Number
    }
}

/// The kind of a token made of `clusters`.
fn kind(clusters: &[Cluster<'_>]) -> TokenKind {
    let has = |wanted: &[Class]| clusters.iter().any(|c| wanted.contains(&c.class));
    let has_letter = has(&[Class::Letter, Class::Hangul, Class::Unspaced]);
    match (has_letter, has(&[Class::Digit])) {
        (true, true) => return TokenKind::Alphanumeric,
        (true, false) => return TokenKind::Word,
        (false, true) => return TokenKind::Number,
        (false, false) => {}
    }
    let first = clusters
        .iter()
        .map(|c| c.class)
        .find(|&class| class != Class::Format);
    match first {
        Some(Class::HanOrKana(kind)) => kind,
        Some(Class::Whitespace) => TokenKind::Whitespace,
        Some(Class::Punctuation) => TokenKind::Punctuation,
        Some(Class::Symbol) => TokenKind::Symbol,
        _ => TokenKind::Other,
    }
}
