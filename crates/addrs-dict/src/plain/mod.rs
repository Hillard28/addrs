//! The keys for phrases typed without their accents or in plain ASCII
//! (`docs/spec/dictionaries.md`, "Plain forms").

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use addrs_core::Normalized;

use crate::dictionary::Entry;
use crate::read::match_form;

/// A key with fewer letters is not added.
const MIN_LETTERS: usize = 3;
/// A key with fewer letters may always be ordinary text too.
const MIN_LETTERS_OF_A_WORD: usize = 4;

/// The phrases that the dictionaries of one directory have as they are
/// written: the match form of each, without a last period, with those of the
/// canonical forms it stands for.
///
/// The last period does not count, because the text `Ost.` is looked up both
/// as `ost` and as `ost.`.
#[derive(Default)]
pub(crate) struct Written {
    canonical_forms: BTreeMap<String, BTreeSet<String>>,
}

impl Written {
    /// Adds a phrase of an entry. Both are match forms.
    pub(crate) fn add(&mut self, phrase: &str, canonical: &str) {
        let forms = self.canonical_forms.entry(without_period(phrase).into());
        forms.or_default().insert(canonical.to_owned());
    }

    /// The keys that an entry gets for the plain forms of its phrases, each
    /// with whether the text may also be meant literally. `directory` is the
    /// one the entry is in.
    ///
    /// All phrases of the directory must have been [added](Self::add) before.
    pub(crate) fn plain_keys(&self, entry: &Entry, directory: &str) -> BTreeMap<String, bool> {
        let canonical = match_form(&entry.canonical);
        let own: BTreeSet<String> = entry.phrases().map(match_form).collect();
        let mut keys = BTreeMap::new();
        for phrase in entry.phrases() {
            let is_literal = entry.also_literal.iter().any(|literal| literal == phrase);
            for form in plain_forms(phrase, directory) {
                if own.contains(&form) {
                    continue;
                }
                let also_literal = match self.canonical_forms.get(without_period(&form)) {
                    // What is written wins, unless both mean the same.
                    Some(written) if !written.contains(&canonical) => continue,
                    Some(_) => is_literal,
                    None => match form.chars().filter(|c| c.is_alphabetic()).count() {
                        ..MIN_LETTERS => continue,
                        letters => is_literal || letters < MIN_LETTERS_OF_A_WORD,
                    },
                };
                *keys.entry(form).or_default() |= also_literal;
            }
        }
        keys
    }
}

/// The match forms of the accent-free form of `phrase`, of its plain-ASCII
/// form, and of the one `language` has of its own.
fn plain_forms(phrase: &str, language: &str) -> BTreeSet<String> {
    let text = Normalized::visible(phrase);
    [
        Some(text.accent_free()),
        Some(text.ascii()),
        text.ascii_in(language),
    ]
    .into_iter()
    .flatten()
    .map(|form| match_form(form.text()))
    .collect()
}

fn without_period(form: &str) -> &str {
    form.strip_suffix('.').unwrap_or(form)
}
