//! Loads the fixtures of `testdata/dict/`, and the repository's dictionaries.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use addrs_dict::{Category, Dictionaries, Invalid, LoadError, Reference, Rule, Source, load};

/// Checked by taplo in CI, not by `load`.
const TAPLO_RULE: &str = "f1";
/// Fixtures that belong to no rule: what is not checked, and what
/// `compile.rs` and `phrases.rs` compile.
const OTHERS: [&str; 5] = ["skipped", "build", "phrases", "plain-forms", "inside"];

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(path: &str) -> PathBuf {
    workspace().join("testdata/dict").join(path)
}

fn folder(rule: Rule) -> String {
    rule.as_str().to_lowercase()
}

fn load_valid(root: &Path) -> Dictionaries {
    load(root).unwrap_or_else(|err| panic!("{}: {err}", root.display()))
}

fn load_invalid(path: &str) -> Invalid {
    match load(&fixture(path)) {
        Err(LoadError::Invalid(invalid)) => invalid,
        other => panic!("{path}: expected problems, got {other:?}"),
    }
}

#[test]
fn every_rule_has_fixtures() {
    let found: BTreeSet<String> = std::fs::read_dir(fixture(""))
        .expect("testdata/dict")
        .map(|entry| entry.expect("entry"))
        .filter(|entry| entry.file_type().expect("type").is_dir())
        .map(|entry| entry.file_name().into_string().expect("UTF-8 name"))
        .collect();
    let expected: BTreeSet<String> = Rule::ALL
        .iter()
        .map(|&rule| folder(rule))
        .chain([TAPLO_RULE].into_iter().chain(OTHERS).map(str::to_owned))
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn passing_fixtures_load() {
    for rule in Rule::ALL.iter().map(|&rule| folder(rule)) {
        let dictionaries = load_valid(&fixture(&format!("{rule}/pass")));
        assert!(!dictionaries.files.is_empty(), "{rule}/pass has no files");
    }
}

/// Each tree breaks its own rule and no other, so a check that also fires
/// for something else is caught here.
#[test]
fn failing_fixtures_break_their_rule_only() {
    for &rule in Rule::ALL {
        let name = folder(rule);
        let invalid = load_invalid(&format!("{name}/fail"));
        insta::assert_snapshot!(name.as_str(), invalid);
        for problem in &invalid.problems {
            assert_eq!(problem.rule, rule, "{problem}");
        }
    }
}

/// Without a conversion summary, the files are compared with the first one.
/// A summary that does not give a commit is a problem of its own.
#[test]
fn one_libpostal_commit_with_and_without_a_summary() {
    for tree in [
        "fail_without_summary",
        "fail_summary_field",
        "fail_summary_commit",
    ] {
        let invalid = load_invalid(&format!("l9/{tree}"));
        insta::assert_snapshot!(format!("l9_{tree}"), invalid);
        for problem in &invalid.problems {
            assert_eq!(problem.rule, Rule::L9, "{problem}");
        }
    }
}

/// F1 is about layout only: both of its trees are valid otherwise.
#[test]
fn taplo_fixtures_load() {
    load_valid(&fixture("f1/pass"));
    load_valid(&fixture("f1/fail"));
}

#[test]
fn problems_are_sorted_and_paths_use_forward_slashes() {
    for &rule in Rule::ALL {
        let problems = load_invalid(&format!("{}/fail", folder(rule))).problems;
        assert!(problems.is_sorted(), "{rule}");
        assert!(problems.iter().all(|p| !p.file.contains('\\')), "{rule}");
    }
}

/// `en` has an unmarked ambiguity that is not reported, and `de` the same one
/// that is.
#[test]
fn unread_file_skips_the_ambiguity_checks_of_its_directory() {
    let invalid = load_invalid("skipped/language");
    insta::assert_snapshot!("skipped_language", invalid);
    for skipped in &invalid.skipped {
        assert_eq!(skipped.directories, ["en"]);
    }
}

#[test]
fn unread_file_in_all_skips_every_directory() {
    let invalid = load_invalid("skipped/all");
    insta::assert_snapshot!("skipped_all", invalid);
    assert_eq!(invalid.skipped.len(), 1);
    assert_eq!(invalid.skipped[0].directories, ["all", "de", "en"]);
}

/// A wrong license leaves the entries readable, so nothing is skipped.
#[test]
fn problem_in_meta_skips_nothing() {
    let invalid = load_invalid("skipped/meta_only");
    assert_eq!(invalid.skipped, []);
    let rules: Vec<_> = invalid.problems.iter().map(|p| p.rule).collect();
    assert_eq!(rules, [Rule::L6, Rule::A1, Rule::A1]);
}

#[test]
fn loaded_files_hold_what_was_written() {
    let dictionaries = load_valid(&fixture("a2/pass"));
    let paths: Vec<_> = dictionaries.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["all/chains.toml", "de/personal_titles.toml"]);

    let file = &dictionaries.files[1];
    assert_eq!(file.directory, "de");
    assert_eq!(file.category, Category::PersonalTitles);
    assert_eq!(file.meta.sources, [Source::Addrs]);
    assert_eq!(file.meta.license, "MIT OR Apache-2.0");
    assert_eq!(file.meta.upstream, None);
    let [entry] = &file.entries[..] else {
        panic!("one entry expected: {:?}", file.entries);
    };
    assert_eq!(entry.phrases().collect::<Vec<_>>(), ["ingenieur", "ing"]);
    assert_eq!(
        entry.ambiguous_with,
        [Reference {
            in_all: true,
            category: Category::Chains,
            canonical: "ing".to_owned(),
        }]
    );

    let dictionaries = load_valid(&fixture("l7/pass"));
    let upstream = dictionaries.files[1].meta.upstream.as_ref();
    let upstream = upstream.expect("a libpostal file has its upstream");
    assert_eq!(upstream.commit, "0123456789abcdef0123456789abcdef01234567");
    assert_eq!(upstream.files.len(), 2);
}

#[test]
fn missing_folder_is_an_error() {
    let err = load(&fixture("no-such-folder")).expect_err("no such folder");
    assert!(matches!(err, LoadError::Read { .. }), "{err:?}");
}

/// The dictionaries that ship. Every file converted from libpostal must be
/// there, so that an empty folder does not pass.
#[test]
fn repository_dictionaries_pass() {
    let root = workspace().join("dictionaries");
    let dictionaries = load_valid(&root);
    let loaded: BTreeSet<&str> = dictionaries.files.iter().map(|f| f.path.as_str()).collect();

    let summary = std::fs::read_to_string(root.join("libpostal-conversion.toml"));
    let summary: toml::Table = summary.expect("the summary").parse().expect("TOML");
    let files = summary["file"].as_array().expect("an array of files");
    let outputs: Vec<&str> = files
        .iter()
        .filter_map(|file| Some(file.get("output")?.as_str().expect("a path")))
        .collect();
    assert!(!outputs.is_empty(), "the summary names no output");
    for output in outputs {
        assert!(loaded.contains(output), "{output} is missing");
    }
}
