//! Why dictionaries can't be loaded.

use std::fmt;
use std::io;
use std::path::PathBuf;

/// Why [`load`](crate::load) failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LoadError {
    #[error("can't read {}", path.display())]
    Read { path: PathBuf, source: io::Error },

    #[error(transparent)]
    Invalid(Invalid),
}

/// Every problem found, and what could not be checked because of them.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub struct Invalid {
    /// Sorted by file, then line, then rule.
    pub problems: Vec<Problem>,
    /// Sorted by file. Fixing one of these files may bring up problems that
    /// are not in `problems`.
    pub skipped: Vec<Skipped>,
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.problems.len();
        let s = if count == 1 { "" } else { "s" };
        write!(f, "{count} problem{s} in the dictionaries")?;
        for problem in &self.problems {
            write!(f, "\n{problem}")?;
        }
        for skipped in &self.skipped {
            write!(f, "\n{skipped}")?;
        }
        Ok(())
    }
}

/// One broken rule.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Problem {
    /// The path from the dictionaries folder, with `/` separators.
    pub file: String,
    /// 1-based. `None` if the problem is the file itself.
    pub line: Option<usize>,
    pub rule: Rule,
    /// `None` if the problem is not in an entry.
    pub entry: Option<EntryName>,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.file)?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
        }
        write!(f, ": {}: ", self.rule)?;
        if let Some(entry) = &self.entry {
            write!(f, "{entry}: ")?;
        }
        f.write_str(&self.message)
    }
}

/// How a problem names the entry it is in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryName {
    Canonical(String),
    /// For an entry without a usable canonical form: its place in the file,
    /// counted from 1.
    Position(usize),
}

impl fmt::Display for EntryName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Canonical(canonical) => write!(f, "entry {canonical:?}"),
            Self::Position(position) => write!(f, "entry number {position}"),
        }
    }
}

/// A file that kept entries from being compared for ambiguity (A1 to A4).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Skipped {
    /// The file that could not be read in full.
    pub file: String,
    /// The directories whose entries were not compared, sorted.
    pub directories: Vec<String>,
}

impl fmt::Display for Skipped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "note: ambiguity (A1 to A4) not checked for {}, because {} can't be read in full. \
             Fixing it may bring up more problems.",
            self.directories.join(", "),
            self.file
        )
    }
}

/// Declares [`Rule`] and its list.
macro_rules! rules {
    ($($rule:ident)*) => {
        /// The ID of a rule in the spec's "Checks" section. F1 is not here:
        /// taplo checks it. More may be added.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[non_exhaustive]
        pub enum Rule {
            $($rule,)*
        }

        impl Rule {
            /// Every rule, in the spec's order.
            pub const ALL: &[Rule] = &[$(Rule::$rule,)*];

            /// The rule's ID (`L1`).
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Rule::$rule => stringify!($rule),)*
                }
            }
        }
    };
}

rules! { L1 L2 L3 L4 L5 L6 L7 L8 L9 T1 T2 T3 T4 T5 T6 E1 E2 E3 A1 A2 A3 A4 }

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
