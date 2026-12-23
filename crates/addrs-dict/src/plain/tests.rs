use std::fmt::Write as _;
use std::path::Path;

use addrs_core::Normalized;

use crate::lookup::{Checks, Lookup, PLAIN_FORM_VERSION};
use crate::{compile, load};

/// Every key of the lookup files of `testdata/dict/plain-forms/`, with its
/// readings.
fn fixture_keys() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/dict/plain-forms");
    let dictionaries = load(&root).unwrap_or_else(|err| panic!("{err}"));
    let mut out = String::new();
    for file in compile(&dictionaries).expect("compiles").lookups {
        writeln!(out, "# {}", file.file_name()).expect("writes");
        let lookup = Lookup::open(file.bytes, Checks::Full).expect("opens");
        for key in lookup.keys() {
            writeln!(out, "{key}").expect("writes");
            for reading in lookup.get(&key) {
                write!(out, "    {} in {}", reading.canonical, reading.category).expect("writes");
                for (is_set, name) in [
                    (reading.is_canonical, ", canonical"),
                    (reading.also_literal, ", also literal"),
                ] {
                    out.push_str(if is_set { name } else { "" });
                }
                out.push('\n');
            }
        }
    }
    out
}

#[test]
fn keys_and_readings() {
    insta::assert_snapshot!(fixture_keys());
}

/// 64-bit FNV-1a: short, and the same on every platform and Rust version.
struct Fnv(u64);

impl Fnv {
    /// Adds a text and its end, so that ("ab", "c") and ("a", "bc") differ.
    fn add(&mut self, text: &str) {
        for byte in text.bytes().chain([0xFF]) {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// A hash of all that decides which plain keys a phrase gets: the forms from
/// `addrs-core`, for every code point and for every code a language may have,
/// and what the rules make of the fixture.
fn plain_form_hash() -> u64 {
    let mut hash = Fnv(0xcbf2_9ce4_8422_2325);
    let mut buffer = [0; 4];
    for c in '\0'..=char::MAX {
        let text = Normalized::visible(c.encode_utf8(&mut buffer));
        hash.add(text.accent_free().text());
        hash.add(text.ascii().text());
    }
    // The rules that no single character shows.
    for text in ["Paral·lel", "12½", "3①", "e\u{323}\u{301}", "ё\u{301}"] {
        let text = Normalized::visible(text);
        hash.add(text.accent_free().text());
        hash.add(text.ascii().text());
    }
    // Latin letters outside ASCII, with a space after each.
    let letters: String = ('\u{C0}'..='\u{24F}')
        .chain('\u{1E00}'..='\u{1EFF}')
        .flat_map(|c| [c, ' '])
        .collect();
    let letters = Normalized::visible(&letters);
    let codes = ('a'..='z').flat_map(|a| ('a'..='z').map(move |b| format!("{a}{b}")));
    let codes: Vec<String> = codes.collect();
    let longer = codes
        .iter()
        .flat_map(|code| ('a'..='z').map(move |c| format!("{code}{c}")));
    for code in longer.chain(codes.iter().cloned()) {
        if let Some(form) = letters.ascii_in(&code) {
            hash.add(&code);
            hash.add(form.text());
        }
    }
    hash.add(&fixture_keys());
    hash.0
}

/// If this fails, some phrase gets other keys for its plain forms, or other
/// readings for them. Lookup files built before the change would miss some,
/// so raise [`PLAIN_FORM_VERSION`] and add its hash to the list. Never change
/// the hash of an existing version.
///
/// The fixture is part of the hash, so that a change of the rules shows. A
/// case added there needs a new version too: test it somewhere else, unless
/// it is for a rule that changes anyway.
#[test]
fn plain_form_changes_need_a_new_version() {
    const HASHES: &[(u32, u64)] = &[(1, 0xf4fa_57ff_5209_a976)];
    let (version, expected) = *HASHES.last().expect("has version 1");
    assert_eq!(version, PLAIN_FORM_VERSION, "add the new version's hash");
    let hash = plain_form_hash();
    assert_eq!(
        hash, expected,
        "the plain forms have changed ({hash:#018x}): raise PLAIN_FORM_VERSION"
    );
}
