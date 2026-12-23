//! Writing an output folder (docs/spec/manifest.md, "Writing an output
//! folder"): a staging folder beside it, then renames.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;

use anyhow::{Context as _, ensure};
use parquet::file::reader::{FileReader as _, SerializedFileReader};
use rayon::prelude::*;

use super::inputs::list_files;
use super::manifest::{FILE_NAME, OutputRecord, StageManifest};
use crate::{hash, relpath};

/// The output folder and the two folders used while replacing it.
#[derive(Debug, Clone)]
pub struct Paths {
    pub output: PathBuf,
    pub staging: PathBuf,
    pub old: PathBuf,
    parent: PathBuf,
}

impl Paths {
    pub fn new(work: &Path, folder: &str) -> anyhow::Result<Self> {
        let output = relpath::join(work, folder);
        let (Some(parent), Some(name)) = (output.parent(), output.file_name()) else {
            anyhow::bail!("{} can't be an output folder", output.display());
        };
        let beside = |suffix: &str| {
            let mut hidden = OsString::from(".");
            hidden.push(name);
            hidden.push(suffix);
            parent.join(hidden)
        };
        Ok(Self {
            staging: beside(".staging"),
            old: beside(".old"),
            parent: parent.to_owned(),
            output,
        })
    }

    /// Deletes what an earlier failure left behind.
    pub fn remove_leftovers(&self) -> anyhow::Result<()> {
        for path in [&self.staging, &self.old] {
            remove(path).with_context(|| format!("can't delete {}", path.display()))?;
        }
        Ok(())
    }
}

/// The staging folder. Dropping it without [`publish`](Self::publish) deletes
/// it, after an error or a panic alike.
#[derive(Debug)]
pub struct Staging {
    paths: Paths,
    published: bool,
}

impl Staging {
    /// Creates an empty staging folder. The second value is a warning, if a
    /// btrfs setting could not be made.
    pub fn create(paths: Paths) -> anyhow::Result<(Self, Option<String>)> {
        fs::create_dir_all(&paths.parent)
            .and_then(|()| fs::create_dir(&paths.staging))
            .with_context(|| format!("can't create {}", paths.staging.display()))?;
        let staging = Self {
            paths,
            published: false,
        };
        let warning = turn_off_compression(staging.path());
        Ok((staging, warning))
    }

    pub fn path(&self) -> &Path {
        &self.paths.staging
    }

    /// Flushes every file to disk, and returns the size, hash and rows of
    /// each, sorted by path.
    pub fn flush(&self) -> anyhow::Result<Vec<OutputRecord>> {
        let files = list_files(self.path())?;
        ensure!(
            !files.iter().any(|path| path == FILE_NAME),
            "a stage must not write {FILE_NAME} itself"
        );
        files
            .into_par_iter()
            .map(|path| {
                let full = relpath::join(self.path(), &path);
                record(&full, path).with_context(|| format!("can't record {}", full.display()))
            })
            .collect()
    }

    /// Writes `stage.toml`, flushes the folders and puts the staging folder
    /// in place of the output folder. Returns the bytes of `stage.toml`, and
    /// a warning if the earlier output could not be deleted.
    pub fn publish(mut self, manifest: &StageManifest) -> anyhow::Result<(String, Option<String>)> {
        let text = toml::to_string(manifest).context("can't write stage.toml")?;
        crate::files::write_atomic(&self.path().join(FILE_NAME), &text)
            .context("can't write stage.toml")?;
        sync_folders(self.path()).context("can't flush the output folder")?;

        let Paths {
            output,
            staging,
            old,
            parent,
        } = &self.paths;
        let replaces = fs::symlink_metadata(output).is_ok();
        if replaces {
            fs::rename(output, old).with_context(|| {
                format!("can't replace {}; is a file in it open?", output.display())
            })?;
        }
        if let Err(err) = fs::rename(staging, output) {
            if replaces {
                fs::rename(old, output)
                    .with_context(|| format!("the earlier output is stuck at {}", old.display()))?;
            }
            return Err(err).with_context(|| format!("can't create {}", output.display()));
        }
        self.published = true;
        // The new output is in place. What is left of the old one is deleted
        // at the latest when the stage is started again.
        let warning = sync_folder(parent)
            .and_then(|()| remove(old))
            .err()
            .map(|err| format!("can't clean up {}: {err}", old.display()));
        Ok((text, warning))
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        if !self.published {
            // If this fails, the next run deletes the folder.
            let _ = remove(&self.paths.staging);
        }
    }
}

fn record(full: &Path, path: String) -> anyhow::Result<OutputRecord> {
    // Windows flushes only files opened for writing.
    let mut file = File::options().read(true).write(true).open(full)?;
    let hashed = hash::sha256_open(&mut file, &AtomicU64::new(0))?;
    file.sync_all()?;
    let rows = if path.ends_with(".parquet") {
        let reader = SerializedFileReader::new(file)?;
        let rows = reader.metadata().file_metadata().num_rows();
        Some(u64::try_from(rows).context("negative row count")?)
    } else {
        None
    };
    Ok(OutputRecord {
        path,
        size: hashed.bytes,
        rows,
        sha256: hashed.sha256,
    })
}

/// Deletes a file or a folder with everything in it, if it exists.
fn remove(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

fn sync_folders(folder: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            sync_folders(&entry.path())?;
        }
    }
    sync_folder(folder)
}

/// Makes renames and new files in a folder durable. Windows has no such call
/// for folders.
#[cfg(unix)]
fn sync_folder(folder: &Path) -> io::Result<()> {
    File::open(folder)?.sync_all()
}

#[cfg(not(unix))]
fn sync_folder(_: &Path) -> io::Result<()> {
    Ok(())
}

/// Turns btrfs compression off for an empty folder and what will be created
/// in it: Parquet is compressed already. Quiet on other file systems and
/// where there is no `btrfs` command; any other failure is a warning.
#[cfg(target_os = "linux")]
fn turn_off_compression(folder: &Path) -> Option<String> {
    let output = std::process::Command::new("btrfs")
        .args(["property", "set"])
        .arg(folder)
        .args(["compression", "none"])
        .env("LC_ALL", "C")
        .output();
    let message = match output {
        Ok(output) if output.status.success() => return None,
        Ok(output) => String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => return None,
        Err(err) => err.to_string(),
    };
    if message.contains("not a btrfs object") {
        return None;
    }
    Some(format!("btrfs compression is not turned off: {message}"))
}

#[cfg(not(target_os = "linux"))]
fn turn_off_compression(_: &Path) -> Option<String> {
    None
}
