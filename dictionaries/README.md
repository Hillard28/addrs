# dictionaries

TOML dictionaries used by normalization, expansion and the parser: abbreviations,
street types, directionals, unit and level words, and similar lists, per
language. `addrs-dict` checks them and compiles them to FSTs.

After editing a file, format it and run the checks:

```sh
taplo fmt        # taplo 0.10.0, the version CI uses
cargo nextest run -p addrs-dict --features build
```

Without `--features build`, the second command skips the dictionary checks and
still passes.

Most files were converted from libpostal once, by
`cargo xtask convert-libpostal-dicts`, and are edited by hand since then. When
you first edit such a file, change its `sources` to `["libpostal", "addrs"]`
(the license stays `MIT`); a test fails otherwise. Never edit
`libpostal-conversion.toml`, the record of the conversion.

To compile them, `cargo xtask build-dicts --out-dir <dir>` writes the lookup
files (`en.fst`) and the Parquet table.

The schema is specified in [`docs/spec/`](../docs/spec/). Each file names the
sources it was built from and their licenses; anything reused from libpostal is
credited in [`NOTICE`](../NOTICE).
