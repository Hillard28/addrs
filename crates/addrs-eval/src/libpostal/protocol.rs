//! What a libpostal worker writes to its standard output: one JSON object
//! per line. Output parts carry address text, so this stream is only ever
//! read from the pipe, never written to a file.
//!
//! ```text
//! {"type":"loaded","load_nanos":812345678}
//! {"type":"parsed","record_id":"r1","nanos":41250,"components":[["house_number","12"],["road","oak st."]]}
//! {"type":"failed","record_id":"r2","reason":"the address holds a NUL character"}
//! {"type":"done","records":2,"peak_rss_bytes":2012345344}
//! ```

use std::io::BufRead;

use addrs_core::Label;
use anyhow::{Context as _, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::align::Component;

/// One line of worker output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkerLine {
    /// The model is set up; always the first line.
    Loaded { load_nanos: u64 },
    /// One record parsed: its parts as `[label, text]`, in output order, and
    /// the time spent inside the parse call.
    Parsed {
        record_id: String,
        nanos: u64,
        components: Vec<(String, String)>,
    },
    /// libpostal returned nothing for the record.
    Failed { record_id: String, reason: String },
    /// Always the last line.
    Done {
        records: u64,
        /// The process's peak resident set (`VmHWM`), where the platform
        /// reports one.
        peak_rss_bytes: Option<u64>,
    },
}

/// A worker's whole output.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkerOutput {
    pub load_nanos: u64,
    /// One per record, in the set's order.
    pub results: Vec<RecordResult>,
    pub peak_rss_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordResult {
    pub record_id: String,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Parsed {
        nanos: u64,
        components: Vec<Component>,
    },
    Failed {
        reason: String,
    },
}

/// Reads a worker's output: `loaded` first, `done` last, a `parsed` or
/// `failed` line per record in between.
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
            WorkerLine::Parsed {
                record_id,
                nanos,
                components,
            } => {
                let components = components
                    .into_iter()
                    .map(|(label, text)| {
                        let label = label.parse::<Label>().with_context(|| {
                            format!("record {record_id}: unknown label {label:?}")
                        })?;
                        Ok(Component { label, text })
                    })
                    .collect::<anyhow::Result<_>>()?;
                output.results.push(RecordResult {
                    record_id,
                    outcome: Outcome::Parsed { nanos, components },
                });
            }
            WorkerLine::Failed { record_id, reason } => output.results.push(RecordResult {
                record_id,
                outcome: Outcome::Failed { reason },
            }),
            WorkerLine::Done {
                records,
                peak_rss_bytes,
            } => {
                ensure!(
                    records == output.results.len() as u64,
                    "worker reported {records} records but wrote {}",
                    output.results.len()
                );
                output.peak_rss_bytes = peak_rss_bytes;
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
            r#"{"type":"loaded","load_nanos":5}"#, "\n",
            r#"{"type":"parsed","record_id":"r1","nanos":7,"components":[["house_number","12"],["road","oak st."]]}"#, "\n",
            r#"{"type":"failed","record_id":"r2","reason":"no response"}"#, "\n",
            r#"{"type":"done","records":2,"peak_rss_bytes":1024}"#, "\n",
        ))
        .expect("reads");
        assert_eq!(output.load_nanos, 5);
        assert_eq!(output.peak_rss_bytes, Some(1024));
        assert_eq!(output.results.len(), 2);
        let Outcome::Parsed { nanos, components } = &output.results[0].outcome else {
            panic!("parsed");
        };
        assert_eq!(*nanos, 7);
        assert_eq!(components[1].label, Label::Road);
        assert!(matches!(output.results[1].outcome, Outcome::Failed { .. }));
    }

    #[test]
    fn round_trips_through_serde() {
        let line = WorkerLine::Parsed {
            record_id: "x".into(),
            nanos: 1,
            components: vec![("city".into(), "elmton".into())],
        };
        let text = serde_json::to_string(&line).expect("serializes");
        assert_eq!(
            serde_json::from_str::<WorkerLine>(&text).expect("parses"),
            line
        );
    }

    #[test]
    fn refuses_broken_streams() {
        let loaded = r#"{"type":"loaded","load_nanos":5}"#;
        let done0 = r#"{"type":"done","records":0,"peak_rss_bytes":null}"#;
        let done1 = r#"{"type":"done","records":1,"peak_rss_bytes":null}"#;
        let bad_label =
            r#"{"type":"parsed","record_id":"r","nanos":1,"components":[["street","x"]]}"#;
        assert!(read("").is_err());
        assert!(read(loaded).is_err(), "no done");
        assert!(read(done0).is_err(), "no loaded");
        assert!(read(&format!("{loaded}\n{done1}")).is_err(), "count");
        assert!(read(&format!("{loaded}\n{bad_label}\n{done1}")).is_err());
        assert!(read(&format!("{loaded}\n{done0}\n{done0}")).is_err());
        assert!(read(&format!("{loaded}\n{done0}")).is_ok());
    }
}
