//! Turns libpostal's number rules into ours
//! (`docs/spec/number-words.md`, "Converting libpostal's rules").

use std::collections::BTreeMap;

use anyhow::{Context as _, bail, ensure};
use serde::Deserialize;

use super::source::{Fields, Scalar, SourceFile};
use super::summary::{DropReason, Dropped, FileRecord, LeftOut};

/// The part of a number file that has rules.
#[derive(Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Rules {
    #[serde(default, rename = "rule")]
    pub rules: Vec<Rule>,
    #[serde(default, rename = "ordinal_ending")]
    pub endings: Vec<Ending>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub kind: String,
    pub value: u64,
    pub words: Vec<String>,
    pub left: Option<String>,
    pub left_words: Vec<String>,
    pub right: Option<String>,
    pub right_words: Vec<String>,
    pub right_below: Option<u64>,
    pub never_last: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ending {
    pub write: Option<String>,
    pub read: Vec<String>,
    pub number_ends_with: Vec<String>,
    pub except: Vec<String>,
    pub before_words: Vec<String>,
    pub before_any_word: bool,
    pub after: Vec<String>,
    pub then: Option<String>,
}

/// The languages in which a word like "and" also stands between the tens and what is
/// added to them: `vinte e cinco`.
const WORD_AFTER_TENS: [&str; 3] = ["es", "fr", "pt"];

/// The rules of a file, and the counts of its record in the summary.
pub fn convert(language: &str, source: &SourceFile) -> anyhow::Result<(Rules, FileRecord)> {
    let mut left_out = BTreeMap::<String, usize>::new();
    let mut leave_out = |name: &str| *left_out.entry(name.to_owned()).or_default() += 1;

    for (name, value) in &source.settings {
        match (name.as_str(), value) {
            ("whole_words_only", Scalar::Bool(true)) => {}
            ("default_separator", Scalar::Text(_)) => leave_out(name),
            _ => bail!("`{name}` is {value:?}"),
        }
    }
    let mut record = FileRecord {
        names_read: source.rules.len(),
        ..FileRecord::default()
    };
    let mut rules: Vec<Rule> = Vec::new();
    let mut repeated = 0;
    for fields in &source.rules {
        let mut rule = rule(fields, &mut leave_out)
            .with_context(|| format!("the rule with the fields {fields:?}"))?;
        let first = if WORD_AFTER_TENS.contains(&language) {
            20
        } else {
            100
        };
        if rule.right.is_some() && rule.value >= first && rule.kind == "cardinal" {
            rule.right_words.clone_from(&source.stopwords);
        }
        let words = std::mem::take(&mut rule.words);
        let left_words = std::mem::take(&mut rule.left_words);
        let is_same = |other: &Rule| {
            let other = Rule {
                words: Vec::new(),
                left_words: Vec::new(),
                ..other.clone()
            };
            other == rule
        };
        let index = rules.iter().position(is_same);
        match index.map(|index| &mut rules[index]) {
            Some(other) => {
                for word in left_words {
                    if !other.left_words.contains(&word) {
                        other.left_words.push(word);
                    }
                }
                if other.words.contains(&words[0]) {
                    repeated += 1;
                } else {
                    other.words.extend(words);
                }
            }
            None => rules.push(Rule {
                words,
                left_words,
                ..rule
            }),
        }
    }
    for rule in &rules {
        ensure!(
            rule.left.as_deref() != Some("add") || !rule.left_words.is_empty(),
            "nothing joins {:?} to what is added",
            rule.words
        );
    }
    record.rules_written = rules.len();
    record.words_written = rules.iter().map(|rule| rule.words.len()).sum();
    record.drop(DropReason::RepeatedWord, repeated);

    let mut suffixes: Vec<(String, String)> = Vec::new();
    let mut without_letters = 0;
    let mut repeated = 0;
    for indicators in &source.indicators {
        for (name, value) in &indicators.fields {
            match (name.as_str(), value) {
                ("gender" | "category", Scalar::Text(_)) => leave_out(name),
                _ => bail!("endings by `{name}`, which is {value:?}"),
            }
        }
        record.endings_read += indicators.suffixes.len();
        for (digits, suffix) in &indicators.suffixes {
            // `.º` is `º` after a period, which is read as `º` is.
            let suffix = letters(suffix.trim_start_matches('.'));
            let pair = (digits.clone(), suffix);
            if !pair.1.contains(char::is_alphabetic) {
                without_letters += 1;
            } else if suffixes.contains(&pair) {
                repeated += 1;
            } else {
                suffixes.push(pair);
            }
        }
    }
    record.endings_written = suffixes.len();
    let endings = endings(&suffixes);
    record.drop(DropReason::NoLetters, without_letters);
    record.drop(DropReason::RepeatedEnding, repeated);
    record.left_out = left_out
        .into_iter()
        .map(|(field, count)| LeftOut { field, count })
        .collect();
    Ok((Rules { rules, endings }, record))
}

fn rule(fields: &Fields, leave_out: &mut impl FnMut(&str)) -> anyhow::Result<Rule> {
    let mut rule = Rule::default();
    let mut separator = None;
    for (name, value) in fields {
        match (name.as_str(), value) {
            // `dix-sept` and `dix sept` are read alike.
            ("name", Scalar::Text(name)) => {
                rule.words
                    .push(without_soft_hyphens(name).replace('-', " "));
            }
            ("value", Scalar::Integer(value)) => rule.value = *value,
            ("type", Scalar::Text(kind)) => rule.kind.clone_from(kind),
            ("left", Scalar::Text(left)) => {
                rule.left = Some(match left.as_str() {
                    "add" | "multiply" => left.clone(),
                    "concat_only_if_number" => "digit".to_owned(),
                    _ => bail!("`left` is {left:?}"),
                });
            }
            ("left_separator", Scalar::Text(text)) => separator = Some(text),
            ("radix", Scalar::Integer(radix)) => rule.right_below = Some(*radix),
            ("right", Scalar::Text(right)) if right == "add" => rule.right = Some(right.clone()),
            ("gender" | "category" | "right_separator", Scalar::Text(_))
            | ("multiply_gte", Scalar::Integer(_))
            | ("exact_multiple_only", Scalar::Bool(_)) => leave_out(name),
            _ => bail!("`{name}` is {value:?}"),
        }
    }
    ensure!(rule.words.len() == 1, "it has no name, or several");
    ensure!(
        matches!(rule.kind.as_str(), "cardinal" | "ordinal"),
        "`type` is {:?}",
        rule.kind
    );
    match separator {
        Some(word) if rule.left.as_deref() == Some("add") => {
            let word = without_soft_hyphens(word).trim().to_owned();
            ensure!(!word.is_empty(), "nothing joins it to what is added");
            rule.left_words.push(word);
        }
        Some(_) => leave_out("left_separator"),
        None => {}
    }
    if rule.right.is_none() && rule.right_below.take().is_some() {
        leave_out("radix");
    }
    Ok(rule)
}

/// libpostal has them inside some words: `twee\u{AD}ën\u{AD}twintig`.
fn without_soft_hyphens(text: &str) -> String {
    text.replace('\u{AD}', "")
}

/// The letters of a suffix as ordinary ones: `er` for `ᵉʳ`, but `º` stays.
fn letters(suffix: &str) -> String {
    if suffix.contains(['º', 'ª']) {
        return suffix.to_owned();
    }
    addrs_core::normalize(suffix).text().to_owned()
}

/// One item for each suffix, in the order of the file. The first that a number has is
/// written, and the others are only read.
fn endings(suffixes: &[(String, String)]) -> Vec<Ending> {
    let mut out: Vec<Ending> = Vec::new();
    for (digits, suffix) in suffixes {
        let first = suffixes.iter().find(|(other, _)| other == digits);
        let is_first = first.is_some_and(|(_, first)| first == suffix);
        let (write, read) = if is_first {
            (Some(suffix.clone()), Vec::new())
        } else {
            (None, vec![suffix.clone()])
        };
        let is_same = |e: &Ending| (&e.write, &e.read) == (&write, &read);
        let index = out.iter().position(is_same).unwrap_or_else(|| {
            out.push(Ending {
                write: write.clone(),
                read: read.clone(),
                ..Ending::default()
            });
            out.len() - 1
        });
        let ending = &mut out[index];
        ending.number_ends_with.push(digits.clone());
        // libpostal takes the suffixes of the longest digits that fit.
        for (longer, _) in suffixes {
            let is_longer = longer.len() > digits.len() && longer.ends_with(digits.as_str());
            let has_suffix = || suffixes.contains(&(longer.clone(), suffix.clone()));
            if is_longer && !ending.except.contains(longer) && !has_suffix() {
                ending.except.push(longer.clone());
            }
        }
    }
    out
}

impl FileRecord {
    /// Counts what was dropped. Nothing is recorded for a count of 0.
    fn drop(&mut self, reason: DropReason, count: usize) {
        if count > 0 {
            self.dropped.push(Dropped { reason, count });
        }
    }
}
