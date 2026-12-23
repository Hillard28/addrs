# Manifests and source licenses

Six formats: the **raw manifest** (`_manifest.json`) that describes a raw
version folder; the **source registry** (`configs/sources.toml`) that gives
each dataset its license and attribution; the **upstream address sources**
(`configs/upstream-sources.toml`) that license the many sources inside the
aggregated address datasets; the **adopted-source manifest**
(`manifest.toml`) that `datagen adopt` writes after checking a raw folder
against the first two; the **stage manifest** (`stage.toml`) that every
later stage writes beside its output; and the **run manifest** (`run.toml`)
that describes a whole build. Folder layout is in
[data-layout.md](data-layout.md).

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
maintainer before it is committed. **Nothing is covered by default:** a
record that no entry covers is rejected and counted under its upstream
source.

```toml
format = 1

[reviewed]
openaddresses = "openaddresses/global/2026-12-14"
overture = "overture/addresses/2026-11-18.0"

# Every source recorded with exactly this text and URL.
[[license]]
text = "CC-BY 4.0"
url = "https://creativecommons.org/licenses/by/4.0/"
license = "CC-BY-4.0"
license_name = "Creative Commons Attribution 4.0 International"
requires = "name"
terms = "https://creativecommons.org/licenses/by/4.0/legalcode"
terms_retrieved = 2026-12-22

# Sources with the same terms and the same attribution.
[[source]]
name = "…"
openaddresses = ["br/mg/statewide", "br/sp/statewide"]
license = "LicenseRef-…"
license_name = "…"
share_alike = false
requires = "name"
attribution = "…"                    # verbatim
attribution_from = "https://…"
attribution_retrieved = 2026-12-22
terms = "https://…"
terms_retrieved = 2026-12-22
profiles = ["full", "permissive"]

# A register that Overture takes directly, under a name of its own.
[[source]]
name = "…"
openaddresses = ["nl/countrywide"]
overture = { provider = "pdok", dataset = "BAG Light" }
license = "CC0-1.0"
license_name = "Creative Commons Zero v1.0 Universal"
requires = "nothing"
terms = "https://…"
terms_retrieved = 2026-12-22
profiles = ["full", "permissive"]

# Reviewed, and not to be used.
[[source]]
name = "…"
openaddresses = ["us/wa/spokane"]
refused = "CC BY-NC-SA 4.0 forbids commercial use."
terms = "https://creativecommons.org/licenses/by-nc-sa/4.0/legalcode"
terms_retrieved = 2026-12-22
```

(An illustration of the format, not reviewed entries.)

### Terms used here

- **License block:** the `license` value of an OpenAddresses `.meta` file:
  either `false` or a table. Only the `.meta` files of the `addresses`
  layer count.
- **Source name:** the `source_name` of a `.meta` file, for example
  `tw/tpe/regionwide`. A source can have several files.
- **File name:** `<source_name>-addresses-<name>`, the file's path in the
  collection without `.geojson`, for example
  `tw/tpe/regionwide-addresses-state`. No source name contains
  `-addresses-`, so a file name is never mistaken for a source name.
- **Flagged block:** a block whose `share-alike` or `presumed` is `true`.
  One source spells the first key `share alike`; both spellings are read.

### Fields

Top level:

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `format` | integer | yes | This format's version, `1`. Readers refuse any other |
| `reviewed.openaddresses`, `reviewed.overture` | string | yes | The [dataset ID](records.md#terms) of the release the whole file was reviewed against ([new releases](#new-releases)) |
| `license` | array of tables | no | License entries |
| `source` | array of tables | no | Source entries |

A **license entry** covers every OpenAddresses file whose block has exactly
its text and URL:

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `text`, `url` | string | at least one | The block's `text` and `url`, [byte for byte](#license-entries) |

A **source entry** covers the upstream sources it names:

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `name` | string | yes | Human-readable name of the publisher or register, used in reports and `ATTRIBUTION.md` |
| `openaddresses` | array of strings | yes | The source names and file names it covers. Exact names, no wildcards. Empty only with `overture`, and then it says that OpenAddresses doesn't have the source |
| `overture` | table of `provider` and `dataset` | for a source Overture doesn't name by its OpenAddresses source name | How Overture's `sources[]` names the source ([matching](#matching-a-source-across-the-two-systems)) |
| `prefer` | string, always `"overture"` | no | Keep the Overture copy, not the OpenAddresses one |
| `prefer_reason` | string | with `prefer` | Why, in one line |

Both kinds then have **either** a license **or** a refusal, never both:

| Field | Type | License | Refusal | Meaning |
| --- | --- | --- | --- | --- |
| `refused` | string | not allowed | yes | Why the terms can't be accepted, in one line |
| `terms` | string | yes | yes | URL of the page the decision was based on. Where the source publishes no terms, the page that says so or records what is known, for example the OpenAddresses source definition |
| `terms_retrieved` | date | yes | yes | When it was read |
| `license` | string | yes | not allowed | An SPDX license expression, under the same rule as in [`sources.toml`](#source-registry-configssourcestoml) |
| `license_name` | string | yes | not allowed | The license's full name |
| `share_alike` | boolean | when `license` has a `LicenseRef-…` identifier, and only then | not allowed | Whether adapted data must stay under the same license. For SPDX identifiers `datagen` knows the answer |
| `requires` | string | yes | not allowed | What the license asks for as attribution: `"nothing"`, `"name"` or `"wording"` ([attribution](#attribution)) |
| `attribution`, `attribution_from`, `attribution_retrieved` | string, string, date | source entries only: all three unless `requires = "nothing"` | not allowed | Attribution, copied verbatim from the source's own documentation, its URL, and when it was copied |
| `profiles` | array of strings | source entries only: yes, at least one | not allowed | The [build profiles](#build-profiles) the source may be used in: `"full"`, `"permissive"` |

### License entries

- **Text and URL are matched together,** byte for byte, with nothing
  trimmed or case-folded. A field the entry leaves out must be absent from
  the block. One text appears with many URLs and one URL with several
  texts: `CC BY 4.0` stands beside 11 different URLs, some of them a
  source's own terms page.
- **A block with neither text nor URL never matches,** and neither does
  `"license": false`. Such sources need a source entry.
- **Only for terms that are exactly the license named.** If the page behind
  the text or URL adds any condition, its sources need a source entry, and
  that entry's `license` is a `LicenseRef-…` identifier, not the license
  the terms build on. Example: `au/countrywide` (G-NAF). Its license is
  based on CC BY 4.0 and adds a restriction on using the data for mail, so
  `CC-BY-4.0` would be wrong.
- **A license entry never licenses a flagged block.** A source marked
  share-alike, or whose license OpenAddresses only presumes, needs a source
  entry. A *refusal* does cover flagged blocks.
- **A license entry never gives a share-alike license.** Share-alike
  sources are reviewed one by one, each with a source entry. A license
  entry's sources may therefore be used in either profile.

### Source entries

- **One entry may name several sources or files** when their terms and
  their attribution are the same. Brazil's 27 state sources, with one
  publisher and one identical block, are the model case.
- **Each name appears once in the whole file.** The same source or file
  name in two entries is an error. An entry may name a source and another
  entry one of its files: the names differ, and the file's entry wins for
  that file.

### Resolving an OpenAddresses file

Every OpenAddresses record resolves here, by the `.meta` of its file. The
first rule that applies decides:

1. a source entry that names the file;
2. a source entry that names the source;
3. a license entry that matches the block's text and URL, within the rules
   above, and whose [attribution requirement](#attribution) the block meets.

| Result | The file's records |
| --- | --- |
| The entry has a license | *Covered:* they get the entry's `license`, unless the source is dropped as a [duplicate](#sources-that-arrive-by-both-paths) |
| The entry is a refusal | Rejected as `license_refused` |
| No rule applies | Rejected as `license_not_covered` |

Files of one source are resolved separately. In the 2026-12-14 collection,
13 sources have files with different blocks.

### Matching a source across the two systems

- **By default,** an Overture record with `provider = "open_addresses"`
  comes from the OpenAddresses source whose source name equals its
  `dataset`. This holds for all 444 such datasets in 2026-11-18.0. No entry
  is needed to say so.
- **Any other provider needs a source entry** with `overture`, whatever
  license its records carry. Without one its records are rejected as
  `license_not_covered`. The entry's `openaddresses` says whether
  OpenAddresses has the same source: exactly one source name, or an empty
  list. Names alone would miss these pairs and keep both copies.

The 2026-11-18.0 release has five such providers:

| `provider` | `dataset` | Overture records | Same register in OpenAddresses 2026-12-14 |
| --- | --- | ---: | --- |
| `us_dot` | `National Address Database` | 85,538,791 | none |
| `pdok` | `BAG Light` | 9,997,689 | `nl/countrywide` (9,935,156 records) |
| `cuzk` | `ČÚZK` | 3,022,663 | `cz/countrywide` (2,998,722) |
| `gurs` | `GURS` | 580,377 | `si/countrywide` (573,634) |
| `stadfangaskra` | `Stadfangaskrá` | 139,777 | `is/countrywide` (140,100) |

The National Address Database combines state and county data that
OpenAddresses may also hold as separate sources. Whole-source deduplication
can't see that overlap; it is measured when Overture addresses are ingested
(#88).

### Sources that arrive by both paths

An upstream source is kept once. Whole sources are deduplicated, never
single records, and **licenses are resolved first**, so a copy that can't be
used never displaces one that can. For each Overture source, the first rule
that applies decides:

1. **Refused:** a source entry refuses the source, or any of its
   OpenAddresses files resolves to a refusal. The Overture copy is rejected as `license_refused`.
2. **Share-alike and not reviewed:** one of its OpenAddresses files has a
   block marked share-alike and no source entry. The Overture copy is
   rejected as `license_not_covered`, whatever license Overture gives it.
3. **Kept from OpenAddresses:** at least one of its OpenAddresses files is
   covered. The Overture copy is dropped as `duplicate_source`. With
   `prefer = "overture"`, the OpenAddresses files are dropped instead, and
   rule 4 applies.
4. **Kept from Overture,** with the license of its source entry if it has
   one, otherwise the record's own `sources[].license`. That license is
   used only if it is present, is not `LicenseRef-Proprietary`, and is not
   share-alike, `-NC` or `-ND`; otherwise the record is rejected as
   `license_not_covered` (`license_missing` if there is none).

So a share-alike block or a refusal applies to the source on both paths: a
refused source never comes back through Overture. A `presumed` block has no
such effect.

- **OpenAddresses is preferred** because its copy is closer to the upstream
  register, comes from a newer collection, and carries the license metadata
  that license entries match.
- **The order of the two ingests doesn't matter.** The Overture ingest works
  from this file and the reviewed collection's `.meta` files, not from the
  OpenAddresses ingest's output.
- **The rejection report lists every source dropped as a duplicate,** with
  its record counts.

### Attribution

`requires` says what the license asks for:

| Value | In a license entry | In a source entry |
| --- | --- | --- |
| `"nothing"` | Covers every matching file | No `attribution` needed |
| `"name"` | Covers a matching file only if its block has an `attribution name` that isn't blank | `attribution` is the name, copied from the source |
| `"wording"` | Covers no file: every source under this license needs a source entry | `attribution` is the prescribed wording, copied from the source |

A `"wording"` license entry still records that the license was reviewed and
what it is; the review list then shows its sources as needing a source
entry.

Where the publisher gives separate wording for adapted material, the source
entry uses that one.

For a file covered by a license entry, the attribution is the block's
`attribution name`, unchanged. OpenAddresses contributors wrote these names;
they are **not copied from the source's own documentation**. This is the one
exception to the verbatim rule in
[`sources.toml`](#source-registry-configssourcestoml), and the text is never
shown as if it were the source's own. It is always kept with:

| Kept | Value |
| --- | --- |
| Who recorded it | OpenAddresses, stated wherever the text is shown |
| License URL | The block's `url`, when it has one |
| Where it was recorded | The `.meta` file's `source`: the URL of the OpenAddresses source definition, fixed to a commit |

A name that is present is kept even when `requires` is `"nothing"`. How
these texts reach `ATTRIBUTION.md`, and the attribution of sources kept from
Overture under their own license, are specified in #30.

### Build profiles

A source entry's `profiles` lists where the source *may* be used; the
profile's license allowlist (#72) must allow its license as well.

| License | `permissive` | `full` |
| --- | --- | --- |
| Not share-alike | allowed | allowed |
| `ODbL-1.0` | refused | allowed |
| Any other share-alike license, CC BY-SA included | refused | refused |
| Any `-NC` or `-ND` license | refused | refused |

A share-alike license other than ODbL-1.0 is refused in `full` because
`full` data is published under ODbL-1.0. Such a source can have no license
here until that is decided separately, and neither can a `LicenseRef-…`
license with `share_alike = true`: it is left without an entry, or refused.
A refusal is reversed by replacing the entry. In a license expression with
several identifiers, each one counts.

A source whose terms add a condition that ODbL-1.0 may not allow, such as
G-NAF's restriction on mail, is kept out of `full` until the legal review
before release. `datagen` can't check this; the reviewer leaves `full` out
of `profiles`.

### New releases

An entry has no version: it covers its sources in every release. The file
as a whole names the two releases it was reviewed against, and ingest
**refuses any other release** of either dataset. Moving to a new release:

1. The new release is adopted, and the reviewed one is kept.
2. `datagen` compares the two and prints what changed:

   | OpenAddresses, per file | Overture, per provider and dataset |
   | --- | --- |
   | New and removed sources and files | New and removed pairs |
   | Changed license `text` or `url`, `false` to a block and back | Changed `license` |
   | Changed `share-alike`, `presumed` or `attribution` flag | |
   | Changed `attribution name` | |

3. The maintainer reviews the changes, corrects the entries and updates
   `reviewed`, in one pull request.

Terms can change on a source's website with no change in either dataset.
`terms_retrieved` shows how old each reading is; terms are read again when
a source's entry is changed.

### Review

Candidate entries are presented largest first, by the number of records they
would cover (`count` in the `.meta` file): text and URL pairs for license
entries, sources for source entries. Each candidate shows the block's
`remarks` and any key this spec doesn't name, since either may hold a
condition, and the license Overture gives the same source.

Sizes in the 2026-12-14 collection, `addresses` layer:

| | Files | Records |
| --- | ---: | ---: |
| All | 3,151 | 835,055,620 |
| Block with a text or URL | 794 | 476,272,442 |
| … of these, not flagged (a license entry can cover them) | 755 | 471,254,172 |
| Block with neither: source entry only | 283 | 110,836,971 |
| `"license": false`: source entry only | 2,074 | 247,946,207 |

The 755 files have 274 distinct pairs; the 40 largest cover 90% of their
records.

### Checks

`datagen` reports every problem it finds, naming the entry. Any problem
stops the ingest. On the file itself:

- It is missing, isn't valid TOML, `format` isn't `1`, or `reviewed` is
  incomplete or isn't two dataset IDs, one of `openaddresses/global` and
  one of `overture/addresses`.
- An unknown field, a missing required field, a field not allowed for the
  entry's kind, a blank string, or a date with a time.
- An entry with both `license` and `refused`, or neither.
- A `license` that isn't an SPDX expression of known identifiers and
  `LicenseRef-…` identifiers, is `LicenseRef-Proprietary`, or contains an
  `-NC` or `-ND` identifier; a missing or misplaced `share_alike`.
- A license entry with neither `text` nor `url`, with the same pair as
  another entry, or with a share-alike license.
- A source entry whose `profiles` is empty, repeats or misnames a profile,
  or lists one the [table above](#build-profiles) refuses.
- A name in `openaddresses`, or an `overture` pair, that appears twice in
  the file; a name containing `*` or `?`.
- `openaddresses` empty without `overture`; more than one name, or a file
  name, beside `overture`; `overture` that only repeats the default match.
- `prefer` without `prefer_reason` or the reverse, on a refusal, or on an
  entry that names a single file.

Against the releases, checked by each ingest for the release it reads and by
the review command for both:

- The dataset being ingested isn't the one `reviewed` names.
- An `openaddresses` name or `overture` pair that isn't in the release.
- An entry with `prefer = "overture"` whose source Overture doesn't have.

A license entry that matches no file is a warning.

## Adopted-source manifest: `manifest.toml`

Written by `datagen adopt` at
`$ADDRS_WORK_DIR/sources/<pipeline>/<product>/<version>/manifest.toml`, one
per adopted dataset version. It records that every file listed in the raw
manifest was present and matched its size and hash, together with the
source's license. Later stages read their inputs through these files, after
the [cheap checks](data-layout.md#checks-before-a-later-stage-reads-a-dataset)
in the layout spec, and the [run manifest](#run-manifest-runtoml) refers to
them by hash.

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

## Stage outputs: `stage.toml`

Every `datagen` stage after adopt (ingest, normalize, enrich, generate and
the ones built later) runs under the rules of this section: how it knows its
inputs are unchanged, how it writes its output, and what it records.

```mermaid
flowchart LR
  adopted["sources/…/manifest.toml<br/>adopted dataset"] --> a["ingest/&lt;dataset&gt;/<br/>tables + stage.toml"]
  cfg["configs/, templates/, …<br/>hashed files"] --> a
  a -->|outputs_sha256| b["next stage's folder<br/>tables + stage.toml"]
  cfg --> b
  b --> run["runs/&lt;profile&gt;/run.toml"]
```

A stage writes one **output folder** under `$ADDRS_WORK_DIR`, for example
`ingest/geonames/postal_codes/2026-12-16`. The folder's path relative to
`ADDRS_WORK_DIR`, written with `/`, is the output's name everywhere below.
The spec of each stage's data says which folders it writes. The folder
holds the stage's files and one `stage.toml`:

```toml
format = 1
stage = "ingest geonames/postal_codes"
folder = "ingest/geonames/postal_codes/2026-12-16"
revision = 1
tool = "datagen 0.1.0"
commit = "cfc87b061b361cabfd01dfb54fb297a876d01812"
dirty = false
outputs_sha256 = "…"

[[input.dataset]]
id = "geonames/postal_codes/2026-12-16"
files_sha256 = "…"
license = "CC-BY-4.0"

[[output]]
path = "postcodes/part-00000.zstd.parquet"
size = 41234567
rows = 1845321
sha256 = "…"

[[output]]
path = "rejections.toml"
size = 312
sha256 = "…"
```

A later stage's inputs look like this:

```toml
[seeds]
generate = 1

[parameters]
profile = "full"

[[input.stage]]
folder = "normalize/openaddresses/global/2026-12-14"
outputs_sha256 = "…"

[[input.file]]
root = "repository"
path = "configs/variations.toml"
sha256 = "…"

[[input.folder]]
root = "repository"
path = "templates"
sha256 = "…"
```

The OpenAddresses and Overture address ingests also have:

```toml
[[input.values]]
root = "repository"
path = "configs/upstream-sources.toml"
sha256 = "…"
```

(All are illustrations: later stages' names, folders and parameters are
set when they are built.)

| Field | Meaning |
| --- | --- |
| `format` | This format's version, `1`. Readers refuse any other |
| `stage` | The stage's name. Ingest is one stage per `pipeline/product`, since each has its own code |
| `folder` | The output folder |
| `revision` | The stage's [revision](#stage-revisions) |
| `tool` | `datagen` and its crate version |
| `commit`, `dirty` | The [commit](#commit) the stage ran from |
| `outputs_sha256` | [Digest](#digest-of-several-files) of every `output` |
| `seeds` | Each [seed](#seeds-and-randomness) the stage used, by name. Left out when it uses none |
| `parameters` | Every flag or setting that can change the output and isn't in a hashed file. Left out when there are none |
| `input.dataset` | One per adopted dataset read, sorted by `id`: the [dataset ID](records.md#terms), `files_sha256`, and `license` or `per_record = true` |
| `input.dataset.files_sha256` | [Digest](#digest-of-several-files) of the adopted manifest's `file` entries |
| `input.stage` | One per upstream output folder read, sorted by `folder`, with the `outputs_sha256` in its `stage.toml` |
| `input.file` | One per other file read, sorted by `root` then `path`: its [hash](#hashing-rule), and its path relative to `root` |
| `input.folder` | The same for a folder read as a whole, with the [digest](#digest-of-several-files) of every file in it |
| `input.values` | The same for `configs/upstream-sources.toml`, with the [hash of its values](#hash-of-upstream-sourcestoml) in place of the file's |
| `root` | `repository`, `work` (`ADDRS_WORK_DIR`) or `eval` (`ADDRS_EVAL_DIR`) |
| `output` | One per file in the folder except `stage.toml`, sorted by `path`: path relative to the folder, size, [hash](#hashing-rule), and `rows` for Parquet files |

Keys are written in this order and sorting is by UTF-8 bytes. The file holds
no times, thread counts, memory settings, absolute paths or host names;
those go in the stage's printed report, with the output size, row count and
time taken. The same inputs, revision and commit give the same bytes.

Readers of a stage's output, later stages included, read the files its
`stage.toml` lists and no others.

### Digest of several files

One hash stands for a set of files: the SHA-256 of a text with one line per
file, sorted by path, each line being the file's hash, two spaces, its path
and a newline (`\n`). That is `sha256sum`'s own output, so a digest can be
checked without `datagen`. For an output folder:

```sh
find . -type f ! -path ./stage.toml -printf '%P\n' | LC_ALL=C sort \
  | xargs -d '\n' sha256sum | sha256sum
```

Paths are relative to the folder, or, for an adopted dataset, exactly the
`file.path` of its manifest. They follow the
[path rules](data-layout.md#paths-inside-a-version-folder), so no path
needs `sha256sum`'s escaping.

### Hash of `upstream-sources.toml`

Correcting an attribution or a retrieval date in
[`configs/upstream-sources.toml`](#upstream-address-sources-configsupstream-sourcestoml)
must not repeat the OpenAddresses and Overture ingests. They therefore
record a hash of the file's parsed values, without the fields that only
describe an entry:

| Left out, in `license` and `source` entries |
| --- |
| `name` |
| `license_name` |
| `terms`, `terms_retrieved` |
| `attribution`, `attribution_from`, `attribution_retrieved` |
| `prefer_reason` |
| The text of `refused`. Its value is replaced by `true`, so whether an entry is refused still counts |

- **Every other field counts,** `requires` and `reviewed` included. The
  hash is made by taking these fields out of the parsed file, not by
  picking the ones that count, so a field added to the format later counts
  unless it is added to this table.
- **A field that reaches the output counts again.** If an ingest writes one
  of these fields to its output, or uses it to decide what to write, the
  field is taken off this table.
- **The hash** is SHA-256 over the remaining values as JSON in UTF-8: no
  whitespace between tokens, the keys of each object sorted by bytes,
  arrays in file order, dates as `YYYY-MM-DD` strings, and only the
  characters escaped that JSON requires. Comments, layout and key order
  therefore don't count; the order of entries does.

This applies to the two ingests only. Whatever writes the attribution texts
(#30) reads those fields, so it hashes the file whole.

### When a stage is skipped

A stage is skipped when all of these hold, and otherwise runs:

1. Its output folder has a `stage.toml` with a known `format`.
2. `stage`, `folder`, `revision`, `seeds`, `parameters` and every `input`
   entry in it equal, field by field, what the stage would record now.
3. Every `output` it lists exists as a regular file of the recorded size.

`tool`, `commit` and `dirty` are for tracing and are never compared. When a
stage runs, its report names what differed. Outputs are not hashed again to
decide a skip, except when a [clean run is resumed](#resuming-a-clean-run).
`--force` runs a stage whatever the check says, and on `datagen run` it runs
every stage.

What the inputs cover:

- **Adopted datasets** count by their raw files' hashes and their license
  ID, not by the hash of `manifest.toml`. That file also holds the
  attribution text and the `datagen` version, and correcting a typo there
  must not repeat hours of ingest. A stage that writes any other field of
  the license entry into its output adds that field to `parameters`.
- **`configs/sources.toml` is not an input.** A stage takes the license from
  the adopted manifest, and the
  [license check](data-layout.md#checks-before-a-later-stage-reads-a-dataset)
  stops it when the two disagree. That check runs before the skip check, so
  an out-of-date license entry is an error even when the stage would be
  skipped.
- **Everything else a stage reads is hashed whole:** its config files, the
  templates, the dictionaries' export, evaluation data read by the leakage
  check. A changed comment counts as a change. The one exception is
  [`upstream-sources.toml`](#hash-of-upstream-sourcestoml).
- **Upstream stages** count by `outputs_sha256`. A stage that runs again and
  writes the same files does not make later stages run.
- **Code** counts through the [revision](#stage-revisions).

Before reading an upstream folder, a stage applies rules 1 and 3 to it. If
either fails, the error names the stage to run. A stage run by itself does
not check that the upstream stage is up to date with its own inputs;
`datagen run` does, by going through the stages in order.

### Stage revisions

Each stage has a revision, a whole number starting at 1 and kept in the
code. It is raised by hand in the pull request that changes what the stage
writes for the same inputs.

- **Shared code counts.** A change in `addrs-core`, `addrs-render`, ICU4X,
  DuckDB or anything else the stage uses needs a new revision for every
  stage whose output it alters.
- **A test per stage catches a missed one.** It runs the stage on fixtures
  and compares the rows and schema of every table, and its reports, with
  the expected output committed for the current revision. It does not
  compare Parquet bytes: an update of the `parquet` crate can change those
  without changing any data, and needs no new revision.
- **Expected output belongs to a revision.** It is stored under the
  revision number. Under one revision, fixtures may be added, but the
  expected output of an existing fixture does not change; a change to it
  comes with a new revision.
- **Fixtures cover every rule the stage applies,** because a change the
  fixtures don't show is not caught. A [clean run](#clean-runs) is the
  remaining safeguard.

### Byte-identical outputs

The same inputs, seeds, parameters and commit give byte-identical files, on
any number of threads. This is promised for one operating system and CPU
architecture; the two runs of the gate use the same machine. Every stage
follows these rules:

1. **One Parquet writer.** Every stage writes Parquet through one shared
   Rust writer. DuckDB never writes a stage's output; its results pass
   through that writer.
2. **Fixed settings.** Every setting that affects the bytes is set
   explicitly in that writer, not left to the crate's defaults:
   compression (ZSTD 3), format version, encodings, dictionary and data
   page limits, statistics, and `created_by`, which is `datagen` with no
   version.
3. **Fixed batches.** The writer cuts its input into batches of 8,192 rows,
   counted from the start of each row group, before encoding. Page
   boundaries otherwise depend on how the rows arrived: with parquet
   60.2.0, the same rows written 777 at a time and 8,192 at a time give
   different files.
4. **Fixed sizes.** A row group holds 1,048,576 rows and a file 8 row
   groups (8,388,608 rows). Only a table's last row group and last file are
   smaller. A table with no rows is one file with no rows. A table whose
   rows are large, such as polygons, may set other numbers in its own spec.
   Files are never cut by bytes, by thread or by input file.
5. **A stated row order.** Ingest writes rows in source order: raw files by
   path, members of a zip by path, then position in the file. Paths sort by
   bytes. A later stage reads its input folders in order of name and keeps
   their row order, and rows made from one input row stay together, in a
   fixed order. A stage that needs another order states it in its spec. A
   DuckDB query has no order of its own, so its rows carry their position
   and are sorted back.
6. **Nothing from the surroundings.** No times, host names, absolute paths
   or thread numbers go into any output, and nothing written depends on the
   order of a hash map or on which thread finishes first.

### Seeds and randomness

- A seed is a whole number from 0 to 2^63 − 1 (the range of a TOML integer).
  Each stage that uses randomness has a seed of its own, recorded in
  `seeds`. Changing the seed of the variations therefore never moves the
  hold-outs.
- **Every random choice starts from the record, not from a shared stream.**
  The generator for one purpose on one record is seeded with the 32 bytes
  of SHA-256 over five lines, each ended by `\n`: the stage's name, the
  seed in decimal, the purpose (for example the variation's name), and the
  record's `dataset` and `record_id`. Neither the number of threads nor a
  new variation then changes any other choice. A choice that isn't about
  one record uses its own key in place of the last two lines, given in the
  stage's spec.
- The generator is a named algorithm whose output is fixed, never a
  library's "standard" one, which may change between versions.

### Writing an output folder

1. One `datagen` works in a work folder at a time: stages and
   `datagen run` hold a lock on `$ADDRS_WORK_DIR/.datagen.lock` while they
   run, and a second one stops with an error. The operating system releases
   the lock if the process dies.
2. Leftovers of an earlier failure, `.<name>.staging` and `.<name>.old`
   beside the output folder (`<name>` is its last component), are deleted.
3. The stage writes everything into a new `.<name>.staging`. On btrfs,
   `compression none` is set on it while it is empty, and new folders inside
   it inherit the setting.
4. Every file is flushed to disk. `stage.toml` is written last.
5. The existing output folder, if there is one, is renamed to `.<name>.old`,
   the staging folder is renamed into place, and `.<name>.old` is deleted.

A stage that fails deletes its staging folder and leaves the earlier output
as it was; that output still records its own inputs, so it can't pass for a
new one. A crash between the two renames leaves no output folder, and the
stage runs again. The old and new output are both on disk until step 5, so
a rerun needs space for both.

### Commit

`commit` is the commit checked out in the repository `datagen` is run from,
in full, and `dirty` is true if the working tree had any uncommitted change,
untracked files included (ignored files are not). `datagen` is run through
`cargo run`, so this is also the code it was built from. Outside a git
repository `commit` is left out and `dirty` is true.

## Run manifest: `run.toml`

`datagen run` builds one or more profiles and writes one run manifest per
profile, at `$ADDRS_WORK_DIR/runs/<profile>/run.toml`. It is the per-build
manifest of licensing rule 4 under
[Licensing and data provenance](../design/plan.md#licensing-and-data-provenance):
what is needed to build the same data again.

```toml
format = 1
profile = "permissive"
label_set = 1
tool = "datagen 0.1.0"
commit = "cfc87b061b361cabfd01dfb54fb297a876d01812"
dirty = false
clean = true
templates_commit = "…"

[[dataset]]
id = "geonames/postal_codes/2026-12-16"
manifest_sha256 = "…"

[[file]]
root = "repository"
path = "configs/sources.toml"
sha256 = "…"

[[folder]]
root = "repository"
path = "templates"
sha256 = "…"

[[stage]]
stage = "ingest geonames/postal_codes"
folder = "ingest/geonames/postal_codes/2026-12-16"
revision = 1
outputs_sha256 = "…"
```

| Field | Meaning |
| --- | --- |
| `format` | This format's version, `1`. Readers refuse any other |
| `profile` | The build profile |
| `label_set` | Version of the label set the data uses |
| `tool`, `commit`, `dirty` | As in [`stage.toml`](#stage-outputs-stagetoml), for this run. For tracing only |
| `clean` | True only if this run itself completed every stage listed ([clean runs](#clean-runs)) |
| `templates_commit` | The OpenCage commit the vendored templates come from |
| `dataset` | One per adopted dataset the build used, sorted by `id`, with the [hash](#hashing-rule) of its adopted-source manifest. That file gives the source, its version, its license and attribution, and every raw file's hash |
| `file`, `folder` | Every `input.file` and `input.folder` of the stages listed, each once, plus `configs/sources.toml` and every `input.values` file, all with the [hash](#hashing-rule) of the whole file; sorted by `root` then `path` |
| `stage` | One per output folder the build used, directly or through a later stage, in the order they were built (every stage after its inputs; otherwise by `folder`): `stage`, `folder`, `revision`, `seeds` and `parameters` where the stage has them, and `outputs_sha256` |

A stage's own `commit` stays in its `stage.toml`: a skipped stage may come
from an earlier commit, and its revision says that this makes no difference.

- **Written last, and only if it is true.** When every stage has finished,
  `datagen run` repeats the skip check on all of them and writes `run.toml`
  only if every one would now be skipped. A config edited during the run is
  an error, not a manifest that mixes two states.
- **Never out of date after a failure.** `datagen run` deletes the
  `run.toml` of each profile it builds before its first stage, and writes
  the new one atomically (a temporary file, then a rename).
- **A shared stage runs once.** Stages whose output doesn't depend on the
  profile run once for all the profiles of one run.

### Clean runs

A run is clean if it completed every stage it lists itself, and used no
output of any earlier run. That is the case with `--force`, and in a work
folder that holds only adopted-source manifests. A `--force` run stays clean
when it is [resumed](#resuming-a-clean-run) after a failure. Starting
`datagen run` again in any other way, so that it skips stages already done,
is not clean.

- **A published build comes from a clean run:** `clean` is true and `dirty`
  is false.
- **The Phase 2 gate** compares two clean runs from the same commit, with
  `dirty` false in both, and passes when their `run.toml` files are
  byte-identical for every profile. Since `outputs_sha256` covers every file
  of every stage, that compares all of the pipeline's output. A second run
  that skipped the first one's stages would match without showing anything,
  so it doesn't count. The second run uses an empty work folder, into which
  the same datasets are adopted first, so the first run's files stay
  available if the two differ. Both runs use `--force`, so that each can be
  resumed. Each may resume its own stages, never the other's.

### Resuming a clean run

A `datagen run --force` keeps a record of its own progress in
`$ADDRS_WORK_DIR/runs/progress.toml`, so that a failure late in a long run
doesn't cost the stages already done:

```toml
format = 1
commit = "cfc87b061b361cabfd01dfb54fb297a876d01812"
profiles = ["full", "permissive"]

[seeds]
generate = 1

[[stage]]
folder = "ingest/geonames/postal_codes/2026-12-16"
stage_sha256 = "…"
```

| Field | Meaning |
| --- | --- |
| `format` | This format's version, `1`. Readers refuse any other |
| `commit` | The [commit](#commit) the run started from |
| `profiles`, `seeds`, `parameters` | What the run was started with; `seeds` and `parameters` are left out when empty |
| `stage` | One per stage this run has completed, in order: its output folder and the [hash](#hashing-rule) of the `stage.toml` in it |

- **Written by the run it describes.** `--force` deletes any earlier
  `progress.toml` and writes a new one before its first stage, if `dirty`
  is false; a run from a tree with uncommitted changes can't be resumed.
  Each stage is added, atomically, once its output folder is in place.
- **Deleted when it stops being true.** It is deleted once every `run.toml`
  is written. Any other command that writes an output folder in the same
  work folder deletes it first, since what it lists would no longer all
  come from one run.

`datagen run --resume` continues that run, with the profiles, seeds and
parameters in the file. It stops with an error if there is no
`progress.toml`, if the current commit isn't the one in it, or if `dirty`
is true. It then goes through the stages in order, and skips one only if
all of these hold:

1. `progress.toml` lists its folder, and the `stage.toml` there has the
   recorded hash.
2. The [skip check](#when-a-stage-is-skipped) passes.
3. **Every output, hashed again in full, matches its `stage.toml`** in size
   and SHA-256.
4. Every stage it reads from was skipped too.

Every other stage runs, whatever output is there. The fourth rule means
that when a stage's files turn out to be damaged, the stages that read them
run again as well, even if the repaired output has the same digest: they may
have read the damaged files. A resumed run can fail and be resumed again.

`run.toml` doesn't say that a run was resumed, since the gate compares it
byte for byte; the run's printed report does, and names the stages it kept.
