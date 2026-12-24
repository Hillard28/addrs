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
