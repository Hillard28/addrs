//! Address labels, tokenizer and Unicode normalization for addrs

#![forbid(unsafe_code)]

pub mod labels;
pub mod normalize;
pub mod tokenize;

pub use labels::{LABEL_SET, Label, UnknownLabel};
pub use normalize::{Normalized, NormalizedTokens, StoredRange, normalize, normalize_tokens};
pub use tokenize::{Token, TokenKind, tokenize};
