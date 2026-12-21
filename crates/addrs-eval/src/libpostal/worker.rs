//! The child-process side: loads one libpostal model, parses every record
//! of a set, and writes the [protocol](super::protocol) to `out`.

use std::io::Write;
use std::path::Path;
use std::time::Instant;

use anyhow::Context as _;

use super::check_data_dir;
use super::ffi::Libpostal;
use super::protocol::WorkerLine;
use crate::testset::read_records;

/// Runs the worker. The records are read before the model is loaded, so the
/// load time is libpostal's alone.
pub fn run(data_dir: &Path, records: Option<&Path>, out: &mut impl Write) -> anyhow::Result<()> {
    check_data_dir(data_dir)?;
    let records = match records {
        Some(path) => read_records(path)?,
        None => Vec::new(),
    };

    let start = Instant::now();
    let libpostal = Libpostal::load(data_dir)?;
    let load_nanos = nanos(start.elapsed());
    write_line(out, &WorkerLine::Loaded { load_nanos })?;

    for record in &records {
        let line = match libpostal.parse(&record.raw) {
            Ok(parsed) => WorkerLine::Parsed {
                record_id: record.record_id.clone(),
                nanos: nanos(parsed.elapsed),
                components: parsed.components,
            },
            Err(err) => WorkerLine::Failed {
                record_id: record.record_id.clone(),
                reason: err.to_string(),
            },
        };
        write_line(out, &line)?;
    }

    write_line(
        out,
        &WorkerLine::Done {
            records: records.len() as u64,
            peak_rss_bytes: peak_rss_bytes(),
        },
    )?;
    out.flush().context("failed to write the worker's output")
}

fn write_line(out: &mut impl Write, line: &WorkerLine) -> anyhow::Result<()> {
    serde_json::to_writer(&mut *out, line).context("failed to write the worker's output")?;
    out.write_all(b"\n")
        .context("failed to write the worker's output")
}

fn nanos(elapsed: std::time::Duration) -> u64 {
    u64::try_from(elapsed.as_nanos()).unwrap_or(u64::MAX)
}

/// `VmHWM` from `/proc/self/status`: the peak resident set, on Linux.
fn peak_rss_bytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib * 1024)
}
