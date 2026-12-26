//! Splits tokens for the second reading of an address: `PH1` as `PH 1`.

use addrs_core::normalize::is_ignored;
use addrs_core::{Token, TokenKind};

use crate::clean::is_colon;

/// A token of the split text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Part {
    pub(crate) token: Token,
    /// The token of the address that it is from, if that is split.
    pub(crate) is_split: bool,
    pub(crate) search: Search,
}

/// Whether phrases are looked up with a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Search {
    Any,
    /// A single letter right after a number (`214E`), which is only looked up
    /// as a direction.
    Direction,
    Never,
}

/// The tokens of `address`, with letters and digits apart, and words apart that
/// a colon joins. `None` if no token is split.
pub(crate) fn split(address: &str, tokens: &[Token]) -> Option<Vec<Part>> {
    let is_plus = |at: Option<usize>| {
        let token = at.and_then(|at| tokens.get(at));
        token.and_then(|token| token.text(address)) == Some("+")
    };
    let mut out = Vec::with_capacity(tokens.len());
    for (at, token) in tokens.iter().enumerate() {
        // `F8M7+C9` is a code for a place on the map.
        let is_code = is_plus(at.checked_sub(1)) || is_plus(Some(at + 1));
        let parts = match token.kind {
            TokenKind::Word | TokenKind::Alphanumeric if !is_code => split_token(address, token),
            _ => Vec::new(),
        };
        if parts.len() > 1 {
            out.extend(parts);
        } else {
            out.push(Part {
                token: token.clone(),
                is_split: false,
                search: Search::Any,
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
    /// In bytes of the token.
    start: usize,
    end: usize,
}

fn split_token(address: &str, token: &Token) -> Vec<Part> {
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
            // A number with two letters or more can be an ordinal (`25th`), and
            // one with `º` is. The suffixes of ordinals come with #78.
            let is_end = words.get(at + 1).is_none_or(|next| {
                let is_sign = text[next.start..].starts_with(['º', 'ª']);
                run.class != Class::Digits || !(is_sign || next.letters > 1)
            });
            if !is_end {
                continue;
            }
            let search = if at > start || run.letters != 1 || changes == 0 {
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
            (Some(last), class) if class.is_none_or(|class| class == last.class) => {
                last.end = end;
                last.letters += letters;
            }
            (_, Some(class)) => {
                let start = if out.is_empty() { 0 } else { start };
                out.push(Run {
                    class,
                    letters,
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
    }
}
