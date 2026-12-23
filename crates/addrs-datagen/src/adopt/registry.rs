//! The source registry, `configs/sources.toml` (docs/spec/manifest.md,
//! "Source registry"): each source's license and attribution.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use toml::value::Datetime;

use crate::relpath;

/// SPDX identifiers accepted in a `license` expression. Each one has been
/// checked against the SPDX License List (<https://spdx.org/licenses/>).
/// Add an identifier here only after checking it there; anything without
/// one is written as `LicenseRef-…`.
const KNOWN_SPDX: &[&str] = &[
    "Apache-2.0",
    "CC-BY-4.0",
    "CC0-1.0",
    "CDLA-Permissive-2.0",
    "DL-DE-BY-2.0",
    "DL-DE-ZERO-2.0",
    "etalab-2.0",
    "ODbL-1.0",
    "PDDL-1.0",
];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegistryFile {
    #[serde(default)]
    source: Vec<Entry>,
}

/// One source's entry.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub pipeline: String,
    pub product: String,
    pub name: String,
    pub homepage: String,
    pub license: Option<String>,
    pub per_record: Option<bool>,
    pub license_from: Option<String>,
    pub attribution: Option<String>,
    pub attribution_from: Option<String>,
    pub attribution_retrieved: Option<Datetime>,
    #[serde(default)]
    pub notice: Vec<Notice>,
}

/// A notice that applies to some files of a source.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Notice {
    pub files: Vec<String>,
    pub text: String,
    pub from: String,
    pub retrieved: Datetime,
}

/// The entry as copied into an adopted manifest's `[license]` table: the
/// whole entry minus `pipeline` and `product`, in the spec's key order.
#[derive(Debug, Serialize)]
pub struct LicenseRecord<'a> {
    pub name: &'a str,
    pub homepage: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_record: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license_from: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attribution: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attribution_from: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attribution_retrieved: Option<Datetime>,
    #[serde(skip_serializing_if = "<[Notice]>::is_empty")]
    pub notice: &'a [Notice],
}

impl Entry {
    pub fn record(&self) -> LicenseRecord<'_> {
        LicenseRecord {
            name: &self.name,
            homepage: &self.homepage,
            license: self.license.as_deref(),
            per_record: self.per_record,
            license_from: self.license_from.as_deref(),
            attribution: self.attribution.as_deref(),
            attribution_from: self.attribution_from.as_deref(),
            attribution_retrieved: self.attribution_retrieved,
            notice: &self.notice,
        }
    }
}

/// A loaded, checked registry.
#[derive(Debug)]
pub struct Registry {
    entries: Vec<Entry>,
}

/// Why the registry can't be used: every rule it breaks.
#[derive(Debug, thiserror::Error)]
#[error("{}:\n  {}", path, problems.join("\n  "))]
pub struct RegistryError {
    pub path: String,
    pub problems: Vec<String>,
}

impl Registry {
    /// Reads and checks a registry file.
    pub fn load(path: &Path) -> Result<Self, RegistryError> {
        let fail = |problems| RegistryError {
            path: path.display().to_string(),
            problems,
        };
        let text = std::fs::read_to_string(path).map_err(|err| fail(vec![err.to_string()]))?;
        Self::parse(&text).map_err(fail)
    }

    /// Parses and checks registry text.
    pub fn parse(text: &str) -> Result<Self, Vec<String>> {
        let file: RegistryFile = toml::from_str(text).map_err(|err| vec![err.to_string()])?;
        let mut problems = Vec::new();
        let mut seen = HashSet::new();
        for entry in &file.source {
            let key = format!("{}/{}", entry.pipeline, entry.product);
            if !seen.insert(key.clone()) {
                problems.push(format!("source {key}: listed more than once"));
            }
            problems.extend(
                check_entry(entry)
                    .into_iter()
                    .map(|p| format!("source {key}: {p}")),
            );
        }
        if problems.is_empty() {
            Ok(Self {
                entries: file.source,
            })
        } else {
            Err(problems)
        }
    }

    /// The entry for a `pipeline/product`, if any.
    pub fn find(&self, pipeline: &str, product: &str) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|e| e.pipeline == pipeline && e.product == product)
    }

    #[cfg(test)]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}

fn check_entry(entry: &Entry) -> Vec<String> {
    let mut problems = Vec::new();
    let mut not_blank = |field: &str, value: &str| {
        if value.trim().is_empty() {
            problems.push(format!("`{field}` is empty"));
        }
    };
    not_blank("pipeline", &entry.pipeline);
    not_blank("product", &entry.product);
    not_blank("name", &entry.name);
    not_blank("homepage", &entry.homepage);
    for (field, value) in [
        ("license_from", &entry.license_from),
        ("attribution", &entry.attribution),
        ("attribution_from", &entry.attribution_from),
    ] {
        if let Some(value) = value {
            not_blank(field, value);
        }
    }

    match (&entry.license, entry.per_record) {
        (Some(_), Some(_)) => {
            problems.push("has both `license` and `per_record`; give one".to_owned());
        }
        (None, None) => problems.push("needs `license` or `per_record = true`".to_owned()),
        (None, Some(false)) => {
            problems
                .push("`per_record` must be true, or left out in favour of `license`".to_owned());
        }
        (Some(license), None) => {
            if let Err(err) = check_license_expression(license) {
                problems.push(format!("`license` {license:?}: {err}"));
            }
            if entry.license_from.is_some() {
                problems.push("`license_from` goes only with `per_record`".to_owned());
            }
            if entry.attribution.is_none() {
                problems.push("`attribution` is required with `license`".to_owned());
            }
        }
        (None, Some(true)) => {
            if entry.license_from.is_none() {
                problems.push("`license_from` is required with `per_record`".to_owned());
            }
        }
    }

    if entry.attribution.is_some() {
        if entry.attribution_from.is_none() {
            problems.push("`attribution_from` is required with `attribution`".to_owned());
        }
        match &entry.attribution_retrieved {
            None => {
                problems.push("`attribution_retrieved` is required with `attribution`".to_owned())
            }
            Some(date) if !is_plain_date(date) => {
                problems.push("`attribution_retrieved` must be a date, like 2026-12-20".to_owned());
            }
            Some(_) => {}
        }
    } else if entry.attribution_from.is_some() || entry.attribution_retrieved.is_some() {
        problems.push(
            "`attribution_from` and `attribution_retrieved` go only with `attribution`".to_owned(),
        );
    }

    for (i, notice) in entry.notice.iter().enumerate() {
        let n = i + 1;
        if notice.files.is_empty() {
            problems.push(format!("notice {n}: `files` is empty"));
        }
        for file in &notice.files {
            if let Err(reason) = relpath::validate(file) {
                problems.push(format!("notice {n}: file {file:?} {reason}"));
            }
        }
        if notice.text.trim().is_empty() {
            problems.push(format!("notice {n}: `text` is empty"));
        }
        if notice.from.trim().is_empty() {
            problems.push(format!("notice {n}: `from` is empty"));
        }
        if !is_plain_date(&notice.retrieved) {
            problems.push(format!(
                "notice {n}: `retrieved` must be a date, like 2026-12-20"
            ));
        }
    }
    problems
}

fn is_plain_date(value: &Datetime) -> bool {
    value.date.is_some() && value.time.is_none() && value.offset.is_none()
}

/// Checks an SPDX license expression: identifiers joined by `AND` and `OR`,
/// with parentheses. Each identifier is in [`KNOWN_SPDX`] or is a
/// `LicenseRef-…`. `WITH` exceptions and `+` are not accepted.
pub fn check_license_expression(expression: &str) -> Result<(), String> {
    let tokens = tokenize(expression);
    if tokens.is_empty() {
        return Err("is empty".to_owned());
    }
    let mut pos = 0;
    parse_or(&tokens, &mut pos)?;
    match tokens.get(pos) {
        None => Ok(()),
        Some(token) => Err(format!("unexpected {token:?}")),
    }
}

fn tokenize(expression: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut start = None;
    for (i, c) in expression.char_indices() {
        if c.is_whitespace() || c == '(' || c == ')' {
            if let Some(s) = start.take() {
                tokens.push(&expression[s..i]);
            }
            if c == '(' || c == ')' {
                tokens.push(&expression[i..i + c.len_utf8()]);
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        tokens.push(&expression[s..]);
    }
    tokens
}

fn parse_or(tokens: &[&str], pos: &mut usize) -> Result<(), String> {
    parse_term(tokens, pos)?;
    while matches!(tokens.get(*pos), Some(&"AND" | &"OR")) {
        *pos += 1;
        parse_term(tokens, pos)?;
    }
    Ok(())
}

fn parse_term(tokens: &[&str], pos: &mut usize) -> Result<(), String> {
    match tokens.get(*pos).copied() {
        None => Err("ends where a license identifier was expected".to_owned()),
        Some("(") => {
            *pos += 1;
            parse_or(tokens, pos)?;
            if tokens.get(*pos) == Some(&")") {
                *pos += 1;
                Ok(())
            } else {
                Err("has an unclosed parenthesis".to_owned())
            }
        }
        Some("WITH") => Err("`WITH` exceptions are not supported".to_owned()),
        Some(id) => {
            *pos += 1;
            check_identifier(id)
        }
    }
}

fn check_identifier(id: &str) -> Result<(), String> {
    if KNOWN_SPDX.contains(&id) {
        return Ok(());
    }
    if let Some(rest) = id.strip_prefix("LicenseRef-")
        && !rest.is_empty()
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    {
        return Ok(());
    }
    Err(format!(
        "{id:?} is not a known SPDX identifier or a LicenseRef-… (known: {})",
        KNOWN_SPDX.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXED: &str = r#"
[[source]]
pipeline = "p"
product = "q"
name = "N"
homepage = "https://example.org/"
license = "CC-BY-4.0"
attribution = "Text."
attribution_from = "https://example.org/readme"
attribution_retrieved = 2026-12-20
"#;

    const PER_RECORD: &str = r#"
[[source]]
pipeline = "p"
product = "r"
name = "N"
homepage = "https://example.org/"
per_record = true
license_from = "each record"
"#;

    fn problems(text: &str) -> Vec<String> {
        Registry::parse(text).expect_err("should fail")
    }

    #[test]
    fn valid_entries() {
        let registry = Registry::parse(&format!("{FIXED}{PER_RECORD}")).expect("valid");
        assert_eq!(registry.entries().len(), 2);
        assert!(registry.find("p", "q").is_some());
        assert!(registry.find("p", "r").is_some());
        assert!(registry.find("p", "s").is_none());
    }

    #[test]
    fn license_xor_per_record() {
        let both = FIXED.replace(
            "license = \"CC-BY-4.0\"",
            "license = \"CC-BY-4.0\"\nper_record = true",
        );
        assert!(problems(&both)[0].contains("both"));

        let neither = PER_RECORD.replace("per_record = true\n", "");
        assert!(
            problems(&neither)
                .iter()
                .any(|p| p.contains("needs `license`"))
        );

        let false_ = PER_RECORD.replace("per_record = true", "per_record = false");
        assert!(problems(&false_).iter().any(|p| p.contains("must be true")));

        let no_from = PER_RECORD.replace("license_from = \"each record\"\n", "");
        assert!(
            problems(&no_from)
                .iter()
                .any(|p| p.contains("`license_from` is required"))
        );

        let from_with_license = format!("{FIXED}license_from = \"x\"\n");
        assert!(
            problems(&from_with_license)
                .iter()
                .any(|p| p.contains("only with `per_record`"))
        );
    }

    #[test]
    fn attribution_rules() {
        let no_attr = FIXED.replace("attribution = \"Text.\"\n", "");
        let p = problems(&no_attr);
        assert!(
            p.iter().any(|p| p.contains("`attribution` is required")),
            "{p:?}"
        );
        assert!(
            p.iter().any(|p| p.contains("go only with `attribution`")),
            "{p:?}"
        );

        let no_url = FIXED.replace("attribution_from = \"https://example.org/readme\"\n", "");
        assert!(
            problems(&no_url)
                .iter()
                .any(|p| p.contains("`attribution_from` is required"))
        );

        let datetime = FIXED.replace("2026-12-20", "2026-12-20T10:00:00Z");
        assert!(
            problems(&datetime)
                .iter()
                .any(|p| p.contains("must be a date"))
        );

        let blank = FIXED.replace("\"Text.\"", "\"  \"");
        assert!(
            problems(&blank)
                .iter()
                .any(|p| p.contains("`attribution` is empty"))
        );
    }

    #[test]
    fn notices() {
        let notice = r#"
[[source.notice]]
files = []
text = ""
from = "https://example.org/readme"
retrieved = 2026-12-20T00:00:00
"#;
        let p = problems(&format!("{FIXED}{notice}"));
        assert!(p.iter().any(|p| p.contains("`files` is empty")), "{p:?}");
        assert!(p.iter().any(|p| p.contains("`text` is empty")), "{p:?}");
        assert!(
            p.iter().any(|p| p.contains("`retrieved` must be a date")),
            "{p:?}"
        );

        let bad_path = notice
            .replace("files = []", "files = [\"../x\"]")
            .replace("text = \"\"", "text = \"t\"")
            .replace("T00:00:00", "");
        assert!(problems(&format!("{FIXED}{bad_path}"))[0].contains("../x"));
    }

    #[test]
    fn unknown_fields_and_duplicates() {
        let unknown = format!("{FIXED}licence = \"typo\"\n");
        assert!(problems(&unknown)[0].contains("licence"));

        let dup = format!("{FIXED}{FIXED}");
        assert!(problems(&dup).iter().any(|p| p.contains("more than once")));

        let top_level = format!("version = 1\n{FIXED}");
        assert!(problems(&top_level)[0].contains("version"));
    }

    #[test]
    fn license_expressions() {
        for ok in [
            "ODbL-1.0",
            "CDLA-Permissive-2.0 OR Apache-2.0",
            "(CC-BY-4.0 AND ODbL-1.0) OR LicenseRef-OGL-Canada-2.0",
            "LicenseRef-Public-Domain-US",
        ] {
            assert_eq!(check_license_expression(ok), Ok(()), "{ok}");
        }
        for bad in [
            "",
            "MIT-ish",
            "ODbL",
            "odbl-1.0",
            "LicenseRef-",
            "LicenseRef-a b",
            "CC-BY-4.0 AND",
            "(CC-BY-4.0",
            "CC-BY-4.0)",
            "Apache-2.0 WITH LLVM-exception",
            "CC-BY-4.0 ODbL-1.0",
        ] {
            assert!(check_license_expression(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn committed_registry_is_valid() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../configs/sources.toml");
        let registry = Registry::load(&path).expect("configs/sources.toml is valid");
        for (pipeline, product) in [
            ("openstreetmap", "planet"),
            ("overture", "addresses"),
            ("overture", "divisions"),
            ("overture", "places"),
            ("openaddresses", "global"),
            ("geonames", "gazetteer"),
            ("geonames", "postal_codes"),
        ] {
            assert!(
                registry.find(pipeline, product).is_some(),
                "no entry for {pipeline}/{product}"
            );
        }
    }
}
