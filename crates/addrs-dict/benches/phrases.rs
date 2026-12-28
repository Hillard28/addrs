//! Finding phrases in text that is already tokenized and normalized, with the
//! repository's dictionaries.
//!
//! `addresses` is ordinary text. `periods` is the worst case for the search:
//! every period can be read in several ways. Its time per byte should be the
//! same at both sizes. `inside` searches every token of the addresses for
//! phrases inside it, as expansion does for those that no phrase covers.
//!
//! `cargo bench -p addrs-dict --features build --bench phrases`

use std::hint::black_box;
use std::path::Path;
use std::time::Duration;

use addrs_core::{NormalizedTokens, Token, normalize_tokens, tokenize};
use addrs_dict::{ALL, Checks, Compiled, Lookup, compile, find_inside, find_phrases, load};
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};

const ENGLISH: &[&str] = &[
    "350 Fifth Avenue, New York, NY 10118",
    "P.O. Box 1234, St. Louis, MO 63101",
    "1600 Pennsylvania Ave NW, Washington, DC 20500",
    "Flat 4B, 27 Farmers Market Rd, Saint Paul",
    "221B Baker Street, London NW1 6XE",
    "Unit 12, 45 North East Industrial Park Dr",
];
const GERMAN: &[&str] = &[
    "Lange Str. 12, 10115 Berlin",
    "Platz der Republik 1, 11011 Berlin",
    "Dr.-Ing. Müller, Straße des 17. Juni 135, 3. OG links",
    "Postfach 10 01 02, 50441 Köln",
];
const COMPOUNDS: &[&str] = &[
    "Hauptstr. 5, 12345 Oberdorf",
    "Marktstrasse 12, Hinterdorfstraße 3",
    "Bahnhofstraße 1, Kirchweg 7, Hamburg",
    "Am Mühlenberg 4, Schillerstr. 9",
];
/// Taken together, they go through every rule about periods.
const PERIODS: &str = "P. O. P.O. St.N. W. n.o.p.o.box ";

fn open<'a>(compiled: &'a Compiled, directory: &str) -> Lookup<&'a [u8]> {
    let mut files = compiled.lookups.iter();
    let file = files.find(|f| f.directory == directory).expect("is there");
    Lookup::open(file.bytes.as_slice(), Checks::Full).expect("opens")
}

fn prepare(text: &str) -> (Vec<Token>, NormalizedTokens) {
    let tokens = tokenize(text);
    let normalized = normalize_tokens(text, &tokens);
    (tokens, normalized)
}

/// Searches every token, and goes through the readings of what was found.
fn count_inside(
    lookups: [&Lookup<&[u8]>; 2],
    tokens: &[Token],
    normalized: &NormalizedTokens,
) -> usize {
    (0..tokens.len())
        .filter_map(|index| find_inside(lookups, tokens, normalized, index))
        .map(|inside| {
            let affixes = [inside.prefix(), inside.suffix()].into_iter().flatten();
            affixes.map(|affix| affix.readings().count()).sum::<usize>()
        })
        .sum()
}

/// Goes through every phrase and its readings.
fn count(lookups: [&Lookup<&[u8]>; 2], tokens: &[Token], normalized: &NormalizedTokens) -> usize {
    find_phrases(lookups, tokens, normalized)
        .map(|phrase| phrase.readings().count())
        .sum()
}

fn phrases(c: &mut Criterion) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dictionaries");
    let compiled = compile(&load(&root).expect("loads")).expect("compiles");
    let all = open(&compiled, ALL);

    let mut group = c.benchmark_group("phrases");
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(3));
    for (language, texts) in [("en", ENGLISH), ("de", GERMAN)] {
        let lookup = open(&compiled, language);
        let prepared: Vec<_> = texts.iter().map(|text| prepare(text)).collect();
        let bytes: usize = texts.iter().map(|text| text.len()).sum();
        group.throughput(Throughput::Bytes(bytes as u64));
        group.bench_function(BenchmarkId::new("addresses", language), |b| {
            b.iter(|| {
                let texts = black_box(&prepared).iter();
                texts
                    .map(|(tokens, normalized)| count([&lookup, &all], tokens, normalized))
                    .sum::<usize>()
            });
        });
    }
    for (language, texts) in [("en", ENGLISH), ("de", COMPOUNDS)] {
        let lookup = open(&compiled, language);
        let prepared: Vec<_> = texts.iter().map(|text| prepare(text)).collect();
        let bytes: usize = texts.iter().map(|text| text.len()).sum();
        group.throughput(Throughput::Bytes(bytes as u64));
        group.bench_function(BenchmarkId::new("inside", language), |b| {
            b.iter(|| {
                let texts = black_box(&prepared).iter();
                texts
                    .map(|(tokens, normalized)| count_inside([&lookup, &all], tokens, normalized))
                    .sum::<usize>()
            });
        });
    }
    let lookup = open(&compiled, "en");
    for repeats in [10, 1000] {
        let text = PERIODS.repeat(repeats);
        let (tokens, normalized) = prepare(&text);
        group.throughput(Throughput::Bytes(text.len() as u64));
        group.bench_function(BenchmarkId::new("periods", text.len()), |b| {
            b.iter(|| count([&lookup, &all], black_box(&tokens), &normalized));
        });
    }
    group.finish();
}

criterion_group!(benches, phrases);
criterion_main!(benches);
