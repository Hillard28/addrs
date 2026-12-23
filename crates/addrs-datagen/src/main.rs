//! Training data pipeline for addrs.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use addrs_datagen::adopt;
use anyhow::{Context as _, bail};
use clap::{Args, Parser, Subcommand};

/// Training data pipeline for addrs.
///
/// Each path comes from its flag, then its environment variable, then `.env`
/// in the current directory or one of its parents.
#[derive(Debug, Parser)]
#[command(name = "datagen", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Check raw datasets already downloaded and register them.
    ///
    /// Reads each raw `_manifest.json`, checks every listed file's size and
    /// SHA-256 and the source's license entry, and writes
    /// `$ADDRS_WORK_DIR/sources/<pipeline>/<product>/<version>/manifest.toml`.
    /// Nothing is downloaded. See docs/spec/manifest.md.
    Adopt(AdoptArgs),
}

#[derive(Debug, Args)]
struct AdoptArgs {
    /// Raw `_manifest.json` to adopt, relative to ADDRS_RAW_DIR (for example
    /// geonames/postal_codes/2026-12-16/_manifest.json); repeat or list
    /// several. An absolute path must still be under ADDRS_RAW_DIR.
    #[arg(long = "manifest", value_name = "PATH", required = true, num_args = 1..)]
    manifests: Vec<PathBuf>,

    /// Raw source data (read-only).
    #[arg(long, env = "ADDRS_RAW_DIR", value_name = "DIR")]
    raw_dir: PathBuf,

    /// Intermediate Parquet, DuckDB spill, training shards and adopted-source
    /// manifests.
    #[arg(long, env = "ADDRS_WORK_DIR", value_name = "DIR")]
    work_dir: PathBuf,

    /// Source registry: each source's license and attribution.
    #[arg(long, value_name = "FILE", default_value = "configs/sources.toml")]
    sources: PathBuf,

    /// Hashing threads [default: one per CPU thread].
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u16).range(1..))]
    threads: Option<u16>,
}

fn main() -> anyhow::Result<()> {
    load_dotenv()?;
    let cli = Cli::parse();
    match cli.command {
        Command::Adopt(args) => adopt(args),
    }
}

fn adopt(args: AdoptArgs) -> anyhow::Result<()> {
    let options = adopt::Options {
        raw_dir: args.raw_dir,
        work_dir: args.work_dir,
        sources: args.sources,
        manifests: args.manifests,
        threads: args.threads.map(usize::from),
        progress: true,
    };
    let report = adopt::run(&options)?;
    print!("{report}");
    let failed = report.failed();
    if failed > 0 {
        bail!("{failed} dataset(s) not adopted");
    }
    Ok(())
}

/// Loads `.env` into the environment without overriding variables that are
/// already set. A missing `.env` is fine; one that can't be read or parsed is
/// an error.
fn load_dotenv() -> anyhow::Result<()> {
    match dotenvy::dotenv() {
        Ok(_) => Ok(()),
        Err(err) if err.not_found() => Ok(()),
        Err(err) => Err(err).context("failed to load .env"),
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;

    #[test]
    fn cli_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn adopt_flags() {
        let cli = Cli::try_parse_from([
            "datagen",
            "adopt",
            "--raw-dir",
            "/flag/raw_dir",
            "--work-dir",
            "/flag/work_dir",
            "--manifest",
            "/a/_manifest.json",
            "/b/_manifest.json",
            "--manifest",
            "/c/_manifest.json",
            "--threads",
            "4",
        ])
        .expect("flags parse");
        let Command::Adopt(args) = cli.command;
        assert_eq!(args.raw_dir, PathBuf::from("/flag/raw_dir"));
        assert_eq!(args.work_dir, PathBuf::from("/flag/work_dir"));
        assert_eq!(args.sources, PathBuf::from("configs/sources.toml"));
        assert_eq!(args.manifests.len(), 3);
        assert_eq!(args.threads, Some(4));
    }

    #[test]
    fn adopt_needs_a_manifest_and_positive_threads() {
        let base = ["datagen", "adopt", "--raw-dir", "/r", "--work-dir", "/w"];
        assert!(Cli::try_parse_from(base).is_err());
        let zero = [&base[..], &["--manifest", "/m", "--threads", "0"]].concat();
        assert!(Cli::try_parse_from(zero).is_err());
    }
}
