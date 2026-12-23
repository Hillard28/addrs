//! The fixture test every stage needs (docs/spec/manifest.md, "Stage
//! revisions"): its rows, schemas and reports, compared with the expected
//! output committed for its revision.
//!
//! [`check_stage`] is the whole test. Expected output is at
//! `<expected>/<stage name, as folders>/r<revision>/<fixture>/`, and real
//! stages use `testdata/stages` for `<expected>`. It holds `<table>.schema.txt`
//! and `<table>.jsonl` (one row per line) for each table, and every other file
//! as the stage wrote it. `stage.toml` and Parquet bytes are left out, since
//! they change without the data changing.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail, ensure};
use arrow::array::{Array, AsArray as _};
use arrow::datatypes::{
    DataType, Field, Float32Type, Float64Type, Int8Type, Int16Type, Int32Type, Int64Type, Schema,
    UInt8Type, UInt16Type, UInt32Type, UInt64Type,
};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

use super::commit::{git, git_output};
use super::inputs::list_files;
use super::{Roots, Runner, Stage, StageManifest};
use crate::relpath;

/// Set to `1` to write expected output that doesn't exist yet. Existing
/// expected output is never overwritten.
pub const ACCEPT: &str = "ADDRS_ACCEPT_STAGE_OUTPUT";

/// Branches whose expected output is final, the first that exists.
const BASES: &[&str] = &["origin/main", "main"];

/// Runs a stage and compares its output with the expected output of the
/// fixture for the stage's current revision. `roots` hold the fixture's
/// inputs; the work folder should be a temporary one.
///
/// Fails if anything differs, if there is no expected output yet, and if
/// expected output that is already on `main` has been changed: that needs a
/// new revision.
pub fn check_stage(
    stage: &dyn Stage,
    fixture: &str,
    roots: &Roots,
    expected: &Path,
) -> anyhow::Result<()> {
    Runner::open(roots.clone(), true)?.run(stage)?;
    let actual = render(&relpath::join(&roots.work, &stage.folder()))?;

    let mut revision = expected.to_path_buf();
    revision.extend(stage.name().split([' ', '/']));
    revision.push(format!("r{}", stage.revision()));
    let folder = revision.join(fixture);
    if !folder.is_dir() {
        ensure!(
            std::env::var_os(ACCEPT).is_some_and(|value| value == "1"),
            "no expected output at {}; run the test with {ACCEPT}=1 to write it, then review it",
            folder.display()
        );
        for (path, contents) in &actual {
            let path = relpath::join(&folder, path);
            fs::create_dir_all(path.parent().context("no parent folder")?)?;
            fs::write(&path, contents)
                .with_context(|| format!("can't write {}", path.display()))?;
        }
    }
    let wanted = read_folder(&folder)?;
    if let Some(difference) = first_difference(&wanted, &actual) {
        bail!(
            "`{}` no longer writes the expected output of fixture {fixture} in {}: {difference}\n\
             If the change is intended, raise the stage's revision and write the expected output \
             of the new one with {ACCEPT}=1. If this revision is not on main yet, delete the \
             folder and write it again.",
            stage.name(),
            folder.display()
        );
    }
    check_final(&revision)
}

/// An output folder as text, by path.
fn render(folder: &Path) -> anyhow::Result<BTreeMap<String, Vec<u8>>> {
    let manifest = StageManifest::load(folder)?;
    let mut files = BTreeMap::new();
    let mut tables: BTreeMap<&str, Vec<PathBuf>> = BTreeMap::new();
    for output in &manifest.output {
        let full = relpath::join(folder, &output.path);
        match output.path.rsplit_once('/') {
            // Sorted by path, so the parts of a table are in order.
            Some((table, _)) if output.rows.is_some() => {
                tables.entry(table).or_default().push(full)
            }
            _ => {
                files.insert(output.path.clone(), fs::read(&full)?);
            }
        }
    }
    for (table, parts) in tables {
        let mut schema: Option<String> = None;
        let mut rows = String::new();
        for part in parts {
            let shown = part.display().to_string();
            let reader = ParquetRecordBatchReaderBuilder::try_new(File::open(&part)?)?;
            let metadata = reader.metadata().file_metadata().key_value_metadata();
            let mut text = schema_text(reader.schema())?;
            for pair in metadata.into_iter().flatten() {
                if pair.key.starts_with("addrs:") {
                    let value = pair.value.as_deref().unwrap_or_default();
                    writeln!(text, "{} = {value}", pair.key)?;
                }
            }
            match &schema {
                Some(first) => ensure!(*first == text, "{shown} has another schema"),
                None => schema = Some(text),
            }
            for batch in reader.build()? {
                let batch = batch?;
                for row in 0..batch.num_rows() {
                    let fields = batch.schema_ref().fields().iter().zip(batch.columns());
                    write_object(&mut rows, fields, row)?;
                    rows.push('\n');
                }
            }
        }
        let schema = schema.unwrap_or_default();
        files.insert(format!("{table}.schema.txt"), schema.into_bytes());
        files.insert(format!("{table}.jsonl"), rows.into_bytes());
    }
    Ok(files)
}

/// One column per line. Written out here, not with arrow's own formatting,
/// which may change between versions.
fn schema_text(schema: &Schema) -> anyhow::Result<String> {
    let mut text = String::new();
    for field in schema.fields() {
        writeln!(text, "{}", field_text(field)?)?;
    }
    Ok(text)
}

fn field_text(field: &Field) -> anyhow::Result<String> {
    let null = if field.is_nullable() { " or null" } else { "" };
    let kind = type_text(field.data_type())?;
    Ok(format!("{}: {kind}{null}", field.name()))
}

fn type_text(kind: &DataType) -> anyhow::Result<String> {
    Ok(match kind {
        DataType::Boolean => "Boolean".to_owned(),
        DataType::Utf8 => "Utf8".to_owned(),
        DataType::Int8 => "Int8".to_owned(),
        DataType::Int16 => "Int16".to_owned(),
        DataType::Int32 => "Int32".to_owned(),
        DataType::Int64 => "Int64".to_owned(),
        DataType::UInt8 => "UInt8".to_owned(),
        DataType::UInt16 => "UInt16".to_owned(),
        DataType::UInt32 => "UInt32".to_owned(),
        DataType::UInt64 => "UInt64".to_owned(),
        DataType::Float32 => "Float32".to_owned(),
        DataType::Float64 => "Float64".to_owned(),
        DataType::List(item) => format!("List<{}>", field_text(item)?),
        DataType::Struct(fields) => {
            let fields: Result<Vec<_>, _> = fields.iter().map(|field| field_text(field)).collect();
            format!("Struct<{}>", fields?.join(", "))
        }
        other => bail!("stage::testing doesn't know the column type {other}; add it"),
    })
}

/// One JSON object with its fields in column order.
fn write_object<'a>(
    text: &mut String,
    fields: impl Iterator<Item = (&'a std::sync::Arc<Field>, &'a std::sync::Arc<dyn Array>)>,
    row: usize,
) -> anyhow::Result<()> {
    text.push('{');
    for (i, (field, column)) in fields.enumerate() {
        if i > 0 {
            text.push(',');
        }
        text.push_str(&serde_json::to_string(field.name())?);
        text.push(':');
        write_value(text, column.as_ref(), row)?;
    }
    text.push('}');
    Ok(())
}

fn write_value(text: &mut String, column: &dyn Array, row: usize) -> anyhow::Result<()> {
    if column.is_null(row) {
        text.push_str("null");
        return Ok(());
    }
    macro_rules! number {
        ($kind:ty) => {
            write!(text, "{}", column.as_primitive::<$kind>().value(row))?
        };
    }
    match column.data_type() {
        DataType::Boolean => write!(text, "{}", column.as_boolean().value(row))?,
        DataType::Utf8 => {
            text.push_str(&serde_json::to_string(
                column.as_string::<i32>().value(row),
            )?);
        }
        DataType::Int8 => number!(Int8Type),
        DataType::Int16 => number!(Int16Type),
        DataType::Int32 => number!(Int32Type),
        DataType::Int64 => number!(Int64Type),
        DataType::UInt8 => number!(UInt8Type),
        DataType::UInt16 => number!(UInt16Type),
        DataType::UInt32 => number!(UInt32Type),
        DataType::UInt64 => number!(UInt64Type),
        // The shortest text that reads back as the same number.
        DataType::Float32 => number!(Float32Type),
        DataType::Float64 => number!(Float64Type),
        DataType::List(_) => {
            let items = column.as_list::<i32>().value(row);
            text.push('[');
            for item in 0..items.len() {
                if item > 0 {
                    text.push(',');
                }
                write_value(text, items.as_ref(), item)?;
            }
            text.push(']');
        }
        DataType::Struct(fields) => {
            let columns = column.as_struct().columns();
            write_object(text, fields.iter().zip(columns), row)?;
        }
        other => bail!("stage::testing doesn't know the column type {other}; add it"),
    }
    Ok(())
}

fn read_folder(folder: &Path) -> anyhow::Result<BTreeMap<String, Vec<u8>>> {
    list_files(folder)?
        .into_iter()
        .map(|path| {
            let contents = fs::read(relpath::join(folder, &path))?;
            Ok((path, contents))
        })
        .collect()
}

fn first_difference(
    wanted: &BTreeMap<String, Vec<u8>>,
    actual: &BTreeMap<String, Vec<u8>>,
) -> Option<String> {
    let paths: BTreeSet<_> = wanted.keys().chain(actual.keys()).collect();
    for path in paths {
        let (wanted, actual) = match (wanted.get(path), actual.get(path)) {
            (Some(wanted), Some(actual)) => (wanted, actual),
            (Some(_), None) => return Some(format!("{path} is no longer written")),
            (None, _) => return Some(format!("{path} is new")),
        };
        if wanted == actual {
            continue;
        }
        let (wanted, actual) = (
            String::from_utf8_lossy(wanted),
            String::from_utf8_lossy(actual),
        );
        let (mut wanted, mut actual) = (wanted.split('\n'), actual.split('\n'));
        let mut number = 1;
        loop {
            let lines = (wanted.next(), actual.next());
            if lines.0 != lines.1 {
                let show = |line: Option<&str>| line.unwrap_or("(end of file)").to_owned();
                return Some(format!(
                    "{path} line {number}\n  expected: {}\n  actual:   {}",
                    show(lines.0),
                    show(lines.1)
                ));
            }
            if lines.0.is_none() {
                return Some(format!("{path} differs in bytes that aren't UTF-8"));
            }
            number += 1;
        }
    }
    None
}

/// Fails if expected output below `revision` that is already on `main` was
/// changed, added to or deleted. New fixtures are fine. Outside a git
/// repository there is nothing to compare with.
fn check_final(revision: &Path) -> anyhow::Result<()> {
    if git(revision, &["rev-parse", "--git-dir"])?.is_none() {
        return Ok(());
    }
    let Some(base) = merge_base(revision)? else {
        // Without main, a change would go unnoticed.
        ensure!(
            std::env::var_os("CI").is_none(),
            "can't find main to compare expected output with; check out the full history"
        );
        eprintln!("no main branch: not checked whether expected output on it was changed");
        return Ok(());
    };
    // With -C, paths are relative to the revision's folder.
    let listed = git(
        revision,
        &["ls-tree", "-r", "-z", "--name-only", &base, "."],
    )?;
    let listed = listed.context("the repository disappeared")?;
    let on_main: BTreeSet<&str> = listed.split_terminator('\0').collect();
    let fixture = |path: &str| path.split('/').next().unwrap_or_default().to_owned();
    let fixtures: BTreeSet<String> = on_main.iter().map(|path| fixture(path)).collect();

    let now = read_folder(revision)?;
    let mut changed: Vec<String> = now
        .keys()
        .filter(|path| fixtures.contains(&fixture(path)) && !on_main.contains(path.as_str()))
        .cloned()
        .collect();
    for path in on_main {
        let shown = git_output(revision, &["show", &format!("{base}:./{path}")])?;
        ensure!(
            shown.status.success(),
            "git show failed: {}",
            String::from_utf8_lossy(&shown.stderr).trim()
        );
        if now.get(path) != Some(&shown.stdout) {
            changed.push(path.to_owned());
        }
    }
    ensure!(
        changed.is_empty(),
        "expected output that is already on main was changed in {}: {}\n\
         Restore it, raise the stage's revision and write the expected output of the new one.",
        revision.display(),
        changed.join(", ")
    );
    Ok(())
}

/// The commit this branch left `main` at.
fn merge_base(folder: &Path) -> anyhow::Result<Option<String>> {
    for base in BASES {
        let output = git_output(folder, &["merge-base", "HEAD", base])?;
        if output.status.success() {
            let id = String::from_utf8(output.stdout).context("git's output isn't UTF-8")?;
            return Ok(Some(id.trim().to_owned()));
        }
    }
    Ok(None)
}
