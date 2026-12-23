//! The stage runner, on two toy stages: `ingest demo/names` reads a dataset,
//! and `write examples` reads its output and every other kind of input.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use addrs_datagen::parquet_table::{Sizes, Table};
use addrs_datagen::stage::testing::check_stage;
use addrs_datagen::stage::{
    Dataset, DatasetFile, DatasetLicense, FILE_NAME, Inputs, Outcome, Output, Progress, Root,
    Roots, RunSettings, Runner, Seed, Stage, StageManifest, StageReport,
};
use arrow::array::{Array as _, AsArray as _, Int64Array, RecordBatch, StringArray};
use arrow::datatypes::{DataType, Field, Schema};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

const DATASET: &str = "demo/names/2026-01-01";
const NAMES: &str = "ingest/demo/names/2026-01-01";
const EXAMPLES: &str = "write/examples";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/stage-runner")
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

/// SHA-256 of a text, by way of the public digest: its input is one line per
/// file, so this is only good for telling contents apart.
fn fingerprint(contents: &str) -> String {
    addrs_datagen::stage::digest([("contents", contents)])
}

fn text(name: &str, null: bool) -> Field {
    Field::new(name, DataType::Utf8, null)
}

fn table(name: &str, fields: Vec<Field>) -> Table {
    Table {
        name: name.to_owned(),
        format: 1,
        label_set: None,
        schema: Arc::new(Schema::new(fields)),
        sizes: Sizes {
            row_group_rows: 2,
            file_row_groups: 1,
        },
    }
}

/// Reads the dataset's CSV file into a table.
#[derive(Clone)]
struct Names {
    license: DatasetLicense,
    /// Stands in for the hash in the adopted manifest.
    sha256: String,
    revision: u32,
}

impl Names {
    fn new(roots: &Roots) -> Self {
        let raw = roots.raw.as_ref().expect("raw root");
        let csv = fs::read_to_string(raw.join(DATASET).join("names.csv")).expect("fixture");
        Self {
            license: DatasetLicense::Fixed("CC0-1.0".to_owned()),
            sha256: fingerprint(&csv),
            revision: 1,
        }
    }
}

impl Stage for Names {
    fn name(&self) -> String {
        "ingest demo/names".to_owned()
    }

    fn folder(&self) -> String {
        NAMES.to_owned()
    }

    fn revision(&self) -> u32 {
        self.revision
    }

    fn inputs(&self, inputs: &mut Inputs<'_>) -> anyhow::Result<()> {
        inputs.add_dataset(Dataset {
            id: DATASET.to_owned(),
            license: self.license.clone(),
            files: vec![DatasetFile {
                path: format!("{DATASET}/names.csv"),
                sha256: self.sha256.clone(),
            }],
        })
    }

    fn run(&self, inputs: &Inputs<'_>, output: &Output<'_>) -> anyhow::Result<()> {
        let csv = fs::read_to_string(inputs.dataset_file(DATASET, "names.csv")?)?;
        assert_eq!(inputs.dataset_files(DATASET)?.len(), 1);
        let rows: Vec<(&str, &str)> = csv
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once(','))
            .collect();
        let fields = vec![
            text("dataset", false),
            text("license", false),
            Field::new("line", DataType::Int64, false),
            text("name", true),
            text("country", false),
        ];
        let table = table("names", fields);
        let schema = table.schema.clone();
        let mut writer = output.table(table)?;
        let count = rows.len();
        writer.write(&RecordBatch::try_new(
            schema,
            vec![
                Arc::new(StringArray::from(vec![DATASET; count])),
                Arc::new(StringArray::from(vec!["CC0-1.0"; count])),
                Arc::new(Int64Array::from_iter_values((2..).take(count))),
                Arc::new(StringArray::from_iter(
                    rows.iter()
                        .map(|(name, _)| Some(*name).filter(|n| !n.is_empty())),
                )),
                Arc::new(StringArray::from_iter_values(
                    rows.iter().map(|(_, country)| country),
                )),
            ],
        )?)?;
        writer.finish()?;
        Ok(())
    }
}

/// How [`Examples`] misbehaves, after it has written its table.
#[derive(Clone, Copy, PartialEq)]
enum Fault {
    Error,
    Panic,
    UnfinishedTable,
    OwnManifest,
    /// Changes an input that was opened by path.
    ChangesInput,
    /// Changes an input that was read into memory.
    ChangesConfig,
    /// Opens a file it did not name.
    UnnamedInput,
}

#[derive(Clone)]
struct Examples {
    roots: Roots,
    revision: u32,
    seed: i64,
    separator: &'static str,
    fault: Option<Fault>,
}

impl Examples {
    fn new(roots: &Roots) -> Self {
        Self {
            roots: roots.clone(),
            revision: 1,
            seed: 1,
            separator: ", ",
            fault: None,
        }
    }

    fn with(roots: &Roots, fault: Fault) -> Self {
        Self {
            fault: Some(fault),
            ..Self::new(roots)
        }
    }
}

impl Stage for Examples {
    fn name(&self) -> String {
        "write examples".to_owned()
    }

    fn folder(&self) -> String {
        EXAMPLES.to_owned()
    }

    fn revision(&self) -> u32 {
        self.revision
    }

    fn seeds(&self) -> BTreeMap<String, Seed> {
        let seed = Seed::try_from(self.seed).expect("a valid seed");
        BTreeMap::from([("order".to_owned(), seed)])
    }

    fn parameters(&self) -> toml::Table {
        toml::Table::from_iter([("separator".to_owned(), self.separator.into())])
    }

    fn inputs(&self, inputs: &mut Inputs<'_>) -> anyhow::Result<()> {
        inputs.add_stage(NAMES, "ingest demo/names")?;
        inputs.add_file(Root::Repository, "configs/toy.toml")?;
        inputs.add_folder(Root::Repository, "templates")?;
        inputs.add_file_by_path(Root::Eval, "held-out.txt")?;
        inputs.add_values(Root::Repository, "configs/toy-values.toml", |bytes| {
            let values: toml::Table = toml::from_str(str::from_utf8(bytes)?)?;
            Ok(fingerprint(&values["skip"].to_string()))
        })
    }

    fn run(&self, inputs: &Inputs<'_>, output: &Output<'_>) -> anyhow::Result<()> {
        if self.fault == Some(Fault::ChangesConfig) {
            let config = self.roots.repository.join("configs/toy.toml");
            fs::write(config, "upper = true\n")?;
        }
        let config = inputs.file(Root::Repository, "configs/toy.toml")?;
        let config: toml::Table = toml::from_str(str::from_utf8(config)?)?;
        let upper = config["upper"].as_bool() == Some(true);
        let values = inputs.file(Root::Repository, "configs/toy-values.toml")?;
        let values: toml::Table = toml::from_str(str::from_utf8(values)?)?;
        let skip = values["skip"]["countries"].as_array().expect("a list");
        let held_out = fs::read_to_string(inputs.file_path(Root::Eval, "held-out.txt")?)?;

        let mut rows = Vec::new();
        let mut excluded = 0;
        for part in inputs.stage_table(NAMES, "names")? {
            for batch in ParquetRecordBatchReaderBuilder::try_new(File::open(part)?)?.build()? {
                let batch = batch?;
                let license = batch["license"].as_string::<i32>();
                let name = batch["name"].as_string::<i32>();
                let country = batch["country"].as_string::<i32>();
                for row in 0..batch.num_rows() {
                    let skipped = skip.iter().any(|s| s.as_str() == Some(country.value(row)));
                    let held = held_out.lines().any(|held| held == name.value(row));
                    if skipped || held || name.is_null(row) {
                        excluded += 1;
                        continue;
                    }
                    let name = match upper {
                        true => name.value(row).to_uppercase(),
                        false => name.value(row).to_owned(),
                    };
                    for (_, template) in inputs.folder(Root::Repository, "templates")? {
                        let street = str::from_utf8(template)?.replace("{name}", &name);
                        let example = format!("{street}{}{}", self.separator, country.value(row));
                        rows.push((license.value(row).to_owned(), example));
                    }
                }
            }
        }
        let table = table(
            "examples",
            vec![text("license", false), text("text", false)],
        );
        let schema = table.schema.clone();
        let mut writer = output.table(table)?;
        writer.write(&RecordBatch::try_new(
            schema,
            vec![
                Arc::new(StringArray::from_iter_values(rows.iter().map(|r| &r.0))),
                Arc::new(StringArray::from_iter_values(rows.iter().map(|r| &r.1))),
            ],
        )?)?;
        if self.fault == Some(Fault::UnfinishedTable) {
            return Ok(());
        }
        writer.finish()?;
        output.file("report.toml", format!("excluded = {excluded}\n").as_bytes())?;
        match self.fault {
            Some(Fault::Error) => anyhow::bail!("made to fail"),
            Some(Fault::Panic) => panic!("made to panic"),
            Some(Fault::OwnManifest) => output.file(FILE_NAME, b"")?,
            Some(Fault::ChangesInput) => {
                fs::write(inputs.file_path(Root::Eval, "held-out.txt")?, "High\n")?;
            }
            Some(Fault::UnnamedInput) => {
                inputs.file(Root::Repository, "configs/other.toml")?;
            }
            _ => {}
        }
        Ok(())
    }
}

/// A copy of the fixture's inputs and an empty work folder.
struct Bench {
    _dir: tempfile::TempDir,
    roots: Roots,
}

impl Bench {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        copy_dir(&fixtures().join("input"), dir.path());
        let work = dir.path().join("work");
        fs::create_dir(&work).expect("work dir");
        Self {
            roots: Roots {
                work,
                repository: dir.path().join("repository"),
                raw: Some(dir.path().join("raw")),
                eval: Some(dir.path().join("eval")),
            },
            _dir: dir,
        }
    }

    /// With the first stage's output in place.
    fn with_names() -> Self {
        let bench = Self::new();
        bench.run(&Names::new(&bench.roots)).expect("names");
        bench
    }

    /// With the output of both stages in place.
    fn with_examples() -> Self {
        let bench = Self::with_names();
        bench.run(&Examples::new(&bench.roots)).expect("examples");
        bench
    }

    /// One command: takes the lock, runs the stage, releases the lock.
    fn run(&self, stage: &dyn Stage) -> anyhow::Result<StageReport> {
        Runner::open(self.roots.clone(), false)?.run(stage)
    }

    fn output(&self) -> PathBuf {
        self.roots.work.join(EXAMPLES)
    }

    fn beside(&self, name: &str) -> PathBuf {
        self.roots.work.join("write").join(name)
    }

    fn write(&self, root: &Path, path: &str, contents: &str) {
        fs::write(root.join(path), contents).expect("write input");
    }

    /// Every file in the work folder and its bytes.
    fn snapshot(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk(folder: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for entry in fs::read_dir(folder).expect("list") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    files.insert(path.clone(), Vec::new());
                    walk(&path, files);
                } else if path.file_name().is_some_and(|name| name != ".datagen.lock") {
                    files.insert(path.clone(), fs::read(&path).expect("read"));
                }
            }
        }
        let mut files = BTreeMap::new();
        walk(&self.roots.work, &mut files);
        files
    }
}

fn reasons(report: &StageReport) -> &[String] {
    match &report.outcome {
        Outcome::Ran { reasons } => reasons,
        Outcome::Skipped => panic!("{} was skipped", report.stage),
    }
}

fn error(result: anyhow::Result<StageReport>) -> String {
    format!("{:#}", result.expect_err("the stage fails"))
}

// Expected output.

#[test]
fn toy_stages_write_their_expected_output() {
    let bench = Bench::new();
    let expected = fixtures().join("expected");
    check_stage(&Names::new(&bench.roots), "basic", &bench.roots, &expected).expect("names");
    check_stage(
        &Examples::new(&bench.roots),
        "basic",
        &bench.roots,
        &expected,
    )
    .expect("examples");
}

#[test]
fn stage_toml() {
    let bench = Bench::with_examples();
    for (name, folder) in [("names", NAMES), ("examples", EXAMPLES)] {
        let text = fs::read_to_string(bench.roots.work.join(folder).join(FILE_NAME));
        let text = text.expect("stage.toml");
        // The temporary folder is outside any repository.
        assert!(!text.contains("commit") && text.contains("dirty = true"));
        insta::assert_snapshot!(format!("stage_toml_{name}"), without_bytes(&text));
    }
}

/// Leaves out hashes and sizes: Parquet bytes may change with the parquet
/// crate.
fn without_bytes(text: &str) -> String {
    text.lines()
        .map(|line| match line.split_once(" = ") {
            Some((key, _)) if key.ends_with("sha256") || key == "size" => {
                format!("{key} = ...\n")
            }
            _ => format!("{line}\n"),
        })
        .collect()
}

/// The digest is what the spec's own command prints.
#[cfg(target_os = "linux")]
#[test]
fn outputs_digest_is_sha256sums() {
    let bench = Bench::with_examples();
    let output = Command::new("bash")
        .current_dir(bench.output())
        .args([
            "-c",
            r"find . -type f ! -path ./stage.toml -printf '%P\n' | LC_ALL=C sort \
              | xargs -d '\n' sha256sum | sha256sum",
        ])
        .output()
        .expect("bash");
    let digest = String::from_utf8(output.stdout).expect("UTF-8");
    let manifest = StageManifest::load(&bench.output()).expect("stage.toml");
    assert_eq!(digest.split(' ').next(), Some(&*manifest.outputs_sha256));
}

#[test]
fn runs_in_two_work_folders_are_byte_identical() {
    let (a, b) = (Bench::with_examples(), Bench::with_examples());
    let contents = |bench: &Bench| -> Vec<_> { bench.snapshot().into_values().collect() };
    assert!(contents(&a) == contents(&b));
}

// Skipping.

#[test]
fn a_second_run_skips() {
    let bench = Bench::with_examples();
    let before = bench.snapshot();
    let names = bench.run(&Names::new(&bench.roots)).expect("names");
    let examples = bench.run(&Examples::new(&bench.roots)).expect("examples");
    assert_eq!(names.outcome, Outcome::Skipped);
    assert_eq!(examples.outcome, Outcome::Skipped);
    // The report still gives the size of what is there.
    assert_eq!((names.files, names.rows()), (3, 5));
    assert!(names.bytes > 0);
    assert!(bench.snapshot() == before);
}

#[test]
fn reports() {
    let bench = Bench::with_names();
    let stage = Examples::new(&bench.roots);
    let mut ran = bench.run(&stage).expect("runs");
    let mut skipped = bench.run(&stage).expect("skips");
    for report in [&mut ran, &mut skipped] {
        assert!(report.bytes > 0);
        report.bytes = 1_234;
        report.elapsed = Duration::from_millis(1_500);
        // Depends on the file system and on what is installed.
        report.warnings.clear();
    }
    insta::assert_snapshot!(format!("{ran}\n{skipped}"));
}

#[test]
fn force_runs_an_unchanged_stage() {
    let bench = Bench::with_examples();
    let before = bench.snapshot();
    let mut runner = Runner::open(bench.roots.clone(), true).expect("open");
    let report = runner.run(&Examples::new(&bench.roots)).expect("runs");
    assert_eq!(reasons(&report), ["--force"]);
    assert!(bench.snapshot() == before);
}

#[test]
fn any_change_that_counts_runs_the_stage_again() {
    type Change = fn(&Bench, &mut Examples);
    let changes: &[(&str, Change)] = &[
        ("input.file repository:configs/toy.toml: changed", |b, _| {
            // Only a comment. Files count by their bytes.
            b.write(&b.roots.repository, "configs/toy.toml", "upper = false\n");
        }),
        ("input.folder repository:templates: changed", |b, _| {
            b.write(&b.roots.repository, "templates/lane.txt", "{name} Lane");
        }),
        ("input.folder repository:templates: changed", |b, _| {
            fs::remove_file(b.roots.repository.join("templates/street.txt")).expect("remove");
        }),
        ("input.file eval:held-out.txt: changed", |b, _| {
            b.write(b.roots.eval.as_ref().expect("eval"), "held-out.txt", "");
        }),
        (
            "input.values repository:configs/toy-values.toml: changed",
            |b, _| {
                let values = "[skip]\ncountries = []\n";
                b.write(&b.roots.repository, "configs/toy-values.toml", values);
            },
        ),
        ("seeds order: 1 -> 2", |_, stage| stage.seed = 2),
        ("parameters separator: \", \" -> \" \"", |_, stage| {
            stage.separator = " ";
        }),
        ("revision: 1 -> 2", |_, stage| stage.revision = 2),
        (
            "the earlier output can't be used: report.toml is missing",
            |b, _| fs::remove_file(b.output().join("report.toml")).expect("remove"),
        ),
        (
            "the earlier output can't be used: report.toml has 1 bytes, not 13",
            |b, _| b.write(&b.output(), "report.toml", "x"),
        ),
        (
            "the earlier output can't be used: its stage.toml has format 2, not 1",
            |b, _| b.write(&b.output(), FILE_NAME, "format = 2\nnew = true\n"),
        ),
        ("there is no earlier output", |b, _| {
            fs::remove_file(b.output().join(FILE_NAME)).expect("remove");
        }),
    ];
    for (reason, change) in changes {
        let bench = Bench::with_examples();
        let mut stage = Examples::new(&bench.roots);
        change(&bench, &mut stage);
        let report = bench.run(&stage).expect("runs");
        assert_eq!(reasons(&report), [*reason]);
        let report = bench.run(&stage).expect("skips");
        assert_eq!(report.outcome, Outcome::Skipped, "{reason}");
    }
}

#[test]
fn a_change_left_out_of_a_values_hash_does_not_count() {
    let bench = Bench::with_examples();
    let values = "[note]\ntext = \"other\"\n[skip]\ncountries = [\"FR\"]\n";
    bench.write(&bench.roots.repository, "configs/toy-values.toml", values);
    let report = bench.run(&Examples::new(&bench.roots)).expect("skips");
    assert_eq!(report.outcome, Outcome::Skipped);
}

#[test]
fn a_dataset_counts_by_files_and_license() {
    let bench = Bench::with_names();
    let names = Names::new(&bench.roots);
    for changed in [
        Names {
            sha256: "0".repeat(64),
            ..names.clone()
        },
        Names {
            license: DatasetLicense::PerRecord,
            ..names.clone()
        },
    ] {
        let report = bench.run(&changed).expect("runs");
        assert_eq!(
            reasons(&report),
            [format!("input.dataset {DATASET}: changed")]
        );
        bench.run(&names).expect("back to the first output");
    }
}

#[test]
fn an_upstream_stage_counts_by_its_output() {
    let bench = Bench::with_examples();
    let mut names = Names::new(&bench.roots);
    let examples = Examples::new(&bench.roots);

    // Runs again and writes the same files: nothing changes downstream.
    names.revision = 2;
    bench.run(&names).expect("runs");
    let report = bench.run(&examples).expect("skips");
    assert_eq!(report.outcome, Outcome::Skipped);

    let raw = bench.roots.raw.as_ref().expect("raw");
    bench.write(&raw.join(DATASET), "names.csv", "name,country\nLow,GB\n");
    bench.run(&Names::new(&bench.roots)).expect("runs");
    let report = bench.run(&examples).expect("runs");
    assert_eq!(reasons(&report), [format!("input.stage {NAMES}: changed")]);
}

#[test]
fn a_missing_or_damaged_upstream_names_the_stage_to_run() {
    let bench = Bench::new();
    let stage = Examples::new(&bench.roots);
    let message = error(bench.run(&stage));
    assert!(message.contains("no stage.toml"), "{message}");
    assert!(
        message.contains("run `ingest demo/names` first"),
        "{message}"
    );

    bench.run(&Names::new(&bench.roots)).expect("names");
    let part = "names/part-00001.zstd.parquet";
    fs::remove_file(bench.roots.work.join(NAMES).join(part)).expect("remove");
    let message = error(bench.run(&stage));
    assert!(
        message.contains(&format!("{part} is missing; run `ingest")),
        "{message}"
    );
}

// Failures.

#[test]
fn a_failure_leaves_nothing_behind() {
    for fault in [
        Fault::Error,
        Fault::Panic,
        Fault::UnfinishedTable,
        Fault::OwnManifest,
        Fault::ChangesInput,
        Fault::UnnamedInput,
    ] {
        // Without an earlier output, and with one that is out of date.
        for bench in [Bench::with_names(), Bench::with_examples()] {
            let mut stage = Examples::with(&bench.roots, fault);
            stage.revision = 2;
            let had_output = bench.output().exists();
            let mut before = bench.snapshot();
            // The empty folder the output goes in may stay.
            before.entry(bench.beside("")).or_default();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                bench.run(&stage).map(|_| ())
            }));
            assert!(!matches!(result, Ok(Ok(()))));
            assert!(bench.snapshot() == before);
            assert_eq!(bench.output().exists(), had_output);

            // And the lock is free again.
            bench.run(&Examples::new(&bench.roots)).expect("runs");
        }
    }
}

#[test]
fn an_input_that_was_not_named_can_not_be_opened() {
    let bench = Bench::with_names();
    let message = error(bench.run(&Examples::with(&bench.roots, Fault::UnnamedInput)));
    assert!(
        message.contains("configs/other.toml is not an input file of this stage"),
        "{message}"
    );
}

#[test]
fn a_file_opened_by_path_must_not_change_during_the_stage() {
    let bench = Bench::with_names();
    let message = error(bench.run(&Examples::with(&bench.roots, Fault::ChangesInput)));
    assert!(message.contains("eval:held-out.txt changed"), "{message}");
}

/// The stage gets the bytes that were hashed, so an edit in between can't
/// end up in an output that records the old hash.
#[test]
fn a_config_edited_during_the_stage_counts_the_next_time() {
    let edited = Bench::with_names();
    let changes = Examples::with(&edited.roots, Fault::ChangesConfig);
    edited.run(&changes).expect("runs");
    let unedited = Bench::with_examples();
    let output = |bench: &Bench| StageManifest::load(&bench.output()).expect("stage.toml");
    assert_eq!(output(&edited), output(&unedited));

    let report = edited.run(&Examples::new(&edited.roots)).expect("runs");
    assert_eq!(
        reasons(&report),
        ["input.file repository:configs/toy.toml: changed"]
    );
    assert_ne!(
        output(&edited).outputs_sha256,
        output(&unedited).outputs_sha256
    );
}

// Crashes.

#[test]
fn a_leftover_staging_folder_is_deleted() {
    let bench = Bench::with_examples();
    let before = bench.snapshot();
    let staging = bench.beside(".examples.staging");
    copy_dir(&bench.output(), &staging);
    // Also when the stage itself is skipped.
    let report = bench.run(&Examples::new(&bench.roots)).expect("skips");
    assert_eq!(report.outcome, Outcome::Skipped);
    assert!(bench.snapshot() == before);

    copy_dir(&bench.output(), &staging);
    let mut stage = Examples::new(&bench.roots);
    stage.revision = 2;
    bench.run(&stage).expect("runs");
    assert!(!staging.exists());
}

/// A crash between the two renames.
#[test]
fn a_leftover_old_folder_without_an_output_runs_the_stage_again() {
    let bench = Bench::with_examples();
    let before = bench.snapshot();
    copy_dir(&bench.output(), &bench.beside(".examples.staging"));
    fs::rename(bench.output(), bench.beside(".examples.old")).expect("rename");
    let report = bench.run(&Examples::new(&bench.roots)).expect("runs");
    assert_eq!(reasons(&report), ["there is no earlier output"]);
    assert!(bench.snapshot() == before);
}

/// A crash after both renames, before the earlier output was deleted.
#[test]
fn a_leftover_old_folder_beside_an_output_is_deleted() {
    let bench = Bench::with_examples();
    let before = bench.snapshot();
    copy_dir(&bench.output(), &bench.beside(".examples.old"));
    let report = bench.run(&Examples::new(&bench.roots)).expect("skips");
    assert_eq!(report.outcome, Outcome::Skipped);
    assert!(bench.snapshot() == before);
}

/// Windows can't rename a folder while a file in it is open. The earlier
/// output must then stay as it was.
#[test]
fn an_earlier_output_with_an_open_file() {
    let bench = Bench::with_examples();
    let before = bench.snapshot();
    let mut stage = Examples::new(&bench.roots);
    stage.revision = 2;
    let open = File::open(bench.output().join("report.toml")).expect("open");
    let result = bench.run(&stage);
    if cfg!(windows) {
        let message = error(result);
        assert!(message.contains("is a file in it open?"), "{message}");
        assert!(bench.snapshot() == before);
    } else {
        result.expect("runs");
    }
    drop(open);
    bench.run(&stage).expect("runs or skips");
    let manifest = StageManifest::load(&bench.output()).expect("stage.toml");
    assert_eq!(manifest.revision, 2);
    assert!(!bench.beside(".examples.old").exists());
    assert!(!bench.beside(".examples.staging").exists());
}

// The lock.

const CHILD_WORK: &str = "ADDRS_TEST_LOCKED_WORK";

/// Not a test of its own: [`a_second_datagen_is_refused`] runs it in another
/// process, which exits with an error if the work folder is locked.
#[test]
fn child_process_opens_the_work_folder() {
    if let Some(work) = std::env::var_os(CHILD_WORK) {
        let mut roots = Bench::new().roots;
        roots.repository = PathBuf::from(&work);
        roots.work = PathBuf::from(work);
        Runner::open(roots, false).expect("not locked");
    }
}

#[test]
fn a_second_datagen_is_refused() {
    let bench = Bench::new();
    let other_process = || {
        Command::new(std::env::current_exe().expect("test program"))
            .args([
                "--exact",
                "child_process_opens_the_work_folder",
                "--nocapture",
            ])
            .env(CHILD_WORK, &bench.roots.work)
            .output()
            .expect("start")
    };
    let runner = Runner::open(bench.roots.clone(), false).expect("open");
    let err = Runner::open(bench.roots.clone(), false).expect_err("locked");
    assert!(err.to_string().contains("another datagen is working in"));
    let output = other_process();
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("another datagen is working in"), "{text}");

    drop(runner);
    assert!(other_process().status.success());
    Runner::open(bench.roots.clone(), false).expect("free again");
}

// Clean runs.

fn git(folder: &Path, arguments: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args([
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(arguments)
        .output()
        .expect("git");
    assert!(
        output.status.success(),
        "git {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Makes a folder a git repository with one commit of everything in it.
fn commit_all(folder: &Path) {
    git(folder, &["init", "--quiet", "--initial-branch=main"]);
    git(folder, &["add", "--all"]);
    git(folder, &["commit", "--quiet", "--message=fixture"]);
}

fn settings() -> RunSettings {
    RunSettings {
        profiles: vec!["full".to_owned()],
        seeds: BTreeMap::from([("order".to_owned(), Seed::try_from(1).expect("seed"))]),
        ..RunSettings::default()
    }
}

#[test]
fn a_clean_run_records_its_progress() {
    let bench = Bench::new();
    commit_all(&bench.roots.repository);
    let work = &bench.roots.work;
    let mut runner = Runner::open(bench.roots.clone(), true).expect("open");
    assert!(runner.start_clean_run(settings()).expect("start"));
    let progress = || Progress::load(work).expect("readable").expect("exists");
    assert_eq!(progress().stage, []);

    runner.run(&Names::new(&bench.roots)).expect("names");
    let fails = Examples::with(&bench.roots, Fault::Error);
    runner.run(&fails).expect_err("fails");
    assert_eq!(progress().stage.len(), 1);
    runner.run(&Examples::new(&bench.roots)).expect("examples");
    let recorded = progress();
    let commit = runner.commit().id.clone().expect("a commit");
    assert_eq!(commit.len(), 40);
    assert_eq!(recorded.commit, commit);
    assert_eq!(recorded.profiles, ["full"]);
    let folders: Vec<_> = recorded.stage.iter().map(|s| s.folder.as_str()).collect();
    assert_eq!(folders, [NAMES, EXAMPLES]);
    let manifest = StageManifest::load(&bench.output()).expect("stage.toml");
    assert_eq!((manifest.commit, manifest.dirty), (Some(commit), false));

    runner.finish_clean_run().expect("finish");
    assert_eq!(Progress::load(work).expect("readable"), None);
}

#[test]
fn a_stage_run_by_itself_ends_an_unfinished_clean_run() {
    let bench = Bench::new();
    commit_all(&bench.roots.repository);
    let names = Names::new(&bench.roots);
    let mut runner = Runner::open(bench.roots.clone(), true).expect("open");
    runner.start_clean_run(settings()).expect("start");
    runner.run(&names).expect("names");
    drop(runner);

    // Nothing is written, so the record is still true.
    bench.run(&names).expect("skips");
    assert!(
        Progress::load(&bench.roots.work)
            .expect("readable")
            .is_some()
    );
    bench.run(&Examples::new(&bench.roots)).expect("runs");
    assert_eq!(Progress::load(&bench.roots.work).expect("readable"), None);
}

#[test]
fn a_run_with_uncommitted_changes_is_not_recorded() {
    let bench = Bench::new();
    commit_all(&bench.roots.repository);
    // Untracked is enough.
    bench.write(&bench.roots.repository, "configs/new.toml", "");
    let mut runner = Runner::open(bench.roots.clone(), true).expect("open");
    assert!(runner.commit().dirty);
    assert!(!runner.start_clean_run(settings()).expect("start"));
    assert_eq!(Progress::load(&bench.roots.work).expect("readable"), None);
    drop(runner);

    let mut runner = Runner::open(bench.roots.clone(), false).expect("open");
    runner.start_clean_run(settings()).expect_err("no --force");
}

#[test]
fn outputs_can_be_hashed_again() {
    let bench = Bench::with_examples();
    let runner = Runner::open(bench.roots.clone(), false).expect("open");
    let verify = || runner.verify_outputs(EXAMPLES).expect("verify");
    assert_eq!(verify(), [""; 0]);
    // The same size, so the skip check doesn't notice.
    bench.write(&bench.output(), "report.toml", "excluded = 9\n");
    assert_eq!(verify(), ["report.toml has other contents"]);
}

// The fixture test itself.

/// Expected output of its own, in a repository of its own.
struct Expected {
    dir: tempfile::TempDir,
}

impl Expected {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        copy_dir(
            &fixtures().join("expected/write"),
            &dir.path().join("write"),
        );
        Self { dir }
    }

    fn fixture(&self) -> PathBuf {
        self.dir.path().join("write/examples/r1/basic")
    }

    /// Runs the fixture test on `write examples`, after `change`.
    fn check(&self, fixture: &str, change: impl FnOnce(&mut Examples)) -> Result<(), String> {
        let bench = Bench::with_names();
        let mut stage = Examples::new(&bench.roots);
        change(&mut stage);
        check_stage(&stage, fixture, &bench.roots, self.dir.path())
            .map_err(|err| format!("{err:#}"))
    }
}

#[test]
fn check_stage_catches_a_missed_revision() {
    let expected = Expected::new();
    expected.check("basic", |_| {}).expect("unchanged");
    let message = expected
        .check("basic", |stage| stage.separator = " / ")
        .expect_err("another output");
    assert!(message.contains("examples.jsonl line 1"), "{message}");
    assert!(message.contains("raise the stage's revision"), "{message}");
}

#[test]
fn check_stage_wants_expected_output_for_every_revision_and_fixture() {
    let expected = Expected::new();
    let message = expected
        .check("basic", |stage| stage.revision = 2)
        .expect_err("no r2");
    assert!(message.contains("no expected output at"), "{message}");
    let message = expected.check("other", |_| {}).expect_err("no fixture");
    assert!(message.contains("no expected output at"), "{message}");
}

#[test]
fn check_stage_keeps_expected_output_on_main_final() {
    let expected = Expected::new();
    commit_all(expected.dir.path());
    expected.check("basic", |_| {}).expect("as committed");
    let final_error = |result: Result<(), String>, path: &str| {
        let message = result.expect_err("changed");
        assert!(message.contains("already on main was changed"), "{message}");
        assert!(message.contains(path), "{message}");
    };

    // The output changed, and the expected output was changed to match.
    let jsonl = expected.fixture().join("examples.jsonl");
    let committed = fs::read_to_string(&jsonl).expect("read");
    fs::write(&jsonl, committed.replace(", ", " / ")).expect("write");
    let changed = |stage: &mut Examples| stage.separator = " / ";
    final_error(expected.check("basic", changed), "basic/examples.jsonl");
    // Committing it on a branch doesn't help.
    git(
        expected.dir.path(),
        &["checkout", "--quiet", "-b", "change"],
    );
    git(
        expected.dir.path(),
        &["commit", "--quiet", "--all", "--message=change"],
    );
    final_error(expected.check("basic", changed), "basic/examples.jsonl");
    fs::write(&jsonl, committed).expect("write");
    expected.check("basic", |_| {}).expect("restored");

    // Another fixture is fine, and can change until it is on main.
    let other = expected.fixture().with_file_name("other");
    copy_dir(&expected.fixture(), &other);
    expected.check("other", |_| {}).expect("added");
    // Deleting one that is on main is not.
    fs::remove_dir_all(expected.fixture()).expect("remove");
    final_error(expected.check("other", |_| {}), "basic/report.toml");
}

// Command-line flags.

#[test]
fn stage_flags() {
    #[derive(clap::Parser)]
    struct Cli {
        #[command(flatten)]
        stage: addrs_datagen::stage::StageArgs,
    }
    let cli = <Cli as clap::Parser>::try_parse_from(["x", "--work-dir", "/w", "--force"]);
    let args = cli.expect("flags parse").stage;
    assert_eq!((args.work_dir, args.force), (PathBuf::from("/w"), true));
}

#[test]
fn seeds_are_whole_numbers_from_zero() {
    assert!(Seed::try_from(-1).is_err());
    assert_eq!(
        i64::from(Seed::try_from(i64::MAX).expect("valid")),
        i64::MAX
    );
}
