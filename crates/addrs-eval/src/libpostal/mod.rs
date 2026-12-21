//! libpostal as a baseline. libpostal's setup is global to a process, so
//! each model runs in its own child process (`addrs-eval libpostal-worker`),
//! which also gives clean load-time and peak-memory numbers.
//!
//! - [`protocol`]: what a worker writes to its standard output.
//! - [`runner`]: starts a worker and reads its output.
//! - `ffi` and `worker` (feature `libpostal`): the binding and the worker
//!   itself. `ffi` is the only module of this crate with `unsafe` code; the
//!   transliteration worker (`translit_speed`) uses it too.

#[cfg(feature = "libpostal")]
pub(crate) mod ffi;
#[forbid(unsafe_code)]
pub mod protocol;
#[forbid(unsafe_code)]
pub mod runner;
#[cfg(feature = "libpostal")]
#[forbid(unsafe_code)]
pub mod worker;

use std::path::Path;

use anyhow::bail;

/// The files of a libpostal data folder that parsing loads, relative to
/// it. The language classifier is not loaded.
pub const PARSER_FILES: &[&str] = &[
    "transliteration/transliteration.dat",
    "numex/numex.dat",
    "address_expansions/address_dictionary.dat",
    "address_parser/address_parser_crf.dat",
    "address_parser/address_parser_phrases.dat",
    "address_parser/address_parser_postal_codes.dat",
    "address_parser/address_parser_vocab.trie",
];

/// The parser's own folder inside a data folder.
pub const PARSER_DIR: &str = "address_parser";

/// Checks that `dir` holds every file parsing loads, so libpostal is never
/// set up from a partial folder (or falls back to its compiled-in one).
pub fn check_data_dir(dir: &Path) -> anyhow::Result<()> {
    let missing: Vec<&str> = PARSER_FILES
        .iter()
        .copied()
        .filter(|file| !dir.join(file).is_file())
        .collect();
    if !missing.is_empty() {
        bail!(
            "{} is not a complete libpostal data folder: missing {}",
            dir.display(),
            missing.join(", ")
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_check_names_missing_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let err = check_data_dir(dir.path()).expect_err("empty folder");
        assert!(
            err.to_string()
                .contains("address_parser/address_parser_crf.dat")
        );
        for file in PARSER_FILES {
            let path = dir.path().join(file);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
            std::fs::write(path, b"").expect("write");
        }
        check_data_dir(dir.path()).expect("complete folder");
    }
}
