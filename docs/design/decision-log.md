# Decision log

Decisions made after the plan was agreed, newest first. Each entry is short;
when a decision changes `plan.md` or a spec, update that document too and link
it here.

Entry format:

```
## YYYY-MM-DD — <decision, in a few words>

Context: what prompted the decision.
Decision: what was decided.
Reason: why, including options rejected.
Affects: plan sections, specs, crates or issues it touches.
```

<!-- Entries go below this line. -->

## 2026-12-20 — Weekly grouped dependency updates

Context: CI actions are pinned to commit SHAs and dependencies are locked in
`Cargo.lock`. Without automation the pins go stale and miss security fixes
(#8).

Decision: Dependabot version updates (`.github/dependabot.yml`) for
`github-actions` and `cargo`, weekly on Monday. Every bump in an ecosystem is
grouped into one PR, majors included, so a week brings at most two PRs. Each
waits 7 days after a release before proposing it. Commit titles are
`ci: …` (actions) and `chore(deps): …` (cargo). Nothing is merged
automatically; the PRs run the normal CI, including `cargo deny check`.

Reason: Separate PRs per dependency mean many rebases and merges each week.
Splitting majors into their own group was rejected: for 0.x crates a breaking
release counts as a "minor" update, so it would not isolate breakage. If a
large crate keeps blocking the batch, give it its own group. The cooldown
leaves time for a bad or compromised release to be found and pulled.

Affects: `.github/dependabot.yml`, CI. Follow-up #13 adds the
`gitsubmodule` and `uv` ecosystems for the DuckDB extension.

## 2026-12-20 — DuckDB extension on the v1 C API: go

Context: Phase 0 go/no-go (#2) for the "Extension API" decision in
[plan.md](plan.md#duckdb-extension-and-other-bindings): a minimal Rust extension
on DuckDB's v1 C API must load in DuckDB 2.0.1.

Decision: **Go.** A Rust extension built with the `duckdb` crate
(`=1.20001.0`, features `vscalar` and `loadable-extension`) and
extension-ci-tools (`v2.0-cyanoptera`) loads in the DuckDB 2.0.1 CLI with
`-unsigned`. A VARCHAR function, a STRUCT-returning function and the
extension setting `addrs_model_path` all work; `test/sql/addrs.test` in
`addrs-duckdb` covers them. Details that hold from here on:

- Stable ABI only (`USE_UNSTABLE_C_API=0`, footer ABI type `C_STRUCT`). The
  extension requests v1 C API **v1.5.6**, the current v1 version in DuckDB
  2.0.1. Its API struct has no unstable entries, so nothing in the `duckdb`
  crate forces the unstable ABI. One build loads on any DuckDB that provides
  C API v1.5.6, not only on 2.0.1 exactly.
- Settings: the C API has them (stable since v1.5.6), but the `duckdb`
  crate does not wrap them, and its `Connection` hides the raw handle that
  registration needs. `addrs-duckdb` therefore has its own entry point instead
  of the `duckdb_entrypoint_c_api` macro, plus a small `unsafe` settings module
  (`src/settings.rs`). The setting has GLOBAL scope, matching "one model per
  database". Reading a setting inside a scalar function is possible only at
  bind time through raw calls (`duckdb_scalar_function_get_client_context`,
  `duckdb_client_context_get_config_option`); that is left to the
  model-loading work.
- Layout: the extension-template-rs files (Makefile, `extension-ci-tools`
  submodule, `test/sql/`) live in `crates/addrs-duckdb/`. Where they must sit
  for the community-extensions build is still open.
- Python test tools (DuckDB 2.0.1, the sqllogictest runner) are managed with
  uv (`pyproject.toml`, `uv.lock`). `make configure` runs `uv sync` into
  `configure/venv` in place of extension-ci-tools' pip step.
- The Rust library is named `addrs_duckdb`, so the extension can later depend
  on the `addrs` crate. The Makefile copies it to `addrs.duckdb_extension`.

Reason: the check passed, so the v1 API through the official crate stays.
The fallback (the v2 API) still has no Rust bindings. Release build: 1.7 MB.

Affects: `addrs-duckdb`; follow-ups for extension CI, the
community-extensions layout and bind-time setting access.
