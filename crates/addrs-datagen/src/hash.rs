//! SHA-256 over a file's exact bytes, streamed (docs/spec/manifest.md,
//! "Hashing rule").

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use sha2::{Digest as _, Sha256};

const CHUNK: usize = 8 * 1024 * 1024;

/// The hash of a file and how many bytes were read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hashed {
    pub sha256: String,
    pub bytes: u64,
}

/// Why hashing a file failed.
#[derive(Debug)]
pub enum HashError {
    Io(io::Error),
    /// The opened file is not the one checked earlier without following
    /// symlinks, or not a regular file.
    Replaced,
}

/// Hashes the file at `path`, adding the bytes read to `progress` as it
/// goes. `checked` is the file's metadata from the earlier symlink-free
/// check; the opened file must be the same file.
pub fn sha256_file(
    path: &Path,
    checked: &fs::Metadata,
    progress: &AtomicU64,
) -> Result<Hashed, HashError> {
    let mut file = File::open(path).map_err(HashError::Io)?;
    let opened = file.metadata().map_err(HashError::Io)?;
    if !opened.is_file() || !same_file(checked, &opened) {
        return Err(HashError::Replaced);
    }
    sha256_open(&mut file, progress).map_err(HashError::Io)
}

/// Hashes an open file from its current position to its end, adding the bytes
/// read to `progress` as it goes.
pub fn sha256_open(file: &mut File, progress: &AtomicU64) -> io::Result<Hashed> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; CHUNK];
    let mut bytes = 0_u64;
    loop {
        let n = match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        };
        hasher.update(&buf[..n]);
        // usize to u64 never truncates on supported platforms.
        let n = n as u64;
        bytes += n;
        progress.fetch_add(n, Ordering::Relaxed);
    }
    Ok(Hashed {
        sha256: hex(&hasher.finalize()),
        bytes,
    })
}

/// SHA-256 of bytes already in memory, as lowercase hex.
pub fn sha256_bytes(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// Whether `value` is a SHA-256 written per the hashing rule.
pub fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(DIGITS[usize::from(b >> 4)]));
        out.push(char::from(DIGITS[usize::from(b & 0x0f)]));
    }
    out
}

#[cfg(unix)]
fn same_file(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    a.dev() == b.dev() && a.ino() == b.ino()
}

#[cfg(not(unix))]
fn same_file(_: &fs::Metadata, _: &fs::Metadata) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_digests() {
        assert_eq!(
            sha256_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn file_hash_matches_bytes_across_chunks() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("f");
        // More than one chunk, not a multiple of it.
        let data: Vec<u8> = (0..CHUNK + 12_345).map(|i| (i % 251) as u8).collect();
        fs::write(&path, &data).expect("write");
        let meta = fs::symlink_metadata(&path).expect("stat");
        let progress = AtomicU64::new(0);
        let hashed = sha256_file(&path, &meta, &progress).expect("hash");
        assert_eq!(hashed.sha256, sha256_bytes(&data));
        assert_eq!(hashed.bytes, data.len() as u64);
        assert_eq!(progress.load(Ordering::Relaxed), data.len() as u64);
    }

    #[test]
    fn sha256_hex_format() {
        assert!(is_sha256_hex(&"a".repeat(64)));
        assert!(!is_sha256_hex(&"A".repeat(64)));
        assert!(!is_sha256_hex(&"a".repeat(63)));
        assert!(!is_sha256_hex(&"g".repeat(64)));
    }
}
