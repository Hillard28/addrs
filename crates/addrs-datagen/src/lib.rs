//! Training data pipeline for addrs: the library behind `datagen`.

#![forbid(unsafe_code)]

pub mod adopt;
mod files;
mod hash;
pub mod parquet_table;
mod relpath;
pub mod stage;
