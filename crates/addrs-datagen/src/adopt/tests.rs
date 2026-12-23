//! End-to-end tests of `adopt::run` on the fixture in `testdata/adopt/`.
//! Each test copies the fixture to a temporary folder first, then breaks the
//! copy in one specific way.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::*;

const DIR: &str = "demo/sample/2026-01-01";

struct Fixture {
    _tmp: tempfile::TempDir,
    raw: PathBuf,
    work: PathBuf,
    sources: PathBuf,
}

fn testdata() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/adopt")
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create dir");
    for entry in fs::read_dir(from).expect("read fixture") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("copy");
        }
    }
}

impl Fixture {
    fn new() -> Self {
        let tmp = tempfile::tempdir().expect("tempdir");
        let raw = tmp.path().join("raw");
        let work = tmp.path().join("work");
        let sources = tmp.path().join("sources.toml");
        copy_dir(&testdata().join("raw"), &raw);
        fs::copy(testdata().join("sources.toml"), &sources).expect("copy registry");
        fs::create_dir(&work).expect("work dir");
        Self {
            _tmp: tmp,
            raw,
            work,
            sources,
        }
    }

    fn dataset(&self) -> PathBuf {
        self.raw.join(DIR)
    }

    fn manifest(&self) -> PathBuf {
        self.dataset().join("_manifest.json")
    }

    fn output(&self) -> PathBuf {
        self.work.join("sources").join(DIR).join("manifest.toml")
    }

    fn options(&self, manifests: Vec<PathBuf>) -> Options {
        Options {
            raw_dir: self.raw.clone(),
            work_dir: self.work.clone(),
            sources: self.sources.clone(),
            manifests,
            threads: Some(2),
            progress: false,
        }
    }

    fn run(&self) -> DatasetReport {
        let mut report = run(&self.options(vec![self.manifest()])).expect("run");
        assert_eq!(report.datasets.len(), 1);
        report.datasets.remove(0)
    }

    fn edit_manifest(&self, edit: impl FnOnce(&mut Value)) {
        let mut value: Value =
            serde_json::from_slice(&fs::read(self.manifest()).expect("read")).expect("json");
        edit(&mut value);
        fs::write(
            self.manifest(),
            serde_json::to_vec_pretty(&value).expect("serialize"),
        )
        .expect("write");
    }

    /// Adds a data file and lists it in the manifest with its real hash.
    fn add_listed_file(&self, rel: &str, contents: &[u8]) {
        let path = relpath::join(&self.dataset(), rel);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(&path, contents).expect("write");
        self.list_file(rel, contents);
    }

    /// Lists a file in the manifest with the hash of `contents`, without
    /// writing it.
    fn list_file(&self, rel: &str, contents: &[u8]) {
        let size = contents.len() as u64;
        let sha = hash::sha256_bytes(contents);
        self.edit_manifest(|v| {
            v["files"]
                .as_array_mut()
                .expect("files")
                .push(json!({"path": rel, "size": size, "sha256": sha}));
            v["total_files"] = json!(v["total_files"].as_u64().expect("n") + 1);
            v["total_bytes"] = json!(v["total_bytes"].as_u64().expect("n") + size);
        });
    }
}

fn adopted_text(fixture: &Fixture) -> String {
    fs::read_to_string(fixture.output())
        .expect("manifest.toml written")
        .replace(
            &format!("datagen {}", env!("CARGO_PKG_VERSION")),
            "datagen [version]",
        )
}

#[test]
fn adopts_the_fixture() {
    let fixture = Fixture::new();
    let report = fixture.run();
    assert_eq!(report.problems, vec![]);
    assert_eq!(report.warnings, vec![]);
    assert_eq!(report.dir.as_deref(), Some(DIR));
    assert_eq!((report.files, report.bytes, report.verified), (2, 104, 2));
    assert_eq!(report.output.as_deref(), Some(fixture.output().as_path()));
    insta::assert_snapshot!(adopted_text(&fixture));
}

#[test]
fn output_is_deterministic() {
    let fixture = Fixture::new();
    fixture.run();
    let first = fs::read(fixture.output()).expect("read");
    fixture.run();
    assert_eq!(fs::read(fixture.output()).expect("read"), first);
}

#[test]
fn report_text() {
    let fixture = Fixture::new();
    let report = run(&fixture.options(vec![fixture.manifest()])).expect("run");
    let text = report.to_string();
    assert!(
        text.starts_with("datagen adopt: 1 dataset(s), 1 adopted, 0 failed\n"),
        "{text}"
    );
    assert!(text.contains(&format!("{DIR}: adopted\n")), "{text}");
    assert!(
        text.contains("  2 files, 104 B, 2 hashes verified, 0 warning(s), "),
        "{text}"
    );
    assert!(
        text.contains("total: 2 files, 104 B hashed, 2 hashes verified"),
        "{text}"
    );
}

#[test]
fn missing_file() {
    let fixture = Fixture::new();
    fs::remove_file(fixture.dataset().join("nested/beta.txt")).expect("remove");
    let report = fixture.run();
    assert_eq!(
        report.problems,
        vec![Problem::Missing {
            path: "nested/beta.txt".to_owned()
        }]
    );
    assert_eq!(report.verified, 0, "nothing is hashed after a failed check");
    assert!(!fixture.output().exists());
}

#[test]
fn size_mismatch_is_caught_before_hashing() {
    let fixture = Fixture::new();
    fs::write(fixture.dataset().join("alpha.csv"), "short").expect("write");
    let report = fixture.run();
    assert_eq!(
        report.problems,
        vec![Problem::SizeMismatch {
            path: "alpha.csv".to_owned(),
            expected: 64,
            actual: 5
        }]
    );
    assert_eq!(report.verified, 0);
}

#[test]
fn hash_mismatch_keeps_the_earlier_manifest() {
    let fixture = Fixture::new();
    fixture.run();
    let earlier = fs::read(fixture.output()).expect("read");

    // Same size, different bytes.
    let path = fixture.dataset().join("alpha.csv");
    let mut bytes = fs::read(&path).expect("read");
    bytes[0] ^= 0x20;
    fs::write(&path, &bytes).expect("write");

    let report = fixture.run();
    assert_eq!(report.verified, 1);
    assert_eq!(report.problems.len(), 1);
    assert!(
        matches!(&report.problems[0], Problem::HashMismatch { path, expected, actual }
            if path == "alpha.csv"
            && expected == "ae82c262c21efffeee8bb6769a2d8bb37f599a5dbc6c243a3ffa92f9ba0b3d8d"
            && *actual == hash::sha256_bytes(&bytes)),
        "{:?}",
        report.problems
    );
    assert_eq!(report.output, None);
    assert_eq!(fs::read(fixture.output()).expect("read"), earlier);
}

#[test]
fn incomplete_or_partial_manifest() {
    let fixture = Fixture::new();
    fixture.edit_manifest(|v| {
        v["complete"] = json!(false);
        v["partial"] = json!({"gamma.csv": "\"etag\""});
    });
    let report = fixture.run();
    assert_eq!(
        report.problems,
        vec![
            Problem::Incomplete,
            Problem::Partial {
                paths: vec!["gamma.csv".to_owned()]
            }
        ]
    );
}

#[test]
fn no_registry_entry() {
    let fixture = Fixture::new();
    fs::write(&fixture.sources, "").expect("empty registry");
    let report = fixture.run();
    assert_eq!(
        report.problems,
        vec![Problem::NoRegistryEntry {
            pipeline: "demo".to_owned(),
            product: "sample".to_owned()
        }]
    );
}

#[test]
fn invalid_registry_stops_the_run() {
    let fixture = Fixture::new();
    fs::write(&fixture.sources, "[[source]]\npipeline = \"demo\"\n").expect("write");
    let err = run(&fixture.options(vec![fixture.manifest()])).expect_err("fails");
    assert!(err.to_string().contains("sources.toml"), "{err}");
}

#[test]
fn notice_for_a_file_not_in_the_dataset() {
    let fixture = Fixture::new();
    let text = fs::read_to_string(&fixture.sources).expect("read");
    fs::write(
        &fixture.sources,
        text.replace(
            "files = [\"nested/beta.txt\"]",
            "files = [\"nested/gone.txt\"]",
        ),
    )
    .expect("write");
    let report = fixture.run();
    assert_eq!(
        report.problems,
        vec![Problem::NoticeFileNotInDataset {
            path: "nested/gone.txt".to_owned()
        }]
    );
}

#[test]
fn location_must_match_fields() {
    let fixture = Fixture::new();
    fixture.edit_manifest(|v| v["version"] = json!("2026-02-02"));
    let report = fixture.run();
    assert_eq!(
        report.problems,
        vec![Problem::LocationMismatch {
            found: DIR.to_owned(),
            expected: "demo/sample/2026-02-02".to_owned()
        }]
    );
}

#[test]
fn manifest_outside_raw_dir() {
    let fixture = Fixture::new();
    let elsewhere = fixture.work.join("elsewhere");
    copy_dir(&fixture.dataset(), &elsewhere);
    let mut report = run(&fixture.options(vec![elsewhere.join("_manifest.json")])).expect("run");
    let report = report.datasets.remove(0);
    assert!(
        matches!(report.problems.as_slice(), [Problem::OutsideRawDir { .. }]),
        "{:?}",
        report.problems
    );
}

#[test]
fn manifest_name_and_format() {
    let fixture = Fixture::new();
    let renamed = fixture.dataset().join("manifest.json");
    fs::copy(fixture.manifest(), &renamed).expect("copy");
    let mut report = run(&fixture.options(vec![renamed])).expect("run");
    assert!(matches!(
        report.datasets.remove(0).problems.as_slice(),
        [Problem::ManifestName { .. }]
    ));

    fixture.edit_manifest(|v| v["manifest"] = json!(2));
    assert_eq!(
        fixture.run().problems,
        vec![Problem::UnsupportedFormat {
            found: "2".to_owned()
        }]
    );

    fs::write(fixture.manifest(), "{").expect("write");
    assert!(matches!(
        fixture.run().problems.as_slice(),
        [Problem::ManifestJson { .. }]
    ));
}

#[test]
fn bad_paths_are_never_touched() {
    let fixture = Fixture::new();
    // A real file outside the version folder that "../" would reach.
    fs::write(fixture.raw.join("demo/sample/outside.txt"), "x").expect("write");
    fixture.edit_manifest(|v| {
        v["files"].as_array_mut().expect("files").push(json!({
            "path": "../outside.txt",
            "size": 1,
            "sha256": hash::sha256_bytes(b"x"),
        }));
        v["total_files"] = json!(3);
        v["total_bytes"] = json!(105);
    });
    let report = fixture.run();
    assert_eq!(
        report.problems,
        vec![Problem::BadPath {
            path: "../outside.txt".to_owned(),
            reason: "has a . or .. component"
        }]
    );
}

#[test]
fn totals_must_match() {
    let fixture = Fixture::new();
    fixture.edit_manifest(|v| v["total_bytes"] = json!(999));
    assert_eq!(
        fixture.run().problems,
        vec![Problem::TotalBytes {
            declared: 999,
            actual: "104".to_owned()
        }]
    );
}

#[test]
fn unlisted_files_are_warnings() {
    let fixture = Fixture::new();
    let dataset = fixture.dataset();
    fs::write(dataset.join("stray.csv"), "x").expect("write");
    fs::write(dataset.join("nested/also.txt"), "x").expect("write");
    // Bookkeeping files are never reported.
    fs::write(dataset.join(".hidden"), "x").expect("write");
    fs::write(dataset.join("_notes.txt"), "x").expect("write");
    fs::write(dataset.join("big.zip.partial"), "x").expect("write");
    let report = fixture.run();
    assert_eq!(report.problems, vec![]);
    assert_eq!(
        report.warnings,
        vec![
            Warning::Unlisted {
                path: "nested/also.txt".to_owned()
            },
            Warning::Unlisted {
                path: "stray.csv".to_owned()
            },
        ]
    );
    assert!(fixture.output().exists());
}

#[test]
fn paths_are_compared_byte_for_byte() {
    let fixture = Fixture::new();
    // The manifest lists "café.txt" precomposed (U+00E9); the file on disk
    // is decomposed ("e" + U+0301). They are different paths, even on file
    // systems that would open one under the other's name.
    fixture.list_file("caf\u{e9}.txt", b"x");
    fs::write(fixture.dataset().join("cafe\u{301}.txt"), b"x").expect("write");
    let report = fixture.run();
    assert_eq!(
        report.problems,
        vec![Problem::Missing {
            path: "caf\u{e9}.txt".to_owned()
        }]
    );
    assert_eq!(
        report.warnings,
        vec![Warning::Unlisted {
            path: "cafe\u{301}.txt".to_owned()
        }]
    );
}

#[test]
fn paths_are_case_sensitive() {
    let fixture = Fixture::new();
    fixture.list_file("Gamma.csv", b"x");
    fs::write(fixture.dataset().join("gamma.csv"), b"x").expect("write");
    let report = fixture.run();
    assert_eq!(
        report.problems,
        vec![Problem::Missing {
            path: "Gamma.csv".to_owned()
        }]
    );
    assert_eq!(
        report.warnings,
        vec![Warning::Unlisted {
            path: "gamma.csv".to_owned()
        }]
    );
}

#[cfg(unix)]
#[test]
fn listed_symlink_is_an_error() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    let dataset = fixture.dataset();
    fs::rename(dataset.join("alpha.csv"), fixture.work.join("alpha.csv")).expect("move");
    symlink(fixture.work.join("alpha.csv"), dataset.join("alpha.csv")).expect("symlink");
    let report = fixture.run();
    assert_eq!(
        report.problems,
        vec![Problem::Symlink {
            path: "alpha.csv".to_owned()
        }]
    );
    // The scan reports it too, without following it.
    assert_eq!(
        report.warnings,
        vec![Warning::Symlink {
            path: "alpha.csv".to_owned()
        }]
    );
}

#[cfg(unix)]
#[test]
fn symlinked_folder_in_a_listed_path_is_an_error() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    let dataset = fixture.dataset();
    fs::rename(dataset.join("nested"), fixture.work.join("nested")).expect("move");
    symlink(fixture.work.join("nested"), dataset.join("nested")).expect("symlink");
    let report = fixture.run();
    assert_eq!(
        report.problems,
        vec![Problem::Symlink {
            path: "nested".to_owned()
        }]
    );
}

#[cfg(unix)]
#[test]
fn unlisted_symlink_is_a_warning_and_not_followed() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    let outside = fixture.work.join("outside");
    fs::create_dir(&outside).expect("mkdir");
    fs::write(outside.join("secret.csv"), "x").expect("write");
    symlink(&outside, fixture.dataset().join("linked")).expect("symlink");
    let report = fixture.run();
    assert_eq!(report.problems, vec![]);
    // Only the link itself is reported; nothing inside it.
    assert_eq!(
        report.warnings,
        vec![Warning::Symlink {
            path: "linked".to_owned()
        }]
    );
}

#[cfg(unix)]
#[test]
fn symlinked_manifest_is_an_error() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    let real = fixture.work.join("_manifest.json");
    fs::rename(fixture.manifest(), &real).expect("move");
    symlink(&real, fixture.manifest()).expect("symlink");
    assert!(matches!(
        fixture.run().problems.as_slice(),
        [Problem::ManifestNotRegular { .. }]
    ));
}

#[test]
fn one_bad_dataset_does_not_stop_the_others() {
    let fixture = Fixture::new();
    // A second, valid dataset.
    let other = fixture.raw.join("demo/sample/2026-03-03");
    copy_dir(&fixture.dataset(), &other);
    let edit = |path: &Path, version: &str| {
        let mut v: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("json");
        v["version"] = json!(version);
        fs::write(path, serde_json::to_vec(&v).expect("ser")).expect("write");
    };
    edit(&other.join("_manifest.json"), "2026-03-03");
    // Break the first one.
    fs::remove_file(fixture.dataset().join("alpha.csv")).expect("remove");

    let report = run(&fixture.options(vec![
        fixture.manifest(),
        other.join("_manifest.json"),
        other.join("_manifest.json"),
    ]))
    .expect("run");
    assert_eq!(report.failed(), 2);
    assert!(!report.datasets[0].adopted());
    assert!(report.datasets[1].adopted());
    assert_eq!(
        report.datasets[2].problems,
        vec![Problem::GivenTwice {
            dir: "demo/sample/2026-03-03".to_owned()
        }]
    );
    assert!(!fixture.output().exists());
    assert!(
        fixture
            .work
            .join("sources/demo/sample/2026-03-03/manifest.toml")
            .exists()
    );
}

#[test]
fn relative_manifest_paths_are_under_raw_dir() {
    let fixture = Fixture::new();
    let mut report =
        run(&fixture.options(vec![PathBuf::from(DIR).join("_manifest.json")])).expect("run");
    let report = report.datasets.remove(0);
    assert_eq!(report.problems, vec![]);
    assert_eq!(report.manifest, fixture.manifest());
    assert!(fixture.output().exists());
}

#[test]
fn missing_roots_stop_the_run() {
    let fixture = Fixture::new();
    let mut options = fixture.options(vec![fixture.manifest()]);
    options.raw_dir = fixture.raw.join("not-mounted");
    let err = run(&options).expect_err("fails");
    assert!(err.to_string().contains("is the drive mounted?"), "{err}");

    let mut options = fixture.options(vec![fixture.manifest()]);
    options.work_dir = fixture.work.join("missing");
    let err = run(&options).expect_err("fails");
    assert!(err.to_string().contains("ADDRS_WORK_DIR"), "{err}");
}

#[test]
fn many_files_hash_in_parallel() {
    let fixture = Fixture::new();
    for i in 0..40 {
        fixture.add_listed_file(&format!("parts/part-{i:03}.bin"), &vec![i as u8; 1000 + i]);
    }
    let mut options = fixture.options(vec![fixture.manifest()]);
    options.threads = Some(8);
    let report = run(&options).expect("run");
    assert_eq!(report.datasets[0].problems, vec![]);
    assert_eq!(report.datasets[0].verified, 42);
}
