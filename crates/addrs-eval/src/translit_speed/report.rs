//! The transliteration speed report, in Markdown and JSON. The JSON format
//! is documented by these types until a quality gate reads it (#42).

use std::fmt::Write as _;

use anyhow::{bail, ensure};
use serde::Serialize;

use super::protocol::{Outcome, WorkerOutput};
use super::samples::Timed;
use super::timing::Timing;

/// Version of the JSON format.
pub const FORMAT: u32 = 1;

/// An ICU4X transform up to this many times libpostal's time per character
/// is a near miss, reported for a decision instead of failing outright.
pub const NEAR_MISS_RATIO: f64 = 1.5;

/// The decision-log entry that sets the target.
pub const TARGET_ENTRY: &str = "Transliteration speed against libpostal";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub format: u32,
    pub tool: String,
    /// Whether `addrs-eval` was built with optimizations. A debug build's
    /// ICU4X numbers are many times too slow.
    pub release_build: bool,
    /// The processor, as the operating system names it.
    pub cpu: Option<String>,
    /// ICU4X's transliterator and version.
    pub icu4x: String,
    /// libpostal's build, from the eval manifest.
    pub libpostal: Option<String>,
    /// The eval manifest set whose data folder libpostal was set up from.
    pub libpostal_data: String,
    pub libpostal_load_seconds: f64,
    /// The sample file, as given.
    pub samples_file: String,
    /// Samples of scripts not on ICU4X, left out.
    pub samples_left_out: u64,
    pub timing: Timing,
    pub near_miss_ratio: f64,
    pub scripts: Vec<ScriptSummary>,
    pub samples: Vec<SampleRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// At least as fast per character as libpostal.
    Meets,
    /// Slower, but within [`NEAR_MISS_RATIO`].
    NearMiss,
    /// Slower than [`NEAR_MISS_RATIO`] times libpostal.
    Misses,
}

impl Verdict {
    pub fn from_ratio(ratio: f64) -> Self {
        if ratio <= 1.0 {
            Verdict::Meets
        } else if ratio <= NEAR_MISS_RATIO {
            Verdict::NearMiss
        } else {
            Verdict::Misses
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Meets => "meets",
            Verdict::NearMiss => "near miss",
            Verdict::Misses => "misses",
        }
    }
}

/// Minimum, median (nearest rank) and maximum over a script's samples.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Spread {
    pub min: f64,
    pub median: f64,
    pub max: f64,
}

impl Spread {
    fn of(values: impl IntoIterator<Item = f64>) -> Self {
        let mut sorted: Vec<f64> = values.into_iter().collect();
        sorted.sort_by(f64::total_cmp);
        let n = sorted.len();
        if n == 0 {
            return Self {
                min: 0.0,
                median: 0.0,
                max: 0.0,
            };
        }
        Self {
            min: sorted[0],
            median: sorted[n.div_ceil(2) - 1],
            max: sorted[n - 1],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScriptSummary {
    /// ISO 15924 code.
    pub script: String,
    pub name: String,
    pub samples: u64,
    /// Input characters (code points) over the script's samples.
    pub chars: u64,
    pub icu4x_transforms: Vec<String>,
    pub libpostal_transforms: Vec<String>,
    /// Total time over the script's samples divided by their characters.
    pub icu4x_ns_per_char: f64,
    pub libpostal_ns_per_char: f64,
    /// ICU4X's time per character divided by libpostal's.
    pub ratio: f64,
    pub verdict: Verdict,
    pub icu4x_micros_per_sample: Spread,
    pub libpostal_micros_per_sample: Spread,
    /// `libpostal_expand_address` with the sample's language, for scale:
    /// transliteration is one step of expansion.
    pub libpostal_expand_micros_per_sample: Spread,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SampleRow {
    pub id: String,
    pub script: String,
    pub lang: String,
    pub chars: u64,
    pub icu4x_transform: String,
    pub icu4x_output: String,
    pub icu4x_nanos: f64,
    pub libpostal_transform: String,
    pub libpostal_output: String,
    pub libpostal_nanos: f64,
    pub libpostal_expand_nanos: f64,
    pub libpostal_expansions: u64,
}

/// ICU4X's result for one sample.
#[derive(Debug, Clone, PartialEq)]
pub struct Icu4xResult {
    pub output: String,
    pub nanos: f64,
}

/// Everything in the report that is not a measurement.
#[derive(Debug, Clone, PartialEq)]
pub struct Context {
    pub tool: String,
    pub release_build: bool,
    pub cpu: Option<String>,
    pub icu4x: String,
    pub libpostal: Option<String>,
    pub libpostal_data: String,
    pub samples_file: String,
    pub samples_left_out: u64,
    pub timing: Timing,
}

impl Report {
    /// Puts the measurements together. `icu4x` has one result per timed
    /// sample; the worker must have timed the same samples in the same
    /// order, and failed on none.
    pub fn assemble(
        context: Context,
        timed: &[Timed],
        icu4x: &[Icu4xResult],
        libpostal: &WorkerOutput,
    ) -> anyhow::Result<Self> {
        ensure!(
            icu4x.len() == timed.len(),
            "{} ICU4X results for {} samples",
            icu4x.len(),
            timed.len()
        );
        ensure!(
            libpostal.results.len() == timed.len(),
            "the libpostal worker timed {} samples, not {}",
            libpostal.results.len(),
            timed.len()
        );
        let mut samples = Vec::with_capacity(timed.len());
        for ((t, icu), lp) in timed.iter().zip(icu4x).zip(&libpostal.results) {
            ensure!(
                lp.sample_id == t.sample.id,
                "the libpostal worker timed sample {} where {} was expected",
                lp.sample_id,
                t.sample.id
            );
            let (transform, output, transliterate_nanos, expand_nanos, expansions) =
                match &lp.outcome {
                    Outcome::Timed {
                        transform,
                        output,
                        transliterate_nanos,
                        expand_nanos,
                        expansions,
                    } => (
                        transform,
                        output,
                        *transliterate_nanos,
                        *expand_nanos,
                        *expansions,
                    ),
                    Outcome::Failed { reason } => {
                        bail!("libpostal failed on sample {}: {reason}", t.sample.id)
                    }
                };
            ensure!(
                transform == t.libpostal,
                "the libpostal worker ran {transform} on sample {}, not {}",
                t.sample.id,
                t.libpostal
            );
            samples.push(SampleRow {
                id: t.sample.id.clone(),
                script: t.sample.script.iso15924().to_owned(),
                lang: t.sample.lang.clone(),
                chars: t.sample.text.chars().count() as u64,
                icu4x_transform: t.icu4x.clone(),
                icu4x_output: icu.output.clone(),
                icu4x_nanos: icu.nanos,
                libpostal_transform: transform.clone(),
                libpostal_output: output.clone(),
                libpostal_nanos: transliterate_nanos,
                libpostal_expand_nanos: expand_nanos,
                libpostal_expansions: expansions,
            });
        }

        let mut scripts: Vec<ScriptSummary> = Vec::new();
        for t in timed {
            let script = t.sample.script;
            if scripts.iter().any(|s| s.script == script.iso15924()) {
                continue;
            }
            let rows: Vec<&SampleRow> = samples
                .iter()
                .filter(|r| r.script == script.iso15924())
                .collect();
            scripts.push(summarize(script.iso15924(), script.name(), &rows));
        }

        Ok(Self {
            format: FORMAT,
            tool: context.tool,
            release_build: context.release_build,
            cpu: context.cpu,
            icu4x: context.icu4x,
            libpostal: context.libpostal,
            libpostal_data: context.libpostal_data,
            libpostal_load_seconds: libpostal.load_nanos as f64 / 1e9,
            samples_file: context.samples_file,
            samples_left_out: context.samples_left_out,
            timing: context.timing,
            near_miss_ratio: NEAR_MISS_RATIO,
            scripts,
            samples,
        })
    }

    pub fn to_json(&self) -> anyhow::Result<String> {
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        Ok(text)
    }

    pub fn to_markdown(&self) -> String {
        let mut md = String::new();
        md.push_str("# Transliteration speed: ICU4X against libpostal\n\n");
        if !self.release_build {
            md.push_str(
                "**Debug build: these numbers are not meaningful. Run with `cargo run --release`.**\n\n",
            );
        }
        let _ = writeln!(
            md,
            "- Target (decision log: \"{TARGET_ENTRY}\"): each ICU4X transform at least as fast per character as libpostal's matching transform. Up to {}× slower is a near miss, left for a decision.",
            self.near_miss_ratio
        );
        let _ = writeln!(
            md,
            "- Samples: `{}`, {} timed (scripts that stay on ICU4X); {} of other scripts left out.",
            self.samples_file,
            self.samples.len(),
            self.samples_left_out
        );
        let _ = writeln!(md, "- ICU4X: {}, through addrs-translit.", self.icu4x);
        let _ = writeln!(
            md,
            "- libpostal: {}; `transliterate` with data from `{}` (base data set up in {:.2} s).",
            self.libpostal.as_deref().unwrap_or("version not recorded"),
            self.libpostal_data,
            self.libpostal_load_seconds
        );
        let _ = writeln!(
            md,
            "- Timing: one thread. Each call is repeated in batches of at least {} µs; the median of {} batches is kept. Characters are the input's code points.",
            self.timing.batch_micros, self.timing.rounds
        );
        if let Some(cpu) = &self.cpu {
            let _ = writeln!(md, "- CPU: {cpu}");
        }
        let _ = writeln!(md, "- Written by {}.", self.tool);

        md.push_str(
            "\n## By script\n\n\
             | Script | Samples | Characters | ICU4X ns/char | libpostal ns/char | ICU4X ÷ libpostal | Verdict |\n\
             | --- | ---: | ---: | ---: | ---: | ---: | --- |\n",
        );
        for s in &self.scripts {
            let _ = writeln!(
                md,
                "| {} (`{}`) | {} | {} | {:.0} | {:.0} | {:.1}× | {} |",
                s.name,
                s.script,
                s.samples,
                s.chars,
                s.icu4x_ns_per_char,
                s.libpostal_ns_per_char,
                s.ratio,
                s.verdict.as_str()
            );
        }

        md.push_str(
            "\n## Per address\n\n\
             Microseconds per sample: minimum / median / maximum over the script's samples. \
             libpostal's whole expansion (`libpostal_expand_address`, language given) is shown for scale.\n\n\
             | Script | ICU4X | libpostal transliterate | libpostal expand |\n\
             | --- | ---: | ---: | ---: |\n",
        );
        for s in &self.scripts {
            let _ = writeln!(
                md,
                "| {} | {} | {} | {} |",
                s.name,
                spread(&s.icu4x_micros_per_sample),
                spread(&s.libpostal_micros_per_sample),
                spread(&s.libpostal_expand_micros_per_sample)
            );
        }

        md.push_str("\n## Transforms\n\n| Script | ICU4X | libpostal |\n| --- | --- | --- |\n");
        for s in &self.scripts {
            let _ = writeln!(
                md,
                "| {} | {} | {} |",
                s.name,
                codes(&s.icu4x_transforms),
                codes(&s.libpostal_transforms)
            );
        }

        md.push_str(
            "\n## Samples\n\n\
             | ID | Language | Characters | ICU4X ns | libpostal ns | Ratio | ICU4X output | libpostal output |\n\
             | --- | --- | ---: | ---: | ---: | ---: | --- | --- |\n",
        );
        for r in &self.samples {
            let _ = writeln!(
                md,
                "| {} | {} | {} | {:.0} | {:.0} | {:.1}× | {} | {} |",
                r.id,
                r.lang,
                r.chars,
                r.icu4x_nanos,
                r.libpostal_nanos,
                ratio(r.icu4x_nanos, r.libpostal_nanos),
                cell(&r.icu4x_output),
                cell(&r.libpostal_output)
            );
        }
        md
    }
}

fn summarize(script: &str, name: &str, rows: &[&SampleRow]) -> ScriptSummary {
    let chars: u64 = rows.iter().map(|r| r.chars).sum();
    let icu4x_total: f64 = rows.iter().map(|r| r.icu4x_nanos).sum();
    let libpostal_total: f64 = rows.iter().map(|r| r.libpostal_nanos).sum();
    let per_char = |total: f64| {
        if chars == 0 {
            0.0
        } else {
            total / chars as f64
        }
    };
    let icu4x_ns_per_char = per_char(icu4x_total);
    let libpostal_ns_per_char = per_char(libpostal_total);
    let ratio = ratio(icu4x_ns_per_char, libpostal_ns_per_char);
    let distinct = |pick: fn(&SampleRow) -> &str| {
        let mut out: Vec<String> = Vec::new();
        for r in rows {
            let v = pick(r);
            if !out.iter().any(|o| o == v) {
                out.push(v.to_owned());
            }
        }
        out
    };
    ScriptSummary {
        script: script.to_owned(),
        name: name.to_owned(),
        samples: rows.len() as u64,
        chars,
        icu4x_transforms: distinct(|r| &r.icu4x_transform),
        libpostal_transforms: distinct(|r| &r.libpostal_transform),
        icu4x_ns_per_char,
        libpostal_ns_per_char,
        ratio,
        verdict: Verdict::from_ratio(ratio),
        icu4x_micros_per_sample: Spread::of(rows.iter().map(|r| r.icu4x_nanos / 1e3)),
        libpostal_micros_per_sample: Spread::of(rows.iter().map(|r| r.libpostal_nanos / 1e3)),
        libpostal_expand_micros_per_sample: Spread::of(
            rows.iter().map(|r| r.libpostal_expand_nanos / 1e3),
        ),
    }
}

/// `a / b`, or infinity when `b` is zero.
fn ratio(a: f64, b: f64) -> f64 {
    if b > 0.0 { a / b } else { f64::INFINITY }
}

fn spread(s: &Spread) -> String {
    format!("{:.2} / {:.2} / {:.2}", s.min, s.median, s.max)
}

fn codes(list: &[String]) -> String {
    list.iter()
        .map(|s| format!("`{s}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Text for a Markdown table cell.
fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace(['\n', '\r'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdicts_follow_the_ratio() {
        assert_eq!(Verdict::from_ratio(0.4), Verdict::Meets);
        assert_eq!(Verdict::from_ratio(1.0), Verdict::Meets);
        assert_eq!(Verdict::from_ratio(1.2), Verdict::NearMiss);
        assert_eq!(Verdict::from_ratio(1.5), Verdict::NearMiss);
        assert_eq!(Verdict::from_ratio(1.51), Verdict::Misses);
        assert_eq!(Verdict::from_ratio(f64::INFINITY), Verdict::Misses);
    }

    #[test]
    fn spread_uses_nearest_rank() {
        let s = Spread::of([4.0, 1.0, 3.0, 2.0]);
        assert_eq!((s.min, s.median, s.max), (1.0, 2.0, 4.0));
        let s = Spread::of([5.0, 1.0, 3.0]);
        assert_eq!(s.median, 3.0);
    }
}
