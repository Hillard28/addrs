//! Address expansion and numbers written as words for addrs
//!
//! [`Expander::expand`] turns an address into the set of its normalized
//! variants, so that two ways to write one address have a variant in common:
//! `12 Main St.` and `12 MAIN STREET` both give `12 main street`.
//!
//! # Steps
//!
//! For each language:
//!
//! 1. **Phrases.** The dictionaries of the language and those for every
//!    language are searched together
//!    ([`find_phrases`](addrs_dict::find_phrases)). Each phrase has one or
//!    more choices: the canonical form of each of its readings, and the text
//!    as written if it may also be ordinary text (`also_literal`), or if it
//!    was only found by reading initials without their periods (`J.R.`).
//!    In the tokens that no phrase covers, prefixes, suffixes, elisions and
//!    number signs are found inside the token
//!    ([`find_inside`](addrs_dict::find_inside)): `Hauptstr.` gives
//!    `hauptstrasse`, and `#2f` gives `number 2f`.
//!
//!    An abbreviation of an elision is read as it only before a word that starts
//!    with a vowel or a `j`: `S. Antonio` gives `sant antonio` too, but
//!    `S. Giovanni` does not give `sant giovanni`. Inside a token it is the same:
//!    `S'Antonio` gives `sant antonio`. In the same way, a Russian `с` is a
//!    building (`строение`) only before a number: `15 с 2`, but not `с. Кошки`.
//!
//!    Numbers written as words are found too, in the languages that have rules
//!    for them (`docs/spec/number-words.md`): `Twenty-Third` gives `23rd`, or the
//!    words as written. Digits never become words.
//!
//!    Roman numerals up to 39 are found in every language except Chinese: `Via XX
//!    Settembre` gives `via 20 settembre`. A single `I`, `V` or `X` is one only in
//!    French, Spanish, Portuguese, Italian and Catalan, after a name (`Umberto I`) or
//!    before an Italian month.
//!
//!    In Japanese, the words of a block number are found (`5丁目7番1号`), and the
//!    kanji numerals in it. Step 5 has their forms.
//! 2. **Punctuation** is dropped, and leaves a space: `(rear)` gives `rear`.
//!    What stays: `&`, `+`, `@`, `#` and `%`, periods inside numbers, and the
//!    marks of the next step. `°` after a letter or a digit is written `º`.
//! 3. **Letters with digits** give a second reading of the address, where they
//!    are apart: `PH1` is read as `PH 1` too, and gives `penthouse 1`. An
//!    ordinal of the language (`25th`) stays whole. An ending that can also be the
//!    letter of a house depends on what is around it: `123 12e Avenue` has an
//!    ordinal, and `Dorpsstraat 12e` has not. What follows a `º` is apart from it
//!    (`3ºB` gives `3º b`). Prefixes and separable
//!    suffixes are apart from the rest of their token there too, or joined to
//!    it as a hyphen is (`haupt strasse`, `hauptstrasse`); an inseparable suffix
//!    stays joined (`hamburg`). The rest is never looked up, except what follows
//!    a number sign (`#PH` gives `number penthouse`), and in Russian and
//!    Ukrainian the letter of a building between two numbers: `15с2` gives
//!    `15 строение 2`, and `23Ак1` gives `23 а корпус 1`.
//! 4. **Combinations.** One choice for each phrase, with the rest of the text
//!    as it is. A replaced phrase gets a space next to a word or a number that
//!    touches it (`St.Louis` gives `saint louis`), and so do two numbers
//!    (`12½`), but not next to a script without spaces (`中山路12号`).
//! 5. **Marks.** The first combination is given with its marks as they were
//!    typed. After that, all marks are loose, in every combination: letters and
//!    digits are apart, apostrophes are gone (`oconnell`), an ordinal has no
//!    ending (`23` for `23rd`), a slash between numbers is a space (`3 25`), and
//!    the words of a Japanese block number are hyphens (`5-7-1`).
//!    Three kinds of marks have two loose forms
//!    each, one for the whole address: hyphens (`champs elysees`,
//!    `champselysees`), initials (`a b`, `ab`), and a hyphen with spaces around
//!    it between numbers (`12-14`, `12 14`). Two ways to write an address meet
//!    in the loose forms. Mixtures of typed and loose marks are left out.
//!
//!    A hyphen stays where both sides have a digit (`12-14`), and where it is a
//!    minus (`level -1`). A fraction right after a number stays too (`12 1/2`).
//! 6. **Letters.** Each of these texts as it is, in the ASCII spelling of the
//!    language, in plain ASCII and without accents. Arabic and Hebrew, which are
//!    not transliterated, are also given in plain letters: without vowel points,
//!    and with one letter for those that people write in more than one way
//!    (`مستشفى القاهرة` gives `مستشفي القاهره`). If it is in another
//!    script, the same for its transliteration, with the marks that
//!    transliteration adds (`ploshchadʹ`) and without them.
//!
//! Every variant is lowercase and in NFC, with single spaces and none at the
//! ends. `İ` becomes `i` in every language, and `I` becomes `ı` in Turkish and
//! Azerbaijani. An address of nothing but punctuation has no variants.

#![forbid(unsafe_code)]

mod blocks;
mod buildings;
mod clean;
mod combinations;
mod cuts;
mod elisions;
mod forms;
mod marks;
mod numbers;
mod parts;
mod split;

use std::collections::{BTreeMap, HashSet};

use addrs_core::{normalize_tokens, tokenize};
use addrs_dict::{ALL, Lookup};

use combinations::Combinations;
use forms::Place;
use marks::Shapes;
use parts::Source;

/// The limit on the number of variants that [`Options::default`] has.
pub const DEFAULT_LIMIT: usize = 100;

/// What [`Expander::expand`] is told about an address.
#[derive(Debug, Clone, Copy)]
pub struct Options<'a> {
    /// The languages the address may be in, as BCP 47 tags. Each is expanded
    /// by itself, and the variants of all are put together. With none, only
    /// the dictionaries for every language are used.
    ///
    /// The primary subtag, in any capitals, picks the dictionaries: `pt-BR`
    /// uses those of `pt`. Norwegian, whether `no` or `nn`, uses those of
    /// `nb`.
    pub languages: &'a [&'a str],
    /// The country the address is in, as an ISO 3166-1 alpha-2 code, if it is
    /// known. The region of a language tag (`en-RU`) stands in for a country
    /// that is not given.
    pub country: Option<&'a str>,
    /// The most variants to give, for all languages together.
    pub limit: usize,
}

impl Default for Options<'_> {
    fn default() -> Self {
        Self {
            languages: &[],
            country: None,
            limit: DEFAULT_LIMIT,
        }
    }
}

/// How many rounds of combinations may give no new variant, all together, before
/// [`Expander::expand`] stops. A text that gets there has two choices that give
/// the same text: make them one, and leave this number as it is.
const MAX_ROUNDS_WITHOUT_NEW: usize = 1_000;

/// The variants of an address. Made by [`Expander::expand`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expansions {
    variants: Vec<String>,
    is_truncated: bool,
    without_dictionary: Vec<String>,
}

impl Expansions {
    /// The variants, each once. Compare them as a set. Their order only says
    /// which ones a lower limit would keep: it would keep the first ones.
    pub fn variants(&self) -> &[String] {
        &self.variants
    }

    pub fn into_variants(self) -> Vec<String> {
        self.variants
    }

    /// Whether variants were left out because of the [limit](Options::limit).
    ///
    /// Forms that are never given, such as mixtures of typed and loose marks,
    /// do not count, and neither do combinations that would only have repeated
    /// variants that are there. So there are as many variants as the limit
    /// allows whenever this is set.
    ///
    /// One exception is there so that expansion ends on any text: it also stops
    /// after 1,000 rounds of combinations that gave nothing new, and sets this. No
    /// text is known that gets there.
    pub fn is_truncated(&self) -> bool {
        self.is_truncated
    }

    /// The [languages](Options::languages) that have no dictionary, as they
    /// were given. The address was expanded for them only with the
    /// dictionaries for every language, so abbreviations may be left as they
    /// are.
    pub fn languages_without_dictionary(&self) -> &[String] {
        &self.without_dictionary
    }
}

/// Why an [`Expander`] can't be made from some lookup files.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ExpanderError {
    /// Without it, the phrases of every language would silently be missed.
    #[error("the lookup file for every language (`all`) is missing")]
    NoAll,
    #[error("there are two lookup files for `{0}`")]
    Duplicate(String),
}

/// Expands addresses with a set of dictionaries. It never changes, so threads
/// can share one.
#[derive(Debug)]
pub struct Expander<D> {
    all: Lookup<D>,
    /// By language.
    languages: BTreeMap<String, Lookup<D>>,
}

impl<D: AsRef<[u8]>> Expander<D> {
    /// Takes the lookup file for every language ([`ALL`]), and one for each
    /// language to expand.
    pub fn new(lookups: impl IntoIterator<Item = Lookup<D>>) -> Result<Self, ExpanderError> {
        let mut languages = BTreeMap::new();
        for lookup in lookups {
            let language = lookup.header().language.clone();
            if languages.contains_key(&language) {
                return Err(ExpanderError::Duplicate(language));
            }
            languages.insert(language, lookup);
        }
        let all = languages.remove(ALL).ok_or(ExpanderError::NoAll)?;
        Ok(Self { all, languages })
    }

    /// The variants of an address.
    ///
    /// The same address and options always give the same variants in the same
    /// order.
    ///
    /// # Limit
    ///
    /// Phrases with several meanings multiply: five that can each mean two
    /// things give 32 combinations. So there is [a limit](Options::limit), and
    /// [`Expansions::is_truncated`] tells whether it left variants out. What
    /// is past it is never built.
    ///
    /// The first combination has the first choice of every phrase. Those that
    /// are one step away from it come next, then those two steps away, and so
    /// on. The choices of a phrase are in the order of the
    /// [categories](addrs_dict::Category), so street types come first, with
    /// the text as written last. All forms of a combination come together. Those
    /// of the first one start with the marks as typed, then the loosest ones, so
    /// that a low limit does not cut off where two ways to write an address meet.
    /// Several languages take turns, and so do the two readings of an address
    /// that has letters with digits.
    ///
    /// ```no_run
    /// use addrs_dict::{Checks, Lookup};
    /// use addrs_expand::{Expander, Options};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let all = Lookup::open(std::fs::read("all.fst")?, Checks::Full)?;
    /// let de = Lookup::open(std::fs::read("de.fst")?, Checks::Full)?;
    /// let expander = Expander::new([all, de])?;
    ///
    /// let options = Options {
    ///     languages: &["de"],
    ///     ..Options::default()
    /// };
    /// let expansions = expander.expand("König Str. 5", &options);
    /// assert!(expansions.variants().contains(&"koenig strasse 5".to_owned()));
    /// assert!(!expansions.is_truncated());
    /// # Ok(())
    /// # }
    /// ```
    pub fn expand(&self, address: &str, options: &Options<'_>) -> Expansions {
        let tokens = tokenize(address);
        let normalized = normalize_tokens(address, &tokens);
        let source = Source {
            address,
            tokens: &tokens,
            normalized: &normalized,
        };

        let mut without_dictionary = Vec::new();
        let mut places = Vec::new();
        for &tag in options.languages {
            let place = Place::new(Some(tag), options.country);
            let lookup = place.dictionary().and_then(|dir| self.languages.get(dir));
            if lookup.is_none() {
                without_dictionary.push(tag.to_owned());
            }
            places.push((place, lookup));
        }
        if places.is_empty() {
            places.push((Place::new(None, options.country), None));
        }
        let mut readings: Vec<(&Place<'_>, Shapes, Combinations)> = Vec::new();
        for (place, lookup) in &places {
            let parts = match lookup {
                Some(language) => parts::readings([language, &self.all], place, source),
                None => parts::readings([&self.all], place, source),
            };
            let shapes: &[Shapes] = match parts.len() {
                1 => &[Shapes::All],
                _ => &[Shapes::Typed, Shapes::Loose],
            };
            for (parts, &shapes) in parts.into_iter().zip(shapes) {
                readings.push((place, shapes, Combinations::new(parts)));
            }
        }

        let mut variants = Variants::new(options.limit);
        // At most `limit` rounds give a new variant, and few others are needed
        // to find those, but this has to end on any text.
        let mut without_new = 0;
        while !readings.is_empty() && without_new < MAX_ROUNDS_WITHOUT_NEW {
            let before = variants.list.len();
            for (place, shapes, combinations) in &mut readings {
                if let Some(text) = combinations.next() {
                    place.each_form(&text, *shapes, |form| variants.add(form));
                }
                if variants.is_truncated {
                    break;
                }
            }
            if variants.is_truncated {
                break;
            }
            readings.retain_mut(|(_, shapes, combinations)| {
                shapes.after_first().is_some_and(|rest| {
                    *shapes = rest;
                    combinations.has_next()
                })
            });
            if variants.list.len() == before {
                without_new += 1;
            }
        }
        let is_truncated = variants.is_truncated || !readings.is_empty();
        Expansions {
            variants: variants.list,
            is_truncated,
            without_dictionary,
        }
    }
}

/// Collects variants up to the limit.
struct Variants {
    list: Vec<String>,
    seen: HashSet<String>,
    limit: usize,
    is_truncated: bool,
}

impl Variants {
    fn new(limit: usize) -> Self {
        Self {
            list: Vec::new(),
            seen: HashSet::new(),
            limit,
            is_truncated: false,
        }
    }

    /// Adds a variant if it is new. Gives `false` if there is no room for it,
    /// and so for no other either.
    fn add(&mut self, variant: String) -> bool {
        if self.seen.contains(&variant) {
            return true;
        }
        if self.list.len() >= self.limit {
            self.is_truncated = true;
            return false;
        }
        self.seen.insert(variant.clone());
        self.list.push(variant);
        true
    }
}
