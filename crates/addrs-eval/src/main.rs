//! Evaluation harness for addrs.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use anyhow::Context as _;
use clap::Parser;

/// Evaluation harness for addrs.
///
/// Each path comes from its flag, then its environment variable, then `.env`
/// in the current directory or one of its parents.
#[derive(Debug, Parser)]
#[command(name = "addrs-eval", version)]
struct Cli {
    /// Evaluation-only third-party data, never used for training.
    #[arg(long, env = "ADDRS_EVAL_DIR", value_name = "DIR")]
    eval_dir: PathBuf,

    /// Intermediate Parquet, DuckDB spill and training shards.
    #[arg(long, env = "ADDRS_WORK_DIR", value_name = "DIR")]
    work_dir: PathBuf,

    /// Final models and published datasets.
    #[arg(long, env = "ADDRS_ARTIFACTS_DIR", value_name = "DIR")]
    artifacts_dir: PathBuf,
}

fn main() -> anyhow::Result<()> {
    load_dotenv()?;
    let cli = Cli::parse();
    eprintln!("addrs-eval: no commands yet");
    eprintln!("{cli:#?}");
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
    fn flags_set_paths() {
        let cli = Cli::try_parse_from([
            "addrs-eval",
            "--eval-dir",
            "/flag/eval_dir",
            "--work-dir",
            "/flag/work_dir",
            "--artifacts-dir",
            "/flag/artifacts_dir",
        ])
        .expect("flags parse");
        assert_eq!(cli.eval_dir, PathBuf::from("/flag/eval_dir"));
        assert_eq!(cli.work_dir, PathBuf::from("/flag/work_dir"));
        assert_eq!(cli.artifacts_dir, PathBuf::from("/flag/artifacts_dir"));
    }
}
