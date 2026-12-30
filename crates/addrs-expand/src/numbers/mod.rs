//! Numbers written as words: `Twenty-Third` is `23rd`.
//!
//! `docs/spec/number-words.md` has the rules for reading them. The words of each
//! language are in `numbers/`, which `build.rs` compiles into the crate.

#[cfg(test)]
mod compile;
pub(crate) mod roman;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use addrs_core::tokenize::is_line_break;
use addrs_core::{NormalizedTokens, Token, TokenKind, normalize};

use crate::clean::is_period;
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
    /// A number that is added after it has to be less than this. 0 if none can be.
    room: u64,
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
    before_words: &'static [&'static str],
    before_any_word: bool,
    after: &'static [After],
    then: Option<Then>,
}

/// What an ordinal in digits comes after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum After {
    /// The start of the text or of a part of it, such as a comma begins.
    Start,
    Number,
}

/// What can follow the word after an ordinal in digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Then {
    /// Only directions, up to the end of the part.
    Nothing,
    NoNumber,
}

/// The numbers of one language.
pub(crate) struct Numbers {
    rules: &'static Rules,
    /// By match form.
    words: HashMap<String, Lexeme>,
    /// The length of the longest of them, in bytes.
    longest: usize,
    /// Those of several words (`dix sept`), by the match form of the first, with the
    /// others. The longest are first.
    phrases: HashMap<String, Vec<(Vec<String>, &'static Word)>>,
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
        let mut phrases: HashMap<String, Vec<(Vec<String>, &Word)>> = HashMap::new();
        let form = |word: &str| normalize(word).text().to_owned();
        for (spellings, word) in rules.words {
            for spelling in *spellings {
                match spelling.split_once(' ') {
                    None => {
                        words.insert(form(spelling), Lexeme::Word(word));
                    }
                    Some((first, others)) => {
                        let others = others.split(' ').map(form).collect();
                        phrases.entry(form(first)).or_default().push((others, word));
                    }
                }
            }
            let left = match word.left {
                Left::Add(left) => left,
                _ => &[],
            };
            let between = left.iter().chain(word.right_words);
            words.extend(between.map(|word| (form(word), Lexeme::Between(word))));
        }
        for phrases in phrases.values_mut() {
            phrases.sort_by_key(|(others, _)| std::cmp::Reverse(others.len()));
        }
        let longest = words.keys().map(String::len).max().unwrap_or(0);
        Self {
            rules,
            words,
            longest,
            phrases,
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
            let end = self.read_phrase(text, at, &mut state).or_else(|| {
                let word = text.word(at)?;
                self.read_token(word, &mut state).then_some(at + 1)
            });
            let Some(end) = end else {
                return longest;
            };
            if let Some(value) = state.finished() {
                longest = Some(Read {
                    tokens: start..end,
                    value,
                    is_ordinal: state.is_ordinal(),
                });
            }
            match text.next_word(end) {
                Some(next) => at = next,
                None => return longest,
            }
        }
    }

    /// Reads a word of the rules that has several words itself, if it goes on with
    /// the number. Gives the end of its tokens.
    fn read_phrase(&self, text: Text<'_>, at: usize, state: &mut State) -> Option<usize> {
        let phrases = self.phrases.get(text.word(at)?)?;
        phrases.iter().find_map(|(others, word)| {
            let mut end = at + 1;
            for other in others {
                let next = text.next_word(end)?;
                if text.word(next)? != other {
                    return None;
                }
                end = next + 1;
            }
            let mut after = state.clone();
            after.add(word)?;
            *state = after;
            Some(end)
        })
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

    /// The ending of an ordinal in digits, in bytes: 2 to 4 for `23rd`. `text` is a
    /// whole token, or a part of one. An ending that depends on what is around it is not
    /// found here, but by [`Ordinals`]. After `º` and `ª`, letters can follow: `3ºB`.
    fn ending(&self, text: &str) -> Option<Range<usize>> {
        self.endings(text, |ending| !ending.has_conditions())
    }

    /// The ending of `text`, if `counts` for one of the items that have it.
    fn endings(&self, text: &str, counts: impl Fn(&Ending) -> bool) -> Option<Range<usize>> {
        let start = text.find(|c: char| !c.is_ascii_digit())?;
        // Nearly all tokens that get here are words.
        let (digits, ending) = text.split_at_checked(start).filter(|_| start > 0)?;
        let sign = ending.chars().next().filter(|&c| is_ordinal_sign(c));
        let normalized;
        let (typed, len) = if let Some(sign) = sign {
            let len = sign.len_utf8();
            (ending.get(..len)?, len)
        } else {
            normalized = normalize(ending);
            (normalized.text(), ending.len())
        };
        let is_ending = |e: &Ending| {
            let mut all = e.write.iter().chain(e.read);
            all.any(|e| *e == typed) && e.fits(digits) && counts(e)
        };
        let is_ending = self.rules.endings.iter().any(is_ending);
        is_ending.then_some(start..start + len)
    }

    /// The words of the rules, for tests: a match form that has two meanings.
    #[cfg(test)]
    fn repeated(&self) -> Vec<String> {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut out = Vec::new();
        for (index, (spellings, _)) in self.rules.words.iter().enumerate() {
            for spelling in *spellings {
                let words: Vec<_> = spelling.split(' ').collect();
                let forms = words.iter().map(|word| normalize(word).text().to_owned());
                let form = forms.collect::<Vec<_>>().join(" ");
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

    fn has_conditions(&self) -> bool {
        // `after` and `then` need one of these.
        self.before_any_word || !self.before_words.is_empty()
    }
}

/// The most digits that an ordinal has if its ending depends on what is around it. The
/// `1012DE` in a Dutch address is a postcode.
const MAX_DIGITS_WITH_CONDITIONS: usize = 3;

/// `º` and `ª`, which only end an ordinal.
pub(crate) fn is_ordinal_sign(c: char) -> bool {
    matches!(c, 'º' | 'ª')
}

/// The ordinals in digits of a text (`23rd`, `3º`), with what is around them taken into
/// account: `12e` is one in `123 12e Avenue`, and the number of a house in `Dorpsstraat
/// 12e`.
#[derive(Clone, Copy)]
pub(crate) struct Ordinals<'a> {
    numbers: Option<&'a Numbers>,
    /// Where the tokens start that are ordinals only there, in bytes of the text, with
    /// their endings.
    here: &'a [(usize, Range<usize>)],
}

impl<'a> Ordinals<'a> {
    pub(crate) const NONE: Self = Self {
        numbers: None,
        here: &[],
    };

    pub(crate) fn new(numbers: Option<&'a Numbers>, here: &'a [(usize, Range<usize>)]) -> Self {
        Self { numbers, here }
    }

    /// The ending of the ordinal `text`, in bytes of it. It starts at the byte `start` of
    /// the whole text.
    pub(crate) fn ending(self, start: usize, text: &str) -> Option<Range<usize>> {
        let numbers = self.numbers?;
        if let Ok(at) = self.here.binary_search_by_key(&start, |(start, _)| *start) {
            let (_, ending) = self.here.get(at)?;
            // Not if only a part of the token is asked for.
            return Some(ending.clone()).filter(|ending| ending.end == text.len());
        }
        numbers.ending(text)
    }

    /// Whether `sign`, after a number in digits with nothing or a period between
    /// them, is the ending of an ordinal: `3°`, `3.º`.
    pub(crate) fn has_sign(self, digits: &str, sign: char) -> bool {
        let ending = |numbers: &Numbers| numbers.ending(&format!("{digits}{sign}"));
        self.numbers.and_then(ending).is_some()
    }
}

impl Numbers {
    /// Whether the token `at` starts with the `º` or `ª` of an ordinal that has a period
    /// before it: `3.ª`. It is not the word "a" then.
    pub(crate) fn is_sign_after_period(&self, address: &str, tokens: &[Token], at: usize) -> bool {
        let text = |back: usize| tokens.get(at.checked_sub(back)?)?.text(address);
        let first = text(0).and_then(|text| text.chars().next());
        let Some(sign) = first.filter(|&c| is_ordinal_sign(c)) else {
            return false;
        };
        let is_ordinal = |digits: &str| self.ending(&format!("{digits}{sign}")).is_some();
        text(1).is_some_and(|text| text.chars().all(is_period)) && text(2).is_some_and(is_ordinal)
    }

    /// The ordinals that depend on what is around them, for [`Ordinals`].
    /// `is_direction` tells which tokens are in a direction, such as `Nord`.
    pub(crate) fn ordinals_here(
        &self,
        address: &str,
        tokens: &[Token],
        normalized: &NormalizedTokens,
        is_direction: impl Fn(usize) -> bool,
    ) -> Vec<(usize, Range<usize>)> {
        let text = Text {
            address,
            tokens,
            normalized,
        };
        let mut out = Vec::new();
        for (at, token) in tokens.iter().enumerate() {
            if token.kind != TokenKind::Alphanumeric {
                continue;
            }
            let word = token.text(address).unwrap_or("");
            let counts = |ending: &Ending| {
                ending.has_conditions() && text.is_around(at, ending, &is_direction)
            };
            if self.ending(word).is_none()
                && let Some(ending) = self.endings(word, counts)
                && ending.start <= MAX_DIGITS_WITH_CONDITIONS
            {
                out.push((token.bytes.start, ending));
            }
        }
        out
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
            TokenKind::Whitespace => !token.text(self.address)?.contains(is_line_break),
            TokenKind::Punctuation => self.normalized.get(at)? == "-",
            _ => false,
        };
        divides.then_some(at + 1)
    }

    /// Whether what is around the token `at` meets the conditions of `ending`.
    fn is_around(self, at: usize, ending: &Ending, is_direction: impl Fn(usize) -> bool) -> bool {
        let is_word = |next: &usize| {
            self.word(*next).is_some_and(|word| {
                let mut words = ending.before_words.iter();
                ending.before_any_word || words.any(|w| normalize(w).text() == word)
            })
        };
        let Some(next) = self.after_spaces(at + 1).filter(is_word) else {
            return false;
        };
        let is_after = |after: &After| match after {
            After::Start => self.is_start(at),
            After::Number => self.is_after_number(at),
        };
        if !ending.after.is_empty() && !ending.after.iter().any(is_after) {
            return false;
        }
        match ending.then {
            None => true,
            Some(Then::Nothing) => self.ends_after(next + 1, is_direction),
            Some(Then::NoNumber) => !self
                .after_spaces(next + 1)
                .is_some_and(|after| self.starts_with_digit(after)),
        }
    }

    /// The next token after spaces and at most one period before them, without a line
    /// break.
    fn after_spaces(self, start: usize) -> Option<usize> {
        let mut at = start;
        if self.is_period(at) {
            at += 1;
        }
        let first_space = at;
        while self.is_space(at) {
            at += 1;
        }
        (at > first_space && at < self.tokens.len()).then_some(at)
    }

    /// Whether only spaces are before the token `at`, up to the start of the text or
    /// what divides its parts.
    fn is_start(self, at: usize) -> bool {
        let before = (0..at).rev().find(|&before| !self.is_space(before));
        before.is_none_or(|before| self.divides_parts(before))
    }

    /// Whether a number is before the token `at`, with only spaces between them.
    fn is_after_number(self, at: usize) -> bool {
        let before = (0..at).rev().find(|&before| !self.is_space(before));
        before.is_some_and(|before| before + 1 < at && self.starts_with_digit(before))
    }

    /// Whether the text or its part ends at `start`, or has only directions up to there.
    fn ends_after(self, start: usize, is_direction: impl Fn(usize) -> bool) -> bool {
        (start..self.tokens.len())
            .take_while(|&at| !self.divides_parts(at))
            .all(|at| self.is_space(at) || self.is_period(at) || is_direction(at))
    }

    fn starts_with_digit(self, at: usize) -> bool {
        let token = self.tokens.get(at);
        let text = token.and_then(|token| token.text(self.address));
        text.is_some_and(|text| text.starts_with(char::is_numeric))
    }

    fn is_period(self, at: usize) -> bool {
        self.mark(at).is_some_and(is_period)
    }

    /// Whether the token is spaces without a line break.
    fn is_space(self, at: usize) -> bool {
        let token = self.tokens.get(at);
        token.is_some_and(|token| token.kind == TokenKind::Whitespace) && !self.divides_parts(at)
    }

    /// Whether the token is a comma, a semicolon, a bracket or a line break.
    fn divides_parts(self, at: usize) -> bool {
        let Some(token) = self.tokens.get(at) else {
            return false;
        };
        match token.kind {
            TokenKind::Whitespace => {
                let text = token.text(self.address);
                text.is_some_and(|text| text.contains(is_line_break))
            }
            // The match form has one character for all widths.
            TokenKind::Punctuation => self
                .normalized
                .get(at)
                .is_some_and(|mark| matches!(mark, "," | ";" | "(" | ")" | "[" | "]")),
            _ => false,
        }
    }

    fn mark(self, at: usize) -> Option<char> {
        let token = self.tokens.get(at)?;
        let is_mark = token.kind == TokenKind::Punctuation;
        token.text(self.address)?.chars().next().filter(|_| is_mark)
    }
}

/// A number, and where it is.
struct Read {
    tokens: Range<usize>,
    value: u64,
    is_ordinal: bool,
}

/// A number while it is read.
#[derive(Debug, Clone, Default)]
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
            // Only a smaller ordinal goes on with one: `vigésima segunda`.
            (Some(last), left)
                if last.is_ordinal && !(word.is_ordinal && matches!(left, Left::None)) =>
            {
                return None;
            }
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
            _ => word.room,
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
