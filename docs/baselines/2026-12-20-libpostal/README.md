# libpostal baselines, 2026-12-20

The first measurements of libpostal's default model and Senzing's model, which
the v1.0 targets are set against (decision log, "libpostal and Senzing
baselines; v1.0 targets").

| File | What |
| --- | --- |
| `senzing-test-1.md`, `senzing-test-1.json` | Both models on the Senzing test set: accuracy overall, per label and per country; speed; load time; peak memory; size on disk |
| `translit-speed.md`, `translit-speed.json` | ICU4X transliteration against libpostal's (decision log, "Transliteration speed against libpostal") |

The JSON files are pretty-printed so that a re-run diffs line by line. Their
format is documented in `addrs-eval` (`report.rs`, `translit_speed/report.rs`).
The reports hold numbers and, where a model's output could not be lined up,
up to ten example record IDs; never address text.

## How they were made

From the repository root, with `ADDRS_EVAL_DIR` set in `.env`:

```sh
cargo run --release -p addrs-eval --features libpostal -- \
  run --set senzing-test --set-version 1 --out-dir docs/baselines/2026-12-20-libpostal
cargo run --release -p addrs-eval --features libpostal -- \
  translit-speed --out-dir docs/baselines/2026-12-20-libpostal
```

`translit-speed` finds its samples at `testdata/translit/samples.tsv`, a path
relative to the current folder.

## What was measured

| Item | Value |
| --- | --- |
| addrs | Commit `acc9dd3` (main); `addrs-eval` 0.0.0 |
| Build | `--release`, feature `libpostal`; rustc 1.100.0 |
| libpostal | 1.1.4, built from master, commit `25099c506612b34b23b1bfe286ca6321fcf06f35`, unmodified |
| Test set | `senzing-test` version 1, label set 1 (`$ADDRS_EVAL_DIR/test-sets/senzing-test/1/`) |
| Transliteration samples | `testdata/translit/samples.tsv` |

Each model loads from its data folder under `$ADDRS_EVAL_DIR`, installed by
`cargo xtask fetch-eval-data` with the hashes pinned in
`configs/eval-data.toml`:

| Model | Data folder | Files |
| --- | --- | --- |
| `libpostal-default` (libpostal default model v1.0.0) | `$ADDRS_EVAL_DIR/libpostal-default/` | `libpostal_data.tar.gz`, `parser.tar.gz`, `language_classifier.tar.gz`, all v1.0.0 |
| `libpostal-senzing` (Senzing model for libpostal v1.2.0) | `$ADDRS_EVAL_DIR/libpostal-senzing/` | `libpostal_data.tar.gz` v1.1.0, `parser.tar.gz` v1.2.0, `language_classifier.tar.gz` v1.1.0 |

`translit-speed` sets libpostal up from `libpostal-default` (its default
`--model`); the Senzing model's `transliteration.dat` is the same
file.

## Machine

The reference desktop. Speed numbers compare only with runs on the same
machine.

| Item | Value |
| --- | --- |
| CPU | AMD Ryzen 9 7950X3D: 16 cores, 32 threads, AVX-512; two CCDs, only one with the 3D V-Cache |
| Memory | 96 GB |
| GPU | Not used |
| Storage | `$ADDRS_EVAL_DIR` on the internal NVMe drive (btrfs) |
| OS | Arch Linux, kernel 7.3.9 |

Speed is one thread. The first load of each model is reported as "first run,
cache state unknown"; the files were already in the page cache, so it matches
the warm load. A real cold load time comes from #41.
