//! Splits an address into the text that stays and the phrases to choose for.

use std::ops::Range;

use addrs_core::tokenize::is_unspaced;
use addrs_core::{NormalizedTokens, Token, TokenKind, normalize_tokens};
use addrs_dict::{Category, Lookup, find_phrases};

use crate::blocks;
use crate::buildings;
use crate::clean::{Edge, Piece, clean, pieces, word};
use crate::cuts::{self, Cut, Glue, Reading, Role};
use crate::elisions;
use crate::forms::Place;
use crate::marks::{APOSTROPHE, BLOCK_WORD, MIDDLE_DOT, ORDINAL, SLASH, without_initial_periods};
use crate::numbers::roman::{self, Known, Numeral};
use crate::numbers::{Number, Numbers, Ordinals};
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
        let is_mark =
            |c: &char| *c == ORDINAL || !c.is_alphanumeric() && !c.is_ascii() && is_combining(*c);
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

    /// The choice for a phrase inside a token. It is apart from the text next
    /// to it, except on the sides that `glue` joins to it.
    fn glued(mut self, glue: Glue) -> Self {
        self.is_replaced = true;
        if glue.before {
            self.starts = Edge::Other;
        }
        if glue.after {
            self.ends = Edge::Other;
        }
        self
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
/// with letters and digits apart (`PH1` as `PH 1`) and phrases inside tokens
/// apart from the rest (`Hauptstr.` as `Haupt str.`), if that is different.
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
    let numbers = place.numbers();
    let mut found = find(lookups, numbers, source, |_| true);
    let numerals = roman::find(source, place, |index| {
        phrase_at(&found, index).map_or(Known::Nothing, |phrase| phrase.known)
    });
    for numeral in &numerals {
        add_numeral(&mut found, numeral.clone());
    }
    if place.is_japanese() {
        add_blocks(&mut found, source);
    }
    let phrase_at = |index| phrase_at(&found, index);
    let is_direction = |index| phrase_at(index).is_some_and(|phrase| phrase.is_direction);
    let here = numbers.map(|n| n.ordinals_here(address, tokens, normalized, is_direction));
    let here = here.unwrap_or_default();
    let ordinals = Ordinals::new(numbers, &here);
    let is_level = |index| phrase_at(index).is_some_and(|phrase| phrase.is_level);
    let pieces = pieces(address, tokens, ordinals, is_level);
    let is_covered = |index| phrase_at(index).is_some();
    let cuts = cuts::cuts(lookups, address, tokens, normalized, is_covered);
    let typed = if cuts.is_empty() {
        parts(&found, &pieces, place)
    } else {
        let (found, pieces) = typed_with_cuts(address, &found, &pieces, &cuts, ordinals);
        parts(&found, &pieces, place)
    };
    let Some(split) = split(address, tokens, &cuts, ordinals, place) else {
        return vec![typed];
    };
    let mut found = find_in_split(lookups, place, address, &split);
    found.extend(found_in_cuts(&split, &cuts));
    found.sort_by_key(|phrase| phrase.tokens.start);
    for numeral in numerals {
        if let Some(tokens) = tokens_in_split(&split, &numeral.tokens) {
            add_numeral(&mut found, Numeral { tokens, ..numeral });
        }
    }
    if place.is_japanese() {
        let tokens: Vec<Token> = split.iter().map(|part| part.token.clone()).collect();
        let normalized = normalize_tokens(address, &tokens);
        let source = Source {
            address,
            tokens: &tokens,
            normalized: &normalized,
        };
        add_blocks(&mut found, source);
    }
    let pieces = split_pieces(address, &split, &pieces, &cuts, ordinals);
    let apart = parts(&found, &pieces, place);
    if apart == typed {
        return vec![typed];
    }
    vec![typed, apart]
}

/// The phrase that has the token `index`, among phrases that are in order.
fn phrase_at(found: &[Found], index: usize) -> Option<&Found> {
    let at = found.partition_point(|phrase| phrase.tokens.end <= index);
    let phrase = found.get(at);
    phrase.filter(|phrase| phrase.tokens.contains(&index))
}

/// Where tokens of the address are in the split text, if none of them is split.
fn tokens_in_split(split: &[split::Part], tokens: &Range<usize>) -> Option<Range<usize>> {
    // They are in order.
    let start = split.partition_point(|part| part.source < tokens.start);
    let end = split.partition_point(|part| part.source < tokens.end);
    let parts = split.get(start..end)?;
    let is_whole = !parts.iter().any(|part| part.is_split);
    is_whole.then_some(start..end)
}

/// The pieces of the split tokens: those of the others stay as they are, since
/// what a mark becomes depends on the tokens that were typed around it.
fn split_pieces(
    address: &str,
    split: &[split::Part],
    pieces: &[Piece],
    cuts: &[Cut],
    ordinals: Ordinals<'_>,
) -> Vec<Piece> {
    let mut out = Vec::with_capacity(split.len());
    let mut last = None;
    for part in split {
        let is_next = last == Some(part.source);
        last = Some(part.source);
        if !part.is_split {
            out.extend(pieces.get(part.source).cloned());
            continue;
        }
        let cut_piece = part.cut.and_then(|(cut, at)| cuts.get(cut)?.pieces.get(at));
        let mut piece = match cut_piece {
            Some(cut_piece) => cut_piece.piece(address, ordinals),
            None => {
                let text = part.token.text(address).unwrap_or("");
                let ending = ordinals.ending(part.token.bytes.start, text);
                let mut piece = word(part.token.kind, text, ending);
                if part.token.kind == TokenKind::Punctuation {
                    piece.text.clear();
                }
                piece
            }
        };
        if is_next && !part.touches {
            piece.text.insert(0, ' ');
        }
        out.push(piece);
    }
    out
}

/// The reading as typed of an address with phrases inside tokens: the tokens
/// of the address, with each cut one in its pieces, and the phrases found in
/// both.
fn typed_with_cuts(
    address: &str,
    found: &[Found],
    pieces: &[Piece],
    cuts: &[Cut],
    ordinals: Ordinals<'_>,
) -> (Vec<Found>, Vec<Piece>) {
    let mut out = Vec::with_capacity(pieces.len() + 2 * cuts.len());
    let mut out_found = Vec::with_capacity(found.len() + cuts.len());
    // Where each piece of the address is now, and the end.
    let mut moved = Vec::with_capacity(pieces.len() + 1);
    let mut cuts = cuts.iter().peekable();
    for (index, piece) in pieces.iter().enumerate() {
        moved.push(out.len());
        let Some(cut) = cuts.next_if(|cut| cut.token == index) else {
            out.push(piece.clone());
            continue;
        };
        for (at, cut_piece) in cut.pieces.iter().enumerate() {
            if let Role::Inner(inner) = &cut_piece.role {
                let is_after_rest =
                    at > 0 && cut.pieces.get(at - 1).is_some_and(|p| p.role == Role::Rest);
                let takes_period = cut.has_period && at + 1 == cut.pieces.len();
                let start = out.len();
                out_found.push(Found::inner(
                    inner.choices(Reading::Typed, is_after_rest),
                    start..start + 1 + usize::from(takes_period),
                    inner.keeps_written,
                ));
            }
            out.push(cut_piece.piece(address, ordinals));
        }
    }
    moved.push(out.len());
    for phrase in found {
        let at = |index: usize| moved.get(index).copied().unwrap_or(out.len());
        out_found.push(Found {
            tokens: at(phrase.tokens.start)..at(phrase.tokens.end),
            ..phrase.clone()
        });
    }
    out_found.sort_by_key(|phrase| phrase.tokens.start);
    (out_found, out)
}

/// The phrases inside tokens, in the split text.
fn found_in_cuts(split: &[split::Part], cuts: &[Cut]) -> Vec<Found> {
    let mut out = Vec::new();
    for (index, part) in split.iter().enumerate() {
        let Some((cut, at)) = part.cut else {
            continue;
        };
        let Some(cut) = cuts.get(cut) else {
            continue;
        };
        let Some(Role::Inner(inner)) = cut.pieces.get(at).map(|piece| &piece.role) else {
            continue;
        };
        let is_after_rest = at > 0 && cut.pieces.get(at - 1).is_some_and(|p| p.role == Role::Rest);
        let takes_period = cut.has_period && at + 1 == cut.pieces.len();
        out.push(Found::inner(
            inner.choices(Reading::Apart, is_after_rest),
            index..index + 1 + usize::from(takes_period),
            inner.keeps_written,
        ));
    }
    out
}

/// A phrase that was found.
#[derive(Clone)]
struct Found {
    tokens: Range<usize>,
    /// The canonical form of each reading, the most likely first.
    canonical: Vec<String>,
    /// For a phrase inside a token, which sides of each canonical form touch
    /// the text next to it. Empty for all others.
    glue: Vec<Glue>,
    /// Whether the text as written is a choice too.
    keeps_written: bool,
    /// The digits of a Roman numeral, which are the last choice.
    numeral: Option<String>,
    /// What it is for a Roman numeral next to it.
    known: Known,
    /// Whether it can be a word for a floor.
    is_level: bool,
    /// Whether it can be a direction.
    is_direction: bool,
    /// For a word of a Japanese block number, what the loose forms have for it. It
    /// has no canonical form then.
    loose: Option<String>,
}

/// The phrases of `source`, with the readings of the categories that
/// `has_category` picks, and its numbers written as words.
fn find<D: AsRef<[u8]>, const N: usize>(
    lookups: [&Lookup<D>; N],
    numbers: Option<&Numbers>,
    source: Source<'_>,
    has_category: impl Fn(Category) -> bool,
) -> Vec<Found> {
    let Source {
        address,
        tokens,
        normalized,
    } = source;
    let mut out = Vec::new();
    for phrase in find_phrases(lookups, tokens, normalized) {
        let start = phrase.tokens().start;
        if numbers.is_some_and(|n| n.is_sign_after_period(address, tokens, start)) {
            continue;
        }
        // This is the place that knows the category of each reading, which
        // root expansion (#128) needs to leave phrases out.
        let mut readings: Vec<_> = phrase.readings().collect();
        let typed = tokens
            .get(phrase.tokens())
            .and_then(|tokens| address.get(tokens.first()?.bytes.start..tokens.last()?.bytes.end))
            .unwrap_or("");
        let after = tokens
            .get(phrase.tokens().end.saturating_sub(1))
            .and_then(|last| address.get(last.bytes.end..))
            .unwrap_or("");
        readings.retain(|reading| {
            has_category(reading.category)
                && elisions::is_read(lookups, reading, after)
                && buildings::is_read(reading, typed, after)
        });
        if readings.is_empty() {
            continue;
        }
        // Stable, so that readings of one category stay in the dictionary's
        // order.
        readings.sort_by_key(|reading| reading.category);
        out.push(Found {
            tokens: phrase.tokens(),
            keeps_written: phrase.joins_initials() || readings.iter().any(|r| r.also_literal),
            numeral: None,
            known: known(readings.iter().map(|reading| reading.category)),
            is_level: readings.iter().any(|reading| is_level(reading.category)),
            is_direction: readings
                .iter()
                .any(|reading| reading.category == Category::Directionals),
            canonical: readings.iter().map(|r| clean(r.canonical)).collect(),
            glue: Vec::new(),
            loose: None,
        });
    }
    if let Some(numbers) = numbers {
        for number in numbers.find(address, tokens, normalized) {
            add_number(&mut out, number);
        }
    }
    out
}

/// Adds a number to the phrases, which are in order. Where it shares a token with
/// one, the longer of the two counts, or both if they are the same tokens.
fn add_number(found: &mut Vec<Found>, number: Number) {
    let start = found.partition_point(|phrase| phrase.tokens.end <= number.tokens.start);
    let end = found.partition_point(|phrase| phrase.tokens.start < number.tokens.end);
    let shared = found.get_mut(start..end).unwrap_or_default();
    if let [phrase] = shared
        && phrase.tokens == number.tokens
    {
        phrase.canonical.extend(number.digits);
        phrase.keeps_written = true;
    } else if shared.iter().all(|p| p.tokens.len() < number.tokens.len()) {
        let number = Found {
            tokens: number.tokens,
            canonical: number.digits,
            glue: Vec::new(),
            keeps_written: true,
            numeral: None,
            known: Known::Other,
            is_level: false,
            is_direction: false,
            loose: None,
        };
        found.splice(start..end, [number]);
    }
}

/// Adds a Roman numeral to the phrases as [`add_number`] does. Its digits come after all
/// other choices, so that a low limit keeps the variants that are there without it.
fn add_numeral(found: &mut Vec<Found>, numeral: Numeral) {
    let digits = numeral.value.to_string();
    let start = found.partition_point(|phrase| phrase.tokens.end <= numeral.tokens.start);
    let end = found.partition_point(|phrase| phrase.tokens.start < numeral.tokens.end);
    let shared = found.get_mut(start..end).unwrap_or_default();
    if let [phrase] = shared
        && phrase.tokens == numeral.tokens
    {
        phrase.numeral = Some(digits);
        phrase.keeps_written = true;
    } else if shared.iter().all(|p| p.tokens.len() < numeral.tokens.len()) {
        let numeral = Found {
            tokens: numeral.tokens,
            canonical: Vec::new(),
            glue: Vec::new(),
            keeps_written: true,
            numeral: Some(digits),
            known: Known::Other,
            is_level: false,
            is_direction: false,
            loose: None,
        };
        found.splice(start..end, [numeral]);
    }
}

/// Adds the words of Japanese block numbers to the phrases, which are in order. They
/// win over the phrases that they share a token with: the dictionary has `丁目` and
/// `番地の` too.
fn add_blocks(found: &mut Vec<Found>, source: Source<'_>) {
    let blocks = blocks::find(source);
    if blocks.is_empty() {
        return;
    }
    found.retain(|phrase| {
        // They are in order.
        let at = blocks.partition_point(|block| block.tokens.end <= phrase.tokens.start);
        let next = blocks.get(at);
        next.is_none_or(|block| block.tokens.start >= phrase.tokens.end)
    });
    found.extend(blocks.into_iter().map(|block| Found {
        tokens: block.tokens,
        canonical: Vec::new(),
        glue: Vec::new(),
        keeps_written: true,
        numeral: None,
        known: Known::Other,
        is_level: false,
        is_direction: false,
        loose: Some(block.text),
    }));
    found.sort_by_key(|phrase| phrase.tokens.start);
}

impl Found {
    /// A phrase inside a token, with its [choices](cuts::Inner::choices).
    fn inner(choices: Vec<(String, Glue)>, tokens: Range<usize>, keeps_written: bool) -> Self {
        let (canonical, glue) = choices.into_iter().unzip();
        Self {
            tokens,
            canonical,
            glue,
            keeps_written,
            numeral: None,
            known: Known::Other,
            is_level: false,
            is_direction: false,
            loose: None,
        }
    }
}

/// What a phrase with readings of these categories is for a Roman numeral next to it.
fn known(categories: impl Iterator<Item = Category> + Clone) -> Known {
    let has = |all: &[Category]| categories.clone().any(|category| all.contains(&category));
    if has(&[Category::Number, Category::HouseNumbers, Category::NoNumber]) {
        Known::NumberSign
    } else if has(&[Category::GivenNames, Category::Surnames, Category::People]) {
        Known::Name
    } else {
        Known::Other
    }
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
    for stretch in split.chunk_by(|a, b| a.search.is_looked_up() && b.search.is_looked_up()) {
        let tokens: Vec<Token> = stretch.iter().map(|part| part.token.clone()).collect();
        let is_direction = match stretch {
            [part] if part.search == Search::Direction => part
                .token
                .text(address)
                .is_some_and(|text| place.is_direction(text)),
            _ => false,
        };
        let is_building = matches!(stretch, [part] if part.search == Search::Building);
        if is_direction || is_building || stretch.iter().all(|part| part.search.is_looked_up()) {
            let normalized = normalize_tokens(address, &tokens);
            let has_category = |category| match (is_direction, is_building) {
                (true, _) => category == Category::Directionals,
                (_, true) => category == Category::BuildingTypes,
                _ => true,
            };
            let source = Source {
                address,
                tokens: &tokens,
                normalized: &normalized,
            };
            for mut found in find(lookups, place.numbers(), source, has_category) {
                let is_alone = |found: &Found| match stretch.get(found.tokens.clone()) {
                    Some([part]) => part.search == Search::NotAlone,
                    _ => false,
                };
                if is_alone(&found) {
                    continue;
                }
                found.tokens = start + found.tokens.start..start + found.tokens.end;
                found.keeps_written |= is_direction || is_building;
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
    if let Some(loose) = &phrase.loose {
        return vec![Choice {
            text: format!(
                "{BLOCK_WORD}{}{BLOCK_WORD}{loose}{BLOCK_WORD}",
                written.text
            ),
            is_replaced: true,
            starts: Edge::Other,
            ends: Edge::Other,
        }];
    }
    // Spaces at the ends stay in the text: they divide it from what follows.
    let as_typed = place.finish(&written.text);
    let as_initials = without_initial_periods(&as_typed);
    let mut out: Vec<(String, Choice)> = Vec::with_capacity(phrase.canonical.len() + 1);
    let canonical = phrase.canonical.iter().enumerate().map(|(at, text)| {
        let form = place.finish(text);
        // `A.` can be the phrase "a". Its period stays, for `A. B.` to give `ab` too.
        let choice = if without_initial_periods(&form) == as_initials {
            written.clone()
        } else {
            Choice::canonical(text.clone())
        };
        match phrase.glue.get(at) {
            Some(&glue) => (form, choice.glued(glue)),
            None => (form, choice),
        }
    });
    let written = phrase
        .keeps_written
        .then(|| (as_typed.clone(), written.clone()));
    let numeral = phrase
        .numeral
        .iter()
        .map(|digits| (digits.clone(), Choice::canonical(digits.clone())));
    for (form, choice) in canonical.chain(written).chain(numeral) {
        // Apostrophes, dots and slashes are loose in all but the first combination,
        // and the period of an initial is in no variant. So a choice that differs
        // in nothing else would only repeat it.
        let form = without_initial_periods(&form)
            .replace([APOSTROPHE, MIDDLE_DOT], "")
            .replace(SLASH, " ");
        if !out.iter().any(|(other, _)| *other == form) {
            out.push((form, choice));
        }
    }
    out.into_iter().map(|(_, choice)| choice).collect()
}
