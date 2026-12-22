//! Phrases that stand for more than one canonical form (A1 to A4).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::ALL;
use crate::dictionary::Reference;
use crate::problem::{EntryName, Problem, Rule, Skipped};
use crate::read::{Draft, DraftEntry};

/// An entry in the scope of one directory.
struct Scoped<'a> {
    draft: &'a Draft,
    entry: &'a DraftEntry,
    /// How an entry of the directory names this one.
    name: Reference,
}

/// Compares the entries of every directory with each other and with `all/`.
///
/// `incomplete` lists files that were not read in full, by directory. The
/// directories they are in the scope of are skipped: a reference to an entry
/// that could not be read would look wrong.
pub(crate) fn check(
    drafts: &[Draft],
    incomplete: &[(String, String)],
    problems: &mut Vec<Problem>,
) -> Vec<Skipped> {
    let directories: BTreeSet<&str> = drafts
        .iter()
        .map(|draft| draft.file.directory.as_str())
        .chain(incomplete.iter().map(|(directory, _)| directory.as_str()))
        .collect();
    let mut skipped: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for directory in directories {
        let mut is_complete = true;
        for (_, file) in incomplete
            .iter()
            .filter(|(of, _)| of == directory || of == ALL)
        {
            is_complete = false;
            skipped.entry(file).or_default().push(directory.to_owned());
        }
        if is_complete {
            check_directory(directory, drafts, problems);
        }
    }
    skipped
        .into_iter()
        .map(|(file, directories)| Skipped {
            file: file.to_owned(),
            directories,
        })
        .collect()
}

fn check_directory(directory: &str, drafts: &[Draft], problems: &mut Vec<Problem>) {
    let scope: Vec<Scoped<'_>> = drafts
        .iter()
        .filter(|draft| draft.file.directory == directory || draft.file.directory == ALL)
        .flat_map(|draft| {
            draft.entries().map(move |(stored, entry)| Scoped {
                draft,
                entry,
                name: Reference {
                    in_all: draft.file.directory != directory,
                    category: draft.file.category,
                    canonical: stored.canonical.clone(),
                },
            })
        })
        .collect();
    let collisions = collisions(&scope);

    for (index, from) in scope.iter().enumerate() {
        // Entries of all/ are checked with their own directory.
        if from.name.in_all {
            continue;
        }
        let mut report = |line, rule, message| {
            problems.push(Problem {
                file: from.draft.file.path.clone(),
                line: Some(line),
                rule,
                entry: Some(EntryName::Canonical(from.name.canonical.clone())),
                message,
            });
        };
        let colliding = collisions.get(&index);
        let mut named = HashSet::new();
        for (line, reference) in &from.entry.references {
            let target = describe(reference);
            if *reference == from.name {
                report(*line, Rule::A4, "names itself".to_owned());
            } else if !named.insert(reference) {
                report(*line, Rule::A4, format!("names {target} more than once"));
            } else if !scope.iter().any(|to| to.name == *reference) {
                report(
                    *line,
                    Rule::A3,
                    format!("names {target}, which does not exist"),
                );
            } else if !colliding.is_some_and(|c| c.keys().any(|&to| scope[to].name == *reference)) {
                report(
                    *line,
                    Rule::A3,
                    format!("names {target}, but the two share no ambiguous phrase"),
                );
            }
        }
        for (&to, forms) in colliding.into_iter().flatten() {
            let to = &scope[to].name;
            if named.contains(to) {
                continue;
            }
            let forms: Vec<_> = forms.iter().map(|form| format!("{form:?}")).collect();
            let rule = if to.in_all { Rule::A2 } else { Rule::A1 };
            report(
                from.entry.line,
                rule,
                format!(
                    "{} also stands for {}, which `ambiguous_with` does not name",
                    forms.join(", "),
                    describe(to)
                ),
            );
        }
    }
}

/// For each entry, the entries it collides with and the match forms they
/// share.
fn collisions<'a>(scope: &[Scoped<'a>]) -> BTreeMap<usize, BTreeMap<usize, Vec<&'a str>>> {
    let mut by_form: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, scoped) in scope.iter().enumerate() {
        for form in &scoped.entry.forms {
            by_form.entry(form).or_default().push(index);
        }
    }
    let mut collisions: BTreeMap<usize, BTreeMap<usize, Vec<&str>>> = BTreeMap::new();
    for (form, indexes) in by_form {
        for &a in &indexes {
            for &b in &indexes {
                if scope[a].entry.canonical_form != scope[b].entry.canonical_form {
                    let of_a = collisions.entry(a).or_default();
                    of_a.entry(b).or_default().push(form);
                }
            }
        }
    }
    collisions
}

fn describe(reference: &Reference) -> String {
    let all = if reference.in_all { "all/" } else { "" };
    format!("{:?} in {all}{}", reference.canonical, reference.category)
}
