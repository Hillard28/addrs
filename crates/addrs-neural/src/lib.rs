//! Experimental neural address parser for addrs
//!
//! For now this crate holds the Phase 0 check of Burn (issue #3): a small
//! BiLSTM sequence tagger, synthetic toy data to train it on, safetensors
//! storage, and (behind the `train` feature) a training loop. The model is
//! defined once and runs on any Burn device: CUDA for training (feature
//! `cuda`), the pure-Rust Flex backend for CPU inference.

#![forbid(unsafe_code)]

pub mod model;
pub mod store;
pub mod toy;
#[cfg(feature = "train")]
pub mod train;

pub use model::{Tagger, TaggerConfig};
pub use store::StoreError;
