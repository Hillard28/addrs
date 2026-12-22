//! Normalization on any string: no panic, normalizing twice changes nothing,
//! and the map covers the stored string in order, on grapheme cluster
//! boundaries.

#![no_main]

use addrs_core::{Normalized, normalize, normalize_tokens, tokenize};
use icu_segmenter::GraphemeClusterSegmenter;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let boundaries: Vec<usize> = GraphemeClusterSegmenter::new().segment_str(text).collect();
    let normalized = normalize(text);
    check_map(text, &boundaries, &normalized);
    assert_eq!(normalize(normalized.text()).text(), normalized.text());

    let tokens = tokenize(text);
    let by_token = normalize_tokens(text, &tokens);
    check_map(text, &boundaries, by_token.normalized());
    for (index, token) in tokens.iter().enumerate() {
        let range = by_token.range(index).expect("every token has a range");
        let stored = by_token.normalized().stored_range(range);
        let stored = stored.expect("no token is empty");
        assert_eq!(stored.chars, token.chars);
        assert_eq!(stored.bytes, token.bytes);
    }
});

fn check_map(text: &str, boundaries: &[usize], normalized: &Normalized) {
    let (mut start, mut char, mut byte) = (0, 0, 0);
    for (at, c) in normalized.text().char_indices() {
        let stored = normalized.stored_range(at..at + c.len_utf8());
        let stored = stored.expect("every character is mapped");
        // Either the same range as the character before, or the next one.
        if stored.bytes.start != start || byte == 0 {
            assert_eq!(stored.bytes.start, byte);
            assert_eq!(stored.chars.start, char);
            let part = text.get(stored.bytes.clone()).expect("is in the text");
            assert_eq!(part.chars().count(), stored.chars.len());
            assert!(boundaries.binary_search(&stored.bytes.end).is_ok());
            assert!(stored.bytes.start < stored.bytes.end);
            start = stored.bytes.start;
        } else {
            assert_eq!((stored.chars.end, stored.bytes.end), (char, byte));
        }
        (char, byte) = (stored.chars.end, stored.bytes.end);
    }
    assert_eq!(byte, text.len());
}
