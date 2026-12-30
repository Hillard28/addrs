//! The forms of a text: its marks, ASCII, without accents, in plain Arabic and
//! Hebrew letters, transliterated.

use std::borrow::Cow;

use addrs_core::Normalized;
use addrs_translit::transliterate_both;
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};

use crate::marks::{Shape, Shapes, before_latin, plain_hyphens};
use crate::numbers::Numbers;
use crate::parts::is_combining;

const DOT_ABOVE: char = '\u{307}';

/// Where an address is from.
pub(crate) struct Place<'a> {
    /// The language tag as it was given: its region matters for
    /// transliteration.
    tag: Option<&'a str>,
    /// Its primary subtag, in lowercase.
    language: String,
    country: Option<&'a str>,
    numbers: Option<&'static Numbers>,
}

impl<'a> Place<'a> {
    pub(crate) fn new(tag: Option<&'a str>, country: Option<&'a str>) -> Self {
        let language = tag.unwrap_or("").split(['-', '_']).next().unwrap_or("");
        let mut out = Self {
            tag,
            language: language.to_ascii_lowercase(),
            country,
            numbers: None,
        };
        out.numbers = out.dictionary().and_then(Numbers::of);
        out
    }

    /// The primary subtag of the language, in lowercase. Empty if there is none.
    pub(crate) fn language(&self) -> &str {
        &self.language
    }

    /// The numbers written as words in the language, if it has rules for them.
    pub(crate) fn numbers(&self) -> Option<&'static Numbers> {
        self.numbers
    }

    /// The dictionary directory of the language.
    pub(crate) fn dictionary(&self) -> Option<&str> {
        match self.language.as_str() {
            "" => None,
            // The Bokmål dictionary has Nynorsk words too.
            "no" | "nn" => Some("nb"),
            language => Some(language),
        }
    }

    /// Whether Han text is Japanese: if the language is, or if the country is Japan
    /// and the language is not another one that is written in Han.
    pub(crate) fn is_japanese(&self) -> bool {
        match self.language.as_str() {
            "ja" => true,
            "zh" | "ko" | "yue" => false,
            _ => self.is_in("JP"),
        }
    }

    /// Whether the address can have Dutch postcodes: the language is Dutch, or the
    /// country the Netherlands.
    pub(crate) fn is_dutch(&self) -> bool {
        self.language == "nl" || self.is_in("NL")
    }

    /// Whether this is the country, or the region of the tag if there is no country.
    fn is_in(&self, code: &str) -> bool {
        let region = || {
            let subtags = self.tag.unwrap_or("").split(['-', '_']).skip(1);
            subtags.into_iter().find(|subtag| subtag.len() == 2)
        };
        let country = self.country.or_else(region);
        country.is_some_and(|country| country.eq_ignore_ascii_case(code))
    }

    /// Whether `letter`, right after a number, can be a direction: `214E`.
    ///
    /// Only in English, where that is common. Elsewhere, and with other letters,
    /// it is nearly always part of the house number, or an ordinal (`3e`).
    pub(crate) fn is_direction(&self, letter: &str) -> bool {
        let letters = ["n", "e", "s", "w"];
        self.language == "en"
            && letters
                .iter()
                .any(|other| letter.eq_ignore_ascii_case(other))
    }

    /// Text as every variant has it: lowercase, in NFC, with single spaces and
    /// none at the ends.
    ///
    /// `İ` becomes `i`, not the `i` with a second dot (U+0307) that Unicode has
    /// for it: nobody types that. The match form treats them as one letter too.
    /// In Turkish and Azerbaijani, `I` becomes `ı`.
    pub(crate) fn finish(&self, text: &str) -> String {
        if matches!(self.language.as_str(), "tr" | "az") && text.contains('I') {
            finish(&with_dotless_i(text))
        } else {
            finish(text)
        }
    }

    /// Calls `add` with every form of `text`, until it gives `false`. Some
    /// may come more than once.
    ///
    /// [`Shape::all`] says in which order the forms of the marks come. Each has
    /// its own accent-free, ASCII and transliterated forms.
    pub(crate) fn each_form(
        &self,
        text: &str,
        shapes: Shapes,
        mut add: impl FnMut(String) -> bool,
    ) {
        let text = self.finish(text);
        for shape in Shape::all(&text, shapes) {
            if !self.each_letter_form(shape, &shape.apply(&text), &mut add) {
                return;
            }
        }
    }

    /// The forms of a text whose marks have this shape. Gives what `add` gave
    /// last.
    fn each_letter_form(
        &self,
        shape: Shape,
        text: &str,
        add: &mut impl FnMut(String) -> bool,
    ) -> bool {
        let typed = finish(&plain_hyphens(text));
        if typed.is_empty() {
            return true;
        }
        // ASCII is its own plain form, and has nothing to transliterate.
        if typed.is_ascii() {
            return add(typed);
        }
        if !each_plain_form(typed, Some(&self.language), add) {
            return false;
        }
        let text = finish(&before_latin(text));
        let Some(latin) = transliterate_both(&text, self.tag, self.country) else {
            return true;
        };
        [Some(latin.usual), latin.other]
            .into_iter()
            .flatten()
            .flat_map(|spelling| [Some(spelling.text), spelling.without_marks])
            .flatten()
            .flat_map(|latin| shape.of_latin(&latin))
            .all(|latin| each_plain_form(finish(&plain_hyphens(&latin)), None, add))
    }
}

/// Calls `add` with `text`, its ASCII form in `language`, its plain-ASCII form,
/// its accent-free form and, for Arabic and Hebrew, its form in plain letters,
/// until it gives `false`. Gives what `add` gave last.
///
/// The last one is made from the ASCII form, so that `Café أحمد` and `Cafe احمد`
/// have it in common.
fn each_plain_form(
    text: String,
    language: Option<&str>,
    add: &mut impl FnMut(String) -> bool,
) -> bool {
    if text.is_empty() {
        return true;
    }
    let visible = Normalized::visible(&text);
    let of_language = language.and_then(|language| visible.ascii_in(language));
    let ascii = visible.ascii();
    let plain_letters = ascii.plain_letters();
    let forms = [
        of_language,
        Some(ascii),
        Some(visible.accent_free()),
        plain_letters,
    ];
    add(text)
        && forms.into_iter().flatten().all(|form| {
            let form = finish(&without_punctuation(form.text()));
            form.is_empty() || add(form)
        })
}

/// Drops the punctuation that the ASCII form of one character can have:
/// `(a)` for `⒜`, `1.` for `⒈`.
fn without_punctuation(text: &str) -> Cow<'_, str> {
    const DROPPED: [char; 8] = ['(', ')', ',', '.', ':', ';', '!', '?'];
    if !text.contains(DROPPED) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let is_in_number = c == '.'
            && out.ends_with(char::is_numeric)
            && chars.peek().is_some_and(|c| c.is_numeric());
        out.push(if DROPPED.contains(&c) && !is_in_number {
            ' '
        } else {
            c
        });
    }
    Cow::Owned(out)
}

/// `text` with `ı` for each `I` that has no dot of its own (U+0307).
fn with_dotless_i(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for (at, c) in text.char_indices() {
        let mut marks = text[at + c.len_utf8()..]
            .chars()
            .take_while(|&c| is_combining(c));
        let is_dotless = c == 'I' && !marks.any(|mark| mark == DOT_ABOVE);
        out.push(if is_dotless { 'ı' } else { c });
    }
    out
}

/// [`Place::finish`] for text of no language.
fn finish(text: &str) -> String {
    if text.is_ascii() {
        return single_spaces(&text.to_ascii_lowercase());
    }
    let lower = text.to_lowercase();
    let decomposed = DecomposingNormalizerBorrowed::new_nfd().normalize(&lower);
    let mut out = String::with_capacity(decomposed.len());
    // Whether only marks came since the last `i`.
    let mut is_after_i = false;
    for c in decomposed.chars() {
        if is_after_i && c == DOT_ABOVE {
            continue;
        }
        is_after_i = c == 'i' || (is_after_i && is_combining(c));
        out.push(c);
    }
    single_spaces(&ComposingNormalizerBorrowed::new_nfc().normalize(&out))
}

fn single_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in text.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}
