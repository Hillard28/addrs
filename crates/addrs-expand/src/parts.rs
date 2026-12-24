//! Splits an address into the text that stays and the phrases to choose for.

use addrs_core::tokenize::is_unspaced;
use addrs_core::{Normalized, NormalizedTokens, Token, TokenKind};
use addrs_dict::{Lookup, Phrase, find_phrases};

use crate::forms::finish;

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

/// What a text starts or ends with, to tell where a space is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Word,
    Number,
    /// Punctuation, a space, or a script that has no spaces between words.
    Other,
}

impl Edge {
    fn of_token(token: &Token, text: &str) -> Self {
        match token.kind {
            _ if text.contains(is_unspaced) => Edge::Other,
            TokenKind::Number => Edge::Number,
            TokenKind::Word | TokenKind::Alphanumeric => Edge::Word,
            _ => Edge::Other,
        }
    }

    fn of_canonical(c: Option<char>) -> Self {
        match c {
            Some(c) if c.is_alphanumeric() && !is_unspaced(c) => Edge::Word,
            _ => Edge::Other,
        }
    }
}

impl Choice {
    /// Tokens of the address, as they are.
    fn written<'a>(address: &str, tokens: impl IntoIterator<Item = &'a Token>) -> Self {
        let mut out = Self {
            text: String::new(),
            is_replaced: false,
            starts: Edge::Other,
            ends: Edge::Other,
        };
        for token in tokens {
            let text = Normalized::visible(token.text(address).unwrap_or(""));
            if text.text().is_empty() {
                continue;
            }
            let edge = Edge::of_token(token, text.text());
            let next = Self {
                text: text.text().to_owned(),
                is_replaced: false,
                starts: edge,
                ends: edge,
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

    /// The canonical form of a phrase.
    fn canonical(text: &str) -> Self {
        let is_mark = |c: &char| !c.is_alphanumeric() && !c.is_ascii() && is_combining(*c);
        Self {
            text: text.to_owned(),
            is_replaced: true,
            starts: Edge::of_canonical(text.chars().next()),
            ends: Edge::of_canonical(text.chars().rev().find(|c| !is_mark(c))),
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
    CanonicalCombiningClassMapBorrowed::new().get_u8(c) != 0
}

/// The parts of an address, in order. `lookups` are searched as one
/// dictionary.
pub(crate) fn parts<D: AsRef<[u8]>, const N: usize>(
    lookups: [&Lookup<D>; N],
    address: &str,
    tokens: &[Token],
    normalized: &NormalizedTokens,
) -> Vec<Part> {
    let mut parts = Vec::new();
    let push_text = |parts: &mut Vec<Part>, tokens: &[Token]| {
        let text = Choice::written(address, tokens);
        if !text.text.is_empty() {
            parts.push(vec![text]);
        }
    };
    let mut done = 0;
    for phrase in find_phrases(lookups, tokens, normalized) {
        let range = phrase.tokens();
        push_text(&mut parts, tokens.get(done..range.start).unwrap_or(&[]));
        let covered = tokens.get(range.clone()).unwrap_or(&[]);
        parts.push(choices(&phrase, Choice::written(address, covered)));
        done = range.end;
    }
    push_text(&mut parts, tokens.get(done..).unwrap_or(&[]));
    parts
}

/// What a phrase can become, the most likely first.
///
/// This is the place that knows the category of each reading, which root
/// expansion (#128) needs to leave phrases out.
fn choices<D: AsRef<[u8]>, const N: usize>(phrase: &Phrase<'_, D, N>, written: Choice) -> Part {
    let written = Choice {
        text: finish(&written.text),
        ..written
    };
    let mut readings: Vec<_> = phrase.readings().collect();
    // Stable, so that readings of one category stay in the dictionary's order.
    readings.sort_by_key(|reading| reading.category);
    let keeps_written = phrase.joins_initials() || readings.iter().any(|r| r.also_literal);

    let mut out: Part = Vec::with_capacity(readings.len() + 1);
    let canonical = readings.iter().map(|reading| {
        if reading.canonical == written.text {
            written.clone()
        } else {
            Choice::canonical(reading.canonical)
        }
    });
    for choice in canonical.chain(keeps_written.then(|| written.clone())) {
        if !out.iter().any(|other| other.text == choice.text) {
            out.push(choice);
        }
    }
    out
}
