//! Path rules, symlink-safe file checks and the scan for unlisted files
//! (docs/spec/data-layout.md). Paths are compared byte for byte: no Unicode
//! normalization, no case folding. Symlinks are never followed.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;

use super::problem::{Problem, Warning};

/// Checks a manifest path (relative to its version folder) against the path
/// rules. Returns why it is invalid.
pub fn validate(path: &str) -> Result<(), &'static str> {
    if path.is_empty() {
        return Err("is empty");
    }
    if path.starts_with('/') {
        return Err("starts with /");
    }
    if path.contains('\\') {
        return Err("contains a backslash; components are separated by /");
    }
    if path.chars().any(is_control) {
        return Err("contains a control character (U+0000–U+001F or U+007F)");
    }
    for component in path.split('/') {
        match component {
            "" => return Err("has an empty component"),
            "." | ".." => return Err("has a . or .. component"),
            _ => {}
        }
    }
    Ok(())
}

/// NUL and the other control characters the path rules exclude:
/// U+0000–U+001F and U+007F.
fn is_control(c: char) -> bool {
    c <= '\u{1f}' || c == '\u{7f}'
}

/// Whether a file name (the last path component) marks a bookkeeping file
/// rather than data.
pub fn is_bookkeeping(name: &str) -> bool {
    name.starts_with('_')
        || name.starts_with('.')
        || name == "CATALOG.md"
        || name
            .get(..6)
            .is_some_and(|start| start.eq_ignore_ascii_case("readme"))
        || name.ends_with(".partial")
}

/// The last component of a valid manifest path.
pub fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Checks a listed file without following symlinks: every folder on the way
/// must be a real folder, and the file itself a regular file. `rel` must
/// already pass [`validate`]. Returns the file's metadata.
pub fn check_listed(folder: &Path, rel: &str) -> Result<fs::Metadata, Problem> {
    let mut current = folder.to_path_buf();
    let mut shown = String::new();
    let mut components = rel.split('/').peekable();
    while let Some(component) = components.next() {
        current.push(component);
        if !shown.is_empty() {
            shown.push('/');
        }
        shown.push_str(component);
        let meta = match fs::symlink_metadata(&current) {
            Ok(meta) => meta,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return Err(Problem::Missing {
                    path: rel.to_owned(),
                });
            }
            Err(err) => {
                return Err(Problem::Io {
                    path: shown,
                    message: err.to_string(),
                });
            }
        };
        let file_type = meta.file_type();
        if file_type.is_symlink() {
            return Err(Problem::Symlink { path: shown });
        }
        let last = components.peek().is_none();
        if last {
            if !file_type.is_file() {
                return Err(Problem::NotRegular { path: shown });
            }
            return Ok(meta);
        }
        if !file_type.is_dir() {
            return Err(Problem::NotDirectory { path: shown });
        }
    }
    // `rel` is non-empty, so the loop always returns.
    Err(Problem::BadPath {
        path: rel.to_owned(),
        reason: "is empty",
    })
}

/// What a walk of a version folder found.
#[derive(Debug, Default)]
pub struct Scan {
    /// Every regular file reached without following a symlink, by its exact
    /// stored name. Some file systems (APFS, case-insensitive volumes) also
    /// open a file under a name that differs from the stored one; checking
    /// listed paths against this set keeps the comparison byte for byte.
    pub files: HashSet<String>,
    /// Everything the manifest doesn't account for: unlisted data files,
    /// symlinks, special files and names that aren't UTF-8, sorted by path.
    /// Bookkeeping files are skipped.
    pub warnings: Vec<Warning>,
}

/// Walks a version folder without following symlinks.
pub fn scan(folder: &Path, listed: &HashSet<&str>) -> Scan {
    let mut found = Scan::default();
    scan_dir(folder, "", listed, &mut found);
    found
}

fn scan_dir(dir: &Path, prefix: &str, listed: &HashSet<&str>, found: &mut Scan) {
    let shown_dir = if prefix.is_empty() { "." } else { prefix };
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => {
            found.warnings.push(Warning::ScanFailed {
                path: shown_dir.to_owned(),
                message: err.to_string(),
            });
            return;
        }
    };
    let mut entries: Vec<_> = match entries.collect::<Result<_, _>>() {
        Ok(entries) => entries,
        Err(err) => {
            found.warnings.push(Warning::ScanFailed {
                path: shown_dir.to_owned(),
                message: err.to_string(),
            });
            return;
        }
    };
    // Byte order of the names, matching how manifests sort paths.
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            found.warnings.push(Warning::NonUtf8 {
                path: join(prefix, &name.to_string_lossy()),
            });
            continue;
        };
        let rel = join(prefix, name);
        // `DirEntry::file_type` does not follow symlinks.
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(err) => {
                found.warnings.push(Warning::ScanFailed {
                    path: rel,
                    message: err.to_string(),
                });
                continue;
            }
        };
        if file_type.is_symlink() {
            found.warnings.push(Warning::Symlink { path: rel });
        } else if file_type.is_dir() {
            scan_dir(&entry.path(), &rel, listed, found);
        } else if !file_type.is_file() {
            found.warnings.push(Warning::Special { path: rel });
        } else {
            if !is_bookkeeping(name) && !listed.contains(rel.as_str()) {
                found.warnings.push(Warning::Unlisted { path: rel.clone() });
            }
            found.files.insert(rel);
        }
    }
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_owned()
    } else {
        format!("{prefix}/{name}")
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn valid_paths() {
        for path in ["a", "a/b.csv", "division_area/part-0.zstd.parquet", "café"] {
            assert_eq!(validate(path), Ok(()), "{path}");
        }
    }

    const CONTROL: &str = "contains a control character (U+0000–U+001F or U+007F)";

    #[test]
    fn control_character_bounds() {
        // U+0020 (space) and U+0080 (a C1 control, outside the rule) pass.
        assert_eq!(validate("a b"), Ok(()));
        assert_eq!(validate("a\u{80}b"), Ok(()));
        assert_eq!(validate("a\u{1f}b"), Err(CONTROL));
        assert_eq!(validate("a\u{7f}b"), Err(CONTROL));
    }

    #[test]
    fn invalid_paths() {
        for (path, reason) in [
            ("", "is empty"),
            ("/etc/passwd", "starts with /"),
            (
                "a\\b",
                "contains a backslash; components are separated by /",
            ),
            ("a\0b", CONTROL),
            ("a\u{1}b", CONTROL),
            ("tab\there", CONTROL),
            ("line\nbreak", CONTROL),
            ("a\u{1f}", CONTROL),
            ("del\u{7f}", CONTROL),
            ("a//b", "has an empty component"),
            ("a/", "has an empty component"),
            ("../x", "has a . or .. component"),
            ("a/../../x", "has a . or .. component"),
            ("./a", "has a . or .. component"),
        ] {
            assert_eq!(validate(path), Err(reason), "{path:?}");
        }
    }

    #[test]
    fn bookkeeping_names() {
        for name in [
            "_manifest.json",
            ".DS_Store",
            "CATALOG.md",
            "README",
            "readme.txt",
            "ReadMe.md",
            "planet.osm.pbf.partial",
        ] {
            assert!(is_bookkeeping(name), "{name}");
        }
        for name in [
            "data.csv",
            "catalog.md",
            "READ.md",
            "x_manifest.json",
            "partial",
        ] {
            assert!(!is_bookkeeping(name), "{name}");
        }
    }

    proptest! {
        #[test]
        fn accepted_paths_stay_inside(path in "[a-z./\\\\_\\x00-\\x1f\\x7f]{0,12}") {
            if validate(&path).is_ok() {
                prop_assert!(!path.starts_with('/'));
                prop_assert!(!path.contains('\\'));
                prop_assert!(!path.chars().any(is_control));
                for component in path.split('/') {
                    prop_assert!(!component.is_empty());
                    prop_assert!(component != "." && component != "..");
                }
            }
        }

        #[test]
        fn validate_never_panics(path in any::<String>()) {
            let _ = validate(&path);
            let _ = is_bookkeeping(&path);
        }
    }
}
