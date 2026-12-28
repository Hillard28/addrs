//! Developer chores for the addrs workspace. Run with `cargo xtask <task>`.

#![forbid(unsafe_code)]

mod convert_dicts;
mod convert_numbers;
mod dicts;
mod eval_data;

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::Context as _;
use clap::{Args, Parser, Subcommand};

/// Developer chores for the addrs workspace.
///
/// Paths come from their flag, then their environment variable, then `.env`
/// in the current directory or one of its parents.
#[derive(Debug, Parser)]
#[command(name = "xtask", bin_name = "cargo xtask")]
struct Cli {
    #[command(subcommand)]
    task: Task,
}

#[derive(Debug, Subcommand)]
enum Task {
    /// Download the evaluation-only data (libpostal's default model, the
    /// Senzing model and test set) into $ADDRS_EVAL_DIR, checked against the
    /// hashes in configs/eval-data.toml.
    FetchEvalData(FetchEvalData),

    /// Check the dictionaries and compile them: a lookup file per language
    /// (en.fst) and one Parquet table.
    BuildDicts(BuildDicts),

    /// Convert libpostal's dictionaries to TOML. Runs once: after that, the
    /// files are edited by hand. Needs git and taplo 0.10.0.
    ConvertLibpostalDicts(ConvertLibpostalDicts),

    /// Convert libpostal's rules for numbers written as words to TOML. Runs
    /// once for each language: after that, the files are edited by hand. Needs
    /// git and taplo 0.10.0.
    ConvertLibpostalNumbers(ConvertLibpostalNumbers),
}

#[derive(Debug, Args)]
struct ConvertLibpostalNumbers {
    /// A libpostal checkout, at the commit the dictionaries come from.
    #[arg(long, value_name = "DIR")]
    libpostal_src: PathBuf,

    /// The languages to convert, divided by commas.
    #[arg(long, value_name = "LANG", value_delimiter = ',', required = true)]
    languages: Vec<String>,

    /// The folder to write to [default: crates/addrs-expand/numbers in the
    /// workspace].
    #[arg(long, value_name = "DIR")]
    out_dir: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct ConvertLibpostalDicts {
    /// A libpostal checkout, at the commit the exclusion list names.
    #[arg(long, value_name = "DIR")]
    libpostal_src: PathBuf,

    /// The folder to write to, which may hold a README and nothing else
    /// [default: dictionaries in the workspace].
    #[arg(long, value_name = "DIR")]
    out_dir: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct BuildDicts {
    /// The folder to write to. Replaced as a whole, so it must be new,
    /// empty, or hold only the files of an earlier build.
    #[arg(long, value_name = "DIR")]
    out_dir: PathBuf,

    /// The TOML dictionaries [default: dictionaries in the workspace].
    #[arg(long, value_name = "DIR")]
    dictionaries: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct FetchEvalData {
    /// Evaluation-only third-party data, never used for training.
    #[arg(long, env = "ADDRS_EVAL_DIR", value_name = "DIR")]
    eval_dir: PathBuf,

    /// The list of files to fetch [default: configs/eval-data.toml in the
    /// workspace].
    #[arg(long, value_name = "FILE")]
    list: Option<PathBuf>,

    /// Record the hash, size and date of files that have no hash yet. Never
    /// changes a recorded hash.
    #[arg(long, conflicts_with = "repin")]
    pin: bool,

    /// Download every file again and record its hash, size and date,
    /// replacing what is recorded.
    #[arg(long)]
    repin: bool,

    /// A libpostal checkout: its commit is recorded in the eval manifest.
    #[arg(long, value_name = "DIR")]
    libpostal_src: Option<PathBuf>,
}

fn main() -> anyhow::Result<()> {
    load_dotenv()?;
    match Cli::parse().task {
        Task::FetchEvalData(args) => fetch_eval_data(args),
        Task::BuildDicts(args) => build_dicts(args),
        Task::ConvertLibpostalDicts(args) => convert_libpostal_dicts(args),
        Task::ConvertLibpostalNumbers(args) => convert_libpostal_numbers(args),
    }
}

fn build_dicts(args: BuildDicts) -> anyhow::Result<()> {
    let dictionaries = args
        .dictionaries
        .unwrap_or_else(|| workspace_root().join("dictionaries"));
    let start = Instant::now();
    let summary = dicts::run(&dictionaries, &args.out_dir)?;
    for (name, bytes) in &summary.files {
        eprintln!("{bytes:>12} bytes  {name}");
    }
    eprintln!(
        "done: {} dictionaries compiled in {:.2} s; {} lookup files, {} bytes together, and {} in {}",
        summary.dictionaries,
        start.elapsed().as_secs_f64(),
        summary.lookup_files,
        summary.lookup_bytes,
        addrs_dict::PARQUET_FILE,
        args.out_dir.display()
    );
    Ok(())
}

fn convert_libpostal_dicts(args: ConvertLibpostalDicts) -> anyhow::Result<()> {
    let root = workspace_root();
    let options = convert_dicts::Options {
        libpostal_src: args.libpostal_src,
        exclusions: root.join(convert_dicts::EXCLUSIONS),
        taplo_config: root.join(".taplo.toml"),
        out_dir: args.out_dir.unwrap_or_else(|| root.join("dictionaries")),
    };
    let totals = convert_dicts::run(&options)?;
    eprintln!(
        "done: {} libpostal files read; {} dictionaries with {} entries and {} phrases written \
         to {}, {} bytes with the summary",
        totals.files_read,
        totals.files_written,
        totals.entries,
        totals.phrases,
        options.out_dir.display(),
        totals.bytes
    );
    Ok(())
}

fn convert_libpostal_numbers(args: ConvertLibpostalNumbers) -> anyhow::Result<()> {
    let root = workspace_root();
    let options = convert_numbers::Options {
        libpostal_src: args.libpostal_src,
        languages: args.languages,
        taplo_config: root.join(".taplo.toml"),
        out_dir: args
            .out_dir
            .unwrap_or_else(|| root.join(convert_numbers::NUMBERS)),
    };
    for record in convert_numbers::run(&options)? {
        eprintln!(
            "{}: {} names read; {} rules with {} words written to {}",
            record.upstream,
            record.names_read,
            record.rules_written,
            record.words_written,
            options.out_dir.join(&record.output).display()
        );
    }
    Ok(())
}

fn fetch_eval_data(args: FetchEvalData) -> anyhow::Result<()> {
    let mode = match (args.pin, args.repin) {
        (true, _) => eval_data::PinMode::Pin,
        (_, true) => eval_data::PinMode::Repin,
        _ => eval_data::PinMode::Check,
    };
    let opts = eval_data::Options {
        list: args
            .list
            .unwrap_or_else(|| workspace_root().join("configs/eval-data.toml")),
        eval_dir: args.eval_dir,
        mode,
        libpostal_src: args.libpostal_src,
    };
    let summary = eval_data::run(&opts)?;
    eprintln!(
        "done: {} present, {} downloaded, {} pinned, {} sets installed; manifest in {}",
        summary.present,
        summary.downloaded,
        summary.pinned,
        summary.installed,
        opts.eval_dir.join("manifest.toml").display()
    );
    if summary.pinned > 0 {
        eprintln!(
            "{} changed: review it and open a pull request",
            opts.list.display()
        );
    }
    Ok(())
}

fn workspace_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().unwrap_or(manifest_dir).to_path_buf()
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
mod cli_tests {
    use clap::CommandFactory as _;

    use super::*;

    #[test]
    fn cli_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn pin_and_repin_conflict() {
        let err = Cli::try_parse_from([
            "xtask",
            "fetch-eval-data",
            "--eval-dir",
            "/e",
            "--pin",
            "--repin",
        ])
        .expect_err("--pin and --repin together are refused");
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn flags_set_paths() {
        let cli = Cli::try_parse_from([
            "xtask",
            "fetch-eval-data",
            "--eval-dir",
            "/flag/eval",
            "--libpostal-src",
            "/src/libpostal",
        ])
        .expect("flags parse");
        let Task::FetchEvalData(args) = cli.task else {
            panic!("another task: {:?}", cli.task);
        };
        assert_eq!(args.eval_dir, PathBuf::from("/flag/eval"));
        assert_eq!(args.libpostal_src, Some(PathBuf::from("/src/libpostal")));
        assert!(!args.pin && !args.repin);
    }

    #[test]
    fn default_list_exists() {
        assert!(workspace_root().join("configs/eval-data.toml").is_file());
    }
}
