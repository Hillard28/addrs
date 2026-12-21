# Test sets

One format for every frozen test set in the plan's
[Test sets](../design/plan.md#test-sets-frozen-versioned) table: the
geographic and random hold-outs, Senzing's published test set, the hard
cases and libpostal's ported test cases. A set is a raw string per record
with character ranges per label, plus the record's country, origin, license
and whether it may be published. The second half of this spec says how the
Senzing test set is converted into it.

```mermaid
flowchart LR
  csv["$ADDRS_EVAL_DIR/senzing-test/test_data.csv<br/>label values, no ranges"] --> conv["addrs-eval convert-senzing<br/>finds each value in the string"]
  pin["configs/eval-data.toml<br/>SHA-256, license"] --> conv
  conv --> out["$ADDRS_EVAL_DIR/test-sets/senzing-test/1/<br/>records.zstd.parquet, test-set.toml"]
```

## Character ranges

A range is a pair of **0-based, end-exclusive offsets in Unicode code
points** over the stored `raw` string, exactly as stored. `start = 0,
end = 3` covers the first three code points. The same unit is used for the
training data.

- Ranges always refer to the stored string, before any normalization.
  Normalization (NFKC, case folding, accent removal) keeps its own mapping
  from normalized offsets back to stored offsets and never rewrites a stored
  range.
- A range must start and end on an extended grapheme cluster boundary
  ([UAX #29](https://www.unicode.org/reports/tr29/)), so it never splits a
  base character from its combining marks, an emoji sequence or a Hangul
  syllable written as jamo.
- Code points, not UTF-8 bytes: the offsets work unchanged in DuckDB's
  `substring(raw, start + 1, end - start)`, in Python slicing and in Arrow's
  string functions, and cannot land inside a character. Rust code converts
  to byte offsets when it needs them.

## Record format: `records.zstd.parquet`

One Parquet file per set version, ZSTD-compressed, one row per record, rows
in the source's order.

| Column | Arrow type | Null | Meaning |
| --- | --- | --- | --- |
| `set_id` | `Utf8` | no | The set's ID, for example `senzing-test` |
| `set_version` | `UInt32` | no | The set's [version](#versions-are-frozen) |
| `record_id` | `Utf8` | no | The record's ID in its source, unchanged. Unique within the set |
| `raw` | `Utf8` | no | The address string, exactly as the source gives it: not trimmed, normalized or re-cased. Never empty |
| `spans` | `List<Struct<label: Utf8, start: UInt32, end: UInt32>>` | no | The labelled parts, as [ranges](#character-ranges) over `raw`. At least one |
| `country` | `Utf8` | yes | ISO 3166-1 alpha-2 code, uppercase; null if the source gives none |
| `language` | `Utf8` | yes | BCP 47 language tag; null if the source gives none |
| `origin` | `Utf8` | no | Where the record came from inside the set, as the source records it: for example Senzing's `source` column, or a GitHub issue URL for a hard case |
| `license` | `Utf8` | no | The record's license, worded exactly as its source states it. For a third-party set, copied from that set's entry in `configs/eval-data.toml`; never written into code |
| `publishable` | `Boolean` | no | True only if the record may be committed, shipped or published |
| `flags` | `List<Utf8>` | no | [Flag codes](#flags), sorted; empty for most records |

### Span rules

Every writer checks these before writing and every reader checks them after
reading. A record that breaks one is an error, never silently fixed.

1. `0 <= start < end <= ` the number of code points in `raw`.
2. `start` and `end` are grapheme cluster boundaries.
3. The covered text does not begin or end with a whitespace character
   (Unicode `White_Space`).
4. `label` is one of the 20 labels of the label set named in
   [`test-set.toml`](#set-record-test-settoml) (`label_set = 1`: house,
   category, near, house\_number, road, unit, level, staircase, entrance,
   po\_box, postcode, suburb, city\_district, city, island, state\_district,
   state, country\_region, country, world\_region).
5. Spans are sorted by `start` and do not overlap: each span's `end` is at
   most the next span's `start`.

A label may appear in more than one span. Text outside every span is
unlabelled: separators, and any words the source did not label.

### Flags

| Code | Meaning |
| --- | --- |
| `tie_filled` | One value sat under two or more labels and the converter decided which occurrence is which by label order ([Senzing rule 6](#matching-rules)). Reports give accuracy both with and without these records |

New codes are added to this table; readers ignore codes they do not know.

## Set folder

```
<root>/test-sets/<set-id>/<version>/
  records.zstd.parquet
  test-set.toml
```

Evaluation-only sets (Senzing's) use `<root> = $ADDRS_EVAL_DIR`. The root
for the hold-outs, the hard cases and the ported libpostal cases is fixed
when the first of them is built. A folder holding a large set gets the
plan's btrfs setting for Parquet folders; Senzing's set (under 1 MB) needs
none.

A version folder is written atomically: into a temporary folder beside it,
then renamed. A failed run never leaves a partial set.

### Versions are frozen

A set version is a positive integer, starting at `1`. Once written, a version
folder never changes. Any change to its records, including a change to the
conversion rules or a new source file, makes a new version; writers refuse to
write into a version folder that exists. Reports name the set and version
they were scored on.

## Set record: `test-set.toml`

Records what the set was built from and what was left out. It holds no
address text: an excluded record is listed by its ID and a reason code only,
so the file could be committed if its set ever is.

```toml
format = 1
id = "senzing-test"
version = 1
label_set = 1
tool = "addrs-eval 0.1.0"
publishable = false

[input]
eval_set = "senzing-test"
file = "senzing-test/test_data.csv"
source_version = "v1.2.0"
size = 1365248
sha256 = "db58065bf7508b862e9c6ee68774312bfc7e675192e21b8ee6aa9f7aa32ed51a"
license = "Apache-2.0 (repository license); addresses derived from OpenStreetMap."

[output]
file = "records.zstd.parquet"
size = 436145
sha256 = "…"

[counts]
read = 12868
written = 12755
tie_filled = 66
countries = 88

[counts.excluded]
label_not_found = 101
labels_overlap = 12

[[excluded]]
record_id = "…"
reason = "labels_overlap"
```

(Output hash elided; `excluded` shortened to one entry.)

| Field | Meaning |
| --- | --- |
| `format` | This format's version, `1`. Readers refuse any other |
| `id`, `version` | The set, matching its folder |
| `label_set` | Version of the label set the spans use |
| `tool` | The program that wrote the set and its crate version |
| `publishable` | True only if every record is publishable |
| `input` | The source file. For a third-party set: `eval_set` is its set ID in `configs/eval-data.toml`, `file` is relative to `ADDRS_EVAL_DIR`, and `source_version`, `size`, `sha256` and `license` match that set's entry. Other sets define their `input` when first built |
| `output` | The Parquet file's name, size and [hash](manifest.md#hashing-rule) |
| `counts.read` | Records in the input |
| `counts.written` | Rows in the Parquet file |
| `counts.tie_filled` | Written records flagged `tie_filled` |
| `counts.countries` | Distinct non-null `country` values among written records |
| `counts.excluded` | Excluded records by reason code; only codes that occur. `read = written + ` the sum of these |
| `excluded` | One entry per excluded record, in input order: `record_id` and a [reason code](#exclusion-reasons), nothing else |

The file is deterministic: the same input and the same tool version give the
same bytes. It holds no time of the run; timings go in the tool's report.

## Using a test set

Every model in a report, libpostal's default and Senzing's models included,
is scored on the same written records. Excluded records are left out for all
of them, and the report states how many were excluded from each set and why.
Reports give accuracy on the whole set and on the set without records
flagged `tie_filled`.

## Senzing test set

Input: `$ADDRS_EVAL_DIR/senzing-test/test_data.csv`, set `senzing-test` in
`configs/eval-data.toml` (Senzing/libpostal-data
`files/tests/v1.2.0/test_data.csv`). Evaluation only: never used for
training, and neither the input nor the converted set is ever committed,
shipped or published. Test fixtures are made up, never real rows.

The converter refuses to run if the file's size or SHA-256 differs from the
pinned values.

### Columns

A UTF-8 CSV with a header row and quoted fields. Label columns hold the
label's text, lowercased by Senzing, without offsets; an empty field means the
label is absent.

| Column | Becomes |
| --- | --- |
| `record_id` | `record_id` |
| `full_address` | `raw` |
| `house`, `house_number`, `road`, `po_box`, `unit`, `level`, `staircase`, `suburb`, `city_district`, `city`, `state_district`, `state`, `postcode`, `country`, `world_region`, `category`, `near` | One span each, label = column name, found by the [matching rules](#matching-rules). The file has no `entrance`, `island` or `country_region` column |
| `country_code` | `country`, uppercased. It must be two ASCII letters |
| `source` | `origin`, unchanged (`osm`, `libpostal`, `Libpostal-bug`) |

The other fields are fixed: `set_id = "senzing-test"`, `language` null,
`license` from the set's entry in `configs/eval-data.toml`,
`publishable = false`.

The converter fails, writing nothing, if the header differs from the columns
above or a `record_id` repeats.

### Matching rules

Labels are taken in libpostal's label order (the order in
[span rule 4](#span-rules)).

1. **Candidates.** A candidate for a label is any range of `raw` whose text
   equals the label's value code point for code point once both are
   lowercased: Unicode's full lowercase mapping, one code point at a time
   (no context-dependent rules), with final sigma `ς` counted as `σ`.
   Senzing lowercased most values but not all, and `raw` keeps its case.
   Lowercasing never moves a range's ends: a range must cover whole code
   points of `raw`. A candidate that breaks [span rules](#span-rules) 2 or 3
   is dropped.
2. **Word boundaries.** A candidate is aligned if the code point before it
   (if any) and the code point after it (if any) are neither alphabetic nor
   numeric (Unicode `Alphabetic`, or general category `Nd`, `Nl` or `No`).
   If a label has any aligned candidates, only those are kept; otherwise all
   its candidates are kept. (Unaligned matches are needed for scripts
   written without spaces, such as Japanese and Chinese.)
3. **No candidate.** If a label has no candidate, the record is excluded:
   `label_not_found`.
4. **Placements.** A placement chooses one candidate per label so that no two
   overlap.
5. **No placement.** If there is none, the record is excluded:
   `labels_overlap`.
6. **Ties.** If more than one placement exists, keep only those in which,
   for every two labels with the same value, the label earlier in libpostal's
   order has the earlier span. If exactly one remains, the record is written
   with that placement and flagged `tie_filled`.
7. **Ambiguous.** If none or more than one remains, the record is excluded:
   `ambiguous`. So is a record whose search tries more than 100,000
   candidate choices, so that no input can make the search run on.

When a record is written, its spans are sorted by `start`.

### Exclusion reasons

| Code | Meaning |
| --- | --- |
| `label_not_found` | A label's value does not occur in `raw` (rules 1–3) |
| `labels_overlap` | Every placement has two overlapping labels (rule 5) |
| `ambiguous` | More than one placement, not settled by label order (rule 7) |
| `invalid_field` | `raw` is empty, every label is empty, or `country_code` is not two ASCII letters |

### Report

One line on standard output:

```
senzing-test 1: 12868 read, 12755 written, 113 excluded (101 label_not_found, 12 labels_overlap), 66 tie_filled, 88 countries
```
