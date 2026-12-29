# testdata

Small fixtures for tests only: a few rows or kilobytes each, safe to publish.
Every record keeps its source ID and license tag.

Never put large data, generated data, models, or hard-case records that may not
be published here. Those live outside git, in the directories set in `.env`.

`stages/` holds the expected output of `datagen`'s stages on their fixtures, at
`stages/<stage name, as folders>/r<revision>/<fixture>/`. Once it is on `main`,
the expected output of a revision is final: a stage that writes something else
gets a new revision, with its own expected output next to the old one. New
fixtures can be added to a revision at any time. `check_stage` in
`addrs_datagen::stage::testing` compares and enforces this; run a stage's test
with `ADDRS_ACCEPT_STAGE_OUTPUT=1` to write expected output that doesn't exist
yet, then review it.

`expand/dictionaries/` holds the small dictionaries that
`crates/addrs-expand/tests/expand.rs` expands addresses with. The entries are
made up for the tests.

The files in `expand/` are the cases of `crates/addrs-expand/tests/cases.rs`,
which uses the repository's own dictionaries: libpostal's checks of ordinary
expansion (`libpostal.toml`), the inputs of its checks of root expansion with full
expansions of our own (`root-inputs.toml`), addresses of our own (`own.toml`), and
what we do not give, with a verdict (`disagreements.toml`). Each file says at its
top where its texts come from. When a case is added or removed, change its number
in `cases.rs` too.
