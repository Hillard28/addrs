//! Address dictionaries for addrs: TOML schema, checks, FST compile and lookups
//!
//! [`load`] reads a `dictionaries/` folder and checks it against the
//! dictionary spec (`docs/spec/dictionaries.md`). It gives back either every
//! file or every problem.

#![forbid(unsafe_code)]

mod ambiguity;
mod category;
mod dictionary;
mod layout;
mod problem;
mod read;

use std::path::Path;

pub use category::{Category, UnknownCategory};
pub use dictionary::{Dictionaries, DictionaryFile, Entry, Meta, Reference, Source, Upstream};
pub use problem::{EntryName, Invalid, LoadError, Problem, Rule, Skipped};

/// The folder whose lists apply to every language.
pub const ALL: &str = "all";

/// Reads every dictionary under `root` and runs the spec's checks, except
/// F1 (the taplo layout), which CI runs with taplo itself.
///
/// Every problem is reported, not only the first. The exceptions:
///
/// - A file or folder with a wrong name is not read, and a file that is not
///   valid TOML gives only its first syntax error.
/// - A directory's entries are not compared for ambiguity while a file of
///   the directory, or of `all/`, can't be read in full. The error lists
///   these files as [`Skipped`].
pub fn load(root: &Path) -> Result<Dictionaries, LoadError> {
    let mut problems = Vec::new();
    let layout = layout::walk(root, &mut problems)?;

    let mut drafts = Vec::with_capacity(layout.files.len());
    let mut incomplete = layout.unread;
    for found in layout.files {
        let bytes = std::fs::read(&found.location).map_err(|source| LoadError::Read {
            path: found.location.clone(),
            source,
        })?;
        let draft = read::read(found, &bytes, &mut problems);
        if !draft.complete {
            incomplete.push((draft.file.directory.clone(), draft.file.path.clone()));
        }
        drafts.push(draft);
    }
    let skipped = ambiguity::check(&drafts, &incomplete, &mut problems);

    if problems.is_empty() {
        Ok(Dictionaries {
            files: drafts.into_iter().map(|draft| draft.file).collect(),
        })
    } else {
        problems.sort();
        Err(LoadError::Invalid(Invalid { problems, skipped }))
    }
}
