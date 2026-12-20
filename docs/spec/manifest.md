# Manifests and source licenses

Four formats: the **raw manifest** (`_manifest.json`) that describes a raw
version folder; the **source registry** (`configs/sources.toml`) that gives
each dataset its license and attribution; the **upstream address sources**
(`configs/upstream-sources.toml`) that license the many sources inside the
aggregated address datasets; and the **adopted-source manifest**
(`manifest.toml`) that `datagen adopt` writes after checking a raw folder
against the first two. Folder layout is in [data-layout.md](data-layout.md).

```mermaid
flowchart LR
  raw["$ADDRS_RAW_DIR/…/_manifest.json<br/>files, sizes, SHA-256"] --> adopt["datagen adopt<br/>checks every file"]
  reg["configs/sources.toml<br/>license, attribution"] --> adopt
  adopt --> out["$ADDRS_WORK_DIR/sources/…/manifest.toml"]
```

## Hashing rule

Every hash in these formats is **SHA-256 over the file's exact bytes**:
the whole file, from first byte to last, with no decompression, line-ending
change or other normalization. It is written as 64 lowercase hexadecimal
characters. A compressed file is hashed as compressed: `allCountries.zip` is
hashed, not the `allCountries.txt` inside it.

A size check comes before every hash check, since it costs nothing and
catches truncated files.

## Raw manifest: `_manifest.json`

One per raw version folder, at `<pipeline>/<product>/<version>/_manifest.json`.
Written by eltr today and by `datagen fetch` later, in the same format.
JSON, UTF-8. This is eltr's format 1, as defined in eltr's
`source/src/manifest.py`.

```json
{
 "manifest": 1,
 "pipeline": "geonames",
 "product": "postal_codes",
 "version": "2026-12-16",
 "source": {"kind": "http", "id": "zip/"},
 "selection": {"include": ["allCountries.zip", "*_full.csv.zip"]},
 "complete": true,
 "created_at": "2026-12-16T03:36:54Z",
 "updated_at": "2026-12-16T03:36:58Z",
 "code_version": "eltr@5851b27",
 "total_files": 4,
 "total_bytes": 44998202,
 "files": [
  {
   "path": "CA_full.csv.zip",
   "size": 6397758,
   "sha256": "e233fc89e050b347d245bec2eb573943091ffa03e5420173eebc1c9b4a3bc6b2",
   "vendor": {"modified": "2026-12-16T02:52:35+00:00"}
  }
 ]
}
```

(`files` shortened to one entry.)

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `manifest` | integer | yes | Format version. Only `1` exists |
| `pipeline` | string | yes | Provider folders above the product, joined with `/` |
| `product` | string | yes | Dataset name |
| `version` | string | yes | Release label, as the provider writes it |
| `source` | object | yes | Where the data came from. `kind` (string) is always present; the other keys depend on `kind` (table below) |
| `selection` | object or null | yes | Filters the download applied (for example `include` globs); null if it took everything |
| `complete` | boolean | yes | True only when every selected file is present and hashed |
| `note` | string | no | Free-text note, for data collected by hand |
| `created_at`, `updated_at` | string or null | yes | When the manifest was first and last written, RFC 3339 UTC |
| `code_version` | string or null | yes | Commit of the program that wrote it, for example `eltr@500aea4`; `-dirty` is appended if the working tree had changes |
| `total_files` | integer | yes | Number of entries in `files` |
| `total_bytes` | integer | yes | Sum of `files[].size` |
| `files` | array | yes | One entry per data file, sorted by `path` |
| `files[].path` | string | yes | Path relative to the version folder ([path rules](data-layout.md#paths-inside-a-version-folder)) |
| `files[].size` | integer | yes | Size in bytes |
| `files[].sha256` | string | yes | [Hash](#hashing-rule) of the file |
| `files[].vendor` | object | no | The provider's own validators (ETag, MD5, modification time). Opaque to addrs |
| `partial` | object | no | Unfinished downloads: path → the provider's validator for the bytes in its `.partial` file. Present only while a download is incomplete |

`source` kinds seen so far:

| `kind` | Other keys |
| --- | --- |
| `s3` | `id`, `bucket`, and `key` (one object) or `prefix` (a folder) |
| `http` | `id`, optional `url` |
| `openaddresses` | `id`, `collection_id` |
| `manual` | optional `url` (collected by hand, recorded by eltr's `register`) |

### Versioning

A reader refuses any `manifest` value other than the one it knows. Fields
may be added without changing the version; readers ignore fields they don't
know. A change to the meaning of an existing field, or a new required
field, needs a new format version, agreed between eltr and addrs and
recorded here.

## Source registry: `configs/sources.toml`

**Difference from `upstream-sources.toml`:** `sources.toml` licenses whole
datasets, one entry per `pipeline/product`, and is what `datagen adopt`
checks; the upstream sources inside an aggregated address dataset are
licensed in [`upstream-sources.toml`](#upstream-address-sources-configsupstream-sourcestoml).

Committed to the repository. It gives every source that addrs uses its
license and attribution, because raw manifests carry neither. A source
needs an entry here before `datagen adopt` accepts any of its versions. One
entry covers every version of a `pipeline/product`.

```toml
[[source]]
pipeline = "geonames"
product = "postal_codes"
name = "GeoNames postal codes"
homepage = "https://www.geonames.org/export/zip/"
license = "CC-BY-4.0"
attribution = "…"                    # verbatim, see below
attribution_from = "https://…"       # where the text was copied from
attribution_retrieved = 2026-12-20   # when it was copied

[[source.notice]]
files = ["GB_full.csv.zip"]
text = "…"                           # verbatim
from = "https://…"
retrieved = 2026-12-20

[[source]]
pipeline = "overture"
product = "addresses"
name = "Overture Maps addresses"
homepage = "https://docs.overturemaps.org/guides/addresses/"
per_record = true
license_from = "sources[].license on each record"
```

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `pipeline`, `product` | string | yes | Matches the raw manifest's fields. Each pair appears once |
| `name` | string | yes | Human-readable name, used in reports and `ATTRIBUTION.md` |
| `homepage` | string | yes | The source's own page |
| `license` | string | one of `license` or `per_record` | The license of every record in the source, as an SPDX license expression |
| `per_record` | boolean, always `true` | one of `license` or `per_record` | The license differs from record to record and is resolved at ingest |
| `license_from` | string | with `per_record` | Where ingest finds each record's license, in words |
| `attribution` | string | with `license`; optional with `per_record` | Attribution text, verbatim |
| `attribution_from` | string | with `attribution` | URL of the document the text was copied from |
| `attribution_retrieved` | date | with `attribution` | When it was copied |
| `notice` | array of tables | no | Extra notices that apply to some files of the source |
| `notice.files` | array of strings | yes | File paths, as in the raw manifest, that the notice covers |
| `notice.text`, `notice.from`, `notice.retrieved` | string, string, date | yes | Verbatim text, its source URL, when it was copied |

Rules:

- **Licenses are SPDX.** A `license` value is an SPDX license expression.
  Each identifier in it is on the [SPDX License List](https://spdx.org/licenses/)
  (`ODbL-1.0`, `CC-BY-4.0`, `CDLA-Permissive-2.0`, `Apache-2.0`), or is a
  `LicenseRef-…` identifier when the list has none.
- **Attribution and notice texts are copied verbatim** from the source's own
  documentation, and the URL and date are recorded next to them. They are
  never paraphrased or written from memory. The Royal Mail notice for
  GeoNames' `GB_full` comes from GeoNames' own readme.
- **Per-record sources never fall back to a default.** For an entry with
  `per_record = true`, ingest rejects any record whose license it can't
  resolve (licensing rule 1 under
  [Licensing and data provenance](../design/plan.md#licensing-and-data-provenance)).
  The entry has no `license` field, so there is nothing to fall back to.
- **`per_record` only when the provider has no single license.** If the
  provider licenses a dataset as a whole, its entry uses `license`, even if
  its records also carry a license of their own.
- **Ingest reports what licensing rejected.** For a per-record source,
  ingest counts the records it rejected for licensing, per dataset and per
  upstream source (for example each Overture `sources[].dataset`, or each
  OpenAddresses source), and puts the counts in its report. A per-record
  dataset that loses all of its records is an error.
- Unknown fields, a missing required field, both or neither of `license`
  and `per_record`, a `notice.files` path that isn't in the dataset, and a
  duplicate `pipeline`/`product` pair are all errors.

## Upstream address sources: `configs/upstream-sources.toml`

**Difference from `sources.toml`:** `upstream-sources.toml` licenses the
upstream sources *inside* the aggregated address datasets (OpenAddresses,
Overture addresses), which `sources.toml` lists only as per-record sources;
ingest reads it, not `datagen adopt`.

Committed to the repository. Address data that arrives through OpenAddresses
or Overture addresses comes from many upstream sources: national and state
registers, counties, cities. This file is one reviewed list of them,
whichever path they arrive by. Every entry is reviewed by the project
maintainer before it is committed.

Ingest resolves a record's license through this file when the record:

- comes from OpenAddresses. Every OpenAddresses record resolves here: the
  per-source `.meta` files record a license text or URL, never an SPDX ID.
  Share-alike sources stay excluded until reviewed (the "Share-alike
  sources" row under
  [Licensing and data provenance](../design/plan.md#licensing-and-data-provenance)).
- comes from Overture with `sources[].license` set to
  `LicenseRef-Proprietary`. Such records are neither rejected wholesale nor
  treated as open.

Two kinds of entry keep the review tractable:

| Kind | Covers | Gives |
| --- | --- | --- |
| **License entry** | Every upstream source whose license is recorded with one exact license text or URL, matched byte for byte as OpenAddresses records it | The SPDX or `LicenseRef-…` ID that text or URL means |
| **Source entry** | One upstream source with special terms | The upstream source, named in both systems (its OpenAddresses source ID, and how Overture records name it in `sources[]`); its license name; the URL of its terms; its attribution copied verbatim with the URL and date; the build profiles it may be used in; optionally `prefer = "overture"` with a one-line reason |

Rules:

- **A source entry takes precedence** over any license entry that would
  also cover that source.
- **Nothing is covered by default.** A record whose upstream source is
  covered by neither kind of entry is rejected, and counted in the rejection
  report under that upstream source.
- **Review goes in order of record count.** Candidate entries, license texts
  or URLs and upstream sources alike, are presented for review largest
  first, by the number of records they would cover.
- **An upstream source that arrives by both paths is kept once.** Ingest
  deduplicates whole sources, not records: when a source reaches addrs
  through both OpenAddresses and Overture, it drops every record of that
  source from the path not preferred.
  - **The OpenAddresses copy is preferred by default.** It is closer to the
    upstream register, comes from a newer collection, and carries the
    license metadata that license entries map.
  - **A source entry can override this** with `prefer = "overture"` and a
    one-line reason.
  - **A source that only one path has** is kept from that path.
  - **The rejection report lists every source dropped as a duplicate,** with
    its record counts.

The field names, how an upstream source is matched across OpenAddresses'
source names and Overture's `sources[].dataset`, and the checks run on the
file are specified with ingest (#29).

## Adopted-source manifest: `manifest.toml`

Written by `datagen adopt` at
`$ADDRS_WORK_DIR/sources/<pipeline>/<product>/<version>/manifest.toml`, one
per adopted dataset version. It records that every file listed in the raw
manifest was present and matched its size and hash, together with the
source's license. Later stages read their inputs through these files, after
the [cheap checks](data-layout.md#checks-before-a-later-stage-reads-a-dataset)
in the layout spec, and a run's manifest (licensing rule 4) will refer to them; that run manifest is
specified when the first stage that writes it is built.

**Change from issue #5.** The issue described one `manifest.toml` under
`$ADDRS_WORK_DIR`. This spec uses one file per dataset version instead:
adopting one dataset never rewrites another's record, each file can be
checked and referred to on its own, and a re-adopted version replaces only
its own file. See the [decision log](../design/decision-log.md).

```toml
format = 1
pipeline = "geonames"
product = "postal_codes"
version = "2026-12-16"
tool = "datagen 0.1.0"

[raw]
dir = "geonames/postal_codes/2026-12-16"
manifest_sha256 = "…"
code_version = "eltr@5851b27"
created_at = "2026-12-16T03:36:54Z"
updated_at = "2026-12-16T03:36:58Z"
total_files = 4
total_bytes = 44998202

[raw.source]
kind = "http"
id = "zip/"

[raw.selection]
include = ["allCountries.zip", "*_full.csv.zip"]

[license]
name = "GeoNames postal codes"
homepage = "https://www.geonames.org/export/zip/"
license = "CC-BY-4.0"
attribution = "…"
attribution_from = "https://…"
attribution_retrieved = 2026-12-20

[[license.notice]]
files = ["GB_full.csv.zip"]
text = "…"
from = "https://…"
retrieved = 2026-12-20

[[file]]
path = "geonames/postal_codes/2026-12-16/CA_full.csv.zip"
size = 6397758
sha256 = "e233fc89e050b347d245bec2eb573943091ffa03e5420173eebc1c9b4a3bc6b2"
```

| Field | Meaning |
| --- | --- |
| `format` | This format's version, `1`. Readers refuse any other |
| `pipeline`, `product`, `version` | Copied from the raw manifest |
| `tool` | `datagen` and its crate version |
| `raw.dir` | The raw version folder, relative to `ADDRS_RAW_DIR` |
| `raw.manifest_sha256` | [Hash](#hashing-rule) of the `_manifest.json` file as read, so the full raw record (vendor validators included) can be matched later |
| `raw.code_version`, `raw.created_at`, `raw.updated_at`, `raw.total_files`, `raw.total_bytes` | Copied from the raw manifest; a null value is left out |
| `raw.source`, `raw.selection` | Copied from the raw manifest as tables; null values are left out, and so is `raw.selection` when it is null. `raw.note` is copied when present |
| `license` | The source's whole `sources.toml` entry, copied, minus `pipeline` and `product` |
| `file` | One entry per data file, sorted by `path` |
| `file.path` | Relative to `ADDRS_RAW_DIR` (so it starts with `raw.dir`) |
| `file.size`, `file.sha256` | Checked against the file on disk |

The file is **deterministic**: adopting the same raw folder with the same
registry entry and the same `datagen` version gives the same bytes. It
holds no time of the adopt run, and keys are written in the order above.
Timings go in adopt's report, not here. It is written atomically (a
temporary file, then a rename), so a failed run never leaves a partial
manifest.

### What `datagen adopt` checks

`datagen adopt --manifest <path>...` takes one or more raw manifests. A
relative path is taken relative to `ADDRS_RAW_DIR`
(`geonames/postal_codes/2026-12-16/_manifest.json`), so a command never
writes out the root; an absolute path must still be under it. Each
dataset is checked on its own: one that fails writes nothing and leaves any
earlier `manifest.toml` for it untouched; the others still go ahead. The
command exits with an error if any dataset failed.

Errors:

- The manifest can't be read or isn't valid JSON, `manifest` isn't `1`, or
  a required field is missing or has the wrong type.
- The manifest isn't under `ADDRS_RAW_DIR`, or its folder's path relative to
  `ADDRS_RAW_DIR` isn't `<pipeline>/<product>/<version>`.
- `complete` is false, or `partial` has any entry.
- A file path breaks the [path rules](data-layout.md#paths-inside-a-version-folder),
  appears twice, or names a bookkeeping file.
- A file has no `sha256`, or one that isn't 64 lowercase hexadecimal
  characters.
- `total_files` or `total_bytes` doesn't match `files`.
- A listed file is missing, isn't a regular file, or has a symlink anywhere
  in its path ([symlink rule](data-layout.md#symlinks); nothing is
  followed).
- A file's size differs from `size`, or its hash differs from `sha256`.
- `configs/sources.toml` has no entry for the dataset's `pipeline`/`product`,
  or the entry breaks a [registry rule](#source-registry-configssourcestoml).

Warnings, named one by one in the report:

- A data file in the version folder that the manifest doesn't list, or a
  symlink found there (not followed). `datagen` never reads either.

The report gives, for each dataset and in total: files, bytes, hashes
verified, warnings, time taken and read speed.
