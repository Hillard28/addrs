//! Speed of the table engine on the hand-written test table, which has every
//! kind of rule. Throughput is in input characters (code points).
//!
//! - `engine/plain`: letters whose rules have no conditions.
//! - `engine/conditions`: letters with conditions before and after them.
//! - `engine/long keys`: kana, with keys of up to three characters.
//! - `engine/no key`: text that stays as it is.
//!
//! ```sh
//! cargo bench -p addrs-translit --features build --bench engine
//! ```

#![forbid(unsafe_code)]

use std::hint::black_box;
use std::time::Duration;

use addrs_translit::Table;
use criterion::{Criterion, Throughput, criterion_group, criterion_main};

const TEST: &str = include_str!("../../../testdata/translit/tables/test.toml");

fn engine(c: &mut Criterion) {
    let table = Table::compile("test", TEST).expect("compiles");
    let mut group = c.benchmark_group("engine");
    for (name, text) in [
        ("plain", "станина сатин носов родина"),
        ("conditions", "Ере Ша ай ого га Цена ере"),
        ("long keys", "キョウギンザビルターｷﾞﾝｻﾞﾋﾞﾙ"),
        ("no key", "Main Street 12½, № 5"),
    ] {
        group.throughput(Throughput::Elements(text.chars().count() as u64));
        group.bench_function(name, |b| b.iter(|| table.transliterate(black_box(text))));
    }
    group.finish();
}

criterion_group! {
    name = benches;
    config = Criterion::default()
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_secs(2));
    targets = engine
}
criterion_main!(benches);
