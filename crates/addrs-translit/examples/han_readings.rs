//! Prints the `[readings]` of `tables/han.toml`: what ICU4X's general Han-Latin
//! transform makes of each Han character, one line per reading.
//!
//! ```sh
//! cargo run --release -p addrs-translit --example han_readings
//! ```
//!
//! Characters that have an entry of their own in the table's `[letters]` are
//! left out, because a character can't be in both.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

#[path = "../tests/common/han.rs"]
mod han;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tables/han.toml");
    // Without the file, as on the first run, nothing is left out.
    let ours: HashSet<String> = match std::fs::read_to_string(path) {
        Ok(text) => {
            let table: toml::Table = text.parse()?;
            let letters = table.get("letters").and_then(toml::Value::as_table);
            letters
                .into_iter()
                .flat_map(|l| l.keys().cloned())
                .collect()
        }
        Err(_) => HashSet::new(),
    };
    let icu4x = han::icu4x();
    let mut readings: BTreeMap<String, String> = BTreeMap::new();
    for c in han::characters() {
        if !ours.contains(&c.to_string())
            && let Some(reading) = han::reading(&icu4x, c)
        {
            readings.entry(reading).or_default().push(c);
        }
    }
    println!("[readings]");
    for (reading, characters) in readings {
        println!("\"{reading}\" = \"{characters}\"");
    }
    Ok(())
}
