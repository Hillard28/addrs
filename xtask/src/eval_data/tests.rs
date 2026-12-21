//! Tests on a dummy download: a made-up archive and CSV served over
//! `file://` URLs from a temporary directory. Nothing is fetched from the
//! network.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

use super::list::EvalList;
use super::manifest::EvalManifest;
use super::tools::{self, check_member, date_from_days, file_url};
use super::{Options, PinMode, Summary, run};

/// A source directory with a dummy model archive and test CSV, a list
/// pointing at them, and an empty eval directory.
struct Fixture {
    _tmp: TempDir,
    source: PathBuf,
    list: PathBuf,
    eval: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let tmp = TempDir::new().expect("temp dir");
        let source = tmp.path().join("source");
        let eval = tmp.path().join("eval");
        fs::create_dir_all(source.join("model/address_parser")).expect("model dir");
        fs::write(
            source.join("model/address_parser/weights.dat"),
            "dummy weights\n",
        )
        .expect("weights");
        make_archive(
            &source.join("model"),
            "address_parser",
            &source.join("parser.tar.gz"),
        );
        fs::write(source.join("test_data.csv"), "id,address\n1,dummy\n").expect("csv");

        let list = tmp.path().join("eval-data.toml");
        let text = format!(
            r#"format = 1

[[set]]
id = "dummy-model"
name = "Dummy model"
homepage = "https://example.org/model"
version = "v1"
license = "Made up for tests."

[[set.file]]
name = "parser.tar.gz"
version = "v1"
url = "{}"
unpack = true

[[set]]
id = "dummy-test"
name = "Dummy test set"
homepage = "https://example.org/test"
version = "v2"
license = "Made up for tests."

[[set.file]]
name = "test_data.csv"
version = "v2"
url = "{}"
"#,
            file_url(&source.join("parser.tar.gz")),
            file_url(&source.join("test_data.csv")),
        );
        fs::write(&list, text).expect("list");
        Self {
            _tmp: tmp,
            source,
            list,
            eval,
        }
    }

    fn run(&self, mode: PinMode) -> anyhow::Result<Summary> {
        run(&Options {
            list: self.list.clone(),
            eval_dir: self.eval.clone(),
            mode,
            libpostal_src: None,
        })
    }

    fn list(&self) -> EvalList {
        EvalList::load(&self.list).expect("list loads")
    }

    fn manifest(&self) -> EvalManifest {
        EvalManifest::load(&self.eval.join("manifest.toml"))
            .expect("manifest loads")
            .expect("manifest exists")
    }
}

fn make_archive(dir: &Path, member: &str, out: &Path) {
    let status = Command::new("tar")
        .arg("-czf")
        .arg(out)
        .arg("-C")
        .arg(dir)
        .arg(member)
        .status()
        .expect("tar runs");
    assert!(status.success(), "tar could not build the fixture archive");
}

fn summary(present: usize, downloaded: usize, pinned: usize, installed: usize) -> Summary {
    Summary {
        present,
        downloaded,
        pinned,
        installed,
    }
}

#[test]
fn refuses_unpinned_files_without_pin() {
    let fx = Fixture::new();
    let err = fx
        .run(PinMode::Check)
        .expect_err("unpinned files are refused");
    let msg = format!("{err:#}");
    assert!(msg.contains("dummy-model/parser.tar.gz"), "{msg}");
    assert!(msg.contains("--pin"), "{msg}");
    assert!(!fx.eval.join("manifest.toml").exists());
}

#[test]
fn pin_records_hashes_and_installs() {
    let fx = Fixture::new();
    assert_eq!(fx.run(PinMode::Pin).expect("pin runs"), summary(0, 0, 2, 2));

    let list = fx.list();
    let csv = list.sets[1].files[0].pin().expect("csv pinned");
    let (sha256, size) = tools::hash_file(&fx.source.join("test_data.csv")).expect("hash");
    assert_eq!((csv.sha256, csv.size), (sha256, size));
    assert_eq!(csv.retrieved, tools::today());
    assert!(list.sets[0].files[0].pin().is_some());

    // Archives are unpacked, other files copied.
    assert_eq!(
        fs::read_to_string(fx.eval.join("dummy-model/address_parser/weights.dat"))
            .expect("unpacked"),
        "dummy weights\n"
    );
    assert!(fx.eval.join("dummy-test/test_data.csv").is_file());
    assert!(
        fx.eval
            .join("downloads/dummy-model/parser.tar.gz")
            .is_file()
    );

    let manifest = fx.manifest();
    assert_eq!(manifest.sets.len(), 2);
    let model = &manifest.sets[0];
    assert_eq!(model.dir, "dummy-model");
    assert_eq!(model.license, "Made up for tests.");
    assert_eq!(model.files[0].path, "downloads/dummy-model/parser.tar.gz");
    assert!(model.files[0].unpacked);
    assert_eq!(manifest.sets[1].files[0].version, "v2");
}

#[test]
fn reruns_skip_matching_files() {
    let fx = Fixture::new();
    fx.run(PinMode::Pin).expect("pin runs");
    // With the sources gone, a rerun must not need them.
    fs::remove_dir_all(&fx.source).expect("remove sources");
    assert_eq!(
        fx.run(PinMode::Check).expect("check runs"),
        summary(2, 0, 0, 0)
    );
    assert_eq!(
        fx.run(PinMode::Pin).expect("pin reruns"),
        summary(2, 0, 0, 0)
    );
}

#[test]
fn pinned_list_is_not_rewritten_by_a_check() {
    let fx = Fixture::new();
    fx.run(PinMode::Pin).expect("pin runs");
    let before = fs::read(&fx.list).expect("list");
    fx.run(PinMode::Check).expect("check runs");
    assert_eq!(fs::read(&fx.list).expect("list"), before);
}

#[test]
fn damaged_downloads_are_fetched_again() {
    let fx = Fixture::new();
    fx.run(PinMode::Pin).expect("pin runs");
    fs::write(
        fx.eval.join("downloads/dummy-test/test_data.csv"),
        "damaged",
    )
    .expect("damage");
    assert_eq!(
        fx.run(PinMode::Check).expect("check runs"),
        summary(1, 1, 0, 1)
    );
    assert_eq!(
        fs::read_to_string(fx.eval.join("dummy-test/test_data.csv")).expect("csv"),
        "id,address\n1,dummy\n"
    );
}

#[test]
fn missing_install_is_rebuilt() {
    let fx = Fixture::new();
    fx.run(PinMode::Pin).expect("pin runs");
    fs::remove_dir_all(fx.eval.join("dummy-model")).expect("remove install");
    assert_eq!(
        fx.run(PinMode::Check).expect("check runs"),
        summary(2, 0, 0, 1)
    );
    assert!(
        fx.eval
            .join("dummy-model/address_parser/weights.dat")
            .is_file()
    );
}

#[test]
fn changed_source_is_refused_until_repin() {
    let fx = Fixture::new();
    fx.run(PinMode::Pin).expect("pin runs");
    let pinned = fs::read(&fx.list).expect("list");

    fs::write(fx.source.join("test_data.csv"), "id,address\n1,changed\n").expect("change");
    fs::remove_file(fx.eval.join("downloads/dummy-test/test_data.csv")).expect("remove download");

    for mode in [PinMode::Check, PinMode::Pin] {
        let err = fx.run(mode).expect_err("a changed source is refused");
        let msg = format!("{err:#}");
        assert!(msg.contains("--repin"), "{msg}");
        assert_eq!(
            fs::read(&fx.list).expect("list"),
            pinned,
            "{mode:?} kept the hash"
        );
        assert!(
            !fx.eval
                .join("downloads/dummy-test/test_data.csv.part")
                .exists()
        );
    }

    assert_eq!(
        fx.run(PinMode::Repin).expect("repin runs"),
        summary(0, 0, 1, 2)
    );
    let (sha256, _) = tools::hash_file(&fx.source.join("test_data.csv")).expect("hash");
    assert_eq!(
        fx.list().sets[1].files[0].sha256.as_deref(),
        Some(sha256.as_str())
    );
    assert_eq!(fx.manifest().sets[1].files[0].sha256, sha256);
    assert_eq!(
        fs::read_to_string(fx.eval.join("dummy-test/test_data.csv")).expect("csv"),
        "id,address\n1,changed\n"
    );
}

#[test]
fn failed_download_leaves_no_partial_file() {
    let fx = Fixture::new();
    fs::remove_file(fx.source.join("test_data.csv")).expect("remove source");
    let err = fx.run(PinMode::Pin).expect_err("missing source fails");
    assert!(
        format!("{err:#}").contains("dummy-test/test_data.csv"),
        "{err:#}"
    );
    assert!(
        !fx.eval
            .join("downloads/dummy-test/test_data.csv.part")
            .exists()
    );
    // The model was pinned before the failure, and stays pinned.
    assert!(fx.list().sets[0].files[0].pin().is_some());
    assert!(fx.list().sets[1].files[0].pin().is_none());
}

#[test]
fn libpostal_commit_is_carried_forward() {
    let fx = Fixture::new();
    fx.run(PinMode::Pin).expect("pin runs");
    let path = fx.eval.join("manifest.toml");
    let mut manifest = fx.manifest();
    manifest.libpostal = Some(super::manifest::Libpostal {
        description: super::manifest::Libpostal::describe("1.1.4", "master", &"0".repeat(40)),
        version: "1.1.4".to_owned(),
        built_from: "master".to_owned(),
        commit: "0".repeat(40),
        modified: false,
        recorded: date_from_days(0),
    });
    manifest.save(&path).expect("save");
    fx.run(PinMode::Check).expect("check runs");
    assert_eq!(fx.manifest().libpostal, manifest.libpostal);
}

#[test]
fn committed_list_is_valid_and_round_trips() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../configs/eval-data.toml");
    let text = fs::read_to_string(&path).expect("committed list");
    let list = EvalList::parse(&text).expect("committed list is valid");
    assert_eq!(
        list.render().expect("renders"),
        text,
        "--pin would reformat it"
    );
    for set in &list.sets {
        for file in &set.files {
            assert!(file.url.starts_with("https://"), "{}", file.url);
        }
    }
}

#[test]
fn list_validation() {
    let base = r#"format = 1

[[set]]
id = "a"
name = "A"
homepage = "https://example.org"
version = "v1"
license = "L"

[[set.file]]
name = "f.csv"
version = "v1"
url = "https://example.org/f.csv"
"#;
    EvalList::parse(base).expect("base is valid");
    let cases = [
        ("format = 1", "format = 2", "format"),
        ("id = \"a\"", "id = \"A\"", "id must be"),
        ("id = \"a\"", "id = \"downloads\"", "reserved"),
        ("id = \"a\"", "id = \"test-sets\"", "reserved"),
        ("name = \"f.csv\"", "name = \"../f.csv\"", "plain file name"),
        ("name = \"f.csv\"", "name = \"..\"", "plain file name"),
        ("url = \"https", "url = \"http", "https://"),
        ("license = \"L\"", "license = \" \"", "license is empty"),
        (
            "url = \"https://example.org/f.csv\"",
            "url = \"https://example.org/f.csv\"\nunpack = true",
            ".tar.gz",
        ),
        (
            "url = \"https://example.org/f.csv\"",
            "url = \"https://example.org/f.csv\"\nsha256 = \"00\"\nsize = 1\nretrieved = 2026-12-20",
            "64 lowercase hex",
        ),
        (
            "url = \"https://example.org/f.csv\"",
            "url = \"https://example.org/f.csv\"\nsize = 1",
            "together",
        ),
        (
            "license = \"L\"",
            "license = \"L\"\nextra = 1",
            "unknown field",
        ),
    ];
    for (from, to, expected) in cases {
        let text = base.replacen(from, to, 1);
        let err = EvalList::parse(&text).expect_err(to);
        let msg = format!("{err:#}");
        assert!(msg.contains(expected), "{to}: {msg}");
    }
    let pinned = base.replacen(
        "url = \"https://example.org/f.csv\"",
        &format!(
            "url = \"https://example.org/f.csv\"\nsha256 = \"{}\"\nsize = 1\nretrieved = 2026-12-20T10:00:00",
            "a".repeat(64)
        ),
        1,
    );
    let msg = format!("{:#}", EvalList::parse(&pinned).expect_err("datetime"));
    assert!(msg.contains("plain date"), "{msg}");
    let twice = format!("{base}\n{}", &base[base.find("[[set]]").expect("set")..]);
    let msg = format!("{:#}", EvalList::parse(&twice).expect_err("duplicate set"));
    assert!(msg.contains("listed twice"), "{msg}");
}

#[test]
fn archive_member_checks() {
    for ok in ["address_parser/", "./address_parser/a.dat", "a/b..c/d"] {
        check_member(ok).expect(ok);
    }
    for bad in [
        "/etc/passwd",
        "\\x",
        "C:/x",
        "../x",
        "a/../../x",
        "a\\..\\x",
        "a\nb",
    ] {
        assert!(check_member(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn dates_from_days() {
    for (days, date) in [
        (0, "1970-01-01"),
        (59, "1970-03-01"),
        (11_016, "2000-02-29"),
        (20_807, "2026-12-20"),
        (-1, "1969-12-31"),
    ] {
        assert_eq!(date_from_days(days).to_string(), date, "{days}");
    }
}

#[test]
fn libpostal_checkout_is_recorded() {
    let fx = Fixture::new();
    let repo = fx.source.join("libpostal");
    fs::create_dir(&repo).expect("repo dir");
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
            .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
            .args(args)
            .status()
            .expect("git runs");
        assert!(status.success(), "git {args:?}");
    };
    git(&["init", "--quiet", "--initial-branch=master"]);
    fs::write(
        repo.join("configure.ac"),
        "AC_PREREQ([2.69])\n\nm4_define([LIBPOSTAL_VERSION], [1.1.4])\nAC_INIT([libpostal], LIBPOSTAL_VERSION)\n",
    )
    .expect("configure.ac");
    git(&["add", "configure.ac"]);
    git(&["commit", "--quiet", "-m", "init"]);

    let opts = |mode| Options {
        list: fx.list.clone(),
        eval_dir: fx.eval.clone(),
        mode,
        libpostal_src: Some(repo.clone()),
    };
    run(&opts(PinMode::Pin)).expect("pin runs");
    let recorded = fx.manifest().libpostal.expect("libpostal recorded");
    assert_eq!(recorded.commit.len(), 40);
    assert_eq!(recorded.version, "1.1.4");
    assert_eq!(recorded.built_from, "master");
    assert_eq!(
        recorded.description,
        format!(
            "libpostal 1.1.4 (built from master, commit {})",
            recorded.commit
        )
    );
    assert!(!recorded.modified);

    git(&["tag", "v1.1.4"]);
    fs::write(
        repo.join("configure.ac"),
        "m4_define([LIBPOSTAL_VERSION], [1.1.4])\n# changed\n",
    )
    .expect("modify");
    run(&opts(PinMode::Check)).expect("check runs");
    let recorded = fx.manifest().libpostal.expect("libpostal recorded");
    assert_eq!(recorded.built_from, "tag v1.1.4");
    assert_eq!(
        recorded.description,
        format!(
            "libpostal 1.1.4 (built from tag v1.1.4, commit {})",
            recorded.commit
        )
    );
    assert!(recorded.modified);
}

#[test]
fn configure_version_is_read() {
    use super::tools::configure_version;
    assert_eq!(
        configure_version("x\nm4_define([LIBPOSTAL_VERSION], [1.1.4])\n").as_deref(),
        Some("1.1.4")
    );
    assert_eq!(configure_version("m4_define([OTHER], [1.0])\n"), None);
    assert_eq!(
        configure_version("m4_define([LIBPOSTAL_VERSION], [])\n"),
        None
    );
    assert_eq!(
        configure_version("m4_define([LIBPOSTAL_VERSION], [1.1.4; rm])\n"),
        None
    );
}
