//! Speed of each ICU4X transform kept for a script ([`kept_transform`]), on
//! the hand-written samples in `testdata/translit/samples.tsv`.
//!
//! ```sh
//! cargo bench -p addrs-translit --bench transliterate
//! ```
//!
//! - `transliterate/<script>/<transform>`: every sample of that script and
//!   language, one after another. Throughput is in input characters (code
//!   points), so criterion's "elem/s" is characters per second.
//! - `build/<transform>`: building the transliterator, which each thread
//!   does once.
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

use addrs_translit::{Script, Transliterator, kept_transform};
use criterion::{Criterion, Throughput, criterion_group, criterion_main};

/// The samples of each kept transform, by script and transform ID.
fn groups() -> BTreeMap<(Script, String), Vec<String>> {
    let mut groups: BTreeMap<(Script, String), Vec<String>> = BTreeMap::new();
    for sample in common::load_samples() {
        if let Some(id) = kept_transform(sample.script, &sample.lang) {
            groups
                .entry((sample.script, id))
                .or_default()
                .push(sample.text);
        }
    }
    groups
}

fn transliterate(c: &mut Criterion) {
    let mut group = c.benchmark_group("transliterate");
    for ((script, id), texts) in groups() {
        let t = Transliterator::new(&id).expect("kept transform builds");
        let chars: usize = texts.iter().map(|s| s.chars().count()).sum();
        group.throughput(Throughput::Elements(chars as u64));
        group.bench_function(format!("{script}/{id}"), |b| {
            b.iter(|| {
                for text in &texts {
                    black_box(t.transliterate(black_box(text)));
                }
            });
        });
    }
    group.finish();
}

fn build(c: &mut Criterion) {
    let mut group = c.benchmark_group("build");
    for (_, id) in groups().into_keys() {
        group.bench_function(&id, |b| {
            b.iter(|| black_box(Transliterator::new(black_box(&id)).expect("builds")));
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
