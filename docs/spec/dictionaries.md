# Dictionaries

The format of the TOML dictionaries in `dictionaries/`, the checks every
file must pass, the two outputs the build generates from them, and how
libpostal's dictionaries are converted into them. Dictionaries hold the
words and phrases that addresses are built from (street types, unit and
level words, directionals, stopwords and the like), each with its standard
(canonical) form and its other written forms (variants).

```mermaid
flowchart LR
  ex["configs/libpostal-exclusions.toml<br/>lines left out"] --> conv
  lp["libpostal resources/dictionaries<br/>commit 25099c50, MIT"] --> conv["cargo xtask convert-libpostal-dicts<br/>run once"]
  conv --> toml["dictionaries/&lt;lang&gt;/&lt;category&gt;.toml<br/>committed, checked"]
  conv --> sum["dictionaries/libpostal-conversion.toml<br/>coverage summary"]
  toml --> build["dictionary build in addrs-dict<br/>cargo xtask build-dicts"]
  build --> fst["&lt;lang&gt;.fst<br/>runtime lookups, license header"]
  build --> pq["dictionaries.zstd.parquet<br/>DuckDB queries, datagen"]
```

Not covered here: rules for numbers written as words, which have
[a spec of their own](number-words.md), and the accent-free, plain-ASCII,
Arabic and Hebrew forms of the address text, which the plan's Unicode
normalization row adds at expansion time. Those are made by code. The
accent-free and plain-ASCII forms of the phrases themselves are covered here:
the build makes them, so a dictionary need not list them (see
[Plain forms](#plain-forms)).

## Terms

- **Stored text:** a string exactly as it is written in the TOML file.
- **Invisible characters:** U+00AD SOFT HYPHEN, U+061C ARABIC LETTER MARK,
  U+200B ZERO WIDTH SPACE, U+200E and U+200F (direction marks), U+202A to
  U+202E (embeddings and overrides), U+2060 WORD JOINER, U+2066 to U+2069
  (isolates) and U+FEFF ZERO WIDTH NO-BREAK SPACE (the byte order mark).
  None is part of a spelling. ZERO WIDTH NON-JOINER (U+200C) and ZERO WIDTH
  JOINER (U+200D) are not in this list: Persian and several Indic scripts are
  spelled with them.
- **Match form:** what lookups compare. It is made from the stored text in
  these steps, in this order:
  1. Every [invisible character](#terms) is dropped.
  2. U+00B4 ACUTE ACCENT and U+1FFD GREEK OXIA, its canonical equivalent,
     become `'`. This has to come before NFKC, which would make a space and
     a combining accent of them.
  3. NFKC.
  4. Full case folding (Unicode `CaseFolding.txt`, statuses C and F).
  5. Every U+0307 COMBINING DOT ABOVE directly after `i` or `ı` is dropped,
     and `ı` becomes `i`.
  6. NFKC again.
  7. Every [apostrophe](#terms) becomes `'`, and every [hyphen](#terms)
     becomes `-`. This has to come after NFKC, which gives some of
     them: `ŉ` gives `ʼn`, `″` gives `′′`, U+2011 gives U+2010 and U+1FEF
     gives a backtick.
  8. Every run of `White_Space` characters becomes one U+0020 SPACE.

  This is the plan's matching normalization, built in `addrs-core`, so a
  dictionary phrase and the address text it should match get the same match
  form. Example: `Straße`, `straße` and `strasse` all have the match form
  `strasse`; `№` has `no`; `Int’l` has `int'l`. `İ`, `I`, `i` and `ı` count as
  one letter in every language, so `SOKAĞI` and `sokağı` both have `sokaği`.
  The match form is for comparing only: it is not always a real spelling, so
  it is never used as a way to write the phrase.
- **Apostrophes:** the characters that are typed for `'` or look like it:
  the backtick, U+02B9 `ʹ`, U+02BB `ʻ`, U+02BC `ʼ`, U+02BD `ʽ`, U+02C8 `ˈ`,
  U+05F3 (the Hebrew geresh), U+2018 `‘`, U+2019 `’`, U+201B `‛` and
  U+2032 `′`, besides the two in step 2 of the match form. Not among them:
  the quotation marks `‚`, `‹` and `›`, and `ꞌ`, `ʾ` and `ʿ`, which are
  letters.
- **Hyphens:** U+2010 HYPHEN and U+05BE (the Hebrew maqaf). NFKC makes U+2010
  of U+2011 NON-BREAKING HYPHEN. Dashes (`–`, `—`) and the minus sign are not
  hyphens, neither here nor in the tokenizer.
- **Match form version:** a whole number for the rules and Unicode data the
  match form is made with, kept in `addrs-core` beside `normalize`
  (`MATCH_FORM_VERSION`). It is raised whenever the match form of any text
  changes, whether through our own rules or through an ICU4X or Unicode
  upgrade. A test hashes the match forms of every Unicode code point and
  fails if they change without a new version.
- **Plain forms:** a phrase as it is typed without its accents or in plain
  ASCII: the match forms of `Normalized::accent_free`, `ascii` and
  `ascii_in(<dir>)` in `addrs-core`, called on the stored text. The last one
  is a language's own ASCII spelling, where it has one. `gård` has `gard`, and
  in Danish also `gaard`. Forms that are the phrase's own match form do not
  count.
- **Plain form version:** a whole number for the [plain forms](#terms) and the
  rules that make keys of them (`PLAIN_FORM_VERSION` in `addrs-dict`). It is
  raised whenever a phrase gets other keys, or other readings for them. A test
  hashes the plain forms of every Unicode code point and the lookup files of
  `testdata/dict/plain-forms/`, which has a case for every rule, and fails if
  they change without a new version.
- **Phrase:** an entry's canonical form or one of its variants. A phrase
  may be several words (`p.o. box`); lookups match it against tokens.
- **Directory:** one folder under `dictionaries/`, either a language or
  `all`.

## File layout

```
dictionaries/
  README.md
  libpostal-conversion.toml     the conversion summary (see below)
  all/<category>.toml           language-independent lists
  <lang>/<category>.toml        one file per category per language
```

- `<lang>` is a lowercase BCP 47 primary language subtag: the ISO 639-1
  code where one exists, otherwise the ISO 639-3 code (`ast`, `fil`, `gsw`,
  `pap`). These are libpostal's folder names. One file holds every script
  the language is written in; there are no script or region subtags.
- `all/` holds lists that apply to every language (a few abbreviations for
  well-known people, and later shop and restaurant chains). At run time, the
  `all` directory is loaded along with every language. The checks treat it
  as part of every language's scope (see [Ambiguity](#ambiguity)).
- `<category>` is one of the [categories](#categories).
- No other files or folders. `README.md` and `libpostal-conversion.toml`
  are the only files at the top level.

## File format

```toml
[meta]
language = "en"
category = "street_types"
sources = ["libpostal"]
license = "MIT"
upstream_commit = "25099c506612b34b23b1bfe286ca6321fcf06f35"
upstream_files = [
  "resources/dictionaries/en/street_types.txt",
  "resources/dictionaries/en/ambiguous_expansions.txt",
]

[[entry]]
canonical = "avenue"
variants = ["av", "ave", "avn"]

# … more entries …

[[entry]]
canonical = "street"
variants = ["st", "str"]
also_literal = ["st"]
ambiguous_with = [{ category = "personal_titles", canonical = "saint" }]
```

UTF-8, no byte order mark, LF line endings. Files are formatted by taplo
with the repository's taplo configuration.

### `[meta]`

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `language` | string | yes | The directory name: a language subtag, or `all` |
| `category` | string | yes | The file name without `.toml` |
| `sources` | array of strings | yes | The [dictionary sources](#dictionary-sources) the file's entries come from, in that table's order, without repeats |
| `license` | string | yes | SPDX license expression for the whole file. Must be the one the sources table gives for this list of sources |
| `upstream_commit` | string | when `sources` has `libpostal` | The full 40-character lowercase hexadecimal libpostal commit the entries were converted from. The same in every file ([L9](#layout-and-fields)) |
| `upstream_files` | array of strings | when `sources` has `libpostal` | The libpostal files the entries were converted from, as paths from the root of the libpostal repository. The category file first, then `ambiguous_expansions.txt` if it supplied any `also_literal` value. A list, because both files feed the entries, and provenance names every file used |

`upstream_commit` and `upstream_files` are forbidden when `sources` does
not include `libpostal`.

### `[[entry]]`

At least one per file.

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `canonical` | string | yes | The standard form. Expansion produces it for any phrase of the entry |
| `variants` | array of strings | no | Other written forms: abbreviations, spellings, forms with or without punctuation. Leave it out for an entry that is only recognized, never expanded (most stopwords, most chains) |
| `also_literal` | array of strings | no | Phrases of this entry (the canonical form or variants) that may also be ordinary text and should be kept as written, as well as expanded. For example `st` may be "street", or part of a name. Each value is written exactly as the phrase it marks. This is libpostal's `ambiguous_expansions` |
| `ambiguous_with` | array of tables | no | The other entries this entry shares a phrase with, when their canonical forms differ (see [Ambiguity](#ambiguity)) |

Each `ambiguous_with` table names one entry:

| Key | Type | Required | Meaning |
| --- | --- | --- | --- |
| `category` | string | yes | The other entry's category |
| `canonical` | string | yes | The other entry's canonical form, written exactly as it is stored |
| `language` | string | no | Only `"all"`, to name an entry in `all/` from a language file. Left out, the entry is in the same directory |

References are tables, not `category/canonical` strings, because canonical
forms may contain `/` (libpostal has `магазин аудио/видео аппаратуры`).

An optional array is left out rather than written empty.

## Dictionary sources

Every file lists where its entries come from. Adding a source to this
table is a change to this spec.

| Source | What | License of its entries |
| --- | --- | --- |
| `libpostal` | libpostal's `resources/dictionaries`, converted once, without the [lines left out](#lines-left-out) (see [Converting libpostal's dictionaries](#converting-libpostals-dictionaries)). Credited in `NOTICE` with libpostal's copyright notice and the commit | `MIT` |
| `addrs` | Written for this project. Contributions come in under the project license | `MIT OR Apache-2.0` |

The only allowed combinations:

| `sources` | `license` |
| --- | --- |
| `["libpostal"]` | `"MIT"` |
| `["addrs"]` | `"MIT OR Apache-2.0"` |
| `["libpostal", "addrs"]` | `"MIT"` |

A libpostal file that later gains our own entries lists both sources and
stays `MIT`: our entries are offered under `MIT OR Apache-2.0`, so MIT is
available for them, and the file as a whole is MIT.

## Categories

39 categories. The names are libpostal's file names, so the mapping is one
to one:

| Group | Categories |
| --- | --- |
| Streets | `street_types`, `street_names`, `concatenated_suffixes_separable`, `concatenated_suffixes_inseparable`, `concatenated_prefixes_separable`, `cross_streets`, `directionals`, `near`, `elisions` |
| Numbers and postal | `number`, `house_numbers`, `no_number`, `post_office`, `postcodes` |
| Units, levels and entrances | `unit_types_numbered`, `unit_types_standalone`, `unit_directions`, `level_types_numbered`, `level_types_standalone`, `level_types_basement`, `level_types_sub_basement`, `level_types_mezzanine`, `staircases`, `entrances` |
| Places and buildings | `building_types`, `place_names`, `qualifiers`, `toponyms`, `chains`, `company_types` |
| People | `personal_titles`, `personal_suffixes`, `academic_degrees`, `given_names`, `surnames`, `people` |
| Other | `stopwords`, `synonyms`, `nulls` |

What each category holds is as described in libpostal's
`resources/dictionaries/README.md`. Four entries in that table need a
note:

- `chains` has no files yet. libpostal's chain lists come from OSM and are
  [left out](#lines-left-out); the category waits for a list of our own
  from Overture places (#121).
- `stopwords` (prepositions, articles and other very common words) is an
  ordinary category: mostly entries with no variants, plus a few with some
  (`and` with variant `&`).
- `synonyms` holds plain replacements with no address meaning (`bros` →
  `brothers`).
- `nulls` holds strings that mean "no value" in data (`null`,
  `not applicable`).

libpostal's 40th file name, `ambiguous_expansions`, is not a category. It
lists phrases that may also be ordinary text; that is a property of a
phrase, so it becomes the `also_literal` field. libpostal also declares
three dictionary types that have no files (`categories`,
`categories_plural`, `organizations`). They are not categories here.
Adding a category is a change to this spec.

## Checks

`addrs-dict` runs every check over every file under `dictionaries/`, and the
build fails on any failure. Each error names the file, the entry (by its
canonical form) and the rule's ID.

A file that cannot be read in full (a wrong name or place, invalid TOML, an
unknown or missing entry field) would make correct references to its entries
look wrong. While a directory or `all/` has such a file, A1 to A4 are not
checked for that directory, and the output says so and names the file.

### Layout and fields

- **L1.** Every file under `dictionaries/` is `README.md` or
  `libpostal-conversion.toml` at the top level, or `<dir>/<category>.toml`
  one folder down. There are no other files and no deeper folders.
- **L2.** `<dir>` is `all` or two or three lowercase ASCII letters.
  `<category>` is one of the 39 [categories](#categories).
- **L3.** The file is valid TOML in UTF-8, with no byte order mark.
- **L4.** The only top-level keys are `meta` and `entry`. `[meta]` and
  `[[entry]]` hold only the fields in their tables, `ambiguous_with` tables
  hold only `category`, `canonical` and `language`, and every value has
  the type given. Unknown fields fail; missing required ones fail. So does
  an `ambiguous_with` table whose `language` is anything but `"all"`.
- **L5.** `meta.language` equals `<dir>`, and `meta.category` equals
  `<category>`.
- **L6.** `meta.sources` and `meta.license` are one row of the
  [allowed combinations](#dictionary-sources).
- **L7.** `upstream_commit` and `upstream_files` are present exactly when
  `sources` includes `libpostal`. `upstream_commit` is 40 lowercase
  hexadecimal characters. The first `upstream_files` value is
  `resources/dictionaries/<dir>/<category>.txt`, for the file's own `<dir>`
  and `<category>`. The only other value allowed is
  `resources/dictionaries/<dir>/ambiguous_expansions.txt`, second.
- **L8.** The file has at least one `[[entry]]`. No optional array is
  empty.
- **L9.** `upstream_commit` is the same in every file under `dictionaries/`
  that has one, and equals `libpostal_commit` in
  `libpostal-conversion.toml` when that file is there. A summary without a
  valid `libpostal_commit` fails this rule too. So taking newer entries from
  libpostal means converting the whole set again at one commit, not file by
  file.

### Text

These apply to every phrase (`canonical`, every variant), every
`also_literal` value and every `ambiguous_with.canonical`.

- **T1.** The string is not empty.
- **T2.** The string does not begin or end with a `White_Space`
  character. Inside it, words are separated by exactly one U+0020 SPACE.
  No other `White_Space` character appears (tabs, no-break spaces and
  ideographic spaces fail).
- **T3.** No control character (general category `Cc`). Format characters
  (`Cf`) are allowed, except those in T4: ZERO WIDTH NON-JOINER (U+200C)
  and ZERO WIDTH JOINER (U+200D) are part of correct spelling in Persian
  and several Indic scripts. (libpostal's `fa` and `hi` files hold none
  today.)
- **T4.** No [invisible character](#terms) anywhere. They are all `Cf`, but
  none is part of any spelling: they arrive by copy and paste, and the match
  form drops them. This rule keeps the two U+200B the conversion
  removed from coming back. ZWNJ and ZWJ stay allowed.
- **T5.** The string is in NFC: it equals its own NFC normalization.
- **T6.** The string is lowercase: it equals its own Unicode default
  lowercase mapping (Rust's `str::to_lowercase`). This keeps written
  distinctions that the match form erases: `ß`, Greek final `ς`, Turkish
  `ı`, `№` and `ª` all stay as written.

### Entries

- **E1.** No two phrases of one entry are identical as stored. Phrases
  that differ as stored but share a match form (`straße` and `strasse`,
  `№` and `no`) are allowed. Both are real written forms, and datagen's
  abbreviation variations use them.
- **E2.** No two entries in one file have canonical forms with the same
  match form.
- **E3.** Every `also_literal` value is identical as stored to a phrase of
  the same entry. No value appears twice.

### Ambiguity

A phrase is ambiguous when it stands for more than one standard form, for
example `st` for "street" (`street_types`) and "saint"
(`personal_titles`). The check looks for these across every category of a
language at once.

- **Scope.** A language directory's scope is every entry in that
  directory plus every entry in `all/`. The `all` directory's own scope is
  just its own entries.
- **Collision.** Two different entries in one scope collide when a phrase
  of one and a phrase of the other share a match form, and the two
  entries' canonical forms have different match forms. So:
  - Phrases of one entry that share a match form never collide: they
    point to the same canonical form.
  - Entries with the same canonical form in different categories never
    collide (`planta` in both `level_types_numbered` and `place_names`).
    The phrase means the same thing in both, and the lookup reports both
    categories.

The rules:

- **A1.** When two entries in the same directory collide, each names the
  other in `ambiguous_with`.
- **A2.** When an entry in a language directory collides with an entry in
  `all/`, the language entry names the `all/` entry, with
  `language = "all"`. That one link covers both directions: the `all/`
  entry is not required to name it back, and cannot (`all/` entries never
  use `language`; one that does fails this rule).
- **A3.** Every `ambiguous_with` reference resolves. It names an entry in
  the given directory and category whose canonical form is identical as
  stored, and that entry collides with the referring entry. A reference to
  an entry that no longer collides fails, so markings cannot go stale.
- **A4.** An entry never names itself, and never names the same entry
  twice.

### Formatting

- **F1.** `taplo fmt --check` passes on the file with the repository's
  taplo configuration, `.taplo.toml`. taplo is pinned to 0.10.0, since
  another version may format differently; the `fmt` job in CI installs it
  and runs the check.

## Compiled outputs

`addrs-dict` builds two outputs from `dictionaries/`, behind its `build`
feature. Both are generated, never edited by hand, and never committed.
`cargo xtask build-dicts --out-dir <dir>` writes them. It replaces the
folder as a whole, so a language that is gone leaves no file behind, and it
refuses a folder that holds anything but an earlier build. Two builds of the same files with the same
`addrs-dict` version give byte-identical outputs: no timestamps, absolute
paths, host names or unordered maps go into either.

### Lookup files: `<dir>.fst`

One file per directory: `en.fst`, `de.fst`, …, `all.fst`. Lookups for a
language use its file plus `all.fst`. One file per directory, not per
category or per source, because a lookup asks every category of a
language at once, and the header can still name every source. In a model
bundle they sit under `dictionaries/`, as the plan's Bundle contents row
says.

The file starts with a fixed prefix and a TOML header, so the sources and
license can be read without the FST library (`head -c` shows them). All
integers are little-endian.

| Offset | Size | Content |
| --- | --- | --- |
| 0 | 8 | Magic: the ASCII bytes `ADDRSDIC` |
| 8 | 2 | Container version, `u16`. This spec defines version `1`. A reader refuses any other |
| 10 | 4 | Header length `N` in bytes, `u32` |
| 14 | `N` | Header: UTF-8 TOML, no byte order mark |
| 14 + `N` | to end | Body: the FST and the tables its values point into |

The header:

```toml
language = "en"
license = "MIT"
categories = ["directionals", "street_types"]
entries = 1234
keys = 4321
inputs_sha256 = "…64 lowercase hexadecimal characters…"
built_by = "addrs-dict 0.1.0"
body_version = 1
match_form_version = 3
plain_form_version = 1

[[source]]
name = "libpostal"
license = "MIT"
upstream_commit = "25099c506612b34b23b1bfe286ca6321fcf06f35"
```

| Field | Meaning |
| --- | --- |
| `language` | The directory: a language subtag, or `all` |
| `license` | SPDX expression for the file: the [sources table](#dictionary-sources) applied to the union of the sources of the directory's files, in the table's order. This is the same rule as for a TOML file that mixes sources: a directory with only `libpostal` files is `MIT`, one with only `addrs` files is `MIT OR Apache-2.0`, and one with both is `MIT` |
| `categories` | The categories with a file in the directory, sorted |
| `entries` | Number of entries across the directory's files |
| `keys` | Number of keys in the FST |
| `inputs_sha256` | The [input hash](#input-hash) of the directory's files |
| `built_by` | `addrs-dict` and its version |
| `body_version` | Version of the body layout. A reader refuses a version it does not know |
| `match_form_version` | The [match form version](#terms) the keys were made with. A reader refuses any version but its own, and the error names both. Otherwise the file would open normally and some lookups would find nothing, with no sign that anything is wrong |
| `plain_form_version` | The [plain form version](#terms) the keys were made with. Refused in the same way, and for the same reason |
| `[[source]]` | One per source in the union of the input files' sources, in the sources table's order: `name`, `license`, and `upstream_commit` for `libpostal` |

A reader refuses a file that has the wrong magic, an unknown container or
body version, another match form or plain form version, a header length that runs past the
end of the file, a header that is not valid TOML, or a header missing any
field above. It checks the versions in the header before the other fields,
since another version may have other fields.

How much of the body it checks is the caller's choice:

- **Full checks** refuse a damaged body. They compare the FST with the
  checksum inside it, then check every position stored in the body, the
  values in the FST included. This visits every key, and stops at the first
  one more than `keys`.
- **A trusted file** skips all of that, so opening takes the same time at any
  size. It is for bytes already checked against a SHA-256 from a trusted
  manifest, on which the full checks would find nothing.

Every lookup checks the positions it uses either way, so none reads outside
the tables.

**Known limit.** The checksum finds damage, not intent. A file made to
deceive can have a correct checksum over an FST that makes the `fst` crate
panic, or that keeps the full checks from finishing. A bundle's SHA-256 helps only if its manifest is
trusted. So a program in which a panic must not get through, the DuckDB
extension above all, has to catch panics where it opens files and looks
things up.

The body is internal to `addrs-dict`, which both writes and reads it;
`body_version` is raised whenever its layout changes. What it holds is
fixed here:

- One FST key per distinct phrase match form in the directory, as UTF-8
  bytes, and the keys for [plain forms](#plain-forms).
- Each key's value points to the key's readings: one per entry with a
  phrase of that match form or plain form. A reading gives the category, the canonical
  form (stored text) and two flags:
  - `canonical`: set when the canonical form's match form is the key. So it
    is not set for a plain form of the canonical form.
  - `also_literal`: set when any of the entry's phrases with that match
    form is in `also_literal`. For plain forms, see [below](#plain-forms).

  Phrases of one entry that share a match form collapse into one reading.
- `ambiguous_with` is not stored. A key with readings for more than one
  canonical form is ambiguous by definition, so the readings already say
  everything a lookup needs. The checks guarantee every such case is
  marked in the TOML files, and the Parquet export keeps the markings for
  queries. They do not compare plain forms: a test on the repository's
  dictionaries does.

#### Plain forms

Every phrase of an entry also gets keys for its [plain forms](#terms), with
the entry's reading, so that `direccion` finds `dirección` although no
dictionary lists it. This includes prefixes, suffixes and elisions. The rules,
for each plain form that is not the match form of a phrase of the same entry:

- **What is written wins.** If the directory has a phrase with this match
  form, the entry gets a reading there only if one of that key's written
  phrases has the same canonical form, by match form. So German `no` stays
  "nummer" and "nordost", and is not `nö` (Niederösterreich) as well. Swedish
  `vagen`, written as a street type, is also the suffix `vägen`.
- **The last period does not count** in that comparison, because `Ost.` in a
  text is looked up as `ost` and as `ost.`. German `öst.` (Österreich) gets no
  key `ost.`, since `ost` is "east".
- **Short forms.** For a form that is not written:
  - With one or two letters, there is no key: Danish `på` is not found as
    `pa`, which is in `P.A. Hansen`.
  - With three letters, the reading is always `also_literal`: Swedish `van` is
    "våning" in `van 2`, but not in `van Gogh`.

  Letters are counted, not characters: `i p e` and `vla.` have three.
- **Otherwise** `also_literal` is that of the phrase, or set if it is for any
  of several phrases with the same plain form.

A phrase that needs a plain form these rules leave out lists it as a variant.
`all/` has no language, so its phrases get no language form.

Known limit: a phrase typed with only some of its accents is not found:
`habitation à loyer modere` for `habitation à loyer modéré`.

#### Input hash

`inputs_sha256` is SHA-256 over this byte sequence, for each of the
directory's `.toml` files in order of their relative path:

1. The relative path from `dictionaries/`, with `/` separators (for
   example `en/street_types.toml`), as UTF-8. Paths are sorted by
   byte-wise comparison of that UTF-8.
2. For each file in that order: the path's length in bytes as a `u64`
   (little-endian), the path's bytes, the file's length in bytes as a
   `u64` (little-endian), then the file's exact bytes, as in the
   [hashing rule](manifest.md#hashing-rule).

The length prefixes make the sequence unambiguous. The hash changes
whenever a file is added, removed, renamed or edited.

### Phrase lookups

How phrases are found in address text (`addrs_dict::find_phrases`). The text
is tokenized, and each token is normalized on its own
(`addrs_core::normalize_tokens`).

- **Accents.** A phrase is also found without its accents, in plain ASCII and
  in its language's ASCII spelling, all of them left out at once, through the
  keys for its [plain forms](#plain-forms).
- **What is searched.** The lookup file of one language and `all.fst`,
  together, as one dictionary. For several languages, each is searched by
  itself.
- **Which phrase is found.** The longest one that starts at a token, from
  left to right. The search goes on after it, so phrases do not overlap.
- **Where a phrase starts and ends.** Where tokens do. `straße` is not found
  in `Hauptstraße`; phrases inside a token are a separate lookup, below.
- **Whitespace** in the text matches one space.
- **Numbers.** Two number tokens with nothing between them are not one
  number: `12½` is `12` and `1/2`, and does not match `121/2`.
- **Leaving out a period.** A period in the text may be left out if it comes
  right after a word, as a token of its own (`St.`) or as the last character
  of initials (`P.O.`). A word here is a token with a letter in it. So `St.`
  matches both `st` and `st.`.
- **Joining initials.** A token of initials may also be read with none of its
  periods: `N.W.` matches `nw`, and `P.O Box` matches `po box`. Either
  all of the token's periods are left out, or none of those inside it. This
  reading counts only
  when no phrase matches the same tokens without it, in either lookup file.
  So where a dictionary has `c.r.` and `cr`, `C.R.` matches only `c.r.`.
  The longest phrase still comes first: `U.S. Hwy.` matches `us hwy`, not
  `hwy`.
- **Leaving out a space.** After a period in the text, a space in the phrase
  may be missing in the text: `P.O.Box` matches `p.o. box`, and `z.B.`
  matches `z. b.`.
- **Spaces next to a slash** do not count, whether the text or the phrase has
  them: `s/n`, `s / n` and `s/ n` match `s / n`, and `L / Raya` matches
  `l/raya`. What was found never ends with such a space: in `C/ Ocho`, the
  phrase `c /` is `C/`. A slash here is a token of its own, not the one in the
  fraction of `12 1/2`.
- **Single letters joined by slashes** (`s/n`, `c/o`, `d/b/a`), with nothing
  but one slash between each two, are found all together or not at all, like
  initials: no phrase starts or ends between them. So Spanish `c/o` is not
  `c/` (calle) and an `o`. This does not apply when a period follows the last
  letter, which is an initial then: `C/J. Costa` matches `c /`. `s/n.` is still
  found whole, as the longest phrase. A letter here is a token whose match form
  is one character, and not a Hangul syllable. A digit is not a letter: `1/F`
  matches `/ f`.
- **A period right after the last word** belongs to what was found, whether
  or not the phrase has one. Replacing `St.` or `P.O.` leaves no period
  behind.

A result has the range of tokens, the range of the stored string, and the
readings of every key the text matches. An entry with several of these keys is
one reading, with the flags of all. The result is ambiguous when its readings
have more than one canonical form, by match form. That includes two entries
that differ only in the period (`p.o` and `p.o.`), which the
[ambiguity checks](#ambiguity) do not compare.

**Limits.** At most 8 ways to read the periods and slashes are followed at a
time, in each lookup file, and the one closest to the text is always among them. The
converted dictionaries need 4. A period or space that is in the text but not
in the phrase matches only as above, and one that is in the phrase but not in
the text never does, except for a space after a period or next to a slash:
`PO Box` does not match `p.o. box`, and neither `N W` nor `N. W.` matches `nw`.
Such spellings need a variant.

Single letters joined by slashes that no phrase has as a whole give nothing,
although each may mean something: `N/W` is neither "north" and "west" nor
"northwest", and `C/A Coruña` is not a "calle". `C/ A Coruña` is.

### Phrases inside a token

How prefixes, suffixes, elisions and the number sign are found inside a token
(`addrs_dict::find_inside`), with the same lookup files and match form as
phrase lookups. One token is searched at a time. A caller searches only
tokens that no phrase covers: a phrase that is the whole token is the better
match.

- **Which tokens.** Tokens of letters, with or without digits, for all four
  kinds; numbers only for the number sign (`#5` is a number token). A token
  with a period inside it (initials) is not searched.
- **What is found where.**

  | Kind | Where | Readings |
  | --- | --- | --- |
  | Suffix | At the end | `concatenated_suffixes_separable`, `concatenated_suffixes_inseparable` |
  | Prefix | At the start | `concatenated_prefixes_separable` |
  | Elision | At the start | `elisions` |
  | Number sign | At the start, the key `#` | Every reading of `#` |

  A key counts only if it has a reading of its kind, and a result has only
  those readings.
- **Which one.** The longest suffix, except one that may be literal (below),
  which counts only if no other suffix fits: `Postwg.` is `post` and `wg.`, not
  `po` and `stwg.`. Then the longest prefix, elision or number sign that ends
  where the suffix starts or before. With an inseparable suffix, that includes
  the whole token before it: `Oberdorf` has `ober` and `dorf`.
- **The rest** is what a prefix or a suffix leaves of the token, the other
  part included. Letters are counted, not characters. A part is **short**
  when it has fewer letters than the canonical form of each of its readings
  (`str.` and `str` for `straße`, `g.` for `gata`); a period does not make it
  short.

  | Part | The rest needs |
  | --- | --- |
  | Prefix or suffix of one letter that is short (`g.`) | 3 letters |
  | Any other prefix or suffix (`str.`, `gasse`) | 2 letters |
  | Elision | A letter or a digit |
  | Number sign | Anything |

  So `Storg.` is `stor` and `g.`, `Austr.` is `au` and `str.`, and `Mgr.` and
  `Åvej` are not split.
- **May be literal.** A prefix or suffix of one letter, and a short one whose
  rest has two letters, may also be meant as the token is written: `Weth.`
  (`h.` for "hof"), `Distr.` (`str.`). The result says so.
- **A period** right after the token belongs to the suffix, which is looked up
  both with and without it: `Hauptstr.` has `str.`.
- **Accents** may be left out, through the keys for [plain forms](#plain-forms):
  `Storvagen` has `vägen`.
- **Inside a character.** A part never starts or ends inside a character that
  the match form writes as several: `ß` is `ss` there, and `Fuß` has no suffix
  `s`.

A result has the token, with the period after it if the suffix has it, the
stored range and readings of the prefix and of the suffix, and the stored
range of the rest between them, if there is one.

Known limits: a rest of one letter is too short, so `Åvej` is not `å` and `vej`
(about 10,500 Danish addresses), and neither is `Mgr.` `m` and `gr.` (about
6,800 Dutch ones). A word that ends like a suffix is split
too (`Bischof`).

### Abbreviations of elisions

An elision is only written before a vowel. So a variant of an entry whose canonical
form is also an entry of the language's `elisions` is read as that form only before a
word of two letters or more that starts with a vowel or a `j`, with nothing but a
period, an apostrophe and spaces (no line break) between them: Italian `S. Antonio` is
also "Sant'Antonio", and `S. Giovanni` is not. The lookups give the reading
everywhere. Whoever uses it checks what follows, as `addrs-expand` does.

A variant without an apostrophe (`s` for `sant'`, in `personal_titles`) is written
apart from the next word: `S. Antonio`, never `sAntonio`. One with an apostrophe (`s'`,
in `elisions`) is joined to it, as the elision is. The Parquet export has the row `s` /
`sant'` without either condition, so a query that puts abbreviations into addresses
has to add both.

### Letters that stand for a building

Russian addresses write "строение" as `с` and "корпус" as `к`, often joined to the
numbers: `15с2`, `5к1`, `97к1с1`. Whoever uses the lookups checks what is around the
letter, as `addrs-expand` does. The rules hold for Cyrillic and Latin letters (`с`,
`к`, `s`, `k`):

- **`с` before a number.** A variant `с` or `s` of an entry in `building_types` is read
  as that entry only before a number, with nothing but a period and spaces (no line
  break) between them: `15 с 2` is "15 строение 2", and `с. Кошки` is not a "строение".
  Its other readings ("село", "север") do not depend on what follows. `к` has no such
  condition: `корпус А` is written `к. А` too.
- **Joined to the numbers.** In Russian and Ukrainian, one of the four letters between
  two numbers in one token is looked up, and only its readings in `building_types`
  count. The text as typed always stays too. The house number may have a letter of its
  own: `23Ак1` is number 23А, "корпус" 1. In every other language, and with every other
  letter, a single letter between two numbers is part of a code and is not looked up.

The Parquet export has the row `с` / `строение` without the condition, so a query that
puts abbreviations into addresses has to add it.

### Codes of Swiss cantons

`de/toponyms` has the two-letter codes of the Swiss cantons (`SG`, `ZH`, `FR`) as
variants, and `FL` for Liechtenstein. People write them after the name of a town in
Switzerland or Liechtenstein: `Wil SG`, `Mauren FL`. Elsewhere they mean something else
(`Siemens AG`, `Fr. Müller`), so each is `also_literal`. The lookups give the reading
everywhere, and `addrs-expand` uses it everywhere, with the text as typed.

The standard forms are not only cantons. `Freiburg` is also a city in Germany, and `Bern`,
`Zürich` and `Luzern` are cities too. A code may take the place of the name only in an
address in Switzerland (`FL`: in Liechtenstein), after the town, where the name means the
canton: `Romont (Freiburg)` can become `Romont FR`, but `79098 Freiburg` must not become
`79098 FR`, and `8001 Zürich` not `8001 ZH`.

The Parquet export has the row `fr` / `freiburg` without this condition, so a query that
puts abbreviations into addresses has to add it.

### Parquet export: `dictionaries.zstd.parquet`

One file per build, covering every directory, ZSTD-compressed. One row per
phrase per entry, the canonical form included, with stored phrases as
written (not collapsed by match form). [Plain forms](#plain-forms) are not in
it: no source has them, and `addrs-core` makes them. DuckDB queries and datagen's
abbreviation variations read it.

| Column | Arrow type | Null | Meaning |
| --- | --- | --- | --- |
| `language` | `Utf8` | no | The directory: a language subtag, or `all` |
| `category` | `Utf8` | no | The category |
| `canonical` | `Utf8` | no | The entry's canonical form, stored text |
| `phrase` | `Utf8` | no | The phrase, stored text |
| `is_canonical` | `Boolean` | no | True on the row whose `phrase` is the canonical form |
| `match_form` | `Utf8` | no | The phrase's [match form](#terms) |
| `also_literal` | `Boolean` | no | True when the phrase is in the entry's `also_literal` |
| `ambiguous_with` | `List<Struct<language: Utf8, category: Utf8, canonical: Utf8>>` | no | The entry's `ambiguous_with`, with `language` filled in (the entry's own directory when the file leaves it out). Empty for most entries. The same on every row of the entry |
| `sources` | `List<Utf8>` | no | The file's `meta.sources` |
| `license` | `Utf8` | no | The file's `meta.license` |
| `file` | `Utf8` | no | The file's path from `dictionaries/`, for example `en/street_types.toml` |

The writer's settings are those that
[manifest.md](manifest.md#byte-identical-outputs) fixes for `datagen`'s
stages, except that `created_by` is `addrs-dict`.

Rows are sorted by `file`, then by the entry's position in the file, then
by the phrase's position (canonical form first, then variants in order).
An entry is identified by `language`, `category` and `canonical` (E2).

## Converting libpostal's dictionaries

`cargo xtask convert-libpostal-dicts --libpostal-src <dir>` (#65) reads
`resources/dictionaries` from a libpostal checkout at commit
`25099c506612b34b23b1bfe286ca6321fcf06f35` and writes `dictionaries/`. It
runs once. After that, the TOML files are edited by hand and the converter
is kept only so its coverage test can run. Moving to a newer libpostal
commit would mean converting the whole set again ([L9](#layout-and-fields)). Its output must pass every
[check](#checks).

It refuses a checkout at another commit or with local changes in
`resources/dictionaries`, a taplo other than 0.10.0, and an output folder
that holds anything but a `README.md`: once converted, the files are edited
by hand, and are never replaced.

### Reading

A libpostal file has one entry per non-empty line: phrases separated by
`|`, the first one the canonical form. A line with one phrase is an entry
with no variants. The converter refuses a file whose name is not one of
libpostal's 40 file names, and a line with an empty phrase.

### Lines left out

libpostal is MIT, but some of its lines were taken from sources whose license
MIT cannot replace. `configs/libpostal-exclusions.toml` lists them, and the
converter leaves them out before anything else happens to them. The list is
part of the provenance of every converted file, so adding or removing a line
is a licensing decision.

What it holds at commit 25099c50, by the libpostal commit that added the text:

| Files | Lines | Taken from | Reason |
| --- | --- | --- | --- |
| `all/given_names`, `all/surnames` | all: 12,715 and 49,375 | Wikipedia (CC BY-SA), as libpostal's README says | `share_alike_source` |
| `uk/place_names` (e23951a9), `ru/place_names` (0bcaf816) | 161 and 159 | OpenStreetMap wiki (CC BY-SA 2.0), Nominatim special phrases | `share_alike_source` |
| `ja/place_names`, `ja/street_types` (cc89b768), `de/toponyms` (ecfdbc3e) | 16, 7 and 7 | OpenStreetMap wiki | `share_alike_source` |
| 9 files in `el` (8d33b62d) | 81, and 10 in part | OpenStreetMap wiki, `Name finder/Abbreviations` | `share_alike_source` |
| `chains` in `all` and 17 languages (6ec14f11; `id`: 60cde05c) | all: 629 | Frequent OSM venue names. Not stated for `id` (5 lines), which is left out with the others | `osm_derived` |

- **Lines in part.** The Greek commit also added phrases to 10 lines that were
  there before. Those lines are converted with the phrases they had before it.
- **Name lists.** Only the two lists in `all/` are left out. The per-language
  `given_names` and `surnames` files are abbreviations (`mª` for María).
- **Chains.** Profiles without OSM data hold nothing taken from OSM, and the
  dictionaries go into every profile.
- **What stays.** libpostal's README says that most of its dictionaries
  started from counts of the most common words in OSM street and venue names,
  which were then translated, sorted and extended by hand. Those are kept: the
  words are ordinary vocabulary, not a copy of a list. The license review
  before release has to confirm this (see the
  [plan](../design/plan.md#licensing-and-data-provenance)).
- **Also for the license review.** libpostal's history names other sources, or
  hints at them. These lines are converted, and the review looks at each:
  - `pl/street_types`: 8 lines from the Polish TERYT street register
    (libpostal PR #334, 2ee412c9).
  - `en/street_types`: 34 lines from New York State's address standard (PR #14,
    21cf7245).
  - `hi`, 6 files: 39 lines picked from a "Hindi ngrams list" (PR #617,
    18b29866), probably libpostal's own word counts over OSM names.
  - `en/street_types`: lines from a contributor's own database, not named (PR
    #324, fd2b864b and c0b77010).
  - `en`, 5 files: lines from a contributor's own scripts for Australian
    addresses (PR #28, 5f3747e1).
  - `el`: the lines from before 8d33b62d. That commit adds "more fleshed out"
    lists after a "recent" update of the wiki page, so the earlier ones may
    have drawn on the same page. The history does not say.

The format:

```toml
format = 1
libpostal_commit = "25099c506612b34b23b1bfe286ca6321fcf06f35"

[[exclusion]]
upstream = "resources/dictionaries/el/street_types.txt"
reason = "share_alike_source"
source = "OpenStreetMap wiki, https://…"
commit = "8d33b62da26f714aa974dc4268d331a2f83fe380"
lines = ["5-10", "12"]
sha256 = "…64 lowercase hexadecimal characters…"

[[exclusion.trimmed]]
line = 3
keep = ["λεωφόρος"]
```

| Field | Meaning |
| --- | --- |
| `format` | `1` |
| `libpostal_commit` | The commit the line numbers belong to. The converter refuses any other |
| `upstream` | The file's path from the libpostal repository root. At most one `[[exclusion]]` per file |
| `reason` | `share_alike_source` or `osm_derived` (see [drop reasons](#summary-dictionarieslibpostal-conversiontoml)) |
| `source` | Where the text came from, as far as libpostal says |
| `commit` | The libpostal commit that added it |
| `whole_file` | `true` when no line of the file is converted. Then `lines` and `trimmed` are left out |
| `lines` | The lines left out: numbers from 1, or ranges with both ends included |
| `sha256` | SHA-256 of the lines this item names, whole or in part, in file order, each followed by LF. The converter refuses lines that do not match |
| `[[exclusion.trimmed]]` | A `line` of which only the phrases in `keep` are converted, in the line's order |

The list gives numbers instead of the text because the repository must not
hold the share-alike text itself. The hash makes sure that the numbers still
name the lines that were reviewed.

### Text fixes

Applied to every phrase that is not [left out](#lines-left-out), in this
order: remove leading and trailing
whitespace, replace runs of whitespace with one space, remove U+200B ZERO
WIDTH SPACE (it is never part of a spelling, and [T4](#text) rejects
it), apply NFC, lowercase, apply NFC again. Each phrase the fixes
change is listed in the summary with its old and new text. Survey of
commit 25099c50, for scale: 9 phrases with stray spaces, 2 not in NFC,
5 with capitals (in `be`, `bg` and `ru`,
one of them in `ru/ambiguous_expansions.txt`),
and 2 stray U+200B in `da/near.txt`, both in one phrase before
the word `mig`.

### Mapping

- Each `<lang>/<category>.txt` becomes `<lang>/<category>.toml`, with
  `sources = ["libpostal"]`, `license = "MIT"`, the commit and the upstream
  files. Entries keep libpostal's line order; variants keep their order
  within the line.
- **Repeated canonical forms.** Lines in one file whose canonical forms
  share a match form are merged into one entry: the first line's position
  and canonical form, then every later line's phrases appended in order.
  Each merge is listed in the summary. (At commit 25099c50 there are 23
  such lines, and all of them repeat the canonical
  form exactly.)
- **Repeated phrases.** After merging, a phrase identical as stored to an
  earlier phrase of the same entry is dropped (reason
  `repeated_phrase`).
- **`ambiguous_expansions.txt`.** Each phrase in a directory's file is
  matched by match form against the phrases of every entry in the same
  directory, in any category. Every phrase it matches is added to that
  entry's `also_literal`, written as the entry's own phrase, and that
  entry's file lists `ambiguous_expansions.txt` in `upstream_files`. A phrase that
  matches no entry is dropped (reason `no_entry`); it would mark nothing.
  At commit 25099c50: 555 phrases in 43 files. One is left out with the
  Greek lines, 532 matched, and 22 matched nothing (`all`: `ck`; `en`:
  `b h k m p q t v y z`; `fr`: `pe`; `id`: `l`, `pu`, `r r`; `ja`:
  `中 大 小 銀 高`; `nb` and `sv`: `k`). `ck` and the Japanese ones marked
  phrases of lines that are left out.
- **`ambiguous_with`.** The converter adds the references that
  [A1 and A2](#ambiguity) require, sorted by language, category and
  canonical form. Survey at commit 25099c50, under that scope: 550 phrase
  match forms are ambiguous and 1,011 entries get `ambiguous_with`. None
  involves an `all/` entry, now that the chains are left out. By comparison,
  libpostal's own `ambiguous_expansions` marks only 132 of these.

A file with no lines left has no output: at commit 25099c50, `uk` and `ja`
`place_names`, and five of the Greek files. In all, the conversion writes 763
files with 9,142 entries and 20,599 phrases.

### Summary: `dictionaries/libpostal-conversion.toml`

Committed with the converted files. It records what was read, what was
written and what was dropped, so the coverage test is an exact count and
runs in CI without a libpostal checkout.

```toml
libpostal_commit = "25099c506612b34b23b1bfe286ca6321fcf06f35"

[[file]]
upstream = "resources/dictionaries/en/street_types.txt"
output = "en/street_types.toml"
output_sha256 = "…64 lowercase hexadecimal characters…"
lines_read = 301
phrases_read = 1412
lines_dropped = 0
lines_merged = 1
entries_written = 300
phrases_written = 1408

[[file.dropped]]
reason = "repeated_phrase"
count = 4

[[file.merged]]
canonical = "avenue"
lines = 2

[[file.changed]]
from = " cll"
to = "cll"
```

(The numbers above are made up.)

| Field | Meaning |
| --- | --- |
| `libpostal_commit` | The commit converted |
| `[[file]]` | One per libpostal file read, sorted by `upstream` |
| `upstream` | The file's path from the libpostal repository root |
| `output` | The TOML file written. Left out for a file that produced no file of its own: `ambiguous_expansions.txt`, which feeds `also_literal`, and a file whose lines are all left out |
| `output_sha256` | SHA-256 of the output file as the conversion wrote it, taplo-formatted, as in the [hashing rule](manifest.md#hashing-rule). Present exactly when `output` is |
| `lines_read`, `phrases_read` | Non-empty lines and phrases read |
| `lines_dropped` | Lines [left out](#lines-left-out) as a whole. A line of which some phrases are kept does not count |
| `lines_merged` | Lines merged into an earlier entry of the same file |
| `entries_written`, `phrases_written` | Entries and phrases (canonical forms plus variants) written for this file. For a file with no `output`, `entries_written` is 0; for `ambiguous_expansions.txt`, `phrases_written` is the number of its phrases that matched an entry |
| `[[file.dropped]]` | One per reason with a count above zero: `reason` and `count` |
| `[[file.merged]]` | One per merged entry: its `canonical` form, and `lines`, the number of libpostal lines it was made from (2 or more) |
| `[[file.changed]]` | One per phrase the text fixes changed: `from` and `to` |

Drop reasons, all counted in phrases:

| Reason | Meaning |
| --- | --- |
| `share_alike_source` | [Left out](#lines-left-out): taken from a source under a share-alike license |
| `osm_derived` | [Left out](#lines-left-out): a list made from OSM data |
| `repeated_phrase` | A phrase identical, after the text fixes, to an earlier phrase of the same entry |
| `no_entry` | An `ambiguous_expansions` phrase that matches no phrase in its directory |

The coverage test checks, for every `[[file]]`:

- **C1.** `phrases_read` = `phrases_written` + the sum of its `dropped`
  counts, so every phrase read is either written or dropped for a stated
  reason.
- **C2.** For every file but `ambiguous_expansions.txt`: `lines_read` =
  `entries_written` + `lines_merged` + `lines_dropped`, and the `lines` of
  its `merged` items add up to
  `lines_merged` plus the number of `merged` items.
- **C3.** Every `output` exists. For a file with an `output` whose
  committed bytes still have the
  SHA-256 `output_sha256`: the file's entries and phrases, counted now,
  equal `entries_written` and `phrases_written`.
- **C4.** For a file with an `output` whose committed bytes no longer have
  that SHA-256: the file has been edited by hand and now holds our
  changes, so its `meta.sources` must include `addrs`
  (`["libpostal", "addrs"]`, still `MIT`). C1 and C2 still apply; C3 does
  not. The test's output lists every such edited file.
- **C5.** Every `.toml` file under `dictionaries/` whose `meta.sources`
  includes `libpostal` is the `output` of exactly one `[[file]]`.
- **C6.** `lines_dropped` is the number of lines the
  [exclusion list](#lines-left-out) names for the file, or `lines_read` where
  it names the whole file, and is dropped for the reason given there. Every
  file the list names is in the summary.

With a libpostal checkout (locally, not in CI), a second test converts it
again in memory:
`ADDRS_LIBPOSTAL_SRC=<dir> cargo nextest run -p xtask --run-ignored only`.
The result must agree with the whole summary, and with the entries of every
converted file that has not been edited.

Why a hash: comparing the committed files with the summary's counts would
fail at the first hand edit, and editing the summary to follow would make
it stop recording what the conversion did. The hash tells an untouched
file, whose counts must still agree, from an edited one, which must say so
in its sources. The summary is never edited after the conversion.
