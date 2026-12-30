//! Splits tokens for the second reading of an address: `PH1` as `PH 1`, and
//! `Hauptstr.` as `Haupt` and `str.`.

use addrs_core::normalize::is_ignored;
use addrs_core::{Token, TokenKind};

use crate::buildings;
use crate::clean::is_colon;
use addrs_dict::AffixKind;

use crate::cuts::{Cut, Role};
use crate::forms::Place;
use crate::numbers::{Ordinals, is_ordinal_sign};

/// A token of the split text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Part {
    pub(crate) token: Token,
    /// The place of the token of the address that it is from.
    pub(crate) source: usize,
    /// Whether that token is split.
    pub(crate) is_split: bool,
    pub(crate) search: Search,
    /// What it is if it is a piece of a [`Cut`]: the cut and the piece.
    pub(crate) cut: Option<(usize, usize)>,
    /// Whether it touches the part before it without a space: a piece of a cut
    /// next to another one, or the letter of a building after that of the house
    /// number (`23Ак1`). Between letters and digits there is a space.
    pub(crate) touches: bool,
}

/// Whether phrases are looked up with a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Search {
    Any,
    /// A single letter right after a number (`214E`), which is only looked up
    /// as a direction.
    Direction,
    /// A letter that can stand for a building, with a number after it and a house
    /// number before it (`15с2`, `23Ак1`), which is only looked up as that.
    Building,
    /// A single letter right after a number sign: only as the start of a longer
    /// phrase. `#N°` is "number", but `#C` is not "center".
    NotAlone,
    Never,
}

impl Search {
    /// Whether phrases are looked up from this part on, as with others.
    pub(crate) fn is_looked_up(self) -> bool {
        matches!(self, Search::Any | Search::NotAlone)
    }
}

/// The tokens of `address`, with letters and digits apart except in `ordinals`,
/// words apart that a
/// colon joins, and the pieces of `cuts` apart. `None` if no token is split.
///
/// The rest of a prefix, a suffix or an elision is never looked up. What follows
/// a number sign is (`#PH`), except a single letter by itself. Letters and
/// digits are apart in all of them: `#4B` is `#`, `4` and `B`.
pub(crate) fn split(
    address: &str,
    tokens: &[Token],
    cuts: &[Cut],
    ordinals: Ordinals<'_>,
    place: &Place<'_>,
) -> Option<Vec<Part>> {
    let is_plus = |at: Option<usize>| {
        let token = at.and_then(|at| tokens.get(at));
        token.and_then(|token| token.text(address)) == Some("+")
    };
    let mut out = Vec::with_capacity(tokens.len());
    let mut cuts = cuts.iter().enumerate().peekable();
    // The period that a suffix has, which is not looked up again.
    let mut period = None;
    for (at, token) in tokens.iter().enumerate() {
        if let Some((index, cut)) = cuts.next_if(|(_, cut)| cut.token == at) {
            if cut.has_period {
                period = Some(at + 1);
            }
            let is_after_sign = matches!(
                cut.pieces.first().map(|piece| &piece.role),
                Some(Role::Inner(inner)) if inner.kind == AffixKind::NumberSign
            );
            for (piece_at, piece) in cut.pieces.iter().enumerate() {
                let touches = piece_at > 0;
                let cut = Some((index, piece_at));
                let parts = match piece.role {
                    Role::Rest => split_token(address, &piece.token, ordinals, place),
                    _ => Vec::new(),
                };
                if parts.len() > 1 {
                    out.extend(parts.into_iter().enumerate().map(|(n, part)| Part {
                        source: at,
                        search: if is_after_sign {
                            part.search
                        } else {
                            Search::Never
                        },
                        touches: part.touches || (touches && n == 0),
                        ..part
                    }));
                } else {
                    let is_letter = || {
                        let text = piece.token.text(address).unwrap_or("");
                        text.chars().filter(|c| c.is_alphabetic()).count() == 1
                            && text.chars().all(char::is_alphabetic)
                    };
                    let search = match piece.role {
                        Role::Rest if is_after_sign && is_letter() => Search::NotAlone,
                        Role::Rest if is_after_sign => Search::Any,
                        _ => Search::Never,
                    };
                    out.push(Part {
                        token: piece.token.clone(),
                        source: at,
                        is_split: true,
                        search,
                        cut,
                        touches,
                    });
                }
            }
            continue;
        }
        // `F8M7+C9` is a code for a place on the map.
        let is_code = is_plus(at.checked_sub(1)) || is_plus(Some(at + 1));
        let parts = match token.kind {
            TokenKind::Word | TokenKind::Alphanumeric if !is_code => {
                split_token(address, token, ordinals, place)
            }
            _ => Vec::new(),
        };
        if parts.len() > 1 {
            out.extend(parts.into_iter().map(|part| Part { source: at, ..part }));
        } else {
            out.push(Part {
                token: token.clone(),
                source: at,
                is_split: false,
                search: if period == Some(at) {
                    Search::Never
                } else {
                    Search::Any
                },
                cut: None,
                touches: false,
            });
        }
    }
    out.iter().any(|part| part.is_split).then_some(out)
}

/// What a run of characters is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Digits,
    Letters,
    Colon,
}

struct Run {
    class: Class,
    /// How many letters it has.
    letters: usize,
    /// Whether it is digits with `º` or `ª` after them, which nothing else joins.
    has_sign: bool,
    /// In bytes of the token.
    start: usize,
    end: usize,
}

fn split_token(
    address: &str,
    token: &Token,
    ordinals: Ordinals<'_>,
    place: &Place<'_>,
) -> Vec<Part> {
    let Some(text) = token.text(address) else {
        return Vec::new();
    };
    let runs = runs(text);
    let mut out = Vec::new();
    for between_colons in runs.split_inclusive(|run| run.class == Class::Colon) {
        let (words, colon) = match between_colons {
            [words @ .., colon] if colon.class == Class::Colon => (words, Some(colon)),
            words => (words, None),
        };
        if words.is_empty() {
            return Vec::new();
        }
        let changes = words.len() - 1;
        let mut start = 0;
        for (at, run) in words.iter().enumerate() {
            // The ordinals of the language stay whole (`25th`). In every language, a
            // run of digits has its `º`.
            let is_end = words.get(at + 1).is_none_or(|next| {
                let whole = &text[run.start..next.end];
                let ending = ordinals.ending(token.bytes.start + run.start, whole);
                run.class != Class::Digits || ending.is_none_or(|ending| ending.end < whole.len())
            });
            if !is_end {
                continue;
            }
            let building = (start == at && at > 0 && at < changes)
                .then(|| building_letter(&text[run.start..run.end], run.letters, place))
                .flatten();
            if let Some(letter) = building {
                let letter = run.start + letter;
                if letter > run.start {
                    out.push(part(text, token, run.start..letter, Search::Never));
                }
                out.push(Part {
                    touches: letter > run.start,
                    ..part(text, token, letter..run.end, Search::Building)
                });
                start = at + 1;
                continue;
            }
            let is_after_sign = at
                .checked_sub(1)
                .is_some_and(|before| words[before].has_sign);
            let search = if at > start || run.letters != 1 || changes == 0 || is_after_sign {
                Search::Any
            } else if changes > 1 {
                // Postcodes and other codes: `W0V5`, `L5B`.
                Search::Never
            } else if at > 0 {
                Search::Direction
            } else {
                Search::Any
            };
            out.push(part(text, token, words[start].start..run.end, search));
            start = at + 1;
        }
        if let Some(colon) = colon {
            out.push(part(text, token, colon.start..colon.end, Search::Any));
        }
    }
    out
}

/// Where the letter that can stand for a building starts in `run`, the letters
/// between two numbers: it is the only one, or it follows that of the house number
/// (`Ак` in `23Ак1`).
fn building_letter(run: &str, letters: usize, place: &Place<'_>) -> Option<usize> {
    if letters > 2 {
        return None;
    }
    let at = run.rfind(char::is_alphabetic)?;
    buildings::is_letter(place.language(), run.get(at..)?).then_some(at)
}

/// The runs of letters and of digits in a token, and the colons between them.
/// Marks and all other characters belong to the run before them, or to the
/// first one.
fn runs(text: &str) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for (start, c) in text.char_indices() {
        let class = if c.is_numeric() {
            Some(Class::Digits)
        } else if is_colon(c) {
            Some(Class::Colon)
        } else if c.is_alphabetic() && !crate::parts::is_combining(c) && !is_ignored(c) {
            Some(Class::Letters)
        } else {
            None
        };
        let end = start + c.len_utf8();
        let letters = usize::from(class == Some(Class::Letters));
        match (out.last_mut(), class) {
            (Some(last), _)
                if is_ordinal_sign(c) && last.class == Class::Digits && !last.has_sign =>
            {
                last.end = end;
                last.has_sign = true;
            }
            (Some(last), class)
                if class.is_none_or(|class| class == last.class && !last.has_sign) =>
            {
                last.end = end;
                last.letters += letters;
            }
            (_, Some(class)) => {
                let start = if out.is_empty() { 0 } else { start };
                out.push(Run {
                    class,
                    letters,
                    has_sign: false,
                    start,
                    end,
                });
            }
            _ => {}
        }
    }
    out
}

fn part(text: &str, token: &Token, bytes: std::ops::Range<usize>, search: Search) -> Part {
    let count = |text: Option<&str>| text.map_or(0, |text| text.chars().count());
    let start = token.chars.start + count(text.get(..bytes.start));
    let own = text.get(bytes.clone()).unwrap_or("");
    let has = |is: fn(char) -> bool| own.contains(is);
    Part {
        source: 0,
        token: Token {
            kind: match (has(char::is_alphabetic), has(char::is_numeric)) {
                (true, true) => TokenKind::Alphanumeric,
                (true, false) => TokenKind::Word,
                (false, true) => TokenKind::Number,
                (false, false) => TokenKind::Punctuation,
            },
            chars: start..start + own.chars().count(),
            bytes: token.bytes.start + bytes.start..token.bytes.start + bytes.end,
        },
        is_split: true,
        search,
        cut: None,
        touches: false,
    }
}
