//! Evaluation harness for addrs.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use addrs_eval::senzing;
use anyhow::Context as _;
use clap::{Args, Parser, Subcommand};

/// Evaluation harness for addrs.
///
/// Each path comes from its flag, then its environment variable, then `.env`
/// in the current directory or one of its parents.
#[derive(Debug, Parser)]
#[command(name = "addrs-eval", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Convert Senzing's test set into the test-set format.
    ///
    /// Reads `$ADDRS_EVAL_DIR/senzing-test/test_data.csv`, checks it against
    /// the size and SHA-256 pinned in configs/eval-data.toml, and writes
    /// `$ADDRS_EVAL_DIR/test-sets/senzing-test/<version>/`. See
    /// docs/spec/test-sets.md.
    ConvertSenzing(ConvertSenzingArgs),
}

#[derive(Debug, Args)]
struct ConvertSenzingArgs {
    /// Evaluation-only third-party data, never used for training.
    #[arg(long, env = "ADDRS_EVAL_DIR", value_name = "DIR")]
    eval_dir: PathBuf,

    /// The pinned list of evaluation data.
    #[arg(long, value_name = "FILE", default_value = "configs/eval-data.toml")]
    eval_data: PathBuf,

    /// Version of the converted set. Versions are frozen: an existing one is
    /// never rewritten.
    #[arg(long, value_name = "N", default_value_t = 1,
          value_parser = clap::value_parser!(u32).range(1..))]
    set_version: u32,
}

fn main() -> anyhow::Result<()> {
    load_dotenv()?;
    let cli = Cli::parse();
    match cli.command {
        Command::ConvertSenzing(args) => {
            let summary = senzing::run(&senzing::Options {
                eval_dir: args.eval_dir,
                eval_data: args.eval_data,
                set_version: args.set_version,
            })?;
            println!("{summary}");
            eprintln!("written to {}", summary.dir.display());
            Ok(())
        }
    }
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
    fn convert_senzing_flags() {
        let cli = Cli::try_parse_from([
            "addrs-eval",
            "convert-senzing",
            "--eval-dir",
            "/flag/eval_dir",
            "--set-version",
            "2",
        ])
        .expect("flags parse");
        let Command::ConvertSenzing(args) = cli.command;
        assert_eq!(args.eval_dir, PathBuf::from("/flag/eval_dir"));
        assert_eq!(args.eval_data, PathBuf::from("configs/eval-data.toml"));
        assert_eq!(args.set_version, 2);
    }

    #[test]
    fn set_version_starts_at_one() {
        let zero = [
            "addrs-eval",
            "convert-senzing",
            "--eval-dir",
            "/e",
            "--set-version",
            "0",
        ];
        assert!(Cli::try_parse_from(zero).is_err());
    }
}
