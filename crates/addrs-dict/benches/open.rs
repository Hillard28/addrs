//! Opening a lookup file, with every check and as a trusted file.
//!
//! The checks visit every key, so their cost grows with the file. A trusted
//! file should take the same time at any size. The smaller size is that of a large
//! language's dictionaries, the larger one that of a gazetteer.
//!
//! `cargo bench -p addrs-dict --features build --bench open`

use std::hint::black_box;

use addrs_dict::{
    Category, Checks, Dictionaries, DictionaryFile, Entry, Lookup, Meta, Source, compile,
};
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};

const SYLLABLES: &[&str] = &[
    "ba", "ber", "cal", "dor", "el", "fin", "gar", "hol", "in", "ka", "lem", "mar", "nor", "os",
    "pel", "quin", "ros", "sta", "tor", "ul", "ven", "wes", "yar", "zu",
];

/// A different made-up phrase of one or two words for every number.
fn phrase(number: usize) -> String {
    let mut out = String::new();
    // Spreads numbers that follow each other over the alphabet. Odd, so no
    // two numbers below 2^32 meet.
    let mut rest = (number as u64).wrapping_mul(2_654_435_761) & 0xFFFF_FFFF;
    let mut syllables = 0;
    while rest > 0 || syllables == 0 {
        if syllables == 4 {
            out.push(' ');
        }
        let count = SYLLABLES.len() as u64;
        out.push_str(SYLLABLES[(rest % count) as usize]);
        rest /= count;
        syllables += 1;
    }
    out
}

/// A lookup file made from `phrases` phrases, four to an entry.
fn lookup_file(phrases: usize) -> Vec<u8> {
    let entries = (0..phrases / 4)
        .map(|entry| Entry {
            canonical: phrase(entry * 4),
            variants: (1..4).map(|variant| phrase(entry * 4 + variant)).collect(),
            ..Entry::default()
        })
        .collect();
    let dictionaries = Dictionaries {
        files: vec![DictionaryFile {
            path: "en/place_names.toml".to_owned(),
            directory: "en".to_owned(),
            category: Category::PlaceNames,
            meta: Meta {
                sources: vec![Source::Addrs],
                license: "MIT OR Apache-2.0".to_owned(),
                upstream: None,
            },
            text: String::new(),
            entries,
        }],
    };
    let mut compiled = compile(&dictionaries).expect("compiles");
    compiled.lookups.remove(0).bytes
}

fn open(c: &mut Criterion) {
    let mut group = c.benchmark_group("open");
    // Opening the larger file takes a good part of a second.
    group.sample_size(30);
    for phrases in [10_000, 1_000_000] {
        let file = lookup_file(phrases);
        println!("{phrases} phrases: {} bytes", file.len());
        group.throughput(Throughput::Bytes(file.len() as u64));
        for (name, checks) in [("full", Checks::Full), ("trusted", Checks::Trusted)] {
            group.bench_with_input(BenchmarkId::new(name, phrases), &file, |b, file| {
                b.iter(|| Lookup::open(black_box(file.as_slice()), checks).expect("opens"));
            });
        }
    }
    group.finish();
}

criterion_group!(benches, open);
criterion_main!(benches);
