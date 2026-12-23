# Records

The one Parquet record format every address source is converted into, the
GeoNames tables that aren't address records, where ingest writes them, and
the report of what ingest left out. Later `datagen` stages read only these
formats. This spec also decides how every row keeps its source ID and
license tag, and which datasets a record draws on once later stages add to
it.

```mermaid
flowchart LR
  adopted["$ADDRS_WORK_DIR/sources/…/manifest.toml<br/>adopted datasets"] --> ingest["datagen ingest<br/>one dataset at a time"]
  up["configs/upstream-sources.toml<br/>per-record licenses"] --> ingest
  ingest --> rec["ingest/&lt;dataset&gt;/records/<br/>address records"]
  ingest --> geo["ingest/geonames/…/<br/>postcodes, countries, places, place_names"]
  ingest --> rej["ingest/&lt;dataset&gt;/rejections.toml<br/>counts, no address text"]
```

Not covered here: Overture divisions (#83) and Overture places (#86) add
their own tables to this spec when they are built. Row order, rows per
file, row-group size and the stage manifest are in
[manifest.md](manifest.md#stage-outputs-stagetoml). How ingest resolves a
per-record license, and how an upstream source is matched across
OpenAddresses and Overture, are in
[manifest.md](manifest.md#upstream-address-sources-configsupstream-sourcestoml).

## Terms

- **Dataset ID:** an adopted dataset written as
  `<pipeline>/<product>/<version>`, exactly its raw folder's path relative
  to `ADDRS_RAW_DIR` and its adopted manifest's `raw.dir`
  ([data-layout.md](data-layout.md#raw-layout)). Example:
  `openaddresses/global/2026-12-14`.
- **Fixed-license dataset:** one whose `configs/sources.toml` entry has a
  `license`. **Per-record dataset:** one whose entry has
  `per_record = true` ([manifest.md](manifest.md#source-registry-configssourcestoml)).
- **Upstream source:** one of the many sources inside a per-record dataset:
  an OpenAddresses source, or the dataset an Overture record's `sources[]`
  entry names.
- **Label set 1:** the 20 labels of libpostal, as listed in
  [test-sets.md span rule 4](test-sets.md#span-rules).
- **Language tag:** a BCP 47 tag of the form `language[-Script][-REGION]`,
  with no variants or extensions. The language subtag is lowercase, ISO
  639-1 when the language has a 639-1 code and otherwise its three-letter
  code (as the dictionaries' folders use it); the script subtag is four
  letters in title case; the region is two uppercase letters or three
  digits. Examples: `de`, `zh-Hant`, `pt-BR`, `nds-NL`. The list of ISO 639
  codes is GeoNames' `iso-languagecodes.txt`, from the `alternateNamesV2.zip`
  of the adopted gazetteer.
- **Whitespace:** Unicode `White_Space`.

## Columns every table has

Every table in this spec starts with these four columns, so that every row
keeps where it came from and under what license.

| Column | Arrow type | Null | Meaning |
| --- | --- | --- | --- |
| `dataset` | `Utf8` | no | The [dataset ID](#terms) the row was read from |
| `file` | `Utf8` | no | The raw data file the row was read from, as its path appears in the raw manifest (relative to the version folder). Notices in `configs/sources.toml` are listed by file, so this is how the Royal Mail notice stays with `GB_full.csv.zip` rows |
| `license` | `Utf8` | no | The row's license, an SPDX license expression. For a fixed-license dataset it is the `sources.toml` `license`, byte for byte. For a per-record dataset it is the license ingest resolved for that row |
| `record_id` | `Utf8` | no | The row's ID in its source ([per source](#record-ids-and-upstream-sources) and per table below). Unique within one dataset's table |

### Provenance rules

1. `dataset` is the ID of the adopted dataset whose folder holds the file.
2. `file` is a data file listed in that dataset's adopted manifest.
3. `license` is a valid SPDX license expression whose identifiers are on
   the SPDX License List or are `LicenseRef-…` identifiers. There is no
   default: ingest never writes a license it did not read from
   `sources.toml`, the record itself or `configs/upstream-sources.toml`
   (licensing rule 1 under
   [Licensing and data provenance](../design/plan.md#licensing-and-data-provenance)).
4. `record_id` is not empty, and no two rows of one dataset's table share
   it.

## Address records: `records`

OpenStreetMap, OpenAddresses and Overture addresses are all written as
address records. One row per address.

| Column | Arrow type | Null | Meaning |
| --- | --- | --- | --- |
| `dataset`, `file`, `license`, `record_id` | | | As [above](#columns-every-table-has) |
| `upstream_source` | `Utf8` | null exactly when the dataset is fixed-license | The [upstream source](#record-ids-and-upstream-sources)'s key |
| `oa_id` | `Utf8` | yes | OpenAddresses' own `id` property, when present and not empty. Null for other datasets |
| `oa_hash` | `Utf8` | yes | OpenAddresses' own `hash` property, when present and not empty. Null for other datasets |
| `country` | `Utf8` | yes | ISO 3166-1 alpha-2 code, uppercase, when the source gives one |
| `parts` | `List<Struct<label: Utf8, value: Utf8, language: Utf8>>` | no | The address parts, at least one ([parts](#parts)). `language` is nullable |
| `lon`, `lat` | `Float64` | yes, both or neither | The record's point, WGS 84 degrees |
| `admin` | `List<Struct<subtype: Utf8, division_id: Utf8, name: Utf8>>` | yes | The admin hierarchy the enrich stage found for the point, country first and then downward. Null until enrich; an empty list means enrich found no area |
| `admin_dataset` | `Utf8` | yes | The dataset ID the `admin` values came from. Null exactly when `admin` is null |

`admin` entries hold the division's ID, its `subtype` and its primary name,
as the divisions table (#83) gives them; names in other languages are found
through `division_id`. Ingest always writes `admin` and `admin_dataset` as
null.

### Record IDs and upstream sources

| Dataset | `record_id` | `upstream_source` |
| --- | --- | --- |
| `openstreetmap/planet` | Object type and ID: `node/123`, `way/123`, `relation/123` | null |
| `openaddresses/global` | The GeoJSON file's path inside the collection zip, `:`, and the feature's 1-based line number in that file: `za/wc/george-addresses-city.geojson:1` | The `source_name` in that file's `.meta` member: `za/wc/george` |
| `overture/addresses` | The record's `id` | The `dataset` of the record's `sources[]` entry that covers the whole record (empty or null `property`): `mx/countrywide` |

- OpenAddresses' `id` and `hash` are not unique within a source (in
  `za/wc/george-addresses-city.geojson`, 39,894 features have 22,596
  distinct `id` values, 344 of them empty, and 39,891 distinct `hash`
  values), so the record ID is the line, and both properties are kept as
  columns. One `source_name` can have more than one address file (25 do in
  the 2026-12-14 collection); the path in the record ID tells them apart.
- An Overture address record's license comes from its source's entry in
  `configs/upstream-sources.toml`; without one, it is the `license` of the
  same `sources[]` entry, within the
  [rules for sources that arrive by both paths](manifest.md#sources-that-arrive-by-both-paths).
  In the 2026-11-18.0 release, Overture's `dataset` for an
  OpenAddresses-delivered source is the OpenAddresses `source_name`
  (`provider = "open_addresses"`).
- Each ingest issue adds its source's field-to-label mapping to this spec
  when it is built (#79, #88, #89).

### Parts

- **Labels.** `label` is one of label set 1.
- **Values** are stored as the source gives them. A field that is empty or
  only whitespace counts as absent and is not written. Trimming, Unicode
  form and placeholder values are the normalize stage's job (#82).
- **Repeated labels.** Each pair of `label` and `language` appears at most
  once in a record. A source field that holds several values (OSM
  `addr:housenumber=12;14`) stays one value.
- **Names in several languages** are extra parts with the same label and a
  [language tag](#terms). The part with a null `language` is the value as
  the source writes it by default. There is no record-level language:
  the generator assigns each training example's language (#77).
- **Order.** Parts are sorted by label, in label set 1's order, then by
  `language`: null first, then by the tag's bytes.

### Record rules

Every writer checks these, together with the
[provenance rules](#provenance-rules), before writing; every reader checks
them after reading.

1. `upstream_source` is null if the dataset is fixed-license, and not empty
   if it is per-record.
2. `oa_id` and `oa_hash` are null unless the dataset's pipeline is
   `openaddresses`, and never empty strings.
3. `country` is null or two ASCII uppercase letters.
4. `lon` and `lat` are both null, or both finite with
   `-180 <= lon <= 180` and `-90 <= lat <= 90`.
5. `parts` has at least one part. Every `label` is in label set 1; every
   `value` contains a character that is not whitespace; every non-null
   `language` is a [language tag](#terms); no pair of `label` and
   `language` repeats; parts are in [order](#parts).
6. `admin` and `admin_dataset` are both null or both set, and
   `admin_dataset` names a fixed-license adopted dataset.

A source record that can't be written within these rules is left out and
counted under a [reason](#reasons). The writer doesn't guess, with three
exceptions that change no meaning: a country code of two ASCII letters is
uppercased, an empty field is treated as absent, and a language code is
written in the tag's canonical form. A reader that finds a broken rule
stops with an error naming the file and row: a written file always meets
the rules.

## Datasets a record draws on

A record draws on one or more datasets: its own `dataset`, and, once
enriched, its `admin_dataset`. Each comes with its license:

| What | Dataset | License |
| --- | --- | --- |
| The record's own columns, `parts` included | `dataset` | `license` |
| `admin` | `admin_dataset` | That dataset's `license` in `configs/sources.toml` |

A profile build checks every dataset a record draws on against the
profile's allowlist (licensing rule 2 under
[Licensing and data provenance](../design/plan.md#licensing-and-data-provenance)):

- A record whose own `license` is outside the allowlist is not selected.
- `admin` values whose license is outside the allowlist are not used: the
  record keeps only its own address parts.
- The build fails if anything it wrote draws on a license outside the
  allowlist.

The build-profile spec (#72) sets the allowlists only. Overture divisions
are ODbL and built mainly from OSM, so `permissive` records keep only their
own admin parts (`city`, `state` and the like in `parts`), never names from
`admin`. A later stage that adds values from another dataset adds a column
naming that dataset, as a change to this spec, and this rule covers it.

### Attribution keys

What a build used is found from the records it wrote, so `ATTRIBUTION.md`
lists only those sources (#30):

- each dataset drawn on → its `sources.toml` entry;
- each `file` of a used row → any `sources.toml` notice listing that file;
- each `upstream_source` of a used row, with its dataset's pipeline → that
  upstream source's attribution: its source entry's text, or the name
  OpenAddresses recorded for the row's file
  ([manifest.md](manifest.md#attribution)). How these reach
  `ATTRIBUTION.md`, and the texts of sources kept from Overture under their
  own license, are in #30.

## GeoNames tables

Every row of these tables is CC-BY-4.0, as `configs/sources.toml` gives
both GeoNames datasets. Each table also follows provenance rules 1–4, and
rules 3 and 4 of the [record rules](#record-rules) for `country`, `lon` and
`lat`, where it has those columns.

### Postal codes: `postcodes`

From `geonames/postal_codes`: `allCountries.zip` and the `CA_full.csv.zip`,
`GB_full.csv.zip` and `NL_full.csv.zip` files. Each zip holds one
tab-separated text file with no header. Canada, the Netherlands and the UK
come only from their `_full` files: their rows in `allCountries.zip` hold
only the first part of each code and are left out
(`replaced_by_full_file`).

| Column | Arrow type | Null | Meaning |
| --- | --- | --- | --- |
| `dataset`, `file`, `license` | | | As [above](#columns-every-table-has); `file` is the zip's name |
| `record_id` | `Utf8` | no | The text file's name inside the zip, `:`, and the 1-based line number: `GB_full.txt:1` |
| `country` | `Utf8` | no | Country code |
| `postcode` | `Utf8` | no | The postal code, as written |
| `place_name` | `Utf8` | yes | Place name |
| `admin1_name`, `admin1_code`, `admin2_name`, `admin2_code`, `admin3_name`, `admin3_code` | `Utf8` | yes | GeoNames' admin names and codes for the code |
| `lon`, `lat` | `Float64` | yes, both or neither | The code's point |
| `accuracy` | `UInt8` | yes | GeoNames' accuracy (1 estimated, 4 GeoNames ID, 6 centroid of addresses or shape) |

Empty fields are null. A row with no country or no postcode is left out
(`field_missing`).

### Countries: `countries`

From `geonames/gazetteer`'s `countryInfo.txt`, one row per country line
(lines starting with `#` are comments). It holds the per-country postal
code formats ("Data pipeline" → Postal codes, item 3) and the languages
used when choosing a record's language.

| Column | Arrow type | Null | Meaning |
| --- | --- | --- | --- |
| `dataset`, `file`, `license` | | | As [above](#columns-every-table-has) |
| `record_id` | `Utf8` | no | The ISO alpha-2 code |
| `country` | `Utf8` | no | The same code |
| `iso3` | `Utf8` | no | ISO alpha-3 code |
| `name` | `Utf8` | no | Country name |
| `languages` | `List<Utf8>` | no | The `Languages` field split on `,`, in GeoNames' order, each written as a [language tag](#terms). May be empty |
| `postal_code_format` | `Utf8` | yes | GeoNames' `Postal Code Format` (`#` a digit, `@` a letter) |
| `postal_code_regex` | `Utf8` | yes | GeoNames' `Postal Code Regex`, unchanged |

`countryInfo.txt` is one small, curated file, so a language code that isn't
a language tag stops the ingest with an error naming it; it is not dropped.

### Places: `places`

From `geonames/gazetteer`'s `allCountries.zip`, with `admin5_code` from
`adminCode5.zip`. Only the features addresses name are kept:

| Feature class | Codes kept | For |
| --- | --- | --- |
| `A` | all | Admin divisions |
| `P` | all | Populated places |
| `T` | `ATOL`, `ISL`, `ISLET`, `ISLF`, `ISLM`, `ISLS`, `ISLT`, `ISLX` | The `island` label |
| `L` | `RGN` | A few examples for `country_region` and `world_region` ("West Indies") |

Every other feature is left out (`feature_not_kept`). In the 2026-12-16
file this keeps about 5.98 million of 13.5 million features: A 544,279,
P 5,235,305, the island codes 194,363 and RGN 2,588.

| Column | Arrow type | Null | Meaning |
| --- | --- | --- | --- |
| `dataset`, `file`, `license` | | | As [above](#columns-every-table-has); `file` is `allCountries.zip` |
| `record_id` | `Utf8` | no | The `geonameid`, in decimal |
| `name` | `Utf8` | no | GeoNames' `name` |
| `feature_class`, `feature_code` | `Utf8` | no | As above |
| `country` | `Utf8` | yes | Country code; regions can have none |
| `admin1_code`, `admin2_code`, `admin3_code`, `admin4_code` | `Utf8` | yes | GeoNames' admin codes |
| `admin5_code` | `Utf8` | yes | From `adminCode5.zip` |
| `population` | `UInt64` | no | As given (0 when unknown) |
| `lon`, `lat` | `Float64` | no | The feature's point |

### Place names: `place_names`

From `geonames/gazetteer`'s `alternateNamesV2.zip`, names of kept places
only; names of other places are left out (`place_not_kept`).

GeoNames' `isolanguage` field holds a language code, nothing, or one of its
own non-language codes. A name is kept when the field is empty (`language`
null), is a language code that can be written as a [language tag](#terms),
or is `abbr` (`language` null, `is_abbreviation` true). Every other code
(`link`, `wkdt`, `post`, `iata`, `icao`, `unlc`, `fr_1793` and the rest) is
left out (`language_code_not_kept`).

| Column | Arrow type | Null | Meaning |
| --- | --- | --- | --- |
| `dataset`, `file`, `license` | | | As [above](#columns-every-table-has); `file` is `alternateNamesV2.zip` |
| `record_id` | `Utf8` | no | The `alternateNameId`, in decimal |
| `geoname_id` | `Utf8` | no | The place's `record_id` in `places` |
| `name` | `Utf8` | no | The name |
| `language` | `Utf8` | yes | [Language tag](#terms), or null |
| `is_abbreviation` | `Boolean` | no | True for `abbr` names |
| `is_preferred`, `is_short`, `is_colloquial`, `is_historic` | `Boolean` | no | GeoNames' flags, unchanged. The generator decides which names to use |

GeoNames' `from` and `to` periods are not kept.

## Work layout

```
$ADDRS_WORK_DIR/ingest/<pipeline>/<product>/<version>/
  <table>/part-00000.zstd.parquet
  <table>/part-00001.zstd.parquet
  …
  rejections.toml
  stage.toml
```

| Dataset | Tables |
| --- | --- |
| `openstreetmap/planet`, `openaddresses/global`, `overture/addresses` | `records` |
| `geonames/postal_codes` | `postcodes` |
| `geonames/gazetteer` | `countries`, `places`, `place_names` |

- One folder per stage (`ingest`) and dataset, at the dataset's
  `<pipeline>/<product>/<version>` path.
- Each table is a folder of Parquet files named `part-NNNNN.zstd.parquet`:
  five digits, numbered from `00000` with no gaps. Row order and how rows
  are split across files are in
  [manifest.md](manifest.md#byte-identical-outputs).
- ZSTD level 3 for this and every other intermediate stage ("Data pipeline"
  → Compression).
- Each file's key-value metadata holds `addrs:table` (the table name) and
  `addrs:format` (`1`); `records` files also hold `addrs:label_set` (`1`).
  Readers refuse a table, format or label set they don't expect.
- Columns are written in the order of this spec's tables.
- A new table folder gets `btrfs property set <dir> compression none`
  before any file is written into it (the plan's
  [Storage layout](../design/plan.md#storage-layout)).

## Rejection report: `rejections.toml`

One per ingested dataset, beside its tables. It records what ingest read,
wrote and left out, by reason and by upstream source, and holds no address
text. It is deterministic (the same inputs, configs and stage revision give
the same bytes) and holds no times; timings go in the stage's report. The
`datagen` version is in the `stage.toml` beside it, not here, so that a new
version alone doesn't change the stage's output.

```toml
format = 1
dataset = "openaddresses/global/2026-12-14"

[[table]]
name = "records"
read = 1000
written = 940

[table.excluded]
license_not_covered = 50
no_parts = 10

[[upstream]]
source = "za/wc/george"
read = 600
written = 590

[upstream.excluded]
no_parts = 10

[[upstream]]
source = "zz/example"
read = 400
written = 0
duplicate_of = "overture/addresses/2026-11-18.0"

[upstream.excluded]
duplicate_source = 400
```

(The second source shows a source dropped as a duplicate; in practice the
OpenAddresses copy is kept if it is covered, unless a source entry says
`prefer = "overture"`.)

| Field | Meaning |
| --- | --- |
| `format` | This format's version, `1`. Readers refuse any other |
| `dataset` | The dataset ID |
| `table` | One entry per table, in the order of the [work layout](#work-layout) |
| `table.read` | Source records or lines read for the table |
| `table.written` | Rows written |
| `table.excluded` | Records left out, by [reason](#reasons); only reasons that occur. `read = written + ` the sum of these |
| `upstream` | Per-record datasets only: one entry for every upstream source seen, whether or not it lost records, sorted by `source` bytes |
| `upstream.source` | The `upstream_source` key |
| `upstream.read`, `upstream.written`, `upstream.excluded` | As for `table`, for this source |
| `upstream.duplicate_of` | Only for a source dropped as a duplicate: the dataset ID whose copy was kept |

The full list of upstream sources with counts is what the review of
`configs/upstream-sources.toml` works from, largest first (#99).

A per-record dataset that writes no records is an error
([manifest.md](manifest.md#source-registry-configssourcestoml), "Ingest
reports what licensing rejected").

### Reasons

| Code | Licensing | Meaning |
| --- | --- | --- |
| `license_missing` | yes | A per-record dataset's record carries no license (an Overture `sources[].license` that is null or empty) |
| `license_not_covered` | yes | The record's upstream source is covered by no entry in `configs/upstream-sources.toml`, and it has no license of its own that may be used; this includes share-alike sources not yet reviewed, on both paths |
| `license_refused` | yes | An entry in `configs/upstream-sources.toml` refuses the record's license text and URL, its file or its upstream source; this applies on both paths |
| `upstream_source_missing` | yes | A per-record dataset's record names no upstream source (an Overture record with no whole-record `sources[]` entry) |
| `upstream_source_ambiguous` | yes | An Overture record with more than one whole-record `sources[]` entry |
| `duplicate_source` | yes | The record's upstream source arrives by both paths and this path's copy is not the one kept ([rules](manifest.md#sources-that-arrive-by-both-paths)) |
| `field_missing` | no | A field the table requires is absent: the record ID, a GeoNames postcode or country |
| `no_parts` | no | No address part is left once empty fields are dropped |
| `invalid_country` | no | The source gives a country that isn't two ASCII letters |
| `invalid_point` | no | The coordinates aren't finite or are out of range |
| `replaced_by_full_file` | no | A Canadian, Dutch or British row of GeoNames' postal `allCountries.zip` |
| `feature_not_kept` | no | A GeoNames feature outside the kept classes and codes |
| `place_not_kept` | no | A GeoNames alternate name of a place not in `places` |
| `language_code_not_kept` | no | A GeoNames alternate name with a non-language code other than `abbr` |

New codes are added to this table.
