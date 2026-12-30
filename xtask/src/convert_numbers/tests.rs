//! Converts the fixture of `testdata/libpostal-numbers/`, and checks the
//! repository's own number files.

use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use super::source::SourceFile;
use super::summary::{self, Summary};
use super::{COMMIT, NUMBERS, UPSTREAM_DIR, convert_file, write};
use crate::convert_dicts::check_checkout;
use crate::workspace_root;

fn fixture() -> PathBuf {
    workspace_root().join("testdata/libpostal-numbers")
}

/// The test jobs of CI have no taplo.
#[expect(clippy::unnecessary_wraps, reason = "the signature of a formatter")]
fn unformatted(text: &str) -> anyhow::Result<String> {
    Ok(text.to_owned())
}

fn languages(all: &[&str]) -> Vec<String> {
    all.iter().map(|&language| language.to_owned()).collect()
}

/// The converted fixture.
fn converted() -> (TempDir, PathBuf) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let out = tmp.path().join("numbers");
    write(&fixture(), &languages(&["xx"]), &out, &unformatted).expect("converts");
    (tmp, out)
}

fn message<T>(result: anyhow::Result<T>) -> String {
    format!("{:#}", result.err().expect("fails"))
}

#[test]
fn converts_the_fixture() {
    let (_tmp, out) = converted();
    for name in ["xx.toml", summary::FILE_NAME] {
        let text = fs::read_to_string(out.join(name)).expect("reads");
        insta::assert_snapshot!(name, text);
    }
    assert!(summary::check(&out).expect("is complete").is_empty());
}

/// Words of several words, `radix`, a word after the tens, ordinals that go on, and
/// endings by gender.
#[test]
fn converts_the_forms_of_other_languages() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let out = tmp.path().join("numbers");
    write(&fixture(), &languages(&["es"]), &out, &unformatted).expect("converts");
    let text = fs::read_to_string(out.join("es.toml")).expect("reads");
    insta::assert_snapshot!("es.toml", text);
    let summary = fs::read_to_string(out.join(summary::FILE_NAME)).expect("reads");
    insta::assert_snapshot!("libpostal-conversion-es.toml", summary);
    assert!(summary::check(&out).expect("is complete").is_empty());
}

#[test]
fn adds_a_language_but_never_replaces_one() {
    let (_tmp, out) = converted();
    let before = fs::read(out.join("xx.toml")).expect("reads");
    let both = languages(&["yy", "xx"]);
    let err = message(write(&fixture(), &both, &out, &unformatted));
    assert!(err.contains("xx.toml is there already"), "{err}");
    assert!(!out.join("yy.toml").exists());

    write(&fixture(), &languages(&["yy"]), &out, &unformatted).expect("converts");
    assert_eq!(fs::read(out.join("xx.toml")).expect("reads"), before);
    assert_eq!(Summary::load(&out).expect("loads").files.len(), 2);
    assert!(summary::check(&out).expect("is complete").is_empty());
}

#[test]
fn an_edited_file_has_to_say_so() {
    let (_tmp, out) = converted();
    let path = out.join("xx.toml");
    let text = fs::read_to_string(&path).expect("reads");
    fs::write(&path, text.replace("\"two\"", "\"too\"")).expect("writes");
    let err = message(summary::check(&out));
    assert!(err.contains("D2"), "{err}");

    let sources = "sources = [\"libpostal\", \"addrs\"]";
    let edited = text.replace("sources = [\"libpostal\"]", sources);
    fs::write(&path, edited).expect("writes");
    assert_eq!(summary::check(&out).expect("is complete"), ["xx.toml"]);
}

#[test]
fn finds_what_is_missing_in_the_summary() {
    let (_tmp, out) = converted();
    let path = out.join(summary::FILE_NAME);
    let text = fs::read_to_string(&path).expect("reads");
    fs::write(&path, text.replace("names_read = 7", "names_read = 8")).expect("writes");
    let err = message(summary::check(&out));
    assert!(err.contains("D1"), "{err}");

    fs::write(&path, format!("libpostal_commit = \"{COMMIT}\"\n")).expect("writes");
    let err = message(summary::check(&out));
    assert!(err.contains("D3"), "{err}");
}

#[test]
fn refuses_other_yaml() {
    for text in [
        "---\n  whole_words_only: true\n",
        "---\n  rules:\n    - name: \"one\"\n",
        "---\n  rules:\n    -\n      name: 'one'\n",
        "---\n  rules:\n    -\n      name: \"o\\u006ee\"\n",
        "---\n  rules:\n    -\n       name: \"one\"\n",
        "---\n  rules:\n      name: \"one\"\n",
    ] {
        assert!(SourceFile::parse(text).is_err(), "{text}");
    }
}

#[test]
fn repository_files_are_complete() {
    let edited = summary::check(&workspace_root().join(NUMBERS)).expect("is complete");
    let all = ["de", "en", "es", "fr", "it", "nl", "pt"];
    assert_eq!(edited, all.map(|language| format!("{language}.toml")));
}

/// Converts libpostal's rules again, in memory, and compares the counts with
/// the summary.
#[test]
#[ignore = "needs a libpostal checkout in ADDRS_LIBPOSTAL_SRC"]
fn repository_summary_is_what_libpostal_gives() {
    let libpostal = std::env::var_os("ADDRS_LIBPOSTAL_SRC").expect("ADDRS_LIBPOSTAL_SRC is set");
    let libpostal = PathBuf::from(libpostal);
    check_checkout(&libpostal, COMMIT, UPSTREAM_DIR).expect("is the converted commit");
    let summary = Summary::load(&workspace_root().join(NUMBERS)).expect("loads");
    for record in summary.files {
        let language = record.output.trim_end_matches(".toml");
        let (_, mut again) = convert_file(&libpostal, language).expect("converts");
        again.output_sha256.clone_from(&record.output_sha256);
        assert_eq!(again, record);
    }
}
