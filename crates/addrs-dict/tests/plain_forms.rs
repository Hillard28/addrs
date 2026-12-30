//! The phrases of the repository's dictionaries, typed without their accents
//! or in plain ASCII.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use addrs_core::{Normalized, normalize, normalize_tokens, tokenize};
use addrs_dict::{ALL, Category, Checks, Dictionaries, Lookup, compile, find_phrases, load};

/// A directory, a phrase and one of its plain forms.
type Exception = (&'static str, &'static str, &'static str);

/// Phrases that are not found by one of their plain forms, or not with every
/// entry they are in, by the reason.
///
/// A new accented phrase may have to be added here. Think first about writing
/// the plain form as a variant: that is how a short one gets a key.
const EXCEPTIONS: &[(&str, &[Exception])] = &[
    (
        "the plain form is written, and has another meaning",
        &[
            ("da", "nø", "no"),
            ("de", "nö", "no"),
            ("it", "contrà", "contra"),
            ("nb", "nø", "no"),
        ],
    ),
    (
        "the plain form is written, as an entry of its own with the same meaning",
        &[
            ("es", "acá", "aca"),
            ("gl", "á", "a"),
            ("gl", "ó", "o"),
            ("gsw", "gàss", "gass"),
            ("gsw", "wäj", "waj"),
            ("ja", "jō", "jo"),
            ("nb", "nær", "naer"),
            ("nb", "nærmest", "naermest"),
            ("nb", "på", "paa"),
            ("pt", "á", "a"),
            ("sv", "åt", "aat"),
        ],
    ),
    (
        "one or two letters",
        &[
            ("cy", "sŵ", "sw"),
            ("da", "på", "pa"),
            ("da", "sø", "so"),
            ("de", "oö", "oo"),
            ("et", "üf", "uf"),
            ("et", "üh", "uh"),
            ("nb", "på", "pa"),
            ("nb", "sø", "so"),
            ("pl", "mł", "ml"),
            ("sv", "på", "pa"),
            ("sv", "åt", "at"),
        ],
    ),
    (
        // Not variants either. `København Ø` gives "koebenhavn oe" already, and
        // `Oe` was only in names, as initials. `DL` is mostly a road (`DL 14`)
        // or tourism ("du lịch"), hardly ever "đại lộ".
        "two letters that mostly mean something else",
        &[("da", "ø", "oe"), ("nb", "ø", "oe"), ("vi", "đl", "dl")],
    ),
    (
        "differs from a written phrase with another meaning only in its last period",
        &[("de", "öst.", "ost.")],
    ),
];

static DICTIONARIES: LazyLock<Dictionaries> = LazyLock::new(|| {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dictionaries");
    load(&root).unwrap_or_else(|err| panic!("{err}"))
});

static LOOKUPS: LazyLock<BTreeMap<String, Lookup<Vec<u8>>>> = LazyLock::new(|| {
    let compiled = compile(&DICTIONARIES).expect("compiles");
    let lookups = compiled.lookups.into_iter();
    lookups
        .map(|file| {
            let lookup = Lookup::open(file.bytes, Checks::Full).expect("opens");
            (file.directory, lookup)
        })
        .collect()
});

/// The entries that `text` stands for as a whole, each with whether the text
/// may also be meant literally.
fn entries(directory: &str, text: &str) -> BTreeMap<(Category, String), bool> {
    let tokens = tokenize(text);
    let normalized = normalize_tokens(text, &tokens);
    find_phrases([&LOOKUPS[directory], &LOOKUPS[ALL]], &tokens, &normalized)
        .filter(|phrase| phrase.tokens() == (0..tokens.len()))
        .flat_map(|phrase| {
            let readings = phrase.readings().map(|reading| {
                let entry = (reading.category, reading.canonical.to_owned());
                (entry, reading.also_literal)
            });
            readings.collect::<Vec<_>>()
        })
        .collect()
}

/// The plain forms of a phrase that are not looked up as the phrase itself.
fn plain_forms(phrase: &str, language: &str) -> BTreeSet<String> {
    let text = Normalized::visible(phrase);
    let forms = [Some(text.accent_free()), Some(text.ascii())];
    forms
        .into_iter()
        .chain([text.ascii_in(language)])
        .flatten()
        .map(|form| form.text().to_owned())
        .filter(|form| match_form(form) != match_form(phrase))
        .collect()
}

fn match_form(phrase: &str) -> String {
    normalize(phrase).text().to_owned()
}

#[test]
fn accented_phrases_are_found_by_their_plain_forms() {
    let mut not_found = BTreeSet::new();
    let mut count = 0;
    for file in &DICTIONARIES.files {
        for entry in &file.entries {
            for phrase in entry.phrases() {
                for form in plain_forms(phrase, &file.directory) {
                    count += 1;
                    let entries = entries(&file.directory, &form);
                    if !entries.contains_key(&(file.category, entry.canonical.clone())) {
                        not_found.insert((file.directory.as_str(), phrase, form));
                    }
                }
            }
        }
    }
    assert!(count > 1_500, "only {count} plain forms");
    let listed = EXCEPTIONS.iter().flat_map(|(_, phrases)| *phrases);
    let listed: BTreeSet<_> = listed.map(|&(a, b, c)| (a, b, c.to_owned())).collect();
    let missing: Vec<_> = not_found.difference(&listed).collect();
    let stale: Vec<_> = listed.difference(&not_found).collect();
    assert!(missing.is_empty(), "not found: {missing:#?}");
    assert!(stale.is_empty(), "found, but listed: {stale:#?}");
}

/// A plain form that is also written means only what it did before. Any other
/// means what the accented phrase means. If this fails, two phrases of a
/// language, or one of `all/`, became the same without their accents: decide
/// whether that is right.
#[test]
fn plain_forms_add_no_ambiguity() {
    /// By directory and match form.
    type Meanings<'a> = BTreeMap<(&'a str, String), BTreeSet<String>>;
    let without_last_period = |form: &str| form.strip_suffix('.').unwrap_or(form).to_owned();
    // The text `c.ia` is also looked up as `cia`.
    let without_periods = |form: &str| form.replace('.', "");
    let (mut written, mut joined) = (Meanings::new(), Meanings::new());
    for file in &DICTIONARIES.files {
        for entry in &file.entries {
            for phrase in entry.phrases() {
                let form = match_form(phrase);
                for (meanings, key) in [
                    (&mut written, without_last_period(&form)),
                    (&mut joined, without_periods(&form)),
                ] {
                    let meanings = meanings.entry((&file.directory, key)).or_default();
                    meanings.insert(match_form(&entry.canonical));
                }
            }
        }
    }
    let mut added = BTreeSet::new();
    for file in &DICTIONARIES.files {
        let in_scope = |meanings: &Meanings<'_>, key: String| -> BTreeSet<String> {
            let directories = [file.directory.as_str(), ALL].into_iter();
            directories
                .filter_map(|directory| meanings.get(&(directory, key.clone())))
                .flatten()
                .cloned()
                .collect()
        };
        let found = |text: &str| -> BTreeSet<String> {
            let entries = entries(&file.directory, text).into_keys();
            entries
                .map(|(_, canonical)| match_form(&canonical))
                .collect()
        };
        for phrase in file.entries.iter().flat_map(|entry| entry.phrases()) {
            for form in plain_forms(phrase, &file.directory) {
                let key = match_form(&form);
                let mut allowed = in_scope(&written, without_last_period(&key));
                if allowed.is_empty() {
                    allowed = found(phrase);
                }
                allowed.extend(in_scope(&joined, without_periods(&key)));
                for meaning in found(&form).difference(&allowed) {
                    added.insert((&file.directory, phrase, form.clone(), meaning.clone()));
                }
            }
        }
    }
    assert!(added.is_empty(), "{added:#?}");
}

#[test]
fn accents_make_no_difference() {
    for (language, texts) in [
        ("es", &["Dirección", "Direccion", "DIRECCION"][..]),
        ("da", &["gård", "gard", "gaard", "GAARD"]),
        ("fr", &["Boîte", "Boite"]),
        ("sv", &["vägen", "vagen"]),
        ("ru", &["городской посёлок", "городской поселок"]),
    ] {
        let expected = entries(language, texts[0]);
        assert!(!expected.is_empty(), "{language}: {}", texts[0]);
        for text in texts {
            assert_eq!(entries(language, text), expected, "{language}: {text}");
        }
    }
}

/// Short words are often something else: `van Gogh`, `P.A. Hansen`.
#[test]
fn short_plain_forms() {
    let vaning = (Category::LevelTypesNumbered, "våning".to_owned());
    assert_eq!(entries("sv", "vån").get(&vaning), Some(&false));
    assert_eq!(entries("sv", "van").get(&vaning), Some(&true));
    assert!(!entries("da", "på").is_empty());
    for text in ["pa", "P.A.", "PA"] {
        assert!(entries("da", text).is_empty(), "{text}");
    }
    let east = entries("de", "Ost.").into_keys().map(|(_, c)| c);
    assert_eq!(east.collect::<Vec<_>>(), ["ost"]);
}
