//! Tokens with dictionary phrases inside them: `Hauptstr.`, `l'Église`, `#5`.
//!
//! [`find_inside`] finds them. Each token becomes pieces: what was found, and
//! the rest, which is never looked up. In the reading as typed, a prefix or a
//! suffix stays joined to the rest (`hauptstrasse`), and a number sign gets a
//! space (`number 5`). In the reading with letters and digits apart, prefixes
//! and separable suffixes are apart from the rest or joined to it, as a hyphen
//! is (`haupt strasse`, `hauptstrasse`), and an inseparable suffix stays joined
//! (`hamburg`). So is a separable one if the
//! word with the suffix written out is a phrase: `Hoofdstr.` gives
//! `hoofdstraat`, as `Hoofdstraat` does. The apostrophe of an elision is a mark
//! with the forms of a hyphen: `l'eglise`, `l eglise`, `leglise`. An elision that
//! can also be short for another one gives that too, before a vowel or a `j`:
//! `S'Antonio` gives `sant antonio` and `santantonio` besides `s antonio` and
//! `santonio`.

use addrs_core::normalize::StoredRange;
use addrs_core::{NormalizedTokens, Token, TokenKind, normalize};
use addrs_dict::{Affix, AffixKind, Category, Lookup, find_inside};

use crate::clean::{Piece, clean, word};
use crate::elisions;
use crate::marks::{AFFIX_JOIN, ELISION};
use crate::numbers::Ordinals;

/// A token with phrases inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cut {
    /// Its place among the tokens of the address.
    pub(crate) token: usize,
    /// Whether the suffix has the period after the token.
    pub(crate) has_period: bool,
    /// In order, covering the whole token.
    pub(crate) pieces: Vec<CutPiece>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CutPiece {
    pub(crate) token: Token,
    pub(crate) role: Role,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Role {
    /// What a prefix or a suffix leaves. It is never looked up.
    Rest,
    Inner(Inner),
}

/// A prefix, an elision, a suffix or a number sign, with its choices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Inner {
    pub(crate) kind: AffixKind,
    /// The canonical form of each reading, [cleaned](clean), the most likely
    /// first, with whether it is apart from the rest in the reading with
    /// letters and digits apart.
    pub(crate) canonical: Vec<(String, bool)>,
    /// Whether the text as written is a choice too.
    pub(crate) keeps_written: bool,
}

/// Which reading of an address pieces are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reading {
    Typed,
    Apart,
}

/// Which sides of a choice touch the text next to it without a space.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Glue {
    pub(crate) before: bool,
    pub(crate) after: bool,
}

impl Inner {
    /// The text and the glue of each choice.
    ///
    /// In the reading with letters and digits apart, a prefix and a separable
    /// suffix are divided from the rest by [`AFFIX_JOIN`], which is a space or
    /// nothing, as hyphens are. `is_after_rest` is whether the piece before
    /// it is a rest: an inseparable suffix right after a prefix is divided from
    /// it too, so that `Oberdorf` and `Oberdorfstr.` both give `ober dorf`.
    pub(crate) fn choices(&self, reading: Reading, is_after_rest: bool) -> Vec<(String, Glue)> {
        let glued = |before: bool| Glue {
            before,
            after: !before,
        };
        self.canonical
            .iter()
            .map(|(text, is_apart)| match (reading, self.kind) {
                (_, AffixKind::NumberSign) => (text.clone(), Glue::default()),
                // Its apostrophe has the forms of a hyphen.
                (_, AffixKind::Elision) => (format!("{text}{ELISION}"), glued(false)),
                (Reading::Typed, AffixKind::Prefix) => (text.clone(), glued(false)),
                (Reading::Typed, _) => (text.clone(), glued(true)),
                (Reading::Apart, AffixKind::Suffix) if !is_apart && is_after_rest => {
                    (text.clone(), glued(true))
                }
                (Reading::Apart, AffixKind::Suffix) => (format!("{AFFIX_JOIN}{text}"), glued(true)),
                (Reading::Apart, _) => (format!("{text}{AFFIX_JOIN}"), glued(false)),
            })
            .collect()
    }
}

impl CutPiece {
    /// The piece as it is written in a variant.
    pub(crate) fn piece(&self, address: &str, ordinals: Ordinals<'_>) -> Piece {
        let text = self.token.text(address).unwrap_or("");
        let mut piece = word(
            self.token.kind,
            text,
            ordinals.ending(self.token.bytes.start, text),
        );
        if matches!(&self.role, Role::Inner(inner) if inner.kind == AffixKind::Elision) {
            // `word` drops an apostrophe at the end of a word.
            piece.text.push(ELISION);
        }
        piece
    }
}

/// The tokens of an address with phrases inside them, in order. Tokens that
/// `is_covered` are part of a phrase, and are not searched.
pub(crate) fn cuts<D: AsRef<[u8]>, const N: usize>(
    lookups: [&Lookup<D>; N],
    address: &str,
    tokens: &[Token],
    normalized: &NormalizedTokens,
    is_covered: impl Fn(usize) -> bool,
) -> Vec<Cut> {
    let mut out = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if is_covered(index) {
            continue;
        }
        let Some(inside) = find_inside(lookups, tokens, normalized, index) else {
            continue;
        };
        let mut pieces = Vec::with_capacity(3);
        if let Some(prefix) = inside.prefix() {
            pieces.push(CutPiece {
                token: piece_of(address, token, prefix.stored()),
                role: Role::Inner(inner(lookups, address, token, prefix)),
            });
        }
        if let Some(rest) = inside.rest() {
            pieces.push(CutPiece {
                token: piece_of(address, token, rest),
                role: Role::Rest,
            });
        }
        if let Some(suffix) = inside.suffix() {
            pieces.push(CutPiece {
                token: piece_of(address, token, suffix.stored()),
                role: Role::Inner(inner(lookups, address, token, suffix)),
            });
        }
        out.push(Cut {
            token: index,
            has_period: inside.tokens().len() > 1,
            pieces,
        });
    }
    out
}

/// The choices of something found inside `token`.
fn inner<D: AsRef<[u8]>, const N: usize>(
    lookups: [&Lookup<D>; N],
    address: &str,
    token: &Token,
    found: &Affix<'_, D, N>,
) -> Inner {
    let mut readings: Vec<_> = found.readings().collect();
    if found.kind() == AffixKind::Elision {
        let after = address.get(found.stored().bytes.end..).unwrap_or("");
        readings.retain(|reading| elisions::is_read(lookups, reading, after));
    }
    // Stable, so that readings of one category stay in the dictionary's order.
    readings.sort_by_key(|reading| reading.category);
    // What comes before a suffix in the token.
    let before = address
        .get(token.bytes.start..found.stored().bytes.start)
        .unwrap_or("");
    let mut canonical: Vec<(String, bool)> = Vec::with_capacity(readings.len());
    for reading in &readings {
        let is_apart = match found.kind() {
            AffixKind::Suffix => {
                reading.category == Category::ConcatenatedSuffixesSeparable
                    && !is_phrase(lookups, &format!("{before}{}", reading.canonical))
            }
            _ => true,
        };
        let mut text = clean(reading.canonical);
        // The apostrophe of an elision leaves a space, but here it is a mark.
        text.truncate(text.trim_end().len());
        if !canonical.iter().any(|(other, _)| *other == text) {
            canonical.push((text, is_apart));
        }
    }
    Inner {
        kind: found.kind(),
        canonical,
        keeps_written: found.may_be_literal() || readings.iter().any(|r| r.also_literal),
    }
}

fn is_phrase<D: AsRef<[u8]>, const N: usize>(lookups: [&Lookup<D>; N], text: &str) -> bool {
    let normalized = normalize(text);
    lookups
        .iter()
        .any(|lookup| lookup.get(normalized.text()).next().is_some())
}

/// The token for a part of `token`. A period after it, which a suffix has, is
/// a token of its own.
fn piece_of(address: &str, token: &Token, stored: StoredRange) -> Token {
    let bytes = stored.bytes.start..stored.bytes.end.min(token.bytes.end);
    let chars = stored.chars.start..stored.chars.end.min(token.chars.end);
    let text = address.get(bytes.clone()).unwrap_or("");
    let kind = match (
        text.contains(char::is_alphabetic),
        text.contains(char::is_numeric),
    ) {
        (true, true) => TokenKind::Alphanumeric,
        (true, false) => TokenKind::Word,
        (false, true) => TokenKind::Number,
        (false, false) => TokenKind::Punctuation,
    };
    Token { kind, chars, bytes }
}
