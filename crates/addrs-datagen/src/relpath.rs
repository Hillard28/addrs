//! Relative paths as manifests write them (docs/spec/data-layout.md, "Paths
//! inside a version folder"): `/` between components on every platform.

use std::path::{Path, PathBuf};

/// Checks a path against the path rules. Returns why it is invalid.
pub fn validate(path: &str) -> Result<(), &'static str> {
    if path.is_empty() {
        return Err("is empty");
    }
    if path.starts_with('/') {
        return Err("starts with /");
    }
    if path.contains('\\') {
        return Err("contains a backslash; components are separated by /");
    }
    if path.chars().any(is_control) {
        return Err("contains a control character (U+0000–U+001F or U+007F)");
    }
    for component in path.split('/') {
        match component {
            "" => return Err("has an empty component"),
            "." | ".." => return Err("has a . or .. component"),
            _ => {}
        }
    }
    Ok(())
}

/// NUL and the other control characters the path rules exclude:
/// U+0000–U+001F and U+007F.
fn is_control(c: char) -> bool {
    c <= '\u{1f}' || c == '\u{7f}'
}

/// Joins a `/`-separated relative path onto a folder, one component at a
/// time, so the platform's own separator is used.
pub fn join(folder: &Path, rel: &str) -> PathBuf {
    let mut path = folder.to_path_buf();
    path.extend(rel.split('/'));
    path
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn valid_paths() {
        for path in ["a", "a/b.csv", "division_area/part-0.zstd.parquet", "café"] {
            assert_eq!(validate(path), Ok(()), "{path}");
        }
    }

    const CONTROL: &str = "contains a control character (U+0000–U+001F or U+007F)";

    #[test]
    fn control_character_bounds() {
        // U+0020 (space) and U+0080 (a C1 control, outside the rule) pass.
        assert_eq!(validate("a b"), Ok(()));
        assert_eq!(validate("a\u{80}b"), Ok(()));
        assert_eq!(validate("a\u{1f}b"), Err(CONTROL));
        assert_eq!(validate("a\u{7f}b"), Err(CONTROL));
    }

    #[test]
    fn invalid_paths() {
        for (path, reason) in [
            ("", "is empty"),
            ("/etc/passwd", "starts with /"),
            (
                "a\\b",
                "contains a backslash; components are separated by /",
            ),
            ("a\0b", CONTROL),
            ("a\u{1}b", CONTROL),
            ("tab\there", CONTROL),
            ("line\nbreak", CONTROL),
            ("a\u{1f}", CONTROL),
            ("del\u{7f}", CONTROL),
            ("a//b", "has an empty component"),
            ("a/", "has an empty component"),
            ("../x", "has a . or .. component"),
            ("a/../../x", "has a . or .. component"),
            ("./a", "has a . or .. component"),
        ] {
            assert_eq!(validate(path), Err(reason), "{path:?}");
        }
    }

    proptest! {
        #[test]
        fn accepted_paths_stay_inside(path in "[a-z./\\\\_\\x00-\\x1f\\x7f]{0,12}") {
            if validate(&path).is_ok() {
                prop_assert!(!path.starts_with('/'));
                prop_assert!(!path.contains('\\'));
                prop_assert!(!path.chars().any(is_control));
                for component in path.split('/') {
                    prop_assert!(!component.is_empty());
                    prop_assert!(component != "." && component != "..");
                }
            }
        }

        #[test]
        fn validate_never_panics(path in any::<String>()) {
            let _ = validate(&path);
        }
    }
}
