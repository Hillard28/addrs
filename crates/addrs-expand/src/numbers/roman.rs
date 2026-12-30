//! Roman numerals: `XX Settembre` is `20 Settembre`.
//!
//! Two letters or more are read in nearly every language. A single `I`, `V` or `X` is
//! also a letter of a street, an initial and a word in many languages, so what is around
//! it decides. `docs/spec/number-words.md` has the rules.

use std::ops::Range;

use addrs_core::normalize::is_ignored;
use addrs_core::{Token, TokenKind};

use super::{Text, is_ordinal_sign};
use crate::forms::Place;
use crate::parts::Source;

/// The languages in which a single letter can be a numeral.
const SINGLE_LETTERS: [&str; 5] = ["fr", "es", "pt", "it", "ca"];

/// By match form.
const ITALIAN_MONTHS: [&str; 12] = [
    "gennaio",
    "febbraio",
    "marzo",
    "aprile",
    "maggio",
    "giugno",
    "luglio",
    "agosto",
    "settembre",
    "ottobre",
    "novembre",
    "dicembre",
];

/// A numeral that was found in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Numeral {
    /// With the `°` after it.
    pub(crate) tokens: Range<usize>,
    pub(crate) value: u8,
}

/// What the dictionaries have for a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Known {
    Nothing,
    /// The name of a person: `Maria`.
    Name,
    /// A word for a house number, or for having none: `nº`, `s/n`.
    NumberSign,
    Other,
}

/// The numerals among whole tokens, from left to right. Letters that touch digits
/// (`12II`) are no token of their own, so they are never read.
pub(crate) fn find(
    source: Source<'_>,
    place: &Place<'_>,
    known: impl Fn(usize) -> Known,
) -> Vec<Numeral> {
    if matches!(place.language(), "zh" | "yue") {
        // `Xi Lu`
        return Vec::new();
    }
    let text = Text {
        address: source.address,
        tokens: source.tokens,
        normalized: source.normalized,
    };
    let has_single = SINGLE_LETTERS.contains(&place.language());
    let mut out = Vec::new();
    for (at, token) in source.tokens.iter().enumerate() {
        let Some(typed) = numeral_letters(text, token) else {
            continue;
        };
        let Some(form) = text.normalized.get(at) else {
            continue;
        };
        let has_sign = typed.has_sign || text.is_degree_sign(at + 1);
        let end = at + 1 + usize::from(has_sign && !typed.has_sign);
        let form = if typed.has_sign {
            // The match form has a letter for the sign.
            form.trim_end_matches(['o', 'a', 'º', 'ª'])
        } else {
            form
        };
        let value = if form == "ier" {
            let is_first = place.language() == "fr" && text.is_after_name(at, true, &known);
            is_first.then_some(1)
        } else {
            value(form).filter(|_| {
                if form.len() > 1 {
                    has_sign || !text.is_code(at, form, place)
                } else {
                    has_single && text.is_single(at, end, place, &known)
                }
            })
        };
        if let Some(value) = value {
            out.push(Numeral {
                tokens: at..end,
                value,
            });
        }
    }
    out
}

struct Letters {
    /// Whether `º` or `ª` is after them.
    has_sign: bool,
}

/// Whether a token has nothing but letters of numerals, or is `Ier`. An accent makes
/// them other letters: `Vĩ`.
fn numeral_letters(text: Text<'_>, token: &Token) -> Option<Letters> {
    if token.kind == TokenKind::Whitespace {
        return None;
    }
    let typed = token.text(text.address)?;
    let without_sign = typed.strip_suffix(is_ordinal_sign);
    let letters = without_sign.unwrap_or(typed);
    let is_numeral = letters.chars().all(|c| {
        matches!(c,
            'i' | 'v' | 'x' | 'I' | 'V' | 'X'
            // In full width, and the characters for numerals up to 12.
            | 'ｉ' | 'ｖ' | 'ｘ' | 'Ｉ' | 'Ｖ' | 'Ｘ' | 'Ⅰ'..='Ⅻ' | 'ⅰ'..='ⅻ')
            || is_ignored(c)
    });
    (is_numeral || letters.eq_ignore_ascii_case("ier")).then_some(Letters {
        has_sign: without_sign.is_some(),
    })
}

/// 1 to 39, if `form` is a numeral as it is written today: not `iiii` or `vx`.
fn value(form: &str) -> Option<u8> {
    let ones = form.trim_start_matches('x');
    let tens = u8::try_from(form.len() - ones.len()).ok()?;
    // The `x` of `ix` is not trimmed: it is after the `i`.
    let ones = match ones {
        "" => 0,
        "i" => 1,
        "ii" => 2,
        "iii" => 3,
        "iv" => 4,
        "v" => 5,
        "vi" => 6,
        "vii" => 7,
        "viii" => 8,
        "ix" => 9,
        _ => return None,
    };
    let value = tens.checked_mul(10)?.checked_add(ones)?;
    (1..=39).contains(&value).then_some(value)
}

impl Text<'_> {
    /// Whether the numeral `at`, of two letters or more, is a code: the letters of a Dutch
    /// postcode (`1077 XX`), or the province of Vitoria or Vicenza (`…, VI, …`).
    fn is_code(self, at: usize, form: &str, place: &Place<'_>) -> bool {
        if form.len() == 2 && place.is_dutch() && self.is_after_four_digits(at) {
            return true;
        }
        let after = if self.is_period(at + 1) {
            at + 2
        } else {
            at + 1
        };
        form == "vi" && self.is_start(at) && self.is_end(after)
    }

    /// Whether the single letter `at`, whose tokens end at `end`, is a numeral.
    fn is_single(
        self,
        at: usize,
        end: usize,
        place: &Place<'_>,
        known: &impl Fn(usize) -> Known,
    ) -> bool {
        if self.is_period(end) {
            // An initial.
            return false;
        }
        let next = self.skip_spaces(end);
        let is_month = || {
            let month = self.word(next);
            month.is_some_and(|month| ITALIAN_MONTHS.contains(&month))
        };
        if place.language() == "it" && is_month() {
            return true;
        }
        let is_number = || {
            self.starts_with_digit(next)
                || known(next) == Known::NumberSign
                || self.starts_with_number_sign(next)
        };
        self.is_after_name(at, false, known) && (self.is_end(end) || is_number())
    }

    /// Whether a word that can be a name is right before the token `at`: one that has two
    /// letters or more, and that the dictionaries do not have, or have as a name.
    fn is_after_name(
        self,
        at: usize,
        can_have_hyphen: bool,
        known: &impl Fn(usize) -> Known,
    ) -> bool {
        let Some(divider) = at.checked_sub(1) else {
            return false;
        };
        let is_hyphen = || can_have_hyphen && self.next_word(divider).is_some();
        let before = if self.is_space(divider) {
            (0..divider).rev().find(|&before| !self.is_space(before))
        } else {
            divider.checked_sub(1).filter(|_| is_hyphen())
        };
        before.is_some_and(|before| {
            let is_word = |word: &str| word.chars().nth(1).is_some() && value(word).is_none();
            self.word(before).is_some_and(is_word)
                && matches!(known(before), Known::Nothing | Known::Name)
        })
    }

    /// Whether a number of four digits is before the token `at`, with spaces between them.
    fn is_after_four_digits(self, at: usize) -> bool {
        let before = (0..at).rev().find(|&before| !self.is_space(before));
        before.is_some_and(|before| {
            let form = self.normalized.get(before).unwrap_or("");
            before + 1 < at && form.len() == 4 && form.bytes().all(|b| b.is_ascii_digit())
        })
    }

    /// Whether only spaces are between `start` and the end of the text or of its part.
    fn is_end(self, start: usize) -> bool {
        let next = self.skip_spaces(start);
        next >= self.tokens.len() || self.divides_parts(next)
    }

    /// Whether the token is `°`, which is typed for `º`.
    fn is_degree_sign(self, at: usize) -> bool {
        let token = self.tokens.get(at);
        token.and_then(|token| token.text(self.address)) == Some("°")
    }

    fn skip_spaces(self, start: usize) -> usize {
        let mut at = start;
        while self.is_space(at) {
            at += 1;
        }
        at
    }

    /// `#5` and `№5`, which can be one token.
    fn starts_with_number_sign(self, at: usize) -> bool {
        let token = self.tokens.get(at);
        let text = token.and_then(|token| token.text(self.address));
        text.is_some_and(|text| text.starts_with(['#', '＃', '№']))
    }
}

#[cfg(test)]
mod tests {
    use super::value;

    #[test]
    fn values() {
        const ONES: [&str; 10] = ["", "i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix"];
        for tens in 0..4_u8 {
            for (ones, form) in (0_u8..).zip(ONES) {
                let form = "x".repeat(usize::from(tens)) + form;
                let expected = tens * 10 + ones;
                assert_eq!(value(&form), Some(expected).filter(|v| *v > 0), "{form}");
            }
        }
        for form in [
            "iiii", "vv", "vx", "iix", "ixx", "xxxx", "xvx", "vix", "xl", "l", "c", "dix", "mi",
            "ier", "a", "ivi",
        ] {
            assert_eq!(value(form), None, "{form}");
        }
    }
}
