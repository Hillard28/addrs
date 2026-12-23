//! The reader, on files put together here by hand from the spec and the
//! layout in the module's documentation, without the writer. So these tests
//! also run without the `build` feature.

use proptest::prelude::*;

use super::*;

/// The parts of a small lookup file, for a test to change.
#[derive(Clone)]
struct Parts {
    magic: Vec<u8>,
    container_version: u16,
    /// The header's lines, and the readings' tables below.
    header: Vec<String>,
    ends: Vec<u32>,
    /// Start, length, category and flags.
    readings: Vec<(u32, u32, u8, u8)>,
    text: Vec<u8>,
    values: Vec<(&'static str, u64)>,
}

/// `saint` and `street`, both also written `st`.
fn parts() -> Parts {
    let header = format!(
        r#"language = "en"
license = "MIT"
categories = ["personal_titles", "street_types"]
entries = 2
keys = 3
inputs_sha256 = "00"
built_by = "a test"
body_version = 1
match_form_version = {MATCH_FORM_VERSION}
plain_form_version = {PLAIN_FORM_VERSION}
[[source]]
name = "libpostal"
license = "MIT"
upstream_commit = "0123456789abcdef0123456789abcdef01234567"
[[source]]
name = "addrs"
license = "MIT OR Apache-2.0""#
    );
    Parts {
        magic: b"ADDRSDIC".to_vec(),
        container_version: 1,
        header: header.lines().map(str::to_owned).collect(),
        ends: vec![1, 3, 4],
        readings: vec![(0, 5, 0, 1), (0, 5, 0, 0), (5, 6, 1, 2), (5, 6, 1, 1)],
        text: b"saintstreet".to_vec(),
        values: vec![("saint", 0), ("st", 1), ("street", 2)],
    }
}

impl Parts {
    /// The header's line that starts with `field`.
    fn line(&mut self, field: &str) -> &mut String {
        let mut lines = self.header.iter_mut();
        lines.find(|l| l.starts_with(field)).expect("is a field")
    }

    fn bytes(&self) -> Vec<u8> {
        let header = self.header.join("\n");
        let mut out = self.magic.clone();
        out.extend(self.container_version.to_le_bytes());
        out.extend((header.len() as u32).to_le_bytes());
        out.extend(header.as_bytes());
        for count in [self.ends.len(), self.readings.len(), self.text.len()] {
            out.extend((count as u32).to_le_bytes());
        }
        for end in &self.ends {
            out.extend(end.to_le_bytes());
        }
        for (start, len, category, flags) in &self.readings {
            out.extend(start.to_le_bytes());
            out.extend(len.to_le_bytes());
            out.extend([*category, *flags]);
        }
        out.extend(&self.text);
        let map = fst::Map::from_iter(self.values.iter().copied()).expect("sorted");
        out.extend(map.as_fst().as_bytes());
        out
    }

    fn error(&self) -> OpenError {
        Lookup::open(self.bytes(), Checks::Full).expect_err("is refused")
    }
}

/// The error after one change to the file.
fn refused(change: impl FnOnce(&mut Parts)) -> OpenError {
    let mut parts = parts();
    change(&mut parts);
    parts.error()
}

#[test]
fn reads_a_file_written_by_hand() {
    let bytes = parts().bytes();
    for checks in [Checks::Full, Checks::Trusted] {
        // Borrowed bytes, as from a memory map.
        let lookup = Lookup::open(bytes.as_slice(), checks).expect("opens");
        let header = lookup.header();
        assert_eq!(
            (header.language.as_str(), header.license.as_str()),
            ("en", "MIT")
        );
        assert_eq!((header.entries, header.keys), (2, 3));
        assert_eq!(
            header.categories,
            [Category::PersonalTitles, Category::StreetTypes]
        );
        assert_eq!(header.sources.len(), 2);
        assert_eq!(header.sources[1].upstream_commit, None);

        let saint = Reading {
            category: Category::PersonalTitles,
            canonical: "saint",
            is_canonical: false,
            also_literal: false,
        };
        let street = Reading {
            category: Category::StreetTypes,
            canonical: "street",
            is_canonical: false,
            also_literal: true,
        };
        assert_eq!(lookup.get("st").collect::<Vec<_>>(), [saint, street]);
        let of_saint: Vec<_> = lookup.get("saint").collect();
        assert_eq!(
            of_saint,
            [Reading {
                is_canonical: true,
                ..saint
            }]
        );
        for unknown in ["", "s", "sta", "streets", "St"] {
            assert_eq!(lookup.get(unknown).count(), 0, "{unknown:?}");
        }
    }
}

#[test]
fn debug_does_not_print_the_keys() {
    let lookup = Lookup::open(parts().bytes(), Checks::Full).expect("opens");
    let printed = format!("{lookup:?}");
    assert!(
        printed.contains("language") && !printed.contains("saint"),
        "{printed}"
    );
}

#[test]
fn refuses_another_kind_of_file() {
    assert_eq!(
        refused(|p| p.magic = b"ADDRSGAZ".to_vec()),
        OpenError::Magic
    );
    let open = |bytes: &'static [u8]| Lookup::open(bytes, Checks::Full).expect_err("refused");
    assert_eq!(open(b""), OpenError::Magic);
    assert_eq!(open(b"ADDRS"), OpenError::Magic);
}

#[test]
fn refuses_another_version_and_names_both() {
    let container = refused(|p| p.container_version = 2);
    let body = refused(|p| *p.line("body_version") = "body_version = 2".to_owned());
    let match_form =
        refused(|p| *p.line("match_form_version") = "match_form_version = 7000".into());
    assert_eq!(
        (&container, &body),
        (
            &OpenError::ContainerVersion {
                found: 2,
                expected: 1
            },
            &OpenError::BodyVersion {
                found: 2,
                expected: 1
            }
        )
    );
    assert_eq!(
        match_form,
        OpenError::MatchFormVersion {
            found: 7000,
            expected: MATCH_FORM_VERSION
        }
    );
    let plain_form =
        refused(|p| *p.line("plain_form_version") = "plain_form_version = 7000".into());
    assert_eq!(
        plain_form,
        OpenError::PlainFormVersion {
            found: 7000,
            expected: PLAIN_FORM_VERSION
        }
    );
    for (error, found, expected) in [
        (container, 2, 1),
        (body, 2, 1),
        (match_form, 7000, MATCH_FORM_VERSION),
        (plain_form, 7000, PLAIN_FORM_VERSION),
    ] {
        let message = error.to_string();
        assert!(message.contains(&format!("version {found}")), "{message}");
        assert!(
            message.contains(&format!("version {expected}")),
            "{message}"
        );
    }
}

/// A later version may have other fields, so a file from it must give the
/// version as the reason, not a field.
#[test]
fn version_is_checked_before_the_other_fields() {
    let error = refused(|p| {
        *p.line("body_version") = "body_version = 2".to_owned();
        p.line("language").clear();
        p.line("match_form_version").clear();
    });
    assert_eq!(
        error,
        OpenError::BodyVersion {
            found: 2,
            expected: 1
        }
    );
}

#[test]
fn refuses_a_header_that_is_cut_short() {
    let bytes = parts().bytes();
    let header_len = parts().header.join("\n").len();
    for len in MAGIC.len()..PREFIX_LEN + header_len {
        let error = Lookup::open(&bytes[..len], Checks::Full).expect_err("is refused");
        assert_eq!(error, OpenError::HeaderLength, "{len} bytes");
    }
    let mut bytes = bytes;
    bytes[10..14].copy_from_slice(&u32::MAX.to_le_bytes());
    let error = Lookup::open(bytes, Checks::Full).expect_err("is refused");
    assert_eq!(error, OpenError::HeaderLength);
}

#[test]
fn refuses_a_header_that_is_not_toml() {
    let error = refused(|p| *p.line("keys") = "keys = ".to_owned());
    assert!(matches!(error, OpenError::HeaderToml(_)), "{error:?}");
    let mut bytes = parts().bytes();
    bytes[PREFIX_LEN] = 0xFF;
    let error = Lookup::open(bytes, Checks::Full).expect_err("is refused");
    assert!(matches!(error, OpenError::HeaderToml(_)), "{error:?}");
}

#[test]
fn refuses_a_header_without_one_of_its_fields() {
    for field in [
        "language",
        "license",
        "categories",
        "entries",
        "keys",
        "inputs_sha256",
        "built_by",
        "body_version",
        "match_form_version",
        "plain_form_version",
    ] {
        assert_eq!(
            refused(|p| p.line(field).clear()),
            OpenError::HeaderField(field)
        );
        let wrong_type = refused(|p| *p.line(field) = format!("{field} = 1.5"));
        assert_eq!(wrong_type, OpenError::HeaderField(field));
    }
    assert_eq!(
        refused(|p| p.header.truncate(10)),
        OpenError::HeaderField("source")
    );
    // The lines of [[source]] for libpostal are 11 to 13, for addrs 15 and 16.
    for (line, field) in [
        (11, "source.name"),
        (12, "source.license"),
        (13, "source.upstream_commit"),
        (15, "source.name"),
        (16, "source.license"),
    ] {
        assert_eq!(
            refused(|p| p.header[line].clear()),
            OpenError::HeaderField(field)
        );
    }
    let category = r#"categories = ["personal_titles", "streets"]"#;
    assert_eq!(
        refused(|p| *p.line("categories") = category.to_owned()),
        OpenError::HeaderField("categories")
    );
}

type Change = fn(&mut Parts);

/// Every position in the file, the FST's values included. The full checks
/// refuse the file. Trusted, it opens, and lookups stay inside the tables.
#[test]
fn positions_outside_the_tables() {
    let changes: &[(&str, Change)] = &[
        ("value past the keys", |p| p.values[2].1 = 3),
        ("value past the keys, far", |p| p.values[2].1 = u64::MAX),
        ("value of another key", |p| p.values[2].1 = 1),
        ("key missing from the FST", |p| {
            p.values.pop();
        }),
        ("key missing from the header", |p| {
            *p.line("keys") = "keys = 2".into()
        }),
        ("end past the readings", |p| p.ends[2] = 5),
        // Going through this many readings would take minutes.
        ("end past the readings, far", |p| p.ends[2] = u32::MAX),
        ("last end before the last reading", |p| {
            p.readings.push((5, 6, 1, 0))
        }),
        ("ends out of order", |p| p.ends[0] = 4),
        ("key without readings", |p| p.ends[1] = 1),
        ("text start", |p| p.readings[0].0 = 12),
        ("text length", |p| p.readings[2].1 = 7),
        ("text overflow", |p| p.readings[2].0 = u32::MAX),
        ("empty text", |p| p.readings[0].1 = 0),
        ("text not UTF-8", |p| p.text[1] = 0xFF),
        ("category", |p| p.readings[0].2 = 2),
        ("flags", |p| p.readings[0].3 = 4),
    ];
    for (name, change) in changes {
        let mut parts = parts();
        change(&mut parts);
        let result = Lookup::open(parts.bytes(), Checks::Full);
        assert!(
            matches!(result, Err(OpenError::Damaged(_))),
            "{name}: {result:?}"
        );
        let lookup = Lookup::open(parts.bytes(), Checks::Trusted).expect(name);
        for key in ["saint", "st", "street"] {
            let count = lookup.get(key).count();
            assert!(count <= parts.readings.len(), "{name}: {count} for {key:?}");
        }
    }
}

/// The number of keys that the FST gives for itself is caught before the walk
/// (`check_tables`), but a crafted file can have it wrong. So this calls the
/// walk on its own.
#[test]
fn walk_stops_after_the_header_s_number_of_keys() {
    let mut parts = parts();
    parts.values = vec![("a", 0), ("b", 1), ("c", 2), ("d", 3), ("e", 4)];
    let lookup = Lookup::open(parts.bytes(), Checks::Trusted).expect("opens");
    assert_eq!(lookup.header().keys, 3);
    // Only the walk itself gives this error, at the fourth key.
    assert_eq!(
        lookup.check_values(),
        Err(damaged("the FST has more keys than the header says"))
    );
    assert!(matches!(parts.error(), OpenError::Damaged(_)));
}

#[test]
fn checksum_finds_a_changed_fst() {
    let bytes = parts().bytes();
    let fst_len = fst::Map::from_iter(parts().values)
        .expect("sorted")
        .as_fst()
        .as_bytes()
        .len();
    for at in bytes.len() - fst_len..bytes.len() {
        let mut bytes = bytes.clone();
        bytes[at] ^= 1;
        let result = Lookup::open(bytes, Checks::Full);
        assert!(
            matches!(result, Err(OpenError::Damaged(_))),
            "byte {at}: {result:?}"
        );
    }
}

/// Opens the bytes and, if that works, looks up a few phrases.
fn open_and_use(bytes: &[u8]) {
    if let Ok(lookup) = Lookup::open(bytes, Checks::Full) {
        for key in ["saint", "st", "street", "other", ""] {
            lookup.get(key).for_each(drop);
        }
    }
}

proptest! {
    #[test]
    fn damaged_files_never_panic(
        changes in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..4),
        cut in prop::option::of(any::<prop::sample::Index>()),
        added in prop::collection::vec(any::<u8>(), 0..8),
    ) {
        let mut bytes = parts().bytes();
        for (at, value) in changes {
            let at = at.index(bytes.len());
            bytes[at] = value;
        }
        if let Some(cut) = cut {
            bytes.truncate(cut.index(bytes.len()));
        }
        bytes.extend(added);
        open_and_use(&bytes);
    }

    #[test]
    fn any_bytes_after_a_valid_header_never_panic(
        body in prop::collection::vec(any::<u8>(), 0..200),
    ) {
        let mut bytes = parts().bytes();
        bytes.truncate(PREFIX_LEN + parts().header.join("\n").len());
        bytes.extend(body);
        open_and_use(&bytes);
    }
}
