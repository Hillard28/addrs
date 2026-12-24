use std::path::Path;

use addrs_dict::{Checks, Lookup, compile, load};

/// The lookup files of a dictionary folder in the workspace.
pub fn lookups(path: &str) -> Vec<Lookup<Vec<u8>>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dictionaries = load(&root.join(path)).unwrap_or_else(|err| panic!("{err}"));
    let files = compile(&dictionaries).expect("compiles").lookups;
    files
        .into_iter()
        .map(|file| Lookup::open(file.bytes, Checks::Full).expect("opens"))
        .collect()
}
