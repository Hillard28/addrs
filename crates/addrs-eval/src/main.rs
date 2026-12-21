//! Evaluation harness for addrs.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use addrs_eval::libpostal::runner::WorkerCommand;
use addrs_eval::translit_speed::report::Verdict;
use addrs_eval::translit_speed::timing::Timing;
use addrs_eval::{run, senzing, testset, translit_speed};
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

    /// Score libpostal models on a test set and write a report.
    ///
    /// Each model is loaded twice, each time in its own child process: the
    /// first load is reported as "first run, cache state unknown", the
    /// second as warm, and the second process parses the set. Writes
    /// `<set>-<version>.md` and `.json` into `--out-dir`. Needs a build with
    /// the `libpostal` feature.
    Run(RunArgs),

    /// Time ICU4X's kept transliterators against libpostal's.
    ///
    /// Times the samples of each script that stays on ICU4X (Cyrillic,
    /// Greek, kana, Devanagari) with ICU4X and with libpostal's matching
    /// transliterator, one thread, and writes `translit-speed.md` and `.json`
    /// into `--out-dir`. libpostal runs in a child process. Needs a build
    /// with the `libpostal` feature.
    TranslitSpeed(TranslitSpeedArgs),

    /// Child process of `run`: loads one libpostal model and parses a set,
    /// writing one JSON line per record to standard output.
    #[cfg(feature = "libpostal")]
    #[command(hide = true)]
    LibpostalWorker(WorkerArgs),

    /// Child process of `translit-speed`: sets libpostal's base data up and
    /// times its transliterators, writing one JSON line per sample.
    #[cfg(feature = "libpostal")]
    #[command(hide = true)]
    LibpostalTranslitWorker(TranslitWorkerArgs),
}

#[derive(Debug, Args)]
struct TranslitSpeedArgs {
    /// Evaluation-only third-party data, never used for training.
    #[arg(long, env = "ADDRS_EVAL_DIR", value_name = "DIR")]
    eval_dir: PathBuf,

    /// The eval manifest set whose data folder libpostal is set up from.
    #[arg(long, value_name = "ID", default_value = "libpostal-default")]
    model: String,

    /// Tab-separated samples: id, script, lang and text columns first.
    #[arg(
        long,
        value_name = "FILE",
        default_value = "testdata/translit/samples.tsv"
    )]
    samples: PathBuf,

    /// Folder for the Markdown and JSON reports; created if missing.
    #[arg(long, value_name = "DIR")]
    out_dir: PathBuf,

    #[command(flatten)]
    timing: TimingArgs,
}

#[derive(Debug, Args)]
struct TimingArgs {
    /// The shortest timed batch of calls, in microseconds.
    #[arg(long, value_name = "N", default_value_t = Timing::default().batch_micros,
          value_parser = clap::value_parser!(u64).range(1..))]
    batch_micros: u64,

    /// Batches timed per call; the median is kept.
    #[arg(long, value_name = "N", default_value_t = Timing::default().rounds,
          value_parser = clap::value_parser!(u32).range(1..))]
    rounds: u32,
}

impl TimingArgs {
    fn timing(&self) -> Timing {
        Timing {
            batch_micros: self.batch_micros,
            rounds: self.rounds,
        }
    }
}

#[cfg(feature = "libpostal")]
#[derive(Debug, Args)]
struct TranslitWorkerArgs {
    /// The libpostal data folder.
    #[arg(long, value_name = "DIR")]
    data_dir: PathBuf,

    /// The sample file.
    #[arg(long, value_name = "FILE")]
    samples: PathBuf,

    #[command(flatten)]
    timing: TimingArgs,
}

#[derive(Debug, Args)]
struct RunArgs {
    /// Evaluation-only third-party data, never used for training.
    #[arg(long, env = "ADDRS_EVAL_DIR", value_name = "DIR")]
    eval_dir: PathBuf,

    /// The test set's ID, under `$ADDRS_EVAL_DIR/test-sets/`.
    #[arg(long, value_name = "ID")]
    set: String,

    /// The test set's version.
    #[arg(long, value_name = "N",
          value_parser = clap::value_parser!(u32).range(1..))]
    set_version: u32,

    /// A model's set ID in the eval manifest. Repeat for several.
    #[arg(long = "model", value_name = "ID",
          default_values_t = ["libpostal-default".to_owned(), "libpostal-senzing".to_owned()])]
    models: Vec<String>,

    /// Folder for the Markdown and JSON reports; created if missing.
    #[arg(long, value_name = "DIR")]
    out_dir: PathBuf,
}

#[cfg(feature = "libpostal")]
#[derive(Debug, Args)]
struct WorkerArgs {
    /// The libpostal data folder.
    #[arg(long, value_name = "DIR")]
    data_dir: PathBuf,

    /// The set's records.zstd.parquet; without it the model is only loaded.
    #[arg(long, value_name = "FILE")]
    records: Option<PathBuf>,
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
        Command::Run(args) => run_models(args),
        Command::TranslitSpeed(args) => translit_speed(args),
        #[cfg(feature = "libpostal")]
        Command::LibpostalWorker(args) => {
            let stdout = std::io::stdout();
            let mut out = std::io::BufWriter::new(stdout.lock());
            addrs_eval::libpostal::worker::run(&args.data_dir, args.records.as_deref(), &mut out)
        }
        #[cfg(feature = "libpostal")]
        Command::LibpostalTranslitWorker(args) => {
            let stdout = std::io::stdout();
            let mut out = std::io::BufWriter::new(stdout.lock());
            translit_speed::worker::run(
                &args.data_dir,
                &args.samples,
                args.timing.timing(),
                &mut out,
            )
        }
    }
}

fn translit_speed(args: TranslitSpeedArgs) -> anyhow::Result<()> {
    if !cfg!(feature = "libpostal") {
        anyhow::bail!(
            "this addrs-eval was built without libpostal; rebuild with `--features libpostal`"
        );
    }
    let exe = std::env::current_exe().context("failed to find this program's path")?;
    let summary = translit_speed::run(
        &translit_speed::Options {
            eval_dir: args.eval_dir,
            model: args.model,
            samples: args.samples,
            out_dir: args.out_dir,
            timing: args.timing.timing(),
        },
        &translit_speed::runner::WorkerCommand { exe },
    )?;
    println!("{}", summary.markdown.display());
    println!("{}", summary.json.display());
    for (script, verdict) in &summary.verdicts {
        if *verdict != Verdict::Meets {
            eprintln!("{script}: {}", verdict.as_str());
        }
    }
    Ok(())
}

fn run_models(args: RunArgs) -> anyhow::Result<()> {
    if !cfg!(feature = "libpostal") {
        anyhow::bail!(
            "this addrs-eval was built without libpostal; rebuild with `--features libpostal`"
        );
    }
    let exe = std::env::current_exe().context("failed to find this program's path")?;
    let set_dir = testset::set_dir(&args.eval_dir, &args.set).join(args.set_version.to_string());
    let summary = run::run(
        &run::Options {
            eval_dir: args.eval_dir,
            set_dir,
            models: args.models,
            out_dir: args.out_dir,
        },
        &WorkerCommand { exe },
    )?;
    println!("{}", summary.markdown.display());
    println!("{}", summary.json.display());
    for model in &summary.over_limit {
        eprintln!(
            "warning: more than 1% of records have a part of {model}'s output that could not be placed; \
             investigate the alignment before recording a baseline"
        );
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
        let Command::ConvertSenzing(args) = cli.command else {
            panic!("convert-senzing");
        };
        assert_eq!(args.eval_dir, PathBuf::from("/flag/eval_dir"));
        assert_eq!(args.eval_data, PathBuf::from("configs/eval-data.toml"));
        assert_eq!(args.set_version, 2);
    }

    #[test]
    fn run_flags_and_default_models() {
        let cli = Cli::try_parse_from([
            "addrs-eval",
            "run",
            "--eval-dir",
            "/e",
            "--set",
            "senzing-test",
            "--set-version",
            "1",
            "--out-dir",
            "/out",
        ])
        .expect("flags parse");
        let Command::Run(args) = cli.command else {
            panic!("run");
        };
        assert_eq!(args.models, ["libpostal-default", "libpostal-senzing"]);
        assert_eq!(args.out_dir, PathBuf::from("/out"));
        let one = Cli::try_parse_from([
            "addrs-eval",
            "run",
            "--eval-dir",
            "/e",
            "--set",
            "s",
            "--set-version",
            "2",
            "--model",
            "libpostal-senzing",
            "--out-dir",
            "/o",
        ])
        .expect("flags parse");
        let Command::Run(args) = one.command else {
            panic!("run");
        };
        assert_eq!(args.models, ["libpostal-senzing"]);
    }

    #[test]
    fn translit_speed_flags_and_defaults() {
        let cli = Cli::try_parse_from([
            "addrs-eval",
            "translit-speed",
            "--eval-dir",
            "/e",
            "--out-dir",
            "/o",
        ])
        .expect("flags parse");
        let Command::TranslitSpeed(args) = cli.command else {
            panic!("translit-speed");
        };
        assert_eq!(args.model, "libpostal-default");
        assert_eq!(args.samples, PathBuf::from("testdata/translit/samples.tsv"));
        assert_eq!(args.timing.timing(), Timing::default());
        let zero = [
            "addrs-eval",
            "translit-speed",
            "--eval-dir",
            "/e",
            "--out-dir",
            "/o",
            "--rounds",
            "0",
        ];
        assert!(Cli::try_parse_from(zero).is_err());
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
