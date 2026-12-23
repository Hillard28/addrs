//! Reads one dictionary file and checks what can be checked within it: its
//! fields (L3 to L8), text (T1 to T6) and entries (E1 to E3).
//!
//! The file is read from the TOML tree instead of through serde, which stops
//! at the first unknown field and can't say which entry it is in.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Range;

use addrs_core::normalize;
use addrs_core::normalize::is_ignored;
use icu_normalizer::ComposingNormalizerBorrowed;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::ALL;
use crate::category::Category;
use crate::dictionary::{DictionaryFile, Entry, Meta, Reference, Source, Upstream};
use crate::layout::Found;
use crate::problem::{EntryName, Problem, Rule};

const BYTE_ORDER_MARK: char = '\u{feff}';

/// The allowed `sources`, each with its `license`.
pub(crate) const LICENSES: &[(&[Source], &str)] = &[
    (&[Source::Libpostal], "MIT"),
    (&[Source::Addrs], "MIT OR Apache-2.0"),
    (&[Source::Libpostal, Source::Addrs], "MIT"),
];

/// A file as far as it could be read. If nothing was reported for it, `file`
/// is complete and passed every check of this module.
pub(crate) struct Draft {
    pub file: DictionaryFile,
    /// One for each of `file.entries`.
    details: Vec<DraftEntry>,
    /// The file's libpostal commit and its line, if it has a valid one.
    pub commit: Option<(usize, String)>,
    /// Whether every entry was read. Problems that leave the entries as they
    /// are, such as a wrong license, don't count.
    pub complete: bool,
}

impl Draft {
    pub fn entries(&self) -> impl Iterator<Item = (&Entry, &DraftEntry)> {
        self.file.entries.iter().zip(&self.details)
    }
}

/// What the ambiguity check needs to know about an entry.
pub(crate) struct DraftEntry {
    pub line: usize,
    pub canonical_form: String,
    /// The match forms of the entry's phrases.
    pub forms: BTreeSet<String>,
    /// The entry's `ambiguous_with`, with the line of each.
    pub references: Vec<(usize, Reference)>,
}

pub(crate) fn read(found: Found, bytes: &[u8], problems: &mut Vec<Problem>) -> Draft {
    let mut reader = Reader {
        path: &found.path,
        directory: &found.directory,
        category: found.category,
        line_starts: std::iter::once(0)
            .chain(
                bytes
                    .iter()
                    .enumerate()
                    .filter_map(|(at, &b)| (b == b'\n').then_some(at + 1)),
            )
            .collect(),
        place: Place::File,
        parent: "",
        commit: None,
        complete: true,
        problems,
    };
    let mut meta = Meta::default();
    let mut entries = Vec::new();
    let mut details = Vec::new();
    let mut stored = String::new();
    match std::str::from_utf8(bytes) {
        Ok(text) => {
            (meta, entries, details) = reader.file(text);
            text.clone_into(&mut stored);
        }
        Err(err) => {
            let at = err.valid_up_to();
            reader.incomplete(at..at, Rule::L3, "not valid UTF-8".to_owned());
        }
    }
    let (commit, complete) = (reader.commit, reader.complete);
    Draft {
        file: DictionaryFile {
            path: found.path,
            directory: found.directory,
            category: found.category,
            meta,
            text: stored,
            entries,
        },
        details,
        commit,
        complete,
    }
}

/// Where in the file the reader is.
enum Place {
    File,
    Meta,
    Entry(EntryName),
}

struct Reader<'a> {
    path: &'a str,
    directory: &'a str,
    category: Category,
    /// The byte offset each line starts at.
    line_starts: Vec<usize>,
    place: Place,
    /// What messages put before a field's name.
    parent: &'static str,
    commit: Option<(usize, String)>,
    complete: bool,
    problems: &'a mut Vec<Problem>,
}

type Value<'i> = Spanned<DeValue<'i>>;

/// A string in the file and where it is.
#[derive(Clone)]
struct Text<'t> {
    value: &'t str,
    span: Range<usize>,
}

impl Reader<'_> {
    fn line(&self, at: usize) -> usize {
        self.line_starts.partition_point(|&start| start <= at)
    }

    fn report(&mut self, span: Range<usize>, rule: Rule, message: String) {
        let entry = match &self.place {
            Place::Entry(name) => Some(name.clone()),
            Place::File | Place::Meta => None,
        };
        self.problems.push(Problem {
            file: self.path.to_owned(),
            line: Some(self.line(span.start)),
            rule,
            entry,
            message,
        });
    }

    /// Reports a problem that leaves the file's entries not fully known.
    fn incomplete(&mut self, span: Range<usize>, rule: Rule, message: String) {
        self.complete = false;
        self.report(span, rule, message);
    }

    /// Reports a wrong field or type.
    fn field(&mut self, span: Range<usize>, message: String) {
        match self.place {
            Place::Meta => self.report(span, Rule::L4, message),
            Place::File | Place::Entry(_) => self.incomplete(span, Rule::L4, message),
        }
    }

    fn file(&mut self, text: &str) -> (Meta, Vec<Entry>, Vec<DraftEntry>) {
        let mut meta = Meta::default();
        let mut entries = Vec::new();
        let mut details = Vec::new();

        // Removing the mark moves every offset by its three bytes, but no
        // line: it has no line break.
        let text = match text.strip_prefix(BYTE_ORDER_MARK) {
            Some(rest) => {
                self.report(0..0, Rule::L3, "starts with a byte order mark".to_owned());
                self.line_starts
                    .iter_mut()
                    .for_each(|start| *start = start.saturating_sub(BYTE_ORDER_MARK.len_utf8()));
                rest
            }
            None => text,
        };
        let table = match DeTable::parse(text) {
            Ok(table) => table,
            Err(err) => {
                let message = format!("not valid TOML: {}", err.message());
                self.incomplete(err.span().unwrap_or(0..0), Rule::L3, message);
                return (meta, entries, details);
            }
        };
        let table = table.get_ref();
        self.known_keys(table, &["meta", "entry"]);

        self.place = Place::Meta;
        match table.get("meta") {
            None => self.field(0..0, "`[meta]` is missing".to_owned()),
            Some(value) => {
                if let Some(table) = self.table("meta", value) {
                    meta = self.meta(table, value.span());
                }
            }
        }

        self.place = Place::File;
        let items = match table.get("entry") {
            None => None,
            Some(value) => match value.get_ref().as_array() {
                Some(items) => Some(items),
                None => {
                    self.wrong_type("entry", "an array of tables (`[[entry]]`)", value);
                    return (meta, entries, details);
                }
            },
        };
        let items = items.map_or(&[][..], |items| items);
        if items.is_empty() {
            self.report(0..0, Rule::L8, "the file has no `[[entry]]`".to_owned());
        }
        for (index, value) in items.iter().enumerate() {
            self.place = Place::Entry(EntryName::Position(index + 1));
            let Some(table) = self.table("entry", value) else {
                continue;
            };
            let canonical = table.get("canonical").and_then(|v| v.get_ref().as_str());
            if let Some(canonical) = canonical.filter(|c| !c.is_empty()) {
                self.place = Place::Entry(EntryName::Canonical(canonical.to_owned()));
            }
            if let Some((entry, detail)) = self.entry(table, value.span()) {
                entries.push(entry);
                details.push(detail);
            }
        }
        self.unique_canonicals(&entries, &details);
        (meta, entries, details)
    }

    fn meta(&mut self, table: &DeTable<'_>, span: Range<usize>) -> Meta {
        self.known_keys(
            table,
            &[
                "language",
                "category",
                "sources",
                "license",
                "upstream_commit",
                "upstream_files",
            ],
        );
        let language = self.required(table, "language", &span);
        let category = self.required(table, "category", &span);
        for (field, text, expected) in [
            ("language", language, self.directory),
            ("category", category, self.category.as_str()),
        ] {
            if let Some(text) = text.filter(|text| text.value != expected) {
                let message = format!(
                    "`{field}` is {:?}, but the file's path says {expected:?}",
                    text.value
                );
                self.report(text.span, Rule::L5, message);
            }
        }

        let sources = match table.get("sources") {
            // With an item missing, the list would look wrong for L6 too.
            Some(value) => self
                .strings("sources", value)
                .filter(|texts| is_whole(value, texts)),
            None => {
                self.missing("sources", &span);
                None
            }
        };
        let license = self.required(table, "license", &span);
        let commit = self.optional(table, "upstream_commit");
        let files = match table.get("upstream_files") {
            // With an item missing, the others would be in the wrong place.
            Some(value) => self
                .optional_strings("upstream_files", value)
                .filter(|texts| is_whole(value, texts)),
            None => None,
        };
        let mut meta = Meta::default();
        let Some(sources) = sources else {
            return meta;
        };
        if let Some(license) = license {
            meta.license = license.value.to_owned();
            match allowed_sources(&sources) {
                None => {
                    let names: Vec<_> = sources.iter().map(|source| source.value).collect();
                    let message = format!("`sources` {names:?} is not one of the allowed lists");
                    let at = table.get("sources").map_or(span.clone(), Spanned::span);
                    self.report(at, Rule::L6, message);
                }
                Some((_, expected)) if expected != license.value => {
                    let message = format!(
                        "`license` is {:?}, but for these `sources` it must be {expected:?}",
                        license.value
                    );
                    self.report(license.span, Rule::L6, message);
                }
                Some((sources, _)) => meta.sources = sources.to_vec(),
            }
        }
        let from_libpostal = sources
            .iter()
            .any(|source| source.value == Source::Libpostal.as_str());
        for field in ["upstream_commit", "upstream_files"] {
            let message = match (table.get(field), from_libpostal) {
                (None, true) => format!("`{field}` is missing, but `sources` has \"libpostal\""),
                (Some(_), false) => {
                    format!("`{field}` is given, but `sources` does not have \"libpostal\"")
                }
                _ => continue,
            };
            let at = table.get(field).map_or(span.clone(), Spanned::span);
            self.report(at, Rule::L7, message);
        }
        if let Some(commit) = &commit {
            if !is_commit(commit.value) {
                let message = format!(
                    "`upstream_commit` {:?} is not 40 lowercase hexadecimal characters",
                    commit.value
                );
                self.report(commit.span.clone(), Rule::L7, message);
            } else if from_libpostal {
                self.commit = Some((self.line(commit.span.start), commit.value.to_owned()));
            }
        }
        for (index, file) in files.iter().flatten().enumerate() {
            let name = match index {
                0 => self.category.as_str(),
                1 => "ambiguous_expansions",
                _ => {
                    let message = format!(
                        "`upstream_files` has {:?}, but at most two files are allowed",
                        file.value
                    );
                    self.report(file.span.clone(), Rule::L7, message);
                    continue;
                }
            };
            let expected = format!("resources/dictionaries/{}/{name}.txt", self.directory);
            if file.value != expected {
                let message = format!(
                    "`upstream_files` value {} is {:?}, but must be {expected:?}",
                    index + 1,
                    file.value
                );
                self.report(file.span.clone(), Rule::L7, message);
            }
        }
        if let (Some(commit), Some(files)) = (commit, files) {
            meta.upstream = Some(Upstream {
                commit: commit.value.to_owned(),
                files: to_strings(&files),
            });
        }
        meta
    }

    /// Reads an entry. `None` if it has no canonical form, or an empty one.
    fn entry(&mut self, table: &DeTable<'_>, span: Range<usize>) -> Option<(Entry, DraftEntry)> {
        let before = self.problems.len();
        self.known_keys(
            table,
            &["canonical", "variants", "also_literal", "ambiguous_with"],
        );
        let canonical = self.required(table, "canonical", &span);
        let mut lists = ["variants", "also_literal"].map(|field| {
            let value = table.get(field)?;
            self.optional_strings(field, value)
        });
        let [variants, also_literal] = &mut lists;
        let variants = variants.take().unwrap_or_default();
        let also_literal = also_literal.take().unwrap_or_default();
        let references = self.references(table);
        let has_all_fields = self.problems[before..].iter().all(|p| p.rule != Rule::L4);

        for (field, texts) in [
            ("canonical", canonical.as_slice()),
            ("variants", &variants),
            ("also_literal", &also_literal),
        ] {
            for text in texts {
                self.text(field, text);
            }
        }

        let canonical = canonical?;
        if canonical.value.is_empty() {
            self.complete = false;
            return None;
        }
        let mut phrases = HashSet::from([canonical.value]);
        for variant in &variants {
            if !phrases.insert(variant.value) {
                let message = format!("the phrase {:?} is given twice", variant.value);
                self.report(variant.span.clone(), Rule::E1, message);
            }
        }
        let mut literals = HashSet::new();
        for literal in &also_literal {
            let problem = if !phrases.contains(literal.value) {
                // The phrase may be in a field that could not be read.
                if !has_all_fields {
                    continue;
                }
                "which is not a phrase of the entry"
            } else if !literals.insert(literal.value) {
                "more than once"
            } else {
                continue;
            };
            let message = format!("`also_literal` has {:?} {problem}", literal.value);
            self.report(literal.span.clone(), Rule::E3, message);
        }

        let detail = DraftEntry {
            line: self.line(span.start),
            canonical_form: match_form(canonical.value),
            forms: phrases
                .into_iter()
                .filter(|phrase| !phrase.trim().is_empty())
                .map(match_form)
                .collect(),
            references,
        };
        let entry = Entry {
            canonical: canonical.value.to_owned(),
            variants: to_strings(&variants),
            also_literal: to_strings(&also_literal),
            ambiguous_with: detail.references.iter().map(|(_, r)| r.clone()).collect(),
        };
        Some((entry, detail))
    }

    /// Reads `ambiguous_with`, leaving out references that can't be right.
    fn references(&mut self, table: &DeTable<'_>) -> Vec<(usize, Reference)> {
        const FIELD: &str = "ambiguous_with";
        let Some(value) = table.get(FIELD) else {
            return Vec::new();
        };
        let Some(items) = value.get_ref().as_array() else {
            self.wrong_type(FIELD, "an array of tables", value);
            return Vec::new();
        };
        if items.is_empty() {
            self.empty_array(FIELD, value);
        }
        let mut references = Vec::new();
        for item in items {
            if let Some(table) = self.table("ambiguous_with[]", item) {
                self.parent = "ambiguous_with.";
                let reference = self.reference(table, item.span());
                self.parent = "";
                references.extend(reference.map(|r| (self.line(item.span().start), r)));
            }
        }
        references
    }

    fn reference(&mut self, table: &DeTable<'_>, span: Range<usize>) -> Option<Reference> {
        self.known_keys(table, &["category", "canonical", "language"]);
        let category = self.required(table, "category", &span);
        let canonical = self.required(table, "canonical", &span);
        let language = self.optional(table, "language");
        if let Some(canonical) = &canonical {
            self.text("ambiguous_with.canonical", canonical);
        }
        if let Some(language) = &language {
            if language.value != ALL {
                let message = format!(
                    "`ambiguous_with.language` is {:?}, but only {ALL:?} is allowed",
                    language.value
                );
                self.field(language.span.clone(), message);
                return None;
            }
            if self.directory == ALL {
                let message = "`ambiguous_with.language` is not used in files of all/".to_owned();
                self.report(language.span.clone(), Rule::A2, message);
                return None;
            }
        }
        let (category, canonical) = (category?, canonical?);
        match category.value.parse() {
            Ok(category) => Some(Reference {
                in_all: language.is_some(),
                category,
                canonical: canonical.value.to_owned(),
            }),
            Err(err) => {
                let message = format!("names {:?} in an {err}", canonical.value);
                self.report(category.span, Rule::A3, message);
                None
            }
        }
    }

    /// The text rules, T1 to T6.
    fn text(&mut self, field: &str, text: &Text<'_>) {
        let value = text.value;
        let mut report = |rule, message: String| {
            self.report(text.span.clone(), rule, format!("`{field}` {message}"));
        };
        if value.is_empty() {
            report(Rule::T1, "has an empty string".to_owned());
            return;
        }
        // `char::is_whitespace` is White_Space.
        if value.starts_with(char::is_whitespace) || value.ends_with(char::is_whitespace) {
            report(
                Rule::T2,
                format!("{value:?} starts or ends with whitespace"),
            );
        } else if value.contains("  ") || value.contains(|c: char| c.is_whitespace() && c != ' ') {
            let message = format!("{value:?} has whitespace other than one space between words");
            report(Rule::T2, message);
        }
        // `char::is_control` is Cc. A tab or line break is both a control
        // character and whitespace; T2 has reported it.
        if value.contains(|c: char| c.is_control() && !c.is_whitespace()) {
            report(Rule::T3, format!("{value:?} has a control character"));
        }
        if let Some(c) = value.chars().find(|&c| is_ignored(c)) {
            let message = format!(
                "{value:?} has an invisible character (U+{:04X})",
                u32::from(c)
            );
            report(Rule::T4, message);
        }
        let nfc = ComposingNormalizerBorrowed::new_nfc().normalize(value);
        if nfc != value {
            // The two look the same, so show their code points.
            let message = format!(
                "\"{}\" is not in NFC, which is \"{}\"",
                escape(value),
                escape(&nfc)
            );
            report(Rule::T5, message);
        }
        let lowercase = value.to_lowercase();
        if lowercase != value {
            let message = format!("{value:?} is not lowercase, which is {lowercase:?}");
            report(Rule::T6, message);
        }
    }

    /// E2: canonical forms are unique within a file, by match form.
    fn unique_canonicals(&mut self, entries: &[Entry], details: &[DraftEntry]) {
        let mut seen: HashMap<&str, (&Entry, usize)> = HashMap::new();
        for (entry, detail) in entries.iter().zip(details) {
            if let Some((first, line)) = seen.get(detail.canonical_form.as_str()) {
                self.problems.push(Problem {
                    file: self.path.to_owned(),
                    line: Some(detail.line),
                    rule: Rule::E2,
                    entry: Some(EntryName::Canonical(entry.canonical.clone())),
                    message: format!(
                        "has the same canonical form as entry {:?} on line {line} (both match {:?})",
                        first.canonical, detail.canonical_form
                    ),
                });
            } else {
                seen.insert(&detail.canonical_form, (entry, detail.line));
            }
        }
    }

    fn known_keys(&mut self, table: &DeTable<'_>, known: &[&str]) {
        for key in table.keys() {
            if !known.contains(&key.get_ref().as_ref()) {
                self.field(
                    key.span(),
                    format!("unknown field `{}{}`", self.parent, key.get_ref()),
                );
            }
        }
    }

    fn missing(&mut self, field: &str, parent: &Range<usize>) {
        self.field(
            parent.clone(),
            format!("`{}{field}` is missing", self.parent),
        );
    }

    fn wrong_type(&mut self, field: &str, expected: &str, value: &Value<'_>) {
        let found = value.get_ref().type_str();
        self.field(
            value.span(),
            format!("`{}{field}` must be {expected}, not {found}", self.parent),
        );
    }

    fn empty_array(&mut self, field: &str, value: &Value<'_>) {
        let message = format!("`{field}` is empty; leave it out instead");
        self.report(value.span(), Rule::L8, message);
    }

    fn table<'t, 'i>(&mut self, field: &str, value: &'t Value<'i>) -> Option<&'t DeTable<'i>> {
        let table = value.get_ref().as_table();
        if table.is_none() {
            self.wrong_type(field, "a table", value);
        }
        table
    }

    fn string<'t>(&mut self, field: &str, value: &'t Value<'_>) -> Option<Text<'t>> {
        let Some(text) = value.get_ref().as_str() else {
            self.wrong_type(field, "a string", value);
            return None;
        };
        Some(Text {
            value: text,
            span: value.span(),
        })
    }

    fn optional<'t>(&mut self, table: &'t DeTable<'_>, field: &str) -> Option<Text<'t>> {
        self.string(field, table.get(field)?)
    }

    fn required<'t>(
        &mut self,
        table: &'t DeTable<'_>,
        field: &str,
        parent: &Range<usize>,
    ) -> Option<Text<'t>> {
        if !table.contains_key(field) {
            self.missing(field, parent);
        }
        self.optional(table, field)
    }

    /// The strings of an array, without the items that are not strings.
    fn strings<'t>(&mut self, field: &str, value: &'t Value<'_>) -> Option<Vec<Text<'t>>> {
        let Some(items) = value.get_ref().as_array() else {
            self.wrong_type(field, "an array of strings", value);
            return None;
        };
        let field = format!("{field}[]");
        let texts = items.iter().filter_map(|item| self.string(&field, item));
        Some(texts.collect())
    }

    /// Like [`strings`](Self::strings), for an array that is left out
    /// instead of written empty.
    fn optional_strings<'t>(&mut self, field: &str, value: &'t Value<'_>) -> Option<Vec<Text<'t>>> {
        if value
            .get_ref()
            .as_array()
            .is_some_and(|items| items.is_empty())
        {
            self.empty_array(field, value);
        }
        self.strings(field, value)
    }
}

/// The row of [`LICENSES`] for a list of sources.
fn allowed_sources(sources: &[Text<'_>]) -> Option<(&'static [Source], &'static str)> {
    let names = || sources.iter().map(|source| source.value);
    LICENSES
        .iter()
        .find(|(row, _)| row.iter().map(|source| source.as_str()).eq(names()))
        .copied()
}

/// Whether every item of an array is in `texts`, the strings read from it.
fn is_whole(array: &Value<'_>, texts: &[Text<'_>]) -> bool {
    let items = array.get_ref().as_array();
    items.is_some_and(|items| items.len() == texts.len())
}

pub(crate) fn is_commit(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub(crate) fn match_form(phrase: &str) -> String {
    normalize(phrase).text().to_owned()
}

/// Writes every character outside ASCII as its code point.
fn escape(text: &str) -> String {
    text.chars().flat_map(char::escape_default).collect()
}

fn to_strings(texts: &[Text<'_>]) -> Vec<String> {
    texts.iter().map(|text| text.value.to_owned()).collect()
}
