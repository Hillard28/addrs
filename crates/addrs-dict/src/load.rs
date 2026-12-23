//! Loads a dictionaries folder.

use std::fs;
use std::path::Path;

use crate::dictionary::Dictionaries;
use crate::layout::Layout;
use crate::problem::{Invalid, LoadError, Problem};
use crate::{ambiguity, layout, read, upstream};

/// Reads every dictionary under `root` and runs the spec's checks, except
/// F1 (the taplo layout), which CI runs with taplo itself.
///
/// Every problem is reported, not only the first. The exceptions:
///
/// - A file or folder with a wrong name is not read, and a file that is not
///   valid TOML gives only its first syntax error.
/// - A directory's entries are not compared for ambiguity while a file of
///   the directory, or of `all/`, can't be read in full. The error lists
///   these files as [`Skipped`](crate::Skipped).
pub fn load(root: &Path) -> Result<Dictionaries, LoadError> {
    let mut problems = Vec::new();
    let layout = layout::walk(root, &mut problems)?;
    load_files(layout, problems)
}

/// Reads and checks the files of `layout`, in the order it has them. The
/// result does not depend on that order.
fn load_files(layout: Layout, mut problems: Vec<Problem>) -> Result<Dictionaries, LoadError> {
    let read_bytes = |path: &Path| {
        fs::read(path).map_err(|source| LoadError::Read {
            path: path.to_path_buf(),
            source,
        })
    };
    let summary = layout.summary.as_deref().map(read_bytes).transpose()?;
    let mut drafts = Vec::with_capacity(layout.files.len());
    let mut incomplete = layout.unread;
    for found in layout.files {
        let bytes = read_bytes(&found.location)?;
        let draft = read::read(found, &bytes, &mut problems);
        if !draft.complete {
            incomplete.push((draft.file.directory.clone(), draft.file.path.clone()));
        }
        drafts.push(draft);
    }
    drafts.sort_by(|a, b| a.file.path.cmp(&b.file.path));

    upstream::check(&drafts, summary.as_deref(), &mut problems);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile;

    /// The file system lists files in any order, so the order they are read
    /// in must not reach the outputs.
    #[test]
    fn read_order_does_not_change_the_outputs() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/dict/build");
        let compile_reordered = |reorder: fn(&mut Layout)| {
            let mut problems = Vec::new();
            let mut layout = layout::walk(&root, &mut problems).expect("lists the fixture");
            layout.files.sort_by(|a, b| a.path.cmp(&b.path));
            reorder(&mut layout);
            let read: Vec<_> = layout
                .files
                .iter()
                .map(|found| found.path.clone())
                .collect();
            let dictionaries = load_files(layout, problems).expect("loads");
            (read, compile(&dictionaries).expect("compiles"))
        };
        let (sorted, expected) = compile_reordered(|_| {});
        let reorders: [fn(&mut Layout); 2] = [
            |layout| layout.files.reverse(),
            // Splits up the files of a directory.
            |layout| layout.files.sort_by_key(|found| found.category),
        ];
        for reorder in reorders {
            let (order, compiled) = compile_reordered(reorder);
            assert_ne!(order, sorted, "the files were read in the same order");
            assert!(compiled == expected, "read in the order {order:?}");
        }
    }
}
