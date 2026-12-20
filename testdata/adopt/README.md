# datagen adopt fixture

A raw data root with one synthetic dataset, `demo/sample/2026-01-01`, and a
source registry for it (`sources.toml`). All data here was written for these
tests and holds no third-party data.

Synthetic fixture written for addrs tests.

Fixture notice for nested/beta.txt.

Tests copy this folder to a temporary directory before changing anything, so
broken variants (missing files, wrong hashes, symlinks) are built in the test
code rather than stored here.
