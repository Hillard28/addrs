//! The tokenizer on any string: no panic, and tokens that are in order,
//! cover the whole string and sit on grapheme cluster boundaries.

#![no_main]

use addrs_core::tokenize;
use icu_segmenter::GraphemeClusterSegmenter;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let boundaries: Vec<usize> = GraphemeClusterSegmenter::new().segment_str(text).collect();
    let (mut char, mut byte) = (0, 0);
    for token in tokenize(text) {
        assert_eq!(token.chars.start, char);
        assert_eq!(token.bytes.start, byte);
        assert!(token.bytes.start < token.bytes.end);
        assert!(boundaries.binary_search(&token.bytes.end).is_ok());
        let part = token.text(text).expect("range is in the text");
        assert_eq!(part.chars().count(), token.chars.len());
        (char, byte) = (token.chars.end, token.bytes.end);
    }
    assert_eq!(byte, text.len());
});
