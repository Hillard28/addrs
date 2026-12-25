//! Compiles a table from TOML (`tables/README.md`) to the bytes that
//! `Table::open` reads. `build.rs` includes this file by path, so it uses
//! nothing else of the crate.
//!
//! The bytes, with every integer a little-endian `u32`, and every text and
//! list with its length in front:
//!
//! 1. the form: 0 for NFC, 1 for NFD, plus 2 if halfwidth kana are widened, plus
//!    4 if what the keys become is spaced
//! 2. the source, and the license
//! 3. the classes: a list of lists of characters, each in order
//! 4. all outputs in one text
//! 5. the rules: whether marks are skipped (0 or 1), the list of tests of the
//!    character before, that of the character after, and where the output
//!    starts and how long it is, in bytes
//! 6. the lists of rules, by index, in the order they are tried
//! 7. an FST from each key to its list of rules
//!
//! A test is the index of a class or [`EDGE`], plus [`NEGATED`] if the
//! character must not be in the class.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use toml::{Table as Toml, Value};

/// In a test: the edge of a word instead of a class.
pub const EDGE: u32 = 0x7FFF_FFFF;
/// In a test: the bit that turns it around.
pub const NEGATED: u32 = 0x8000_0000;

/// The most characters a key can have.
const MAX_KEY_CHARS: usize = 16;

/// Everything wrong with a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    pub problems: Vec<String>,
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.problems.join("\n"))
    }
}

impl std::error::Error for CompileError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Rule {
    before: Vec<u32>,
    after: Vec<u32>,
    skip_marks: bool,
    to: String,
}

struct Reader {
    is_nfd: bool,
    widens_kana: bool,
    is_spaced: bool,
    /// By name, in the order of their index.
    classes: BTreeMap<String, Vec<char>>,
    used: Vec<bool>,
    /// The rules of each key, in the order they are tried.
    keys: BTreeMap<String, Vec<Rule>>,
    problems: Vec<String>,
}

/// Compiles the text of a table.
pub fn compile(text: &str) -> Result<Vec<u8>, CompileError> {
    let toml: Toml = text
        .parse()
        .map_err(|error: toml::de::Error| CompileError {
            problems: vec![error.to_string()],
        })?;
    let mut reader = Reader {
        is_nfd: false,
        widens_kana: false,
        is_spaced: false,
        classes: BTreeMap::new(),
        used: Vec::new(),
        keys: BTreeMap::new(),
        problems: Vec::new(),
    };
    let known = [
        "source",
        "license",
        "form",
        "widen_halfwidth_kana",
        "spaced",
        "classes",
        "readings",
        "letters",
        "rules",
    ];
    reader.refuse_unknown(&toml, &known, "the table");
    let source = reader.text(&toml, "source");
    let license = reader.text(&toml, "license");
    match reader.text(&toml, "form").as_str() {
        "nfc" => {}
        "nfd" => reader.is_nfd = true,
        // Missing: already a problem.
        "" => {}
        other => reader.problem(format!("form is {other:?}, not \"nfc\" or \"nfd\"")),
    }
    reader.widens_kana = reader.flag(&toml, "widen_halfwidth_kana");
    reader.is_spaced = reader.flag(&toml, "spaced");
    reader.read_classes(&toml);
    reader.read_rules(&toml);
    // After the rules: a letter is what is left if none of its rules holds.
    match toml.get("letters") {
        Some(Value::Table(letters)) => reader.read_letters(letters, &[], &[], false),
        Some(_) => reader.problem("letters is not a table".to_owned()),
        None => {}
    }
    match toml.get("readings") {
        Some(Value::Table(readings)) => reader.read_readings(readings),
        Some(_) => reader.problem("readings is not a table".to_owned()),
        None => {}
    }
    reader.check();
    if !reader.problems.is_empty() {
        return Err(CompileError {
            problems: reader.problems,
        });
    }
    reader
        .write(&source, &license)
        .map_err(|error| CompileError {
            problems: vec![error.to_string()],
        })
}

impl Reader {
    fn problem(&mut self, problem: String) {
        self.problems.push(problem);
    }

    fn refuse_unknown(&mut self, toml: &Toml, known: &[&str], place: &str) {
        for name in toml.keys().filter(|name| !known.contains(&name.as_str())) {
            self.problem(format!("{place} has an unknown field {name:?}"));
        }
    }

    /// A text that must be there. Empty if it is not.
    fn text(&mut self, toml: &Toml, field: &str) -> String {
        match toml.get(field).and_then(Value::as_str) {
            Some(text) if !text.trim().is_empty() => text.to_owned(),
            _ => {
                self.problem(format!("{field} is missing, empty or not a text"));
                String::new()
            }
        }
    }

    /// `false` if it is not there.
    fn flag(&mut self, toml: &Toml, field: &str) -> bool {
        match toml.get(field) {
            None => false,
            Some(Value::Boolean(flag)) => *flag,
            Some(_) => {
                self.problem(format!("{field} is not true or false"));
                false
            }
        }
    }

    fn is_normalized(&self, text: &str) -> bool {
        if self.is_nfd {
            DecomposingNormalizerBorrowed::new_nfd().is_normalized(text)
        } else {
            ComposingNormalizerBorrowed::new_nfc().is_normalized(text)
        }
    }

    fn form(&self) -> &'static str {
        if self.is_nfd { "NFD" } else { "NFC" }
    }

    fn read_classes(&mut self, toml: &Toml) {
        let classes = match toml.get("classes") {
            Some(Value::Table(classes)) => classes,
            Some(_) => return self.problem("classes is not a table".to_owned()),
            None => return,
        };
        for (name, value) in classes {
            let mut chars: Vec<char> = value.as_str().unwrap_or("").chars().collect();
            if chars.is_empty() {
                self.problem(format!("class {name:?} is empty or not a text"));
            }
            if matches!(name.as_str(), "start" | "end") || name.starts_with('!') {
                self.problem(format!("a class can't be named {name:?}"));
            }
            for &c in &chars {
                if !self.is_normalized(c.encode_utf8(&mut [0; 4])) {
                    let form = self.form();
                    self.problem(format!("class {name:?}: {c:?} is not in {form}"));
                }
                if self.widens_kana && is_halfwidth_kana(c) {
                    self.problem(format!(
                        "class {name:?}: {c:?} is halfwidth, so never there"
                    ));
                }
            }
            let count = chars.len();
            chars.sort_unstable();
            chars.dedup();
            if chars.len() != count {
                self.problem(format!("class {name:?} has a character twice"));
            }
            self.classes.insert(name.clone(), chars);
        }
        self.used = vec![false; self.classes.len()];
    }

    fn read_rules(&mut self, toml: &Toml) {
        let rules = match toml.get("rules") {
            Some(Value::Array(rules)) => rules,
            Some(_) => return self.problem("rules is not a list".to_owned()),
            None => return,
        };
        for (at, rule) in rules.iter().enumerate() {
            let place = format!("rules entry {}", at + 1);
            let Some(rule) = rule.as_table() else {
                self.problem(format!("{place} is not a table"));
                continue;
            };
            self.refuse_unknown(rule, &["before", "after", "skip_marks", "letters"], &place);
            let before = self.tests(rule, "before", "start", &place);
            let after = self.tests(rule, "after", "end", &place);
            if !rule.contains_key("before") && !rule.contains_key("after") {
                self.problem(format!(
                    "{place} has neither before nor after: put its letters in [letters]"
                ));
            }
            let skip_marks = match rule.get("skip_marks") {
                None => false,
                Some(Value::Boolean(skip)) => *skip,
                Some(_) => {
                    self.problem(format!("{place}: skip_marks is not true or false"));
                    false
                }
            };
            match rule.get("letters") {
                Some(Value::Table(letters)) if !letters.is_empty() => {
                    self.read_letters(letters, &before, &after, skip_marks);
                }
                _ => self.problem(format!("{place} has no letters")),
            }
        }
    }

    /// The tests in `field`: the name of a class, `edge`, either with `!`
    /// before it, or a list of these.
    fn tests(&mut self, rule: &Toml, field: &str, edge: &str, place: &str) -> Vec<u32> {
        let names: Vec<&Value> = match rule.get(field) {
            None => return Vec::new(),
            Some(Value::Array(names)) => names.iter().collect(),
            Some(name) => vec![name],
        };
        if names.is_empty() {
            self.problem(format!("{place}: {field} is empty"));
        }
        let mut tests = Vec::new();
        for name in names {
            let Some(name) = name.as_str() else {
                self.problem(format!("{place}: {field} holds something not a text"));
                continue;
            };
            let (class, negated) = match name.strip_prefix('!') {
                Some(class) => (class, NEGATED),
                None => (name, 0),
            };
            if class == edge {
                tests.push(EDGE | negated);
            } else if let Some(index) = self.classes.keys().position(|c| c == class) {
                if let Some(used) = self.used.get_mut(index) {
                    *used = true;
                }
                tests.push(to_u32(index) | negated);
            } else {
                self.problem(format!("{place}: {field} names an unknown class {class:?}"));
            }
        }
        tests
    }

    fn read_letters(&mut self, letters: &Toml, before: &[u32], after: &[u32], skip_marks: bool) {
        for (key, to) in letters {
            let Some(to) = to.as_str() else {
                self.problem(format!("key {key:?}: what it becomes is not a text"));
                continue;
            };
            if key.is_empty() || key.chars().count() > MAX_KEY_CHARS {
                self.problem(format!(
                    "key {key:?} does not have 1 to {MAX_KEY_CHARS} characters"
                ));
            }
            if !self.is_normalized(key) {
                let form = self.form();
                self.problem(format!("key {key:?} is not in {form}"));
            }
            if self.widens_kana && key.contains(is_halfwidth_kana) {
                self.problem(format!("key {key:?} has halfwidth kana, so never applies"));
            }
            let rule = Rule {
                before: before.to_vec(),
                after: after.to_vec(),
                skip_marks,
                to: to.to_owned(),
            };
            let rules = self.keys.entry(key.clone()).or_default();
            let is_same = |earlier: &Rule| {
                (&earlier.before, &earlier.after) == (&rule.before, &rule.after)
                    && earlier.skip_marks == rule.skip_marks
            };
            if rules.iter().any(is_same) {
                self.problems.push(format!(
                    "key {key:?} has a rule that never applies: an earlier one has the same \
                     conditions"
                ));
            } else {
                rules.push(rule);
            }
        }
    }

    /// The other way round than the letters: what several characters become,
    /// and then those characters. After the letters, which have none of them.
    fn read_readings(&mut self, readings: &Toml) {
        let mut seen = BTreeSet::new();
        for (to, chars) in readings {
            let chars = chars.as_str().unwrap_or("");
            if chars.is_empty() {
                self.problem(format!("reading {to:?} has no characters, or not a text"));
            }
            for c in chars.chars() {
                let key = c.to_string();
                if !seen.insert(c) {
                    self.problem(format!("{key:?} is in readings twice"));
                    continue;
                }
                if self.keys.get(&key).is_some_and(|rules| {
                    let mut rules = rules.iter();
                    rules.any(|rule| rule.before.is_empty() && rule.after.is_empty())
                }) {
                    self.problem(format!("{key:?} is in readings and in letters"));
                    continue;
                }
                let letters = Toml::from_iter([(key, Value::String(to.clone()))]);
                self.read_letters(&letters, &[], &[], false);
            }
        }
    }

    fn check(&mut self) {
        let unused = self.classes.keys().zip(&self.used);
        let unused: Vec<String> = unused
            .filter(|&(_, used)| !used)
            .map(|(name, _)| format!("class {name:?} is not used"))
            .collect();
        self.problems.extend(unused);
        if self.keys.is_empty() {
            self.problem("the table has no letters".to_owned());
        }
    }

    fn write(&self, source: &str, license: &str) -> Result<Vec<u8>, fst::Error> {
        let mut outputs = String::new();
        let mut output_at: BTreeMap<&str, usize> = BTreeMap::new();
        let mut rules: BTreeMap<&Rule, u32> = BTreeMap::new();
        let mut rule_bytes = Vec::new();
        let mut lists: BTreeMap<Vec<u32>, u32> = BTreeMap::new();
        let mut list_bytes = Vec::new();
        let mut keys = fst::MapBuilder::memory();
        for (key, key_rules) in &self.keys {
            let mut list = Vec::with_capacity(key_rules.len());
            for rule in key_rules {
                let next = to_u32(rules.len());
                list.push(*rules.entry(rule).or_insert_with(|| {
                    let at = *output_at.entry(&rule.to).or_insert_with(|| {
                        let at = outputs.len();
                        outputs.push_str(&rule.to);
                        at
                    });
                    put(&mut rule_bytes, u32::from(rule.skip_marks));
                    put_all(&mut rule_bytes, &rule.before);
                    put_all(&mut rule_bytes, &rule.after);
                    put(&mut rule_bytes, to_u32(at));
                    put(&mut rule_bytes, to_u32(rule.to.len()));
                    next
                }));
            }
            let next = to_u32(lists.len());
            let index = *lists.entry(list).or_insert_with_key(|list| {
                put_all(&mut list_bytes, list);
                next
            });
            keys.insert(key, u64::from(index))?;
        }

        let mut out = Vec::new();
        put(
            &mut out,
            u32::from(self.is_nfd)
                | u32::from(self.widens_kana) << 1
                | u32::from(self.is_spaced) << 2,
        );
        put_bytes(&mut out, source.as_bytes());
        put_bytes(&mut out, license.as_bytes());
        put(&mut out, to_u32(self.classes.len()));
        for chars in self.classes.values() {
            let chars: Vec<u32> = chars.iter().map(|&c| u32::from(c)).collect();
            put_all(&mut out, &chars);
        }
        put_bytes(&mut out, outputs.as_bytes());
        put(&mut out, to_u32(rules.len()));
        out.append(&mut rule_bytes);
        put(&mut out, to_u32(lists.len()));
        out.append(&mut list_bytes);
        put_bytes(&mut out, &keys.into_inner()?);
        Ok(out)
    }
}

/// The halfwidth kana, with their punctuation and voicing marks.
fn is_halfwidth_kana(c: char) -> bool {
    ('\u{FF61}'..='\u{FF9F}').contains(&c)
}

/// Every count here is far below the limit: a table is a small file.
fn to_u32(n: usize) -> u32 {
    u32::try_from(n).expect("a table is smaller than 4 GiB")
}

fn put(out: &mut Vec<u8>, n: u32) {
    out.extend(n.to_le_bytes());
}

fn put_all(out: &mut Vec<u8>, list: &[u32]) {
    put(out, to_u32(list.len()));
    list.iter().for_each(|&n| put(out, n));
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    put(out, to_u32(bytes.len()));
    out.extend(bytes);
}
