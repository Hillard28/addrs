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
    pub never_last: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ending {
    pub write: Option<String>,
    pub read: Vec<String>,
    pub number_ends_with: Vec<String>,
    pub except: Vec<String>,
}

/// The rules of a file, and the counts of its record in the summary.
pub fn convert(source: &SourceFile) -> anyhow::Result<(Rules, FileRecord)> {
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
        if rule.right.is_some() && rule.value >= 100 {
            rule.right_words.clone_from(&source.stopwords);
        }
        let words = std::mem::take(&mut rule.words);
        let is_same = |other: &&mut Rule| {
            let other = Rule {
                words: Vec::new(),
                ..(**other).clone()
            };
            other == rule
        };
        match rules.iter_mut().find(is_same) {
            Some(other) if other.words.contains(&words[0]) => repeated += 1,
            Some(other) => other.words.extend(words),
            None => rules.push(Rule { words, ..rule }),
        }
    }
    record.rules_written = rules.len();
    record.words_written = rules.iter().map(|rule| rule.words.len()).sum();
    record.drop(DropReason::RepeatedWord, repeated);

    let mut endings = Vec::new();
    let mut without_letters = 0;
    for indicators in &source.indicators {
        ensure!(
            indicators.fields.is_empty(),
            "endings by {:?} are not converted yet",
            indicators.fields
        );
        record.endings_read += indicators.suffixes.len();
        let (letters, others): (Vec<_>, Vec<_>) = indicators
            .suffixes
            .iter()
            .partition(|(_, suffix)| suffix.contains(char::is_alphabetic));
        without_letters += others.len();
        record.endings_written += letters.len();
        endings.extend(self::endings(&letters));
    }
    record.drop(DropReason::NoLetters, without_letters);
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
            ("name", Scalar::Text(name)) => rule.words.push(name.clone()),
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
            let word = word.trim();
            ensure!(!word.is_empty(), "nothing joins it to what is added");
            rule.left_words.push(word.to_owned());
        }
        Some(_) => leave_out("left_separator"),
        None => {}
    }
    Ok(rule)
}

/// One item for each suffix, in the order of the file.
fn endings(suffixes: &[&(String, String)]) -> Vec<Ending> {
    let mut out: Vec<Ending> = Vec::new();
    for (digits, suffix) in suffixes {
        let index = out.iter().position(|e| e.write.as_ref() == Some(suffix));
        let index = index.unwrap_or_else(|| {
            out.push(Ending {
                write: Some(suffix.clone()),
                ..Ending::default()
            });
            out.len() - 1
        });
        let ending = &mut out[index];
        ending.number_ends_with.push(digits.clone());
        // libpostal takes the suffix of the longest digits that fit.
        let longer = suffixes.iter().filter(|(other, other_suffix)| {
            other.len() > digits.len() && other.ends_with(digits.as_str()) && other_suffix != suffix
        });
        ending.except.extend(longer.map(|(other, _)| other.clone()));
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
