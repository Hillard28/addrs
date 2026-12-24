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
//! 2. **Combinations.** One choice for each phrase, with the rest of the text
//!    as it is. A replaced phrase gets a space next to a word or a number that
//!    touches it (`St.Louis` gives `saint louis`), and so do two numbers
//!    (`12½`), but not next to a script without spaces (`中山路12号`).
//! 3. **Forms.** Each combination as it is, in the ASCII spelling of the
//!    language, in plain ASCII and without accents. If it is in another
//!    script, the same for its transliteration, with the marks that
//!    transliteration adds (`ploshchadʹ`) and without them.
//!
//! Every variant is lowercase and in NFC, with single spaces and none at the
//! ends. `İ` becomes `i` in every language.

#![forbid(unsafe_code)]

mod combinations;
mod forms;
mod parts;

use std::collections::{BTreeMap, HashSet};

use addrs_core::{NormalizedTokens, Token, normalize_tokens, tokenize};
use addrs_dict::{ALL, Lookup};

use combinations::Combinations;
use forms::Place;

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
    /// In rare cases, what was left out would only have repeated variants that
    /// are there.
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
    /// the text as written last. All forms of a combination come together, and
    /// several languages take turns.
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
        let text = (address, tokens.as_slice(), &normalized);

        let mut without_dictionary = Vec::new();
        let mut languages: Vec<(Place<'_>, Combinations)> = Vec::new();
        for &tag in options.languages {
            let place = Place::new(Some(tag), options.country);
            let lookup = place.dictionary().and_then(|dir| self.languages.get(dir));
            if lookup.is_none() {
                without_dictionary.push(tag.to_owned());
            }
            languages.push((place, self.combinations(lookup, text)));
        }
        if languages.is_empty() {
            let place = Place::new(None, options.country);
            languages.push((place, self.combinations(None, text)));
        }

        let mut variants = Variants::new(options.limit);
        // Every combination but an empty one gives a variant. They are nearly
        // always different, but this has to end even if they are not.
        for _ in 0..options.limit.max(1) {
            let mut is_done = true;
            for (place, combinations) in &mut languages {
                if let Some(text) = combinations.next() {
                    is_done = false;
                    place.each_form(&text, |form| variants.add(form));
                }
                if variants.is_truncated {
                    break;
                }
            }
            if is_done || variants.is_truncated {
                break;
            }
        }
        let is_truncated =
            variants.is_truncated || languages.iter_mut().any(|(_, rest)| rest.next().is_some());
        Expansions {
            variants: variants.list,
            is_truncated,
            without_dictionary,
        }
    }

    fn combinations(
        &self,
        language: Option<&Lookup<D>>,
        (address, tokens, normalized): (&str, &[Token], &NormalizedTokens),
    ) -> Combinations {
        Combinations::new(match language {
            Some(language) => parts::parts([language, &self.all], address, tokens, normalized),
            None => parts::parts([&self.all], address, tokens, normalized),
        })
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
