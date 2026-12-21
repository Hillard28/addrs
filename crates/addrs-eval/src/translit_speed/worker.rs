//! The child-process side: sets libpostal's base data up, checks that
//! `transliterate` gives a known output, times every sample, and writes
//! the [protocol](super::protocol) to `out`.

use std::ffi::CString;
use std::hint::black_box;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

use anyhow::{Context as _, bail, ensure};

use super::protocol::WorkerLine;
use super::samples::{Timed, read_samples, timed};
use super::timing::{Timing, per_call_nanos};
use crate::libpostal::check_data_dir;
use crate::libpostal::ffi::Libpostal;

/// A known input and libpostal's output for it. If `transliterate` were
/// declared with the wrong signature, this would fail before any timing.
const CHECK: (&str, &str, &str) = ("russian-latin-bgn", "Москва", "Moskva");

pub fn run(
    data_dir: &Path,
    samples: &Path,
    timing: Timing,
    out: &mut impl Write,
) -> anyhow::Result<()> {
    check_data_dir(data_dir)?;
    let samples = timed(&read_samples(samples)?);

    let start = Instant::now();
    let libpostal = Libpostal::load_base(data_dir)?;
    let load_nanos = u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);

    let (name, input, expected) = CHECK;
    let got = libpostal
        .transliterate(name, input)
        .context("libpostal's transliterate failed its check")?;
    ensure!(
        got == expected,
        "libpostal's transliterate gave {got:?} for {name} on {input:?}, not {expected:?}: \
         check its declaration in libpostal::ffi against the installed libpostal"
    );
    write_line(out, &WorkerLine::Loaded { load_nanos })?;

    for timed in &samples {
        let line = match time_one(&libpostal, timed, timing) {
            Ok(line) => line,
            Err(err) => WorkerLine::Failed {
                sample_id: timed.sample.id.clone(),
                reason: format!("{err:#}"),
            },
        };
        write_line(out, &line)?;
    }
    write_line(
        out,
        &WorkerLine::Done {
            samples: samples.len() as u64,
        },
    )?;
    out.flush().context("failed to write the worker's output")
}

fn time_one(libpostal: &Libpostal, timed: &Timed, timing: Timing) -> anyhow::Result<WorkerLine> {
    let text = &timed.sample.text;
    let output = libpostal.transliterate(timed.libpostal, text)?;
    if output == *text {
        bail!("{} left the text unchanged", timed.libpostal);
    }
    let language = timed
        .sample
        .lang
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let expansions = libpostal.expand(text, &language)?.len() as u64;

    let c_name = CString::new(timed.libpostal)?;
    let c_text = CString::new(text.as_str())?;
    let c_language = CString::new(language)?;
    let transliterate_nanos = per_call_nanos(timing, || {
        black_box(libpostal.transliterate_discard(black_box(&c_name), black_box(&c_text)));
    });
    let expand_nanos = per_call_nanos(timing, || {
        black_box(libpostal.expand_discard(black_box(&c_text), black_box(&c_language)));
    });
    Ok(WorkerLine::Timed {
        sample_id: timed.sample.id.clone(),
        transform: timed.libpostal.to_owned(),
        output,
        transliterate_nanos,
        expand_nanos,
        expansions,
    })
}

fn write_line(out: &mut impl Write, line: &WorkerLine) -> anyhow::Result<()> {
    serde_json::to_writer(&mut *out, line).context("failed to write the worker's output")?;
    out.write_all(b"\n")
        .context("failed to write the worker's output")
}
