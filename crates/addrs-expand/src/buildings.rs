//! Russian and Ukrainian letters that stand for a building: `15с2` is building
//! ("строение") 2 of number 15, and `5к1` is block ("корпус") 1 of number 5.

use addrs_core::normalize;
use addrs_core::normalize::is_ignored;
use addrs_core::tokenize::is_line_break;
use addrs_dict::{Category, Reading};

use crate::clean::is_period;

/// The letters, in both scripts.
const LETTERS: [&str; 4] = ["с", "к", "s", "k"];

/// Those that only stand for a building before a number.
const BEFORE_NUMBERS: [&str; 2] = ["с", "s"];

/// Whether `letter`, joined to the numbers on both sides, can stand for a building
/// in `language`: `15с2`.
///
/// In other languages, such a letter is nearly always part of a code: `W0V5`.
pub(crate) fn is_letter(language: &str, letter: &str) -> bool {
    matches!(language, "ru" | "uk") && is_one_of(&LETTERS, letter)
}

/// Whether the phrase `typed` has this reading before the text `after`. That is
/// always so, except for a `с` that stands for a building: `15 с 2`, but not
/// `с. Кошки`, which is a village.
pub(crate) fn is_read(reading: &Reading<'_>, typed: &str, after: &str) -> bool {
    reading.category != Category::BuildingTypes
        || !is_one_of(&BEFORE_NUMBERS, typed.trim_end_matches(is_period))
        || is_before_number(after)
}

fn is_one_of(letters: &[&str], typed: &str) -> bool {
    // No match form of a single letter is longer than this, so most text is not
    // normalized.
    typed.len() <= 4 && letters.contains(&normalize(typed).text())
}

/// Whether `after` goes on with a number. Only a period and spaces can be before it.
fn is_before_number(after: &str) -> bool {
    after
        .trim_start_matches(|c: char| {
            is_period(c) || is_ignored(c) || (c.is_whitespace() && !is_line_break(c))
        })
        .starts_with(char::is_numeric)
}

#[cfg(test)]
mod tests {
    use super::{is_before_number, is_letter};

    #[test]
    fn letters_of_buildings() {
        for letter in ["с", "С", "к", "К", "s", "S", "k", "K"] {
            assert!(is_letter("ru", letter), "{letter}");
            assert!(is_letter("uk", letter), "{letter}");
            assert!(!is_letter("en", letter), "{letter}");
        }
        for text in ["", "а", "д", "c", "сс", "стр"] {
            assert!(!is_letter("ru", text), "{text}");
        }
    }

    #[test]
    fn before_a_number() {
        for after in ["2", " 2", ". 2", ".2", ".\u{A0}2", " ２"] {
            assert!(is_before_number(after), "{after:?}");
        }
        for after in ["", ".", " Кошки", ". Кошки", ", 2", "\n2", " №2"] {
            assert!(!is_before_number(after), "{after:?}");
        }
    }
}
