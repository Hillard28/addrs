//! Compiles the fixture `testdata/dict/build/` and reads the outputs back.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use addrs_core::{Normalized, normalize};
use addrs_dict::{
    Checks, CompileError, Compiled, Dictionaries, Lookup, PARQUET_FILE, Upstream, compile, load,
};
use arrow::array::{Array as _, AsArray as _, RecordBatch};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use sha2::{Digest as _, Sha256};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/dict/build")
}

fn dictionaries() -> Dictionaries {
    load(&root()).unwrap_or_else(|err| panic!("{err}"))
}

fn compiled() -> Compiled {
    compile(&dictionaries()).expect("compiles")
}

fn open<'a>(compiled: &'a Compiled, directory: &str) -> Lookup<&'a [u8]> {
    let mut files = compiled.lookups.iter();
    let file = files.find(|f| f.directory == directory).expect("is there");
    Lookup::open(file.bytes.as_slice(), Checks::Full).expect("opens")
}

fn match_form(phrase: &str) -> String {
    normalize(phrase).text().to_owned()
}

/// The length of the header, from the prefix.
fn header_len(bytes: &[u8]) -> usize {
    u32::from_le_bytes(bytes[10..14].try_into().expect("four bytes")) as usize
}

#[test]
fn one_lookup_file_per_directory() {
    let names: Vec<_> = compiled().lookups.iter().map(|f| f.file_name()).collect();
    assert_eq!(names, ["all.fst", "de.fst", "en.fst", "tr.fst"]);
    assert_eq!(PARQUET_FILE, "dictionaries.zstd.parquet");
}

/// The prefix and the header are a format of their own: other programs read
/// them without this crate.
#[test]
fn prefix_and_header() {
    let mut out = String::new();
    for file in compiled().lookups {
        assert_eq!(&file.bytes[..10], b"ADDRSDIC\x01\x00", "{}", file.directory);
        let header = &file.bytes[14..14 + header_len(&file.bytes)];
        let header = std::str::from_utf8(header).expect("UTF-8");
        writeln!(out, "# {}\n{header}", file.file_name()).expect("writes");
    }
    // So that a release does not change the snapshot.
    let built_by = concat!("addrs-dict ", env!("CARGO_PKG_VERSION"));
    assert!(out.contains(built_by));
    insta::assert_snapshot!("headers", out.replace(built_by, "addrs-dict <version>"));
}

#[test]
fn header_round_trips_with_sources_and_licenses() {
    let compiled = compiled();
    let of = |directory: &str| {
        let lookup = open(&compiled, directory);
        let header = lookup.header().clone();
        let sources = header.sources.into_iter();
        let sources: Vec<_> = sources
            .map(|s| (s.name, s.license, s.upstream_commit))
            .collect();
        assert_eq!(header.language, directory);
        (header.license, sources)
    };
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let libpostal = ("libpostal".into(), "MIT".into(), Some(commit.into()));
    let addrs = ("addrs".into(), "MIT OR Apache-2.0".into(), None);
    assert_eq!(of("all"), ("MIT OR Apache-2.0".into(), vec![addrs.clone()]));
    // Both sources in one directory: MIT, as in a file that mixes them.
    assert_eq!(of("en"), ("MIT".into(), vec![libpostal, addrs]));
}

/// Computes the hash again from the files, as the spec describes it.
#[test]
fn input_hash_covers_paths_and_bytes() {
    let mut paths: Vec<_> = std::fs::read_dir(root().join("en"))
        .expect("lists")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .into_string()
                .expect("UTF-8")
        })
        .map(|name| format!("en/{name}"))
        .collect();
    paths.sort();
    assert!(paths.len() > 1);
    let mut bytes = Vec::new();
    for path in paths {
        let file = std::fs::read(root().join(&path)).expect("reads");
        bytes.extend((path.len() as u64).to_le_bytes());
        bytes.extend(path.as_bytes());
        bytes.extend((file.len() as u64).to_le_bytes());
        bytes.extend(file);
    }
    let expected: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(open(&compiled(), "en").header().inputs_sha256, expected);
}

#[test]
fn keys_and_readings() {
    let (dictionaries, compiled) = (dictionaries(), compiled());
    let mut out = String::new();
    for file in &compiled.lookups {
        let lookup = open(&compiled, &file.directory);
        let keys: BTreeSet<_> = dictionaries
            .files
            .iter()
            .filter(|f| f.directory == file.directory)
            .flat_map(|f| f.entries.iter().flat_map(|entry| entry.phrases()))
            .flat_map(|phrase| {
                let text = Normalized::visible(phrase);
                let language = text.ascii_in(&file.directory);
                let plain = [Some(text.accent_free()), Some(text.ascii()), language];
                let plain = plain.into_iter().flatten().map(|f| match_form(f.text()));
                plain.chain([match_form(phrase)]).collect::<Vec<_>>()
            })
            .filter(|key| lookup.get(key).next().is_some())
            .collect();
        // So the snapshot shows every key the file has.
        assert_eq!(lookup.header().keys, keys.len() as u64);
        writeln!(out, "# {}", file.file_name()).expect("writes");
        for key in keys {
            writeln!(out, "{key}").expect("writes");
            for reading in lookup.get(&key) {
                let flags = [
                    (reading.is_canonical, ", canonical"),
                    (reading.also_literal, ", also literal"),
                ];
                let flags: String = flags
                    .iter()
                    .filter(|(on, _)| *on)
                    .map(|(_, f)| *f)
                    .collect();
                writeln!(
                    out,
                    "    {} in {}{flags}",
                    reading.canonical, reading.category
                )
                .expect("writes");
            }
        }
    }
    insta::assert_snapshot!("readings", out);
}

/// Every phrase of every entry leads back to the entry, with its flags.
#[test]
fn every_phrase_is_found() {
    let (dictionaries, compiled) = (dictionaries(), compiled());
    for file in &dictionaries.files {
        let lookup = open(&compiled, &file.directory);
        for entry in &file.entries {
            for phrase in entry.phrases() {
                let form = match_form(phrase);
                let found: Vec<_> = lookup
                    .get(&form)
                    .filter(|r| r.category == file.category && r.canonical == entry.canonical)
                    .collect();
                let [reading] = found[..] else {
                    panic!("{phrase:?} gives {found:?}");
                };
                assert_eq!(reading.is_canonical, form == match_form(&entry.canonical));
                let mut literals = entry.also_literal.iter();
                assert_eq!(
                    reading.also_literal,
                    literals.any(|l| match_form(l) == form)
                );
            }
        }
    }
}

#[test]
fn two_builds_give_the_same_bytes() {
    let mut dictionaries = dictionaries();
    let first = compile(&dictionaries).expect("compiles");
    assert!(first == compiled());
    dictionaries.files.reverse();
    assert!(first == compile(&dictionaries).expect("compiles"));
}

fn read_parquet(bytes: &[u8]) -> Vec<RecordBatch> {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(PARQUET_FILE);
    std::fs::write(&path, bytes).expect("writes");
    let file = std::fs::File::open(&path).expect("opens");
    ParquetRecordBatchReaderBuilder::try_new(file)
        .expect("is Parquet")
        .build()
        .expect("reads")
        .map(|batch| batch.expect("reads"))
        .collect()
}

#[test]
fn parquet_rows() {
    let batches = read_parquet(&compiled().parquet);
    let mut out = String::new();
    for field in batches[0].schema().fields() {
        let null = if field.is_nullable() {
            "null"
        } else {
            "not null"
        };
        writeln!(out, "{}: {}, {null}", field.name(), field.data_type()).expect("writes");
    }
    for batch in &batches {
        let text = |column: &str, row| batch[column].as_string::<i32>().value(row).to_owned();
        for row in 0..batch.num_rows() {
            let references = batch["ambiguous_with"].as_list::<i32>().value(row);
            let references = references.as_struct();
            let references: Vec<_> = (0..references.len())
                .map(|at| {
                    let part = |i| references.column(i).as_string::<i32>().value(at);
                    format!("{}/{}: {}", part(0), part(1), part(2))
                })
                .collect();
            let sources = batch["sources"].as_list::<i32>().value(row);
            let sources: Vec<_> = sources.as_string::<i32>().iter().flatten().collect();
            writeln!(
                out,
                "{} | {} | {} | {} | {} | {} | {} | {} | {references:?} | {sources:?} | {}",
                text("file", row),
                text("language", row),
                text("category", row),
                text("canonical", row),
                text("phrase", row),
                batch["is_canonical"].as_boolean().value(row),
                text("match_form", row),
                batch["also_literal"].as_boolean().value(row),
                text("license", row),
            )
            .expect("writes");
        }
    }
    insta::assert_snapshot!("parquet", out);
}

#[test]
fn nothing_to_compile_is_an_error() {
    let err = compile(&Dictionaries::default()).expect_err("is empty");
    assert!(matches!(err, CompileError::Empty), "{err:?}");
}

/// `load` refuses such files; a caller could still put them together.
#[test]
fn two_libpostal_commits_in_a_directory_are_an_error() {
    let mut dictionaries = dictionaries();
    let mut files = dictionaries.files.iter_mut();
    let file = files.find(|f| f.path == "en/number.toml").expect("exists");
    file.meta.upstream = Some(Upstream {
        commit: "f".repeat(40),
        files: Vec::new(),
    });
    let err = compile(&dictionaries).expect_err("the commits differ");
    assert!(matches!(err, CompileError::Sources { .. }), "{err:?}");
}
