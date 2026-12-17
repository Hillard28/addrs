# addrs

International postal address parsing, normalization and language detection in
Rust, with a DuckDB extension.

`addrs` is a from-scratch, modern alternative to
[libpostal](https://github.com/openvenues/libpostal). It uses the same 20 output
labels as libpostal, so results can be compared directly, and aims to improve on
it in accuracy, model size, load time and speed.

> **Status: early development.** Nothing is usable yet. The design is in
> [`docs/design/`](docs/design/).

## Planned features

- **Parse** an address into labeled parts (`house_number`, `road`, `city`,
  `postcode`, …), each with a confidence score.
- **Expand** an address into normalized variants for matching and search.
- **Detect** the language(s) an address is written in.
- **Deduplicate** addresses (planned for v1.1).

These will be available as:

- a Rust library
- the `addrs` command-line tool
- a DuckDB extension (`addrs_parse`, `addrs_expand`, …) for DuckDB 2.x
- Python bindings (planned for v1.1)

## Data and models

Models are trained on open data: OpenStreetMap, OpenAddresses, Overture Maps
and GeoNames. Each data source keeps its own license, and each model ships with
an attribution file. Model files are licensed separately from this source code;
see each model's `ATTRIBUTION.md` and `LICENSES/` folder.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
