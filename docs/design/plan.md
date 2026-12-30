# addrs: implementation plan

Agreed design, last updated 2026-12-23. Changes to these decisions are recorded here.

## Summary

`addrs` is a from-scratch Rust replacement for libpostal: address parsing, expansion and language detection, with a DuckDB extension, released free under `MIT OR Apache-2.0`. It keeps libpostal’s 20 output labels so results compare directly, and aims to beat it on accuracy, size and speed.

| Item | Decision |
| --- | --- |
| Goals | Full-parse accuracy at least 1 point higher than libpostal’s default model on frozen test sets, with Senzing’s model as a reported stretch goal; at least libpostal’s speed; a model bundle under 25% of libpostal’s data folder (under 495 MB) that loads in under 1 second and peaks under 660 MB of memory (see “v1.0 targets”); a thread-safe API with confidence scores; a reproducible, license-tracked data pipeline; a DuckDB 2.x extension |
| v1.0 scope | parse, expand and language detection; Rust crate, `addrs` command-line tool, DuckDB extension; `full` and `permissive` models |
| v1.1 scope | Deduplication (near-duplicate hashing, duplicate checks, root expansion), Python bindings, postal-code checks |
| Non-goals | Compatibility with libpostal’s C interface or behavior; shipping the neural model in v1 (it is an experiment until it earns a place); regional models (only if the size target is missed) |

## Licensing and data provenance

The code ships as `MIT OR Apache-2.0`. Every training record carries its source and license. Model files are split so that each carries only the license its contents require.

| Item | Decision |
| --- | --- |
| Code license | `MIT OR Apache-2.0`. libpostal’s MIT-licensed dictionaries and test cases may be reused, credited in `NOTICE`, except the parts taken from sources with other terms: its given-name and surname lists (Wikipedia, CC BY-SA), the lines from the OpenStreetMap wiki (CC BY-SA) and its chain lists (made from OSM data). See the [dictionary spec](../spec/dictionaries.md#lines-left-out) and the [decision log](decision-log.md). |
| Training sources | Each record is tagged with source and license, and the dataset is built in profiles. `full` = OSM + permissive + attribution-only sources. `permissive` = everything except OSM and other share-alike sources. |
| Share-alike sources | Upstream address sources, arriving through OpenAddresses or Overture, are reviewed one by one into one list (`configs/upstream-sources.toml`); unreviewed sources are rejected, and a refused source is rejected by either path. Share-alike sources stay excluded until reviewed; a reviewed one may be used in `full` if it is ODbL, never in `permissive`, and other share-alike licenses stay out until decided separately. Licenses that forbid commercial use or changes are never accepted. See the [spec](../spec/manifest.md#upstream-address-sources-configsupstream-sourcestoml) and the [decision log](decision-log.md). |
| Model packaging | Weights ship under the project license with an attribution file. Gazetteers and dictionaries ship as separate files, each under its source’s license; any gazetteer built from OSM ships under ODbL. |
| What gets published | The pipeline code and a manifest of source versions, URLs and SHA-256 hashes, so anyone can rebuild. The OSM-derived training set is published under ODbL only if hosting it is practical. |
| Attribution | The pipeline generates `ATTRIBUTION.md` from the source tags. The Rust API and the DuckDB extension expose it (`addrs_attribution()`). |
| Before release | A lawyer or the OSMF Licensing Working Group confirms the model packaging, and that libpostal’s dictionaries may be used although most of them started from word counts over OSM names and some lines name other sources (listed in the [dictionary spec](../spec/dictionaries.md#lines-left-out)). |

Rules the code must enforce:

1. Ingest rejects any record without a source ID and license tag.
2. A profile build fails if any record’s license is outside that profile’s allowlist. A record draws on its own dataset and, once enriched, the dataset of its admin hierarchy; the build checks every one of them, and admin names whose license is outside the allowlist are not used (see the [record spec](../spec/records.md#datasets-a-record-draws-on)).
3. Every gazetteer or dictionary file written to a model bundle carries a license header naming its sources.
4. The manifest records the profile, source hashes and random seeds, so a build can be reproduced exactly.

Basis: the [OSMF Attribution Guideline](https://osmfoundation.org/wiki/Attribution) (machine learning section), [OpenAddresses source licensing](https://github.com/openaddresses/openaddresses), [Overture attribution and licensing](https://docs.overturemaps.org/attribution), GeoNames under CC-BY-4.0 ([Geocode Earth sources](https://geocode.earth/sources)).

## Relationship to libpostal

This is a modern replacement for libpostal, not a clone. It keeps libpostal’s output labels so results can be compared and users can migrate. It does not copy libpostal’s C interface or reproduce its behavior.

| Item | Decision |
| --- | --- |
| Output labels | libpostal’s 20 labels exactly: house, category, near, house\_number, road, unit, level, staircase, entrance, po\_box, postcode, suburb, city\_district, city, island, state\_district, state, country\_region, country, world\_region. The label set carries a version number so it can be extended later. Overture’s address schema is a mapping on top of these labels. |
| v1.0 features | parse, expand, language detection |
| v1.1 features | near-duplicate hashing, duplicate checks, root expansion (an address part without the words that don’t tell two addresses apart: `E 106th St` gives `106`; see the [decision log](decision-log.md#2026-12-23--root-expansion-moves-to-v11)) |
| API design | Explicit, thread-safe model handles: load once, share across threads, drop when done. No hidden global state and no init/teardown calls. |
| libpostal C interface | Not a goal. No compatibility layer is planned. |
| Behavioral target | Better results, not the same results. libpostal’s test cases are ported as a baseline; each disagreement is logged and judged by hand. Expand output is compared as a set, ignoring order. |

## Architecture

```mermaid
flowchart TB
  subgraph build["Build time"]
    raw["Raw sources<br/>OSM, Overture, OpenAddresses, GeoNames"] --> datagen["datagen<br/>adopt, ingest, normalize, enrich, render, vary, split"]
    datagen --> data["Training data<br/>strings + character ranges, ZSTD Parquet"]
    data --> train["addrs-train<br/>CRF trainers (CPU), Burn neural model (GPU)"]
    train --> bundle["Model bundle<br/>manifest.toml, safetensors weights, FST lookup tables"]
    data -->|frozen test sets| eval["addrs-eval<br/>vs libpostal and Senzing; report per release"]
    bundle --> eval
    bundle --> hosting["Hosting<br/>Hugging Face, GitHub mirror, checksums"]
  end
  subgraph runtime["Runtime"]
    lib["addrs library<br/>core, translit, dict, expand, langid, crf, model<br/>one read-only model shared by all threads"]
    lib --> cli["addrs CLI (v1.0)"]
    lib --> duck["DuckDB extension, DuckDB 2.x (v1.0)"]
    lib --> py["Python bindings (v1.1)"]
  end
  hosting -->|download, verify, memory-map| lib
```

`datagen` turns the four sources into training data; `addrs-train` produces a model bundle, which is hosted and then memory-mapped by one library that every binding uses. `addrs-eval` scores each model on frozen test sets against libpostal and Senzing.

## Workspace layout and conventions

`addrs` is one public GitHub repository holding one Cargo workspace. Each crate has a single job, and only the evaluation crate ever links libpostal.

### Crates

| Crate | Job | Shipped to users? |
| --- | --- | --- |
| `addrs` | Public API: load a model, then `parse`, `expand`, `language`; re-exports | Yes |
| `addrs-core` | Labels and label-set version, tokenizer, Unicode normalization | Yes |
| `addrs-translit` | Our own transliteration tables and script routing; ICU4X is the test reference and may be used in data generation | Yes |
| `addrs-dict` | Runtime lookups; TOML dictionary schema and checks, FST compile and Parquet export behind a `build` feature | Yes |
| `addrs-model` | Bundle format, manifest, version checks, memory-mapped loading; downloading behind a `download` feature | Yes |
| `addrs-crf` | CRF parsing, confidence, hashed features, AVX2/AVX-512 paths; trainers behind a `train` feature | Yes (inference) |
| `addrs-neural` | Burn model: training behind a `train` feature (CUDA), CPU inference | Experimental |
| `addrs-langid` | Language detection | Yes |
| `addrs-expand` | Expansion and numbers written as words | Yes |
| `addrs-cli` | The `addrs` command-line tool | Yes |
| `addrs-duckdb` | DuckDB extension | Yes |
| `addrs-py` | Python bindings | Yes, v1.1 |
| `addrs-render` | OpenCage template renderer with character ranges | No (used by `datagen`) |
| `addrs-datagen` | `datagen`: adopt, fetch, ingest, normalize, enrich, generate | No |
| `addrs-train` | Training runs for the CRF and neural model | No |
| `addrs-eval` | Evaluation harness, including libpostal and Senzing baselines (the only crate that links libpostal) | No |

### Other folders

| Folder | Holds |
| --- | --- |
| `dictionaries/` | TOML dictionaries |
| `templates/` | Pinned, vendored copy of OpenCage’s templates, with their license |
| `configs/` | Source licenses (`sources.toml`), reviewed upstream address sources (`upstream-sources.toml`), build profiles, variation rates, country balancing settings |
| `testdata/` | Small fixtures only; large data never goes into git |
| `fuzz/` | Fuzz targets, with their own `Cargo.lock` |
| `docs/spec/` | Specs: data layout and manifest, model bundle format, dictionary schema |
| `docs/baselines/` | Committed baseline reports (Markdown and pretty-printed JSON, numbers and record IDs only) with a README naming the commands, commits, build, data folders and machine |
| `xtask/` | Developer chores as Rust programs |

### Conventions

| Area | Rule |
| --- | --- |
| Language and lints | Rust 2024 edition, on the one Rust version pinned in `rust-toolchain.toml` for local work and CI, raised by Dependabot (see the [decision log](decision-log.md)); `rustfmt`; `clippy` with warnings as errors |
| Tests | `cargo nextest`; `insta` snapshots; `proptest` property tests |
| Fuzzing | `cargo-fuzz` on the tokenizer and parser: no panic on any input. Targets live in `fuzz/`, a workspace of its own; runs are local, not in CI |
| Dependencies | `cargo deny` checks licenses and security advisories |
| `unsafe` | Only in the DuckDB interface, memory-mapping and SIMD modules, and `addrs-eval`'s libpostal `ffi` module (behind its `libpostal` feature; see the [decision log](decision-log.md)); forbidden at compile time everywhere else |
| Command-line flags | A flag naming an output folder is `--out-dir`; one naming a single output file is `-o` / `--output` (see the [decision log](decision-log.md)) |
| Errors and logs | `thiserror` in libraries, `anyhow` in programs, `tracing` for logs |
| Reproducibility | Seeded random number generators everywhere; seeds recorded in the manifest |
| Local paths | Data folders come from `.env` in the repository root (ignored; `.env.example` is committed). Only the internal programs (`datagen`, `addrs-train`, `addrs-eval`, `xtask`) load it, with `dotenvy`, and read each path as a `clap` flag with an environment fallback: flag, then environment variable, then `.env`. The library, CLI and DuckDB extension never load `.env` |
| Commits and releases | Conventional Commits; one shared version for all crates until 1.0; `release-plz` for changelogs and releases; models versioned separately |
| Documentation | rustdoc API docs; mdBook user guide; specs in `docs/spec/` as contracts for other tools |

### Repository and CI

1. The repository is public from the start. License files (`LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`) go in the first commit; no secrets are ever committed.
2. Hard-case test records that may not be published never enter git: they live in a private Hugging Face dataset or on local drives, with only IDs and hashes in the repository.
3. GitHub-hosted runners (free for public repositories) run formatting, lints, tests and `cargo deny` on every pull request; lints and tests run on Linux and Windows, including `addrs-neural`’s `train` feature, and its `cuda` feature is compiled and tested on the CPU on Linux. The macOS lints and tests run after each merge to `main`, weekly and on demand, not on pull requests, until GitHub’s macOS runners have capacity again (see the [decision log](decision-log.md#2026-12-22--macos-ci-in-its-own-workflow-off-pull-requests)). The DuckDB extension builds with DuckDB’s extension CI tools.
4. The development machine is a self-hosted runner for the nightly full evaluation and headline benchmarks. It runs only scheduled and manually triggered jobs, never jobs from pull requests, so fork pull requests cannot run code on it.

## Data pipeline

A Rust command-line tool, `datagen`, turns the raw downloads into training data. DuckDB is embedded for table and spatial work, and Rust handles OSM’s PBF files and example generation. Every stage writes ZSTD-compressed Parquet in one shared record format.

| Item | Decision |
| --- | --- |
| Engine | DuckDB embedded in `datagen` for table work and point-in-polygon joins (DuckDB 1.3+ has a dedicated `SPATIAL_JOIN` operator). Rust for OSM PBF reading and training-example generation. |
| Shared record format | Every source is first converted to one Parquet record: source ID, license, original record ID, country, address parts under libpostal’s labels, point location, admin hierarchy (added later), with the dataset it came from. Later stages read only this format. GeoNames postal codes and place names get their own tables. See the [record spec](../spec/records.md). |
| Compression | ZSTD Parquet (`.zstd.parquet`). Level 3 for intermediate stages, a higher level for published datasets. Memory-mapped model files stay uncompressed. |
| Admin hierarchy | Point-in-polygon against Overture divisions (ODbL, built mainly from OSM plus geoBoundaries). |
| Venue names (`house` label) | Overture places (CDLA Permissive 2.0 and Apache 2.0, no OSM data). |
| OSM extraction | Two-pass reader in pure Rust with the `osmpbf` crate: pass 1 collects addresses and the node IDs that address-tagged outlines need, pass 2 fetches those nodes’ coordinates. Fallback: osmium-tool as a pre-filter. |
| Zipped inputs | OpenAddresses and GeoNames are streamed straight out of their zip files and written to Parquet; nothing is extracted to disk. |
| Stages | ingest → normalize → enrich with admin areas → generate examples. Each stage skips itself when its inputs’ content hashes and its own revision number are unchanged, and the run writes the per-build manifest (rule 4 under [Licensing and data provenance](#licensing-and-data-provenance)). `--force` runs everything; published builds and the Phase 2 gate come from clean runs, which use no output of an earlier run but can be resumed after a failure. No workflow scheduler. See the [stage spec](../spec/manifest.md#stage-outputs-stagetoml) and the [decision log](decision-log.md#2026-12-22--stage-outputs-revisions-for-code-digests-for-data-clean-runs-for-the-gate). |
| Download stage | Downloading moves into this project, in Rust, so a public rebuild needs one tool. (1) The data layout and manifest format are written down as a spec in the repo. (2) `datagen adopt` comes first: it reads the existing Python pipeline’s manifests, checks file hashes and registers the files already collected, with nothing downloaded again. (3) `datagen fetch` comes before the public release and writes the same layout and manifest. The Python pipeline stays a separate project and can be used interchangeably. |

### Postal codes

A parser needs to learn a postal code’s format and position, not whether it is the right code for that street, so no postal-area polygons are needed.

1. Postal codes in training examples come from the records’ own fields first.
2. When a record has none, the generator may add a real GeoNames code for the same country (and the same place where one matches), at a controlled rate, flagged as synthetic.
3. GeoNames postal data feeds a gazetteer: per-country code formats (parser features), postal code + place pairs (realistic examples), and v1.1 postal-code checks.
4. Canada, the Netherlands and the UK use the `_full` files, since `allCountries.zip` holds only the first part of their codes. The UK file carries a Royal Mail notice that goes into `ATTRIBUTION.md`.

### Source inventory (pinned for development)

| Source | Version | Files | Role |
| --- | --- | --- | --- |
| OpenStreetMap | planet 261207 | `.osm.pbf` | Addresses (`addr:*`), place names |
| Overture Maps | 2026-11-18.0 | `.zstd.parquet` | Addresses, divisions, places. Moving to the December release is a manifest change. |
| OpenAddresses | 2026-12-14 | `.zip` of nested `.geojson` | Addresses, filtered by per-source license |
| GeoNames gazetteer | 2026-12-16 | `allCountries.zip`, `countryInfo.txt`, `hierarchy.zip`, `alternateNamesV2.zip`, `adminCode5.zip` | Place names, multilingual names, admin hierarchy, per-country data |
| GeoNames postal codes | 2026-12-16 | `allCountries.zip`, `CA_full.csv.zip`, `GB_full.csv.zip`, `NL_full.csv.zip` | Postal-code gazetteer and gap filling |

### Storage layout

| Location | Holds |
| --- | --- |
| External SSD | Raw inputs (read-only); final models and published datasets |
| Internal NVMe SSD | Intermediate Parquet, DuckDB spill space (with a set size limit), training shards |

On btrfs, set these on empty directories, so new files inherit the setting: `btrfs property set <dir> compression none` for Parquet directories, and `chattr +C` (no copy-on-write) for DuckDB database and spill directories. Each stage reports its output size.

Basis: [Spatial joins in DuckDB](https://duckdb.org/2025/08/08/spatial-joins.html), [Overture divisions guide](https://docs.overturemaps.org/guides/divisions), [Overture places guide](https://docs.overturemaps.org/guides/places), [GeoNames postal codes](https://www.geonames.org/export/zip/).

## Training data generation

The generator turns shared-format records into address strings written the way each country writes them, applies recorded variations, balances countries, holds out whole areas for testing, and stores each example as a raw string with character ranges per label.

| Item | Decision |
| --- | --- |
| Rendering | OpenCage’s address-formatting templates (MIT, YAML settings with Mustache templates), pinned to a commit recorded in the manifest. Our own Rust renderer supports only the Mustache features the templates use, plus OpenCage’s `{#first}` section and cleanup rules. It records which character range came from which field; those ranges are the labels. It passes every upstream template test case. |
| Variations | Applied in turn, with per-country rates in a config file; each example records which were applied. Before rendering (change fields): dropped fields, partial queries (city only, postal code only, street + city), abbreviations, names in other languages, synthetic units / floors / entrances / PO boxes, venue names. After rendering (edit the string, ranges updated): case, punctuation, line breaks, light typo noise. Transliterated variants follow the Transliteration row under [Normalization, expansion and language detection](#normalization-expansion-and-language-detection): data generation may use ICU4X. |
| Country balancing | Temperature sampling: each country’s share grows with the square root of its record count, with a cap and a floor per country. Duplicate strings are removed. |
| Train / test split | Whole geographic areas held out by H3 cell, plus a few whole sources held out. Test sets are frozen and versioned. |
| Storage | Raw string + character ranges per label (0-based, end-exclusive Unicode code points over the stored string, on grapheme cluster boundaries; see [test-sets.md](../spec/test-sets.md#character-ranges)), with country, language, source and license tags, variations applied and synthetic flags. Sharded ZSTD Parquet, read by both the CRF and the Burn model. |
| Comparing with libpostal | libpostal reports 99.45% on addresses removed from its own training set; its split method is not documented. Our harness reports accuracy on both a random split and the geographic split, and runs libpostal on the same frozen test sets, so the numbers are comparable. |

Basis: [OpenCage address-formatting](https://github.com/OpenCageData/address-formatting), [Statistical NLP on OpenStreetMap, part 2](https://medium.com/@albarrentine/statistical-nlp-on-openstreetmap-part-2-80405b988718), [libpostal README](https://github.com/openvenues/libpostal) (Senzing test set).

## Parser model

v1 ships a linear-chain CRF. A neural tagger built with Burn runs alongside it from the start, for head-to-head comparison and for cleaning the training data. Both sit behind one `Tagger` interface.

| Item | Decision |
| --- | --- |
| Shipped model (v1) | Linear-chain CRF, behind a `Tagger` interface |
| Neural track | A small neural tagger (BiLSTM-CRF or small transformer), trained on the GPU from day one. It is used to (1) measure how much accuracy the CRF gives up, and (2) flag training examples where it confidently disagrees with the given labels. It ships only if it earns a place in a release. |
| CRF training | Averaged perceptron for fast experiments. Full CRF training (L2-regularized SGD or AdaGrad) for release models, run as lock-free parallel SGD across all threads. |
| Confidence scores | Release models give each parsed part a calibrated confidence score via forward-backward, computed only when asked for. A neural model with a CRF output layer exposes the same confidence API. |
| Model scope | One worldwide model. Optional country and language hints are passed in as features. Regional models are the fallback only if the size target is missed. |
| Features and size | Feature hashing with a large hash space during training; pruning and quantization (f16, or i8 with per-label scales) for shipping; memory-mapped weights; gazetteers stored as finite-state transducers in separately licensed files. |
| CPU support | AVX2 or AVX-512 code paths chosen at runtime. During training, threads are pinned to the CPU half that has the 3D V-Cache. |
| Neural tooling | Burn for both GPU training (CUDA backend) and CPU inference, from one model definition. Fallback if Burn blocks progress: run the experiment in PyTorch, and port the model to Rust only if it ships. |

Reference development machine: Nvidia RTX 4070 Super (12 GB), AMD Ryzen 9 7950X3D (16 cores, 32 threads, AVX-512), 96 GB RAM. One hashed weight table of 2^24 buckets × 20 labels in f32 is about 1.3 GB, so training memory is not a constraint; the shipped model’s size and per-address speed on ordinary CPUs are.

Basis: [libpostal README](https://github.com/openvenues/libpostal) (model size, accuracy, Senzing data cleaning), [Burn](https://docs.rs/crate/burn/0.22.1) and its [CUDA backend](https://docs.rs/crate/burn-cuda/latest).

## Normalization, expansion and language detection

Text handling follows Unicode standards, uses ICU4X where it is mature enough, and keeps dictionaries in strictly validated TOML.

| Item | Decision |
| --- | --- |
| Tokenizer | Unicode word boundaries (UAX #29, as libpostal uses) plus address rules. A token gets one label, so the rules join only what is never two parts: `4B`, `N.W.`, `#5`, and `1/2` right after a number (`12 1/2`, but `5/12 Smith St` stays apart). A backtick, `´`, `‛` or `′` between two letters stays inside the word, as `'` and `’` do (``O`Connell``; see the [decision log](decision-log.md#2026-12-25--tokenizer-every-character-typed-for-an-apostrophe-stays-inside-a-word)). The rules split what UAX #29 joins across parts: periods between words (`St.Louis`), commas between digits (`12,75001`) and digits next to Hangul (`101동`). See the [decision log](decision-log.md#2026-12-22--tokenizer-rules-join-only-what-is-never-two-parts). Chinese and Japanese split per character; Thai, Lao, Khmer and Burmese split with ICU4X’s dictionary segmenter (not its default LSTM models). |
| Unicode normalization | NFKC plus case folding before matching (also turns full-width digits, ligatures and circled numbers into plain forms), without soft hyphens, direction marks and other invisible characters, with `İ`, `I`, `i` and `ı` treated as one letter in every language, and with the characters typed for an apostrophe or a hyphen (`’`, `ʼ`, `´`, U+2010) written as `'` and `-`. The result is for comparing, never for output. Address text is normalized token by token, and `½` in a number becomes `1/2`, as if typed. See the [decision log](decision-log.md#2026-12-22--normalization-by-token-fractions-with-a-plain-slash). Accent-free and plain-ASCII forms are extra expansion variants, as in libpostal: made from the text itself, not from the match form, with accents removed only where the script is still readable without them, and with a language’s own ASCII spelling (`Koenig`) where it has one. See the [decision log](decision-log.md#2026-12-23--accent-free-and-plain-ascii-forms). Arabic and Hebrew script get one more expansion variant instead of transliteration, in plain letters: without combining marks (so `أ إ آ` → `ا`, `ؤ` → `و`, `ئ` → `ي`), with ى and ی → ي, ک → ك, and ة and the Urdu and Kurdish forms of heh → ه, without tatweels, and with presentation forms as ordinary letters. See the [decision log](decision-log.md#2026-12-30--arabic-and-hebrew-in-plain-letters-one-form-where-all-spellings-meet). |
| Transliteration | Never runs during parsing: the parser works on the original script plus normalized forms. Used only for expansion variants and data generation. Our own tables, behind our own interface, for every script transliterated in v1: Han (pinyin from CLDR readings, written in words such as `Beijing Shi`, Chinese addresses only, not Hong Kong or Macau), Hangul (Revised Romanization, with common loanwords in their own spelling: `Digital-ro`), Cyrillic (BGN/PCGN, and for Ukrainian and Bulgarian also the national system, as a second spelling of the whole text: `Kyyiv` and `Kyiv`), Greek (UNGEGN, and as a second spelling the everyday one: `Peiraias` and `Pireas`), kana (BGN/PCGN) and Devanagari (ISO 15919, without the vowels that people do not say, except in Sanskrit, and as a second spelling the everyday one: `caṇḍīgaṛh` and `chandigarh`). Each table must be at least as fast per character as libpostal’s matching transliterator. ICU4X’s transliterator (still experimental, pinned to one version) is the reference the Cyrillic, Greek, kana and Devanagari tables are tested against, and data generation may use it; it missed the speed target for all four (3–12× slower than libpostal). Not transliterated in v1: Japanese kanji, Arabic and Hebrew, Thai, Lao, Khmer and Burmese. See the [decision log](decision-log.md). |
| Dictionaries | One TOML file per category per language (`dictionaries/<lang>/<category>.toml`, language-independent lists in `dictionaries/all/`), with a `[meta]` block (language, category, sources, license) and `[[entry]]` items (`canonical`, optional `variants`, `also_literal` and `ambiguous_with`). Text is stored in NFC and lowercase; lookups compare NFKC plus case folding. libpostal’s pipe-separated files are converted once by a script, with a test that every entry made it across or was left out for a stated reason. See the [dictionary spec](../spec/dictionaries.md). |
| Dictionary checks | The build fails on unknown fields, empty or whitespace-only strings, duplicate variants, text not in NFC and lowercase, and a phrase mapped to two standard forms anywhere in a language (or between a language and `all/`) without an `ambiguous_with` marking. Files are kept in one layout by the taplo formatter. |
| Dictionary outputs | Generated by the build, never edited by hand: finite-state transducers (runtime lookups, one file per language, each with a header naming its sources, its license and the versions of the matching normalization and of the plain forms it was built with; phrases are also found typed without their accents or in plain ASCII, see the [decision log](decision-log.md#2026-12-23--phrases-are-found-without-their-accents-through-extra-keys)) and a Parquet export (DuckDB queries and `datagen`’s abbreviation variations). Prefixes, suffixes, elisions and the number sign are found inside a token in the same lookup files (`Hauptstr.`, `l'Église`, `#5`), with a rest of at least two letters, three after a short form of one letter (see the [decision log](decision-log.md#2026-12-27--phrases-inside-a-token-rests-elisions-as-hyphens-the-number-sign)). |
| Expansion | An address becomes the set of its normalized variants, so that two ways to write it have one in common. Each dictionary phrase is replaced by the canonical form of each of its readings, and also kept as written where it may be ordinary text. Punctuation is dropped. The first combination is given with its hyphens, apostrophes, initials and slashes as typed; after that, every combination has only loose ones, where two ways to write an address meet: `Rue de l'Hay-les-Roses 4B` also gives `rue de l hay les roses 4 b` and `rue de lhaylesroses 4 b`, but no mixtures. The apostrophe of an elision has the forms of a hyphen. A separable suffix or a prefix inside a token is also given apart from the rest and joined to it (`Hauptstr.` gives `haupt strasse` and `hauptstrasse`), an inseparable one only joined, and a number sign as its word (`#5` gives `number 5`). A range such as `12-14` never becomes one number. In Russian and Ukrainian, a letter that stands for a building is read between two numbers: `15с2` gives `15 строение 2` (see the [decision log](decision-log.md#2026-12-29--russian-and-ukrainian-buildings-and-settlements-15с2-с-alone-and-what-was-left-out)). The words of a Japanese block number are as typed in the first combination, and hyphens after that: `5丁目7番1号` gives `5-7-1` (see the [decision log](decision-log.md#2026-12-29--japanese-block-numbers-words-as-typed-once-then-hyphens)). Each of these is given as it is, in plain ASCII, without accents and transliterated, also without the marks that transliteration adds (`ploshchad`, not only `ploshchadʹ`). Languages and the country come from the caller. At most 100 variants by default, the likeliest first, and the caller can always tell that some were left out. See the decision log on [order and limit](decision-log.md#2026-12-23--expansion-order-limit-and-what-is-never-silent), on [text forms](decision-log.md#2026-12-25--text-forms-in-expansion-as-typed-once-then-only-loose-marks) and on [phrases inside a token](decision-log.md#2026-12-27--phrases-inside-a-token-rests-elisions-as-hyphens-the-number-sign). |
| Numbers written as words | Per-language rules turn words into digits (“twenty-third” → “23rd”, “dritte” → “3”), never the other way round. The words as written stay as another choice. The ending of an ordinal is a loose mark, so “twenty-third”, “23rd” and “23” meet. An ending that can also be the letter of a house number (`12e`, `12a`) counts only next to certain words. Roman numerals up to 39 become digits too, in nearly every language; a single `I`, `V` or `X` only in five languages, after a name. The rules are converted from libpostal’s and extended by hand, and compiled into `addrs-expand`. v1.0 covers the languages with the most address data (English, German, French, Spanish, Portuguese, Italian and Dutch); the rest follow. See the [spec](../spec/number-words.md) and the decision log ([how numbers meet](decision-log.md#2026-12-28--numbers-written-as-words-everything-meets-in-the-bare-number), [languages and endings](decision-log.md#2026-12-29--number-words-in-five-more-languages-when-12e-is-an-ordinal), [Roman numerals](decision-log.md#2026-12-30--roman-numerals-two-letters-everywhere-one-letter-only-after-a-name)). |
| Language detection | Our own small model (character n-grams plus dictionary matches, with an optional country hint), trained on generated examples whose language is known. General-purpose detectors are not used: they are built for sentences, not short addresses. |

Basis: [libpostal README](https://github.com/openvenues/libpostal) (tokenizer, normalization options), [libpostal dictionaries](https://github.com/openvenues/libpostal/tree/master/resources/dictionaries), [ICU4X releases](https://github.com/unicode-org/icu4x/releases).

## Model packaging and distribution

A model is a folder bundle with a TOML manifest, safetensors weights and finite-state-transducer lookup tables. It is hosted on Hugging Face with a GitHub Releases mirror and downloaded only on request.

| Item | Decision |
| --- | --- |
| Bundle contents | `manifest.toml` (model ID, format version, label set version, build profile, link to the training manifest, SHA-256 and license of every file); `weights/crf.safetensors` (quantized weights and scales); `gazetteers/*.fst` and `dictionaries/*.fst`, each with a small header naming its sources and license; `langid/*.safetensors`; `ATTRIBUTION.md` and `LICENSES/`. |
| Weights format | safetensors: memory-maps with no conversion, readable by Python tools, and also read by Burn, so the neural model uses the same format. |
| Versioning | Format version (major mismatch = refuse to load, with a clear error), label set version, and model ID = hash of the manifest. All checked at load time. |
| Hosting | Hugging Face Hub is the primary host for models and the published training dataset. GitHub Releases mirrors any model under 2 GiB. Manifest checksums make the two interchangeable. |
| Getting a model | No silent downloads. `addrs model download <name>`, or a Rust API call behind a feature flag (the core library has no network code). Downloads are `.tar.zst`, unpacked once on install. Stored in `$XDG_DATA_HOME/addrs/models`, overridable by environment variable. Every checksum is verified before use. |
| Builds shipped in v1 | `full` (with OSM, including ODbL gazetteer files) and `permissive` (without OSM), one size each. Smaller or regional builds only if size measurements require them. |

Basis: [GitHub release limits](https://docs.github.com/en/enterprise-cloud@latest/repositories/releasing-projects-on-github/about-releases), [Hugging Face storage limits](https://huggingface.co/docs/hub/storage-limits), [Burn](https://docs.rs/crate/burn/0.22.0) (safetensors support).

## DuckDB extension and other bindings

The project is named `addrs`. v1.0 ships a Rust crate, an `addrs` command-line tool and a DuckDB extension built on DuckDB’s stable v1 C API; Python follows in v1.1.

| Item | Decision |
| --- | --- |
| Extension API | DuckDB’s v1 C extension API through the official Rust crate (`duckdb`, `loadable-extension` feature) and `extension-template-rs`, behind a thin layer of our own so a later move to the v2 API is contained. v2 (new in DuckDB 2.0) is not yet stable and has no Rust bindings. |
| First check | Passed in Phase 0: a minimal Rust extension on the v1 API loads in DuckDB 2.0.1, with a VARCHAR function, a STRUCT-returning function and the `addrs_model_path` setting working. See the [decision log](decision-log.md#2026-12-20--duckdb-extension-on-the-v1-c-api-go). |
| Supported DuckDB lines | DuckDB 2.x only (2.0 is supported to at least October 2027). DuckDB’s community repository builds only for the latest stable release; any DuckDB 1.5 build would come from our own signed repository, on request. |
| Model location | `SET addrs_model_path = '…'` (extension-registered setting, stable since DuckDB 1.5.6). |
| Model loading | On first use, once per database, shared read-only across all threads. If no model is found, the error names the exact command to run. |
| Model download | `CALL addrs_download_model('full')`: same code as the command-line tool, checksums verified, same storage folder. Never automatic. |
| Execution | Whole batches per call; one shared model with no locks while parsing; per-thread scratch buffers allocated once (DuckDB 1.5 per-thread init); identical strings within a batch parsed once; confidence computed only when the output uses it. |
| Distribution | DuckDB community extensions repository (main channel). Our own signed extension repository (DuckDB 2.0 feature) for pre-releases and nightly builds. |

### SQL functions

| Function | Returns | Release |
| --- | --- | --- |
| `addrs_parse(addr [, country, language])` | `STRUCT` with one field per label (all 20) plus an overall `confidence` | v1.0 |
| `addrs_parse_list(addr …)` | `LIST` of `{label, value, confidence}` in input order (keeps repeated labels) | v1.0 |
| `addrs_expand(addr [, country, languages])` | `LIST(VARCHAR)` of normalized variants | v1.0 |
| `addrs_language(addr)` | `LIST` of `{language, probability}` | v1.0 |
| `addrs_attribution()`, `addrs_version()`, `addrs_model_info()` | Credits, versions, the loaded model’s manifest | v1.0 |
| `addrs_near_dupe_hashes(…)`, `addrs_is_duplicate(a, b)` | Deduplication keys and checks | v1.1 |

### Other bindings

| Binding | Release |
| --- | --- |
| Rust crate and `addrs` command-line tool | v1.0 |
| DuckDB extension | v1.0 |
| Python (PyO3, built with maturin) | v1.1 |
| Own C interface (not libpostal’s), WebAssembly, PostgreSQL extension (pgrx) | Later, on demand |

Basis: [DuckDB 2.0 announcement](https://duckdb.org/2026/10/21/announcing-duckdb-200), [C API v2 overview](https://duckdb.org/docs/2.0/clients/c/v2/overview), [DuckDB C API configuration](https://duckdb.org/docs/2.0/clients/c/config.html), [DuckDB Rust functions](https://duckdb.org/docs/2.0/clients/rust/functions), [duckdb-rs releases](https://github.com/duckdb/duckdb-rs/releases).

## Evaluation, benchmarks and quality gates

Every release is measured against libpostal’s default model and Senzing’s model on five frozen test sets, with per-label, per-country, calibration and speed results, and ships with a published report.

### Test sets (frozen, versioned)

Every set uses one format, specified in [test-sets.md](../spec/test-sets.md). Records whose labels cannot be placed in the string are left out, by ID and reason, and every model is scored on the same remaining records.

| Set | Purpose |
| --- | --- |
| Geographic hold-out (H3 cells) | Main accuracy measure: neighborhoods the model never saw |
| Random hold-out | Comparable with how libpostal reports its 99.45% |
| Senzing’s published test set (about 13,000 addresses, 88 countries) | Outside benchmark; evaluation only, never training |
| Hard cases | Real failed parses, starting with libpostal’s GitHub issues. Every record keeps its origin; only records we may publish go out with the project |
| libpostal’s test cases, ported | Regression suite; disagreements logged and judged by hand |

### Measures

| Kind | Measures |
| --- | --- |
| Accuracy | Full-parse accuracy (the headline); precision, recall and F1 per label; token-level accuracy (secondary); per-country results with countries better and worse than the last release; confidence calibration; expand recall (two writings of one address share a variant); language detection accuracy per language |
| Speed and size | Addresses per second per thread, median and p99 time per address, and scaling across threads; model load time (cold and warm); memory use; model size on disk; end-to-end DuckDB run over N million rows |
| Models compared | libpostal default, Senzing, our CRF, our neural model: all on the same frozen sets, one table per release |

### v1.0 targets

Confirmed after the first baselines; numbers, floors and reasons in the [decision log](decision-log.md) (“libpostal and Senzing baselines; v1.0 targets”), reports in [docs/baselines/](../baselines/2026-12-20-libpostal/). Each is measured against libpostal’s default model, with the same scoring and harness, on the reference desktop.

1. Full-parse accuracy at least 1 point higher than libpostal’s default model on the geographic hold-out and on Senzing’s set (Senzing’s set: at least 86.57%). libpostal is measured on the geographic hold-out once it exists (Phase 2), with the same scoring. Senzing’s model (92.58%) is a reported stretch goal, not a v1.0 blocker.
2. No country more than 1 point worse than libpostal’s default model in full-parse accuracy, among countries with at least 200 test addresses (11 countries on Senzing’s set).
3. At least libpostal’s single-thread speed (29,917 records per second on Senzing’s set in the baseline run; compared within one run), and on 16 threads, one per physical core, at least 12× our own single-thread speed (the two CCDs have different caches, so scaling may be uneven).
4. Whole model bundle under 25% of libpostal’s default-model data folder (1.98 GB): under 495 MB.
5. Model loads in under 1 second, warm (libpostal: 1.41 s); a cold number comes from #41.
6. Peak memory under 660 MB, a third of libpostal’s 1.98 GB, measured the same way (`VmHWM` of one process parsing Senzing’s set). Memory shared across processes is reported, not targeted.

### Quality gates

| When | What runs | Fails on |
| --- | --- | --- |
| Every pull request | Quick evaluation on samples of each set; small `criterion` benchmarks | Accuracy or speed drop past a set threshold |
| Nightly | Full evaluation | Same thresholds, reported |
| Every release | Full report (comparison table, per-country results, speed), published with the model | A release cannot ship without it |

Basis: [Senzing libpostal-data](https://github.com/Senzing/libpostal-data) (test set), [libpostal README](https://github.com/openvenues/libpostal) (accuracy, model size).

## Roadmap

Gates, not dates, decide when a phase is done. Phase 0 is done: the go/no-go checks passed (ICU4X transliteration only in part; see the Transliteration row), the libpostal baselines are recorded in `docs/baselines/`, and the v1.0 targets are confirmed. See the [decision log](decision-log.md).

```mermaid
flowchart TB
  p0["Phase 0 · Foundations ✓ done<br/>Gate: four go/no-go tests pass; baselines recorded; v1.0 targets confirmed"]
  p1["Phase 1 · Text core<br/>Gate: expand tests pass; fuzzing clean"]
  p2["Phase 2 · Data pipeline<br/>Gate: identical hashes; template tests pass"]
  p3["Phase 3 · CRF parser<br/>Gate: beats libpostal; size and speed targets met"]
  n["Neural track (Burn)<br/>Gate: comparison report; cleaning must help"]
  p4["Phase 4 · Languages and hard countries<br/>Gate: no country more than 1 point worse than libpostal"]
  p5["Phase 5 · Bindings and release<br/>Gate: DuckDB benchmark, clean community install, v1.0 report"]
  v1{{"v1.0 release"}}
  p6["Phase 6 · v1.1<br/>Gate: its own published report"]
  p0 --> p1
  p0 --> p2
  p1 --> p3
  p2 --> p3
  p2 --> n
  n -.->|label fixes| p2
  p3 --> p4
  n --> p4
  p4 --> p5 --> v1 --> p6
```

Phase 3 needs both Phase 1 and Phase 2. With one session at a time, work goes in runs of related issues, following their “Blocked by” links, and neural-track tasks start once the first training data exists.

## Open questions and risks

Phase 0 has checked the riskiest assumptions; each row it could check states what the check found, and the others are still open.

| Risk | Impact | Mitigation |
| --- | --- | --- |
| ~~A Rust v1 extension may not load in DuckDB 2.0~~ | The extension plan changes | Checked in Phase 0: it loads in DuckDB 2.0.1 (see the [decision log](decision-log.md#2026-12-20--duckdb-extension-on-the-v1-c-api-go)); the fallback would have been the v2 API once it has Rust support |
| Young dependency: ICU4X transliteration (experimental) | Rework after upgrades | Checked in Phase 0: no longer on the runtime path. Expansion uses our own tables; ICU4X, pinned to one version, is their test reference and may be used in data generation. See the decision log: [ICU4X check](decision-log.md#2026-12-20--icu4x-transliteration-and-segmentation-partial-go), [speed](decision-log.md#2026-12-20--transliteration-speed-against-libpostal) |
| Young dependency: Burn (before 1.0) | Rework after upgrades | Go in Phase 0: trains on CUDA, and the weights load on a CPU backend for inference (see the [decision log](decision-log.md#2026-12-20--burn-on-cuda-for-the-neural-track-go)). Pinned to one version behind a thin wrapper of our own |
| Young dependency: DuckDB C API v2 | Rework when the extension moves to v2 | v2 is still unstable; we build on v1, which passed the Phase 0 load check (see the [decision log](decision-log.md#2026-12-20--duckdb-extension-on-the-v1-c-api-go)). Our own thin layer contains a later move to v2 |
| The geographic split makes accuracy look lower than libpostal’s 99.45% | Misleading comparisons | Report random and geographic splits; run libpostal on the same frozen sets |
| Synthetic training data differs from real messy input | Weak results on real data | Hard-case test set, typo variations, a corrections file fed by user reports after release |
| Model size target missed | Slow downloads, high memory | Tune hash size, pruning and quantization against measurements; regional models as fallback |
| ODbL packaging of the model is misjudged | Licensing problem at release | Separate license per file; review by a lawyer or the OSMF Licensing Working Group before release |
| Rights to publish hard-case records | Records that can’t be published | Track origin per record; unpublishable records stay out of git |
| Multi-hour training and data runs on a desktop | Lost runs | Checkpointing; runs restartable by stage |

Open questions:

1. ~~The exact manifest format of the Python pipeline~~: settled in Phase 0; see [data-layout.md](../spec/data-layout.md) and [manifest.md](../spec/manifest.md).
2. ~~v1.0 targets~~: confirmed after the first baselines; see “v1.0 targets” and the [decision log](decision-log.md).
3. Whether `addrs` is free on crates.io, PyPI, GitHub and Hugging Face, and when to claim it.
