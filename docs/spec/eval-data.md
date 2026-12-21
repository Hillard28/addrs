# Evaluation data

The third-party data the evaluation harness compares against: libpostal's
default model, Senzing's model and Senzing's test set. This is a contract
between `cargo xtask fetch-eval-data`, which downloads and installs the data,
and `addrs-eval`, which reads it. It covers the committed list of what to
download (`configs/eval-data.toml`), the layout of `$ADDRS_EVAL_DIR`, and the
manifest written there (`manifest.toml`).

Everything here is evaluation-only: never used for training, and never
committed, shipped or published, test-set rows included. See the decision
log entry "Evaluation data: pinned downloads, licenses as stated, libpostal
through one unsafe module".

```mermaid
flowchart LR
  list["configs/eval-data.toml<br/>URL, version, license, SHA-256"] --> fetch["cargo xtask fetch-eval-data"]
  fetch --> dir["$ADDRS_EVAL_DIR<br/>downloads/, installed sets"]
  fetch --> man["$ADDRS_EVAL_DIR/manifest.toml<br/>what is installed, libpostal build"]
  dir --> eval["addrs-eval"]
  man --> eval
  list --> eval
```

## Root

`ADDRS_EVAL_DIR` holds only evaluation data. Like every root, it comes from
its command-line flag (`--eval-dir`), then its environment variable, then
`.env` (see "Local paths" under
[Conventions](../design/plan.md#conventions) in the plan). It sits on the
internal drive so model load times compare fairly between models.

```
$ADDRS_EVAL_DIR/
  manifest.toml                 what is installed (written by fetch-eval-data)
  downloads/<set-id>/<file>     each verified download, kept so reruns skip it
  <set-id>/                     an installed set: archives unpacked, other files copied
  test-sets/<set-id>/<version>/ test sets converted by addrs-eval (test-sets.md)
```

- `downloads/` and `test-sets/` are reserved: no set in the list may use
  either as its ID.
- An installed set's folder is rebuilt from its downloads whenever a file
  changes, in a staging folder (`.<set-id>.staging`) that is then renamed into
  place, so a failed install never leaves a half-built set.
- `test-sets/` is written only by `addrs-eval`, following
  [test-sets.md](test-sets.md). `fetch-eval-data` never touches it.

## List: `configs/eval-data.toml`

Committed. One `[[set]]` per thing the harness evaluates with (a libpostal
data folder, a test set), each with one `[[set.file]]` per download.

```toml
format = 1

[[set]]
id = "libpostal-senzing"
name = "Senzing model for libpostal"
homepage = "https://github.com/Senzing/libpostal-data"
version = "v1.2.0"
license = "Apache-2.0 (repository license)."

[[set.file]]
name = "parser.tar.gz"
version = "v1.2.0"
url = "https://public-read-libpostal-data.s3.amazonaws.com/v1.2.0/parser.tar.gz"
unpack = true
sha256 = "8d6379aafae2277e2aef75978b7fcb45d10841d8012a5e44288b93bb9c439e6a"
size = 1317797827
retrieved = 2026-12-20
```

(One set and one file shown.)

| Field | Required | Meaning |
| --- | --- | --- |
| `format` | yes | This format's version, `1`. Readers refuse any other |
| `set.id` | yes | Lowercase ASCII letters, digits and `-`, not starting with `-`; unique; not `downloads` or `test-sets`. Also the set's folder name under `$ADDRS_EVAL_DIR` |
| `set.name` | yes | Human-readable name, used in reports |
| `set.homepage` | yes | Where the set is published |
| `set.version` | yes | The set's version as its publisher names it. Reports name it |
| `set.license` | yes | The license worded exactly as the source states it. Copied into the manifest, into converted test sets and into reports; never written into code |
| `set.file.name` | yes | A plain file name: ASCII letters, digits, `.`, `_` and `-`; not `.` or `..`; unique within the set |
| `set.file.version` | yes | The file's own version, which can differ from the set's (Senzing's model takes its base data from `v1.1.0` and its parser from `v1.2.0`) |
| `set.file.url` | yes | `https://` (`file://` is accepted only in tests) |
| `set.file.unpack` | no | `true` to unpack the file (a `.tar.gz`) into the set's folder; otherwise it is copied there unchanged. Default `false`, omitted when false |
| `set.file.sha256` | with `size`, `retrieved` | SHA-256 of the file, 64 lowercase hex digits ([hashing rule](manifest.md#hashing-rule)) |
| `set.file.size` | with `sha256`, `retrieved` | Size in bytes |
| `set.file.retrieved` | with `sha256`, `size` | Date the hash was recorded, a plain TOML date (`YYYY-MM-DD`) |

`sha256`, `size` and `retrieved` are given together or not at all. A file
without them is unpinned.

### Pinning

The sources publish no hashes, so hashes are recorded on first download.

| Command | Unpinned files | Pinned files |
| --- | --- | --- |
| `fetch-eval-data` | Refuses to run | Downloads unless already present with the pinned hash; fails if the hash or size differs |
| `fetch-eval-data --pin` | Downloads and records hash, size and date | As above: never changes a recorded hash |
| `fetch-eval-data --repin` | Downloads and records | Downloads again and records what it is now |

`--pin` and `--repin` rewrite the whole file. Only the comment block at its
top is kept, and the file stays LF-only. Every change to the list is reviewed
in a pull request.

## Manifest: `$ADDRS_EVAL_DIR/manifest.toml`

Written by `fetch-eval-data` after every successful run; never edited by
hand. It records what is installed and the libpostal build the baselines run
against. `addrs-eval` reads it to find each model's data folder and to name
the versions in its reports.

```toml
# Written by `cargo xtask fetch-eval-data`; do not edit.
# Evaluation-only data: never used for training, committed, shipped or
# published, test-set rows included.

format = 1

[libpostal]
description = "libpostal 1.1.4 (built from master, commit 25099c506612b34b23b1bfe286ca6321fcf06f35)"
version = "1.1.4"
built_from = "master"
commit = "25099c506612b34b23b1bfe286ca6321fcf06f35"
modified = false
recorded = 2026-12-20

[[set]]
id = "libpostal-senzing"
name = "Senzing model for libpostal"
homepage = "https://github.com/Senzing/libpostal-data"
version = "v1.2.0"
license = "Apache-2.0 (repository license)."
dir = "libpostal-senzing"

[[set.file]]
name = "parser.tar.gz"
version = "v1.2.0"
url = "https://public-read-libpostal-data.s3.amazonaws.com/v1.2.0/parser.tar.gz"
sha256 = "8d6379aafae2277e2aef75978b7fcb45d10841d8012a5e44288b93bb9c439e6a"
size = 1317797827
retrieved = 2026-12-20
path = "downloads/libpostal-senzing/parser.tar.gz"
unpacked = true
```

(One set and one file shown.)

| Field | Meaning |
| --- | --- |
| `format` | This format's version, `1`. Readers refuse any other; a manifest that can't be read is deleted and rebuilt by rerunning `fetch-eval-data` |
| `libpostal` | The libpostal source checkout the baselines are built from. Absent until `--libpostal-src <checkout>` is given once; later runs keep it |
| `libpostal.description` | How reports name the build: `libpostal <version> (built from <built_from>, commit <commit>)` |
| `libpostal.version` | `LIBPOSTAL_VERSION` from the checkout's `configure.ac` |
| `libpostal.built_from` | `tag <name>` when the checkout is exactly at a tag, otherwise the branch name |
| `libpostal.commit` | Full commit hash |
| `libpostal.modified` | Whether tracked files differed from the commit when it was recorded |
| `libpostal.recorded` | Date it was recorded |
| `set` | One entry per set in the list, in the list's order, every file pinned |
| `set.id`, `set.name`, `set.homepage`, `set.version`, `set.license` | Copied from the list |
| `set.dir` | The installed folder, relative to `ADDRS_EVAL_DIR`, with `/` separators |
| `set.file.name`, `.version`, `.url`, `.sha256`, `.size`, `.retrieved` | Copied from the list |
| `set.file.path` | The verified download, relative to `ADDRS_EVAL_DIR`: `downloads/<set-id>/<name>` |
| `set.file.unpacked` | Whether the file was unpacked into `dir` (the list's `unpack`) |

Unknown fields are an error in both files.

## libpostal data folders

The two model sets (`libpostal-default`, `libpostal-senzing`) unpack into the
folder layout libpostal expects of a data directory:

```
<set-id>/
  address_expansions/  address_parser/  language_classifier/  numex/  transliteration/
```

libpostal is always pointed at one of these folders explicitly
(`libpostal_setup_datadir`, `libpostal_setup_parser_datadir`), and the
harness checks the parser's files are there first. It never falls back to
libpostal's compiled-in data directory. libpostal's setup is global to a
process, so each model runs in its own child process.

libpostal itself is not part of this data. It is built from source and
installed in `/usr/local/lib` (or the folder `LIBPOSTAL_LIB_DIR` names), and
found without pkg-config; the manifest records which source it was built from.
