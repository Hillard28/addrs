//! Starts a libpostal worker in a child process and reads its output.

use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context as _, bail};

use super::protocol::{WorkerOutput, read_output};

/// The hidden subcommand of `addrs-eval` that runs one model.
pub const WORKER_COMMAND: &str = "libpostal-worker";

/// Something that runs a model on a set in a fresh process. The real one is
/// [`WorkerCommand`]; tests use a stand-in.
pub trait Worker {
    /// Loads the model in `data_dir` and, given `records`, parses every
    /// record of that `records.zstd.parquet` file.
    fn run(&self, data_dir: &Path, records: Option<&Path>) -> anyhow::Result<WorkerOutput>;
}

/// Runs `<exe> libpostal-worker --data-dir <dir> [--records <file>]`, with
/// the worker's standard error passed through.
#[derive(Debug, Clone)]
pub struct WorkerCommand {
    /// An `addrs-eval` built with the `libpostal` feature.
    pub exe: PathBuf,
}

impl Worker for WorkerCommand {
    fn run(&self, data_dir: &Path, records: Option<&Path>) -> anyhow::Result<WorkerOutput> {
        let mut command = Command::new(&self.exe);
        command.arg(WORKER_COMMAND).arg("--data-dir").arg(data_dir);
        if let Some(records) = records {
            command.arg("--records").arg(records);
        }
        let mut child = command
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
            bail!(
                "the libpostal worker for {} failed ({status}); see its messages above",
                data_dir.display()
            );
        }
        output.with_context(|| format!("libpostal worker for {}", data_dir.display()))
    }
}
