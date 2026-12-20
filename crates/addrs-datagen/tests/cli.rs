//! `datagen adopt` as a program: exit status and report on the fixture.

use std::fs;
use std::path::Path;
use std::process::Command;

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

#[test]
fn adopt_exit_status_and_report() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/adopt");
    let tmp = tempfile::tempdir().expect("tempdir");
    let raw = tmp.path().join("raw");
    let work = tmp.path().join("work");
    copy_dir(&fixture.join("raw"), &raw);
    fs::create_dir(&work).expect("work dir");
    // Relative to ADDRS_RAW_DIR: the command line never names the root.
    let manifest = Path::new("demo/sample/2026-01-01/_manifest.json");

    let adopt = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_datagen"));
        // A folder with no .env above it, so only these settings apply.
        cmd.current_dir(tmp.path())
            .env("ADDRS_RAW_DIR", &raw)
            .env("ADDRS_WORK_DIR", &work)
            .arg("adopt")
            .arg("--sources")
            .arg(fixture.join("sources.toml"))
            .arg("--manifest")
            .arg(manifest);
        cmd.output().expect("run datagen")
    };

    let ok = adopt();
    let stdout = String::from_utf8_lossy(&ok.stdout);
    assert!(
        ok.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert!(
        stdout.contains("demo/sample/2026-01-01: adopted"),
        "{stdout}"
    );
    assert!(
        work.join("sources/demo/sample/2026-01-01/manifest.toml")
            .is_file()
    );

    fs::remove_file(raw.join("demo/sample/2026-01-01/alpha.csv")).expect("remove");
    let failed = adopt();
    let stdout = String::from_utf8_lossy(&failed.stdout);
    assert!(!failed.status.success());
    assert!(stdout.contains("error: alpha.csv: missing"), "{stdout}");
    assert!(
        String::from_utf8_lossy(&failed.stderr).contains("1 dataset(s) not adopted"),
        "{}",
        String::from_utf8_lossy(&failed.stderr)
    );
}
