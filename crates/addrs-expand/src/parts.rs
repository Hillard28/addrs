//! Splits an address into the text that stays and the phrases to choose for.

use std::ops::Range;

use addrs_core::tokenize::is_unspaced;
use addrs_core::{NormalizedTokens, Token, TokenKind, normalize_tokens};
use addrs_dict::{Category, Lookup, find_phrases};

use crate::clean::{Edge, Piece, clean, pieces, word};
use crate::forms::Place;
use crate::marks::{APOSTROPHE, MIDDLE_DOT, SLASH};
use crate::split::{self, Search, split};

/// A piece of the address, with everything that can stand in its place:
/// one text for what is in no phrase, and at least one for a phrase.
pub(crate) type Part = Vec<Choice>;

/// A text that can stand in the place of a part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) text: String,
    /// Whether it is not what the address has there.
    is_replaced: bool,
    starts: Edge,
    ends: Edge,
}

impl Choice {
    /// Tokens of the address, as they are.
    fn written(pieces: &[Piece]) -> Self {
        let mut out = Self {
            text: String::new(),
            is_replaced: false,
            starts: Edge::Other,
            ends: Edge::Other,
        };
        for piece in pieces.iter().filter(|piece| !piece.text.is_empty()) {
            let next = Self {
                text: piece.text.clone(),
                is_replaced: false,
                starts: piece.edge,
                ends: piece.edge,
            };
            if out.text.is_empty() {
                out = next;
            } else {
                if out.needs_space_before(&next) {
                    out.text.push(' ');
                }
                out.text.push_str(&next.text);
                out.ends = next.ends;
            }
        }
        out
    }

    /// The canonical form of a phrase, [cleaned](clean).
    fn canonical(text: String) -> Self {
        let is_mark = |c: &char| !c.is_alphanumeric() && !c.is_ascii() && is_combining(*c);
        let edge = |c: Option<char>| match c {
            Some(c) if c.is_alphanumeric() && !is_unspaced(c) => Edge::Word,
            _ => Edge::Other,
        };
        Self {
            is_replaced: true,
            starts: edge(text.chars().next()),
            ends: edge(text.chars().rev().find(|c| !is_mark(c))),
            text,
        }
    }

    /// Whether a space is missing between this text and `next`. Two numbers
    /// always need one, or `12½` would read as 121/2. Otherwise the address
    /// decides, except next to a phrase that was replaced: what divides
    /// `St.Louis` or `1/F` is gone then.
    pub(crate) fn needs_space_before(&self, next: &Self) -> bool {
        match (self.ends, next.starts) {
            (Edge::Number, Edge::Number) => true,
            (Edge::Other, _) | (_, Edge::Other) => false,
            _ => self.is_replaced || next.is_replaced,
        }
    }
}

pub(crate) fn is_combining(c: char) -> bool {
    use icu_normalizer::properties::CanonicalCombiningClassMapBorrowed;
    !c.is_ascii() && CanonicalCombiningClassMapBorrowed::new().get_u8(c) != 0
}

/// An address, as its tokens.
#[derive(Clone, Copy)]
pub(crate) struct Source<'a> {
    pub(crate) address: &'a str,
    pub(crate) tokens: &'a [Token],
    pub(crate) normalized: &'a NormalizedTokens,
}

/// The parts of an address, in order, for each way to read it: as typed, and
/// with letters and digits apart (`PH1` as `PH 1`), if that is different.
/// `lookups` are searched as one dictionary.
pub(crate) fn readings<D: AsRef<[u8]>, const N: usize>(
    lookups: [&Lookup<D>; N],
    place: &Place<'_>,
    source: Source<'_>,
) -> Vec<Vec<Part>> {
    let Source {
        address,
        tokens,
        normalized,
    } = source;
    let found = find(lookups, tokens, normalized, |_| true);
    let is_level = |index| {
        // They are in order.
        let at = found.partition_point(|phrase| phrase.tokens.end <= index);
        let phrase = found.get(at);
        phrase.is_some_and(|phrase| phrase.is_level && phrase.tokens.contains(&index))
    };
    let pieces = pieces(address, tokens, is_level);
    let typed = parts(&found, &pieces, place);
    let Some(split) = split(address, tokens) else {
        return vec![typed];
    };
    let found = find_in_split(lookups, place, address, &split);
    let pieces = split_pieces(address, &split, pieces);
    let apart = parts(&found, &pieces, place);
    if apart == typed {
        return vec![typed];
    }
    vec![typed, apart]
}

/// The pieces of the split tokens: those of the others stay as they are, since
/// what a mark becomes depends on the tokens that were typed around it.
fn split_pieces(address: &str, split: &[split::Part], pieces: Vec<Piece>) -> Vec<Piece> {
    let mut whole = pieces.into_iter();
    let mut out = Vec::with_capacity(split.len());
    // The end of the last split token, in bytes.
    let mut end = None;
    for part in split {
        let bytes = &part.token.bytes;
        if !part.is_split {
            out.extend(whole.next());
            continue;
        }
        let is_next = end == Some(bytes.start);
        if !is_next {
            whole.next();
        }
        end = Some(bytes.end);
        let mut piece = word(part.token.kind, part.token.text(address).unwrap_or(""));
        if part.token.kind == TokenKind::Punctuation {
            piece.text.clear();
        }
        if is_next {
            piece.text.insert(0, ' ');
        }
        out.push(piece);
    }
    out
}

/// A phrase that was found.
struct Found {
    tokens: Range<usize>,
    /// The canonical form of each reading, the most likely first.
    canonical: Vec<String>,
    /// Whether the text as written is a choice too.
    keeps_written: bool,
    /// Whether it can be a word for a floor.
    is_level: bool,
}

/// The phrases in `tokens`, with the readings of the categories that
/// `has_category` picks.
fn find<D: AsRef<[u8]>, const N: usize>(
    lookups: [&Lookup<D>; N],
    tokens: &[Token],
    normalized: &NormalizedTokens,
    has_category: impl Fn(Category) -> bool,
) -> Vec<Found> {
    let mut out = Vec::new();
    for phrase in find_phrases(lookups, tokens, normalized) {
        // This is the place that knows the category of each reading, which
        // root expansion (#128) needs to leave phrases out.
        let mut readings: Vec<_> = phrase.readings().collect();
        readings.retain(|reading| has_category(reading.category));
        if readings.is_empty() {
            continue;
        }
        // Stable, so that readings of one category stay in the dictionary's
        // order.
        readings.sort_by_key(|reading| reading.category);
        out.push(Found {
            tokens: phrase.tokens(),
            keeps_written: phrase.joins_initials() || readings.iter().any(|r| r.also_literal),
            is_level: readings.iter().any(|reading| is_level(reading.category)),
            canonical: readings.iter().map(|r| clean(r.canonical)).collect(),
        });
    }
    out
}

fn is_level(category: Category) -> bool {
    matches!(
        category,
        Category::LevelTypesNumbered
            | Category::LevelTypesStandalone
            | Category::LevelTypesBasement
            | Category::LevelTypesSubBasement
            | Category::LevelTypesMezzanine
    )
}

/// The phrases in split text. No phrase has a letter that is [never looked
/// up](Search::Never), or goes across one.
fn find_in_split<D: AsRef<[u8]>, const N: usize>(
    lookups: [&Lookup<D>; N],
    place: &Place<'_>,
    address: &str,
    split: &[split::Part],
) -> Vec<Found> {
    let mut out = Vec::new();
    let mut start = 0;
    for stretch in split.chunk_by(|a, b| a.search == Search::Any && b.search == Search::Any) {
        let tokens: Vec<Token> = stretch.iter().map(|part| part.token.clone()).collect();
        let is_direction = match stretch {
            [part] if part.search == Search::Direction => part
                .token
                .text(address)
                .is_some_and(|text| place.is_direction(text)),
            _ => false,
        };
        if is_direction || stretch.iter().all(|part| part.search == Search::Any) {
            let normalized = normalize_tokens(address, &tokens);
            let has_category = |category| !is_direction || category == Category::Directionals;
            for mut found in find(lookups, &tokens, &normalized, has_category) {
                found.tokens = start + found.tokens.start..start + found.tokens.end;
                found.keeps_written |= is_direction;
                out.push(found);
            }
        }
        start += stretch.len();
    }
    out
}

fn parts(found: &[Found], pieces: &[Piece], place: &Place<'_>) -> Vec<Part> {
    let mut parts = Vec::new();
    let push_text = |parts: &mut Vec<Part>, range: Range<usize>| {
        let text = Choice::written(pieces.get(range).unwrap_or(&[]));
        if !text.text.is_empty() {
            parts.push(vec![text]);
        }
    };
    let mut done = 0;
    for phrase in found {
        push_text(&mut parts, done..phrase.tokens.start);
        let written = Choice::written(pieces.get(phrase.tokens.clone()).unwrap_or(&[]));
        parts.push(choices(phrase, &written, place));
        done = phrase.tokens.end;
    }
    push_text(&mut parts, done..pieces.len());
    parts
}

/// What a phrase can become, the most likely first.
fn choices(phrase: &Found, written: &Choice, place: &Place<'_>) -> Part {
    // Spaces at the ends stay in the text: they divide it from what follows.
    let as_typed = place.finish(&written.text);
    let mut out: Vec<(String, Choice)> = Vec::with_capacity(phrase.canonical.len() + 1);
    let canonical = phrase.canonical.iter().map(|text| {
        let form = place.finish(text);
        if form == as_typed {
            (form, written.clone())
        } else {
            (form, Choice::canonical(text.clone()))
        }
    });
    let written = phrase
        .keeps_written
        .then(|| (as_typed.clone(), written.clone()));
    for (form, choice) in canonical.chain(written) {
        // Apostrophes, dots and slashes are loose in all but the first combination,
        // so a choice that differs in nothing else would only repeat it.
        let form = form
            .replace([APOSTROPHE, MIDDLE_DOT], "")
            .replace(SLASH, " ");
        if !out.iter().any(|(other, _)| *other == form) {
            out.push((form, choice));
        }
    }
    out.into_iter().map(|(_, choice)| choice).collect()
}
