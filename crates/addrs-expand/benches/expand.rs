//! Expanding whole addresses, with the repository's dictionaries.
//!
//! `addresses` is ordinary text, one call per address. `ambiguous` reaches
//! the limit: its time per byte should be the same at both sizes.
//!
//! `cargo bench -p addrs-expand --bench expand`

use std::hint::black_box;
use std::path::Path;
use std::time::Duration;

use addrs_dict::{Checks, Lookup, compile, load};
use addrs_expand::{Expander, Options};
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};

const ADDRESSES: &[(&str, &[&str])] = &[
    (
        "en",
        &[
            "350 Fifth Avenue, New York, NY 10118",
            "P.O. Box 1234, St. Louis, MO 63101",
            "1600 Pennsylvania Ave NW, Washington, DC 20500",
            "221B Baker Street, London NW1 6XE",
        ],
    ),
    (
        "de",
        &[
            "Lange Str. 12, 10115 Berlin",
            "Straße des 17. Juni 135, 3. OG links",
            "Königsallee 5, 40212 Düsseldorf",
        ],
    ),
    (
        "fr",
        &[
            "12 bis Rue du Quatre Septembre, 75002 Paris",
            "123 12e Avenue, Québec",
            "5 Bd de la 1ère Armée, 3e étage",
        ],
    ),
    (
        "es",
        &[
            "C/ Ocho 12, 3º B, 28013 Madrid",
            "5a. Avenida Sur Poniente 260",
            "Cra. 7A # 12-34, Bogotá",
        ],
    ),
    (
        "nl",
        &["1e Middellandstraat 43, Rotterdam", "Dorpsstraat 12e"],
    ),
    (
        "ru",
        &[
            "ул. Большая Советская, д. 5, Смоленск",
            "пл. Ленина 1, Новосибирск",
        ],
    ),
    ("ja", &["東京都新宿区西新宿2丁目8-1"]),
];
const AMBIGUOUS: &str = "St Dr No. ";

fn expand(c: &mut Criterion) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dictionaries");
    let files = compile(&load(&root).expect("loads")).expect("compiles");
    let lookups = files.lookups.into_iter();
    let open = |bytes| Lookup::open(bytes, Checks::Full).expect("opens");
    let expander = Expander::new(lookups.map(|file| open(file.bytes))).expect("has `all`");
    let count = |language: &str, address: &str| {
        let options = Options {
            languages: &[language],
            ..Options::default()
        };
        expander.expand(address, &options).variants().len()
    };

    let mut group = c.benchmark_group("expand");
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(3));
    for (language, addresses) in ADDRESSES {
        let bytes: usize = addresses.iter().map(|address| address.len()).sum();
        group.throughput(Throughput::Bytes(bytes as u64));
        group.bench_function(BenchmarkId::new("addresses", language), |b| {
            b.iter(|| {
                let addresses = black_box(addresses).iter();
                addresses.map(|a| count(language, a)).sum::<usize>()
            });
        });
    }
    for repeats in [10, 1000] {
        let text = AMBIGUOUS.repeat(repeats);
        group.throughput(Throughput::Bytes(text.len() as u64));
        group.bench_function(BenchmarkId::new("ambiguous", text.len()), |b| {
            b.iter(|| count("en", black_box(&text)));
        });
    }
    group.finish();
}

criterion_group!(benches, expand);
criterion_main!(benches);
