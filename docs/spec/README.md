# Specs

Contracts that other tools rely on. Code follows these documents; changing one
is a deliberate, reviewed decision.

| Spec | Covers |
| --- | --- |
| [data-layout.md](data-layout.md) | Raw source folders, bookkeeping files, path rules, adopted-source folders |
| [manifest.md](manifest.md) | Hashing rule, raw manifest (`_manifest.json`), source registry (`configs/sources.toml`), upstream address sources (`configs/upstream-sources.toml`), adopted-source manifest (`manifest.toml`), what `datagen adopt` checks, stage outputs and skipping (`stage.toml`), rules for byte-identical outputs, the run manifest (`run.toml`) |
| [eval-data.md](eval-data.md) | The evaluation data list (`configs/eval-data.toml`), the layout of `$ADDRS_EVAL_DIR`, the eval manifest (`manifest.toml`), libpostal data folders |
| [test-sets.md](test-sets.md) | Character ranges, the test-set record format (`records.zstd.parquet`), set folders and `test-set.toml`, converting the Senzing test set |
| [dictionaries.md](dictionaries.md) | Dictionary files (`dictionaries/<lang>/<category>.toml`), dictionary sources and licenses, categories, the dictionary checks, the lookup files (`<lang>.fst`) and their header, how phrases are found in address text, the Parquet export, converting libpostal's dictionaries, the lines left out of it (`configs/libpostal-exclusions.toml`) |
| [number-words.md](number-words.md) | The rules for numbers written as words (`crates/addrs-expand/numbers/<lang>.toml`), their checks, how numbers are read, the endings of ordinals, Roman numerals, converting libpostal's rules |
| [records.md](records.md) | The shared address record format (`records`), the GeoNames tables (`postcodes`, `countries`, `places`, `place_names`), the datasets a record draws on, the ingest work layout, the rejection report (`rejections.toml`) |

Planned specs:

- Model bundle format
