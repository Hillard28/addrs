//! Normalization on any string: no panic, normalizing twice changes nothing,
//! and the map covers the stored string in order, on grapheme cluster
//! boundaries, except for the characters normalization drops.

#![no_main]

mod map;

use addrs_core::normalize::is_ignored;
use addrs_core::{normalize, normalize_tokens, tokenize};
use icu_segmenter::GraphemeClusterSegmenter;
use libfuzzer_sys::fuzz_target;
use map::check_map;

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
        // The token without the dropped characters at its ends.
        let visible = token.text(text).expect("is in the text");
        let visible = visible.trim_matches(is_ignored);
        match stored {
            Some(stored) => assert_eq!(text.get(stored.bytes), Some(visible)),
            None => assert!(visible.is_empty()),
        }
    }
});
