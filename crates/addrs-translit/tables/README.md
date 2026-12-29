# Transliteration tables

One TOML file per table. `build.rs` compiles them into the crate, so a mistake
is a build error that names the file and the key, and nothing generated is
committed. `src/route.rs` picks the table for a script, by the file's name.

```toml
source = "CLDR 48, Greek-Latin/UNGEGN"
license = "Unicode-3.0"
form = "nfd"

[classes]
vowels = "αεηιουω"

[[rules]]
before = ["start", "vowels"]
letters = { "ε" = "ye" }

[letters]
"ε" = "e"
"ου" = "ou"
```

| Field | Meaning |
| --- | --- |
| `source` | Where the rules come from. Required |
| `license` | The license of the file, as an SPDX expression. Required. A table made from CLDR's rules is `Unicode-3.0`, and starts with the license header that names it |
| `form` | `nfc` or `nfd`: the form the text is put in before it is matched. All keys and classes are in this form. Required |
| `widen_halfwidth_kana` | `true` puts halfwidth kana in full width before the text is put in `form`. See below. Without it they stay as they are |
| `spaced` | `true` puts spaces around what each key becomes. See below. Without it nothing is added |
| `[classes]` | Named sets of characters, for the conditions |
| `[letters]` | Each key, of 1 to 16 characters, and what it becomes, which can be empty |
| `[readings]` | The other way round, for a script with many characters and few readings: `"yī" = "一壹弌"`. Each character is a key of its own. One that is there twice, or also in `[letters]`, is an error |
| `[[rules]]` | Letters that apply only under a condition: `letters` as above, with `before`, `after` or both |

## Conditions

`before` tests the character before the key, and `after` the one after it.
Each is one of these, or a list of them of which one must hold:

- the name of a class: the character is in it
- `start` (in `before`) or `end` (in `after`): the key is at that edge of a
  word. The character next to it is not a letter, a mark or a number, or there
  is none
- either of these with `!` before it: the opposite. `!vowels` also holds where
  there is no character

With `skip_marks = true`, a rule's conditions look past combining marks, at
most 30 of them.

Conditions see the source text, not what it has become, and the whole text,
not only the part in the table's script.

## Matching

From left to right, the longest key wins. If a key has several rules, the first
whose conditions hold applies, in the order of the file, and `[letters]` comes
last. If none holds, the next shorter key is tried. A character that no key
covers stays as it is. If that is a letter, the whole text has no
transliterated form: `transliterate` gives `None` rather than a text that is
only half in Latin. So a table must cover every letter of its script that
addresses use, except for the tables of Cyrillic languages (see below). The
result is put in NFC, so a key can become a combining mark that goes on the
letter before it: `"ー" = "\u0304"`.

Expansion also gives the result without the marks that a table writes between
letters, such as `ʹ` for `ь`. They are listed in `MARKS` in `src/route.rs`. A
table that writes another one needs it added there.

## Spaces

With `spaced = true`, there is a space between what a key becomes and

- before it: a letter, a mark or a number (also what another key becomes), a
  closing bracket or quotation mark, `#`, or one of `, . : ; ! ?` and `、 。`, also
  in full width
- after it: a letter, a number, or an opening bracket or quotation mark

if they touch in the source text. So `建国路88号` is `jiàn guó lù 88 hào`, and
`（朝阳）区` is `（cháo yáng） qū`. Nothing is added next to `-`, `/` and other signs.
This also looks at the text around the part in the table's script: `上海A座` is
`shàng hǎi A zuò`. The table by itself writes these. Chinese addresses get their
pinyin in words, as described under [Han](#han).

## Han

`han.toml` has CLDR's readings in `[readings]`, as
`cargo run --release -p addrs-translit --example han_readings` prints them, and all
of our own in `[letters]`, single characters and words. A character with a reading
of our own is taken out of `[readings]`. A test compares both parts with ICU4X, and
fails if an entry in `[letters]` changes nothing.

`src/pinyin.rs` finds where words start, and the engine writes a space only there:
`běijīng shì`, not `běi jīng shì`. Inside a word, a syllable that starts with a, o
or e has an apostrophe before it (`xī’ān`). A key can be in two words: `单县` is
`shàn xiàn`. So what a key becomes must have one syllable for each character, with
spaces between them. The generic words, such as `市`, `路` and `开发区`, are listed
there too. They have to agree with `dictionaries/zh`, and a test in `addrs-expand`
checks that.

## Hangul

There is no table: `src/hangul.rs` works out each syllable, and what it becomes
depends on the next one and on the word.

## Cyrillic

`cyrillic-<language>.toml` has only the letters of its language, and those that
its texts borrow, such as `І` for a Roman numeral. If a text has any other
Cyrillic letter, `cyrillic.toml` reads the whole text instead, in all its parts:
`улица Ленина 5` in Belarusian is Russian, and half of it with the Belarusian
table would give `ulitsa Lyenina`. So `cyrillic.toml` has to have every letter
that any of the others has. A test checks that.

`cyrillic-<language>-national.toml` has the national system of Ukraine or Bulgaria,
the other spelling of the whole text that `transliterate_both` gives (`Kyyiv` and
`Kyiv`). It reads the same letters as the usual table of the language.
`OTHER_TABLES` in `src/route.rs` pairs the two. Any table can get another one there.

## Greek

`greek.toml` is the UN's system. `greek-everyday.toml` is the other spelling of the
whole text, as people type it: `Peiraias` and `Pireas`. No standard has it. A change
to it needs counts from whole addresses, because every address gets only one such
spelling: `χ` as h would lose more of them than it gains. See the decision log,
"Everyday Greek: one more spelling, chosen by counts".

## Devanagari

`devanagari.toml` reads every vowel, as the standard does. For all languages but
Sanskrit, `src/schwa.rs` first writes a virama where a vowel is silent, so the
table reads `मार्ग्` and gives `mārg`. A change to what is silent belongs there.

`devanagari-everyday.toml` is the other spelling of the whole text, as people type it:
`śimlā` and `shimla`. It reads the same text, so its whole words end in the virama that
`schwa.rs` writes. As for Greek, a change to it needs counts from whole addresses. See
the decision log, "Everyday Devanagari: one more spelling, chosen by counts".

## Halfwidth kana

`ｷﾞ` is two characters, and neither NFC nor NFD makes `ギ` of it. With
`widen_halfwidth_kana = true`, U+FF61 to U+FF9F are first replaced by the same
characters in full width, so `ｷﾞ`, `キﾞ` and `ギ` are all the key `ギ`. The table
has no halfwidth keys or classes then. Nothing else changes: NFKC on the whole
text would also change `12½`.

Keys of their own would not do, because a condition sees one character, and the
one next to it can be the voicing mark: in `ｶﾞｰ` it does not show the vowel.
