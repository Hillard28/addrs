//! Which abbreviations can stand for an elision: `S.` for `sant'`.
//!
//! An elision is only written before a vowel, so an abbreviation of one is read
//! as it only there: `S. Antonio` is also "Sant'Antonio", but `S. Giovanni` is
//! not "Sant'Giovanni". Before a `j` too: people write `Sant'Jacopo`.

use addrs_core::normalize;
use addrs_core::normalize::{is_ignored, is_typed_apostrophe};
use addrs_core::tokenize::is_line_break;
use addrs_dict::{Category, Lookup, Reading};

use crate::clean::is_period;
use crate::parts::is_combining;

/// Whether a phrase has this reading before the text `after`. That is always so,
/// except for an abbreviation of an elision.
pub(crate) fn is_read<D: AsRef<[u8]>, const N: usize>(
    lookups: [&Lookup<D>; N],
    reading: &Reading<'_>,
    after: &str,
) -> bool {
    reading.is_canonical || !is_elision(lookups, reading.canonical) || is_elided_before(after)
}

/// Whether `canonical` is in the `elisions` of the language.
fn is_elision<D: AsRef<[u8]>, const N: usize>(lookups: [&Lookup<D>; N], canonical: &str) -> bool {
    canonical.ends_with(is_typed_apostrophe) && {
        let normalized = normalize(canonical);
        lookups
            .iter()
            .flat_map(|lookup| lookup.get(normalized.text()))
            .any(|reading| reading.category == Category::Elisions && reading.is_canonical)
    }
}

/// Whether `after` goes on with a word of two letters or more that starts with a
/// vowel or a `j`. Only a period, an apostrophe and spaces can be before it.
fn is_elided_before(after: &str) -> bool {
    let word = after.trim_start_matches(|c: char| {
        is_period(c)
            || is_typed_apostrophe(c)
            || is_ignored(c)
            || (c.is_whitespace() && !is_line_break(c))
    });
    let mut letters = word.chars().filter(|&c| !is_ignored(c) && !is_combining(c));
    let (Some(first), Some(second)) = (letters.next(), letters.next()) else {
        return false;
    };
    let first = normalize(first.encode_utf8(&mut [0; 4])).accent_free();
    second.is_alphabetic() && first.text().starts_with(['a', 'e', 'i', 'o', 'u', 'j'])
}

#[cfg(test)]
mod tests {
    use super::is_elided_before;

    #[test]
    fn before_a_vowel_or_a_j() {
        for after in [
            "Antonio",
            ". Antonio",
            "' Antonio",
            ".\u{A0}Antonio",
            " ÀNGELO",
            " A\u{300}ngelo",
            "\u{AD}\u{200B} Elia",
            " Ｅlia",
            " Jacopo",
        ] {
            assert!(is_elided_before(after), "{after:?}");
        }
        for after in [
            "",
            ". ",
            " Giovanni",
            " - Edificio A",
            "; Empoli",
            " (Empoli)",
            ", Empoli",
            "\nEmpoli",
            ".\r\nEmpoli",
            "\u{2028}Empoli",
            // One letter: an initial, or part of an abbreviation.
            " E. Rossi",
            ".a.s.",
            " A",
            " A4",
            " 'A 5",
        ] {
            assert!(!is_elided_before(after), "{after:?}");
        }
    }
}
