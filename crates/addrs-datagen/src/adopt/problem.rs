//! Why a dataset can't be adopted (errors) and what adopt notices without
//! failing (warnings). Paths are relative to the dataset's version folder
//! unless a field says otherwise.

use std::fmt;
use std::path::PathBuf;

/// One reason a dataset can't be adopted. Every problem found is reported,
/// not only the first.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("can't read {}: {message}", path.display())]
    ManifestRead { path: PathBuf, message: String },

    #[error("{} is not a regular file (symlinks are not followed)", path.display())]
    ManifestNotRegular { path: PathBuf },

    #[error("a raw manifest must be named _manifest.json, not {}", path.display())]
    ManifestName { path: PathBuf },

    #[error("the manifest is not valid JSON: {message}")]
    ManifestJson { message: String },

    #[error("manifest format {found} is not supported (this datagen reads format 1)")]
    UnsupportedFormat { found: String },

    #[error("invalid manifest: {message}")]
    Field { message: String },

    #[error("the manifest is not under ADDRS_RAW_DIR ({})", raw_dir.display())]
    OutsideRawDir { raw_dir: PathBuf },

    #[error(
        "the manifest's folder is {found} relative to ADDRS_RAW_DIR, but its fields say {expected}"
    )]
    LocationMismatch { found: String, expected: String },

    #[error("this dataset was already given in this run: {dir}")]
    GivenTwice { dir: String },

    #[error("the manifest is marked incomplete (\"complete\": false)")]
    Incomplete,

    #[error("the manifest lists unfinished downloads in \"partial\": {}", paths.join(", "))]
    Partial { paths: Vec<String> },

    #[error("bad path {path:?}: {reason}")]
    BadPath { path: String, reason: &'static str },

    #[error("{path}: listed more than once")]
    DuplicatePath { path: String },

    #[error("{path}: a bookkeeping file can't be listed as data")]
    BookkeepingListed { path: String },

    #[error("{path}: sha256 is missing")]
    NoSha256 { path: String },

    #[error("{path}: sha256 {value:?} is not 64 lowercase hexadecimal characters")]
    BadSha256 { path: String, value: String },

    #[error("total_files is {declared}, but {actual} files are listed")]
    TotalFiles { declared: u64, actual: u64 },

    #[error("total_bytes is {declared}, but the listed sizes add up to {actual}")]
    TotalBytes { declared: u64, actual: String },

    #[error("{path}: missing")]
    Missing { path: String },

    #[error("{path}: is a symlink (symlinks are not followed)")]
    Symlink { path: String },

    #[error("{path}: not a directory")]
    NotDirectory { path: String },

    #[error("{path}: not a regular file")]
    NotRegular { path: String },

    #[error("{path}: changed while it was being read")]
    Changed { path: String },

    #[error("{path}: {message}")]
    Io { path: String, message: String },

    #[error("{path}: size is {actual} bytes, the manifest says {expected}")]
    SizeMismatch {
        path: String,
        expected: u64,
        actual: u64,
    },

    #[error("{path}: SHA-256 is {actual}, the manifest says {expected}")]
    HashMismatch {
        path: String,
        expected: String,
        actual: String,
    },

    #[error("configs/sources.toml has no entry for {pipeline}/{product}")]
    NoRegistryEntry { pipeline: String, product: String },

    #[error("the registry's notice names {path}, which is not a file of this dataset")]
    NoticeFileNotInDataset { path: String },

    #[error("can't write {}: {message}", path.display())]
    Write { path: PathBuf, message: String },
}

/// Something adopt noticed that doesn't stop the dataset from being adopted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// A data file in the version folder that the manifest doesn't list.
    Unlisted { path: String },
    /// A symlink in the version folder; not followed.
    Symlink { path: String },
    /// Something that is neither a file, a folder nor a symlink.
    Special { path: String },
    /// A name that isn't valid UTF-8, so no manifest can list it.
    NonUtf8 { path: String },
    /// A folder that couldn't be listed.
    ScanFailed { path: String, message: String },
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unlisted { path } => write!(f, "{path}: not listed in the manifest"),
            Self::Symlink { path } => write!(f, "{path}: symlink, not followed"),
            Self::Special { path } => write!(f, "{path}: not a regular file or folder"),
            Self::NonUtf8 { path } => write!(f, "{path}: name is not valid UTF-8"),
            Self::ScanFailed { path, message } => write!(f, "{path}: can't list: {message}"),
        }
    }
}
