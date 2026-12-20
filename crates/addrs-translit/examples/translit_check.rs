//! ICU4X go/no-go check (issue #4): transliteration quality, speed and data
//! size per script, and word segmentation for Thai, Lao, Khmer and Burmese.
//!
//! Run with:
//!
//! ```sh
//! cargo run --release -p addrs-translit --example translit_check
//! ```
//!
//! Prints a Markdown report. Inputs are the hand-written fixtures in
//! `testdata/translit/`.

#![forbid(unsafe_code)]

#[path = "../tests/common/mod.rs"]
mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::hint::black_box;
use std::time::{Duration, Instant};

use addrs_translit::{Script, Transliterator};
use common::{Sample, SegmentSample, boundary_counts, candidates, score, show_segments};
use icu_experimental::transliterate::provider::TransliteratorRulesV1;
use icu_locale_core::Locale;
use icu_provider::prelude::*;
use icu_segmenter::WordSegmenter;
use icu_segmenter::options::WordBreakInvariantOptions;
use icu_segmenter::provider::{SegmenterDictionaryExtendedV2, SegmenterLstmAutoV1};

fn main() {
    let samples = common::load_samples();
    let segment_samples = common::load_segment_samples();

    println!("# ICU4X check report\n");
    println!(
        "icu_experimental 0.7.0, icu_segmenter 2.4.0 (compiled data). {} transliteration \
         samples, {} segmentation samples.\n",
        samples.len(),
        segment_samples.len()
    );
    println!(
        "Exact: share of samples whose output equals an expected spelling after \
         lower-casing, removing accents and keeping only a-z and 0-9. Similarity: mean of \
         1 − edit distance / length on the same folded strings. Speed: transliteration time \
         per input character, release build, one thread. Build: time to construct the \
         transliterator. Rules: serialized size (postcard) of the rule data, including the \
         rule sets it calls.\n"
    );

    transliteration_report(&samples);
    segmentation_report(&segment_samples);
}

struct CandidateResult {
    label: &'static str,
    ids: BTreeSet<String>,
    missing_ids: BTreeSet<String>,
    covered: usize,
    exact: usize,
    similarity: f64,
    ns_per_char: Option<f64>,
    build: Option<Duration>,
    rules_bytes: usize,
    outputs: BTreeMap<String, Option<String>>,
}

fn transliteration_report(samples: &[Sample]) {
    println!("## Transliteration\n");
    println!(
        "| Script | Scheme | Transform ID(s) | Covered | Exact | Similarity | ns/char | Build µs | Rules KiB |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");

    let mut details = Vec::new();
    for script in Script::ALL {
        let group: Vec<&Sample> = samples.iter().filter(|s| s.script == script).collect();
        let results: Vec<CandidateResult> = candidates(script)
            .iter()
            .map(|cand| run_candidate(cand, &group))
            .collect();
        for r in &results {
            let ids = r
                .ids
                .iter()
                .map(|id| format!("`{id}`"))
                .chain(r.missing_ids.iter().map(|id| format!("~~`{id}`~~")))
                .collect::<Vec<_>>()
                .join(", ");
            let n = group.len();
            if r.covered == 0 {
                println!(
                    "| {} | {} | {ids} | 0/{n} | – | – | – | – | – |",
                    script.name(),
                    r.label
                );
                continue;
            }
            println!(
                "| {} | {} | {ids} | {}/{n} | {}/{} | {:.2} | {} | {} | {:.1} |",
                script.name(),
                r.label,
                r.covered,
                r.exact,
                r.covered,
                r.similarity / r.covered as f64,
                r.ns_per_char.map_or("–".into(), |v| format!("{v:.0}")),
                r.build
                    .map_or("–".into(), |d| format!("{:.1}", d.as_secs_f64() * 1e6)),
                r.rules_bytes as f64 / 1024.0,
            );
        }
        details.push((script, group, results));
    }
    println!("\n~~Struck-through~~ IDs are not in ICU4X's compiled data.\n");

    println!(
        "For scale: icu_experimental_data 0.7.0 bakes 416 transliterators in about 2,066 KiB \
         (its own figure). With `compiled_data` all of them are linked in, because the ID is \
         chosen at run time.\n"
    );

    println!("### Outputs\n");
    for (script, group, results) in details {
        println!("#### {}\n", script.name());
        let labels: Vec<&str> = results.iter().map(|r| r.label).collect();
        println!("| Sample | Text | Expected | {} |", labels.join(" | "));
        println!("|---|---|---|{}", "---|".repeat(labels.len()));
        for s in group {
            let cells: Vec<String> = results
                .iter()
                .map(|r| match r.outputs.get(&s.id).cloned().flatten() {
                    Some(out) => {
                        let mark = if score(&out, &s.expected).exact {
                            " ✓"
                        } else {
                            ""
                        };
                        format!("{}{mark}", out.replace('|', "\\|"))
                    }
                    None => "–".into(),
                })
                .collect();
            println!(
                "| {} | {} | {} | {} |",
                s.id,
                s.text,
                s.expected.join(" / "),
                cells.join(" | ")
            );
        }
        println!();
    }
}

fn run_candidate(cand: &common::Candidate, group: &[&Sample]) -> CandidateResult {
    let mut r = CandidateResult {
        label: cand.label,
        ids: BTreeSet::new(),
        missing_ids: BTreeSet::new(),
        covered: 0,
        exact: 0,
        similarity: 0.0,
        ns_per_char: None,
        build: None,
        rules_bytes: 0,
        outputs: BTreeMap::new(),
    };
    // Build one transliterator per distinct ID (language-specific IDs differ
    // per sample language).
    let mut built: BTreeMap<String, Option<Transliterator>> = BTreeMap::new();
    for s in group {
        let id = cand.id_for(&s.lang);
        let t = built
            .entry(id.clone())
            .or_insert_with(|| Transliterator::new(&id).ok());
        match t {
            Some(t) => {
                r.ids.insert(id);
                let out = t.transliterate(&s.text);
                let sc = score(&out, &s.expected);
                r.covered += 1;
                r.exact += usize::from(sc.exact);
                r.similarity += sc.similarity;
                r.outputs.insert(s.id.clone(), Some(out));
            }
            None => {
                r.missing_ids.insert(id);
                r.outputs.insert(s.id.clone(), None);
            }
        }
    }
    if r.covered == 0 {
        return r;
    }

    // Speed over the samples each ID covers, and build time per ID; both
    // averaged across IDs, weighted by the characters / IDs involved.
    let mut total_ns = 0.0;
    let mut total_chars = 0usize;
    let mut build_total = Duration::ZERO;
    let mut seen_rules = BTreeSet::new();
    for (id, t) in &built {
        let Some(t) = t else { continue };
        let texts: Vec<&str> = group
            .iter()
            .filter(|s| cand.id_for(&s.lang) == *id)
            .map(|s| s.text.as_str())
            .collect();
        let chars: usize = texts.iter().map(|s| s.chars().count()).sum();
        let (ns, reps) = time_transliteration(t, &texts);
        total_ns += ns;
        total_chars += chars * reps;
        build_total += time_build(id);
        r.rules_bytes += rules_bytes(id, &mut seen_rules);
    }
    r.ns_per_char = Some(total_ns / total_chars as f64);
    r.build = Some(build_total / r.ids.len() as u32);
    r
}

/// Transliterates the texts repeatedly for at least 200 ms; returns the
/// total nanoseconds and the number of passes.
fn time_transliteration(t: &Transliterator, texts: &[&str]) -> (f64, usize) {
    for s in texts {
        black_box(t.transliterate(s));
    }
    let start = Instant::now();
    let mut reps = 0;
    while start.elapsed() < Duration::from_millis(200) {
        for s in texts {
            black_box(t.transliterate(black_box(s)));
        }
        reps += 1;
    }
    (start.elapsed().as_nanos() as f64, reps)
}

/// Median construction time over 201 builds.
fn time_build(id: &str) -> Duration {
    let mut times: Vec<Duration> = (0..201)
        .map(|_| {
            let start = Instant::now();
            black_box(Transliterator::new(black_box(id)).ok());
            start.elapsed()
        })
        .collect();
    times.sort_unstable();
    times[times.len() / 2]
}

/// Serialized size of a transliterator's rules plus every rule set it calls,
/// counting each rule set once across `seen`. Built-in steps (`any-nfd`,
/// `any-lower`, …) use ICU4X's normalizer and case data, shared with the
/// rest of the library, and are not counted.
fn rules_bytes(id: &str, seen: &mut BTreeSet<String>) -> usize {
    let key = match id.parse::<Locale>() {
        Ok(l) => l.to_string().to_ascii_lowercase(),
        Err(_) => id.to_ascii_lowercase(),
    };
    if key.starts_with("any-") || !seen.insert(key.clone()) {
        return 0;
    }
    let Ok(attrs) = DataMarkerAttributes::try_from_str(&key) else {
        return 0;
    };
    let req = DataRequest {
        id: DataIdentifierBorrowed::for_marker_attributes(attrs),
        ..Default::default()
    };
    let Ok(resp) =
        DataProvider::<TransliteratorRulesV1>::load(&icu_experimental::provider::Baked, req)
    else {
        return 0;
    };
    let rules = resp.payload.get();
    let own = postcard::to_allocvec(rules).map_or(0, |v| v.len());
    let deps: Vec<String> = rules.deps().map(|d| d.into_owned()).collect();
    own + deps.iter().map(|d| rules_bytes(d, seen)).sum::<usize>()
}

fn segmentation_report(samples: &[SegmentSample]) {
    println!("## Word segmentation\n");
    println!(
        "Boundaries the segmenter reports, scored against hand-marked word boundaries \
         (place names count as one word; boundaries marked optional are not scored). \
         `auto` is ICU4X's default constructor, which uses the LSTM models for these \
         scripts.\n"
    );
    let opts = WordBreakInvariantOptions::default();
    let models = [
        ("auto", WordSegmenter::new_auto(opts)),
        ("lstm", WordSegmenter::new_lstm(opts)),
        ("dictionary", WordSegmenter::new_dictionary(opts)),
    ];
    let model_attr = |script: Script| match script {
        Script::Thai => ("thaidict", "Thai_"),
        Script::Lao => ("laodict", "Lao_"),
        Script::Khmer => ("khmerdict", "Khmer_"),
        _ => ("burmesedict", "Burmese_"),
    };

    println!("| Script | Model | Precision | Recall | F1 | Model KiB | µs/sample |");
    println!("|---|---|---|---|---|---|---|");
    let scripts = [Script::Thai, Script::Lao, Script::Khmer, Script::Myanmar];
    for script in scripts {
        let group: Vec<&SegmentSample> = samples.iter().filter(|s| s.script == script).collect();
        let (dict_attr, lstm_attr) = model_attr(script);
        for (name, seg) in &models {
            let (mut tp, mut fp, mut fn_) = (0, 0, 0);
            for s in &group {
                let b: Vec<usize> = seg.segment_str(&s.text).collect();
                let (a, b_, c) = boundary_counts(&b, s);
                tp += a;
                fp += b_;
                fn_ += c;
            }
            let p = tp as f64 / (tp + fp).max(1) as f64;
            let rc = tp as f64 / (tp + fn_).max(1) as f64;
            let f1 = if p + rc == 0.0 {
                0.0
            } else {
                2.0 * p * rc / (p + rc)
            };
            let size = if *name == "dictionary" {
                model_bytes!(SegmenterDictionaryExtendedV2, dict_attr, false)
            } else {
                model_bytes!(SegmenterLstmAutoV1, lstm_attr, true)
            };
            let start = Instant::now();
            let mut reps = 0;
            while start.elapsed() < Duration::from_millis(100) {
                for s in &group {
                    black_box(seg.segment_str(black_box(&s.text)).count());
                }
                reps += 1;
            }
            let us = start.elapsed().as_secs_f64() * 1e6 / (reps * group.len()) as f64;
            println!(
                "| {} | {name} | {p:.2} | {rc:.2} | {f1:.2} | {} | {us:.1} |",
                script.name(),
                size.map_or("–".into(), |b| format!("{:.0}", b as f64 / 1024.0)),
            );
        }
    }

    println!("\n### Segments\n");
    println!("| Sample | Expected | auto | lstm | dictionary |");
    println!("|---|---|---|---|---|");
    for s in samples {
        let mut expected: Vec<usize> = s.required.clone();
        expected.push(0);
        expected.push(s.text.len());
        expected.sort_unstable();
        let cells: Vec<String> = models
            .iter()
            .map(|(_, seg)| {
                let b: Vec<usize> = seg.segment_str(&s.text).collect();
                show_segments(&s.text, &b).replace('|', "\\|")
            })
            .collect();
        println!(
            "| {} | {} | {} |",
            s.id,
            show_segments(&s.text, &expected).replace('|', "\\|"),
            cells.join(" | ")
        );
    }
}

/// Serialized size of one segmentation model from the compiled data.
/// `$prefix`: the attribute is a prefix of the model name (LSTM models).
macro_rules! model_bytes {
    ($marker:ty, $attr:expr, $prefix:expr) => {{
        (|| {
            let attrs = DataMarkerAttributes::try_from_str($attr).ok()?;
            let mut metadata = DataRequestMetadata::default();
            metadata.attributes_prefix_match = $prefix;
            let req = DataRequest {
                id: DataIdentifierBorrowed::for_marker_attributes(attrs),
                metadata,
            };
            let resp = DataProvider::<$marker>::load(&icu_segmenter::provider::Baked, req).ok()?;
            postcard::to_allocvec(resp.payload.get())
                .ok()
                .map(|v| v.len())
        })()
    }};
}
use model_bytes;
