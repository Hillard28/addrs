//! The forms of hyphens, apostrophes, initials and slashes.
//!
//! [`clean`](crate::clean) leaves only these marks in a text, each written
//! with one character that says what can become of it. A [`Shape`] then picks
//! one form for all marks of a kind.
//!
//! The first combination of an address is given as it was typed. All else has
//! only loose marks:
//! two ways to write it meet there, whatever marks each of them has. Mixtures
//! are left out. `Rue de l'Hay-les-Roses` gives `rue de l'hay-les-roses`,
//! `rue de l hay les roses` and `rue de lhaylesroses`, but not
//! `rue de l'hay les roses`.
//!
//! Three kinds have two loose forms, because no single one is where all ways
//! to write them meet: hyphens (`champs elysees`, `champselysees`), with the
//! apostrophe of an elision and what divides a prefix or a separable suffix
//! from the rest of its token among them (`l eglise`, `leglise`), initials
//! (`a b` for `A. B.`, `ab` for `AB`) and hyphens with spaces around them
//! between numbers (`12-14` for `12-14`, `12 14` for `12, 14`).

use std::borrow::Cow;

use crate::parts::is_combining;

/// A hyphen that is also given as a space and left out: `champs-elysees`.
pub(crate) const HYPHEN: char = '-';
/// A hyphen or a minus that always stays: `12-14`, `level -1`.
pub(crate) const FIXED_HYPHEN: char = '\u{2011}';
/// A hyphen next to a script without spaces between words, which stays there.
/// In the transliterated text it is a hyphen like any other: `7樓-4`.
pub(crate) const UNSPACED_HYPHEN: char = '\u{2010}';
/// Where a hyphen was removed, but the text would be split: `hwy-1`. That is a
/// space. In the transliterated text it is a hyphen again, because one letter
/// can become two there: `5-я` is `5-ya`, and `5ya` would not be split.
const SPLIT_HYPHEN: char = '\u{2012}';
/// A hyphen with spaces around it between two numbers: `12 - 14`.
pub(crate) const SPACED_RANGE: char = '\u{2013}';
/// An apostrophe between two letters.
pub(crate) const APOSTROPHE: char = '\'';
/// The apostrophe of an elision, which has the forms of a hyphen: `l'eglise`,
/// `l eglise`, `leglise`.
pub(crate) const ELISION: char = '\u{2E40}';
/// Between a prefix or a separable suffix and the rest of its token, in the
/// reading with letters and digits apart. It has the loose forms of a hyphen:
/// `haupt strasse`, `hauptstrasse`.
pub(crate) const AFFIX_JOIN: char = '\u{2E41}';
/// Before and after the ending of an ordinal in digits: `23rd`. The ending stays
/// or is removed, as an apostrophe is, so that `23rd St` and `23 St` meet.
pub(crate) const ORDINAL: char = '\u{2E42}';
/// Around the two ways to write a word of a Japanese block number, `[as typed][loose]`:
/// `丁目` and `-`. The first is in the form as typed, the second in the loose ones,
/// so that `5丁目7番1号` and `5-7-1` meet.
pub(crate) const BLOCK_WORD: char = '\u{2E43}';
/// A dot between two letters: Catalan `paral·lel`, and `Sovet·skaya`, which some
/// transliterations write. It stays or is removed, as an apostrophe is.
pub(crate) const MIDDLE_DOT: char = '\u{B7}';
/// A slash between two numbers.
pub(crate) const SLASH: char = '/';
/// The slash of a fraction, which always stays.
pub(crate) const FRACTION_SLASH: char = '\u{2044}';
/// After an initial, and in a number.
pub(crate) const PERIOD: char = '.';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hyphens {
    Kept,
    Spaces,
    Removed,
}

/// Which shapes a reading of an address gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shapes {
    /// As typed, then the loose ones.
    All,
    /// For the text as typed, if there is another reading with letters and
    /// digits apart.
    Typed,
    /// For that other reading.
    Loose,
    /// All but the one as typed.
    Rest,
}

impl Shapes {
    /// What the combinations after the first one get. Only the first is given
    /// as typed: the loose forms are where two ways to write an address meet,
    /// so the others would use up the limit for nothing.
    pub(crate) fn after_first(self) -> Option<Self> {
        match self {
            Shapes::All | Shapes::Rest => Some(Shapes::Rest),
            Shapes::Typed => None,
            Shapes::Loose => Some(Shapes::Loose),
        }
    }
}

/// The form of each kind of mark, for a whole text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shape {
    /// Of the hyphens that were typed. If there are none, the forms that those
    /// which transliteration adds have in this shape.
    hyphens: &'static [Hyphens],
    /// Whether apostrophes, middle dots, slashes, the endings of ordinals
    /// and the words of block numbers stay.
    keeps_marks: bool,
    /// `a b` for `A.B.`, not `ab`.
    splits_initials: bool,
    /// `12 14` for `12 - 14`, not `12-14`.
    splits_ranges: bool,
}

impl Shape {
    /// The shapes of `text`, each once. The first is the one as typed. The
    /// second is the loosest, where two ways to write an address are most
    /// likely to meet, so that a low limit does not cut it off.
    pub(crate) fn all(text: &str, shapes: Shapes) -> Vec<Self> {
        const LOOSE: [Hyphens; 2] = [Hyphens::Spaces, Hyphens::Removed];
        const ANY: [Hyphens; 3] = [Hyphens::Kept, Hyphens::Spaces, Hyphens::Removed];

        // One search each is faster than one for all three.
        let has_hyphens = [HYPHEN, ELISION, AFFIX_JOIN]
            .iter()
            .any(|&c| text.contains(c));
        let has_initials = has_initials(text);
        let has_ranges = text.contains(SPACED_RANGE);
        let has_marks = has_hyphens
            || has_initials
            || has_ranges
            || text.contains([APOSTROPHE, MIDDLE_DOT, SLASH, ORDINAL, BLOCK_WORD]);
        let typed = Self {
            hyphens: if has_marks || shapes == Shapes::Typed {
                &ANY[..1]
            } else if shapes == Shapes::Loose {
                &LOOSE
            } else {
                // The text as typed is the loose one too.
                &ANY
            },
            keeps_marks: true,
            splits_initials: false,
            splits_ranges: false,
        };
        if !has_marks || shapes == Shapes::Typed {
            return vec![typed];
        }
        let hyphens: &[&[Hyphens]] = if has_hyphens {
            &[&LOOSE[..1], &LOOSE[1..]]
        } else {
            &[&LOOSE]
        };
        let choices = |has_mark: bool| {
            if has_mark {
                &[true, false][..]
            } else {
                &[false]
            }
        };
        let mut out = Vec::new();
        // With marks, `Rest` is the same as `Loose`.
        if shapes == Shapes::All {
            out.push(typed);
        }
        for &hyphens in hyphens {
            for &splits_initials in choices(has_initials) {
                for &splits_ranges in choices(has_ranges) {
                    out.push(Self {
                        hyphens,
                        keeps_marks: false,
                        splits_initials,
                        splits_ranges,
                    });
                }
            }
        }
        out
    }

    /// `text` in this shape. [`plain_hyphens`] or [`before_latin`] writes the
    /// hyphens that depend on the script.
    pub(crate) fn apply(self, text: &str) -> String {
        let text = self.without_block_words(text);
        let text = self.without_periods(&text);
        let mut out = String::with_capacity(text.len());
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            let is_number = |c: Option<char>| c.is_some_and(char::is_numeric);
            match c {
                // One of the numbers was typed as a word or a Roman numeral, or the hyphen
                // would be a fixed one. `2-VI` is `2-6` and `2 6`, but not `26`.
                HYPHEN
                    if self.hyphens[0] == Hyphens::Removed
                        && is_number(out.chars().next_back())
                        && is_number(chars.peek().copied()) =>
                {
                    out.push(FIXED_HYPHEN);
                }
                HYPHEN => match form(self.hyphens[0], &out, chars.clone()) {
                    Some(' ') if self.hyphens[0] == Hyphens::Removed => out.push(SPLIT_HYPHEN),
                    form => out.extend(form),
                },
                ELISION | AFFIX_JOIN => match self.hyphens[0] {
                    Hyphens::Kept if c == ELISION => out.push(APOSTROPHE),
                    Hyphens::Spaces => out.push(' '),
                    Hyphens::Kept | Hyphens::Removed => {}
                },
                SPACED_RANGE => {
                    out.truncate(out.trim_end().len());
                    while chars.next_if(|c| c.is_whitespace()).is_some() {}
                    out.push(if self.splits_ranges {
                        ' '
                    } else {
                        FIXED_HYPHEN
                    });
                }
                APOSTROPHE | MIDDLE_DOT if !self.keeps_marks => {}
                ORDINAL if self.keeps_marks => {}
                ORDINAL => while chars.next().is_some_and(|c| c != ORDINAL) {},
                SLASH if !self.keeps_marks => out.push(' '),
                FRACTION_SLASH => out.push('/'),
                _ => out.push(c),
            }
        }
        out
    }

    /// Picks one of the two texts between each three [`BLOCK_WORD`].
    fn without_block_words(self, text: &str) -> Cow<'_, str> {
        if !text.contains(BLOCK_WORD) {
            return Cow::Borrowed(text);
        }
        let picked = if self.keeps_marks { 1 } else { 2 };
        let texts = text.split(BLOCK_WORD).enumerate();
        let kept = texts.filter(|(at, _)| [0, picked].contains(&(at % 3)));
        Cow::Owned(kept.map(|(_, text)| text).collect())
    }

    /// Resolves the periods of initials. Those inside numbers stay.
    fn without_periods(self, text: &str) -> String {
        if !text.contains(PERIOD) {
            return text.to_owned();
        }
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        while let Some(rest) = text.get(at..)
            && let Some(c) = rest.chars().next()
        {
            let is_start = at == 0 || out.ends_with(' ');
            if is_start && let Some((letters, len)) = initials(rest) {
                let between = if self.splits_initials { " " } else { "" };
                out.push_str(&letters.join(between));
                out.push(' ');
                at += len;
                continue;
            }
            let is_digit = |c: Option<char>| c.is_some_and(char::is_numeric);
            let is_in_number = is_digit(out.chars().next_back()) && is_digit(rest.chars().nth(1));
            out.push(if c == PERIOD && !is_in_number { ' ' } else { c });
            at += c.len_utf8();
        }
        out
    }

    /// The forms of a transliterated text. The hyphens that it adds have the
    /// form of those that were typed. If none were, all of them have each form
    /// that is as loose as this shape. In the loose ones, letters and digits are
    /// apart, as they are if the text is typed in Latin: `2cheung` for `2층`.
    pub(crate) fn of_latin(self, latin: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::with_capacity(self.hyphens.len());
        for &hyphens in self.hyphens {
            let form = match hyphens {
                Hyphens::Kept => latin.to_owned(),
                _ => letters_apart(&with_hyphens(latin, hyphens)),
            };
            if !out.contains(&form) {
                out.push(form);
            }
        }
        out
    }
}

/// `text` with a space wherever a letter and a digit touch.
fn letters_apart(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4);
    let mut last: Option<char> = None;
    for c in text.chars() {
        let is_change = |last: char| {
            last.is_numeric() && is_split_letter(c) || is_split_letter(last) && c.is_numeric()
        };
        if last.is_some_and(is_change) {
            out.push(' ');
        }
        out.push(c);
        if !is_combining(c) {
            last = Some(c);
        }
    }
    out
}

/// A letter that is split from a digit next to it. `3º` stays whole.
fn is_split_letter(c: char) -> bool {
    c.is_alphabetic() && !c.is_numeric() && !matches!(c, 'º' | 'ª')
}

/// What stands for a hyphen between these texts.
fn form(hyphens: Hyphens, before: &str, after: impl Iterator<Item = char>) -> Option<char> {
    match hyphens {
        Hyphens::Kept => Some(HYPHEN),
        Hyphens::Spaces => Some(' '),
        Hyphens::Removed => is_split_without_hyphen(before, after).then_some(' '),
    }
}

/// Whether the text would be split where a hyphen was, if it had been typed
/// without it: `HWY-1` and `2-kerros`, as `HWY1` and `2kerros` are. The same rule
/// as in [`split`](crate::split::split).
fn is_split_without_hyphen(before: &str, after: impl Iterator<Item = char>) -> bool {
    let before = before.chars().rev().find(|&c| !is_combining(c));
    // Marks that are gone too: `843-B-piso` is `843bpiso`.
    let mut after = after
        .filter(|&c| !is_combining(c) && !matches!(c, APOSTROPHE | ELISION | AFFIX_JOIN | HYPHEN))
        .peekable();
    let Some(before) = before else {
        return false;
    };
    if is_split_letter(before) {
        return after.peek().is_some_and(|c| c.is_numeric());
    }
    before.is_numeric() && after.peek().is_some_and(|&c| is_split_letter(c))
}

/// Gives each hyphen of a transliterated text this form, except where both
/// sides have a digit (`5-7-1`), and next to a space.
fn with_hyphens(latin: &str, hyphens: Hyphens) -> String {
    let is_part = |c: &char| !c.is_whitespace() && !matches!(*c, HYPHEN | FIXED_HYPHEN | SLASH);
    let mut out = String::with_capacity(latin.len());
    for (at, c) in latin.char_indices() {
        if c != HYPHEN {
            out.push(c);
            continue;
        }
        let (before, after) = (&latin[..at], &latin[at + 1..]);
        let has_digit = [
            before
                .chars()
                .rev()
                .take_while(is_part)
                .any(char::is_numeric),
            after.chars().take_while(is_part).any(char::is_numeric),
        ];
        let touches = before.chars().next_back().is_some_and(|c| is_part(&c))
            && after.chars().next().is_some_and(|c| is_part(&c));
        if touches && has_digit != [true, true] {
            out.extend(form(hyphens, &out, after.chars()));
        } else {
            out.push(HYPHEN);
        }
    }
    out
}

/// Whether `text` has two initials or more next to each other.
fn has_initials(text: &str) -> bool {
    text.contains(PERIOD)
        && text.char_indices().any(|(at, c)| {
            let is_start = at == 0 || text[..at].ends_with(' ');
            is_start
                && !c.is_whitespace()
                && initials(&text[at..]).is_some_and(|(letters, _)| letters.len() > 1)
        })
}

/// The initials at the start of `text`, with their marks, and the length of
/// all of them: single letters with a period after each, and any spaces
/// between them. The last needs no period if nothing divides it from the
/// period before it (`a.b`).
fn initials(text: &str) -> Option<(Vec<&str>, usize)> {
    let mut letters = Vec::new();
    let mut done = 0;
    let mut touches = false;
    loop {
        let rest = &text[done..];
        let start = rest.len() - rest.trim_start().len();
        touches &= start == 0;
        let rest = &rest[start..];
        let Some(letter) = rest.chars().next().filter(|c| c.is_alphabetic()) else {
            break;
        };
        let marks = rest[letter.len_utf8()..].chars();
        let marks: usize = marks
            .take_while(|&c| is_combining(c))
            .map(char::len_utf8)
            .sum();
        let len = letter.len_utf8() + marks;
        let after = rest[len..].chars().next();
        if after == Some(PERIOD) {
            letters.push(&rest[..len]);
            done += start + len + PERIOD.len_utf8();
            touches = true;
        } else {
            if touches && after.is_none_or(char::is_whitespace) {
                letters.push(&rest[..len]);
                done += len;
            }
            break;
        }
    }
    (!letters.is_empty()).then_some((letters, done))
}

/// `text`, with single spaces, without the period after each initial that has a
/// space or nothing on both sides: `a` for `a.`, but `a.b.` stays. To compare
/// texts, not to write them.
pub(crate) fn without_initial_periods(text: &str) -> Cow<'_, str> {
    if !text.contains(PERIOD) {
        return Cow::Borrowed(text);
    }
    let is_letter = |word: &&str| word.chars().filter(|&c| !is_combining(c)).count() == 1;
    let words = text
        .split(' ')
        .map(|word| word.strip_suffix(PERIOD).filter(is_letter).unwrap_or(word));
    Cow::Owned(words.collect::<Vec<_>>().join(" "))
}

/// A text in some [`Shape`], as it is written.
pub(crate) fn plain_hyphens(text: &str) -> String {
    text.replace([FIXED_HYPHEN, UNSPACED_HYPHEN], "-")
        .replace(SPLIT_HYPHEN, " ")
}

/// A text in some [`Shape`], to be transliterated. A fixed hyphen stays one, for
/// [`Shape::of_latin`] to tell it from those that are added.
pub(crate) fn before_latin(text: &str) -> String {
    text.replace([UNSPACED_HYPHEN, SPLIT_HYPHEN], "-")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shapes_in(text: &str, shapes: Shapes) -> Vec<String> {
        let all = Shape::all(text, shapes).into_iter();
        let apply = |shape: Shape| {
            let text = plain_hyphens(&shape.apply(text));
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        all.map(apply).collect()
    }

    fn shapes(text: &str) -> Vec<String> {
        shapes_in(text, Shapes::All)
    }

    #[test]
    fn as_typed_then_the_loosest_then_the_other_loose_ones() {
        assert_eq!(shapes("main"), ["main"]);
        assert_eq!(shapes("a-b"), ["a-b", "a b", "ab"]);
        assert_eq!(shapes("o'x 3/25"), ["o'x 3/25", "ox 3 25"]);
        assert_eq!(
            shapes("o'x a-b 3/25 12 \u{2013} 14 a. b."),
            [
                "o'x a-b 3/25 12-14 ab",
                "ox a b 3 25 12 14 a b",
                "ox a b 3 25 12-14 a b",
                "ox a b 3 25 12 14 ab",
                "ox a b 3 25 12-14 ab",
                "ox ab 3 25 12 14 a b",
                "ox ab 3 25 12-14 a b",
                "ox ab 3 25 12 14 ab",
                "ox ab 3 25 12-14 ab",
            ]
        );
    }

    #[test]
    fn two_readings_share_the_shapes() {
        for text in ["main", "o'x a-b", "a. b."] {
            let mut both = shapes_in(text, Shapes::Typed);
            both.extend(shapes_in(text, Shapes::Loose));
            both.dedup();
            assert_eq!(both, shapes(text));
        }
    }

    #[test]
    fn initials_and_periods() {
        assert_eq!(shapes("a.b. smith"), ["ab smith", "a b smith", "ab smith"]);
        assert_eq!(shapes("a. b. smith")[..2], ["ab smith", "a b smith"]);
        assert_eq!(shapes("a.b smith")[..2], ["ab smith", "a b smith"]);
        // One initial, a number, and a letter that has no period.
        assert_eq!(shapes("john f. smith 3.5"), ["john f smith 3.5"]);
        assert_eq!(shapes("a. b smith"), ["a b smith"]);
    }

    #[test]
    fn periods_of_single_initials_are_not_compared() {
        for (text, expected) in [
            ("a.", "a"),
            ("a. b. smith", "a b smith"),
            ("e\u{323}.", "e\u{323}"),
            ("a.b.", "a.b."),
            ("st. 3.5", "st. 3.5"),
            (".", "."),
        ] {
            assert_eq!(without_initial_periods(text), expected);
        }
    }

    #[test]
    fn a_removed_hyphen_leaves_a_space_where_the_text_would_be_split() {
        for (text, removed) in [
            ("hwy-1", "hwy 1"),
            ("4-b", "4 b"),
            ("4-b main", "4 b main"),
            ("a-b", "ab"),
            ("2-kerros", "2 kerros"),
            ("843-b-piso", "843 bpiso"),
            ("4-b-5", "4 b 5"),
        ] {
            assert_eq!(shapes(text).last().map(String::as_str), Some(removed));
        }
    }

    #[test]
    fn hyphens_of_transliteration_are_as_loose_as_the_shape() {
        let forms = |text: &str, shapes| -> Vec<Vec<String>> {
            let all = Shape::all(text, shapes).into_iter();
            all.map(|shape| shape.of_latin("jongno-gu 209-1 5-7-1"))
                .collect()
        };
        let [kept, spaces, removed] = [
            "jongno-gu 209-1 5-7-1",
            "jongno gu 209-1 5-7-1",
            "jongnogu 209-1 5-7-1",
        ]
        .map(str::to_owned);
        let all = vec![kept.clone(), spaces.clone(), removed.clone()];
        assert_eq!(forms("x", Shapes::All), [all]);
        assert_eq!(forms("x", Shapes::Typed), [[kept.clone()]]);
        let loose = vec![spaces.clone(), removed.clone()];
        assert_eq!(forms("x", Shapes::Loose)[0], loose);
        assert_eq!(forms("o'x", Shapes::All), [vec![kept.clone()], loose]);
        assert_eq!(forms("a-b", Shapes::All), [[kept], [spaces], [removed]]);
    }
}
