# dictionaries

TOML dictionaries used by normalization, expansion and the parser: abbreviations,
street types, directionals, unit and level words, and similar lists, per
language. `addrs-dict` checks them and compiles them to FSTs.

After editing a file, format it and run the checks:

```sh
taplo fmt        # taplo 0.10.0, the version CI uses
cargo nextest run -p addrs-dict --features build
```

Without `--features build`, the second command skips the dictionary checks and
still passes.

Don't list a phrase again without its accents or in plain ASCII: the build adds
those forms (`direccion` for `dirección`). Only forms of one or two letters need
a variant of their own. If a new accented phrase can't get one of its forms, a
test in `crates/addrs-dict/tests/plain_forms.rs` says so: write the form as a
variant, or add it to the exceptions there.

If a phrase of several words ends in a street type and its canonical form is
spelled otherwise (`high road` for `highroad`), add it to `also_literal`, so that
it matches `High Rd`. A test in `crates/addrs-expand/tests/dictionaries.rs` says so.

In `uk` and `bg`, a Latin phrase needs both spellings that transliteration gives
(`vulytsya` and `vulytsia`), as two entries with the same abbreviations. So does one
in `el` (`plateía` and `platia`). The same file has a test for that too.

In `uk`, add every short form to `also_literal`, in Cyrillic and in Latin letters. Many
addresses in Ukraine are in Russian. If one has a letter that Ukrainian lacks (`этаж`), its
Latin form is made with other rules, which write the full form unlike the Latin entry
(`torgoviy tsentr`, not `torhovyy tsentr`). Only the short form as typed still matches.

In `hi`, `mr` and `ne`, the standard form is in Latin letters, and one entry holds the
Devanagari phrases, both of those spellings and the abbreviations (`road` with `rd`,
`rod` and `रोड`). A word that labels a number or an area has the English form if people
nearly always type the English word in Latin letters (`district` for `जिला`).

When such an entry gets a Latin spelling that transliteration also gives for another
Devanagari spelling of the word, add that spelling too: `gali` in the entry `galli` needs
`गली`, or `गली` and `Gali` no longer match. Compare the matches before and after with the
local language alone as well as with English, which keeps the text as typed and so hides
such losses.

In `ja`, every kana and kanji is a token of its own, so a phrase is also found inside a
longer word. Count what follows a new short form before adding it: `インター` is mostly
`インターナショナル` or `インターパーク`. Write the Latin form of a katakana word as one word,
as transliteration does (`shoppingusenta`), with the one with spaces as a variant. Add
katakana short forms and their Latin forms to `also_literal`, or `サンビル` no longer
matches `sambiru`. One that only lacks the long vowel at the end (`センタ`) does not need it.

Write an abbreviation with periods inside in three forms, without its last period:
`ε.ο`, `ε. ο` and `εο`. Otherwise `Ε.Ο` or `ΕΟ` is not found.

Most files were converted from libpostal once, by
`cargo xtask convert-libpostal-dicts`, and are edited by hand since then. When
you first edit such a file, change its `sources` to `["libpostal", "addrs"]`
(the license stays `MIT`); a test fails otherwise. Never edit
`libpostal-conversion.toml`, the record of the conversion.

To compile them, `cargo xtask build-dicts --out-dir <dir>` writes the lookup
files (`en.fst`) and the Parquet table.

The schema is specified in [`docs/spec/`](../docs/spec/). Each file names the
sources it was built from and their licenses; anything reused from libpostal is
credited in [`NOTICE`](../NOTICE).
