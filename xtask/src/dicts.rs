//! `cargo xtask build-dicts`: writes the outputs of the dictionary build
//! (`docs/spec/dictionaries.md`, "Compiled outputs").

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{ErrorKind, Read as _};
use std::path::{Path, PathBuf};

use addrs_dict::{MAGIC, PARQUET_FILE};
use anyhow::{Context as _, bail};

pub struct Summary {
    /// How many TOML files were compiled.
    pub dictionaries: usize,
    /// The name and size of every file written.
    pub files: Vec<(String, usize)>,
    pub lookup_files: usize,
    pub lookup_bytes: usize,
}

/// Compiles the dictionaries in `root` and replaces `out_dir` with the
/// result.
///
/// The files are written to a folder next to `out_dir` first. So a build that
/// fails leaves `out_dir` as it was, and a language that is gone leaves no
/// file behind.
pub fn run(root: &Path, out_dir: &Path) -> anyhow::Result<Summary> {
    let out_dir = resolve(out_dir)?;
    check_replaceable(&out_dir)?;

    let dictionaries =
        addrs_dict::load(root).with_context(|| format!("failed to load {}", root.display()))?;
    let compiled = addrs_dict::compile(&dictionaries)
        .with_context(|| format!("failed to compile {}", root.display()))?;
    let lookup_files = compiled.lookups.len();
    let lookup_bytes = compiled.lookups.iter().map(|file| file.bytes.len()).sum();
    let mut files: Vec<_> = compiled
        .lookups
        .into_iter()
        .map(|file| (file.file_name(), file.bytes))
        .collect();
    files.push((PARQUET_FILE.to_owned(), compiled.parquet));

    let staging = sibling(&out_dir, "build-dicts-staging")?;
    let replaced = sibling(&out_dir, "build-dicts-replaced")?;
    for left_over in [&staging, &replaced] {
        remove(left_over)?;
    }
    fs::create_dir_all(&staging)
        .with_context(|| format!("failed to create {}", staging.display()))?;
    for (name, bytes) in &files {
        let path = staging.join(name);
        fs::write(&path, bytes).with_context(|| format!("failed to write {}", path.display()))?;
    }
    if out_dir.exists() {
        rename(&out_dir, &replaced)?;
    }
    rename(&staging, &out_dir)?;
    remove(&replaced)?;

    Ok(Summary {
        dictionaries: dictionaries.files.len(),
        files: files.into_iter().map(|(n, b)| (n, b.len())).collect(),
        lookup_files,
        lookup_bytes,
    })
}

/// The folder itself where `out_dir` is a link to one, so that the link is
/// kept.
fn resolve(out_dir: &Path) -> anyhow::Result<PathBuf> {
    match fs::canonicalize(out_dir) {
        Ok(path) => Ok(path),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(out_dir.to_path_buf()),
        Err(err) => Err(err).with_context(|| format!("failed to open {}", out_dir.display())),
    }
}

/// Refuses a folder with anything in it that an earlier build did not write.
fn check_replaceable(out_dir: &Path) -> anyhow::Result<()> {
    let entries = match fs::read_dir(out_dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(()),
        Err(err) => {
            return Err(err).with_context(|| format!("failed to list {}", out_dir.display()));
        }
    };
    for entry in entries {
        let entry = entry.with_context(|| format!("failed to list {}", out_dir.display()))?;
        let path = entry.path();
        let is_output = entry
            .file_type()
            .and_then(|kind| Ok(kind.is_file() && is_output(&path)?))
            .with_context(|| format!("failed to read {}", path.display()))?;
        if !is_output {
            bail!(
                "{} is not from an earlier build, and the whole folder would be replaced: \
                 choose another --out-dir",
                path.display()
            );
        }
    }
    Ok(())
}

fn is_output(path: &Path) -> std::io::Result<bool> {
    if path.file_name().is_some_and(|name| name == PARQUET_FILE) {
        return Ok(true);
    }
    if path.extension().is_none_or(|extension| extension != "fst") {
        return Ok(false);
    }
    // A gazetteer is an .fst file too.
    let mut start = Vec::new();
    File::open(path)?
        .take(MAGIC.len() as u64)
        .read_to_end(&mut start)?;
    Ok(start == MAGIC)
}

/// A hidden folder next to `out_dir`, for this command only.
pub fn sibling(out_dir: &Path, purpose: &str) -> anyhow::Result<PathBuf> {
    let Some(name) = out_dir.file_name() else {
        bail!("{} can't be replaced", out_dir.display());
    };
    let mut hidden = OsString::from(".");
    hidden.push(name);
    hidden.push(format!(".{purpose}"));
    Ok(out_dir.with_file_name(hidden))
}

pub fn remove(folder: &Path) -> anyhow::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(err) if err.kind() != ErrorKind::NotFound => {
            Err(err).with_context(|| format!("failed to remove {}", folder.display()))
        }
        _ => Ok(()),
    }
}

pub fn rename(from: &Path, to: &Path) -> anyhow::Result<()> {
    fs::rename(from, to)
        .with_context(|| format!("failed to move {} to {}", from.display(), to.display()))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn fixture(name: &str) -> PathBuf {
        crate::workspace_root().join("testdata/dict").join(name)
    }

    fn contents(folder: &Path) -> BTreeMap<String, Vec<u8>> {
        fs::read_dir(folder)
            .expect("lists")
            .map(|entry| {
                let path = entry.expect("entry").path();
                let name = path.file_name().expect("name").to_string_lossy();
                (name.into_owned(), fs::read(&path).expect("reads"))
            })
            .collect()
    }

    #[test]
    fn writes_the_outputs_and_the_same_ones_again() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let (first, second) = (tmp.path().join("new/first"), tmp.path().join("second"));
        let summary = run(&fixture("build"), &first).expect("builds");
        run(&fixture("build"), &second).expect("builds");
        let files = contents(&first);
        let names: Vec<_> = files.keys().map(String::as_str).collect();
        assert_eq!(
            names,
            ["all.fst", "de.fst", PARQUET_FILE, "en.fst", "tr.fst"]
        );
        assert!(files == contents(&second), "the two builds differ");
        assert_eq!((summary.dictionaries, summary.lookup_files), (9, 4));
        let sizes = files.iter().filter(|(name, _)| name.ends_with(".fst"));
        assert_eq!(summary.lookup_bytes, sizes.map(|(_, b)| b.len()).sum());
    }

    #[test]
    fn replaces_an_earlier_build_as_a_whole() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let out = tmp.path().join("out");
        run(&fixture("build"), &out).expect("builds");
        run(&fixture("l8/pass"), &out).expect("builds");
        let names: Vec<_> = contents(&out).into_keys().collect();
        assert_eq!(names, [PARQUET_FILE, "en.fst"]);
        // Nothing is left next to it.
        assert_eq!(fs::read_dir(tmp.path()).expect("lists").count(), 1);
    }

    #[test]
    fn refuses_a_folder_with_other_files() {
        let tmp = tempfile::tempdir().expect("tempdir");
        for name in ["notes.txt", "us.fst"] {
            let out = tmp.path().join(name).join("out");
            fs::create_dir_all(&out).expect("creates");
            fs::write(out.join(name), "mine").expect("writes");
            let err = run(&fixture("build"), &out).err().expect("is refused");
            assert!(err.to_string().contains(name), "{err}");
            assert_eq!(contents(&out).len(), 1);
        }
    }

    #[test]
    fn failed_build_leaves_the_earlier_one() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let out = tmp.path().join("out");
        run(&fixture("build"), &out).expect("builds");
        let before = contents(&out);
        run(&fixture("t1/fail"), &out).err().expect("fails");
        // No dictionaries yet.
        let empty = tmp.path().join("empty");
        fs::create_dir(&empty).expect("creates");
        run(&empty, &out).err().expect("fails");
        assert!(before == contents(&out));
    }
}
