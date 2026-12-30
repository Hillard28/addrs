# Fuzz targets

`cargo-fuzz` targets for the code that must never panic on any input. Fuzz
runs are local; CI only checks this crate's dependencies with `cargo deny`.

| Target | Checks |
| --- | --- |
| `expand` | `addrs_expand::Expander::expand` with the repository's dictionaries, several languages, countries and limits: no panic; never more variants than the limit; each is there once, in NFC, lowercase and with single spaces; a lower limit gives the first ones of a higher one; variants are left out only when the limit is reached; in ASCII text, two numbers never become one and no number is new but those of Roman numerals (both except in languages with rules for numbers written as words), and no punctuation is left but what has to stay |
| `forms` | `Normalized::visible`, `accent_free`, `ascii`, `ascii_in` and `plain_letters`: no panic; a form of a form changes nothing; composed and decomposed text give the same; the result is in NFC; the map covers the whole string in order, on grapheme cluster boundaries, except for invisible characters |
| `normalize` | `addrs_core::normalize` and `normalize_tokens`: no panic; normalizing twice changes nothing; the map covers the whole string in order, on grapheme cluster boundaries |
| `tokenize` | `addrs_core::tokenize`: no panic; tokens are in order, cover the whole string and sit on grapheme cluster boundaries |
| `transliterate` | `addrs_translit::transliterate` and `transliterate_both` with several languages and countries, and the table engine on the test tables and those the crate ships: no panic; a form, in either spelling, is in NFC, not blank, not the text itself and has no letter outside Latin; composed and decomposed text give the same; Latin text has no form |

## Setup

libFuzzer needs a nightly toolchain and a C++ compiler. `+nightly` overrides
the Rust version pinned in `rust-toolchain.toml`, which the rest of the
repository uses:

```sh
rustup toolchain install nightly
cargo install cargo-fuzz
```

## Running

From a scratch folder outside the repository, because the workers write their logs
(`fuzz-<n>.log`) to the current folder:

```sh
cargo +nightly fuzz run --fuzz-dir <repository>/fuzz <target> <seeds> -- \
  -jobs=4 -workers=4 -max_total_time=150
```

How long to run:

| When | Time |
| --- | --- |
| The code changed | 150 s with 4 workers, as above |
| Only dictionaries changed | 60 s (`-max_total_time=60`) |
| Phase 1 gate (#90) | 600 s for each target (`-max_total_time=600`) |

`<seeds>` is a small folder of inputs to start from, and new ones are added to it.
Without it, the run loads the whole local corpus in `fuzz/corpus/<target>/`, which
takes over a minute. Run it in the background while doing other work.

A run that finds a failing input stops and writes it to
`fuzz/artifacts/<target>/`, with the command that replays it. Add that input
to the crate's tests along with the fix.

This crate is a workspace of its own with its own `Cargo.lock`, so commands
in the repository root don't cover it:

```sh
cargo fmt --manifest-path fuzz/Cargo.toml
cargo +nightly clippy --manifest-path fuzz/Cargo.toml -- -D warnings
cargo deny --manifest-path fuzz/Cargo.toml --config deny.toml check
```
