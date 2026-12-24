//! Finds the phrases of a dictionary in tokenized text
//! (`docs/spec/dictionaries.md`, "Phrase lookups").

use std::iter::FusedIterator;
use std::ops::Range;

use addrs_core::normalize::{NormalizedTokens, StoredRange, normalize};
use addrs_core::tokenize::{Token, TokenKind};
use fst::raw::CompiledAddr;

use super::{Lookup, Reading};

/// How many ways to read the periods and slashes of one stretch of text are
/// followed at the same time. Each one can double them, so there has to be a
/// limit, but only ways that some phrase starts with count. The converted
/// libpostal dictionaries need far fewer.
const MAX_PATHS: usize = 8;

/// Finds the phrases of `lookups` in a text, from left to right.
///
/// `lookups` are the lookup files of one language and of [`ALL`](crate::ALL),
/// searched as one dictionary; for several languages, search once for each.
/// `tokens` are those of the text, and `normalized` is what
/// [`normalize_tokens`](addrs_core::normalize_tokens) gives for them.
///
/// The longest phrase that starts at a token wins, and the search goes on
/// after it, so phrases never overlap. A phrase starts and ends where tokens
/// do: `straße` is not found in `Hauptstraße`.
///
/// # Accents
///
/// A phrase is also found without its accents and in plain ASCII: `Direccion`
/// is `dirección`, and `Gard` and `Gaard` are the Danish `gård`. All accents
/// have to be left out, and forms of one or two letters are not found.
///
/// # Periods
///
/// - A period right after a word may be left out of the phrase, whether it is
///   a token of its own (`St.`) or the last one of initials (`P.O.`). So `St.`
///   is found both as `st` and as `st.`.
/// - Initials may also be read with none of their periods: `N.W.` is found as
///   `nw`, and `P.O Box` as `po box`. This counts only when no phrase matches
///   the same tokens without it, so that `C.R.` is `c.r.` and not also `cr`.
/// - After a period, a space of the phrase may be missing in the text:
///   `P.O.Box` is found as `p.o. box`.
/// - A period right after the last word is part of what was found, so that
///   replacing the phrase leaves none behind.
///
/// # Slashes
///
/// - A space next to a slash does not count, whether the text or the phrase
///   has it: `s/n`, `s / n` and `s/ n` are all found as `s / n`. It is never
///   the end of what was found: in `C/ Ocho`, that is `C/`.
/// - Single letters with only a slash between them are found all together or
///   not at all: `c/o` is not `c/` and an `o`. If a period follows the last
///   letter, it is an initial, and the rule does not apply: `C/J. Costa` has
///   the phrase `C/`.
///
/// Phrases that can be read in many of these ways at once are followed in at
/// most eight. The way that is closest to the text is always one of them.
///
/// Finding phrases allocates no memory.
///
/// ```no_run
/// use addrs_core::{normalize_tokens, tokenize};
/// use addrs_dict::{Checks, Lookup, find_phrases};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let en = Lookup::open(std::fs::read("en.fst")?, Checks::Full)?;
/// let all = Lookup::open(std::fs::read("all.fst")?, Checks::Full)?;
///
/// let text = "P.O.Box 12";
/// let tokens = tokenize(text);
/// let normalized = normalize_tokens(text, &tokens);
/// for phrase in find_phrases([&en, &all], &tokens, &normalized) {
///     let found = &text[phrase.stored().bytes];
///     for reading in phrase.readings() {
///         println!("{found}: {} ({})", reading.canonical, reading.category);
///     }
/// }
/// # Ok(())
/// # }
/// ```
pub fn find_phrases<'a, D: AsRef<[u8]>, const N: usize>(
    lookups: [&'a Lookup<D>; N],
    tokens: &'a [Token],
    normalized: &'a NormalizedTokens,
) -> Phrases<'a, D, N> {
    Phrases {
        lookups,
        text: Text { tokens, normalized },
        next: 0,
        row: LetterRow::default(),
    }
}

/// The phrases in a text, in order. Made by [`find_phrases`].
pub struct Phrases<'a, D, const N: usize> {
    lookups: [&'a Lookup<D>; N],
    text: Text<'a>,
    /// The token to go on from.
    next: usize,
    /// The row of letters looked at last.
    row: LetterRow,
}

impl<'a, D: AsRef<[u8]>, const N: usize> Iterator for Phrases<'a, D, N> {
    type Item = Phrase<'a, D, N>;

    fn next(&mut self) -> Option<Self::Item> {
        while self.next < self.text.tokens.len() {
            let start = self.next;
            self.next += 1;
            if self.text.is_empty(start) || self.row.is_split_at(self.text, start) {
                // A phrase starts at a visible token, and not between letters
                // that belong together.
                continue;
            }
            let found = self
                .lookups
                .map(|lookup| longest(lookup, self.text, start, &mut self.row).unwrap_or_default());
            let end = found.iter().map(|found| found.end).max().unwrap_or(0);
            // The files are one dictionary, so a phrase in one of them that
            // keeps the periods rules out those without them in all.
            let is_joined = found
                .iter()
                .filter(|found| found.end == end)
                .all(|found| found.is_joined);
            let Some(stored) = self.text.stored(start..end) else {
                continue;
            };
            self.next = end;
            return Some(Phrase {
                lookups: self.lookups,
                keys: found.map(|found| {
                    if found.end == end && found.is_joined == is_joined {
                        found.keys
                    } else {
                        Keys::default()
                    }
                }),
                tokens: start..end,
                stored,
                is_joined,
            });
        }
        None
    }
}

impl<D: AsRef<[u8]>, const N: usize> FusedIterator for Phrases<'_, D, N> {}

/// A dictionary phrase found in a text. Made by [`find_phrases`].
pub struct Phrase<'a, D, const N: usize> {
    lookups: [&'a Lookup<D>; N],
    /// What was found in each of `lookups`.
    keys: [Keys; N],
    tokens: Range<usize>,
    stored: StoredRange,
    is_joined: bool,
}

impl<'a, D: AsRef<[u8]>, const N: usize> Phrase<'a, D, N> {
    /// The tokens it covers, a period right after the last word included.
    pub fn tokens(&self) -> Range<usize> {
        self.tokens.clone()
    }

    /// The part of the stored string that these tokens cover.
    pub fn stored(&self) -> StoredRange {
        self.stored.clone()
    }

    /// Whether it is only found because initials were read without their
    /// periods: `J.R.` as `jr`. Such initials can also be a person's, so
    /// expansion keeps the text as written too.
    pub fn joins_initials(&self) -> bool {
        self.is_joined
    }

    /// What the phrase can stand for: at least one reading, each entry once.
    ///
    /// Those of the first lookup file come first. When the text matches
    /// several phrases (`St.` is both `st` and `st.`), those of the one closest
    /// to the text come first, and an entry that has several of them gets the
    /// flags of all.
    pub fn readings(&self) -> impl Iterator<Item = Reading<'a>> {
        self.repeated_readings()
            .enumerate()
            .filter_map(|(index, reading)| {
                let is_same = |other: &Reading<'_>| {
                    (other.category, other.canonical) == (reading.category, reading.canonical)
                };
                if self.repeated_readings().take(index).any(|r| is_same(&r)) {
                    return None;
                }
                let others = self.repeated_readings().skip(index + 1);
                Some(others.filter(is_same).fold(reading, |all, other| Reading {
                    is_canonical: all.is_canonical || other.is_canonical,
                    also_literal: all.also_literal || other.also_literal,
                    ..all
                }))
            })
    }

    /// Whether the phrase stands for more than one canonical form. Canonical
    /// forms with the same match form (`straße`, `strasse`) count as one.
    pub fn is_ambiguous(&self) -> bool {
        let mut readings = self.repeated_readings().map(|reading| reading.canonical);
        let Some(first) = readings.next() else {
            return false;
        };
        readings.any(|other| other != first && normalize(other).text() != normalize(first).text())
    }

    /// The readings of every key, one after the other.
    fn repeated_readings(&self) -> impl Iterator<Item = Reading<'a>> {
        self.lookups
            .into_iter()
            .zip(&self.keys)
            .flat_map(|(lookup, keys)| keys.iter().flat_map(|key| lookup.readings_with_value(key)))
    }
}

/// A text, as its tokens.
#[derive(Clone, Copy)]
struct Text<'a> {
    tokens: &'a [Token],
    normalized: &'a NormalizedTokens,
}

impl<'a> Text<'a> {
    /// A token's kind and normalized text.
    fn get(&self, index: usize) -> Option<(TokenKind, &'a str)> {
        let kind = self.tokens.get(index)?.kind;
        Some((kind, self.normalized.get(index)?))
    }

    /// Whether the token at `index` has nothing but dropped characters.
    fn is_empty(&self, index: usize) -> bool {
        self.normalized.get(index) == Some("")
    }

    /// The first token from `index` on that is not empty.
    fn visible_from(&self, index: usize) -> Option<usize> {
        (index..self.tokens.len()).find(|&at| !self.is_empty(at))
    }

    /// The last token before `index` that is not empty.
    fn visible_before(&self, index: usize) -> Option<usize> {
        (0..index).rev().find(|&at| !self.is_empty(at))
    }

    fn is_slash(&self, index: usize) -> bool {
        self.normalized.get(index) == Some("/")
    }

    /// Whether the token at `index` is one letter. A Hangul syllable is not,
    /// as in the tokenizer's initials.
    fn is_letter(&self, index: usize) -> bool {
        let Some((TokenKind::Word, text)) = self.get(index) else {
            return false;
        };
        let mut chars = text.chars();
        chars.next().is_some_and(|c| !matches!(c, '가'..='힣')) && chars.next().is_none()
    }

    /// Whether one of the two tokens is a single letter and the other a slash.
    fn is_letter_and_slash(&self, first: usize, second: usize) -> bool {
        (self.is_letter(first) && self.is_slash(second))
            || (self.is_slash(first) && self.is_letter(second))
    }

    /// Whether whitespace at `index` has a slash after it.
    fn is_before_slash(&self, index: usize) -> bool {
        (index..self.tokens.len())
            .find(|&at| {
                !self.is_empty(at)
                    && self.tokens.get(at).map(|token| token.kind) != Some(TokenKind::Whitespace)
            })
            .is_some_and(|at| self.is_slash(at))
    }

    fn stored(&self, tokens: Range<usize>) -> Option<StoredRange> {
        let covered = self.tokens.get(tokens)?;
        let (first, last) = (covered.first()?, covered.last()?);
        Some(StoredRange {
            chars: first.chars.start..last.chars.end,
            bytes: first.bytes.start..last.bytes.end,
        })
    }
}

/// Single letters and slashes that take turns, with nothing visible between
/// them: `s/n`, `d/b/a`.
#[derive(Default)]
struct LetterRow {
    /// All of them, with a slash before the first letter or after the last.
    tokens: Range<usize>,
    /// From the first letter to the last, if they belong together. Empty if
    /// there is only one, or if a period makes the last one an initial.
    together: Range<usize>,
}

impl LetterRow {
    /// Whether the tokens before `index` and from `index` on are letters and
    /// slashes that belong together, so that no phrase starts or ends there.
    ///
    /// Reads another row if `index` is not inside this one. Keeping the last
    /// one means that a long row is not read again at each of its tokens.
    fn is_split_at(&mut self, text: Text<'_>, index: usize) -> bool {
        let is_inside = |range: &Range<usize>| range.start < index && index < range.end;
        if !is_inside(&self.tokens) {
            let (before, after) = (text.visible_before(index), text.visible_from(index));
            match (before, after) {
                (Some(before), Some(after)) if text.is_letter_and_slash(before, after) => {
                    *self = Self::around(text, before);
                }
                _ => return false,
            }
        }
        is_inside(&self.together)
    }

    /// The row that the token at `index` is in.
    fn around(text: Text<'_>, index: usize) -> Self {
        let (mut first, mut last) = (index, index);
        while let Some(before) = text.visible_before(first)
            && text.is_letter_and_slash(before, first)
        {
            first = before;
        }
        while let Some(after) = text.visible_from(last + 1)
            && text.is_letter_and_slash(last, after)
        {
            last = after;
        }
        let tokens = first..last + 1;
        if text.is_slash(first) {
            first = text.visible_from(first + 1).unwrap_or(first);
        }
        if text.is_slash(last) {
            last = text.visible_before(last).unwrap_or(last);
        }
        let next = text.visible_from(last + 1);
        let is_initial = next.is_some_and(|at| text.normalized.get(at) == Some("."));
        let together = if is_initial { 0..0 } else { first..last + 1 };
        Self { tokens, together }
    }
}

/// The longest phrase found from some token on.
#[derive(Default)]
struct Found {
    /// The token after its last one.
    end: usize,
    keys: Keys,
    /// Whether the keys match only with [joined](Path::is_joined) initials.
    is_joined: bool,
}

/// The values of the FST keys that a stretch of text matches, the closest to
/// the text first.
#[derive(Clone, Copy, Default)]
struct Keys {
    values: [Option<u64>; MAX_PATHS],
}

impl Keys {
    fn iter(&self) -> impl Iterator<Item = u64> {
        self.values.iter().copied().flatten()
    }
}

/// What comes before a token. A token of nothing but dropped characters is
/// looked past.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Before {
    Start,
    /// A token with letters that does not end with a period.
    Word,
    Number,
    /// Any text that ends with a period.
    Period,
    Slash,
    Whitespace,
    Other,
}

impl Before {
    fn of(kind: TokenKind, text: &str) -> Self {
        match kind {
            _ if text.ends_with('.') => Before::Period,
            _ if text == "/" => Before::Slash,
            TokenKind::Word | TokenKind::Alphanumeric => Before::Word,
            TokenKind::Number => Before::Number,
            TokenKind::Whitespace => Before::Whitespace,
            _ => Before::Other,
        }
    }
}

/// The longest phrase of `lookup` that starts at the token at `start`.
fn longest<D: AsRef<[u8]>>(
    lookup: &Lookup<D>,
    text: Text<'_>,
    start: usize,
    row: &mut LetterRow,
) -> Option<Found> {
    let mut paths = Paths::from_root(lookup);
    let mut before = Before::Start;
    let mut found = None;
    for at in start.. {
        let Some((kind, token)) = text.get(at) else {
            break;
        };
        if token.is_empty() {
            continue;
        }
        match (before, kind) {
            // `12½` is the tokens `12` and `1/2`, not 121/2.
            (Before::Number, TokenKind::Number) => break,
            // Only a dropped character is between the two.
            (Before::Whitespace, TokenKind::Whitespace) => continue,
            (Before::Start | Before::Whitespace, _) | (_, TokenKind::Whitespace) => {}
            (Before::Period | Before::Slash, _) => paths.allow_space(lookup),
            _ if token == "/" => paths.allow_space(lookup),
            _ => {}
        }
        if kind == TokenKind::Whitespace
            && before != Before::Start
            && (before == Before::Slash || text.is_before_slash(at))
        {
            paths.step_or_stay(lookup, b' ');
        } else if token == "." && before == Before::Word {
            paths.step_or_stay(lookup, b'.');
        } else if kind == TokenKind::Word && token.contains('.') {
            paths.walk_initials(lookup, token);
        } else {
            paths.walk(lookup, token);
        }
        if paths.is_empty() {
            break;
        }
        before = Before::of(kind, token);
        // A space that was left out next to a slash is not part of a phrase.
        if before == Before::Whitespace || row.is_split_at(text, at + 1) {
            continue;
        }
        for is_joined in [false, true] {
            if let Some(keys) = paths.keys(lookup, is_joined) {
                found = Some(Found {
                    end: at + 1,
                    keys,
                    is_joined,
                });
                break;
            }
        }
    }
    found
}

/// A place in the FST, and the value collected on the way there.
#[derive(Clone, Copy, Default)]
struct Path {
    node: CompiledAddr,
    value: u64,
    /// Whether some initials on the way were read without their periods.
    is_joined: bool,
}

/// The ways to read the text so far that some phrase starts with, the closest
/// to the text first. When there are too many, the last ones are dropped.
#[derive(Clone, Copy)]
struct Paths {
    paths: [Path; MAX_PATHS],
    len: usize,
}

impl Paths {
    fn from_root<D: AsRef<[u8]>>(lookup: &Lookup<D>) -> Self {
        let mut paths = Self {
            paths: [Path::default(); MAX_PATHS],
            len: 0,
        };
        paths.push(Path {
            node: lookup.map.as_fst().root().addr(),
            value: 0,
            is_joined: false,
        });
        paths
    }

    fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn iter(&self) -> impl Iterator<Item = Path> {
        self.paths.iter().take(self.len).copied()
    }

    fn push(&mut self, path: Path) {
        if let Some(free) = self.paths.get_mut(self.len) {
            *free = path;
            self.len += 1;
        }
    }

    /// Follows `byte`, and drops the paths that don't go on with it.
    fn step<D: AsRef<[u8]>>(&mut self, lookup: &Lookup<D>, byte: u8) {
        let mut kept = 0;
        for at in 0..self.len {
            let path = self.paths[at];
            let node = lookup.map.as_fst().node(path.node);
            if let Some(index) = node.find_input(byte) {
                let transition = node.transition(index);
                self.paths[kept] = Path {
                    node: transition.addr,
                    // Can't wrap in a file that is not damaged.
                    value: path.value.wrapping_add(transition.out.value()),
                    ..path
                };
                kept += 1;
            }
        }
        self.len = kept;
    }

    fn walk<D: AsRef<[u8]>>(&mut self, lookup: &Lookup<D>, text: &str) {
        for byte in text.bytes() {
            self.step(lookup, byte);
            if self.is_empty() {
                break;
            }
        }
    }

    /// Letters with periods between them (`p.o.`): with the periods, or as if
    /// there were none.
    fn walk_initials<D: AsRef<[u8]>>(&mut self, lookup: &Lookup<D>, text: &str) {
        let mut joined = *self;
        for letters in text.split('.') {
            joined.walk(lookup, letters);
        }
        self.walk_dotted(lookup, text);
        joined.iter().for_each(|path| {
            self.push(Path {
                is_joined: true,
                ..path
            });
        });
    }

    /// Initials with their periods: the last one may be left out, and a space
    /// may follow each of the others.
    fn walk_dotted<D: AsRef<[u8]>>(&mut self, lookup: &Lookup<D>, text: &str) {
        for (at, byte) in text.bytes().enumerate() {
            if byte != b'.' {
                self.step(lookup, byte);
            } else if at + 1 == text.len() {
                self.step_or_stay(lookup, byte);
            } else {
                self.step(lookup, byte);
                self.allow_space(lookup);
            }
            if self.is_empty() {
                break;
            }
        }
    }

    /// Follows `byte`, and also keeps the paths as they are.
    fn step_or_stay<D: AsRef<[u8]>>(&mut self, lookup: &Lookup<D>, byte: u8) {
        let stayed = *self;
        self.step(lookup, byte);
        stayed.iter().for_each(|path| self.push(path));
    }

    /// Adds the paths that go on with a space the text does not have.
    fn allow_space<D: AsRef<[u8]>>(&mut self, lookup: &Lookup<D>) {
        let mut spaced = *self;
        spaced.step(lookup, b' ');
        spaced.iter().for_each(|path| self.push(path));
    }

    /// The keys that end here, on paths with or without joined initials.
    fn keys<D: AsRef<[u8]>>(&self, lookup: &Lookup<D>, is_joined: bool) -> Option<Keys> {
        let mut keys = Keys::default();
        let paths = self.iter().filter(|path| path.is_joined == is_joined);
        for (key, path) in keys.values.iter_mut().zip(paths) {
            let node = lookup.map.as_fst().node(path.node);
            *key = node
                .is_final()
                .then(|| path.value.wrapping_add(node.final_output().value()));
        }
        keys.iter().next().is_some().then_some(keys)
    }
}
