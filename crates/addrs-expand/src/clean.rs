//! Writes the tokens of an address without its punctuation.
//!
//! What is dropped leaves a space. What stays is written with the characters
//! of [`marks`](crate::marks), which picks the forms later.

use std::ops::Range;

use addrs_core::normalize::is_typed_apostrophe;
use addrs_core::tokenize::is_unspaced;
use addrs_core::{Normalized, Token, TokenKind, normalize, tokenize};

use crate::marks::{
    APOSTROPHE, FIXED_HYPHEN, FRACTION_SLASH, HYPHEN, MIDDLE_DOT, ORDINAL, PERIOD, SLASH,
    SPACED_RANGE, UNSPACED_HYPHEN,
};
use crate::numbers::{Ordinals, is_ordinal_sign};
use crate::parts::is_combining;

/// The Greek numeral sign (`Γ΄`). It is typed for an apostrophe, and the other
/// way round, but the match form does not write it as one.
const GREEK_TONOS: char = '\u{384}';

/// A token as it is written in a variant, before marks get their form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Piece {
    pub(crate) text: String,
    pub(crate) edge: Edge,
}

/// What a text starts or ends with, to tell where a space is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    Word,
    Number,
    /// Punctuation, a space, or a script that has no spaces between words.
    Other,
}

impl Edge {
    fn of_token(kind: TokenKind, text: &str) -> Self {
        match kind {
            _ if text.contains(is_unspaced) => Edge::Other,
            TokenKind::Number => Edge::Number,
            TokenKind::Word | TokenKind::Alphanumeric => Edge::Word,
            _ => Edge::Other,
        }
    }
}

/// A token without its invisible characters, if anything else is in it.
struct Visible {
    /// Its place among all tokens.
    index: usize,
    kind: TokenKind,
    text: String,
}

impl Visible {
    fn is_space(&self) -> bool {
        self.kind == TokenKind::Whitespace
    }

    /// Letters or digits.
    fn is_content(&self) -> bool {
        matches!(
            self.kind,
            TokenKind::Word | TokenKind::Number | TokenKind::Alphanumeric | TokenKind::Ideograph
        )
    }

    fn has_digit(&self) -> bool {
        self.is_content() && self.text.contains(char::is_numeric)
    }

    fn mark(&self) -> Option<char> {
        let is_mark = matches!(self.kind, TokenKind::Punctuation | TokenKind::Symbol);
        self.text.chars().next().filter(|_| is_mark)
    }

    /// The `º` or `ª` that a word starts with.
    fn ordinal_sign(&self) -> Option<char> {
        let first = self.text.chars().next().filter(|&c| is_ordinal_sign(c));
        first.filter(|_| self.kind == TokenKind::Word)
    }

    fn is_period(&self) -> bool {
        self.mark().is_some_and(is_period)
    }

    /// One letter, which can be an initial. A Hangul syllable can't.
    fn is_letter(&self) -> bool {
        let mut bases = self.text.chars().filter(|&c| !is_combining(c));
        self.kind == TokenKind::Word
            && bases
                .next()
                .is_some_and(|c| c.is_alphabetic() && !matches!(c, '가'..='힣') && !is_unspaced(c))
            && bases.next().is_none()
    }
}

pub(crate) fn is_period(c: char) -> bool {
    matches!(c, '.' | '\u{2024}' | '\u{FE52}' | '\u{FF0E}')
}

/// Every hyphen and dash, and the minus sign, in all widths.
pub(crate) fn is_dash(c: char) -> bool {
    matches!(
        c,
        '-' | '\u{5BE}' | '\u{2010}'
            ..='\u{2015}' | '\u{2212}' | '\u{FE58}' | '\u{FE63}' | '\u{FF0D}'
    )
}

/// `ー` and `ｰ`, which make a vowel long, and are also typed for a hyphen.
pub(crate) fn is_prolonged_mark(c: char) -> bool {
    matches!(c, 'ー' | 'ｰ')
}

/// Makes each `ー` next to a digit a hyphen, if no kana is before it: `5ー7`, but
/// not `タワー5`. The kana table has the same rule, but only sees a text
/// that is all in kana.
fn read_prolonged_marks(tokens: &mut [Visible]) {
    let is_mark = |token: &Visible| token.text.chars().all(is_prolonged_mark);
    for at in 0..tokens.len() {
        if !tokens.get(at).is_some_and(is_mark) {
            continue;
        }
        let before = at.checked_sub(1).and_then(|at| tokens.get(at));
        let has_digit = |token: Option<&Visible>| token.is_some_and(Visible::has_digit);
        let is_hyphen = !before.is_some_and(|token| token.text.ends_with(is_kana))
            && (has_digit(before) || has_digit(tokens.get(at + 1)));
        if is_hyphen && let Some(token) = tokens.get_mut(at) {
            token.kind = TokenKind::Punctuation;
            "-".clone_into(&mut token.text);
        }
    }
}

/// Hiragana and katakana in both widths, with their marks.
fn is_kana(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF66}'..='\u{FF9F}')
        && c != '・'
}

/// A colon, a middle dot or a connector such as `_`, which UAX #29 joins
/// words across.
fn joins_words(c: char) -> bool {
    is_colon(c)
        || is_middle_dot(c)
        || matches!(
            c,
            '_' | '\u{203F}' | '\u{2040}' | '\u{2054}' | '\u{FE33}' | '\u{FE34}' | '\u{FE4D}'
                ..='\u{FE4F}' | '\u{FF3F}'
        )
}

fn is_middle_dot(c: char) -> bool {
    matches!(c, MIDDLE_DOT | '\u{387}' | '\u{2027}')
}

pub(crate) fn is_colon(c: char) -> bool {
    matches!(c, ':' | '\u{FE13}' | '\u{FE55}' | '\u{FF1A}')
}

/// Each token as it is written in a variant, one piece per token. The endings of
/// `ordinals` get a mark on both sides. `is_level` tells which tokens are a word for a floor, next to which a hyphen can be a
/// minus.
pub(crate) fn pieces(
    address: &str,
    tokens: &[Token],
    ordinals: Ordinals<'_>,
    is_level: impl Fn(usize) -> bool,
) -> Vec<Piece> {
    let mut visible = Vec::with_capacity(tokens.len());
    for (index, token) in tokens.iter().enumerate() {
        let text = Normalized::visible(token.text(address).unwrap_or(""));
        if !text.text().is_empty() {
            visible.push(Visible {
                index,
                kind: token.kind,
                text: text.text().to_owned(),
            });
        }
    }
    read_prolonged_marks(&mut visible);
    let mut out: Vec<Piece> = Vec::with_capacity(tokens.len());
    let nothing = || Piece {
        text: String::new(),
        edge: Edge::Other,
    };
    for (at, token) in visible.iter().enumerate() {
        out.resize_with(token.index, nothing);
        let around = Around {
            tokens: &visible,
            at,
        };
        out.push(match token.mark() {
            Some(mark) => Piece {
                text: around
                    .ordinal_mark(mark, ordinals)
                    .unwrap_or_else(|| around.write(mark, &is_level)),
                edge: Edge::Other,
            },
            None => around.sign(ordinals).unwrap_or_else(|| {
                let start = tokens.get(token.index).map_or(0, |token| token.bytes.start);
                let ending = ordinals.ending(start, &token.text);
                word(token.kind, &token.text, ending)
            }),
        });
    }
    out.resize_with(tokens.len(), nothing);
    out
}

/// Text that is not from an address, such as the canonical form of a phrase,
/// by the same rules.
pub(crate) fn clean(text: &str) -> String {
    if text.chars().all(|c| c.is_alphanumeric() || c == ' ') {
        return text.to_owned();
    }
    let pieces = pieces(text, &tokenize(text), Ordinals::NONE, |_| false);
    pieces.into_iter().map(|piece| piece.text).collect()
}

/// A token that is not punctuation. If it is an ordinal (`23rd`), its `ending` gets a
/// mark on both sides.
pub(crate) fn word(kind: TokenKind, text: &str, ending: Option<Range<usize>>) -> Piece {
    let edge = Edge::of_token(kind, text);
    let ordinal = ending.and_then(|ending| {
        let (before, after) = text.split_at_checked(ending.end)?;
        let (digits, ending) = before.split_at_checked(ending.start)?;
        Some((digits, ending, after))
    });
    let text = match kind {
        _ if let Some((digits, ending, after)) = ordinal => {
            let ending = inside(ending);
            format!("{digits}{ORDINAL}{ending}{ORDINAL}{}", inside(after))
        }
        TokenKind::Word | TokenKind::Number | TokenKind::Alphanumeric => inside(text),
        _ => text.to_owned(),
    };
    Piece { text, edge }
}

/// The text of a word or a number, with the marks that are inside it.
fn inside(text: &str) -> String {
    if text.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len() + 1);
    let mut before = None;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let after = chars.peek().copied();
        let is_between = |is: fn(char) -> bool| before.is_some_and(is) && after.is_some_and(is);
        match c {
            _ if is_typed_apostrophe(c) => {
                if is_between(|c| !is_typed_apostrophe(c)) {
                    out.push(APOSTROPHE);
                }
            }
            _ if is_period(c) => out.push(PERIOD),
            '/' | '\u{FF0F}' => out.push(FRACTION_SLASH),
            '\u{FF03}' => out.push('#'),
            _ if is_middle_dot(c) && is_between(char::is_alphabetic) => {
                out.push(MIDDLE_DOT);
            }
            _ if joins_words(c) => out.push(' '),
            _ => out.push(c),
        }
        before = Some(c);
    }
    if out.ends_with(PERIOD) {
        // Initials: `P.O.Box`.
        out.push(' ');
    }
    out
}

/// A punctuation mark or a symbol, with the tokens around it.
struct Around<'a> {
    tokens: &'a [Visible],
    at: usize,
}

impl<'a> Around<'a> {
    fn before(&self, steps: usize) -> Option<&'a Visible> {
        self.tokens.get(self.at.checked_sub(steps)?)
    }

    fn after(&self, steps: usize) -> Option<&'a Visible> {
        self.tokens.get(self.at + steps)
    }

    /// The `°` of an ordinal (`3°`), written as `º`, or nothing for the period in
    /// `3.º`.
    fn ordinal_mark(&self, mark: char, ordinals: Ordinals<'_>) -> Option<String> {
        let number = self.before(1).filter(|t| t.kind == TokenKind::Number)?;
        if mark == '°' {
            let is_ordinal = ordinals.has_sign(&number.text, 'º');
            return is_ordinal.then(|| format!("{ORDINAL}º{ORDINAL} "));
        }
        let sign = self.after(1)?.ordinal_sign().filter(|_| is_period(mark))?;
        ordinals.has_sign(&number.text, sign).then(String::new)
    }

    /// The `º` or `ª` of an ordinal with a period before it, and the letters after it:
    /// `3.º`, `3.ºB`.
    fn sign(&self, ordinals: Ordinals<'_>) -> Option<Piece> {
        let sign = self.tokens[self.at].ordinal_sign()?;
        let number = self.before(2).filter(|t| t.kind == TokenKind::Number)?;
        if !self.before(1)?.is_period() || !ordinals.has_sign(&number.text, sign) {
            return None;
        }
        let after = inside(self.tokens[self.at].text.get(sign.len_utf8()..)?);
        let space = if after.is_empty() { "" } else { " " };
        Some(Piece {
            text: format!("{ORDINAL}{sign}{ORDINAL}{space}{after}"),
            edge: Edge::Word,
        })
    }

    fn write(&self, mark: char, is_level: &impl Fn(usize) -> bool) -> String {
        let is_content = |token: Option<&Visible>| token.is_some_and(Visible::is_content);
        let text = match mark {
            '&' | '\u{FF06}' => " & ",
            '+' | '\u{FF0B}' => "+",
            '#' | '\u{FF03}' => "#",
            '@' | '\u{FF20}' => "@",
            '%' | '\u{FF05}' => "%",
            // `1°` for `1º`, `N°` for `Nº`.
            '°' if is_content(self.before(1)) => "º ",
            '/' | '\u{FF0F}' if self.is_between(Visible::has_digit) => {
                return SLASH.to_string();
            }
            _ if is_dash(mark) => return self.dash(is_level).to_string(),
            _ if is_period(mark) => self.period(),
            _ if (mark == GREEK_TONOS || is_typed_apostrophe(mark)) && self.is_in_word() => {
                return APOSTROPHE.to_string();
            }
            // The tokenizer splits words at U+00B7, which Han and kana use too.
            _ if is_middle_dot(mark) && self.is_in_word() => return MIDDLE_DOT.to_string(),
            // `№`, `™`, `㎡`: letters in one character.
            _ if !mark.is_ascii() && self.is_letters() => {
                return format!(" {} ", self.tokens[self.at].text);
            }
            _ => " ",
        };
        text.to_owned()
    }

    fn is_letters(&self) -> bool {
        let token = &self.tokens[self.at];
        token.kind == TokenKind::Symbol
            && normalize(&token.text)
                .text()
                .contains(char::is_alphanumeric)
    }

    /// Whether the tokens that touch it on both sides are like this.
    fn is_between(&self, is: impl Fn(&Visible) -> bool) -> bool {
        self.before(1).is_some_and(&is) && self.after(1).is_some_and(&is)
    }

    /// Whether it is between two words, with nothing else between them.
    fn is_in_word(&self) -> bool {
        self.is_between(|token| token.kind == TokenKind::Word && !token.text.contains(is_unspaced))
    }

    /// A period stays after an initial, for [`marks`](crate::marks) to see.
    /// Before a hyphen it leaves no space: `Dr.-Karl-Renner-Ring`.
    fn period(&self) -> &'static str {
        match self.before(1) {
            Some(token) if token.is_letter() => ". ",
            Some(token)
                if token.is_content()
                    && self.after(1).and_then(Visible::mark).is_some_and(is_dash)
                    && self.after(2).is_some_and(Visible::is_content) =>
            {
                ""
            }
            _ => " ",
        }
    }

    fn dash(&self, is_level: &impl Fn(usize) -> bool) -> char {
        // The period of an abbreviation can stand between it and the word.
        let before = match self.before(1) {
            Some(token) if token.is_period() => self.before(2).filter(|token| !token.is_letter()),
            token => token,
        };
        let after = self.after(1);
        if let (Some(before), Some(after)) = (
            before.filter(|token| token.is_content()),
            after.filter(|token| token.is_content()),
        ) {
            return if before.has_digit() && after.has_digit() {
                FIXED_HYPHEN
            } else if before.text.contains(is_unspaced) || after.text.contains(is_unspaced) {
                UNSPACED_HYPHEN
            } else {
                HYPHEN
            };
        }
        if self.is_spaced_range() {
            SPACED_RANGE
        } else if self.is_minus(is_level) {
            FIXED_HYPHEN
        } else {
            ' '
        }
    }

    /// Whether it is between two numbers, with a space on at least one side.
    fn is_spaced_range(&self) -> bool {
        let is_space = |token: &&Visible| {
            token.is_space()
                && !token
                    .text
                    .contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'])
        };
        let skip = |near: Option<&'a Visible>, far| match near.filter(is_space) {
            Some(_) => far,
            None => near,
        };
        let sides = [
            skip(self.before(1), self.before(2)),
            skip(self.after(1), self.after(2)),
        ];
        sides
            .into_iter()
            .all(|side| side.is_some_and(Visible::has_digit))
    }

    /// Whether it is the minus of a floor below the ground: `Level -1`,
    /// `-1. OG`.
    fn is_minus(&self, is_level: &impl Fn(usize) -> bool) -> bool {
        let starts_with_digit =
            |token: &Visible| token.has_digit() && token.text.starts_with(char::is_numeric);
        if self.before(1).is_some_and(Visible::is_content)
            || !self.after(1).is_some_and(starts_with_digit)
        {
            return false;
        }
        // Between the number and the word, only spaces, a period or a colon.
        let is_between = |token: &&Visible| {
            token.is_space() || token.mark().is_some_and(|c| is_period(c) || is_colon(c))
        };
        let before = self.tokens[..self.at].iter().rev().find(|t| !is_between(t));
        let after = self.tokens[self.at + 2..].iter().find(|t| !is_between(t));
        [before, after]
            .into_iter()
            .flatten()
            .any(|token| is_level(token.index))
    }
}
