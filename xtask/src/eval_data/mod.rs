//! `cargo xtask fetch-eval-data`: downloads the evaluation-only third-party
//! data listed in `configs/eval-data.toml` into `$ADDRS_EVAL_DIR`.
//!
//! Layout of the eval directory:
//!
//! ```text
//! $ADDRS_EVAL_DIR/
//!   manifest.toml           what is installed, with URL, version, license, hash
//!   downloads/<set>/<file>  each verified download, kept so reruns can skip it
//!   <set>/                  the installed set: archives unpacked, other files copied
//! ```
//!
//! A download is only moved into `downloads/` once its SHA-256 and size match
//! the list. `--pin` records the hash, size and date of files that have none
//! yet; it never changes a recorded hash, which takes `--repin`.

mod list;
mod manifest;
pub mod tools;

#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};

use self::list::{EvalList, Pin};
use self::manifest::{EvalManifest, Libpostal, ManifestSet};

/// How `--pin` / `--repin` treat recorded hashes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinMode {
    /// Every file must already be pinned; downloads are checked against it.
    Check,
    /// Record files with no hash yet; check the rest.
    Pin,
    /// Download every file again and record what it is now.
    Repin,
}

#[derive(Debug, Clone)]
pub struct Options {
    /// `configs/eval-data.toml`.
    pub list: PathBuf,
    /// `$ADDRS_EVAL_DIR`.
    pub eval_dir: PathBuf,
    pub mode: PinMode,
    /// A libpostal checkout whose commit is recorded in the manifest.
    pub libpostal_src: Option<PathBuf>,
}

/// What a run did, for the closing message and for tests.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Summary {
    /// Files already present with the pinned hash.
    pub present: usize,
    /// Files downloaded and checked against their pinned hash.
    pub downloaded: usize,
    /// Files whose hash was recorded or changed in the list.
    pub pinned: usize,
    /// Sets (re)installed into their directory.
    pub installed: usize,
}

pub fn run(opts: &Options) -> anyhow::Result<Summary> {
    let mut list = EvalList::load(&opts.list)?;
    if opts.mode == PinMode::Check {
        let unpinned: Vec<String> = list
            .sets
            .iter()
            .flat_map(|set| {
                set.files
                    .iter()
                    .filter(|file| file.pin().is_none())
                    .map(move |file| format!("{}/{}", set.id, file.name))
            })
            .collect();
        if !unpinned.is_empty() {
            bail!(
                "no pinned hash for {}; run with --pin to record one, then review the change to {}",
                unpinned.join(", "),
                opts.list.display()
            );
        }
    }

    fs::create_dir_all(&opts.eval_dir)
        .with_context(|| format!("failed to create {}", opts.eval_dir.display()))?;
    let manifest_path = opts.eval_dir.join("manifest.toml");
    let previous = EvalManifest::load(&manifest_path)?;
    let libpostal = match &opts.libpostal_src {
        Some(dir) => Some(libpostal_checkout(dir)?),
        None => previous.as_ref().and_then(|m| m.libpostal.clone()),
    };

    let today = tools::today();
    let mut summary = Summary::default();
    for index in 0..list.sets.len() {
        let id = list.sets[index].id.clone();
        let download_dir = opts.eval_dir.join("downloads").join(&id);
        fs::create_dir_all(&download_dir)
            .with_context(|| format!("failed to create {}", download_dir.display()))?;
        let mut fetched_any = false;
        for file_index in 0..list.sets[index].files.len() {
            let file = &list.sets[index].files[file_index];
            let label = format!("{id}/{}", file.name);
            let dest = download_dir.join(&file.name);
            match fetch_file(file, &dest, opts.mode, today, &label)? {
                Fetched::Present => summary.present += 1,
                Fetched::Downloaded => {
                    summary.downloaded += 1;
                    fetched_any = true;
                }
                Fetched::Pinned(pin) => {
                    list.sets[index].files[file_index].set_pin(pin);
                    list.save(&opts.list)?;
                    summary.pinned += 1;
                    fetched_any = true;
                }
                Fetched::Unchanged => fetched_any = true,
            }
        }

        let set = &list.sets[index];
        let entry = ManifestSet::from_list(set);
        let installed = previous
            .as_ref()
            .and_then(|m| m.set(&id))
            .is_some_and(|old| old.files == entry.files);
        let dir = opts.eval_dir.join(&entry.dir);
        if fetched_any || !installed || !dir.is_dir() {
            install(set, &opts.eval_dir)?;
            summary.installed += 1;
        }
    }

    let manifest = EvalManifest {
        format: manifest::FORMAT,
        libpostal,
        sets: list.sets.iter().map(ManifestSet::from_list).collect(),
    };
    manifest.save(&manifest_path)?;
    Ok(summary)
}

enum Fetched {
    /// Already downloaded with the pinned hash.
    Present,
    /// Downloaded and matched the pinned hash.
    Downloaded,
    /// Downloaded and recorded: a new pin, or a changed one under `--repin`.
    Pinned(Pin),
    /// Downloaded under `--repin` and still matches the recorded pin.
    Unchanged,
}

fn fetch_file(
    file: &list::File,
    dest: &Path,
    mode: PinMode,
    today: toml::value::Datetime,
    label: &str,
) -> anyhow::Result<Fetched> {
    let pinned = file.pin();
    if let (Some(pin), PinMode::Check | PinMode::Pin) = (&pinned, mode) {
        if dest.is_file() {
            let (sha256, size) = tools::hash_file(dest)?;
            if sha256 == pin.sha256 && size == pin.size {
                eprintln!("{label}: present, hash matches");
                return Ok(Fetched::Present);
            }
            eprintln!("{label}: present but its hash differs; downloading again");
        }
        let (sha256, size) = download_to(file, dest, label)?;
        if sha256 != pin.sha256 || size != pin.size {
            fs::remove_file(part_path(dest)).ok();
            bail!(
                "{label}: the download does not match the pinned file \
                 (expected sha256 {} and {} bytes, got {sha256} and {size} bytes). \
                 If the source changed on purpose, run with --repin and review the change",
                pin.sha256,
                pin.size
            );
        }
        commit_download(dest)?;
        eprintln!("{label}: downloaded, hash matches");
        return Ok(Fetched::Downloaded);
    }

    // No pin yet (under --pin), or --repin.
    let (sha256, size) = download_to(file, dest, label)?;
    commit_download(dest)?;
    if let Some(pin) = pinned
        && pin.sha256 == sha256
        && pin.size == size
    {
        eprintln!("{label}: downloaded again, unchanged");
        return Ok(Fetched::Unchanged);
    }
    eprintln!("{label}: pinned sha256 {sha256}, {size} bytes");
    Ok(Fetched::Pinned(Pin {
        sha256,
        size,
        retrieved: today,
    }))
}

/// Downloads `file` next to `dest` and returns its hash and size.
fn download_to(file: &list::File, dest: &Path, label: &str) -> anyhow::Result<(String, u64)> {
    let part = part_path(dest);
    fs::remove_file(&part).ok();
    eprintln!("{label}: downloading {}", file.url);
    if let Err(err) = tools::download(&file.url, &part) {
        fs::remove_file(&part).ok();
        return Err(err.context(label.to_owned()));
    }
    tools::hash_file(&part)
}

fn commit_download(dest: &Path) -> anyhow::Result<()> {
    fs::rename(part_path(dest), dest)
        .with_context(|| format!("failed to move the download into {}", dest.display()))
}

fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    dest.with_file_name(name)
}

/// Rebuilds `<eval_dir>/<set>/` from the verified downloads, in a staging
/// directory first so a failure never leaves a half-installed set.
fn install(set: &list::Set, eval_dir: &Path) -> anyhow::Result<()> {
    let dir = eval_dir.join(&set.id);
    let staging = eval_dir.join(format!(".{}.staging", set.id));
    remove_dir_if_present(&staging)?;
    fs::create_dir(&staging).with_context(|| format!("failed to create {}", staging.display()))?;
    for file in &set.files {
        let src = eval_dir.join("downloads").join(&set.id).join(&file.name);
        if file.unpack {
            tools::unpack_tar(&src, &staging)?;
        } else {
            let to = staging.join(&file.name);
            if to.exists() {
                bail!(
                    "{}: {} is already in the set's directory",
                    set.id,
                    file.name
                );
            }
            fs::copy(&src, &to)
                .with_context(|| format!("failed to copy {} to {}", src.display(), to.display()))?;
        }
    }
    remove_dir_if_present(&dir)?;
    fs::rename(&staging, &dir)
        .with_context(|| format!("failed to move {} into place", dir.display()))?;
    eprintln!("{}: installed in {}", set.id, dir.display());
    Ok(())
}

fn remove_dir_if_present(dir: &Path) -> anyhow::Result<()> {
    match fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err).with_context(|| format!("failed to remove {}", dir.display())),
    }
}

fn libpostal_checkout(dir: &Path) -> anyhow::Result<Libpostal> {
    let checkout = tools::libpostal_checkout(dir)
        .with_context(|| format!("failed to read the libpostal checkout in {}", dir.display()))?;
    let description =
        Libpostal::describe(&checkout.version, &checkout.built_from, &checkout.commit);
    eprintln!(
        "{description}{}",
        if checkout.modified {
            ", with local changes"
        } else {
            ""
        }
    );
    Ok(Libpostal {
        description,
        version: checkout.version,
        built_from: checkout.built_from,
        commit: checkout.commit,
        modified: checkout.modified,
        recorded: tools::today(),
    })
}

/// Writes `bytes` to `path` through a temporary file in the same directory,
/// so readers never see a half-written file.
fn write_atomic(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, bytes).with_context(|| format!("failed to write {}", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("failed to replace {}", path.display()))
}
