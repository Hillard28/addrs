//! What a libpostal transliteration worker writes to its standard output:
//! one JSON object per line, one `timed` or `failed` line per timed sample
//! in file order.
//!
//! ```text
//! {"type":"loaded","load_nanos":402345678}
//! {"type":"timed","sample_id":"cyrl-01","transform":"russian-latin-bgn","output":"Moskva","transliterate_nanos":310.5,"expand_nanos":24100.0,"expansions":2}
//! {"type":"failed","sample_id":"cyrl-02","reason":"libpostal returned no expansions"}
//! {"type":"done","samples":2}
//! ```

use std::io::BufRead;

use anyhow::{Context as _, bail, ensure};
use serde::{Deserialize, Serialize};

/// One line of worker output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkerLine {
    /// libpostal's base data is set up; always the first line.
    Loaded { load_nanos: u64 },
    /// One sample timed: the median time per call of `transliterate` with
    /// `transform`, and of `libpostal_expand_address` with the sample's
    /// language, in nanoseconds.
    Timed {
        sample_id: String,
        transform: String,
        output: String,
        transliterate_nanos: f64,
        expand_nanos: f64,
        expansions: u64,
    },
    /// libpostal returned nothing for the sample.
    Failed { sample_id: String, reason: String },
    /// Always the last line.
    Done { samples: u64 },
}

/// A worker's whole output.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkerOutput {
    pub load_nanos: u64,
    /// One per timed sample, in file order.
    pub results: Vec<SampleResult>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SampleResult {
    pub sample_id: String,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Timed {
        transform: String,
        output: String,
        transliterate_nanos: f64,
        expand_nanos: f64,
        expansions: u64,
    },
    Failed {
        reason: String,
    },
}

/// Reads a worker's output: `loaded` first, `done` last.
pub fn read_output(reader: impl BufRead) -> anyhow::Result<WorkerOutput> {
    let mut output = WorkerOutput::default();
    let mut loaded = false;
    let mut done = false;
    for (index, line) in reader.lines().enumerate() {
        let line = line.context("failed to read the worker's output")?;
        let number = index + 1;
        ensure!(
            !done,
            "worker output continues after `done` (line {number})"
        );
        let parsed: WorkerLine = serde_json::from_str(&line)
            .with_context(|| format!("invalid worker output on line {number}"))?;
        match parsed {
            WorkerLine::Loaded { load_nanos } => {
                ensure!(
                    number == 1,
                    "`loaded` is not the first line (line {number})"
                );
                output.load_nanos = load_nanos;
                loaded = true;
            }
            _ if !loaded => bail!("worker output does not start with `loaded`"),
            WorkerLine::Timed {
                sample_id,
                transform,
                output: text,
                transliterate_nanos,
                expand_nanos,
                expansions,
            } => output.results.push(SampleResult {
                sample_id,
                outcome: Outcome::Timed {
                    transform,
                    output: text,
                    transliterate_nanos,
                    expand_nanos,
                    expansions,
                },
            }),
            WorkerLine::Failed { sample_id, reason } => output.results.push(SampleResult {
                sample_id,
                outcome: Outcome::Failed { reason },
            }),
            WorkerLine::Done { samples } => {
                ensure!(
                    samples == output.results.len() as u64,
                    "worker reported {samples} samples but wrote {}",
                    output.results.len()
                );
                done = true;
            }
        }
    }
    ensure!(loaded, "the worker wrote nothing");
    ensure!(done, "worker output ends without `done`");
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> anyhow::Result<WorkerOutput> {
        read_output(text.as_bytes())
    }

    #[test]
    fn reads_the_documented_example() {
        let output = read(concat!(
            r#"{"type":"loaded","load_nanos":402345678}"#, "\n",
            r#"{"type":"timed","sample_id":"cyrl-01","transform":"russian-latin-bgn","output":"Moskva","transliterate_nanos":310.5,"expand_nanos":24100.0,"expansions":2}"#, "\n",
            r#"{"type":"failed","sample_id":"cyrl-02","reason":"libpostal returned no expansions"}"#, "\n",
            r#"{"type":"done","samples":2}"#, "\n",
        ))
        .expect("reads");
        assert_eq!(output.load_nanos, 402_345_678);
        assert_eq!(output.results.len(), 2);
        let Outcome::Timed {
            transliterate_nanos,
            expansions,
            ..
        } = &output.results[0].outcome
        else {
            panic!("timed");
        };
        assert_eq!((*transliterate_nanos, *expansions), (310.5, 2));
        assert!(matches!(output.results[1].outcome, Outcome::Failed { .. }));
    }

    #[test]
    fn refuses_broken_streams() {
        let loaded = r#"{"type":"loaded","load_nanos":5}"#;
        let done0 = r#"{"type":"done","samples":0}"#;
        let done1 = r#"{"type":"done","samples":1}"#;
        assert!(read("").is_err());
        assert!(read(loaded).is_err(), "no done");
        assert!(read(done0).is_err(), "no loaded");
        assert!(read(&format!("{loaded}\n{done1}")).is_err(), "count");
        assert!(read(&format!("{loaded}\n{done0}\n{done0}")).is_err());
        assert!(read(&format!("{loaded}\n{done0}")).is_ok());
    }
}
