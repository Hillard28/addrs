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

## 2026-12-20 — Burn on CUDA for the neural track: go

Context: Phase 0 go/no-go (#3) for "Neural tooling" in
[plan.md](plan.md#parser-model): Burn must train a small tagger on CUDA on
the development GPU (RTX 4070 SUPER, driver 620.85, CUDA 13.5), and the
weights must load on a CPU backend for inference.

Decision: **Go.** Burn `=0.22.1` trains a BiLSTM tagger on the CUDA backend;
its safetensors weights load on the Flex CPU backend (pure Rust, no native
libraries) and tag every held-out token the same as the GPU. The check is
`cargo run --release -p addrs-neural --features cuda --example cuda_check --
--out <dir>` (toy data: 32 token ids, 4 labels that depend on both
neighbours; embed 32, hidden 64 per direction; 5 × 200 steps, batch 64 × 32
tokens, Adam 3e-3).

| Measure | Result |
| --- | --- |
| Training | loss 0.0016 after epoch 1, 0.0001 after epoch 5; held-out accuracy 1.0 on GPU and CPU |
| Speed, CUDA | 24 steps/s at batch 64; 23.5 at 512; 22.6 at 2048 (≈1.5 M tokens/s) |
| Speed, CPU (Flex, same model) | 32 steps/s at batch 64 |
| Peak GPU memory | Burn allocator: 20 MiB reserved at batch 64, 125 MiB at 512, 503 MiB at 2048. Whole process (nvidia-smi): 2.25 GiB at batch 64, 2.7 GiB at 2048; about 2 GiB of that comes with fusion and autotune (204 MiB without them) |
| CPU vs GPU scores | largest difference 3.9e-3 to 4.6e-3 across runs (scores up to 13.6); 0 tokens tagged differently |

Details that hold from here on:

- **Tolerance is TF32's, not f32's.** On tensor-core GPUs Burn's matmuls
  round f32 inputs to TF32 (10-bit mantissa, unit roundoff 2^-11 ≈ 4.9e-4)
  and Burn 0.22 has no switch to stop it. The measured error (≈3e-4 of the
  largest score) fits that. The check's tolerance is
  `|gpu − cpu| ≤ 5e-3 + 5e-3 × |cpu|` (about ten TF32 rounding units) plus
  identical predicted labels; the worst score uses 0.47 of it. The 1e-4
  proposed before the run assumed full f32 on the GPU; the TF32 tolerance
  was accepted after the measurement. CPU inference, which
  is what would ship, is full f32. GPU training is not bitwise
  reproducible: autotune can pick different kernels on different runs.
- **Speed is bound by per-step overhead, not GPU work.** A step takes
  ~42 ms from batch 64 to 2048, and the CPU beats the GPU at batch 64.
  Burn's LSTM runs every time step and each of the four gates as separate
  small operations. Train with large batches; a fused LSTM cell of our own
  is the first thing to try if training time matters (#16).
- **What Burn has for a BiLSTM-CRF:** `Lstm`, `BiLstm`, `Gru`, `BiGru`
  (checked against PyTorch in Burn's tests), embeddings, cross-entropy,
  Adam, safetensors through `burn-store`. No CRF layer: ours, as expected.
- **Features.** `burn` is used with `default-features = false`, which also
  drops each backend's own defaults. `addrs-neural` restores them
  explicitly: `simd` and `rayon` for Flex, `fusion` and `autotune` for CUDA
  (without them CUDA trained at 15 steps/s). Crate features: none (model,
  safetensors, CPU inference), `train` (autodiff and Adam, runs on the CPU),
  `cuda` (adds the CUDA backend).
- **Building `cuda` downloads LLVM.** `cubecl-cuda` depends on
  `tracel-llvm-bundler`, which downloads a prebuilt LLVM (≈320 MB, cached
  in `~/.local/share/tracel`) the first time it compiles. Checksums come
  from the same release host. Burn 0.21 did not do this; staying on 0.22.1
  was chosen anyway.
- **llvm-sys is held at 231.0.5** in `Cargo.lock`. 231.0.6 hides
  `LLVM_InitializeAll*` behind `disable-alltargets-init`, which
  `cubecl-llvm` turns on, so `pliron-llvm` 0.19.0 no longer compiles.
  Dependabot ignores `llvm-sys` until the next Burn upgrade.
- **Licenses.** `deny.toml` gains per-crate exceptions: MPL-2.0 for
  `colored` (in `burn-tensor`, so part of CPU inference), `buildid` and
  `option-ext` (cubecl); CDLA-Permissive-2.0 for `webpki-roots` (used only
  by the LLVM download at build time). A binary that ships the MPL crates
  must say where their source is.

Reason: every part of the check passed. Speed is enough for the neural
track's purpose (comparison and data cleaning, not shipping), and the
overhead has a known fix. The PyTorch fallback stays unused.

Affects: `addrs-neural`, `deny.toml`, `.github/dependabot.yml`,
`Cargo.lock`; follow-ups #15 (CI coverage of `train` and `cuda`) and #16
(fused LSTM cell).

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
