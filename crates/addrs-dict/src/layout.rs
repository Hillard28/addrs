//! Which files are under the dictionaries folder (L1, L2).

use std::fs::{self, FileType};
use std::io;
use std::path::{Path, PathBuf};

use crate::ALL;
use crate::category::Category;
use crate::problem::{LoadError, Problem, Rule};

/// The only files allowed next to the language folders.
const TOP_LEVEL_FILES: &[&str] = &["README.md", CONVERSION_SUMMARY];

/// What the conversion of libpostal's dictionaries read and wrote.
pub(crate) const CONVERSION_SUMMARY: &str = "libpostal-conversion.toml";

/// A dictionary file with a valid path.
pub(crate) struct Found {
    /// Where to read the file.
    pub location: PathBuf,
    /// The path from the dictionaries folder, with `/` separators.
    pub path: String,
    pub directory: String,
    pub category: Category,
}

pub(crate) struct Layout {
    /// In the order the file system lists them.
    pub files: Vec<Found>,
    /// TOML files and folders in a language's folder that are not read,
    /// because of their name or place: the folder and the path.
    pub unread: Vec<(String, String)>,
    /// Where the conversion summary is, if there is one.
    pub summary: Option<PathBuf>,
}

/// Lists the dictionary files under `root`. Symlinks are not followed.
pub(crate) fn walk(root: &Path, problems: &mut Vec<Problem>) -> Result<Layout, LoadError> {
    let mut report = |file: &str, rule, message: String| {
        problems.push(Problem {
            file: file.to_owned(),
            line: None,
            rule,
            entry: None,
            message,
        });
    };
    let mut layout = Layout {
        files: Vec::new(),
        unread: Vec::new(),
        summary: None,
    };
    for (directory, kind) in list(root)? {
        if !kind.is_dir() {
            if !kind.is_file() || !TOP_LEVEL_FILES.contains(&directory.as_str()) {
                let message = format!("only {} may be here", TOP_LEVEL_FILES.join(" and "));
                report(&directory, Rule::L1, message);
            } else if directory == CONVERSION_SUMMARY {
                layout.summary = Some(root.join(directory));
            }
            continue;
        }
        if !is_directory_name(&directory) {
            let message = format!(
                "the folder name must be {ALL:?} or two or three lowercase ASCII letters; \
                 its files are not read"
            );
            report(&directory, Rule::L2, message);
            continue;
        }
        for (name, kind) in list(&root.join(&directory))? {
            let path = format!("{directory}/{name}");
            let stem = name.strip_suffix(".toml");
            let category = match stem {
                Some(stem) if kind.is_file() => stem.parse::<Category>(),
                _ => {
                    let message = "only <category>.toml files may be here".to_owned();
                    report(&path, Rule::L1, message);
                    if stem.is_some() || kind.is_dir() {
                        layout.unread.push((directory.clone(), path));
                    }
                    continue;
                }
            };
            match category {
                Ok(category) => layout.files.push(Found {
                    location: root.join(&directory).join(&name),
                    path,
                    directory: directory.clone(),
                    category,
                }),
                Err(err) => {
                    report(&path, Rule::L2, format!("{err}; the file is not read"));
                    layout.unread.push((directory.clone(), path));
                }
            }
        }
    }
    Ok(layout)
}

/// The names and types in a folder. A name that is not valid Unicode gets
/// replacement characters, which no rule allows, so it is never read.
fn list(folder: &Path) -> Result<Vec<(String, FileType)>, LoadError> {
    let entries = || -> io::Result<Vec<_>> {
        fs::read_dir(folder)?
            .map(|entry| {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                Ok((name, entry.file_type()?))
            })
            .collect()
    };
    entries().map_err(|source| LoadError::Read {
        path: folder.to_path_buf(),
        source,
    })
}

fn is_directory_name(name: &str) -> bool {
    // `all` is three lowercase letters too.
    matches!(name.len(), 2 | 3) && name.bytes().all(|b| b.is_ascii_lowercase())
}
