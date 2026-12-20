//! The adopted-source manifest, `manifest.toml` (docs/spec/manifest.md,
//! "Adopted-source manifest").

use std::fs::{self, File};
use std::io::Write as _;
use std::path::Path;

use serde::Serialize;
use serde_json::{Map, Value};

use super::raw::RawManifest;
use super::registry::{Entry, LicenseRecord};

/// This format's version.
pub const FORMAT: u32 = 1;

/// The file name inside `$ADDRS_WORK_DIR/sources/<pipeline>/<product>/<version>/`.
pub const FILE_NAME: &str = "manifest.toml";

#[derive(Debug, Serialize)]
struct Adopted<'a> {
    format: u32,
    pipeline: &'a str,
    product: &'a str,
    version: &'a str,
    tool: String,
    raw: RawSection<'a>,
    license: LicenseRecord<'a>,
    file: Vec<FileRecord>,
}

#[derive(Debug, Serialize)]
struct RawSection<'a> {
    dir: &'a str,
    manifest_sha256: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    code_version: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    created_at: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    updated_at: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'a str>,
    total_files: u64,
    total_bytes: u64,
    source: toml::Table,
    #[serde(skip_serializing_if = "Option::is_none")]
    selection: Option<toml::Table>,
}

#[derive(Debug, Serialize)]
struct FileRecord {
    path: String,
    size: u64,
    sha256: String,
}

/// Renders the adopted manifest for a dataset whose files all checked out.
/// `dir` is the version folder relative to `ADDRS_RAW_DIR`.
pub fn render(
    manifest: &RawManifest,
    dir: &str,
    manifest_sha256: &str,
    entry: &Entry,
) -> Result<String, String> {
    let mut files: Vec<FileRecord> = manifest
        .files
        .iter()
        .map(|f| FileRecord {
            path: format!("{dir}/{}", f.path),
            size: f.size,
            // Only called once every file has a checked hash.
            sha256: f.sha256.clone().unwrap_or_default(),
        })
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let adopted = Adopted {
        format: FORMAT,
        pipeline: &manifest.pipeline,
        product: &manifest.product,
        version: &manifest.version,
        tool: format!("datagen {}", env!("CARGO_PKG_VERSION")),
        raw: RawSection {
            dir,
            manifest_sha256,
            code_version: manifest.code_version.as_deref(),
            created_at: manifest.created_at.as_deref(),
            updated_at: manifest.updated_at.as_deref(),
            note: manifest.note.as_deref(),
            total_files: manifest.total_files,
            total_bytes: manifest.total_bytes,
            source: json_table(&manifest.source).map_err(|e| format!("source: {e}"))?,
            selection: manifest
                .selection
                .as_ref()
                .map(json_table)
                .transpose()
                .map_err(|e| format!("selection: {e}"))?,
        },
        license: entry.record(),
        file: files,
    };
    toml::to_string(&adopted).map_err(|e| e.to_string())
}

/// Writes `contents` to `path` atomically: a temporary file in the same
/// folder, flushed to disk, then renamed over the target.
pub fn write_atomic(path: &Path, contents: &str) -> std::io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| std::io::Error::other("output path has no parent folder"))?;
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".{FILE_NAME}.tmp"));
    let result = (|| {
        let mut file = File::create(&tmp)?;
        file.write_all(contents.as_bytes())?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Converts a JSON object to a TOML table. TOML has no null, so null values
/// (and nulls inside arrays) are left out.
fn json_table(object: &Map<String, Value>) -> Result<toml::Table, String> {
    let mut table = toml::Table::new();
    for (key, value) in object {
        if let Some(value) = json_to_toml(value)? {
            table.insert(key.clone(), value);
        }
    }
    Ok(table)
}

fn json_to_toml(value: &Value) -> Result<Option<toml::Value>, String> {
    Ok(Some(match value {
        Value::Null => return Ok(None),
        Value::Bool(b) => toml::Value::Boolean(*b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                toml::Value::Integer(i)
            } else if n.is_u64() {
                return Err(format!("{n} is too large for a TOML integer"));
            } else {
                toml::Value::Float(n.as_f64().ok_or_else(|| format!("{n} is not a number"))?)
            }
        }
        Value::String(s) => toml::Value::String(s.clone()),
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                if let Some(item) = json_to_toml(item)? {
                    out.push(item);
                }
            }
            toml::Value::Array(out)
        }
        Value::Object(object) => toml::Value::Table(json_table(object)?),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn json_to_toml_drops_nulls() {
        let Value::Object(object) = json!({
            "kind": "s3",
            "url": null,
            "n": 1,
            "list": ["a", null, 2.5],
            "nested": {"x": null, "y": true},
        }) else {
            unreachable!()
        };
        let table = json_table(&object).expect("converts");
        assert_eq!(
            toml::to_string(&table).expect("serializes"),
            "kind = \"s3\"\nlist = [\"a\", 2.5]\nn = 1\n\n[nested]\ny = true\n"
        );
    }

    #[test]
    fn json_to_toml_rejects_huge_integers() {
        let Value::Object(object) = json!({"n": u64::MAX}) else {
            unreachable!()
        };
        assert!(json_table(&object).is_err());
    }

    #[test]
    fn write_atomic_replaces_and_leaves_no_temp() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("a/b").join(FILE_NAME);
        write_atomic(&path, "one\n").expect("write");
        write_atomic(&path, "two\n").expect("rewrite");
        assert_eq!(fs::read_to_string(&path).expect("read"), "two\n");
        let names: Vec<_> = fs::read_dir(path.parent().expect("parent"))
            .expect("list")
            .map(|e| e.expect("entry").file_name())
            .collect();
        assert_eq!(names, vec![FILE_NAME]);
    }
}
