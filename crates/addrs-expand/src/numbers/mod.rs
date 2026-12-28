//! Numbers written as words: `Twenty-Third` is `23rd`.
//!
//! `docs/spec/number-words.md` has the rules for reading them. The words of each
//! language are in `numbers/`, which `build.rs` compiles into the crate.

#[cfg(test)]
mod compile;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use addrs_core::{NormalizedTokens, Token, TokenKind, normalize};

use crate::marks::ORDINAL;

include!(concat!(env!("OUT_DIR"), "/numbers.rs"));

/// The rules of one language, as its file has them.
struct Rules {
    language: &'static str,
    joins_pairs: bool,
    words: &'static [(&'static [&'static str], Word)],
    endings: &'static [Ending],
}

/// What a word means. The names are those of the file format.
#[derive(Debug, Clone, Copy)]
struct Word {
    value: u64,
    is_ordinal: bool,
    left: Left,
    has_right: bool,
    right_words: &'static [&'static str],
    never_last: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Left {
    None,
    /// With the words of which one stands between the two.
    Add(&'static [&'static str]),
    Multiply,
    Digit,
}

struct Ending {
    write: Option<&'static str>,
    read: &'static [&'static str],
    number_ends_with: &'static [&'static str],
    except: &'static [&'static str],
}

/// The numbers of one language.
pub(crate) struct Numbers {
    rules: &'static Rules,
    /// By match form.
    words: HashMap<String, Lexeme>,
    /// The length of the longest of them, in bytes.
    longest: usize,
}

/// A word that numbers are made of.
#[derive(Debug, Clone, Copy)]
enum Lexeme {
    Word(&'static Word),
    /// One that stands between numbers: `and`.
    Between(&'static str),
}

/// A number that was found in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Number {
    pub(crate) tokens: Range<usize>,
    /// The digits, with [`ORDINAL`] on both sides of the ending of an ordinal. A second
    /// text has a pair as two numbers.
    pub(crate) digits: Vec<String>,
}

impl Numbers {
    /// The numbers of a language, by the folder of its dictionary.
    pub(crate) fn of(language: &str) -> Option<&'static Self> {
        static ALL: LazyLock<Vec<Numbers>> =
            LazyLock::new(|| RULES.iter().map(Numbers::new).collect());
        ALL.iter()
            .find(|numbers| numbers.rules.language == language)
    }

    fn new(rules: &'static Rules) -> Self {
        let mut words = HashMap::new();
        let form = |word: &str| normalize(word).text().to_owned();
        for (spellings, word) in rules.words {
            words.extend(spellings.iter().map(|s| (form(s), Lexeme::Word(word))));
            let left = match word.left {
                Left::Add(left) => left,
                _ => &[],
            };
            let between = left.iter().chain(word.right_words);
            words.extend(between.map(|word| (form(word), Lexeme::Between(word))));
        }
        let longest = words.keys().map(String::len).max().unwrap_or(0);
        Self {
            rules,
            words,
            longest,
        }
    }

    /// The numbers in a text, from left to right. None shares a token with
    /// another.
    pub(crate) fn find(
        &self,
        address: &str,
        tokens: &[Token],
        normalized: &NormalizedTokens,
    ) -> Vec<Number> {
        let text = Text {
            address,
            tokens,
            normalized,
        };
        let mut out = Vec::new();
        let mut at = 0;
        while at < tokens.len() {
            let Some(first) = self.longest_at(text, at) else {
                at += 1;
                continue;
            };
            let (tokens, digits) = self.with_pair(text, &first);
            at = tokens.end;
            out.push(Number { tokens, digits });
        }
        out
    }

    /// The digits of a number, and those of the pair that it starts, if it does.
    fn with_pair(&self, text: Text<'_>, first: &Read) -> (Range<usize>, Vec<String>) {
        let second = || {
            if !self.rules.joins_pairs || first.is_ordinal || !(1..=99).contains(&first.value) {
                return None;
            }
            let start = text.next_word(first.tokens.end)?;
            let second = self.longest_at(text, start)?;
            (!second.is_ordinal && (10..=99).contains(&second.value)).then_some(second)
        };
        match second() {
            Some(second) => (
                first.tokens.start..second.tokens.end,
                vec![
                    (first.value * 100 + second.value).to_string(),
                    format!("{} {}", first.value, second.value),
                ],
            ),
            None => (first.tokens.clone(), vec![self.digits(first)]),
        }
    }

    fn digits(&self, read: &Read) -> String {
        let mut out = read.value.to_string();
        if read.is_ordinal {
            let endings = self.rules.endings.iter().filter(|e| e.fits(&out));
            if let Some(ending) = endings.filter_map(|ending| ending.write).next() {
                out.push(ORDINAL);
                out.push_str(ending);
                out.push(ORDINAL);
            }
        }
        out
    }

    /// The longest number that starts at the token `start`.
    fn longest_at(&self, text: Text<'_>, start: usize) -> Option<Read> {
        let mut state = State::default();
        let mut longest = None;
        let mut at = start;
        loop {
            if !text
                .word(at)
                .is_some_and(|word| self.read_token(word, &mut state))
            {
                return longest;
            }
            if let Some(value) = state.finished() {
                longest = Some(Read {
                    tokens: start..at + 1,
                    value,
                    is_ordinal: state.is_ordinal(),
                });
            }
            match text.next_word(at + 1) {
                Some(next) => at = next,
                None => return longest,
            }
        }
    }

    /// Reads the words that a token consists of. Gives `false` if it has
    /// anything else, or if they do not go on with the number.
    fn read_token(&self, mut text: &str, state: &mut State) -> bool {
        while !text.is_empty() {
            let ends = (1..=self.longest.min(text.len())).rev();
            let found = ends
                .filter_map(|end| text.split_at_checked(end))
                .find_map(|(word, rest)| Some((*self.words.get(word)?, rest)));
            let Some((lexeme, rest)) = found else {
                return false;
            };
            let goes_on = match lexeme {
                Lexeme::Word(word) => state.add(word),
                Lexeme::Between(word) => state.add_between(word),
            };
            if goes_on.is_none() {
                return false;
            }
            text = rest;
        }
        true
    }

    /// Where the ending of an ordinal in digits starts, in bytes: 2 for `23rd`.
    /// `text` is a whole token.
    pub(crate) fn ordinal_ending(&self, text: &str) -> Option<usize> {
        let start = text.find(|c: char| !c.is_ascii_digit())?;
        let (digits, ending) = text.split_at_checked(start)?;
        // Nearly all tokens that get here are words.
        if digits.is_empty() {
            return None;
        }
        let ending = normalize(ending);
        let is_ending = |e: &Ending| {
            let mut all = e.write.iter().chain(e.read);
            all.any(|e| *e == ending.text()) && e.fits(digits)
        };
        self.rules.endings.iter().any(is_ending).then_some(start)
    }

    /// The words of the rules, for tests: a match form that has two meanings.
    #[cfg(test)]
    fn repeated(&self) -> Vec<String> {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut out = Vec::new();
        for (index, (spellings, _)) in self.rules.words.iter().enumerate() {
            for spelling in *spellings {
                let form = normalize(spelling).text().to_owned();
                if seen.insert(form.clone(), index).is_some_and(|i| i != index)
                    || matches!(self.words.get(&form), Some(Lexeme::Between(_)))
                {
                    out.push(form);
                }
            }
        }
        out
    }
}

impl Ending {
    /// Whether an ordinal with these digits can have it.
    fn fits(&self, digits: &str) -> bool {
        let ends_with = |all: &[&str]| all.iter().any(|end| digits.ends_with(end));
        (self.number_ends_with.is_empty() || ends_with(self.number_ends_with))
            && !ends_with(self.except)
    }
}

/// A text, as its tokens.
#[derive(Clone, Copy)]
struct Text<'a> {
    address: &'a str,
    tokens: &'a [Token],
    normalized: &'a NormalizedTokens,
}

impl<'a> Text<'a> {
    /// The match form of a word.
    fn word(self, at: usize) -> Option<&'a str> {
        let token = self.tokens.get(at)?;
        let word = self.normalized.get(at)?;
        (token.kind == TokenKind::Word && !word.is_empty()).then_some(word)
    }

    /// Where the next word is, if the token at `at` is one hyphen, or space
    /// without a line break.
    fn next_word(self, at: usize) -> Option<usize> {
        let token = self.tokens.get(at)?;
        let divides = match token.kind {
            TokenKind::Whitespace => {
                let is_break = [
                    '\n', '\r', '\u{B}', '\u{C}', '\u{85}', '\u{2028}', '\u{2029}',
                ];
                !token.text(self.address)?.contains(is_break)
            }
            TokenKind::Punctuation => self.normalized.get(at)? == "-",
            _ => false,
        };
        divides.then_some(at + 1)
    }
}

/// A number, and where it is.
struct Read {
    tokens: Range<usize>,
    value: u64,
    is_ordinal: bool,
}

/// A number while it is read.
#[derive(Debug, Default)]
struct State {
    value: u64,
    last: Option<&'static Word>,
    /// What is added next has to be less than this. 0 if nothing can be.
    room: u64,
    /// The same, before the last word.
    room_before: u64,
    /// The word after the last one, such as `and`.
    between: Option<&'static str>,
}

impl State {
    /// The number, if it can end here.
    fn finished(&self) -> Option<u64> {
        let last = self.last?;
        let can_end = self.between.is_none() && !last.never_last && last.left != Left::Digit;
        can_end.then_some(self.value)
    }

    fn is_ordinal(&self) -> bool {
        self.last.is_some_and(|last| last.is_ordinal)
    }

    fn add_between(&mut self, word: &'static str) -> Option<()> {
        self.last.filter(|last| !last.is_ordinal)?;
        self.between.replace(word).is_none().then_some(())
    }

    /// `None` if the number can't go on with this word.
    fn add(&mut self, word: &'static Word) -> Option<()> {
        let between = self.between.take();
        let room = self.room;
        match (self.last, word.left) {
            // `oh`, and the `ein` of `einhundert`, only count with others.
            (None, Left::Digit) => return None,
            (None, _) => self.value = word.value,
            (Some(last), _) if last.is_ordinal => return None,
            (Some(last), Left::Digit) => {
                let is_number = between.is_none() && !last.never_last && last.left != Left::Digit;
                if !is_number || !(1..=99).contains(&self.value) {
                    return None;
                }
                self.value *= 100;
            }
            (Some(last), Left::Add(words))
                if (1..=9).contains(&last.value)
                    && between.is_some_and(|between| words.contains(&between)) =>
            {
                if word.value >= self.room_before {
                    return None;
                }
                self.value = self.value.checked_add(word.value)?;
            }
            (Some(last), Left::Multiply) => {
                if between.is_some() || last.left == Left::Digit {
                    return None;
                }
                let factor = self.value % word.value;
                let stays = self.value - factor;
                let product = word.value.checked_mul(factor.max(1))?;
                let fits = if stays == 0 {
                    factor > 0
                } else {
                    product < lowest_place(stays)
                };
                if !fits {
                    return None;
                }
                self.value = stays.checked_add(product)?;
            }
            (Some(last), _) => {
                let fits = between.is_none_or(|between| last.right_words.contains(&between));
                if !fits || word.value == 0 || word.value >= room {
                    return None;
                }
                // `nineteen oh first` is no year.
                if last.left == Left::Digit && word.is_ordinal {
                    return None;
                }
                self.value = self.value.checked_add(word.value)?;
            }
        }
        self.room_before = if self.last.is_none() { u64::MAX } else { room };
        self.room = match word.left {
            Left::Digit => 10,
            _ if word.has_right => highest_place(word.value),
            _ => 0,
        };
        self.last = Some(word);
        Some(())
    }
}

/// 100 for 2,300.
fn lowest_place(value: u64) -> u64 {
    let mut place: u64 = 1;
    while let Some(next) = place.checked_mul(10)
        && value.is_multiple_of(next)
    {
        place = next;
    }
    place
}

/// 1,000 for 2,300.
fn highest_place(value: u64) -> u64 {
    10u64.pow(value.checked_ilog10().unwrap_or(0))
}
