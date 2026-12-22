# dictionaries

TOML dictionaries used by normalization, expansion and the parser: abbreviations,
street types, directionals, unit and level words, and similar lists, per
language. `addrs-dict` checks them and compiles them to FSTs.

After editing a file, format it and run the checks:

```sh
taplo fmt        # taplo 0.10.0, the version CI uses
cargo nextest run -p addrs-dict
```

The schema is specified in [`docs/spec/`](../docs/spec/). Each file names the
sources it was built from and their licenses; anything reused from libpostal is
credited in [`NOTICE`](../NOTICE).
