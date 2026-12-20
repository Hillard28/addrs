//! Synthetic toy sequences for checking that the tagger trains.
//!
//! Tokens are drawn uniformly from `0..vocab_size`. The lowest
//! `marker_count` ids are "markers". Each token's label depends on both of
//! its neighbours, so a model that reads in only one direction cannot learn
//! it:
//!
//! - label 0 if the next token is a marker;
//! - otherwise label 1 if the previous token is a marker;
//! - otherwise label `2 + token % 2`.
//!
//! All randomness comes from a seeded SplitMix64 generator, so a seed always
//! gives the same batch on every platform.

use burn::prelude::*;

use crate::TaggerConfig;

/// Number of labels the toy rule produces.
const NUM_LABELS: usize = 4;

/// Shape of the toy task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToyConfig {
    /// Number of distinct token ids.
    pub vocab_size: u32,
    /// Ids `0..marker_count` are markers.
    pub marker_count: u32,
}

impl Default for ToyConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl ToyConfig {
    /// The default task: 32 token ids, of which 8 are markers.
    pub const fn new() -> Self {
        Self {
            vocab_size: 32,
            marker_count: 8,
        }
    }

    /// Number of output labels.
    pub const fn num_labels(&self) -> usize {
        NUM_LABELS
    }

    /// A tagger sized for this task, with default hidden sizes.
    pub fn tagger_config(&self) -> TaggerConfig {
        TaggerConfig::new(self.vocab_size as usize, NUM_LABELS)
    }

    /// The label of the token at `i` in `tokens`.
    pub fn label_at(&self, tokens: &[u32], i: usize) -> u32 {
        let is_marker = |j: Option<usize>| {
            j.and_then(|j| tokens.get(j))
                .is_some_and(|&t| t < self.marker_count)
        };
        if is_marker(i.checked_add(1)) {
            0
        } else if is_marker(i.checked_sub(1)) {
            1
        } else {
            2 + tokens[i] % 2
        }
    }

    /// A batch of `batch_size` sequences of `seq_len` tokens, generated from
    /// `seed`.
    pub fn batch(&self, batch_size: usize, seq_len: usize, seed: u64) -> ToyBatch {
        let mut rng = SplitMix64::new(seed);
        let mut tokens = Vec::with_capacity(batch_size * seq_len);
        let mut labels = Vec::with_capacity(batch_size * seq_len);
        let mut row = vec![0; seq_len];
        for _ in 0..batch_size {
            for t in &mut row {
                *t = rng.below(self.vocab_size);
            }
            for i in 0..seq_len {
                labels.push(self.label_at(&row, i));
            }
            tokens.extend_from_slice(&row);
        }
        ToyBatch {
            batch_size,
            seq_len,
            tokens,
            labels,
        }
    }
}

/// Token ids and labels, both `[batch_size, seq_len]` in row-major order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToyBatch {
    /// Number of sequences.
    pub batch_size: usize,
    /// Tokens per sequence.
    pub seq_len: usize,
    /// Token ids.
    pub tokens: Vec<u32>,
    /// The label of each token.
    pub labels: Vec<u32>,
}

impl ToyBatch {
    /// Token ids as a `[batch_size, seq_len]` tensor on `device`.
    pub fn tokens(&self, device: &Device) -> Tensor<2, Int> {
        self.int_tensor(&self.tokens, device)
    }

    /// Labels as a `[batch_size, seq_len]` tensor on `device`.
    pub fn labels(&self, device: &Device) -> Tensor<2, Int> {
        self.int_tensor(&self.labels, device)
    }

    fn int_tensor(&self, values: &[u32], device: &Device) -> Tensor<2, Int> {
        // Ids and labels are small (below `vocab_size`), so i32 holds them.
        let values: Vec<i32> = values.iter().map(|&v| v as i32).collect();
        Tensor::from_data(
            TensorData::new(values, [self.batch_size, self.seq_len]),
            device,
        )
    }
}

/// SplitMix64 (Steele, Lea and Flood 2014): small, fast and fully specified,
/// so results do not depend on a third-party RNG's version.
#[derive(Debug, Clone)]
pub struct SplitMix64(u64);

impl SplitMix64 {
    /// A generator starting from `seed`.
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A value in `0..n` (`n > 0`). The modulo bias is below 2^-32 for the
    /// small `n` used here.
    pub fn below(&mut self, n: u32) -> u32 {
        (self.next_u64() % u64::from(n)) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix64_matches_reference_values() {
        // First outputs for seed 1234567 from the reference implementation
        // (https://prng.di.unimi.it/splitmix64.c).
        let mut rng = SplitMix64::new(1_234_567);
        assert_eq!(rng.next_u64(), 6_457_827_717_110_365_317);
        assert_eq!(rng.next_u64(), 3_203_168_211_198_807_973);
        assert_eq!(rng.next_u64(), 9_817_491_932_198_370_423);
    }

    #[test]
    fn same_seed_gives_same_batch() {
        let toy = ToyConfig::new();
        assert_eq!(toy.batch(4, 12, 99), toy.batch(4, 12, 99));
        assert_ne!(toy.batch(4, 12, 99), toy.batch(4, 12, 100));
    }

    #[test]
    fn labels_follow_the_rule() {
        let toy = ToyConfig::new();
        // 3 is a marker; 10, 11, 20 are not.
        let tokens = [10, 3, 11, 20, 3];
        let labels: Vec<u32> = (0..tokens.len())
            .map(|i| toy.label_at(&tokens, i))
            .collect();
        assert_eq!(labels, [0, 2 + 3 % 2, 1, 0, 2 + 3 % 2]);
    }

    #[test]
    fn batch_covers_every_label_and_stays_in_range() {
        let toy = ToyConfig::new();
        let batch = toy.batch(32, 16, 7);
        assert_eq!(batch.tokens.len(), 32 * 16);
        assert!(batch.tokens.iter().all(|&t| t < toy.vocab_size));
        for label in 0..toy.num_labels() as u32 {
            assert!(batch.labels.contains(&label), "label {label} missing");
        }
    }
}
