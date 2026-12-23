//! Speed of the transform [`route`] picks for each script, on the hand-written
//! samples in `testdata/translit/samples.tsv`.
//!
//! ```sh
//! cargo bench -p addrs-translit --bench transliterate
//! ```
//!
//! - `transliterate/<script>/<transform>`: every sample of that script and
//!   language, one after another. Throughput is in input characters (code
//!   points), so criterion's "elem/s" is characters per second. An ICU4X
//!   transform is built for every call, and its time includes that.
//! - `build/<transform>`: building an ICU4X transform.
//!
//! These are regression checks. Numbers from CI runners are noisy and only
//! catch large slowdowns. The headline numbers, compared with libpostal's
//! matching transforms, come from `addrs-eval translit-speed` on the
//! reference desktop (decision log: "Transliteration speed against
//! libpostal").

#![forbid(unsafe_code)]

#[path = "../tests/common/mod.rs"]
mod common;

use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::Duration;

use addrs_translit::{Script, Transform, TransformKind, Transliterator, route};
use criterion::{Criterion, Throughput, criterion_group, criterion_main};

/// The samples of each transform, by script and the transform's name.
fn groups() -> BTreeMap<(Script, &'static str), (Transform, Vec<String>)> {
    let mut groups = BTreeMap::new();
    for sample in common::load_samples() {
        if let Some(transform) = route(sample.script, Some(&sample.lang), None) {
            let group = groups.entry((sample.script, transform.name()));
            let (_, texts) = group.or_insert_with(|| (transform, Vec::new()));
            texts.push(sample.text);
        }
    }
    groups
}

fn transliterate(c: &mut Criterion) {
    let mut group = c.benchmark_group("transliterate");
    for ((script, name), (transform, texts)) in groups() {
        let chars: usize = texts.iter().map(|s| s.chars().count()).sum();
        group.throughput(Throughput::Elements(chars as u64));
        group.bench_function(format!("{script}/{name}"), |b| {
            b.iter(|| {
                for text in &texts {
                    black_box(transform.transliterate(black_box(text)));
                }
            });
        });
    }
    group.finish();
}

fn build(c: &mut Criterion) {
    let mut group = c.benchmark_group("build");
    for (transform, _) in groups().into_values() {
        if transform.kind() != TransformKind::Icu4x {
            continue;
        }
        let id = transform.name();
        group.bench_function(id, |b| {
            b.iter(|| black_box(Transliterator::new(black_box(id)).expect("builds")));
        });
    }
    group.finish();
}

criterion_group! {
    name = benches;
    config = Criterion::default()
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(3));
    targets = transliterate, build
}
criterion_main!(benches);
