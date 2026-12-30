# Numbers written as words

The rules for reading numbers in address text: `Twenty-Third St` as `23rd st`,
`Dritte Straße` as `3 strasse`. This is the format of the files, the checks they
must pass, how numbers are read with them, and how libpostal's rules are
converted. English, German, French, Spanish, Portuguese, Italian and Dutch have rules;
the other languages are #209. [Roman numerals](#roman-numerals) are read in nearly every
language, by rules in the code.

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
| `kind` | string | yes | `cardinal` (`three`) or `ordinal` (`third`). An ordinal is the last word of its number, unless it has `right`: then a smaller ordinal can follow (`décimo primeiro`) |
| `value` | integer | yes | 0 to 10^15 |
| `words` | array of strings | yes | Every way to write it: spellings, inflected forms (`dritte`, `dritter`) and forms without accents (`fünf`, `funf`, `fuenf`). One can have several words itself, with single spaces: `dix sept`, `quatre vingt` |
| `left` | string | no | What a number before it does: `add`, `multiply` or `digit`. See [Reading](#reading) |
| `left_words` | array of strings | with `left = "add"` | The words of which one stands between the two: `und` in `dreiundzwanzig` |
| `right` | string | no | Only `add`: a smaller number can follow and is added |
| `right_words` | array of strings | no | Words that can stand before that smaller number: `and` in `one hundred and one`, `e` in `vinte e cinco`. Only with `right`, and only for cardinals |
| `right_below` | integer | no | What the smaller number has to be less than, if that is not the largest power of ten in the value: 20 for `soixante`, since `soixante-quinze` is 75. Only with `right` |
| `never_last` | boolean | no | `true` for a word that only counts if more of the number follows: German `ein`, which is also an article. Only for cardinals |

### `[[ordinal_ending]]`

The endings of ordinals in digits: `23rd`, `3te`. Optional. An ordinal here is a
token of digits and then letters, where the letters are an ending of an item whose
conditions all hold.

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `write` | string | no | An ending that is read, and also written when words become digits: `twenty-third` gives `23rd`. The first item that has one and whose condition holds is used. Without any, only the digits are written: `dritte` gives `3` |
| `read` | array of strings | no | Endings that are only read |
| `number_ends_with` | array of strings | no | The condition: the digits end with one of these. Without it, every number meets it |
| `except` | array of strings | no | The digits must not end with any of these: `11` for `st` |
| `before_words` | array of strings | no | The ending counts only if the next word is one of these: `étage` in `2e étage` |
| `before_any_word` | boolean | no | `true`: it counts only if a word follows, whichever it is |
| `after` | array of strings | no | It counts only after one of these: `start`, the start of the text or of a part of it, or `number`, a house number (`123 12e Avenue`) |
| `then` | string | no | What may follow the next word: `nothing`, or `no_number` |

Each item has `write`, `read` or both. A wrong ending (`3th`) is no ordinal.

The last four are for endings that can also be the letter of a house: `12e` is the 12th
in `123 12e Avenue`, and a house in `Dorpsstraat 12e`. They only decide whether an ending
in digits is **read**. `write` ignores them: `Cinquième Rue Rouleau` gives `5e rue
rouleau`, although the `5e` in `5e Rue Rouleau` is not read.

- **At most three digits.** An ending with one of these conditions counts only for a number
  with up to three digits, in every language: `1012DE` is a Dutch postcode.
- **A part** starts at the start of the text and after a comma, a semicolon, a bracket or
  a line break, and ends before the next one.
- **The next word** is divided from the ending by spaces, with or without a period
  (`5a. Avenida`). It is compared by match form, so its abbreviations have to be listed
  too. A test looks them up in the dictionaries.
- **`number`** is a token that starts with a digit (`123`, `13a`), right before the
  ordinal and with only spaces between them. `49b-49e` is a range.
- **`then = "nothing"`:** after the next word the part ends, or has only directions of the
  dictionary: `12e Rue Nord`, but not `12E rue de Paris`.
- **`then = "no_number"`:** no number comes right after the next word. In `12A planta 3`,
  the 3 is the floor and `12A` the house.

**`º` and `ª`** in `write` or `read` are only themselves: `3º` always counts, and `3o` only
if there is an item for `o`. For a language with an item for `º`, a `°` right after the
digits is read as it, and so is a `º` or `ª` with a period between (`3.º`).

In every language, letters and digits after a `º`, `ª` or `°` that follows digits are
apart from it, as if a space had been typed: `3ºB`, `3º2ª`. Nowhere else: `Mª` and `Nº5`
stay as they are.

## Checks

`build.rs` fails on any of these, except W5, which is a test because it needs the
match form:

- **W1.** The layout is as above. Every file has only the fields of this spec, with
  the types given, and no array is empty. `meta.language` is the file's name.
- **W2.** `meta` follows the rules L6 and L7 of the
  [dictionary checks](dictionaries.md#layout-and-fields), with the
  `upstream_files` given here.
- **W3.** Every word and ending is in NFC, in lowercase, and has only letters. `º` and `ª`
  are letters. Only `words` can have spaces.
- **W4.** A rule fits its kind: `left = "multiply"` only with a `value` that is a
  power of ten from 100 up; `left = "add"` only with 20, 30 … 90; `left = "digit"`
  only for a cardinal 0, without `right` and `never_last`; `right` only for
  cardinals from 20 up and ordinals from 10 up; `right_words` only for cardinals with
  `right`; `right_below` only with `right`, and from 2 to the `value`; `never_last` only
  for cardinals.
- **W5.** Two words with the same match form are in the same rule. A word is not
  also one that stands between numbers.
- **W6.** The conditions of an ending fit together: not both `before_words` and
  `before_any_word`; `after` only with one of the two; `then` only with `before_words`.

## Reading

Words are compared by [match form](dictionaries.md#terms), so capitals do not
matter.

- **What is searched.** Whole tokens. A token can hold several words
  (`dreiundzwanzigste`, `twentythird`) if it consists of nothing else:
  `Siebenbürgen` has no number. In a token, the longest word is taken first.
- **A word of several words** (`quatre vingt`) is searched before its parts, the longest
  first. Its words are divided as tokens are, so `quatre-vingt` is the same.
- **Between tokens** there is one hyphen or whitespace without a line break, and
  nothing else. `Twenty, Third St` is two numbers.
- **The longest number** is taken, from left to right.
- **A number in digits never joins a word.** `20 Third St` is not `23rd`.

A number starts with any word, and grows by these rules:

- **A smaller number after a word with `right = "add"`** is added, if it is below
  the largest power of ten in that word's value, or below `right_below`: 1 to 9 after
  `twenty`, 1 to 99 after `hundred`, 1 to 19 after `soixante`. After an ordinal, it has to
  be an ordinal. One of `right_words` may come before it. `one hundred and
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

## Roman numerals

`Via XX Settembre` is `via 20 settembre`. These rules are not in the files: they are in
`crates/addrs-expand/src/numbers/roman.rs`, for every language except Chinese (`Xi Lu`), and
also if no language is given.

A numeral is a whole token of the letters I, V and X, in any capitals, in full width or as
one character (`Ⅻ`), that is written as usual: `IIII` is none. Its value is 1 to 39. The
letters L, C, D and M are never read: `di`, `cl`, `mc` and `dix` are words or
abbreviations.

- **Two letters or more** are read wherever they are, except as below.
- **A single I, V or X** is read only in French, Spanish, Portuguese, Italian and Catalan,
  and only if both of these hold:
  - A **name** is right before it, with only spaces between them: a word of two letters or
    more that is not in the dictionaries, or is there as a given name, a surname or a
    person. So not after `Rua` or `Quadra`, a number, a numeral or an initial.
  - After it comes the end of its [part](#ordinal_ending), a number, or a word of the
    categories `number`, `house_numbers` and `no_number` (`Carlos V s/n`). Not a word
    (`Francisco I Madero`), and not a period, which makes it an initial.
- **Italian months:** a single I, V or X right before the full name of a month is read
  whatever is before it: `Via I Maggio`.
- **French `Ier`** after a name is 1, whatever follows it: `Place Albert Ier`. One hyphen
  can stand for the space: `François-Ier`. No other ending is read: `vie` is a word.
- **`°` and `º`** right after a numeral belong to it: `Umberto I°` is `umberto 1`.

Not read:

- Two letters after a number of four digits and a space, in Dutch or in the Netherlands:
  `1077 XX` is a postcode.
- `VI` alone in its part, or in brackets: a province in Spain and in Italy
  (`Vitoria-Gasteiz, VI, 01005`).
- Letters with periods between them: `V.I. Lenina`, `12 X.V. Road`.
- Letters that touch digits, also in the reading that has them apart: `12II`, `100IV`,
  `1077XX`.

In expansion, a numeral becomes the bare number, so `Umberto I`, `Umberto Primo` and
`Umberto 1` meet. The numeral as written is always a choice, before the number, and so
are the readings of a phrase with the same letters (`V` is also "via"). A longer phrase
of the dictionaries wins over a numeral in it.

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
- **`stopwords`** become the `right_words` of every cardinal with `right` from 100 up. In
  Spanish, French and Portuguese it is from 20 up: `vinte e cinco`.
- **`radix`** becomes `right_below`.
- **Words** lose their soft hyphens, and other hyphens become spaces.
- **`ordinal_indicators`** become `[[ordinal_ending]]` items: one for each suffix,
  with the numbers it follows, and as `except` the longer ones that do not have it.
  Those of all genders and categories are put together, and the first suffix of a number
  is its `write`, the others are `read`. The period before a suffix (`.º`) goes. An ending
  without a letter (`.`) is left out: periods are dropped as punctuation.
- **Left out**, because they only matter for writing numbers in words: `gender`,
  `category`, `multiply_gte`, `exact_multiple_only`, `right_separator`,
  `default_separator` and the `left_separator` of other rules. `whole_words_only` must
  be `true`: numbers are always read that way here. A `radix` without `right` is left out
  too.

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
| `[[file.dropped]]` | `reason` and `count`: `repeated_word` (a name that its rule already has), `no_letters` (an ending without a letter) or `repeated_ending` (one that its number already has) |
| `[[file.left_out]]` | `field` and `count`: each field left out, and how often |

The coverage test checks for every `[[file]]`:

- **D1.** `names_read` = `words_written` + the `repeated_word` count, and
  `endings_read` = `endings_written` + the `no_letters` and `repeated_ending` counts.
- **D2.** The `output` exists. If it still has the SHA-256 `output_sha256`, it has
  `rules_written` rules and `words_written` words. If not, it was edited, and its
  `meta.sources` must include `addrs`.
- **D3.** Every file whose `sources` include `libpostal` is the `output` of exactly
  one `[[file]]`, and has the summary's commit.

With a libpostal checkout, a second test converts it again in memory and compares
the result with the summary
(`ADDRS_LIBPOSTAL_SRC=<dir> cargo nextest run -p xtask --run-ignored only`).
