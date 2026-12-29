//! libpostal's expand tests and addresses of our own (`testdata/expand/*.toml`),
//! with the repository's dictionaries.
//!
//! A case passes if the expected text is among the variants, exactly and in any
//! place, and the limit left none out. Other variants do not matter. A case that
//! does not pass has to be in `disagreements.toml`, and one that passes must not
//! be.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use addrs_expand::{Expander, Options};
use serde::Deserialize;
use serde::de::DeserializeOwned;

static EXPANDER: LazyLock<Expander<Vec<u8>>> =
    LazyLock::new(|| Expander::new(common::lookups("dictionaries")).expect("has `all`"));

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Libpostal {
    check: Vec<Check>,
    must_not_panic: Vec<Input>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    #[serde(rename = "test")]
    _test: String,
    input: String,
    languages: Vec<String>,
    expected: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    input: String,
    languages: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RootInputs {
    case: Vec<RootInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RootInput {
    input: String,
    languages: Vec<String>,
    expected: String,
    libpostal_expected: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Own {
    case: Vec<OwnCase>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnCase {
    languages: Vec<String>,
    inputs: [String; 2],
    expected: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Log {
    disagreement: Vec<Disagreement>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Disagreement {
    input: String,
    languages: Vec<String>,
    expected: Vec<String>,
    libpostal: Vec<String>,
    ours: Vec<String>,
    verdict: Verdict,
    issue: Option<u32>,
    reason: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Verdict {
    Ours,
    Libpostal,
    Pending,
}

/// An input and its languages.
type Key = (String, Vec<String>);

fn read<T: DeserializeOwned>(name: &str) -> T {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/expand");
    let text = std::fs::read_to_string(folder.join(name)).expect("reads");
    toml::from_str(&text).unwrap_or_else(|err| panic!("{name}: {err}"))
}

fn variants((input, languages): &Key) -> BTreeSet<String> {
    let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
    let options = Options {
        languages: &languages,
        ..Options::default()
    };
    let expansions = EXPANDER.expand(input, &options);
    assert!(!expansions.is_truncated(), "{input}");
    assert!(
        expansions.languages_without_dictionary().is_empty(),
        "{input}"
    );
    expansions.into_variants().into_iter().collect()
}

/// The expected texts of all files, by input. The number of cases in each file is
/// checked, so that none can go missing unnoticed.
fn expected_texts() -> BTreeMap<Key, BTreeSet<String>> {
    let libpostal: Libpostal = read("libpostal.toml");
    let root: RootInputs = read("root-inputs.toml");
    let own: Own = read("own.toml");
    assert_eq!(libpostal.check.len(), 15, "checks in libpostal.toml");
    assert_eq!(root.case.len(), 68, "inputs in root-inputs.toml");
    assert_eq!(own.case.len(), 40, "addresses in own.toml");

    let mut cases = Vec::new();
    for check in libpostal.check {
        cases.push((check.input, check.languages, check.expected));
    }
    for case in root.case {
        if let Some(expected) = case.libpostal_expected {
            cases.push((case.input.clone(), case.languages.clone(), expected));
        }
        cases.push((case.input, case.languages, case.expected));
    }
    for case in own.case {
        for input in case.inputs {
            cases.push((input, case.languages.clone(), case.expected.clone()));
        }
    }

    let count = cases.len();
    let mut texts: BTreeMap<Key, BTreeSet<String>> = BTreeMap::new();
    for (input, languages, expected) in cases {
        texts
            .entry((input, languages))
            .or_default()
            .insert(expected);
    }
    let distinct: usize = texts.values().map(BTreeSet::len).sum();
    assert_eq!(distinct, count, "a case is there twice");
    texts
}

#[test]
fn every_case_passes_or_is_a_known_disagreement() {
    let texts = expected_texts();
    let log: Log = read("disagreements.toml");
    let mut problems = Vec::new();

    let mut logged: BTreeMap<Key, BTreeSet<String>> = BTreeMap::new();
    for entry in log.disagreement {
        let input = entry.input.clone();
        let mut problem = |text: &str| problems.push(format!("{input}: {text}"));
        if entry.reason.trim().is_empty() {
            problem("the entry has no reason");
        }
        if entry.verdict != Verdict::Ours && entry.issue.is_none() {
            problem("the entry needs an issue");
        }
        if entry.expected.is_empty() || entry.libpostal.is_empty() {
            problem("the entry lacks the expected texts or libpostal's variants");
        }
        let key = (entry.input, entry.languages);
        let known = texts.get(&key);
        for text in &entry.expected {
            if !known.is_some_and(|known| known.contains(text)) {
                problem(&format!("no case expects {text:?} for {:?}", key.1));
            }
        }
        let ours: BTreeSet<String> = entry.ours.into_iter().collect();
        let now = variants(&key);
        if ours != now {
            problem(&format!("`ours` is out of date, we give {now:?}"));
        }
        let expected = entry.expected.into_iter().collect();
        if logged.insert(key, expected).is_some() {
            problem("there are two entries");
        }
    }

    for (key, texts) in &texts {
        let variants = variants(key);
        for text in texts {
            let is_logged = logged.get(key).is_some_and(|logged| logged.contains(text));
            match (variants.contains(text), is_logged) {
                (false, false) => problems.push(format!(
                    "{}: no {text:?}, and it is not in disagreements.toml: {variants:?}",
                    key.0
                )),
                (true, true) => problems.push(format!(
                    "{}: {text:?} is given now, remove it from disagreements.toml",
                    key.0
                )),
                _ => {}
            }
        }
    }
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

#[test]
fn an_input_that_crashed_libpostal() {
    let libpostal: Libpostal = read("libpostal.toml");
    assert_eq!(libpostal.must_not_panic.len(), 1);
    for Input { input, languages } in libpostal.must_not_panic {
        // Any variants will do.
        assert!(!variants(&(input, languages)).is_empty());
    }
}
