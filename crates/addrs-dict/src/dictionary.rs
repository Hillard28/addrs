//! What a dictionary file holds, once it has passed the checks.

use crate::category::Category;

/// Every dictionary file, checked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dictionaries {
    /// Sorted by path, so the files of one directory are next to each other.
    pub files: Vec<DictionaryFile>,
}

/// One checked TOML file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictionaryFile {
    /// The path from the dictionaries folder, with `/` separators
    /// (`en/street_types.toml`).
    pub path: String,
    /// The folder the file is in: a language subtag, or [`ALL`](crate::ALL).
    pub directory: String,
    pub category: Category,
    pub meta: Meta,
    /// The whole file as it was read. The input hash covers it.
    pub text: String,
    /// In file order.
    pub entries: Vec<Entry>,
}

/// Where a file's entries come from, and their license. The file's language
/// and category are in [`DictionaryFile`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meta {
    pub sources: Vec<Source>,
    /// SPDX license expression for the whole file.
    pub license: String,
    /// Present exactly when `sources` has [`Source::Libpostal`].
    pub upstream: Option<Upstream>,
}

/// A source that dictionary entries may come from. More may be added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Source {
    Libpostal,
    Addrs,
}

impl Source {
    /// The source's name in `meta.sources`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Source::Libpostal => "libpostal",
            Source::Addrs => "addrs",
        }
    }
}

/// The libpostal files a dictionary file was converted from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upstream {
    /// The full commit hash. The same in every file (L9).
    pub commit: String,
    /// Paths from the root of the libpostal repository.
    pub files: Vec<String>,
}

/// A standard form and its other written forms. All text is as stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Entry {
    pub canonical: String,
    pub variants: Vec<String>,
    /// Phrases of this entry that may also be ordinary text.
    pub also_literal: Vec<String>,
    /// The entries this one shares a phrase with, under another canonical
    /// form.
    pub ambiguous_with: Vec<Reference>,
}

impl Entry {
    /// The canonical form, then the variants in order.
    pub fn phrases(&self) -> impl Iterator<Item = &str> {
        std::iter::once(&self.canonical)
            .chain(&self.variants)
            .map(String::as_str)
    }
}

/// Names another entry.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Reference {
    /// Whether a language's file names an entry in `all/`. If not, the entry
    /// is in the same directory.
    pub in_all: bool,
    pub category: Category,
    pub canonical: String,
}
