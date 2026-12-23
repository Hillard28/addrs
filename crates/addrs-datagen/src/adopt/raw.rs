//! The raw manifest, `_manifest.json` (eltr format 1; docs/spec/manifest.md,
//! "Raw manifest"), and the checks that need no file reads.

use std::collections::HashSet;

use serde::Deserialize;
use serde_json::{Map, Value};

use super::paths;
use super::problem::Problem;
use crate::hash::is_sha256_hex;
use crate::relpath;

/// The only raw manifest format this datagen reads.
pub const FORMAT: u64 = 1;

/// Fields that must be present, even when their value may be null.
const REQUIRED: &[&str] = &[
    "pipeline",
    "product",
    "version",
    "source",
    "selection",
    "complete",
    "created_at",
    "updated_at",
    "code_version",
    "total_files",
    "total_bytes",
    "files",
];

/// A parsed raw manifest. Fields addrs doesn't use (such as each file's
/// `vendor`) and fields it doesn't know are ignored.
#[derive(Debug, Clone, Deserialize)]
pub struct RawManifest {
    pub pipeline: String,
    pub product: String,
    pub version: String,
    pub source: Map<String, Value>,
    pub selection: Option<Map<String, Value>>,
    pub complete: bool,
    #[serde(default)]
    pub note: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub code_version: Option<String>,
    pub total_files: u64,
    pub total_bytes: u64,
    pub files: Vec<RawFile>,
    #[serde(default)]
    pub partial: Option<Map<String, Value>>,
}

/// One entry of `files`.
#[derive(Debug, Clone, Deserialize)]
pub struct RawFile {
    pub path: String,
    pub size: u64,
    #[serde(default)]
    pub sha256: Option<String>,
}

impl RawManifest {
    /// `pipeline/product/version`, the version folder's path relative to
    /// `ADDRS_RAW_DIR`.
    pub fn dir(&self) -> String {
        format!("{}/{}/{}", self.pipeline, self.product, self.version)
    }
}

/// Parses a raw manifest's bytes.
pub fn parse(bytes: &[u8]) -> Result<RawManifest, Problem> {
    let value: Value = serde_json::from_slice(bytes).map_err(|err| Problem::ManifestJson {
        message: err.to_string(),
    })?;
    let Value::Object(object) = &value else {
        return Err(Problem::Field {
            message: "the top level is not a JSON object".to_owned(),
        });
    };
    match object.get("manifest") {
        None => {
            return Err(Problem::Field {
                message: "missing field `manifest`".to_owned(),
            });
        }
        Some(format) if format.as_u64() != Some(FORMAT) => {
            return Err(Problem::UnsupportedFormat {
                found: format.to_string(),
            });
        }
        Some(_) => {}
    }
    if let Some(missing) = REQUIRED.iter().find(|key| !object.contains_key(**key)) {
        return Err(Problem::Field {
            message: format!("missing field `{missing}`"),
        });
    }
    let manifest: RawManifest = serde_json::from_value(value).map_err(|err| Problem::Field {
        message: err.to_string(),
    })?;
    if !matches!(manifest.source.get("kind"), Some(Value::String(_))) {
        return Err(Problem::Field {
            message: "`source.kind` is missing or not a string".to_owned(),
        });
    }
    Ok(manifest)
}

/// Checks that need only the manifest: completeness, paths, hashes and
/// totals. Returns every problem found.
pub fn check(manifest: &RawManifest) -> Vec<Problem> {
    let mut problems = Vec::new();
    if !manifest.complete {
        problems.push(Problem::Incomplete);
    }
    if let Some(partial) = &manifest.partial
        && !partial.is_empty()
    {
        problems.push(Problem::Partial {
            paths: partial.keys().cloned().collect(),
        });
    }

    let mut seen = HashSet::new();
    for file in &manifest.files {
        if let Err(reason) = relpath::validate(&file.path) {
            problems.push(Problem::BadPath {
                path: file.path.clone(),
                reason,
            });
        } else if paths::is_bookkeeping(paths::file_name(&file.path)) {
            problems.push(Problem::BookkeepingListed {
                path: file.path.clone(),
            });
        }
        // String equality compares bytes: no Unicode normalization.
        if !seen.insert(file.path.as_str()) {
            problems.push(Problem::DuplicatePath {
                path: file.path.clone(),
            });
        }
        match &file.sha256 {
            None => problems.push(Problem::NoSha256 {
                path: file.path.clone(),
            }),
            Some(value) if !is_sha256_hex(value) => problems.push(Problem::BadSha256 {
                path: file.path.clone(),
                value: value.clone(),
            }),
            Some(_) => {}
        }
    }

    let actual_files = manifest.files.len() as u64;
    if manifest.total_files != actual_files {
        problems.push(Problem::TotalFiles {
            declared: manifest.total_files,
            actual: actual_files,
        });
    }
    let actual_bytes = manifest
        .files
        .iter()
        .try_fold(0_u64, |sum, file| sum.checked_add(file.size));
    if actual_bytes != Some(manifest.total_bytes) {
        problems.push(Problem::TotalBytes {
            declared: manifest.total_bytes,
            actual: actual_bytes.map_or_else(|| "more than 2^64".to_owned(), |n| n.to_string()),
        });
    }
    problems
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const HASH: &str = "ae82c262c21efffeee8bb6769a2d8bb37f599a5dbc6c243a3ffa92f9ba0b3d8d";

    fn base() -> Value {
        json!({
            "manifest": 1,
            "pipeline": "demo",
            "product": "sample",
            "version": "1",
            "source": {"kind": "manual"},
            "selection": null,
            "complete": true,
            "created_at": null,
            "updated_at": null,
            "code_version": null,
            "total_files": 1,
            "total_bytes": 3,
            "files": [{"path": "a.csv", "size": 3, "sha256": HASH}],
        })
    }

    fn parse_value(value: &Value) -> Result<RawManifest, Problem> {
        parse(&serde_json::to_vec(value).expect("serialize"))
    }

    #[test]
    fn parses_and_passes() {
        let manifest = parse_value(&base()).expect("parses");
        assert_eq!(manifest.dir(), "demo/sample/1");
        assert_eq!(check(&manifest), vec![]);
    }

    #[test]
    fn format_and_fields() {
        let mut v = base();
        v["manifest"] = json!(2);
        assert_eq!(
            parse_value(&v).unwrap_err(),
            Problem::UnsupportedFormat {
                found: "2".to_owned()
            }
        );

        let mut v = base();
        v.as_object_mut().expect("object").remove("selection");
        assert!(
            matches!(parse_value(&v), Err(Problem::Field { message }) if message.contains("selection"))
        );

        let mut v = base();
        v["total_files"] = json!("one");
        assert!(matches!(parse_value(&v), Err(Problem::Field { .. })));

        let mut v = base();
        v["source"] = json!({"id": "x"});
        assert!(
            matches!(parse_value(&v), Err(Problem::Field { message }) if message.contains("kind"))
        );

        assert!(matches!(
            parse(b"{not json"),
            Err(Problem::ManifestJson { .. })
        ));
        assert!(matches!(parse(b"[]"), Err(Problem::Field { .. })));
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let mut v = base();
        v["future"] = json!({"anything": [1, 2]});
        v["files"][0]["vendor"] = json!({"etag": "x"});
        assert!(parse_value(&v).is_ok());
    }

    #[test]
    fn incomplete_and_partial() {
        let mut v = base();
        v["complete"] = json!(false);
        v["partial"] = json!({"b.csv": "etag"});
        let problems = check(&parse_value(&v).expect("parses"));
        assert_eq!(
            problems,
            vec![
                Problem::Incomplete,
                Problem::Partial {
                    paths: vec!["b.csv".to_owned()]
                }
            ]
        );

        let mut v = base();
        v["partial"] = json!({});
        assert_eq!(check(&parse_value(&v).expect("parses")), vec![]);
    }

    #[test]
    fn file_entries() {
        let mut v = base();
        v["files"] = json!([
            {"path": "../escape", "size": 0, "sha256": HASH},
            {"path": "dup", "size": 0, "sha256": HASH},
            {"path": "dup", "size": 0, "sha256": HASH},
            {"path": "sub/_notes", "size": 0, "sha256": HASH},
            {"path": "nohash", "size": 0},
            {"path": "upper", "size": 3, "sha256": HASH.to_uppercase()},
        ]);
        v["total_files"] = json!(6);
        let problems = check(&parse_value(&v).expect("parses"));
        assert_eq!(
            problems,
            vec![
                Problem::BadPath {
                    path: "../escape".to_owned(),
                    reason: "has a . or .. component"
                },
                Problem::DuplicatePath {
                    path: "dup".to_owned()
                },
                Problem::BookkeepingListed {
                    path: "sub/_notes".to_owned()
                },
                Problem::NoSha256 {
                    path: "nohash".to_owned()
                },
                Problem::BadSha256 {
                    path: "upper".to_owned(),
                    value: HASH.to_uppercase()
                },
            ]
        );
    }

    #[test]
    fn paths_compare_byte_for_byte() {
        // "café" precomposed and decomposed are different paths.
        let mut v = base();
        v["files"] = json!([
            {"path": "caf\u{e9}", "size": 1, "sha256": HASH},
            {"path": "cafe\u{301}", "size": 2, "sha256": HASH},
        ]);
        v["total_files"] = json!(2);
        assert_eq!(check(&parse_value(&v).expect("parses")), vec![]);
    }

    #[test]
    fn totals() {
        let mut v = base();
        v["total_files"] = json!(2);
        v["total_bytes"] = json!(4);
        assert_eq!(
            check(&parse_value(&v).expect("parses")),
            vec![
                Problem::TotalFiles {
                    declared: 2,
                    actual: 1
                },
                Problem::TotalBytes {
                    declared: 4,
                    actual: "3".to_owned()
                },
            ]
        );

        let mut v = base();
        v["files"] = json!([
            {"path": "a", "size": u64::MAX, "sha256": HASH},
            {"path": "b", "size": 1, "sha256": HASH},
        ]);
        v["total_files"] = json!(2);
        assert!(check(&parse_value(&v).expect("parses")).iter().any(
            |p| matches!(p, Problem::TotalBytes { actual, .. } if actual == "more than 2^64")
        ));
    }
}
