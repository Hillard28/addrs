//! The commit a stage ran from (docs/spec/manifest.md, "Commit").

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{Context as _, bail};

/// The checked-out commit, and whether the working tree had changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// In full; `None` outside a git repository.
    pub id: Option<String>,
    pub dirty: bool,
}

impl Commit {
    pub fn of(repository: &Path) -> anyhow::Result<Self> {
        let Some(id) = git(repository, &["rev-parse", "--verify", "HEAD"])? else {
            return Ok(Self {
                id: None,
                dirty: true,
            });
        };
        // Untracked files count, whatever the user's git settings say.
        let arguments = ["status", "--porcelain", "--untracked-files=normal"];
        let status = git(repository, &arguments)?.context("the repository disappeared")?;
        Ok(Self {
            id: Some(id.trim().to_owned()),
            dirty: !status.is_empty(),
        })
    }
}

/// The top folder of the repository that `folder` is in, or `folder` itself
/// outside a repository.
pub fn repository_root(folder: &Path) -> anyhow::Result<PathBuf> {
    let root = git(folder, &["rev-parse", "--show-toplevel"])?;
    Ok(match root {
        Some(root) => PathBuf::from(root.trim_end_matches(['\r', '\n'])),
        None => folder.to_owned(),
    })
}

/// Runs git. `None` outside a repository; any other failure is an error.
pub(super) fn git(folder: &Path, arguments: &[&str]) -> anyhow::Result<Option<String>> {
    let output = git_output(folder, arguments)?;
    if output.status.success() {
        let text = String::from_utf8(output.stdout).context("git's output isn't UTF-8")?;
        return Ok(Some(text));
    }
    let message = String::from_utf8_lossy(&output.stderr);
    if message.contains("not a git repository") {
        return Ok(None);
    }
    bail!("git {} failed: {}", arguments.join(" "), message.trim());
}

pub(super) fn git_output(folder: &Path, arguments: &[&str]) -> anyhow::Result<Output> {
    Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(folder)
        .args(arguments)
        // The message above is matched in English.
        .env("LC_ALL", "C")
        .output()
        .context("can't run git, which datagen needs to record its commit")
}
