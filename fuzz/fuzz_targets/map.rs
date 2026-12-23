//! What must hold for the map of any normalized text.

use addrs_core::Normalized;
use addrs_core::normalize::is_ignored;

/// The map covers `text` in order, on its grapheme cluster `boundaries`,
/// except for invisible characters.
pub fn check_map(text: &str, boundaries: &[usize], normalized: &Normalized) {
    let (mut start, mut char, mut byte) = (None, 0, 0);
    for (at, c) in normalized.text().char_indices() {
        let stored = normalized.stored_range(at..at + c.len_utf8());
        let stored = stored.expect("every character is mapped");
        // Either the same range as the character before, or the next one.
        if start != Some(stored.bytes.start) {
            let gap = text.get(byte..stored.bytes.start).expect("is in order");
            assert!(gap.chars().all(is_ignored));
            assert_eq!(stored.chars.start, char + gap.chars().count());
            let part = text.get(stored.bytes.clone()).expect("is in the text");
            assert_eq!(part.chars().count(), stored.chars.len());
            assert!(boundaries.binary_search(&stored.bytes.end).is_ok());
            assert!(stored.bytes.start < stored.bytes.end);
            start = Some(stored.bytes.start);
        } else {
            assert_eq!((stored.chars.end, stored.bytes.end), (char, byte));
        }
        (char, byte) = (stored.chars.end, stored.bytes.end);
    }
    let rest = text.get(byte..).expect("is in the text");
    assert!(rest.chars().all(is_ignored));
}
