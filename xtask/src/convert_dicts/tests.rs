//! Converts the fixture of `testdata/libpostal-dicts/`, and checks the
//! repository's own exclusion list.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::exclusions::{Exclusions, Scope};
use super::summary::{DropReason, Dropped, FileRecord, Merged, Summary};
use super::{
    EXCLUSIONS, Totals, UPSTREAM_DIR, check_checkout, convert, coverage, render, source, summary,
    write,
};
use crate::eval_data::tools::git;
use crate::workspace_root;

fn fixture() -> PathBuf {
    workspace_root().join("testdata/libpostal-dicts")
}

fn exclusions() -> Exclusions {
    Exclusions::load(&fixture().join("exclusions.toml")).expect("loads")
}

/// The test jobs of CI have no taplo, and the layout is not what these tests
/// are about.
#[expect(clippy::unnecessary_wraps, reason = "the signature of a formatter")]
fn unformatted(text: &str) -> anyhow::Result<String> {
    Ok(text.to_owned())
}

/// The converted fixture.
fn converted() -> (TempDir, PathBuf, Totals) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let out = tmp.path().join("dictionaries");
    fs::create_dir(&out).expect("creates");
    fs::write(out.join("README.md"), "kept").expect("writes");
    let totals = write(&fixture(), &exclusions(), &out, &unformatted).expect("converts");
    (tmp, out, totals)
}

fn message<T>(result: anyhow::Result<T>) -> String {
    format!("{:#}", result.err().expect("fails"))
}

#[test]
fn converts_the_fixture() {
    let (tmp, out, totals) = converted();
    let mut text = String::new();
    let dictionaries = addrs_dict::load(&out).expect("passes the checks");
    for file in &dictionaries.files {
        let _ = writeln!(text, "=== {}\n{}", file.path, file.text);
    }
    insta::assert_snapshot!("dictionaries", text);
    let summary = fs::read_to_string(out.join(summary::FILE_NAME)).expect("reads");
    insta::assert_snapshot!("summary", summary);
    insta::assert_debug_snapshot!("totals", totals);

    assert_eq!(fs::read(out.join("README.md")).expect("reads"), b"kept");
    // Nothing is left next to it.
    assert_eq!(fs::read_dir(tmp.path()).expect("lists").count(), 1);
}

#[test]
fn refuses_a_folder_that_was_converted() {
    let (_tmp, out, _) = converted();
    let err = message(write(&fixture(), &exclusions(), &out, &unformatted));
    assert!(err.contains("edited by hand"), "{err}");
}

#[test]
fn failed_conversion_writes_nothing() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let out = tmp.path().join("dictionaries");
    let broken = |text: &str| Ok(text.replace("MIT", "GPL"));
    let err = message(write(&fixture(), &exclusions(), &out, &broken));
    assert!(err.contains("L6"), "{err}");
    assert!(!out.exists());
}

#[test]
fn refuses_malformed_libpostal_files() {
    let exclusions = Exclusions {
        libpostal_commit: "0".repeat(40),
        files: [].into(),
    };
    for (path, text, expected) in [
        ("resources/dictionaries/en/street.txt", "a", "file names"),
        ("resources/dictionaries/en/near.md", "a", "<name>.txt"),
        ("resources/dictionaries/en/near.txt", "a||b", "empty phrase"),
        ("resources/dictionaries/en/near.txt", "a|b\nc|", "line 2"),
        (
            "resources/dictionaries/en/near.txt",
            "\u{200b}",
            "nothing is left",
        ),
    ] {
        let files = [(path.to_owned(), text.to_owned())].into();
        let err = message(convert::convert(&files, &exclusions));
        assert!(err.contains(expected), "{path} {text:?}: {err}");
    }
}

/// A list that no longer fits the files must not leave out other lines.
#[test]
fn refuses_exclusions_that_do_not_fit() {
    let list = fs::read_to_string(fixture().join("exclusions.toml")).expect("reads");
    let files = source::read_all(&fixture()).expect("reads");
    for (from, to, expected) in [
        (
            "lines = [\"1\", \"3\"]",
            "lines = [\"1\", \"2\"]",
            "SHA-256",
        ),
        ("lines = [\"1\", \"3\"]", "lines = [\"1\", \"9\"]", "line 9"),
        (
            "[\"πλατεία\", \"πλατεια\"]",
            "[\"πλατεια\", \"πλατεία\"]",
            "phrases to keep",
        ),
        (
            "[\"πλατεία\", \"πλατεια\"]",
            "[\"πλατεία\", \"πλατεια\", \"πλ\"]",
            "phrases to keep",
        ),
        ("de/toponyms", "de/surnames", "does not exist"),
    ] {
        assert!(list.contains(from), "{from}");
        let exclusions = Exclusions::parse(&list.replace(from, to)).expect("parses");
        let err = message(convert::convert(&files, &exclusions));
        assert!(err.contains(expected), "{to}: {err}");
    }
}

#[test]
fn refuses_invalid_exclusion_lists() {
    let list = fs::read_to_string(fixture().join("exclusions.toml")).expect("reads");
    for (from, to, expected) in [
        ("format = 1", "format = 2", "format is 2"),
        (
            "osm_derived",
            "no_entry",
            "share_alike_source or osm_derived",
        ),
        ("whole_file = true", "", "either `whole_file"),
        (
            "whole_file = true",
            "whole_file = true\nlines = [\"1\"]",
            "either `whole_file",
        ),
        (
            "[\"1\", \"3\"]",
            "[\"1-3\", \"3\"]",
            "line 3 is listed twice",
        ),
        ("[\"1\", \"3\"]", "[\"3-1\"]", "not a range"),
        ("[\"1\", \"3\"]", "[\"0\"]", "not a range"),
        ("[\"1\", \"3\"]", "[\"one\"]", "not a line"),
        (
            "keep = [\"πλατεία\", \"πλατεια\"]",
            "keep = []",
            "keeps nothing",
        ),
        ("all/surnames", "all/chains", "listed twice"),
        (
            "source = \"made up\"",
            "source = \" \"",
            "`source` is empty",
        ),
        (
            "libpostal_commit = \"0123",
            "libpostal_commit = \"X123",
            "`libpostal_commit`",
        ),
        ("line = 1", "line = 1\nnote = 1", "unknown field"),
    ] {
        assert!(list.contains(from), "{from}");
        let err = message(Exclusions::parse(&list.replace(from, to)));
        assert!(err.contains(expected), "{to}: {err}");
    }
}

fn edit_record(out: &Path, upstream: &str, edit: impl FnOnce(&mut FileRecord)) {
    let mut summary = Summary::load(out).expect("loads");
    let record = summary
        .files
        .iter_mut()
        .find(|file| file.upstream.ends_with(upstream));
    edit(record.expect("is in the summary"));
    let text = toml::to_string(&summary).expect("serializes");
    fs::write(out.join(summary::FILE_NAME), text).expect("writes");
}

/// One change to the converted fixture per rule, and per way to break it.
#[test]
fn coverage_rules() {
    let street_types = "en/street_types.txt";
    type Break = fn(&mut FileRecord);
    let breaks: [(&str, &str, Break); 9] = [
        ("C1", street_types, |r| r.phrases_read += 1),
        ("C1", "en/ambiguous_expansions.txt", |r| r.dropped.clear()),
        ("C2", street_types, |r| r.lines_read += 1),
        ("C2", street_types, |r| {
            r.merged.push(Merged {
                canonical: "square".to_owned(),
                lines: 2,
            });
        }),
        ("C2", "all/surnames.txt", |r| r.entries_written += 1),
        ("C3", street_types, |r| {
            r.phrases_read += 1;
            r.phrases_written += 1;
        }),
        ("C5", street_types, |r| {
            r.output = None;
            r.output_sha256 = None;
        }),
        ("C6", "de/toponyms.txt", |r| {
            r.lines_dropped -= 1;
            r.lines_read -= 1;
        }),
        ("C6", "all/chains.txt", |r| {
            r.dropped = vec![Dropped {
                reason: DropReason::ShareAlikeSource,
                count: r.phrases_read,
            }];
        }),
    ];
    for (rule, upstream, edit) in breaks {
        let (_tmp, out, _) = converted();
        edit_record(&out, upstream, edit);
        let err = message(coverage::check(&out, &exclusions()));
        assert!(err.starts_with("1 problems:"), "{rule}: {err}");
        assert!(err.contains(&format!(" {rule}: ")), "{rule}: {err}");
    }
}

#[test]
fn coverage_needs_every_output_and_every_listed_file() {
    let (_tmp, out, _) = converted();
    fs::remove_file(out.join("de/near.toml")).expect("removes");
    let err = message(coverage::check(&out, &exclusions()));
    assert!(err.contains("C3: de/near.toml is missing"), "{err}");

    let (_tmp, out, _) = converted();
    let mut summary = Summary::load(&out).expect("loads");
    summary
        .files
        .retain(|f| !f.upstream.ends_with("all/surnames.txt"));
    let text = toml::to_string(&summary).expect("serializes");
    fs::write(out.join(summary::FILE_NAME), text).expect("writes");
    let err = message(coverage::check(&out, &exclusions()));
    assert!(err.contains("all/surnames.txt: C6"), "{err}");
}

#[test]
fn edited_files_must_name_addrs() {
    let (_tmp, out, _) = converted();
    let path = out.join("de/near.toml");
    let text = fs::read_to_string(&path).expect("reads");
    let edited = format!("{text}\n[[entry]]\ncanonical = \"hinter\"\n");
    fs::write(&path, &edited).expect("writes");
    let err = message(coverage::check(&out, &exclusions()));
    assert!(err.contains("C4: de/near.toml"), "{err}");

    let edited = edited.replace("[\"libpostal\"]", "[\"libpostal\", \"addrs\"]");
    fs::write(&path, edited).expect("writes");
    let edited = coverage::check(&out, &exclusions()).expect("passes");
    assert_eq!(edited, ["de/near.toml".to_owned()].into());
    // The file is not compared with libpostal any more, the others are.
    coverage::check_source(&out, &exclusions(), &fixture()).expect("matches");
}

#[test]
fn source_check_finds_a_difference() {
    let (_tmp, out, _) = converted();
    coverage::check_source(&out, &exclusions(), &fixture()).expect("matches");

    // The same counts, so C1 to C6 can't see it.
    let path = out.join("de/toponyms.toml");
    let text = fs::read_to_string(&path).expect("reads");
    let changed = text.replace("zweite", "dritte");
    fs::write(&path, &changed).expect("writes");
    edit_record(&out, "de/toponyms.txt", |r| {
        r.output_sha256 = Some(crate::eval_data::tools::hash_bytes(changed.as_bytes()));
    });
    coverage::check(&out, &exclusions()).expect("passes");
    let err = message(coverage::check_source(&out, &exclusions(), &fixture()));
    assert!(err.contains("de/toponyms.toml"), "{err}");
}

#[test]
fn strings_are_escaped() {
    let output = convert::Output {
        path: "en/near.toml".to_owned(),
        directory: "en".to_owned(),
        category: addrs_dict::Category::Near,
        upstream_files: Vec::new(),
        entries: vec![addrs_dict::Entry {
            canonical: "a \"b\" \\c".to_owned(),
            ..addrs_dict::Entry::default()
        }],
    };
    let text = render::dictionary(&output, "c");
    let table: toml::Table = text.parse().expect("is TOML");
    assert_eq!(table["entry"][0]["canonical"].as_str(), Some("a \"b\" \\c"));
}

fn repository() -> (PathBuf, Exclusions) {
    let root = workspace_root();
    let list = Exclusions::load(&root.join(EXCLUSIONS)).expect("loads");
    (root.join("dictionaries"), list)
}

/// Everything read from libpostal is in the repository's dictionaries, or was
/// dropped for a stated reason. Prints the files edited by hand since the
/// conversion (`cargo nextest run -p xtask --no-capture coverage`).
#[test]
fn repository_dictionaries_coverage() {
    let (dictionaries, list) = repository();
    let edited = coverage::check(&dictionaries, &list).expect("everything is covered");
    println!("{} files edited since the conversion", edited.len());
    for file in edited {
        println!("  {file}");
    }
}

/// Converts a libpostal checkout again and compares. Needs the checkout, so
/// CI does not run it.
#[test]
#[ignore = "needs a libpostal checkout: set ADDRS_LIBPOSTAL_SRC"]
fn repository_dictionaries_match_libpostal() {
    let libpostal = std::env::var_os("ADDRS_LIBPOSTAL_SRC").expect("ADDRS_LIBPOSTAL_SRC is set");
    let libpostal = PathBuf::from(libpostal);
    let (dictionaries, list) = repository();
    check_checkout(&libpostal, &list.libpostal_commit, UPSTREAM_DIR)
        .expect("is the converted commit");
    coverage::check_source(&dictionaries, &list, &libpostal).expect("matches");
}

/// Text under a share-alike license must not get into this repository
/// through the list either, so it has nothing but line numbers and the
/// phrases that are kept.
#[test]
fn repository_exclusion_list_is_valid() {
    let (_, list) = repository();
    let (mut whole, mut dropped, mut trimmed) = (Vec::new(), 0, 0);
    for (upstream, exclusion) in &list.files {
        let is_chains = upstream.ends_with("/chains.txt");
        assert_eq!(
            exclusion.reason == DropReason::OsmDerived,
            is_chains,
            "{upstream}"
        );
        match &exclusion.scope {
            Scope::WholeFile => whole.push(upstream),
            Scope::Lines {
                dropped: d,
                trimmed: t,
            } => {
                dropped += d.len();
                trimmed += t.len();
            }
        }
    }
    // The figures of the spec's survey: 18 chain lists and 2 name lists.
    assert_eq!((whole.len(), dropped, trimmed), (20, 431, 10));
}

#[test]
fn refuses_another_commit_and_local_changes() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dictionaries = tmp.path().join(source::UPSTREAM_DIR);
    fs::create_dir_all(&dictionaries).expect("creates");
    fs::write(dictionaries.join("README.md"), "a").expect("writes");
    let run = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(tmp.path())
            .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .status();
        assert!(status.expect("runs git").success(), "git {args:?}");
    };
    run(&["init", "--quiet"]);
    run(&["add", "."]);
    run(&["commit", "--quiet", "-m", "init"]);

    let head = git(tmp.path(), &["rev-parse", "HEAD"]).expect("has a commit");
    check_checkout(tmp.path(), &head, UPSTREAM_DIR).expect("is clean");
    let err = message(check_checkout(tmp.path(), &"0".repeat(40), UPSTREAM_DIR));
    assert!(err.contains(&head), "{err}");
    // Files outside the dictionaries don't matter.
    fs::write(tmp.path().join("Makefile"), "a").expect("writes");
    check_checkout(tmp.path(), &head, UPSTREAM_DIR).expect("the dictionaries are clean");
    fs::write(dictionaries.join("new.txt"), "a").expect("writes");
    let err = message(check_checkout(tmp.path(), &head, UPSTREAM_DIR));
    assert!(err.contains("local changes"), "{err}");
}
