//! A small BiLSTM sequence tagger: token embedding, a bidirectional LSTM, and
//! a linear layer giving one score per label for every token.
//!
//! There is no CRF output layer yet: Burn has none, so it will be our own.

use burn::nn::{BiLstm, BiLstmConfig, Embedding, EmbeddingConfig, Linear, LinearConfig};
use burn::prelude::*;

/// Sizes of a [`Tagger`].
#[derive(Config, Debug)]
pub struct TaggerConfig {
    /// Number of distinct token ids.
    pub vocab_size: usize,
    /// Number of output labels.
    pub num_labels: usize,
    /// Size of a token embedding.
    #[config(default = 32)]
    pub d_embed: usize,
    /// Hidden size of each LSTM direction.
    #[config(default = 64)]
    pub d_hidden: usize,
}

impl TaggerConfig {
    /// Creates a tagger with freshly initialised weights on `device`.
    pub fn init(&self, device: &Device) -> Tagger {
        Tagger {
            embedding: EmbeddingConfig::new(self.vocab_size, self.d_embed).init(device),
            lstm: BiLstmConfig::new(self.d_embed, self.d_hidden, true).init(device),
            output: LinearConfig::new(2 * self.d_hidden, self.num_labels).init(device),
        }
    }
}

/// A BiLSTM sequence tagger.
#[derive(Module, Debug)]
pub struct Tagger {
    embedding: Embedding,
    lstm: BiLstm,
    output: Linear,
}

impl Tagger {
    /// Label scores (unnormalised log-probabilities) for each token.
    ///
    /// `tokens` is `[batch, seq_len]`; the result is
    /// `[batch, seq_len, num_labels]`.
    pub fn forward(&self, tokens: Tensor<2, Int>) -> Tensor<3> {
        let embedded = self.embedding.forward(tokens);
        let (hidden, _state) = self.lstm.forward(embedded, None);
        self.output.forward(hidden)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toy::ToyConfig;

    #[test]
    fn forward_gives_one_score_per_label_per_token() {
        let device = Device::flex();
        let toy = ToyConfig::new();
        let model = toy.tagger_config().init(&device);
        let batch = toy.batch(3, 9, 7);

        let scores = model.forward(batch.tokens(&device));

        assert_eq!(scores.dims(), [3, 9, toy.num_labels()]);
    }
}
