//! Turns libpostal's lines into dictionary entries (`docs/spec/dictionaries.md`,
//! "Converting libpostal's dictionaries").

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use addrs_core::normalize;
use addrs_dict::{ALL, Category, Entry, Reference};
use anyhow::{Context as _, ensure};
use icu_normalizer::ComposingNormalizerBorrowed;

use super::exclusions::{Exclusions, Selected};
use super::source::{Kind, Line, SourceFile};
use super::summary::{Changed, DropReason, FileRecord, Merged, Summary};

/// Everything the conversion writes, before formatting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    /// Sorted by path.
    pub outputs: Vec<Output>,
    /// Without `output_sha256`, which depends on the formatting.
    pub summary: Summary,
}

/// One dictionary file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// The path from the dictionaries folder.
    pub path: String,
    pub directory: String,
    pub category: Category,
    pub upstream_files: Vec<String>,
    pub entries: Vec<Entry>,
}

/// Converts `files`, libpostal's dictionaries by path, without what
/// `exclusions` leaves out.
pub fn convert(
    files: &BTreeMap<String, String>,
    exclusions: &Exclusions,
) -> anyhow::Result<Conversion> {
    if let Some(missing) = exclusions.files.keys().find(|f| !files.contains_key(*f)) {
        anyhow::bail!("the exclusion list names {missing}, which does not exist");
    }
    let mut outputs = Vec::new();
    let mut records = Vec::new();
    // By directory: the record of its ambiguous_expansions.txt and the phrases.
    let mut expansions: BTreeMap<&str, (usize, Vec<String>)> = BTreeMap::new();
    for (upstream, text) in files {
        let file = SourceFile::parse(upstream, text)?;
        let mut record = FileRecord {
            upstream: upstream.clone(),
            lines_read: file.lines.len(),
            phrases_read: file.phrase_count(),
            ..FileRecord::default()
        };
        let selected = match exclusions.files.get(upstream) {
            None => Selected {
                lines: file.lines.clone(),
                ..Selected::default()
            },
            Some(exclusion) => {
                let selected = exclusion
                    .apply(&file)
                    .with_context(|| format!("can't leave out lines of {upstream}"))?;
                record.drop_phrases(exclusion.reason, selected.phrases_dropped);
                selected
            }
        };
        record.lines_dropped = selected.lines_dropped;
        let lines = fix_lines(&selected.lines, &mut record.changed)
            .with_context(|| format!("can't convert {upstream}"))?;
        match file.kind {
            Kind::AmbiguousExpansions => {
                let phrases = lines.into_iter().flatten().collect();
                expansions.insert(file.directory, (records.len(), phrases));
            }
            Kind::Category(category) => {
                let entries = merge(lines, &mut record);
                if !entries.is_empty() {
                    let path = format!("{}/{category}.toml", file.directory);
                    record.output = Some(path.clone());
                    outputs.push(Output {
                        path,
                        directory: file.directory.to_owned(),
                        category,
                        upstream_files: vec![upstream.clone()],
                        entries,
                    });
                }
            }
        }
        records.push(record);
    }
    for (directory, (record, phrases)) in expansions {
        mark_literals(directory, &phrases, &mut outputs, &mut records[record]);
    }
    outputs.sort_by(|a, b| a.path.cmp(&b.path));
    mark_ambiguities(&mut outputs);
    Ok(Conversion {
        outputs,
        summary: Summary {
            libpostal_commit: exclusions.libpostal_commit.clone(),
            files: records,
        },
    })
}

/// The phrases of each line after the text fixes.
fn fix_lines(lines: &[Line<'_>], changed: &mut Vec<Changed>) -> anyhow::Result<Vec<Vec<String>>> {
    let mut fix = |line: &Line<'_>, phrase: &str| {
        let fixed = fix_text(phrase);
        ensure!(
            !fixed.is_empty(),
            "line {}: nothing is left of a phrase",
            line.number
        );
        if fixed != phrase {
            changed.push(Changed {
                from: phrase.to_owned(),
                to: fixed.clone(),
            });
        }
        Ok(fixed)
    };
    lines
        .iter()
        .map(|line| {
            line.phrases
                .iter()
                .map(|phrase| fix(line, phrase))
                .collect()
        })
        .collect()
}

/// The spec's text fixes, in its order.
fn fix_text(phrase: &str) -> String {
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    let spaced = phrase.split_whitespace().collect::<Vec<_>>().join(" ");
    let visible = spaced.replace('\u{200b}', "");
    let lower = nfc.normalize(&visible).to_lowercase();
    nfc.normalize(&lower).into_owned()
}

fn match_form(phrase: &str) -> String {
    normalize(phrase).text().to_owned()
}

/// Makes the entries of one file: lines with the same canonical form become
/// one entry, and phrases repeated in an entry are dropped.
fn merge(lines: Vec<Vec<String>>, record: &mut FileRecord) -> Vec<Entry> {
    let mut merged: Vec<(Vec<String>, usize)> = Vec::new();
    let mut by_canonical: HashMap<String, usize> = HashMap::new();
    for phrases in lines {
        let index = *by_canonical
            .entry(match_form(&phrases[0]))
            .or_insert(merged.len());
        if let Some((earlier, lines)) = merged.get_mut(index) {
            earlier.extend(phrases);
            *lines += 1;
            record.lines_merged += 1;
        } else {
            merged.push((phrases, 1));
        }
    }
    let mut repeated = 0;
    let entries: Vec<_> = merged
        .into_iter()
        .map(|(mut phrases, lines)| {
            let read = phrases.len();
            let mut seen = HashSet::new();
            phrases.retain(|phrase| seen.insert(phrase.clone()));
            repeated += read - phrases.len();
            record.phrases_written += phrases.len();
            let canonical = phrases.remove(0);
            if lines > 1 {
                record.merged.push(Merged {
                    canonical: canonical.clone(),
                    lines,
                });
            }
            Entry {
                canonical,
                variants: phrases,
                ..Entry::default()
            }
        })
        .collect();
    record.entries_written = entries.len();
    record.drop_phrases(DropReason::RepeatedPhrase, repeated);
    entries
}

/// Fills `also_literal` in a directory from its `ambiguous_expansions.txt`.
fn mark_literals(
    directory: &str,
    expansions: &[String],
    outputs: &mut [Output],
    record: &mut FileRecord,
) {
    let forms: Vec<_> = expansions.iter().map(|phrase| match_form(phrase)).collect();
    let mut matched = HashSet::new();
    for output in outputs.iter_mut().filter(|o| o.directory == directory) {
        let mut supplied = false;
        for entry in &mut output.entries {
            let literal: Vec<_> = entry
                .phrases()
                .filter(|phrase| {
                    let form = match_form(phrase);
                    let is_literal = forms.contains(&form);
                    if is_literal {
                        matched.insert(form);
                    }
                    is_literal
                })
                .map(str::to_owned)
                .collect();
            supplied |= !literal.is_empty();
            entry.also_literal = literal;
        }
        if supplied {
            output.upstream_files.push(record.upstream.clone());
        }
    }
    let written = forms.iter().filter(|form| matched.contains(*form)).count();
    record.phrases_written = written;
    record.drop_phrases(DropReason::NoEntry, forms.len() - written);
}

/// Fills `ambiguous_with`, as rules A1 and A2 require.
fn mark_ambiguities(outputs: &mut [Output]) {
    /// Where an entry is in `outputs`, and its canonical match form.
    type Position = (usize, usize, String);
    /// Sorted by language, category name and canonical form.
    type References<'a> = BTreeSet<(&'a str, &'a str, Reference)>;
    let mut by_form: HashMap<String, Vec<Position>> = HashMap::new();
    for (file, output) in outputs.iter().enumerate() {
        for (index, entry) in output.entries.iter().enumerate() {
            let canonical = match_form(&entry.canonical);
            for form in entry.phrases().map(match_form).collect::<BTreeSet<_>>() {
                let position = (file, index, canonical.clone());
                by_form.entry(form).or_default().push(position);
            }
        }
    }
    let mut references: BTreeMap<(usize, usize), References<'_>> = BTreeMap::new();
    for positions in by_form.values() {
        for (file, index, canonical) in positions {
            let from = &outputs[*file];
            for (other_file, other_index, other_canonical) in positions {
                let to = &outputs[*other_file];
                let in_scope = to.directory == from.directory || to.directory == ALL;
                if !in_scope || canonical == other_canonical {
                    continue;
                }
                let reference = Reference {
                    in_all: to.directory != from.directory,
                    category: to.category,
                    canonical: to.entries[*other_index].canonical.clone(),
                };
                let key = (to.directory.as_str(), to.category.as_str(), reference);
                references.entry((*file, *index)).or_default().insert(key);
            }
        }
    }
    let references: Vec<_> = references
        .into_iter()
        .map(|(at, set)| (at, set.into_iter().map(|(.., reference)| reference)))
        .map(|(at, set)| (at, set.collect::<Vec<_>>()))
        .collect();
    for ((file, index), references) in references {
        outputs[file].entries[index].ambiguous_with = references;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_fixes() {
        for (from, to) in [
            (" cll", "cll"),
            ("r  d\u{a0}c ", "r d c"),
            ("af \u{200b}\u{200b}mig", "af mig"),
            ("Булевард", "булевард"),
            ("rai\u{306}ona", "raĭona"),
            // Written distinctions stay.
            ("straße", "straße"),
            ("№", "№"),
        ] {
            assert_eq!(fix_text(from), to, "{from:?}");
        }
    }
}
