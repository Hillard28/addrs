//! Set folders: `<root>/test-sets/<set-id>/<version>/`, frozen once
//! written.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};

use super::{RECORDS_FILE, SET_RECORD_FILE};

/// `<root>/test-sets/<set-id>`.
pub fn set_dir(root: &Path, set_id: &str) -> PathBuf {
    root.join("test-sets").join(set_id)
}

/// Writes a set version folder atomically: into a staging folder beside
/// it, then renamed into place. Refuses to touch a version that exists.
pub fn write_set(
    set_dir: &Path,
    version: u32,
    records: &[u8],
    set_record: &str,
) -> anyhow::Result<PathBuf> {
    let dir = set_dir.join(version.to_string());
    if exists(&dir)? {
        bail!(
            "{} already exists: set versions are frozen; write a new version instead",
            dir.display()
        );
    }
    fs::create_dir_all(set_dir)
        .with_context(|| format!("failed to create {}", set_dir.display()))?;
    let staging = set_dir.join(format!(".{version}.staging"));
    if exists(&staging)? {
        fs::remove_dir_all(&staging)
            .with_context(|| format!("failed to remove {}", staging.display()))?;
    }
    fs::create_dir(&staging).with_context(|| format!("failed to create {}", staging.display()))?;
    for (name, bytes) in [
        (RECORDS_FILE, records),
        (SET_RECORD_FILE, set_record.as_bytes()),
    ] {
        let path = staging.join(name);
        fs::write(&path, bytes).with_context(|| format!("failed to write {}", path.display()))?;
    }
    fs::rename(&staging, &dir)
        .with_context(|| format!("failed to move {} into place", dir.display()))?;
    Ok(dir)
}

fn exists(path: &Path) -> anyhow::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err).with_context(|| format!("failed to check {}", path.display())),
    }
}
