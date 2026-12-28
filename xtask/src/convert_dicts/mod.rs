//! `cargo xtask convert-libpostal-dicts`: converts libpostal's dictionaries
//! to TOML, once (`docs/spec/dictionaries.md`, "Converting libpostal's
//! dictionaries").

mod convert;
#[cfg_attr(not(test), expect(dead_code, reason = "check_source is for the tests"))]
pub mod coverage;
pub mod exclusions;
pub mod render;
mod source;
mod summary;
#[cfg(test)]
mod tests;

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail, ensure};

use self::exclusions::Exclusions;
use self::source::UPSTREAM_DIR;
use crate::eval_data::tools::{git, hash_bytes};

/// The list of lines to leave out, from the workspace root.
pub const EXCLUSIONS: &str = "configs/libpostal-exclusions.toml";

pub struct Options {
    /// The root of a libpostal checkout.
    pub libpostal_src: PathBuf,
    /// The list of lines to leave out.
    pub exclusions: PathBuf,
    pub taplo_config: PathBuf,
    /// The dictionaries folder.
    pub out_dir: PathBuf,
}

/// Counts over the whole conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    pub files_read: usize,
    pub files_written: usize,
    pub entries: usize,
    pub phrases: usize,
    pub bytes: usize,
}

/// Converts the checkout and fills `out_dir`, which may hold a README and
/// nothing else.
pub fn run(options: &Options) -> anyhow::Result<Totals> {
    let exclusions = Exclusions::load(&options.exclusions)?;
    check_checkout(
        &options.libpostal_src,
        &exclusions.libpostal_commit,
        UPSTREAM_DIR,
    )?;
    render::check_taplo()?;
    let format = |text: &str| render::taplo(&options.taplo_config, text);
    write(
        &options.libpostal_src,
        &exclusions,
        &options.out_dir,
        &format,
    )
}

/// Refuses a checkout at another commit, or with changes in `folder`.
pub fn check_checkout(libpostal: &Path, commit: &str, folder: &str) -> anyhow::Result<()> {
    let head = git(libpostal, &["rev-parse", "HEAD"])?;
    ensure!(
        head == commit,
        "{} is at commit {head}, not {commit}",
        libpostal.display()
    );
    let changes = git(libpostal, &["status", "--porcelain", "--", folder])?;
    ensure!(
        changes.is_empty(),
        "{} has local changes in {folder}:\n{changes}",
        libpostal.display()
    );
    Ok(())
}

/// Everything after the checks of the checkout and of taplo. `format` lays
/// out a TOML file.
///
/// The files are written to a folder next to `out_dir`, checked there, and
/// moved only then.
fn write(
    libpostal: &Path,
    exclusions: &Exclusions,
    out_dir: &Path,
    format: &dyn Fn(&str) -> anyhow::Result<String>,
) -> anyhow::Result<Totals> {
    check_unused(out_dir)?;
    let files = source::read_all(libpostal)?;
    let mut conversion = convert::convert(&files, exclusions)?;

    let staging = crate::dicts::sibling(out_dir, "convert-libpostal-dicts")?;
    crate::dicts::remove(&staging)?;
    let mut totals = Totals {
        files_read: files.len(),
        files_written: conversion.outputs.len(),
        entries: 0,
        phrases: 0,
        bytes: 0,
    };
    let mut save = |path: &str, text: &str| {
        let text = format(text).with_context(|| format!("failed to format {path}"))?;
        let target = staging.join(path);
        let folder = target.parent().unwrap_or(&staging);
        fs::create_dir_all(folder)
            .and_then(|()| fs::write(&target, &text))
            .with_context(|| format!("failed to write {}", target.display()))?;
        totals.bytes += text.len();
        anyhow::Ok(hash_bytes(text.as_bytes()))
    };
    for output in &conversion.outputs {
        let text = render::dictionary(output, &exclusions.libpostal_commit);
        let sha256 = save(&output.path, &text)?;
        for record in &mut conversion.summary.files {
            if record.output.as_ref() == Some(&output.path) {
                record.output_sha256 = Some(sha256.clone());
                totals.entries += record.entries_written;
                totals.phrases += record.phrases_written;
            }
        }
    }
    let text = toml::to_string(&conversion.summary).context("failed to serialize the summary")?;
    save(summary::FILE_NAME, &text)?;

    let edited = coverage::check(&staging, exclusions).context("the conversion is wrong")?;
    ensure!(edited.is_empty(), "files changed while they were written");
    install(&staging, out_dir)?;
    crate::dicts::remove(&staging)?;
    Ok(totals)
}

/// The conversion runs once. After that the files are edited by hand, so
/// they are never replaced.
fn check_unused(out_dir: &Path) -> anyhow::Result<()> {
    let read = || format!("failed to list {}", out_dir.display());
    let entries = match fs::read_dir(out_dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err).with_context(read),
    };
    for entry in entries {
        let entry = entry.with_context(read)?;
        if entry.file_name() != "README.md" {
            bail!(
                "{} is there already, and dictionaries are edited by hand after the conversion: \
                 choose another --out-dir",
                entry.path().display()
            );
        }
    }
    Ok(())
}

fn install(staging: &Path, out_dir: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(out_dir)
        .with_context(|| format!("failed to create {}", out_dir.display()))?;
    let read = || format!("failed to list {}", staging.display());
    for entry in fs::read_dir(staging).with_context(read)? {
        let entry = entry.with_context(read)?;
        crate::dicts::rename(&entry.path(), &out_dir.join(entry.file_name()))?;
    }
    Ok(())
}
