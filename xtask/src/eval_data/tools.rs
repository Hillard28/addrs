//! Helpers around external tools and files: `curl` downloads, `tar`
//! archives, SHA-256, git, and today's date.
//!
//! Downloads and archives go through the system `curl` and `tar`, as
//! libpostal's own download script does; both ship with Linux, macOS and
//! Windows 10 and later.

use std::fs;
use std::io::{IsTerminal as _, Read as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, bail, ensure};
use sha2::{Digest as _, Sha256};
use toml::value::Datetime;

/// Hex SHA-256 and byte length of the file at `path`.
pub fn hash_file(path: &Path) -> anyhow::Result<(String, u64)> {
    let mut file =
        fs::File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0; 1 << 20];
    let mut size = 0u64;
    loop {
        let n = file
            .read(&mut buf)
            .with_context(|| format!("failed to read {}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        size += n as u64;
    }
    Ok((hex(&hasher.finalize()), size))
}

/// Hex SHA-256 of `bytes`.
pub fn hash_bytes(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Downloads `url` to `dest` with curl, following redirects only over
/// HTTPS. Shows curl's progress bar when stderr is a terminal.
pub fn download(url: &str, dest: &Path) -> anyhow::Result<()> {
    let mut cmd = Command::new("curl");
    cmd.args([
        "--fail",
        "--location",
        "--proto-redir",
        "=https",
        "--retry",
        "3",
        "--show-error",
    ]);
    if std::io::stderr().is_terminal() {
        cmd.arg("--progress-bar");
    } else {
        cmd.arg("--silent");
    }
    cmd.arg("--output").arg(dest).arg(url);
    run(&mut cmd).with_context(|| format!("failed to download {url}"))
}

/// The member paths of a `.tar.gz` archive.
pub fn list_tar(archive: &Path) -> anyhow::Result<Vec<String>> {
    let output = Command::new("tar")
        .arg("-tzf")
        .arg(archive)
        .stdin(Stdio::null())
        .output()
        .context("failed to run tar; is it installed?")?;
    ensure!(
        output.status.success(),
        "tar could not list {}: {}",
        archive.display(),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let text = String::from_utf8(output.stdout)
        .with_context(|| format!("{} has a member path that is not UTF-8", archive.display()))?;
    Ok(text.lines().map(str::to_owned).collect())
}

/// Rejects archive members that would land outside the directory they are
/// unpacked into: absolute paths, drive prefixes and `..` components.
pub fn check_member(member: &str) -> anyhow::Result<()> {
    let bytes = member.as_bytes();
    let absolute = member.starts_with('/')
        || member.starts_with('\\')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':');
    ensure!(!absolute, "archive member `{member}` has an absolute path");
    ensure!(
        !member.split(['/', '\\']).any(|part| part == ".."),
        "archive member `{member}` reaches outside its directory"
    );
    ensure!(
        !member.chars().any(char::is_control),
        "archive member {member:?} has a control character"
    );
    Ok(())
}

/// Unpacks a `.tar.gz` archive into `dir`, after checking every member path.
pub fn unpack_tar(archive: &Path, dir: &Path) -> anyhow::Result<()> {
    let members = list_tar(archive)?;
    ensure!(!members.is_empty(), "{} is empty", archive.display());
    for member in &members {
        check_member(member)
            .with_context(|| format!("refusing to unpack {}", archive.display()))?;
    }
    let mut cmd = Command::new("tar");
    cmd.arg("-xzf").arg(archive).arg("-C").arg(dir);
    run(&mut cmd).with_context(|| format!("failed to unpack {}", archive.display()))
}

/// What a libpostal checkout is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkout {
    /// `LIBPOSTAL_VERSION` from `configure.ac`.
    pub version: String,
    /// `tag <name>` when HEAD is exactly a tag, otherwise the branch name.
    pub built_from: String,
    pub commit: String,
    /// Whether tracked files differ from the commit.
    pub modified: bool,
}

/// Reads a libpostal checkout: its version from `configure.ac`, and from git
/// its commit, the tag or branch it is on, and whether it has local changes.
pub fn libpostal_checkout(dir: &Path) -> anyhow::Result<Checkout> {
    let configure = dir.join("configure.ac");
    let text = fs::read_to_string(&configure)
        .with_context(|| format!("failed to read {}", configure.display()))?;
    let version = configure_version(&text).with_context(|| {
        format!(
            "no m4_define([LIBPOSTAL_VERSION], [...]) in {}",
            configure.display()
        )
    })?;
    let commit = git(dir, &["rev-parse", "HEAD"])?;
    ensure!(
        commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()),
        "unexpected commit hash `{commit}` from {}",
        dir.display()
    );
    let built_from = match git(dir, &["describe", "--tags", "--exact-match", "HEAD"]) {
        Ok(tag) => format!("tag {tag}"),
        Err(_) => {
            let branch = git(dir, &["symbolic-ref", "--short", "HEAD"])
                .context("HEAD is neither a tag nor a branch; check out one of them")?;
            ensure!(!branch.is_empty(), "HEAD is not on a branch");
            branch
        }
    };
    let status = git(dir, &["status", "--porcelain", "--untracked-files=no"])?;
    Ok(Checkout {
        version,
        built_from,
        commit,
        modified: !status.is_empty(),
    })
}

/// The version in `m4_define([LIBPOSTAL_VERSION], [1.1.4])`.
pub fn configure_version(configure_ac: &str) -> Option<String> {
    configure_ac.lines().find_map(|line| {
        let rest = line
            .trim()
            .strip_prefix("m4_define([LIBPOSTAL_VERSION],")?
            .trim()
            .strip_prefix('[')?;
        let version = rest.split(']').next()?.trim();
        let valid = !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        valid.then(|| version.to_owned())
    })
}

/// Runs git in `dir` and gives back its trimmed output.
pub fn git(dir: &Path, args: &[&str]) -> anyhow::Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .context("failed to run git; is it installed?")?;
    ensure!(
        output.status.success(),
        "`git {}` failed in {}: {}",
        args.join(" "),
        dir.display(),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn run(cmd: &mut Command) -> anyhow::Result<()> {
    let program = cmd.get_program().to_string_lossy().into_owned();
    let status = cmd
        .stdin(Stdio::null())
        .status()
        .with_context(|| format!("failed to run {program}; is it installed?"))?;
    if !status.success() {
        bail!("{program} exited with {status}");
    }
    Ok(())
}

/// Today's date in UTC.
pub fn today() -> Datetime {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    date_from_days(i64::try_from(secs / 86_400).unwrap_or(0))
}

/// The calendar date `days` days after 1970-01-01 (proleptic Gregorian;
/// Howard Hinnant's `civil_from_days`).
pub fn date_from_days(days: i64) -> Datetime {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
        .parse()
        .expect("a formatted date parses")
}

/// A `file://` URL for a local path (used by tests).
#[cfg(test)]
pub fn file_url(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let path = path.strip_prefix("//?/").unwrap_or(&path);
    if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    }
}
