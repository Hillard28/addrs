//! A string seen as code points, with its grapheme cluster boundaries.

use icu_segmenter::GraphemeClusterSegmenter;

/// A string indexed by code point, knowing where its extended grapheme
/// clusters (UAX #29) start and end.
#[derive(Debug, Clone)]
pub struct Text<'a> {
    raw: &'a str,
    chars: Vec<char>,
    /// Byte offset of each code point, plus the string's length at the end.
    bytes: Vec<usize>,
    /// Whether each code point offset, `0..=len`, is a grapheme boundary.
    boundary: Vec<bool>,
}

impl<'a> Text<'a> {
    pub fn new(raw: &'a str) -> Self {
        let mut chars = Vec::with_capacity(raw.len());
        let mut bytes = Vec::with_capacity(raw.len() + 1);
        for (at, c) in raw.char_indices() {
            chars.push(c);
            bytes.push(at);
        }
        bytes.push(raw.len());
        let mut boundary = vec![false; chars.len() + 1];
        for at in GraphemeClusterSegmenter::new().segment_str(raw) {
            if let Ok(i) = bytes.binary_search(&at) {
                boundary[i] = true;
            }
        }
        // UAX #29 always breaks at both ends of the text.
        boundary[0] = true;
        boundary[chars.len()] = true;
        Self {
            raw,
            chars,
            bytes,
            boundary,
        }
    }

    /// Number of code points.
    pub fn len(&self) -> usize {
        self.chars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn chars(&self) -> &[char] {
        &self.chars
    }

    /// The code point at `index`, or `None` past the end.
    pub fn char(&self, index: usize) -> Option<char> {
        self.chars.get(index).copied()
    }

    /// Whether code point offset `at` (`0..=len`) is a grapheme cluster
    /// boundary. False past the end.
    pub fn is_boundary(&self, at: usize) -> bool {
        self.boundary.get(at).copied().unwrap_or(false)
    }

    /// The text from code point `start` to `end`, or `None` if out of
    /// bounds or reversed.
    pub fn slice(&self, start: u32, end: u32) -> Option<&'a str> {
        let (s, e) = (start as usize, end as usize);
        if s > e || e > self.len() {
            return None;
        }
        self.raw.get(self.bytes[s]..self.bytes[e])
    }
}
