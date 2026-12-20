//! Training the tagger on toy data (feature `train`).
//!
//! The loop is deliberately plain: Adam, token-level cross-entropy, one fresh
//! seeded batch per step. It records what the Phase 0 check needs: loss per
//! epoch, steps per second after a warm-up, and the backend allocator's peak
//! memory where the backend reports it.

use std::time::Instant;

use burn::nn::loss::CrossEntropyLossConfig;
use burn::optim::{AdamConfig, GradientsParams};
use burn::prelude::*;
use burn::tensor::{ExecutionError, TensorReadError};

use crate::toy::{SplitMix64, ToyConfig};
use crate::{Tagger, TaggerConfig};

/// Errors from a training run.
#[derive(Debug, thiserror::Error)]
pub enum TrainError {
    /// The device failed to run a step.
    #[error("device error during training: {0}")]
    Execution(#[from] ExecutionError),
    /// Reading a result back from the device failed.
    #[error("could not read a result from the device: {0}")]
    Read(#[from] TensorReadError),
    /// The run was configured to do nothing measurable.
    #[error("invalid training config: {0}")]
    Config(&'static str),
}

/// Settings for one training run.
#[derive(Debug, Clone, PartialEq)]
pub struct TrainConfig {
    /// Passes over `steps_per_epoch` batches.
    pub epochs: usize,
    /// Batches per epoch.
    pub steps_per_epoch: usize,
    /// Sequences per batch.
    pub batch_size: usize,
    /// Tokens per sequence.
    pub seq_len: usize,
    /// Adam learning rate.
    pub learning_rate: f64,
    /// Seeds weight initialisation and batch generation.
    pub seed: u64,
    /// Steps excluded from the speed measurement (kernel compilation and
    /// autotuning happen in the first steps).
    pub warmup_steps: usize,
}

impl Default for TrainConfig {
    fn default() -> Self {
        Self {
            epochs: 5,
            steps_per_epoch: 200,
            batch_size: 64,
            seq_len: 32,
            learning_rate: 3e-3,
            seed: 20_261_220,
            warmup_steps: 20,
        }
    }
}

/// What a training run measured.
#[derive(Debug, Clone, PartialEq)]
pub struct TrainReport {
    /// Steps run in total.
    pub steps: usize,
    /// Loss on the last batch of each epoch.
    pub epoch_losses: Vec<f32>,
    /// Steps after the warm-up, which the timing covers.
    pub timed_steps: usize,
    /// Wall-clock seconds for the timed steps, from one device sync to the
    /// next.
    pub timed_seconds: f64,
    /// Largest number of bytes the backend allocator held, sampled after
    /// every step. `None` if the backend does not report it.
    pub peak_bytes_reserved: Option<u64>,
}

impl TrainReport {
    /// Training speed after the warm-up.
    pub fn steps_per_second(&self) -> f64 {
        self.timed_steps as f64 / self.timed_seconds
    }
}

/// Trains a new tagger of shape `model_config` on `toy` data on `device`.
///
/// `device` is a plain device (CUDA, Flex, ...); gradients are enabled here.
/// The returned model has no autodiff state and lives on `device`.
pub fn train(
    toy: &ToyConfig,
    model_config: &TaggerConfig,
    config: &TrainConfig,
    device: &Device,
) -> Result<(Tagger, TrainReport), TrainError> {
    let steps = config.epochs * config.steps_per_epoch;
    if config.warmup_steps >= steps {
        return Err(TrainError::Config(
            "warmup_steps must be below the total steps",
        ));
    }

    let train_device = device.clone().autodiff();
    train_device.seed(config.seed);
    let mut model = model_config.init(&train_device);
    let mut optimizer = AdamConfig::new().init();
    let loss_fn = CrossEntropyLossConfig::new().init(&train_device);
    let mut batch_seeds = SplitMix64::new(config.seed);

    let mut peak = PeakMemory::default();
    let mut epoch_losses = Vec::with_capacity(config.epochs);
    let mut timer = None;
    let mut step = 0;
    for _ in 0..config.epochs {
        let mut last_loss = None;
        for _ in 0..config.steps_per_epoch {
            if step == config.warmup_steps {
                train_device.sync()?;
                timer = Some(Instant::now());
            }
            let batch = toy.batch(config.batch_size, config.seq_len, batch_seeds.next_u64());
            let tokens = batch.tokens(&train_device);
            let labels = batch.labels(&train_device);

            let scores = model.forward(tokens);
            let [b, s, l] = scores.dims();
            let loss = loss_fn.forward(scores.reshape([b * s, l]), labels.reshape([b * s]));

            let grads = GradientsParams::from_grads(loss.backward(), &model);
            model = optimizer.step(config.learning_rate, model, grads);

            peak.sample(device);
            last_loss = Some(loss);
            step += 1;
        }
        if let Some(loss) = last_loss {
            epoch_losses.push(loss.try_into_scalar::<f32>()?);
        }
    }
    train_device.sync()?;
    let timed_seconds = timer.map_or(0.0, |t| t.elapsed().as_secs_f64());

    let report = TrainReport {
        steps,
        epoch_losses,
        timed_steps: steps - config.warmup_steps,
        timed_seconds,
        peak_bytes_reserved: peak.reserved,
    };
    Ok((model.valid(), report))
}

/// Running maximum of the memory the allocator holds.
///
/// Only "reserved" is kept: Burn's live-allocation count, sampled between
/// steps, stays near zero whatever the batch size, so it says nothing about
/// the peak.
#[derive(Debug, Default)]
struct PeakMemory {
    reserved: Option<u64>,
}

impl PeakMemory {
    fn sample(&mut self, device: &Device) {
        if let Some(usage) = device.memory_pool_usage() {
            self.reserved = self.reserved.max(Some(usage.bytes_reserved));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> TrainConfig {
        TrainConfig {
            epochs: 3,
            steps_per_epoch: 40,
            batch_size: 16,
            seq_len: 12,
            learning_rate: 1e-2,
            seed: 1,
            warmup_steps: 5,
        }
    }

    #[test]
    fn loss_falls_on_cpu() {
        let toy = ToyConfig::new();
        let model_config = toy.tagger_config().with_d_embed(16).with_d_hidden(16);

        let (_, report) = train(&toy, &model_config, &small(), &Device::flex()).unwrap();

        assert_eq!(report.steps, 120);
        assert_eq!(report.timed_steps, 115);
        let [first, .., last] = report.epoch_losses[..] else {
            panic!("expected one loss per epoch: {:?}", report.epoch_losses);
        };
        // Random guessing over 4 labels costs ln 4 ≈ 1.386.
        assert!(last < first && last < 1.0, "loss did not fall: {report:?}");
    }

    #[test]
    fn warmup_must_leave_steps_to_time() {
        let toy = ToyConfig::new();
        let config = TrainConfig {
            warmup_steps: 120,
            ..small()
        };

        let result = train(&toy, &toy.tagger_config(), &config, &Device::flex());

        assert!(matches!(result, Err(TrainError::Config(_))));
    }
}
