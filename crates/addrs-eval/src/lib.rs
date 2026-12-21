//! Evaluation harness for addrs: frozen test sets in one format
//! (docs/spec/test-sets.md), converters into it, and scoring of models on
//! them, libpostal's included.
//!
//! `unsafe` is allowed only in `libpostal::ffi`, which is compiled only with
//! the `libpostal` feature. Every other module forbids it.

#![cfg_attr(not(feature = "libpostal"), forbid(unsafe_code))]
#![cfg_attr(feature = "libpostal", deny(unsafe_code))]

#[forbid(unsafe_code)]
pub mod align;
#[forbid(unsafe_code)]
pub mod eval_data;
#[forbid(unsafe_code)]
pub mod eval_manifest;
pub mod libpostal;
#[forbid(unsafe_code)]
pub mod report;
#[forbid(unsafe_code)]
pub mod run;
#[forbid(unsafe_code)]
pub mod score;
#[forbid(unsafe_code)]
pub mod senzing;
#[forbid(unsafe_code)]
pub mod testset;
#[forbid(unsafe_code)]
pub mod translit_speed;
#[forbid(unsafe_code)]
pub mod unicode;
