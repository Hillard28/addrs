//! The forms of a text: ASCII, without accents, transliterated.

use addrs_core::Normalized;
use addrs_translit::transliterate_both;
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};

const DOT_ABOVE: char = '\u{307}';

/// Where an address is from.
pub(crate) struct Place<'a> {
    /// The language tag as it was given: its region matters for
    /// transliteration.
    tag: Option<&'a str>,
    /// Its primary subtag, in lowercase.
    language: String,
    country: Option<&'a str>,
}

impl<'a> Place<'a> {
    pub(crate) fn new(tag: Option<&'a str>, country: Option<&'a str>) -> Self {
        let language = tag.unwrap_or("").split(['-', '_']).next().unwrap_or("");
        Self {
            tag,
            language: language.to_ascii_lowercase(),
            country,
        }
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

    /// Calls `add` with every form of `text`, until it gives `false`. Some
    /// may come more than once.
    pub(crate) fn each_form(&self, text: &str, mut add: impl FnMut(String) -> bool) {
        let text = finish(text);
        if text.is_empty() {
            return;
        }
        // ASCII is its own plain form, and has nothing to transliterate.
        if text.is_ascii() {
            add(text);
            return;
        }
        let latin = transliterate_both(&text, self.tag, self.country);
        if !each_plain_form(text, Some(&self.language), &mut add) {
            return;
        }
        if let Some(latin) = latin
            && each_plain_form(finish(&latin.text), None, &mut add)
            && let Some(text) = latin.without_marks
        {
            each_plain_form(finish(&text), None, &mut add);
        }
    }
}

/// Calls `add` with `text`, its ASCII form in `language`, its plain-ASCII form
/// and its accent-free form, until it gives `false`. Gives what `add` gave
/// last.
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
    let forms = [
        of_language,
        Some(visible.ascii()),
        Some(visible.accent_free()),
    ];
    add(text)
        && forms.into_iter().flatten().all(|form| {
            let form = finish(form.text());
            form.is_empty() || add(form)
        })
}

/// Text as every variant has it: lowercase, in NFC, with single spaces and
/// none at the ends.
///
/// `İ` becomes `i`, not the `i` with a second dot (U+0307) that Unicode has
/// for it: nobody types that. The match form treats them as one letter too.
pub(crate) fn finish(text: &str) -> String {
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
        is_after_i = c == 'i' || (is_after_i && crate::parts::is_combining(c));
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
