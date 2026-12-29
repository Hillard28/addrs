//! Japanese block numbers: `5丁目7番1号`, which people also write `5-7-1`.
//!
//! The words between and after the numbers are loose, as the ending of an
//! ordinal is: the text as typed has them, and in the loose forms they are
//! hyphens, or gone at the end. Numbers in kanji before them are digits there.
//! Everything else stays, most of all what only looks like a block number:
//! `101号室`, `四番町`, `麻布十番`.

use std::ops::Range;

use addrs_core::{NormalizedTokens, Token, TokenKind};

use crate::clean::{is_dash, is_prolonged_mark};
use crate::marks::FIXED_HYPHEN;
use crate::parts::Source;

/// Tokens that are written in another way in the loose forms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Loose {
    pub(crate) tokens: Range<usize>,
    pub(crate) text: String,
}

/// The words of block numbers and the kanji numerals in them, in order. None
/// shares a token with another.
pub(crate) fn find(source: Source<'_>) -> Vec<Loose> {
    // Most addresses have none of them.
    let words = ['丁', '番', '号', '號', 'の', 'ノ', 'ﾉ', '之'];
    if !source.address.contains(words) {
        return Vec::new();
    }
    let text = Text {
        address: source.address,
        tokens: source.tokens,
        normalized: source.normalized,
    };
    let mut out = Vec::new();
    let mut at = 0;
    let mut link = Link::None;
    while at < text.tokens.len() {
        let Some(number) = text.number(at) else {
            link = Link::None;
            at += 1;
            continue;
        };
        let end = number.tokens.end;
        let word = text
            .word(end)
            .filter(|word| number.kanji.is_none() || word.takes_kanji(link));
        let mark = word.and_then(|word| text.loose(end, word, link));
        if let (Some(value), true) = (
            number.kanji,
            mark.is_some() || word.is_some_and(|word| word.kind == Kind::Chome),
        ) {
            // Never one number with the digits before it.
            let is_after_digit = at > 0 && text.form(at - 1).ends_with(char::is_numeric);
            let space = if is_after_digit { " " } else { "" };
            out.push(Loose {
                tokens: number.tokens.clone(),
                text: format!("{space}{value}"),
            });
        }
        (at, link) = match mark {
            Some((mark, goes_on)) => {
                let next = mark.tokens.end;
                out.push(mark);
                (next, if goes_on { Link::Word } else { Link::None })
            }
            None if text.is_dash(end) && text.number(end + 1).is_some() => (end + 1, Link::Dash),
            None => (end, Link::None),
        };
    }
    out
}

/// What is between a number and the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Link {
    /// Nothing that makes them one block number.
    None,
    Dash,
    /// A word of block numbers: `5丁目`.
    Word,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// `丁目`, and `丁` in Sakai.
    Chome,
    /// `番地`.
    Banchi,
    /// `番`.
    Ban,
    /// `号`.
    Go,
    /// `の` between digits: `33の1`.
    Of,
}

/// A word after a number.
#[derive(Debug, Clone, Copy)]
struct Word {
    kind: Kind,
    /// How many tokens it has.
    len: usize,
}

impl Word {
    /// Whether a number in kanji can be before it. Without a block before them,
    /// `番` and `号` are mostly part of a name: `麻布十番1-3-1`.
    fn takes_kanji(self, link: Link) -> bool {
        match self.kind {
            // `四丁` is not read.
            Kind::Chome => self.len == 2,
            Kind::Banchi => true,
            Kind::Ban | Kind::Go => link == Link::Word,
            Kind::Of => false,
        }
    }
}

struct Number {
    tokens: Range<usize>,
    /// The value, if it is in kanji.
    kanji: Option<u32>,
}

/// An address, as its tokens.
#[derive(Clone, Copy)]
struct Text<'a> {
    address: &'a str,
    tokens: &'a [Token],
    normalized: &'a NormalizedTokens,
}

impl<'a> Text<'a> {
    /// The match form of a token: digits in it are ASCII.
    fn form(self, at: usize) -> &'a str {
        self.normalized.get(at).unwrap_or("")
    }

    fn is_dash(self, at: usize) -> bool {
        let text = self.tokens.get(at).and_then(|t| t.text(self.address));
        text.and_then(|text| text.chars().next())
            .is_some_and(|c| is_dash(c) || is_prolonged_mark(c))
    }

    /// The first token from `at` on that is no space. A line break is none.
    fn skip_spaces(self, at: usize) -> usize {
        let is_space = |token: &&Token| {
            let text = token.text(self.address).unwrap_or("");
            token.kind == TokenKind::Whitespace
                && !text.contains(addrs_core::tokenize::is_line_break)
        };
        let rest = self.tokens.get(at..).unwrap_or_default();
        at + rest.iter().take_while(is_space).count()
    }

    /// A number in digits, or a run of kanji numerals from 1 to 99.
    fn number(self, at: usize) -> Option<Number> {
        let form = self.form(at);
        if !form.is_empty() && form.bytes().all(|b| b.is_ascii_digit()) {
            return Some(Number {
                tokens: at..at + 1,
                kanji: None,
            });
        }
        let is_numeral = |at| numeral(self.form(at)).is_some();
        // Only a whole run: `三千五` is not 5.
        if !is_numeral(at) || at > 0 && is_numeral(at - 1) {
            return None;
        }
        // Longer runs are none.
        let len = (at..at + 4).take_while(|&at| is_numeral(at)).count();
        let digits: Vec<u32> = (at..at + len)
            .filter_map(|at| numeral(self.form(at)))
            .collect();
        let value = match digits[..] {
            [one @ 1..=9] => one,
            [10] => 10,
            [10, one @ 1..=9] => 10 + one,
            [ten @ 2..=9, 10] => 10 * ten,
            [ten @ 2..=9, 10, one @ 1..=9] => 10 * ten + one,
            _ => return None,
        };
        Some(Number {
            tokens: at..at + len,
            kanji: Some(value),
        })
    }

    /// The word of block numbers at `at`, whatever comes after it.
    fn word(self, at: usize) -> Option<Word> {
        let (kind, len) = match (self.form(at), self.form(at + 1)) {
            ("丁", "目") => (Kind::Chome, 2),
            ("丁", _) => (Kind::Chome, 1),
            ("番", "地") => (Kind::Banchi, 2),
            ("番", _) => (Kind::Ban, 1),
            ("号" | "號", _) => (Kind::Go, 1),
            (form, _) if is_of(form) => (Kind::Of, 1),
            _ => return None,
        };
        Some(Word { kind, len })
    }

    /// What is loose of a word after a number, and whether the block number goes
    /// on after it. `None` if it stays.
    fn loose(self, at: usize, word: Word, link: Link) -> Option<(Loose, bool)> {
        let end = at + word.len;
        let joined = |next: usize| {
            let text = FIXED_HYPHEN.to_string();
            let tokens = at..next;
            Some((Loose { tokens, text }, true))
        };
        let dropped = || {
            // `13番1号-101`: the hyphen that was typed divides them.
            let text = if self.is_dash(end) { "" } else { " " };
            let (tokens, text) = (at..end, text.to_owned());
            Some((Loose { tokens, text }, false))
        };
        let after_dash = |at: usize| if self.is_dash(at) { at + 1 } else { at };
        match word.kind {
            Kind::Chome => {
                let next = self.skip_spaces(after_dash(self.skip_spaces(end)));
                if self.is_block_number(next) {
                    joined(next)
                } else {
                    // It is the name of a district.
                    None
                }
            }
            Kind::Banchi | Kind::Ban => {
                let has_of = is_of(self.form(end));
                let next = after_dash(end + usize::from(has_of));
                if self.is_block_number(next) {
                    return joined(next);
                }
                // After a space it is mostly a floor or a room, but not with `号`.
                let next = self.skip_spaces(end);
                let has_go = |number: &Number| self.is_kind(number.tokens.end, Kind::Go);
                if self.is_block_number(next) && self.number(next).as_ref().is_some_and(has_go) {
                    return joined(next);
                }
                let is_end = word.kind == Kind::Banchi || self.is_boundary(end);
                is_end.then(dropped).flatten()
            }
            Kind::Go if link != Link::None && !self.is_other_go(at) => dropped(),
            Kind::Go => None,
            Kind::Of => self
                .form(end)
                .starts_with(|c: char| c.is_ascii_digit())
                .then_some(end)
                .filter(|&next| self.is_block_number(next))
                .and_then(joined),
        }
    }

    fn is_kind(self, at: usize, kind: Kind) -> bool {
        self.word(at).is_some_and(|word| word.kind == kind)
    }

    /// Whether the number at `at` can go on with a block number. It can't if it
    /// counts something else: `3階`, `101号室`, `3番館`.
    ///
    /// It only looks at the next two tokens, so a long address takes no longer
    /// for each of them.
    fn is_block_number(self, at: usize) -> bool {
        let form = self.form(at);
        if form.starts_with(|c: char| c.is_ascii_digit()) {
            // `7b`, but not `7f`.
            let letters = form.trim_start_matches(|c: char| c.is_ascii_digit());
            let next = self.form(at + 1);
            let counts_other = matches!(
                next,
                "f" | "階" | "室" | "棟" | "館" | "区" | "街" | "組" | "丁" | "条"
            );
            return letters != "f"
                && !counts_other
                && !(self.is_kind(at + 1, Kind::Ban) && !self.is_boundary(at + 2))
                && !(self.is_kind(at + 1, Kind::Go) && self.is_other_go(at + 1));
        }
        let Some(number) = self.number(at) else {
            return false;
        };
        let end = number.tokens.end;
        self.is_kind(end, Kind::Banchi)
            || self.is_kind(end, Kind::Ban) && self.is_boundary(end + 1)
            || self.is_kind(end, Kind::Go) && !self.is_other_go(end)
    }

    /// Whether the `番` before `at` can end there. Before most other characters it
    /// is part of a word: `番館`, `番町`, `番街`, `番出口`.
    fn is_boundary(self, at: usize) -> bool {
        let Some(token) = self.tokens.get(at) else {
            return true;
        };
        token.kind != TokenKind::Ideograph
            || self.is_dash(at)
            || is_of(self.form(at)) && self.form(at + 1).starts_with(|c: char| c.is_ascii_digit())
            || self
                .number(at)
                .is_some_and(|number| self.is_kind(number.tokens.end, Kind::Go))
    }

    /// Whether the `号` at `at` is part of another word: `号室`, `号棟`, `号線`.
    fn is_other_go(self, at: usize) -> bool {
        match self.form(at + 1) {
            "室" | "棟" | "館" | "線" | "店" => true,
            "出" => self.form(at + 2) == "口",
            // `3号地`, but not `10番10号地先`.
            "地" => {
                let after = self.tokens.get(at + 2);
                after.is_none_or(|token| token.kind != TokenKind::Ideograph)
            }
            _ => false,
        }
    }
}

/// `の` in its spellings.
fn is_of(form: &str) -> bool {
    matches!(form, "の" | "ノ" | "之")
}

/// The value of a kanji numeral. 0 for those that are in no number here.
fn numeral(form: &str) -> Option<u32> {
    let value = match form {
        "一" => 1,
        "二" => 2,
        "三" => 3,
        "四" => 4,
        "五" => 5,
        "六" => 6,
        "七" => 7,
        "八" => 8,
        "九" => 9,
        "十" => 10,
        "〇" | "百" | "千" => 0,
        _ => return None,
    };
    Some(value)
}
