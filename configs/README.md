# configs

TOML configuration for the data pipeline and training: build profiles (`full`,
`permissive`) and their license allowlists, variation rates, and country
balancing settings.

Changes here change what a build produces, and build profiles decide which
licenses ship in a model, so review them as carefully as code.

`eval-data.toml` lists the evaluation-only third-party data that
`cargo xtask fetch-eval-data` downloads into `$ADDRS_EVAL_DIR`, with each
file's license as its source states it and its pinned SHA-256. Nothing in it
is ever used for training, committed, shipped or published.

`libpostal-exclusions.toml` lists the lines of libpostal's dictionaries that
are not converted, because they came from a source under a share-alike license
or from OSM data. The format is in
[`docs/spec/dictionaries.md`](../docs/spec/dictionaries.md#lines-left-out).
