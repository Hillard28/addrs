//! Reads libpostal's number rules, `resources/numex/<lang>.yaml`.
//!
//! The files use one small, regular subset of YAML. This reads exactly that,
//! and refuses everything else.

use anyhow::{Context as _, bail, ensure};

/// Where the rules are in the libpostal repository.
pub const UPSTREAM_DIR: &str = "resources/numex";

/// The value of a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scalar {
    Text(String),
    Integer(u64),
    Bool(bool),
}

pub type Fields = Vec<(String, Scalar)>;

/// One libpostal file.
#[derive(Debug, Default)]
pub struct SourceFile {
    /// Such as `whole_words_only`.
    pub settings: Fields,
    pub rules: Vec<Fields>,
    pub indicators: Vec<Indicators>,
    pub stopwords: Vec<String>,
}

/// An item of `ordinal_indicators`.
#[derive(Debug, Default)]
pub struct Indicators {
    /// Such as `gender`.
    pub fields: Fields,
    /// The digits that a number ends with, and a suffix it has then.
    pub suffixes: Vec<(String, String)>,
}

/// What the lines are part of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Settings,
    Rules,
    Indicators,
    Suffixes,
    Stopwords,
}

impl SourceFile {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let mut file = Self::default();
        let mut section = Section::Settings;
        let mut digits = String::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim_end();
            if line.is_empty() || (index == 0 && line == "---") {
                continue;
            }
            file.line(line, &mut section, &mut digits)
                .with_context(|| format!("line {}: {line:?}", index + 1))?;
        }
        ensure!(!file.rules.is_empty(), "there are no rules");
        Ok(file)
    }

    fn line(
        &mut self,
        line: &str,
        section: &mut Section,
        digits: &mut String,
    ) -> anyhow::Result<()> {
        let text = line.trim_start();
        match (line.len() - text.len(), *section, text) {
            (2, _, "rules:") => *section = Section::Rules,
            (2, _, "ordinal_indicators:") => *section = Section::Indicators,
            (2, _, "stopwords:") => *section = Section::Stopwords,
            (2, _, _) => {
                self.settings.push(field(text)?);
                *section = Section::Settings;
            }
            (4, Section::Rules, "-") => self.rules.push(Fields::new()),
            (4, Section::Indicators | Section::Suffixes, "-") => {
                self.indicators.push(Indicators::default());
                *section = Section::Indicators;
            }
            (4, Section::Stopwords, _) => self.stopwords.push(item(text)?),
            (6, Section::Rules, _) => {
                let rule = self.rules.last_mut().context("a field of no rule")?;
                rule.push(field(text)?);
            }
            (6, Section::Indicators, "suffixes:") => {
                ensure!(!self.indicators.is_empty(), "suffixes of nothing");
                *section = Section::Suffixes;
                digits.clear();
            }
            (6, Section::Indicators | Section::Suffixes, _) => {
                let last = self.indicators.last_mut().context("a field of nothing")?;
                last.fields.push(field(text)?);
                *section = Section::Indicators;
            }
            (8, Section::Suffixes, _) => {
                let key = text.strip_suffix(':').context("no key")?;
                let key = quoted(key)?;
                ensure!(
                    !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()),
                    "not digits"
                );
                *digits = key;
            }
            (10, Section::Suffixes, _) => {
                ensure!(!digits.is_empty(), "a suffix of no number");
                let last = self.indicators.last_mut().context("a suffix of nothing")?;
                last.suffixes.push((digits.clone(), item(text)?));
            }
            _ => bail!("not a form these files are known to use"),
        }
        Ok(())
    }
}

fn field(text: &str) -> anyhow::Result<(String, Scalar)> {
    let (name, value) = text.split_once(": ").context("not a field")?;
    ensure!(
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
        "not the name of a field"
    );
    let value = match value.trim() {
        "true" => Scalar::Bool(true),
        "false" => Scalar::Bool(false),
        value if value.starts_with('"') => Scalar::Text(quoted(value)?),
        value => Scalar::Integer(value.parse().context("not a value")?),
    };
    Ok((name.to_owned(), value))
}

fn item(text: &str) -> anyhow::Result<String> {
    quoted(text.strip_prefix("- ").context("not an item of a list")?)
}

fn quoted(text: &str) -> anyhow::Result<String> {
    let text = text
        .trim()
        .strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'))
        .context("not a quoted string")?;
    ensure!(!text.contains(['"', '\\']), "an escape in a string");
    Ok(text.to_owned())
}
