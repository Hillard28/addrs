//! Starts a libpostal transliteration worker in a child process and reads
//! its output.

use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context as _, bail};

use super::protocol::{WorkerOutput, read_output};
use super::timing::Timing;

/// The hidden subcommand of `addrs-eval` that times libpostal.
pub const WORKER_COMMAND: &str = "libpostal-translit-worker";

/// Something that times libpostal on a sample file in a fresh process. The
/// real one is [`WorkerCommand`]; tests use a stand-in.
pub trait Worker {
    /// Sets libpostal's base data up from `data_dir` and times every sample
    /// of `samples` that [`timed`](super::samples::timed) keeps.
    fn run(&self, data_dir: &Path, samples: &Path, timing: Timing) -> anyhow::Result<WorkerOutput>;
}

/// Runs `<exe> libpostal-translit-worker --data-dir <dir> --samples <file>
/// --batch-micros <n> --rounds <n>`, with the worker's standard error passed
/// through.
#[derive(Debug, Clone)]
pub struct WorkerCommand {
    /// An `addrs-eval` built with the `libpostal` feature.
    pub exe: PathBuf,
}

impl Worker for WorkerCommand {
    fn run(&self, data_dir: &Path, samples: &Path, timing: Timing) -> anyhow::Result<WorkerOutput> {
        let mut child = Command::new(&self.exe)
            .arg(WORKER_COMMAND)
            .arg("--data-dir")
            .arg(data_dir)
            .arg("--samples")
            .arg(samples)
            .arg("--batch-micros")
            .arg(timing.batch_micros.to_string())
            .arg("--rounds")
            .arg(timing.rounds.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .with_context(|| format!("failed to start {}", self.exe.display()))?;
        let stdout = child
            .stdout
            .take()
            .context("the worker has no standard output")?;
        let output = read_output(BufReader::new(stdout));
        let status = child.wait().context("failed to wait for the worker")?;
        if !status.success() {
            bail!("the libpostal transliteration worker failed ({status}); see its messages above");
        }
        output.context("libpostal transliteration worker")
    }
}
