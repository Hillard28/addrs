//! Saving and loading [`Tagger`] weights as safetensors.
//!
//! Weights are stored as plain tensors, so a model trained on one device
//! (CUDA) loads on any other (the CPU backend).

use std::path::Path;

use burn::prelude::*;
use burn::store::{ModuleSnapshot, SafetensorsStore, SafetensorsStoreError};

use crate::{Tagger, TaggerConfig};

/// Errors from saving or loading weights.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// Writing the weights failed.
    #[error("could not save tagger weights: {0}")]
    Save(#[source] SafetensorsStoreError),
    /// Reading the weights failed, or they did not fit the model.
    #[error("could not load tagger weights: {0}")]
    Load(#[source] SafetensorsStoreError),
}

/// Writes `model`'s weights to `path`, replacing any file already there.
pub fn save_file(model: &Tagger, path: &Path) -> Result<(), StoreError> {
    let mut store = SafetensorsStore::from_file(path).overwrite(true);
    model.save_into(&mut store).map_err(StoreError::Save)
}

/// Reads weights from `path` into a new tagger of shape `config` on `device`.
pub fn load_file(
    config: &TaggerConfig,
    path: &Path,
    device: &Device,
) -> Result<Tagger, StoreError> {
    let mut store = SafetensorsStore::from_file(path);
    load(config, &mut store, device)
}

/// `model`'s weights as safetensors bytes.
pub fn save_bytes(model: &Tagger) -> Result<Vec<u8>, StoreError> {
    let mut store = SafetensorsStore::from_bytes(None);
    model.save_into(&mut store).map_err(StoreError::Save)?;
    store.get_bytes().map_err(StoreError::Save)
}

/// Reads safetensors `bytes` into a new tagger of shape `config` on `device`.
pub fn load_bytes(
    config: &TaggerConfig,
    bytes: Vec<u8>,
    device: &Device,
) -> Result<Tagger, StoreError> {
    let mut store = SafetensorsStore::from_bytes(Some(bytes));
    load(config, &mut store, device)
}

fn load(
    config: &TaggerConfig,
    store: &mut SafetensorsStore,
    device: &Device,
) -> Result<Tagger, StoreError> {
    let mut model = config.init(device);
    model.load_from(store).map_err(StoreError::Load)?;
    Ok(model)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toy::ToyConfig;

    #[test]
    fn round_trip_gives_identical_scores() {
        let device = Device::flex();
        let toy = ToyConfig::new();
        let config = toy.tagger_config();
        let model = config.init(&device);
        let tokens = toy.batch(2, 10, 5).tokens(&device);

        let loaded = load_bytes(&config, save_bytes(&model).unwrap(), &device).unwrap();

        let before = model.forward(tokens.clone()).into_data();
        let after = loaded.forward(tokens).into_data();
        assert_eq!(before, after);
    }

    #[test]
    fn loading_into_the_wrong_shape_fails() {
        let device = Device::flex();
        let config = ToyConfig::new().tagger_config();
        let bytes = save_bytes(&config.init(&device)).unwrap();

        let wrong = config.clone().with_d_hidden(config.d_hidden + 1);

        assert!(load_bytes(&wrong, bytes, &device).is_err());
    }
}
