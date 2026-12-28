//! Finds the phrases of a dictionary inside a token
//! (`docs/spec/dictionaries.md`, "Phrases inside a token").

use std::ops::Range;

use addrs_core::normalize::{NormalizedTokens, StoredRange};
use addrs_core::tokenize::{Token, TokenKind};
use fst::raw::CompiledAddr;

use super::{Lookup, Reading};
use crate::category::Category;

/// The fewest letters that a rest needs, after or before a part of one letter
/// that is shorter than its canonical form: `Storg.` is `stor` and `g.`.
const REST_AFTER_ONE_LETTER: usize = 3;
/// The fewest letters that a rest needs otherwise: `Austr.`, `Bygade`.
const REST: usize = 2;

/// What a part of a token is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AffixKind {
    /// At the start of a token, from `concatenated_prefixes_separable`:
    /// `ober` in `Oberdorf`.
    Prefix,
    /// At the start of a token, from `elisions`: `l'` in `l'Avenue`.
    Elision,
    /// The number sign at the start of a token, which the tokenizer joins to
    /// what follows it: `#` in `#5`. It has every reading of `#`.
    NumberSign,
    /// At the end of a token, from `concatenated_suffixes_separable` or
    /// `concatenated_suffixes_inseparable`: `straße` in `Hauptstraße`.
    Suffix,
}

impl AffixKind {
    /// Whether a reading of this category counts for this kind.
    fn has(self, category: Category) -> bool {
        match self {
            AffixKind::Prefix => category == Category::ConcatenatedPrefixesSeparable,
            AffixKind::Elision => category == Category::Elisions,
            AffixKind::NumberSign => true,
            AffixKind::Suffix => matches!(
                category,
                Category::ConcatenatedSuffixesSeparable | Category::ConcatenatedSuffixesInseparable
            ),
        }
    }
}

/// The values of the keys a part matches in each lookup file: without a period
/// after it, and with one.
type Values<const N: usize> = [[Option<u64>; 2]; N];

/// Finds the dictionary phrases inside the token at `token`: a prefix, an
/// elision or a number sign at its start, and a suffix at its end.
///
/// `lookups` are those of one language and of [`ALL`](crate::ALL), searched
/// as one dictionary, as in [`find_phrases`](crate::find_phrases). Search
/// only tokens that no phrase covers: a phrase that is the whole token is the
/// better match.
///
/// # Rules
///
/// - **Suffixes** come first, the longest one, but one that may be literal
///   (below) only if no other fits. A **prefix** is then the longest one that
///   ends before the suffix starts.
/// - **A rest** is what a prefix or a suffix leaves of the token. It needs at
///   least two letters, and three if the part has one letter and fewer than
///   its canonical form (`g.` for `gata`). So `Storg.` is `stor` and `g.`, and
///   `Mgr.` is not split.
/// - **The text as typed may be meant** when the part has one letter, or when
///   it has fewer letters than its canonical form and the rest has two
///   (`Distr.`): see [`Affix::may_be_literal`].
/// - **An elision** needs a letter or digit after it, and **a number sign**
///   anything after it. They are found in tokens of letters, and the number
///   sign in numbers too (`#5`).
/// - **A period** right after the token belongs to the suffix, which is looked
///   up both with and without it: `Hauptstr.` has `str.`.
/// - **Accents** may be left out, as in `find_phrases`: `Storvagen` has
///   `vägen`.
/// - A token with a period inside it (initials) is not searched, and a part
///   never ends inside a character that its normalized text writes as several:
///   `ß` is `ss` there.
///
/// ```no_run
/// use addrs_core::{normalize_tokens, tokenize};
/// use addrs_dict::{Checks, Lookup, find_inside};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let de = Lookup::open(std::fs::read("de.fst")?, Checks::Full)?;
/// let all = Lookup::open(std::fs::read("all.fst")?, Checks::Full)?;
///
/// let text = "Hauptstr. 5";
/// let tokens = tokenize(text);
/// let normalized = normalize_tokens(text, &tokens);
/// let inside = find_inside([&de, &all], &tokens, &normalized, 0).expect("has a suffix");
/// let suffix = inside.suffix().expect("is there");
/// assert_eq!(&text[suffix.stored().bytes], "str.");
/// # Ok(())
/// # }
/// ```
pub fn find_inside<'a, D: AsRef<[u8]>, const N: usize>(
    lookups: [&'a Lookup<D>; N],
    tokens: &[Token],
    normalized: &NormalizedTokens,
    token: usize,
) -> Option<Inside<'a, D, N>> {
    let kind = tokens.get(token)?.kind;
    let text = normalized.get(token)?;
    let base = normalized.range(token)?.start;
    let is_word = matches!(kind, TokenKind::Word | TokenKind::Alphanumeric);
    if !(is_word || kind == TokenKind::Number) || text.is_empty() || text.contains('.') {
        return None;
    }
    let token_text = TokenText {
        text,
        base,
        normalized,
    };
    let period = tokens
        .get(token + 1)
        .filter(|_| normalized.get(token + 1) == Some("."));
    // Most languages have no prefixes or suffixes.
    let has = |kind: AffixKind| {
        let categories = lookups.iter().flat_map(|l| &l.header().categories);
        categories.into_iter().any(|&category| kind.has(category))
    };
    let suffix = if is_word && has(AffixKind::Suffix) {
        find_suffix(lookups, token_text, period)
    } else {
        None
    };
    let limit = suffix.as_ref().map_or(text.len(), |(start, _)| *start);
    let has_prefixes = is_word && (has(AffixKind::Prefix) || has(AffixKind::Elision));
    let prefix = if has_prefixes || text.starts_with('#') {
        find_prefix(lookups, token_text, limit, has_prefixes)
    } else {
        None
    };
    if prefix.is_none() && suffix.is_none() {
        return None;
    }
    let start = prefix.as_ref().map_or(0, |(end, _)| *end);
    let rest = token_text.stored(start..limit);
    let tokens = match (&suffix, period) {
        (Some(_), Some(_)) => token..token + 2,
        _ => token..token + 1,
    };
    Some(Inside {
        tokens,
        prefix: prefix.map(|(_, affix)| affix),
        suffix: suffix.map(|(_, affix)| affix),
        rest,
    })
}

/// What [`find_inside`] found in a token.
pub struct Inside<'a, D, const N: usize> {
    tokens: Range<usize>,
    prefix: Option<Affix<'a, D, N>>,
    suffix: Option<Affix<'a, D, N>>,
    rest: Option<StoredRange>,
}

impl<'a, D: AsRef<[u8]>, const N: usize> Inside<'a, D, N> {
    /// The token, and the period after it if the suffix has it.
    pub fn tokens(&self) -> Range<usize> {
        self.tokens.clone()
    }

    /// What was found at the start of the token: a prefix, an elision or a
    /// number sign.
    pub fn prefix(&self) -> Option<&Affix<'a, D, N>> {
        self.prefix.as_ref()
    }

    /// What was found at the end of the token, with a period after it.
    pub fn suffix(&self) -> Option<&Affix<'a, D, N>> {
        self.suffix.as_ref()
    }

    /// The part of the stored string between the two, if there is any:
    /// `Haupt` in `Hauptstr.`.
    pub fn rest(&self) -> Option<StoredRange> {
        self.rest.clone()
    }
}

/// A dictionary phrase inside a token. Made by [`find_inside`].
pub struct Affix<'a, D, const N: usize> {
    lookups: [&'a Lookup<D>; N],
    values: Values<N>,
    kind: AffixKind,
    stored: StoredRange,
    may_be_literal: bool,
}

impl<'a, D: AsRef<[u8]>, const N: usize> Affix<'a, D, N> {
    pub fn kind(&self) -> AffixKind {
        self.kind
    }

    /// The part of the stored string it covers, a period after a suffix
    /// included.
    pub fn stored(&self) -> StoredRange {
        self.stored.clone()
    }

    /// Whether the token may also be meant as it was typed: the part has one
    /// letter (`Weth.` with `h.` for "hof"), or it has fewer letters than its
    /// canonical form and the rest has two (`Distr.` with `str.`).
    pub fn may_be_literal(&self) -> bool {
        self.may_be_literal
    }

    /// What the part can stand for: at least one reading, each entry once,
    /// only those of the categories of its [kind](AffixKind). Those of the
    /// first lookup file come first, and an entry found both with and without
    /// a period after it gets the flags of both.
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

    fn repeated_readings(&self) -> impl Iterator<Item = Reading<'a>> {
        let kind = self.kind;
        repeated_readings(self.lookups, self.values)
            .filter(move |reading| kind.has(reading.category))
    }
}

/// The readings of every key, one after the other.
fn repeated_readings<'a, D: AsRef<[u8]>, const N: usize>(
    lookups: [&'a Lookup<D>; N],
    values: Values<N>,
) -> impl Iterator<Item = Reading<'a>> {
    lookups
        .into_iter()
        .zip(values)
        .flat_map(|(lookup, values)| {
            values
                .into_iter()
                .flatten()
                .flat_map(move |value| lookup.readings_with_value(value))
        })
}

/// The normalized text of one token.
#[derive(Clone, Copy)]
struct TokenText<'a> {
    text: &'a str,
    /// Where it starts in the normalized text of all tokens.
    base: usize,
    normalized: &'a NormalizedTokens,
}

impl TokenText<'_> {
    /// The stored range of a byte range of the token's text. `None` if it is
    /// empty.
    fn stored(&self, range: Range<usize>) -> Option<StoredRange> {
        let range = self.base + range.start..self.base + range.end;
        self.normalized.normalized().stored_range(range)
    }

    /// The stored ranges of the text before `at` and from it on, if `at`
    /// divides two characters of the stored string.
    fn split(&self, at: usize) -> Option<(StoredRange, StoredRange)> {
        let before = self.stored(0..at)?;
        let after = self.stored(at..self.text.len())?;
        (before.chars.end <= after.chars.start).then_some((before, after))
    }
}

fn letters(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphabetic()).count()
}

/// Whether a part with `part` letters can be cut off a rest with `rest`
/// letters, and if so whether the text may be meant as it was typed.
/// `is_short` is whether the part has fewer letters than its canonical form.
fn fits(part: usize, is_short: bool, rest: usize) -> Option<bool> {
    let least = if is_short && part == 1 {
        REST_AFTER_ONE_LETTER
    } else {
        REST
    };
    (part > 0 && rest >= least).then_some(part == 1 || (is_short && rest == REST))
}

/// Makes an affix of a part that was found, if it has readings of its kind.
/// `None` if the rules leave it out.
fn affix<'a, D: AsRef<[u8]>, const N: usize>(
    lookups: [&'a Lookup<D>; N],
    values: Values<N>,
    kind: AffixKind,
    part: &str,
    rest: &str,
    stored: StoredRange,
) -> Option<Affix<'a, D, N>> {
    let mut readings = repeated_readings(lookups, values).filter(|r| kind.has(r.category));
    let first = readings.next()?;
    let may_be_literal = match kind {
        AffixKind::Elision => rest.contains(char::is_alphanumeric).then_some(false)?,
        AffixKind::NumberSign => false,
        AffixKind::Prefix | AffixKind::Suffix => {
            let part = letters(part);
            let is_short = std::iter::once(first)
                .chain(readings)
                .all(|reading| part < letters(reading.canonical));
            fits(part, is_short, letters(rest))?
        }
    };
    Some(Affix {
        lookups,
        values,
        kind,
        stored,
        may_be_literal,
    })
}

/// The longest suffix of the token, and where it starts in its text. One that
/// [may be literal](Affix::may_be_literal) only if no other fits: `Postwg.` is
/// `post` and `wg.`, not `po` and `stwg.`.
fn find_suffix<'a, D: AsRef<[u8]>, const N: usize>(
    lookups: [&'a Lookup<D>; N],
    token: TokenText<'_>,
    period: Option<&Token>,
) -> Option<(usize, Affix<'a, D, N>)> {
    let text = token.text;
    let mut uncertain = None;
    for (start, _) in text.char_indices().skip(1) {
        let (rest, part) = text.split_at(start);
        let mut values = [[None; 2]; N];
        let mut is_found = false;
        for (lookup, values) in lookups.iter().zip(&mut values) {
            let Some(at) = walk(lookup, root(lookup), part.as_bytes()) else {
                continue;
            };
            values[0] = final_value(lookup, at);
            if period.is_some() {
                values[1] = walk(lookup, at, b".").and_then(|at| final_value(lookup, at));
            }
            is_found |= values.iter().any(Option::is_some);
        }
        if !is_found {
            continue;
        }
        let Some((_, mut stored)) = token.split(start) else {
            continue;
        };
        if let Some(period) = period {
            stored.chars.end = period.chars.end;
            stored.bytes.end = period.bytes.end;
        }
        if let Some(found) = affix(lookups, values, AffixKind::Suffix, part, rest, stored) {
            if !found.may_be_literal {
                return Some((start, found));
            }
            uncertain.get_or_insert((start, found));
        }
    }
    uncertain
}

/// The longest prefix, elision or number sign of the token that ends at
/// `limit` or before, and where it ends in its text. Without `has_prefixes`
/// (in a number, or in a language without prefixes and elisions), only a
/// number sign.
fn find_prefix<'a, D: AsRef<[u8]>, const N: usize>(
    lookups: [&'a Lookup<D>; N],
    token: TokenText<'_>,
    limit: usize,
    has_prefixes: bool,
) -> Option<(usize, Affix<'a, D, N>)> {
    let text = token.text;
    // A number sign is one byte.
    let limit = if has_prefixes { limit } else { limit.min(1) };
    // Where a key ends, from the longest down.
    let mut ends: Vec<usize> = Vec::new();
    for lookup in lookups {
        let mut at = root(lookup);
        for (index, &byte) in text.as_bytes().iter().enumerate() {
            let end = index + 1;
            // Something has to be left.
            if end > limit || end == text.len() {
                break;
            }
            let Some(next) = walk(lookup, at, &[byte]) else {
                break;
            };
            at = next;
            if text.is_char_boundary(end) && final_value(lookup, at).is_some() {
                ends.push(end);
            }
        }
    }
    ends.sort_unstable_by(|a, b| b.cmp(a));
    ends.dedup();
    for end in ends {
        let (part, rest) = text.split_at(end);
        let kind = if part == "#" {
            AffixKind::NumberSign
        } else if !has_prefixes {
            continue;
        } else {
            AffixKind::Prefix
        };
        let mut values = [[None; 2]; N];
        for (lookup, values) in lookups.iter().zip(&mut values) {
            values[0] =
                walk(lookup, root(lookup), part.as_bytes()).and_then(|at| final_value(lookup, at));
        }
        let Some((stored, _)) = token.split(end) else {
            continue;
        };
        let kinds: &[AffixKind] = match kind {
            AffixKind::Prefix => &[AffixKind::Elision, AffixKind::Prefix],
            _ => &[kind],
        };
        for &kind in kinds {
            if let Some(found) = affix(lookups, values, kind, part, rest, stored.clone()) {
                return Some((end, found));
            }
        }
    }
    None
}

fn root<D: AsRef<[u8]>>(lookup: &Lookup<D>) -> (CompiledAddr, u64) {
    (lookup.map.as_fst().root().addr(), 0)
}

/// Follows `bytes` from a place in the FST. Where that leads, with the value
/// collected on the way, if every byte is there.
fn walk<D: AsRef<[u8]>>(
    lookup: &Lookup<D>,
    (mut addr, mut value): (CompiledAddr, u64),
    bytes: &[u8],
) -> Option<(CompiledAddr, u64)> {
    let fst = lookup.map.as_fst();
    for &byte in bytes {
        let node = fst.node(addr);
        let transition = node.transition(node.find_input(byte)?);
        addr = transition.addr;
        // Can't wrap in a file that is not damaged.
        value = value.wrapping_add(transition.out.value());
    }
    Some((addr, value))
}

/// The key's value, if a key ends at this place.
fn final_value<D: AsRef<[u8]>>(
    lookup: &Lookup<D>,
    (addr, value): (CompiledAddr, u64),
) -> Option<u64> {
    let node = lookup.map.as_fst().node(addr);
    node.is_final()
        .then(|| value.wrapping_add(node.final_output().value()))
}
