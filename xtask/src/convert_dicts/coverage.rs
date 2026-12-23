//! Checks that everything read from libpostal was written, or dropped for a
//! stated reason (`docs/spec/dictionaries.md`, C1 to C6). Needs no libpostal
//! checkout, except [`check_source`].

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use addrs_dict::{Dictionaries, DictionaryFile, Source};
use anyhow::{Context as _, bail};

use super::convert::convert;
use super::exclusions::{Exclusions, Scope};
use super::source::{AMBIGUOUS_EXPANSIONS, read_all};
use super::summary::{FileRecord, Summary};
use crate::eval_data::tools::hash_bytes;

/// The converted files that were edited by hand since.
pub type Edited = BTreeSet<String>;

/// Runs C1 to C6 on a dictionaries folder. Fails with every problem found.
pub fn check(root: &Path, exclusions: &Exclusions) -> anyhow::Result<Edited> {
    let dictionaries =
        addrs_dict::load(root).with_context(|| format!("failed to load {}", root.display()))?;
    let summary = Summary::load(root)?;
    let mut problems = Vec::new();
    let mut edited = Edited::new();
    let mut outputs: BTreeMap<&str, usize> = BTreeMap::new();
    for record in &summary.files {
        let mut report = |rule: &str, message: String| {
            problems.push(format!("{}: {rule}: {message}", record.upstream))
        };
        check_counts(record, &mut report);
        check_exclusion(record, exclusions, &mut report);
        if let Some(output) = &record.output {
            *outputs.entry(output).or_default() += 1;
            match dictionaries.files.iter().find(|file| file.path == *output) {
                None => report("C3", format!("{output} is missing")),
                Some(file) if is_unedited(record, file) => check_written(record, file, &mut report),
                Some(file) => {
                    edited.insert(output.clone());
                    if !file.meta.sources.contains(&Source::Addrs) {
                        let message = format!(
                            "{output} was edited since the conversion, so its `sources` must \
                             include \"addrs\""
                        );
                        report("C4", message);
                    }
                }
            }
        }
    }
    for upstream in exclusions.files.keys() {
        if !summary.files.iter().any(|file| file.upstream == *upstream) {
            problems.push(format!("{upstream}: C6: not in the summary"));
        }
    }
    for file in &dictionaries.files {
        let count = outputs.get(file.path.as_str()).copied().unwrap_or(0);
        if file.meta.sources.contains(&Source::Libpostal) && count != 1 {
            problems.push(format!(
                "{}: C5: the output of {count} files in the summary, not of one",
                file.path
            ));
        }
    }
    if !problems.is_empty() {
        bail!("{} problems:\n{}", problems.len(), problems.join("\n"));
    }
    Ok(edited)
}

/// C1 and C2.
fn check_counts(record: &FileRecord, report: &mut impl FnMut(&str, String)) {
    let dropped: usize = record.dropped.iter().map(|dropped| dropped.count).sum();
    if record.phrases_read != record.phrases_written + dropped {
        let message = format!(
            "{} phrases read, but {} written and {dropped} dropped",
            record.phrases_read, record.phrases_written
        );
        report("C1", message);
    }
    if record
        .upstream
        .ends_with(&format!("/{AMBIGUOUS_EXPANSIONS}.txt"))
    {
        return;
    }
    let (written, merged, left_out) = (
        record.entries_written,
        record.lines_merged,
        record.lines_dropped,
    );
    if record.lines_read != written + merged + left_out {
        let message = format!(
            "{} lines read, but {written} entries written, {merged} lines merged and \
             {left_out} dropped",
            record.lines_read
        );
        report("C2", message);
    }
    let lines: usize = record.merged.iter().map(|merged| merged.lines).sum();
    if lines != merged + record.merged.len() {
        let message = format!(
            "{} merged entries of {lines} lines together do not make {merged} merged lines",
            record.merged.len()
        );
        report("C2", message);
    }
}

fn is_unedited(record: &FileRecord, file: &DictionaryFile) -> bool {
    record.output_sha256.as_deref() == Some(hash_bytes(file.text.as_bytes()).as_str())
}

/// C3.
fn check_written(
    record: &FileRecord,
    file: &DictionaryFile,
    report: &mut impl FnMut(&str, String),
) {
    let entries = file.entries.len();
    let phrases: usize = file.entries.iter().map(|e| e.phrases().count()).sum();
    if (entries, phrases) != (record.entries_written, record.phrases_written) {
        let message = format!(
            "{} has {entries} entries and {phrases} phrases, not {} and {}",
            file.path, record.entries_written, record.phrases_written
        );
        report("C3", message);
    }
}

/// C6.
fn check_exclusion(
    record: &FileRecord,
    exclusions: &Exclusions,
    report: &mut impl FnMut(&str, String),
) {
    let exclusion = exclusions.files.get(&record.upstream);
    let listed = match exclusion.map(|exclusion| &exclusion.scope) {
        None => 0,
        Some(Scope::WholeFile) => record.lines_read,
        Some(Scope::Lines { dropped, .. }) => dropped.len(),
    };
    if record.lines_dropped != listed {
        let message = format!(
            "{} lines dropped, but the exclusion list has {listed}",
            record.lines_dropped
        );
        report("C6", message);
    }
    let expected: Vec<_> = exclusion.iter().map(|exclusion| exclusion.reason).collect();
    let stated: Vec<_> = record
        .dropped
        .iter()
        .map(|dropped| dropped.reason)
        .filter(|reason| reason.is_exclusion())
        .collect();
    if stated != expected {
        report(
            "C6",
            format!("dropped as {stated:?}, but the exclusion list has {expected:?}"),
        );
    }
}

/// Converts a libpostal checkout again, in memory, and compares the result
/// with the summary and with every converted file that is unedited.
pub fn check_source(root: &Path, exclusions: &Exclusions, libpostal: &Path) -> anyhow::Result<()> {
    let dictionaries: Dictionaries =
        addrs_dict::load(root).with_context(|| format!("failed to load {}", root.display()))?;
    let summary = Summary::load(root)?;
    let again = convert(&read_all(libpostal)?, exclusions)?;
    let mut recorded = summary.clone();
    for record in &mut recorded.files {
        record.output_sha256 = None;
    }
    if recorded != again.summary {
        bail!("the summary is not what {} gives", libpostal.display());
    }
    for record in &summary.files {
        let Some(path) = &record.output else { continue };
        let file = dictionaries.files.iter().find(|file| file.path == *path);
        let file = file.with_context(|| format!("{path} is missing"))?;
        let converted = again.outputs.iter().find(|output| output.path == *path);
        if is_unedited(record, file) && converted.map(|c| &c.entries) != Some(&file.entries) {
            bail!("{path} does not have the entries of {}", record.upstream);
        }
    }
    Ok(())
}
