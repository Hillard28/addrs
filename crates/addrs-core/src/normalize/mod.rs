//! Unicode normalization for matching, with a map back to the stored string.
//!
//! [`normalize`] gives the match form of the dictionary schema
//! (`docs/spec/dictionaries.md`, "Terms"): [invisible characters](is_ignored)
//! dropped, `´` written as `'`, NFKC, full case folding, `İ`, `I`, `i` and `ı`
//! all written as `i`, NFKC again, apostrophes (`’`, `ʼ`) written as `'` and
//! hyphens (U+2010) as `-`, then every run of whitespace replaced by
//! one space. `Straße` and `STRASSE` both become `strasse`, `１２` becomes
//! `12`, `№` becomes `no`, `Int’l` becomes `int'l`.
//!
//! The four letters are one in every language, because Turkish and
//! Azerbaijani capitals are typed both as `CADDESİ` and as `CADDESI`. So the
//! result is for comparing, not for showing: `sokağı` becomes `sokaği`,
//! which is not a word.
//!
//! [`normalize_tokens`] does the same for each token on its own. Text that
//! has been tokenized should go through it: normalized as one string, `12½`
//! becomes `121⁄2`, which reads as 121/2.
//!
//! # The map
//!
//! Every position in the normalized text maps back to a range of the stored
//! string, always whole grapheme clusters: both letters of the `fi` that
//! comes from `ﬁ` map to that one character. A few clusters are normalized
//! together with the one before them and share its range: Hangul letters
//! that compose into one syllable (`ㄱㅏ`), combining marks that start a
//! cluster of their own, and whitespace that is replaced by one space.
//!
//! A dropped character is in no such range, unless it is between two parts
//! that are normalized together. The range of a longer piece of text covers
//! the ones inside it: `strasse` maps to all of `stra\u{AD}ße`.
//!
//! # Forms for expansion
//!
//! [`Normalized::accent_free`], [`Normalized::ascii`] and
//! [`Normalized::ascii_in`] write a text without accents or in plain ASCII, and
//! [`Normalized::plain_letters`] writes Arabic and Hebrew with fewer letters.
//! They keep the map. Unlike the match form they are for showing, so they
//! start from the text itself, through [`Normalized::visible`].

mod forms;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::ops::Range;

use icu_casemap::CaseMapper;
use icu_normalizer::ComposingNormalizerBorrowed;
use icu_normalizer::properties::{
    CanonicalCombiningClassMapBorrowed, CanonicalCompositionBorrowed,
};
use icu_segmenter::GraphemeClusterSegmenter;

use crate::tokenize::{Token, TokenKind};

/// The version of the match form, which lookup files are built with.
///
/// Raise it whenever [`normalize`] gives another result for any text, even
/// one character: through a change here, or through new Unicode data in an
/// ICU4X upgrade. A lookup file with another version is refused; without
/// that, some of its phrases would silently never be found. The test
/// `match_form_changes_need_a_new_version` fails until this is done.
pub const MATCH_FORM_VERSION: u32 = 3;

const FRACTION_SLASH: char = '\u{2044}';
const DOTLESS_I: char = 'ı';
const DOT_ABOVE: char = '\u{307}';

/// Whether [`normalize`] drops `c`: soft hyphens, direction marks, zero width
/// spaces, word joiners and byte order marks. None can be seen, and none is
/// part of a spelling: they come from line breaking, right-to-left layout, and
/// copy and paste.
///
/// ZERO WIDTH NON-JOINER (U+200C) and ZERO WIDTH JOINER (U+200D) are kept.
/// Persian and several Indic scripts are spelled with them.
pub fn is_ignored(c: char) -> bool {
    matches!(
        c,
        '\u{AD}'
            | '\u{61C}'
            | '\u{200B}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

/// The acute accent as a character of its own, which is typed for an
/// apostrophe (`O´Connell`), and GREEK OXIA, its canonical equivalent. NFKC
/// makes a space and a combining accent of them, so they are replaced before
/// it.
fn is_acute(c: char) -> bool {
    matches!(c, '\u{B4}' | '\u{1FFD}')
}

/// What [`normalize`] writes as `'`, besides [`is_acute`]: the characters
/// that are typed for an apostrophe or look like one, the Hebrew geresh
/// included. They are replaced after NFKC, which gives some of them: U+02BC
/// from `ŉ`, two U+2032 from `″`.
///
/// Not among them: the quotation marks `‚ ‹ ›`, and `ꞌ ʾ ʿ`, which are letters.
///
/// The plain-ASCII form has to write each of them as `'` too, except the
/// backtick, which is ASCII, and the geresh, which is Hebrew. And the tokenizer
/// has to keep each of them inside a word, between two letters.
fn is_apostrophe(c: char) -> bool {
    matches!(
        c,
        '`' | '\u{2B9}'
            | '\u{2BB}'
            | '\u{2BC}'
            | '\u{2BD}'
            | '\u{2C8}'
            | '\u{5F3}'
            | '\u{2018}'
            | '\u{2019}'
            | '\u{201B}'
            | '\u{2032}'
    )
}

/// Whether `c` is typed for an apostrophe: whether [`normalize`] writes it, by
/// itself, as `'`. That is `'`, `’`, the backtick, `´` and others like them, in
/// full width too.
///
/// ```
/// use addrs_core::normalize::is_typed_apostrophe;
///
/// assert!(['\'', '’', '`', '´', 'ʼ'].into_iter().all(is_typed_apostrophe));
/// assert!(!is_typed_apostrophe('"'));
/// ```
pub fn is_typed_apostrophe(c: char) -> bool {
    // The full-width forms, and the canonical equivalents of `ʹ` and the
    // backtick.
    matches!(c, '\'' | '\u{374}' | '\u{1FEF}' | '\u{FF07}' | '\u{FF40}')
        || is_acute(c)
        || is_apostrophe(c)
}

/// What [`normalize`] writes as `-`: U+2010 HYPHEN, which NFKC also makes of
/// U+2011, and the Hebrew maqaf. Dashes and the minus sign stay, as they are
/// not hyphens to the tokenizer either.
///
/// The plain-ASCII form has to write each of them as `-` too, except the
/// maqaf, which is Hebrew.
fn is_hyphen(c: char) -> bool {
    matches!(c, '\u{5BE}' | '\u{2010}')
}

/// A range of the stored string, in code points and in bytes. Both are
/// 0-based, end-exclusive and on grapheme cluster boundaries.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StoredRange {
    /// The range in Unicode code points, the unit of stored ranges.
    pub chars: Range<usize>,
    /// The range in UTF-8 bytes, for slicing in Rust.
    pub bytes: Range<usize>,
}

/// Normalized text and where each part of it came from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Normalized {
    text: String,
    /// In order, covering all of `text` without gaps. Their stored ranges
    /// leave out only dropped characters.
    pieces: Vec<Piece>,
}

/// A piece of the normalized text and the stored range it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    /// Where the piece starts in the normalized text, in bytes. It ends
    /// where the next one starts.
    start: usize,
    stored: StoredRange,
    /// Whether the piece is ASCII on both sides, with each byte coming from
    /// the byte at the same place in `stored`. If not, all of the piece
    /// comes from all of `stored`.
    is_bytewise: bool,
}

impl Normalized {
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The part of the stored string that `range`, a byte range of
    /// [`text`](Self::text), came from. `None` if `range` is empty, or is
    /// not a range of the text on character boundaries.
    pub fn stored_range(&self, range: Range<usize>) -> Option<StoredRange> {
        if self.text.get(range.clone())?.is_empty() {
            return None;
        }
        let first = self.stored_byte(range.start)?;
        let last = self.stored_byte(range.end.checked_sub(1)?)?;
        Some(StoredRange {
            chars: first.chars.start..last.chars.end,
            bytes: first.bytes.start..last.bytes.end,
        })
    }

    /// The stored range that the byte at `at` came from.
    fn stored_byte(&self, at: usize) -> Option<StoredRange> {
        let after = self.pieces.partition_point(|piece| piece.start <= at);
        let piece = self.pieces.get(after.checked_sub(1)?)?;
        if !piece.is_bytewise {
            return Some(piece.stored.clone());
        }
        let offset = at - piece.start;
        let (char, byte) = (
            piece.stored.chars.start + offset,
            piece.stored.bytes.start + offset,
        );
        Some(StoredRange {
            chars: char..char + 1,
            bytes: byte..byte + 1,
        })
    }
}

/// The normalized text of each token of a string.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NormalizedTokens {
    normalized: Normalized,
    /// Where each token ends in the normalized text, in bytes.
    ends: Vec<usize>,
}

impl NormalizedTokens {
    /// The normalized text of the token at `index`.
    pub fn get(&self, index: usize) -> Option<&str> {
        self.normalized.text.get(self.range(index)?)
    }

    /// The normalized text of every token, in order.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        (0..self.ends.len()).filter_map(|index| self.get(index))
    }

    /// Where the token at `index` is in the text of
    /// [`normalized`](Self::normalized), in bytes.
    pub fn range(&self, index: usize) -> Option<Range<usize>> {
        let end = *self.ends.get(index)?;
        let start = match index.checked_sub(1) {
            Some(before) => *self.ends.get(before)?,
            None => 0,
        };
        Some(start..end)
    }

    /// The normalized tokens one after the other, with the map back to the
    /// stored string. The text alone does not show where a token ends:
    /// `12½` is `121/2` here.
    pub fn normalized(&self) -> &Normalized {
        &self.normalized
    }
}

/// Normalizes `text` for matching. Normalizing the result again changes
/// nothing. See the [module documentation](self).
///
/// ```
/// use addrs_core::normalize;
///
/// let normalized = normalize("Große  Straße");
/// assert_eq!(normalized.text(), "grosse strasse");
///
/// // "strasse" is code points 7 to 13 of the stored string.
/// let stored = normalized.stored_range(7..14).unwrap();
/// assert_eq!(stored.chars, 7..13);
/// ```
pub fn normalize(text: &str) -> Normalized {
    let mut out = Normalized::default();
    out.text.reserve(text.len());
    Appender::new(&mut out, 0, 0, FRACTION_SLASH).append(text);
    out
}

/// Normalizes each of the `tokens` of `text` on its own.
///
/// The result of a token depends only on its own text and kind: it is what
/// [`normalize`] gives for that text, except that in a
/// [number](TokenKind::Number) the fraction slash U+2044 becomes `/`. So `½`,
/// `1⁄2`, `1/2` and `１／２` are all `1/2`. No text is composed or whitespace
/// collapsed across two tokens. A token of nothing but
/// [dropped characters](is_ignored) is empty.
///
/// `tokens` must come from `text`. A token whose range is not in `text`
/// gives an empty string.
///
/// ```
/// use addrs_core::{normalize_tokens, tokenize};
///
/// let text = "12½ Main";
/// let normalized = normalize_tokens(text, &tokenize(text));
/// assert_eq!(normalized.iter().collect::<Vec<_>>(), ["12", "1/2", " ", "main"]);
/// ```
pub fn normalize_tokens(text: &str, tokens: &[Token]) -> NormalizedTokens {
    let mut out = NormalizedTokens::default();
    out.normalized.text.reserve(text.len());
    out.ends.reserve(tokens.len());
    for token in tokens {
        let fraction_slash = match token.kind {
            TokenKind::Number => '/',
            _ => FRACTION_SLASH,
        };
        Appender::new(
            &mut out.normalized,
            token.chars.start,
            token.bytes.start,
            fraction_slash,
        )
        .append(token.text(text).unwrap_or(""));
        out.ends.push(out.normalized.text.len());
    }
    out
}

/// Drops invisible characters and replaces the acute accent, then NFKC, then
/// full case folding, then one letter for the dotted and dotless i, then NFKC
/// again, then one apostrophe and one hyphen.
fn fold(text: &str) -> String {
    let nfkc = ComposingNormalizerBorrowed::new_nfkc();
    // First, so that what is on either side of one composes.
    let mut visible = Cow::Borrowed(text);
    if visible.contains(is_ignored) {
        visible = Cow::Owned(visible.replace(is_ignored, ""));
    }
    if visible.contains(is_acute) {
        visible = Cow::Owned(visible.replace(is_acute, "'"));
    }
    let folded = CaseMapper::new()
        .fold_string(&nfkc.normalize(&visible))
        .into_owned();
    let folded = if folded.contains([DOTLESS_I, DOT_ABOVE]) {
        merge_i(&folded)
    } else {
        folded
    };
    let mut folded = if nfkc.is_normalized(&folded) {
        folded
    } else {
        nfkc.normalize(&folded).into_owned()
    };
    // Last, since NFKC gives some of them. Nothing composes with `'` or `-`,
    // so the result stays in NFKC.
    if folded.contains(is_apostrophe) {
        folded = folded.replace(is_apostrophe, "'");
    }
    if folded.contains(is_hyphen) {
        folded = folded.replace(is_hyphen, "-");
    }
    folded
}

/// Drops every dot above directly after `i` or `ı`, and turns `ı` into `i`.
/// Case folding has already turned `İ` into `i` and a dot above.
fn merge_i(folded: &str) -> String {
    let mut out = String::with_capacity(folded.len());
    let mut after_i = false;
    for c in folded.chars() {
        if after_i && c == DOT_ABOVE {
            continue;
        }
        after_i = matches!(c, 'i' | DOTLESS_I);
        out.push(if c == DOTLESS_I { 'i' } else { c });
    }
    out
}

/// Appends the normalized form of one stretch of stored text to a
/// [`Normalized`], without looking at what is already there.
struct Appender<'a> {
    out: &'a mut Normalized,
    /// Where this stretch starts in the normalized text.
    from: usize,
    /// Where the next stored character is, in code points and bytes.
    char: usize,
    byte: usize,
    /// What the fraction slash is written as.
    fraction_slash: char,
}

/// Grapheme clusters that are normalized together.
struct Group<'a> {
    /// The dropped characters between the group before and this one.
    dropped: &'a str,
    /// Where the group is in the text, in bytes.
    start: usize,
    end: usize,
    text: &'a str,
    /// The normalized form of the first cluster, which is the group's while
    /// it is a single one.
    folded: String,
    is_single: bool,
    /// The last character of the group's normalized form.
    last: Option<char>,
}

impl<'a> Appender<'a> {
    fn new(out: &'a mut Normalized, char: usize, byte: usize, fraction_slash: char) -> Self {
        let from = out.text.len();
        Self {
            out,
            from,
            char,
            byte,
            fraction_slash,
        }
    }

    fn append(self, text: &str) {
        if text.is_ascii() {
            self.append_ascii(text);
        } else {
            self.append_clusters(text);
        }
    }

    /// The fast path. ASCII is already in NFKC, folding it is lowercasing
    /// it, the backtick is its only other apostrophe, and its only cluster of
    /// two characters is a line break, which is whitespace.
    fn append_ascii(mut self, text: &str) {
        let mut rest = text;
        while !rest.is_empty() {
            let run = bytewise_len(rest.as_bytes());
            let (bytewise, after) = rest.split_at(run);
            if !bytewise.is_empty() {
                let start = self.out.text.len();
                if bytewise.contains('`') {
                    self.out.text.push_str(&bytewise.replace('`', "'"));
                } else {
                    self.out.text.push_str(bytewise);
                }
                if let Some(added) = self.out.text.get_mut(start..) {
                    added.make_ascii_lowercase();
                }
                self.push_piece(start, bytewise, true);
            }
            // The run ends at the end of the text or at whitespace that is
            // not a single space.
            rest = after.trim_start_matches(char::is_whitespace);
            let whitespace = &after[..after.len() - rest.len()];
            if !whitespace.is_empty() {
                let start = self.out.text.len();
                self.out.text.push(' ');
                self.push_piece(start, whitespace, false);
            }
        }
    }

    fn append_clusters(mut self, text: &str) {
        let ccc = CanonicalCombiningClassMapBorrowed::new();
        let composition = CanonicalCompositionBorrowed::new();
        let mut start = 0;
        let mut group: Option<Group<'_>> = None;
        for end in GraphemeClusterSegmenter::new().segment_str(text) {
            let Some(cluster) = text.get(start..end).filter(|c| !c.is_empty()) else {
                continue;
            };
            let folded = fold(cluster);
            if folded.is_empty() {
                // Dropped. What follows can still belong to the group before.
                start = end;
                continue;
            }
            let (first, last) = (folded.chars().next(), folded.chars().next_back());
            // A cluster is normalized together with the one before it if it
            // starts with a mark, or with a character that composes with
            // the end of the one before it. The mark U+0345 is folded to a
            // letter, but NFKC has sorted it among the other marks by then.
            let composed = group
                .as_ref()
                .and_then(|group| composition.compose(group.last?, first?));
            let is_mark = [first, cluster.chars().next()]
                .into_iter()
                .flatten()
                .any(|c| ccc.get_u8(c) != 0);
            match &mut group {
                Some(group) if is_mark || composed.is_some() => {
                    group.text = text.get(group.start..end).unwrap_or(group.text);
                    group.end = end;
                    group.is_single = false;
                    group.last = if folded.chars().nth(1).is_none() && composed.is_some() {
                        composed
                    } else {
                        last
                    };
                }
                _ => {
                    let group_end = group.as_ref().map_or(0, |group| group.end);
                    let next = Group {
                        dropped: text.get(group_end..start).unwrap_or(""),
                        start,
                        end,
                        text: cluster,
                        folded,
                        is_single: true,
                        last,
                    };
                    if let Some(done) = group.replace(next) {
                        self.push_group(done);
                    }
                }
            }
            start = end;
        }
        if let Some(done) = group {
            self.push_group(done);
        }
    }

    fn push_group(&mut self, group: Group<'_>) {
        self.char += group.dropped.chars().count();
        self.byte += group.dropped.len();
        let folded = if group.is_single {
            group.folded
        } else {
            fold(group.text)
        };
        let start = self.out.text.len();
        let mut after_space = self.out.text.get(self.from..).unwrap_or("").ends_with(' ');
        // Whitespace that is part of a run belongs to the piece the run
        // started in, and so does the rest of its group.
        let continues = after_space && folded.starts_with(char::is_whitespace);
        for c in folded.chars() {
            let is_space = c.is_whitespace();
            if is_space && after_space {
                continue;
            }
            self.out.text.push(match c {
                _ if is_space => ' ',
                FRACTION_SLASH => self.fraction_slash,
                c => c,
            });
            after_space = is_space;
        }
        match self.out.pieces.last_mut() {
            Some(piece) if continues => {
                self.char += group.text.chars().count();
                self.byte += group.text.len();
                piece.stored.chars.end = self.char;
                piece.stored.bytes.end = self.byte;
            }
            _ => self.push_piece(start, group.text, false),
        }
    }

    /// Records that the normalized text from `start` came from `stored`,
    /// the next part of the stored string.
    fn push_piece(&mut self, start: usize, stored: &str, is_bytewise: bool) {
        let chars = self.char..self.char + stored.chars().count();
        let bytes = self.byte..self.byte + stored.len();
        (self.char, self.byte) = (chars.end, bytes.end);
        self.out.pieces.push(Piece {
            start,
            stored: StoredRange { chars, bytes },
            is_bytewise,
        });
    }
}

/// How many bytes of ASCII text can be lowercased where they are: up to the
/// first whitespace that is not a single space between other characters.
fn bytewise_len(text: &[u8]) -> usize {
    let is_whitespace = |at: usize| text.get(at).is_some_and(|&b| char::from(b).is_whitespace());
    (0..text.len())
        .find(|&at| is_whitespace(at) && (text[at] != b' ' || is_whitespace(at + 1)))
        .unwrap_or(text.len())
}
