# Dictionary check fixtures

One folder per rule of [`docs/spec/dictionaries.md`](../../docs/spec/dictionaries.md),
"Checks", each with two `dictionaries/` trees:

- `pass/` loads without problems. It shows what the rule still allows.
- `fail/` breaks that rule, and only that rule.

`crates/addrs-dict/tests/load.rs` loads them and keeps the messages for `fail/`
as snapshots. `f1/` is checked by taplo in CI instead. `skipped/` holds trees
where a file that can't be read keeps entries from being compared for ambiguity.
`crates/addrs-dict/tests/compile.rs` compiles `build/`, and `phrases.rs` finds
the phrases of `phrases/` in addresses, and
`inside.rs` those of `inside/` inside tokens. `crates/addrs-dict/src/plain/tests.rs`
compiles `plain-forms/`, one case per rule for phrases without their accents.
Its keys are part of the hash behind `PLAIN_FORM_VERSION`, so any
change to it needs a new version: test other cases elsewhere.

Characters that can't be seen, or that an editor may change, are written as TOML
escapes. `l3/fail/` is the exception: it holds a byte order mark and invalid
UTF-8. The entries are made up for the tests.
