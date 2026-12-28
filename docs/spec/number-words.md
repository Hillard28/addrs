# Numbers written as words

The rules for reading numbers in address text: `Twenty-Third St` as `23rd st`,
`Dritte Straße` as `3 strasse`. This is the format of the files, the checks they
must pass, how numbers are read with them, and how libpostal's rules are
converted. English and German have rules; the other languages are #85.

The rules are data of `addrs-expand`, which uses them in
[expansion](../design/plan.md#normalization-expansion-and-language-detection).
They are not [dictionaries](dictionaries.md): they say how words are put
together, not what a phrase stands for.

## Files

```
crates/addrs-expand/numbers/
  README.md
  libpostal-conversion.toml     the conversion summary (see below)
  <lang>.toml                   one file per language
```

`<lang>` is a language folder of the [dictionaries](dictionaries.md#file-layout).
There are no other files. `build.rs` checks the files and compiles them into the
crate, so a mistake is a build error that names the file, and nothing generated is
committed. The files are formatted by taplo, like the dictionaries.

## Format

```toml
[meta]
language = "en"
sources = ["libpostal", "addrs"]
license = "MIT"
upstream_commit = "25099c506612b34b23b1bfe286ca6321fcf06f35"
upstream_files = ["resources/numex/en.yaml"]

[reading]
joins_pairs = true

[[rule]]
kind = "cardinal"
value = 20
words = ["twenty"]
right = "add"

[[rule]]
kind = "cardinal"
value = 100
words = ["hundred"]
left = "multiply"
right = "add"
right_words = ["and"]

[[rule]]
kind = "ordinal"
value = 3
words = ["third"]

[[ordinal_ending]]
write = "rd"
number_ends_with = ["3"]
except = ["13"]
```

### `[meta]`

`language`, `sources`, `license` and `upstream_commit` are as in a
[dictionary file](dictionaries.md#meta), with the same sources, licenses and
allowed combinations. `upstream_files` is `["resources/numex/<lang>.yaml"]`. The
last two are there exactly when `sources` has `libpostal`.

### `[reading]`

Optional.

| Field | Type | Meaning |
| --- | --- | --- |
| `joins_pairs` | boolean | Whether two numbers next to each other can be one, as in years and house numbers: `seventeen eighty` is 1780. See [Pairs](#pairs). `false` if left out |

### `[[rule]]`

One or more words with the same meaning. At least one per file.

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `kind` | string | yes | `cardinal` (`three`) or `ordinal` (`third`). An ordinal is always the last word of its number |
| `value` | integer | yes | 0 to 10^15 |
| `words` | array of strings | yes | Every way to write it: spellings, inflected forms (`dritte`, `dritter`) and forms without accents (`fünf`, `funf`, `fuenf`) |
| `left` | string | no | What a number before it does: `add`, `multiply` or `digit`. See [Reading](#reading) |
| `left_words` | array of strings | with `left = "add"` | The words of which one stands between the two: `und` in `dreiundzwanzig` |
| `right` | string | no | Only `add`: a smaller number can follow and is added |
| `right_words` | array of strings | no | Words that can stand before that smaller number: `and` in `one hundred and one`. Only with `right` |
| `never_last` | boolean | no | `true` for a word that only counts if more of the number follows: German `ein`, which is also an article. Only for cardinals |

### `[[ordinal_ending]]`

The endings of ordinals in digits: `23rd`, `3te`. Optional. An ordinal here is a
token of digits and then letters, where the letters are an ending of an item whose
condition the number meets.

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `write` | string | no | An ending that is read, and also written when words become digits: `twenty-third` gives `23rd`. The first item that has one and whose condition holds is used. Without any, only the digits are written: `dritte` gives `3` |
| `read` | array of strings | no | Endings that are only read |
| `number_ends_with` | array of strings | no | The condition: the digits end with one of these. Without it, every number meets it |
| `except` | array of strings | no | The digits must not end with any of these: `11` for `st` |

Each item has `write`, `read` or both. A wrong ending (`3th`) is no ordinal.

## Checks

`build.rs` fails on any of these, except W5, which is a test because it needs the
match form:

- **W1.** The layout is as above. Every file has only the fields of this spec, with
  the types given, and no array is empty. `meta.language` is the file's name.
- **W2.** `meta` follows the rules L6 and L7 of the
  [dictionary checks](dictionaries.md#layout-and-fields), with the
  `upstream_files` given here.
- **W3.** Every word and ending is in NFC, in lowercase, and has only letters.
- **W4.** A rule fits its kind: `left = "multiply"` only with a `value` that is a
  power of ten from 100 up; `left = "add"` only with 20, 30 … 90; `left = "digit"`
  only for a cardinal 0, without `right` and `never_last`; `right` only for
  cardinals from 20 up; `never_last` only for cardinals.
- **W5.** Two words with the same match form are in the same rule. A word is not
  also one that stands between numbers.

## Reading

Words are compared by [match form](dictionaries.md#terms), so capitals do not
matter.

- **What is searched.** Whole tokens. A token can hold several words
  (`dreiundzwanzigste`, `twentythird`) if it consists of nothing else:
  `Siebenbürgen` has no number. In a token, the longest word is taken first.
- **Between tokens** there is one hyphen or whitespace without a line break, and
  nothing else. `Twenty, Third St` is two numbers.
- **The longest number** is taken, from left to right.
- **A number in digits never joins a word.** `20 Third St` is not `23rd`.

A number starts with any word, and grows by these rules:

- **A smaller number after a word with `right = "add"`** is added, if it is below
  the largest power of ten in that word's value: 1 to 9 after `twenty`, 1 to 99
  after `hundred`. One of `right_words` may come before it. `one hundred and
  first` is 101st, but in `ten and four` there are two numbers.
- **`left = "multiply"`:** the number before it is multiplied, or 1 if there is
  none. Only the part that is below the word's value: `one thousand two hundred`
  is 1200. The product must be smaller than what stays: `one thousand twenty
  hundred` is 1020 and 100.
- **`left = "add"`:** a number from 1 to 9 before it is added, with one of
  `left_words` between them. The word can also stand by itself.
- **`left = "digit"`:** a zero that is read as a digit, between a number from 1 to
  99 and one from 1 to 9: `nineteen oh one` is 1901. Nowhere else, since `OH` is
  Ohio.

### Pairs

With `joins_pairs`, a cardinal from 1 to 99 and a cardinal from 10 to 99 right after
it are read as one number, `seventeen eighty` as 1780, and also as two. So `One Ten
Mile Rd` (`110`, `1 10`) matches both `110 Mile Rd` and `1 Ten Mile Rd`.

An ordinal never joins the number before it, except as above after a word such as
`hundred`: `One Twenty-First St` is `1 21st street`, not 121st, and `One First
Street` is `1 1st street`.

### In expansion

- **Words become digits, never the other way round.** The words as they were
  written are always a choice too, after the digits.
- **The ending of an ordinal is a loose mark**, as an apostrophe is: `23rd` is
  given as typed in the first combination, and `23` in the loose ones. That is
  where `Twenty-Third St`, `23rd St` and `23 St` meet.
- **A phrase of the dictionaries** that shares a word with a number: the longer one
  counts, and both do if they have the same words.
- **Letters after digits** are apart from them (`12bis` as `12 bis`), unless they
  are an ending of an ordinal in the language of the expansion. They are looked up
  as if the space had been typed. The loose forms of transliterated text have them
  apart too.

## Converting libpostal's rules

`cargo xtask convert-libpostal-numbers --libpostal-src <dir> --languages en,de`
reads `resources/numex/<lang>.yaml` from a checkout at commit
`25099c506612b34b23b1bfe286ca6321fcf06f35` and writes `<lang>.toml`. It runs once
for each language: it refuses one that has a file, because the files are edited by
hand after that. It refuses a checkout at another commit or with local changes in
`resources/numex`, a taplo other than 0.10.0, and any YAML other than the few forms
these files use.

- **Rules** with the same type, value, `left` and `right` become one, with all
  their names as `words`, in the order of the file.
- **`left`** is taken over; `concat_only_if_number` is `digit`. The
  `left_separator` of an `add` becomes `left_words`.
- **`stopwords`** become the `right_words` of every rule with `right` from 100 up.
- **`ordinal_indicators`** become `[[ordinal_ending]]` items: one for each suffix,
  with the numbers it follows, and as `except` the longer ones that have another
  suffix. An ending without a letter (`.`) is left out: periods are dropped as
  punctuation.
- **Left out**, because they only matter for writing numbers in words: `gender`,
  `category`, `multiply_gte`, `exact_multiple_only`, `right_separator`,
  `default_separator` and the `left_separator` of other rules. `whole_words_only` must
  be `true`: numbers are always read that way here. `radix` is refused until #85
  adds it.

### Summary: `libpostal-conversion.toml`

Committed with the files, and never edited after a conversion.

| Field | Meaning |
| --- | --- |
| `libpostal_commit` | The commit converted |
| `[[file]]` | One per libpostal file, sorted by `upstream` |
| `upstream`, `output`, `output_sha256` | The file read, the file written, and its SHA-256 as the conversion wrote it |
| `names_read`, `words_written` | Names of rules read, and words written |
| `rules_written` | Rules written |
| `endings_read`, `endings_written` | Suffixes read, one for each number they are listed under, and how many of these an ending written stands for |
| `[[file.dropped]]` | `reason` and `count`: `repeated_word` (a name that its rule already has) or `no_letters` (an ending without a letter) |
| `[[file.left_out]]` | `field` and `count`: each field left out, and how often |

The coverage test checks for every `[[file]]`:

- **D1.** `names_read` = `words_written` + the `repeated_word` count, and
  `endings_read` = `endings_written` + the `no_letters` count.
- **D2.** The `output` exists. If it still has the SHA-256 `output_sha256`, it has
  `rules_written` rules and `words_written` words. If not, it was edited, and its
  `meta.sources` must include `addrs`.
- **D3.** Every file whose `sources` include `libpostal` is the `output` of exactly
  one `[[file]]`, and has the summary's commit.

With a libpostal checkout, a second test converts it again in memory and compares
the result with the summary
(`ADDRS_LIBPOSTAL_SRC=<dir> cargo nextest run -p xtask --run-ignored only`).
