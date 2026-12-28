# Number rules

How numbers are written as words, one TOML file per language. The format, the
checks and how numbers are read are in
[docs/spec/number-words.md](../../../docs/spec/number-words.md). `build.rs`
compiles the files into the crate.

`en.toml` and `de.toml` were converted from libpostal's rules
(`libpostal-conversion.toml` counts what was converted) and are edited by hand
since. Format them with `taplo fmt`.
