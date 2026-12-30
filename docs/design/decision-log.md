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

## 2026-12-30 — Arabic and Hebrew in plain letters: one form where all spellings meet

Context: Arabic and Hebrew are not transliterated (see "ICU4X transliteration and
segmentation: partial go"), so `مستشفى المنورة` and `مستشفي المنوره` shared no variant (#21).
That entry listed the marks, the alefs, `ى` and `ة`. Real addresses differ in more.

Decision: `Normalized::plain_letters` in `addrs-core`, which expansion gives as one more form
of each text, after the others:

- **Every combining mark on an Arabic or Hebrew letter goes**, after canonical decomposition.
  There is no list of marks. This covers vowel points, `أ إ آ` → `ا`, `ؤ` → `و`, `ئ` → `ي`, and
  the Persian `طبقهٔ`, `طبقۀ` and `طبقه`.
- **One letter for several:** `ٱ` → `ا`; `ى` and Persian `ی` → `ي`; Persian `ک` → `ك`; `ة` and
  the Urdu and Kurdish `ہ ھ ە ۀ ۂ ۃ` → `ه`.
- **The tatweel goes** (`قنـا`). Between two numbers it leaves a space: `12ـ14` is not `1214`.
- **Presentation forms** (U+FB1D to U+FDFF, U+FE70 to U+FEFC) become their ordinary letters:
  `ﻻ` is `لا`. Before, only the lookup of dictionary phrases read them.
- **By script, not by language**, so it works without a language too, and Persian is written
  with Arabic letters in it. It is for matching, not for showing.
- **All rules at once.** The text as typed stays, and there are no mixtures. The form is made
  from the plain-ASCII form, so `Café أحمد` and `Cafe احمد` meet. A text that it does not
  change gets no variant.
- **The lone hamza stays** (`ء`). It is a letter, and without it `سيناء` (Sinai) would be
  `سينا` (Sina, as in Ibn Sina).
- **ZWNJ, digits and punctuation stay.** Digits are #142; ZWNJ and the Hebrew gershayim
  are #215.

`accent_free` and `ascii` are unchanged, so the versions of the match form and of the plain forms
are too.

Reason, with addresses of Overture places, 2026-11-18.0. Pairs have the same country, and the
same town and text once every rule that we considered is applied:

| Rules | Pairs that match, of 7,341 |
| --- | ---: |
| Before | 0 |
| libpostal, with its Latin forms | 6,103 |
| The first list: marks, alefs, `ى`, `ة` (simulated) | 6,966 |
| Also `ؤ`, `ئ` and the tatweel (simulated) | 7,185 |
| Also Persian `ی` and `ک` (simulated) | 7,223 |
| All of the above, built | 7,253 |

- **What the pairs can't show.** They were chosen with our own candidate rules, so they say
  how much each rule adds, but not which rules are missing. The choice also ignored ZWNJ,
  presentation forms and the lone hamza, which makes the total larger than the rules
  can reach. No pair is Hebrew or from Pakistan, and only 10 are from Iran or Afghanistan.
- **The 88 that do not match:** 57 need the lone hamza, 22 have a mark that is on no letter
  (`ِش`), 2 have ZWNJ, and 7 differ in punctuation that stays, such as `+`.
- **Read by hand:** of 150 pairs that match, none is clearly wrong. One is open: `شارع البشرى` and
  `شارع البشري` can be two names.
- **Urdu and Kurdish heh** adds few pairs, but 1,090 of 1,464 addresses from Pakistan have one of
  these letters, and Lahore is typed `لاہور`, `لاھور` and `لاهور`.
- **Persian letters:** of 7,654 Iranian addresses in Arabic script, 5,266 have `ی` or `ک`, 1,565 have
  `ي`, `ى` or `ك`, and 121 have both.
- **libpostal** drops marks and hamzas too, but `ى` / `ي` and `ة` / `ه` meet only in its rough Latin
  forms, and not when one address has both differences.

Cost, before and after, for sampled addresses (30,000 ar, 9,386 fa, 1,464 ur, 30,000 he). The
times are for one address on one thread of the desktop, and are no baseline:

| | Variants | Truncated | Time, µs |
| --- | ---: | ---: | ---: |
| ar | 36,113 → 64,952 | 0 → 0 | 41.6 → 49.1 |
| fa | 11,461 → 21,349 | 0 → 0 | 43.7 → 51.6 |
| ur | 1,722 → 3,388 | 0 → 0 | 44.3 → 52.8 |
| he | 38,653 → 39,267 | 0 → 0 | 30.8 → 36.0 |
| ar with en | 54,000 → 95,224 | 11 → 33 | 86.0 → 102.1 |
| fa with en | 15,341 → 28,436 | 1 → 6 | 87.3 → 103.8 |
| ur with en | 3,357 → 6,308 | 2 → 3 | 103.7 → 125.5 |
| he with en | 46,925 → 47,660 | 1 → 2 | 58.3 → 67.9 |

Known limits:

- Words that differ only in these letters meet: `على` ("on") and `علي` ("Ali").
- A mark that is on no letter stays: 245 of 361,501 distinct street texts have one.
- Dictionary phrases are not looked up in plain letters: `جاده` is not found as `جادة`. That is
  #214, since it changes the dictionary spec. Today no entry loses by it, because each has
  one spelling, and that one has the same plain letters.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection) (Unicode
normalization row); `addrs-core`, `addrs-expand`, `fuzz/`; #90, #142, #214, #215.

## 2026-12-30 — Roman numerals: two letters everywhere, one letter only after a name

Context: `Via XX Settembre` and `Via 20 Settembre` shared no variant (#207). Open was when a
single letter is a number: `V` is also "via", `I` is "and" in Catalan and Polish, and both
are letters of streets.

Decision: the rules are in the [spec](../spec/number-words.md#roman-numerals). In short:

- **Two letters or more** of I, V and X, up to 39, in every language except Chinese.
- **A single letter** only in French, Spanish, Portuguese, Italian and Catalan, after a name,
  and before the end of its part, a number or a word such as `nº` and `s/n`. `Rua I` stays
  as it is.
- **Italian months** make a single letter a number after a street type too: `Via I Maggio`.
- **French `Ier`** after a name is 1. **`°` and `º`** after a numeral belong to it.
- **Not read:** two letters after four digits in Dutch, `VI` alone in its part, letters with
  periods between them, and letters that touch digits.
- **The numeral becomes the bare number**, and stays as written before it.
- **Two numbers with a hyphen between them never become one** if one of them was a numeral or
  a word: `2-VI` is `2-6` and `2 6`. Before, `5-Three Mile` also gave `53 mile`. The form
  with a space is needed for `Avenida Vinte e Um-599`, where 599 is the house.
- **Serbian** waits for #209, though `Kralja Petra I` has 5,837 addresses and `Kralja Petra
  Prvog` 9,658: it has no number words yet, and "i" is "and" there.
- **No exception for lettered highways** in the United States (`County Road II`).

Reason, with counts of Overture's official addresses and places, 2026-11-18.0:

- **Longer numerals** are in about 870,000 addresses, nearly all of them popes, kings and
  dates. 869,000 of these are in capitals.
- **I, V and X only:** by libpostal's rule for three letters and more, `dix` (9,248
  addresses) would be 509 and `div` (1,225) 504. Numerals from 40 up are rare: `XL` has 158.
- **Single letters:** libpostal reads `100 V St NW` as `100 5 St NW`, which is another
  street. After a name, though, `Umberto I` is also `Umberto Primo`: 31,929 of the 36,217
  Italian addresses that end like it have a street of the same name with a word. In Brazil
  it is 57,663 of 109,965, in Spain 14,918 of 40,538.
- **After a street type** a letter can be one of a series (`Rua H`, `Rua I`).
- **Months** are only read in full: of `I`, `V` or `X` before a short one, all that places
  have is `Z.I. Sett.` and `Z.I. Ag.`, industrial areas. `I Maggio` has 7,087 addresses.
- **`Ier`** has 5,050 addresses in Belgium, 209 in France and 161 in Canada, where it is
  `François-Ier`. Other numerals with an ending (`XXème`, `XVe`) have 426 in France,
  too few for an issue. Numerals in Cyrillic letters (`ХХ`, `ІІ`) are too few as well: 60
  places in Ukraine, Bulgaria and Russia.
- **`1077 XX`:** of the 81 longer numerals in 30,000 Dutch places, 73 are postcodes. 890
  postcodes of the Netherlands with such letters have the same variants as before.

Measured, main before and after. **Matches:** places joined with the official address that has
the same postcode (in Italy, the same town), house number and street, with a numeral on
one side only. The numbers are the same with English added.

| | Pairs | Local language |
| --- | ---: | --- |
| Italy | 17,644 | 0 → 14,566 |
| Brazil | 3,257 | 7 → 2,908 |
| Belgium, French | 461 | 0 → 393 |
| France | 444 | 9 → 412 |
| Spain, Spanish | 154 | 1 → 80 |
| Spain, Catalan | 154 | 0 → 14 |
| Mexico | 47 | 0 → 3 |
| Portugal | 2 | 0 → 0 |
| Canada, French | 1 | 0 → 1 |

In those looked at that still do not match, the type of the street differs, or it is a
single letter after a street type (`Rua Dez`, `Rua X`). In Catalan, the word is one that has
no rules yet (`Primero`).

**Lost:** none, of 22,824 pairs with the same numeral on both sides, and none of the 83,079
pairs of [number words](#2026-12-29--number-words-in-five-more-languages-when-12e-is-an-ordinal).

**Wrong matches:** official streets of one town that differ only in how the number is
written, and match now. Those more than 1 km apart without a common postcode can be
different streets.

| | Match now | More than 1 km apart |
| --- | ---: | ---: |
| Brazil | 2,435 | 681 |
| France | 84 | 0 |
| Mexico | 62 | 41 |
| Spain | 33 | 9 |
| Portugal | 24 | 0 |
| Italy | 12 | 4 |
| United States | 6 | 5 |
| Chile | 3 | 1 |

Of the Brazilian ones, 1,011 are streets without a name (`Rua sem denominação III`, `Rua
projetada I`). Of the pairs that differ in digits and words (`Rua 3`, `Rua Três`), 3,177 of
10,394 are as far apart, by the same measure.

**Lettered highways in the United States:** 1,842 addresses are on roads such as `County Road
II` (1,162) and `County Road XX` (679), in Wisconsin, Kansas, Texas and four other states. On
a grid of 0.1°, two places have the road with the matching number (`Rd XX` and `Rd 20` in
Kansas, `County Road XX` and `County Road 20` in California) within 10 km, and six within
30 km.

**Truncated** at 100 variants, of 30,000 places: with English added, Brazil 389 → 402 (1.30 % →
1.34 %), Spain 517 → 527 (1.72 % → 1.76 %), Portugal 374 → 384 (1.25 % → 1.28 %), Italy 84 →
86. Brazil, Spain and Portugal were above the line of 1 % before. The United States 198 → 203, India 91 →
94. No other language by itself has more than 2 new ones.

**Speed** of the `expand` bench, which has no numerals: between −3.2 % and +0.4 %, and
+2.9 % for Japanese (0.7 µs for its address).

Known limits:

- `Via Umberto I` without a house number matches `Via Umberto 1`, which is house 1 of `Via
  Umberto`. Of 22,532 Italian places with such an `I`, 1,524 have no number.
- A single letter with a word right after it is not read: `Edifício I Piso 2`, `Albert I
  laan` (529 places in Belgium, and 5,218 official addresses), `Alfonso X el Sabio`. Places
  with a word there: Spain 10,800, Mexico 4,121, Italy 3,740 (1,721 of them months, which are
  read), Brazil 1,842, Belgium 596, Portugal 254, France 142. In Spain and Mexico, many are
  surnames or "and" (`Pi i Margall`).
- Single letters are not read in English: `Phase II` matches `Phase 2`, but `Phase I` not
  `Phase 1`. After such a word, places have a single letter 2,803 times in India (4,047 longer
  numerals), 709 in the United States (132), 377 in the Philippines (744) and 200 in Great
  Britain (14).
- `Vicenza VI`, without a comma, also gives 6.
- An English reading of a Chinese address reads `Xi Lu` as `11 lu`, beside the text as
  written. 1,131 places in China, Hong Kong and Taiwan have `xi` as a word.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Numbers written as words row); `docs/spec/number-words.md`; `addrs-expand`, `fuzz/`;
#90, #207, #209.

## 2026-12-29 — Number words in five more languages: when `12e` is an ordinal

Context: #85 brings the rules for the other languages of v1.0. Which languages those are
was open, and so were the endings of ordinals with one letter, which house numbers have
too: `12e Rue`, but `Dorpsstraat 12e`.

Decision:

- **Languages:** French, Spanish, Portuguese, Italian and Dutch. The others wait for #209.
  Roman numerals are #207, and endings after a hyphen (`1-я`) #208.
- **An ending of one letter counts only next to certain words**, by the fields
  `before_words`, `before_any_word`, `after` and `then` of the
  [spec](../spec/number-words.md). They only decide whether digits are read as an ordinal,
  not what words become. They never read a number of more than three digits: `1012DE` is a
  Dutch postcode.

  | Ending | Counts |
  | --- | --- |
  | French `er`, `re`, `ère`, `ème`, `ième`, `nd` …; Spanish `er`, `era`, `ro`, `ra`, `do`, `da`, `ta`, `va`, `na` … | always, after the numbers it fits |
  | `º`, `ª`, `°` in Spanish, Portuguese and Italian | always |
  | French `e` before a floor, a regiment and the like | if no number follows (`12E étage 3`) |
  | French `e` before `rue`, `avenue` … | after a house number, or if only a direction follows |
  | Dutch `e`, `de`, `ste` | before any word, at the start of a part or after a house number; before `straat` and `laan` anywhere; before `verdieping` and `etage` if no number follows |
  | Spanish `a` before `avenida`, `privada`, `cerrada` | at the start of a part, or after a house number |
  | Spanish `a` before `calle` | the same, but after a house number only if no number follows |
  | Spanish `a` before a direction (`9a Sur Oriente`) | only at the start of a part |
  | Spanish `a` before `planta`, `sección`, `etapa`; Portuguese `a` before `etapa` | if no number follows |
  | Portuguese `a` before `travessa` | at the start of a part, or after a house number |
  | Portuguese `a` before `avenida` | after a house number, or at the start if only a direction follows |
  | Spanish `o` before `piso`, `nivel`, `sector`, `de` …; Portuguese `o` before `andar`, `piso`, `de` … | anywhere |
  | Italian `a` and `o`; `bis`, `ter`; single `d`, `n`, `r` | never |

- **Short forms with a second meaning** in the dictionaries of the language are not listed
  if that meaning can follow a house number: Spanish `pl` ("planta", also "plaza": `12A Pl.
  España`) and `pi` ("piso", also "polígono industrial"), and Portuguese `pi` (also the state
  of Piauí). Places have 8 `pl` after an `a` in Spain and Mexico, of which the 5 in Mexico are
  streets and not floors, and no `pi` after an `o`. These stay: Spanish `cl` (also "Colima") and `pte` (also "presidente"),
  French `et` (also "and") and `ri` (also "raison individuelle"), Portuguese `pav` (also
  "pavilhão").
- **What follows a `º`, `ª` or `°` after digits is apart from it** in every language:
  `3ºB` is `3º B`, and `3º2ª` is `3º 2ª`.
- **No ending is written** in Spanish, Portuguese and Italian, nor for 1 in French: it
  depends on the gender of the next word. `Primera Avenida` gives `1 avenida`.
- **Articles** (`un`, `une`, `una`, `uma`, `een`) only count with more of a number, as
  German `ein` does. Portuguese `um` and Spanish `uno` count: `Rua Um` is `Rua 1`.
- **libpostal's rules are corrected** where they are wrong (`novantotto` is 91 there,
  `drieënzestig` 60, `billón` 10^9) or lack a word (`zevende`, `quinta`, `veintiuno`,
  `quatorze`, Portuguese `zero`, and Spanish ordinals with their accents).

Reason:

- **The languages.** Addresses of Overture places with a number word, by libpostal's words:

  | Portuguese | Spanish | Italian | French | Dutch | Catalan | Turkish | all others |
  | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
  | 195,984 | 97,943 | 31,046 | 22,006 | 4,776 | 20,288 | 10,071 | under 1,000 each |

  Most of the Catalan words are Spanish too, and 7,117 of the Turkish ones are `altı`, also
  "below". Polish, Russian, Danish and Norwegian have many addresses in Senzing's set
  (627, 521, 303 and 287), but 39 to 260 places with a number word.
- **The endings.** In Italy, 50,034 of 51,487 numbers with an `a` are at the end, as house
  numbers are. In the Netherlands, 16 of 2,268 `e` at the start of a part are on numbers
  from 10 up, but 2,992 of 4,788 of those at the end after a word. In Colombia, 234 of the
  235 `a` before `calle` follow a word (`Avenida 6A Calle 22`). Of the 37 Mexican places
  with a house number before `Na calle`, 27 are `Calle 46 607A Calle 103`, and a number
  follows `calle` in all of these. The French rule reads 9,288 of the 9,413 `e` before a
  street word in Canada, and 29 of 736 in France, where most are houses.
- **Directions after a Spanish `a`:** 260 of the 288 streets in Mexico that are written
  like `9a Sur` are also written `9 Sur` or `Novena Sur` (4,797 of 4,838 places).
- **libpostal** gives `via roma 12` for `Via Roma 12a`, and never the bare number for
  `3ème`.

Measured, main before and after. **Matches:** places joined with the official address that
has the same postcode (in Italy, the same town), house number and street, with the street
written in another way. At most 20,000 for each country.

| | Pairs | Local language | With English | Lost |
| --- | ---: | --- | --- | --- |
| Brazil | 20,000 | 9,064 → 16,922 | 9,065 → 16,935 | 0 |
| Mexico | 20,000 | 4,921 → 5,779 | 4,921 → 5,779 | 0 |
| Canada, French | 19,646 | 5,163 → 6,414 | 13,443 → 14,174 | 20, with English 6 |
| France | 9,752 | 1,757 → 7,635 | 1,859 → 7,638 | 3, with English 0 |
| Italy | 7,295 | 78 → 5,315 | 78 → 5,315 | 0 |
| Spain | 4,240 | 815 → 1,196 | 815 → 1,196 | 0 |
| Portugal | 1,606 | 738 → 888 | 738 → 888 | 0 |
| Belgium | 283 | 64 → 198 | 65 → 198 | 0 |
| Netherlands | 257 | 4 → 85 | 4 → 85 | 0 |

In those looked at that still do not match, something else differs: the type of the
street, an article, or the letter of the house.

**Wrong matches:** the house with a letter against the one without, on the same street,
with the town behind. Before, none matched.

| | Pairs | Match now |
| --- | ---: | ---: |
| Netherlands, `Dorpsstraat 12e Utrecht` | 10,000 | 21 |
| Belgium, the same | 6,897 | 7 |
| Netherlands, with a comma before the number | 10,000 | 9,584 |
| Belgium, the same | 6,897 | 6,882 |
| Canada, `12e` before the street | 1,720 | 3 |
| France `e`; Spain, Italy, Brazil, Portugal and Mexico `a` and `o` | 10,000 at most for each | 0 |

**Dutch postcodes:** 10,000 official addresses with a postcode that ends in `DE` and 10,000
with any, with the town behind, after a comma, after the house number and at the start of
the text. `1012DE` and `1012 DE` match in all of them, as before, with Dutch alone and with
English. With Dutch alone, `1012DE` never matches `1012` or another postcode.

Of the official streets in one postcode that match now, 468 pairs were read by hand. All
are one name with its number written in two ways.

**Truncated** at 100 variants, of 30,000 places: Canada 0.85 % → 0.86 % with English and
French, 0.48 % → 0.48 % with English and 0.02 % → 0.02 % with French alone. None of the five by
itself is above 0.15 %. With English added, Spain (1.71 % → 1.72 %), Brazil (1.27 % → 1.30 %)
and Portugal (1.23 % → 1.25 %) are above the line of 1 %, as they were before.

Known limits:

- `Dorpsstraat, 12e Utrecht`, with a comma before the number and none after it, matches
  house 12. Of 1.3 million Dutch places, 6,982 have a comma there, and all 12 with `e` and
  a word behind are ordinals.
- A Dutch ordinal is not read after a name or a town without a comma: `Café Jan 1e
  Middellandstraat 5`. That is 24 of 216 that follow a word in Dutch places, and 30 of 60
  in Belgium, many of them French.
- A Spanish house number at the start (`23A Avenida de la Industria`) is read as an
  ordinal: about 49 places in Spain and 60 in Puerto Rico. Without it, about 3,000 streets
  in Guatemala, El Salvador and Mexico would be lost.
- `12A planta baja`, `12A Sección Norte` and `12A Etapa II` also match house 12.
- Spanish `9No` is always "ninth": `Calle 9No 9-38` does not match `Calle 9 No 9-38`. That
  is 2 places in Colombia and no official street there. In Mexico, all 3 places with a
  number after `9no` are ordinals (`Callejón 9no. #824`).
- French `5e Rue Rouleau` is read only after a house number (125 of 9,413 in Canada).
- An `e` with a space or a hyphen next to it is not read: `202 3 E Ave`, `9e-Rang`. Those
  are the matches lost in Canada.
- `Calle 1` matches `Calle Primera`, as `Third St` matches `Three St`.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Numbers written as words row); `docs/spec/number-words.md`; `addrs-expand`, `xtask`,
`fuzz/`; #85, #90, #207, #208, #209.

## 2026-12-29 — Our own German toponyms: `a.` is "am", canton codes, and `dl` and `oe` left out

Context: seven of libpostal's 28 lines of German toponyms came from the OpenStreetMap wiki,
so they were [left out](#2026-12-22--libpostal-dictionary-lines-from-the-osm-wiki-and-its-chain-lists-are-not-converted).
What remained is about Austria. `Frankfurt a.M.` gave "frankfurt am", and `Romont FR` only
"romont frau". #185 also asked for `c/o` in English, `dl` in Vietnamese and `oe` in Danish and
Norwegian.

Decision:

- **The entries come from general knowledge, not from the counts.** The list was written
  first. Addresses and names of places in Germany, Austria and Switzerland (Overture
  2026-11-18.0) then only removed from it. The wiki and libpostal's excluded lines were not
  consulted, and libpostal was not run on these words.
- **Exceptions, approved:** `sächs. schw.` ("Sächsische Schweiz"), and `schw.` for "schwäbisch"
  and "schwarzwald", were noticed in the counts. The general `a.` came from the review of the
  plan. Forms without periods (`a main`, `v d h`) were added after the list too.
- **A short form stays** if it is in about 5 texts or more and mostly has that meaning. The
  codes of cantons are judged by addresses only. A name without a short form changes little
  in expansion. It is there for the parser.
- **`a.` is "am"**, only with its period, and kept as typed. German already reads `i.` as "im".
  The common rivers and lakes (`a. main`, `a. chiemsee`) are entries as well, so that they have
  one reading, and match without the period.
- **Only with the period**, and kept as typed: `hess.`, `thür.`, `hann.`, `bayer.`, `bayr.`, `obb.`,
  `holst.`, `sächs.`, `schw.`, `schwäb.`, `pr.`, `nieders.`. Without it, most are surnames or
  companies.
- **Several readings:** `hess.` is "hessen" and "hessisch", `thür.` "thüringen" and "thüringer",
  `schw.` "schwäbisch" (`Schw. Gmünd`) and "schwarzwald" (`Lahr/Schw.`), `bayer.` and `sächs.` have
  one for each ending. `schw.` is not "schweiz": it has that meaning only after `Sächs.`.
- **The codes of the cantons are in, `AG` too**, all kept as typed. About 22,000 of 415,000 Swiss
  addresses end with one. Where they may be written is in the
  [spec](../spec/dictionaries.md#codes-of-swiss-cantons), for #92.
- **`burgenland` replaces `burgenländ`**, which is no word.
- **English `c/o` is "care of"**, in `post_office` as Italian "presso", and kept as typed, because
  `C O Smith` matched before.
- **`dl` and `oe` are not added.** 1 of 25 Vietnamese addresses with `DL` has it for "đại lộ". Most
  are roads (`DL 14`) or tourism ("du lịch"). `Oe` is in no Danish or Norwegian address, and in 8
  names, never as "øst". `København Ø` gives `koebenhavn oe` without it.

Left out, of the candidates:

| | Reason |
| --- | --- |
| Codes of German states (`by`, `he`, `sh`), `bw` | Rare in addresses, and mostly something else |
| `hh` | In addresses mostly "Hinterhaus" (#205) |
| `mv`, `lsa`, `sbg`, `vbg`, `ktn`, `ibk`, `muc` | Mostly clubs and companies, or unclear |
| `a. r.` | On the Rhine, the Rigi or the Rübenberge |
| `a. s.`, `a. h.`, `a. l.`, `i. b.`, `i. m.`, `i. s.`, `i. t.`, `i. v.`, `i. w.` | Several meanings, or rare |
| `a. d. b.` | Mostly a road: `a. d. B 95` |
| `ai` | Italian: `Via ai Monti` |
| `bs`, `hbg`, `hmb`, `kln`, `sbr` | Too rare, or mostly companies |
| `allg.`, `sachs`, `schwab`, `märk` | "Allgemein", and surnames |

Real pairs: places with the same street address and postcode, whose town is written in two
ways.

| Country | Pairs | Before | After |
| --- | ---: | ---: | ---: |
| Germany | 13,392 | 1,352 | 1,485 |
| Austria | 6,313 | 2,334 | 2,342 |
| Switzerland and Liechtenstein | 4,528 | 517 | 570 |
| Together | 24,233 | 4,203 | 4,397 |

196 pairs are gained (1,614 places), 44 of them through the codes of cantons. 2 are lost:
`Neustadt-an-der-Weinstrasse`, with hyphens, against `Neustadt an der Weinstrasse` and
`Neustadt an der Weinstraße`.

Other pairs that share a variant. The first three rows are addresses with one of our short
forms, up to 300 for each. **They were typed another way by a program:**

| | Pairs | Before | After | Lost |
| --- | ---: | ---: | ---: | ---: |
| Against plain ASCII | 11,050 | 11,050 | 11,050 | 0 |
| Against capitals | 11,050 | 11,050 | 11,050 | 0 |
| Against no periods | 11,050 | 10,969 | 10,991 | 0 |
| English `c/o` against "care of" | 2,504 | 0 | 2,504 | 0 |
| English `c/o` against `c o` | 2,504 | 2,500 | 2,500 | 0 |

Truncated at 100 variants, of 30,000 names with their address in each country:

| | Before | After | Mean variants |
| --- | ---: | ---: | --- |
| Germany | 19 | 20 | 6.15 → 6.19 |
| Austria | 9 | 9 | 4.85 → 4.93 |
| Switzerland | 3 | 7 | 5.09 → 6.03 |

**The cost of `AG`:** in names it is nearly always a company. Without it, the Swiss sample has
162,086 variants instead of 180,777, and 6 truncated texts instead of 7. `Siemens AG` gives
"siemens aargau" before "siemens ag". It was accepted, since no match is lost and 6 pairs are
gained.

Time, on one core of the desktop, medians of three runs, main and branch in turns: the Swiss
sample takes 12 % longer (1.77 to 1.99 s), the German one 1 % (2.16 to 2.18 s).

Known limits:

- `a.` is read as "am" everywhere, also after a house number: `Hauptstr. 5 a. Berlin`. The
  text as typed stays.
- A canton code is read in every address, not only after a Swiss town.

Affects: `dictionaries/de`, `dictionaries/en`, `docs/spec/dictionaries.md`, `addrs-expand` and
`addrs-dict` (tests); #90, #92, #185, #205.

## 2026-12-29 — Our own Japanese entries: `通`, `ビル`, and "building" as the Latin form

Context: libpostal's Japanese place names, and seven of its street types, came from the
OpenStreetMap wiki, so they were [left out](#2026-12-22--libpostal-dictionary-lines-from-the-osm-wiki-and-its-chain-lists-are-not-converted).
`四条通` and `四条通り` shared no variant, and neither did `芝ビル` and `芝ビルディング` (#184).

Decision:

- **The entries come from general knowledge, not from the counts.** The list was written
  first. Addresses and names of places in Japan (Overture 2026-11-18.0) then only removed
  from it. A word without a short form stays if it is in about 5 addresses or 100 names.
  The wiki and libpostal's excluded lines were not consulted, and libpostal was not run on
  these words.
- **Two exceptions, approved:** `building`, and `条` with `jō` and `jo`, were not on the list
  written before the counts. The Latin forms that transliteration gives for katakana words
  on the list (`birujingu`, `komisen`) were added later too.
- **"Building" is the Latin standard form** of `ビルディング`, for `bldg`, `biru`, `birudingu`
  and `birujingu`. In Latin letters people write the English word: `building` is in 2,128
  addresses, `bldg` in 2,047, `biru` in 59 and `birudingu` in none. It is the rule for
  [Hindi, Marathi and Nepali](#2026-12-29--entries-for-hindi-marathi-and-nepali-when-a-word-gets-its-english-form).
  Both words are in `building_types`, as in the other languages.
- **`ビル` is kept as typed too.** Every kana is a token of its own, so `ビル` in `サンビル` is
  replaced, but `biru` in `sambiru` is not. Without the text as typed, 4,382 of 19,999 kana
  texts lost the match with their own Latin form. The same goes for `ビルヂング`,
  `アヴェニュー`, `ショッピングセンタ` and `コミセン`.
- **`通` is kept as typed too**, since it is also in `流通` and `交通`. So are `ic`, `sc`, `sa`, `pa`
  and `ss`, which are also in names of buildings and companies.
- **`dori` is an entry of its own**, not a variant of `tōri`: otherwise `Meiji-dori` no longer
  matches `Meijidori`.
- **`条`, `jō` and `jo` are only recognized**, as `丁目` in `qualifiers`. `jō` and `jo` are two
  entries, so that neither is written as the other. 60,834 texts with one of the three
  expand as before.
- **`高速道路` is `kōsokudōro`,** and `都市高速道路` `toshi kōsokudōro`. The converted entries had
  `kōzoku`, which is no reading of `高速`. The old spellings stay as variants.
- **Latin standard forms have no accents**, as in [Greek](#2026-12-28--our-own-greek-entries-six-forms-for-αγ-one-single-letter).
  A katakana word is one word in Latin letters (`shoppingusenta`), as transliteration
  writes it.

Left out:

| | Reason |
| --- | --- |
| `インター` "インターチェンジ" | Also found inside longer words: 303 of 442 times in addresses, mostly `インターパーク` and `インターナショナル` |
| `コンビニ` | The same (`コンビニエンス`), and in 3 addresses |
| `GS` "ガソリンスタンド" | Mostly buildings (`GSハイム`) and a company |
| `GC` "ゴルフクラブ", `YH` "ユースホステル" | In addresses nearly always buildings (`GCビル`, `YHビル`) |
| `CC`, `HC`, `JC`, `JA`, `CVS` | Mostly companies, brands or buildings, or too rare |
| `スーパー` as a short form | Mostly part of a name (`スーパー三和`, `スーパー銭湯`). It is an entry by itself |
| `高速` | Also `高速鉄道` and `高速バス` |
| `寺`, `城`, `橋`, `川`, `山`, `島`, `坂`, `路`, `辻` | Mostly in names of towns |
| `市道`, `町道`, `村道`, `都道`, `道道`, `新道`, `横町` | Mostly parts of other words (`鎌ケ谷市道野辺`), or names of towns |

Pairs that share a variant in `expand`:

| | Pairs | Before | After | Lost |
| --- | ---: | ---: | ---: | ---: |
| Addresses written both ways in the data | 196 | 0 | 196 | 0 |
| Short against full form | 5,032 | 32 | 4,996 | 0 |
| Kana text against its Latin form | 19,999 | 19,979 | 19,977 | 2 |
| The same, another sample | 19,995 | 19,977 | 19,977 | 0 |
| Latin text, hyphens against joined or spaced | 11,830 | 11,811 | 11,788 | 23 |

Of the 196, 182 are `通` / `通り`, 10 `ビル` / `ビルディング` or `ビルヂング`, 2 `センタ` / `センター`,
one `SC` and one `bldg`. They were found with the same rules as the entries, so 0 to 196 is
expected: it shows that people write one address both ways, not how many are left. The
second row was made from our own entries, by writing the full form in the place of the
short one. The 23 are all `bldg` joined to a name (`hase-bldg` / `hasebldg`), made up for the
comparison.

Truncated at 100 variants, of 120,000 addresses: none with `ja`, and 4 with `ja` and `en`, as
before. The mean number of variants goes from 2.05 to 2.16, and from 2.09 to 2.26.

Time, medians on a desktop that was busy with other work, main and branch in turns: these
120,000 texts take 11 % longer with `ja` (2.44 to 2.71 s on one core) and 6 % with `ja` and
`en` (4.18 to 4.44 s). The `ja` line of the bench is the same within noise (24.9 and 25.4 µs).

Known limits:

- `ビル` is replaced in longer words too (`ビルド`, `ビルマ`): 433 of 103,116 times in addresses. The
  text as typed stays.
- `サン ビル` and `San Bldg` do not match: the Latin form of a kana text has `birudingu` and `biru`,
  not "building". `サン ビルディング` and `San Biru` do not either.
- A kanji numeral before `条` is not read: `北一条西5丁目` and `北1条西5丁目`.
- Kyoto's directions: `上ル` and `上る`, `東入ル` and `東入` (#202).

Affects: `dictionaries/ja`, `dictionaries/README.md`, `addrs-expand` and `addrs-dict` (tests);
#90, #143, #184, #202.

## 2026-12-29 — Russian and Ukrainian buildings and settlements: `15с2`, `с` alone, and what was left out

Context: `ул. Ленина 5 стр. 1` and `улица Ленина 5 строение 1` shared no variant. The
converted entries had only `корпус` with `к` as a building, and lacked `село` and
`республика`. Ukrainian `км` was "кімната", a room (#199).

Decision:

- **`15с2` is read as "15 строение 2", and `5к1` as "5 корпус 1"**, only in Russian and
  Ukrainian, only for `с`, `к`, `s` and `k`, and only as a building. The house number may
  have a letter of its own: `23Ак1`. The text as typed always stays. The rules are in the
  [spec](../spec/dictionaries.md#letters-that-stand-for-a-building).
- **`с` alone is "село", "север" and the text as typed, and "строение" only before a
  number.** It was that in all 60 addresses looked at: 30 like `15с2` and 30 like `15 с 2`.
- **`п` alone is "посёлок"**, kept as typed, since it is often an initial.
- **`км` is "кілометр" in Ukrainian and "километр" in Russian**, and "кімната" is `кім`.
- **The words come from general knowledge**, written down before they were counted. The
  counts then only removed from them. **One exception:** `влд` "владение" was noticed in
  the data. It is in 1,045 addresses.
- **Kept as typed too**, because of another common meaning: Russian `с`, `п`, `м-н`
  (shops), `с.п` and `а.о` (initials) and `м.о` ("муниципальное образование", "Московская
  область"), and Latin `str` (street) and `vlad`. In Ukrainian, every short form, as for
  the [place names](#2026-12-29--our-own-russian-and-ukrainian-place-names-short-forms-and-why-the-ukrainian-ones-stay-as-typed-too).
- **`г.п` has two readings**, "городской посёлок" and "городское поселение".
- **Latin `poselok` is the standard form**, not libpostal's `posolok`, which stays as a
  variant. Transliteration gives `poselok`, so `pos.` did not match `посёлок`.

Reason: `15с2` is in 1,278 addresses of places in Russia and `5к1` in 5,706 (Overture
2026-11-18.0). Of 1,299 buildings written as `15с2`, 280 are also written with `стр.` or
"строение", and of 5,570 written as `5к1`, 579 are also written with `корп.` or "корпус".

Left out:

| | Reason |
| --- | --- |
| `ао` | Mostly companies: about 2 of 36 texts are an "автономный округ". `а.о` is one in 12 of 19 addresses |
| `сп` without periods | "Сельское поселение" in most of its 22 addresses, but in 56 names mostly a company, a clinic or initials |
| `мо`, `го` | `мо` is mostly "Московская область"; `го` is rare |
| `вн.тер.г.` | In 314 addresses, but the full form is in none of 30,000 |
| `х` | Mostly initials |
| `ст` alone | Several meanings, as for the place names |
| `кр`, `гор`, `крп`, `секц`, `нп`, `рзд`, `м/р`, `м-он` | Rare, or another meaning |
| Ukrainian `с-ще`, `стр`, `зд`, `арк`, `нп` | Rare |
| Latin `th` for `тг` | Also the ending of an English ordinal |

Pairs that share a variant in `expand`. The real pairs are two addresses in the data with
the same street, number and building. **The others were made from our own entries**, by
writing the full form in place of the short one, so they show that the entries work
together, not how often people abbreviate:

| | Pairs | Before | After | Lost |
| --- | ---: | ---: | ---: | ---: |
| Real: `15с2` against `стр.` | 594 | 0 | 166 | 0 |
| Real: `15 с 2` against `стр.` | 107 | 0 | 22 | 0 |
| Real: `5к1` against `корп.` | 982 | 0 | 262 | 0 |
| Real: `5 к 1` against `корп.` | 1,112 | 6 | 188 | 0 |
| Russian `с`, not before a number, against `село` | 400 | 0 | 381 | 0 |
| Russian `с` before a number, against `строение` | 320 | 0 | 319 | 0 |
| Russian `п` against `посёлок` | 422 | 0 | 380 | 0 |
| Russian, other short forms | 9,182 | 1,081 | 9,175 | 0 |
| Ukrainian `с` against `село` | 400 | 0 | 390 | 0 |
| Ukrainian, other short forms | 1,127 | 13 | 1,127 | 0 |

Most real pairs that still miss differ elsewhere (a district, a floor, `улица` left out).
Texts as typed against their own transliteration lose nothing either: 31,632 in Russia and
21,866 in Ukraine, with `uk` alone and with `uk` and `ru`.

Truncated at 100 variants, of 30,000 names with their address in each country:

| | Before | Without `с` | Without `п` | Final | Mean variants |
| --- | ---: | ---: | ---: | ---: | --- |
| Russia, `ru` | 35 | 36 | 41 | 47 | 6.83 → 7.08 |
| Ukraine, `uk` alone | 0 | 1 | 4 | 4 | 6.18 → 6.30 |
| Ukraine, `uk` and `ru` | 3 | 8 | 9 | 10 | 9.40 → 9.54 |

Known limits:

- `13с. 1` and `44к 5`, joined only to the number before, are not read.
- `ул. С. Перовской` also gives "улица село перовской". It is one more variant, and the text
  as typed stays.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection) (Expansion row);
[dictionaries.md](../spec/dictionaries.md#letters-that-stand-for-a-building);
`dictionaries/ru`, `dictionaries/uk`, `addrs-expand`; #90, #92, #183, #199.

## 2026-12-29 — Our own Russian and Ukrainian place names: short forms, and why the Ukrainian ones stay as typed too

Context: libpostal's place names for the two languages came from the OpenStreetMap wiki, so
they were [left out](#2026-12-22--libpostal-dictionary-lines-from-the-osm-wiki-and-its-chain-lists-are-not-converted).
`ТЦ Мега` and `Торговый центр Мега` shared no variant, and neither did `ЖК` and `жилой
комплекс`, or `ж/д вокзал` and `железнодорожный вокзал` (#183).

Decision:

- **The entries come from general knowledge, not from the counts.** The list was written
  first. Names and addresses of places in Russia and Ukraine (Overture 2026-11-18.0) then
  only removed from it. The wiki and libpostal's excluded lines were not consulted, and
  libpostal was not run on these words, since its output would show those lines. `ст м` and
  `ст метро` were added after the list, as `ст. м` and `ст. метро` without the period.
- **A short form stays** if it is in about 5 texts or more and mostly has that meaning. A
  word without a short form (`парк`, `рынок`) stays if it is in about 5 addresses or 100
  names. Such words change nothing in expansion. They are there for the parser, as in Greek.
- **All Ukrainian short forms are kept as typed too**, in Cyrillic and in both Latin
  spellings. In Ukraine many addresses are in Russian. A letter that Ukrainian lacks
  (`этаж`) makes the generic table read the whole text, and it writes the Ukrainian full
  form as `torgoviy tsentr`. The Latin entries have `torhovyy tsentr` and `torhovyi tsentr`,
  so `ТЦ …, 2 этаж` lost its match with `TTs …, 2 etazh`. As typed, both give `tts`.
- **Russian short forms are kept as typed only if they have another common meaning:** `тк`
  and `мфк` (companies), `дц` (children's centres), `мц` (furniture centres), `маг`, `сто`
  ("hundred"), `дс`, `дол` and `оз` (names), `свх`, and Latin `bc`.
- **Two readings:** `дк` is "дом культуры" and "дворец культуры", `дс` "детский сад" and
  "дворец спорта", Ukrainian `м-н` "магазин" and "мікрорайон".

Left out, of the candidates:

| | Reason |
| --- | --- |
| `ст` alone | A stanitsa, a building ("строение"), an allotment or a station, about equally often; in Ukrainian names mostly "ступенів" |
| `м`, `р`, `ц` | Mostly initials, or unclear |
| `ск`, Russian `гк` | Mostly companies |
| Ukrainian `гк`, `ок`, `оц`, `бк`, `пк`, `б/в` | Several meanings, or mostly another one (`бк` a boxing club, `пк` a computer) |
| `сан`, `гост`, `адм` | Mostly `Сан Сити`, the standard, and "адмирал" |
| `сш`, `гпк` | Unclear |
| Russian `ур` | Mostly the Udmurt Republic |
| Russian `м-н` | Mostly "микрорайон", which is not a place name (#199) |
| `з-д`, `ф-ка`, `б-ка`, `т/ц` | Too rare |

Pairs that share a variant in `expand`. In real texts with a short form, the full form was put
in its place. **The pairs were made from our own entries**, so they show that the entries work
together and fit under the limit, not how often people abbreviate:

| | Pairs | Before | After | Lost |
| --- | ---: | ---: | ---: | ---: |
| Russian, short against full form | 8,573 | 119 | 8,538 | 0 |
| Russian, short against Latin full form | 8,573 | 119 | 8,472 | 0 |
| Russian, Latin short against full form | 8,573 | 119 | 8,472 | 0 |
| Ukrainian, short against full form | 4,041 | 40 | 4,025 | 0 |
| Ukrainian, short against Latin full form | 4,041 | 40 | 4,025 | 0 |
| Ukrainian, the same, national spelling | 4,041 | 39 | 4,022 | 0 |
| Ukrainian, Latin short against full form | 4,041 | 40 | 3,792 | 0 |
| Ukrainian, the same, national spelling | 4,041 | 39 | 3,789 | 0 |

Texts as typed against their own transliteration, which shows what the entries lose. The first
sample has many short forms, up to 400 texts for each, and 20,000 random texts. The second is
the random texts alone. "Not kept" is the first version, without the Ukrainian short forms as
typed:

| | Texts | Before | Not kept | Lost | Final | Lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Russia, `ru` | 28,140 | 27,836 | 27,836 | 0 | 27,836 | 0 |
| Ukraine, `uk` alone | 24,041 | 23,955 | 23,826 | 187 | 24,022 | 2 |
| the same, national spelling | 24,041 | 23,947 | 23,819 | 186 | 24,015 | 1 |
| Ukraine, `uk` and `ru` | 24,041 | 24,031 | 24,034 | 5 | 24,038 | 1 |
| the same, national spelling | 24,041 | 24,023 | 24,027 | 4 | 24,031 | 0 |
| Ukraine, random, `uk` alone | 20,000 | 19,979 | 19,953 | 33 | 19,987 | 0 |
| the same, national spelling | 20,000 | 19,973 | 19,947 | 33 | 19,981 | 0 |
| Ukraine, random, `uk` and `ru` | 20,000 | 19,998 | 19,997 | 1 | 19,998 | 0 |
| the same, national spelling | 20,000 | 19,992 | 19,991 | 1 | 19,992 | 0 |

Keeping only the forms of up to four letters was tried too: 14 lost with `uk` alone instead
of 2, with the same truncation.

Truncated at 100 variants, of 30,000 names with their address in each country:

| | Before | After | Mean variants |
| --- | ---: | ---: | --- |
| Russia, `ru` | 43 | 43 | 6.81 → 6.89 |
| Ukraine, `uk` alone | 1 | 2 | 6.04 → 6.24 |
| Ukraine, `uk` and `ru` | 4 | 6 | 9.18 → 9.49 |

Known limits:

- **Russian text read as Ukrainian** still loses a match when it also has a number joined to a
  letter: `ТЦ Экватор, 248Е, 2 этаж`. Only the first combination has `248Е` joined, and that
  one has the full form. In the others `Е` stands alone and becomes `ye`. The other lost text is
  a long one with two short forms, which has more than 100 variants now.
- In such a text, a Ukrainian short form does not match its full form in Latin letters.
- **Declined full forms** (`в торговом центре`) are not found.

Affects: `dictionaries/ru`, `dictionaries/uk`, `addrs-expand` (tests); #90, #183, #199.

## 2026-12-29 — libpostal's expand tests: the pass rule and three verdicts

Context: #87 ports the checks of libpostal's `test/test_expand.c`. The plan says that
each disagreement is logged and judged by hand, but not when a case passes, or what
the log looks like. 15 of the 89 checks are about ordinary expansion, and 74 about
root expansion, which comes in v1.1.

Decision:

- **Pass rule.** A case passes if its expected text is among our variants, exactly
  and in any place, and the limit left none out. Other variants, ours or libpostal's,
  do not matter.
- **Cases.** The 15 checks; the 68 other inputs of the root checks, with full
  expansions of our own; and 40 addresses of our own in two spellings each, which must
  both give the expected text. They are in `testdata/expand/`, and each file says where
  its texts come from. The suite also checks how many cases each file has.
- **Log.** `testdata/expand/disagreements.toml` has the texts that we do not give, all
  variants of both sides, a verdict and the reason. The verdicts:
  - `ours`: we are right, or differ on purpose.
  - `libpostal`: libpostal is right, and an issue is to change ours.
  - `pending`: not judged as a difference. An issue brings the text.
- **The log can't go out of date.** The suite fails if a missing text has no entry, if
  a text in an entry is given now, even if others of that entry are still missing, and
  if our variants in an entry are not those of today.
- **The Phase 1 gate.** A `pending` entry holds up #90 only if its issue blocks #90.
  So the three entries for #85 do, and the one for #197 does not.
- **Judged as `ours`:** libpostal with all its options off gives the text as typed,
  and we have no such options. `1L` is not "1 left" and `1G` not "1 ground", because a
  single letter right after a number is looked up only if it is N, E, S or W ([Text
  forms in
  expansion](#2026-12-25--text-forms-in-expansion-as-typed-once-then-only-loose-marks)).

Reason: libpostal's checks ask for one text and nothing else, so a stricter rule would
test what libpostal never promised. Comparing whole sets was rejected: the two differ on
purpose in much that is no mistake, such as mixtures of typed and loose marks. Without
the check of our own variants, a verdict could be about an output that is long gone.

Affects: [plan.md](plan.md#relationship-to-libpostal) (Behavioral target row);
`addrs-expand` (tests), `testdata/expand`, `NOTICE`; #85, #87, #90, #128, #197.

## 2026-12-29 — Japanese block numbers: words as typed once, then hyphens

Context: `港区芝5丁目7番1号` and `港区芝5-7-1` are both everyday ways to write one address, and
shared no variant (#143). Nor do they in libpostal, which gives `港区 芝 5丁目 7番 1号` for the
first. It also reads the numerals in names: `8 王 子市` for `八王子市`.

Decision:

- **The words are a loose mark**, as the [ending of an
  ordinal](#2026-12-28--numbers-written-as-words-everything-meets-in-the-bare-number) is. The
  first combination has `5丁目7番1号`, all others `5-7-1`. That is at most one more form of a
  text, and no more combinations.
- **Between two numbers** `丁目`, `番`, `番地`, `番地の` and `番の` are a hyphen, and so is `の`, `ノ`
  or `之` between digits (`33の1`). A hyphen or spaces after `丁目` belong to it. After `番` and
  `番地`, a space only does if the next number has `号`: otherwise it mostly divides
  (`43番地 101`).
- **`丁` between two numbers is read as `丁目`.** Sakai writes `3丁7-21` officially.
- **At the end, `番`, `番地` and `号` are gone,** and leave a space: `7番1号芝ビル` gives `7-1 芝ビル`.
  `丁目` and `丁` stay there, because `5丁目` is a district. `号` only counts after another number of the
  block, and `番` at the end only if no kanji or kana follows.
- **What counts something else stays:** `101号室`, `2号棟`, `国道246号`, `3番館`, `四番町`, `3番丁`,
  `2番出口`, `63街区`, `3階`, `5F`.
- **Rooms stay apart from the block,** after a space: `5丁目7番1号101号室` meets `5-7-1 101号室`.
- **Kanji numerals from 1 to 99** are digits only directly before `丁目` or `番地`, and before `番` and
  `号` once the block has started. They are not number words, and Japanese has no file for them
  (#85): elsewhere they are nearly always in names, such as `麻布十番`, `三田` or `六本木`.
- **`ー` and `ｰ` next to a digit are a hyphen, unless a kana is before them,** in every language
  and before transliteration. It is the rule of the [kana
  table](#2026-12-24--kana-table-every-kana-gets-a-form-six-differences-from-icu4x), now also for
  text with kanji or Latin letters: `銀座5ー7ー1`.
- **Only for Japanese:** the language is `ja`, or the country is Japan and the language is not
  `zh`, `ko` or `yue`. The region of the language tag stands in for a country that is not given.

Reason: in 2,338,765 distinct addresses of places in Japan (Overture 2026-11-18.0), `9丁目9-9`
is written 547,613 times, `9丁目9番9号` 9,409 times and `ー` between digits 28,518 times. Pairs of
addresses that share a variant, before and after:

| Pairs | | Before | After |
| --- | ---: | ---: | ---: |
| Same name, postcode and digits | 4,417 | 254 | 1,173 |
| The same, one with a kanji numeral in its block number | 33 | 0 | 17 |
| Same postcode and digits, one with a kanji numeral, up to three for each | 2,225 | 0 | 766 |

It is the same with `ja` alone and with `en` added, and no pair lost its match. In a sample of
those left, the texts differ in something else, mostly the city or the prefecture, which only one
of them has. Of 120,000 addresses, none is truncated with `ja` alone, before or after, and four
with `en`, as before.

**Wrong joins.** None in 150 changed addresses read by hand, nor in 60 of the 3,238 with `丁`
between digits. All 8,200 places in the data with `番館`, `番町`, `番街`, `番線`, `番出`, `番池`,
`番丁`, `号室`, `号館`, `号棟` or `号線` after a number keep them. Of the 8,904 addresses with a
kanji numeral before `丁目`, 100 were read with the text before it: none has a name that ends in a
numeral.

An address with a block number takes about 22 µs to expand, where it took 15, since it has a form
more. Others take as long as before, within 3 %.

Known limits:

- `5-7-1-101` and `5-7-1 101号室` do not match.
- **`ー` after a kana is always a long vowel.** Of the 1,916 addresses with one before a digit,
  nearly all are words: `センター` 500, `タワー` 189. So `芝さくらー101` does not match `芝さくら-101`.
  Without kanji the two meet in Latin letters, as `sakura 101`.
- `昭和町1丁目1` and `昭和町1番1号` share `1-1`, because people type it for both. That is 59 of 673,573
  distinct forms with a hyphen.
- `桔梗が丘4番町5-44` and `4-5-44`; `北1条西5丁目` and `北1西5`.
- Kanji numerals without a `丁目` before them (`三番九号`) or before `丁` (`三丁7-21`) stay.
- `番` stays if a name follows without a space (`1丁目8番イシカワビル`), because it looks like
  `番館`.
- Spaces next to Japanese text (`芝 5-7-1`, #194) and block numbers in Latin letters
  (`2 Chome-1-5`, #195).

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection) (Expansion row);
refines "Text forms in expansion: as typed once, then only loose marks" and "Kana table: every
kana gets a form"; `addrs-expand` (`blocks`, `clean`, `marks`), `fuzz/`; #85, #194, #195.

## 2026-12-29 — Korean loanwords: their own spelling, with a space

Context: `디지털로` gave `dijiteol-ro` and `월드컵로` `woldeukeop-ro`, but the official names are
`Digital-ro` and `World Cup-ro` (#159). libpostal has no list of loanwords, and writes
these letter by letter too.

Decision: a list of 142 loanwords in `crates/addrs-translit/src/loanwords.rs`, used by the
[rules for Hangul](#2026-12-25--hangul-revised-romanization-with-a-hyphen-before-units).

- **A loanword has a space next to it, and units keep their hyphen:** `gasan digital 1-ro`,
  `world cup buk-ro`, `88 olympic-ro`. The text before one has no unit (`종로타워` is
  `jongno tower`), and the text after it is read as a word of its own.
- **`World Cup`, not `World-Cup`.** A hyphen would match 9 more names of roads (`Worldcup-ro`)
  and lose none, but #93 would then generate `World-cup-ro`, which nobody writes.
- **No second form by sound.** In 129,489 distinct Latin addresses of places in Korea, no
  word of the list is typed by sound, unless both spellings are the same (below).
- **Overlaps.** Loanwords are found inside longer words too, so two can overlap: `에이스타워`
  has `스타` and `타워`. The split with the most syllables in loanwords counts, then the one
  with the fewest loanwords, then the one with the later loanword: `eiseu tower`,
  `campus town`, `star tower`. The leftmost loanword would be wrong in about 320 addresses.
- **Longer words protect the short ones in them:** `스타일` is `style`, and `갤러리아`
  `galleria`. `힐` and `몰` are too short to be in the list.
- **`그린`, `스파크` and `인스타` count only at the start of a word or after another loanword.**
  Elsewhere they are mostly something else: `빛그린` is a Korean name, `테라스파크` a "terrace
  park", and `샤인스타` a "shine star".
- **No companies or universities**, except the road `연세로`, which is `yonsei-ro`: typed 82
  times, and `yeonse-ro` never. No list can decide `삼성`: roads are officially both
  `Samsung-ro` and `Samseong-ro`. Brands are in the list only if they
  end like a unit (`유니클로`) or protect a shorter word (`스타벅스`).

**Where the words come from.** General knowledge: 108 words were written before any new count,
20 longer ones after the first counts, and 76 more before the matches were read. By then,
one syllable on each side of the short words had been seen. 15 were left out because the
others give them anyway (`테크노밸리`), and `힐` and `몰`. Counts then only removed words:
40 that are in fewer than 5 texts, and four longer ones that were mostly
wrong: `이스포츠` (`어린이스포츠` is "children's sports"), `카페인` ("Cafe in"), `카페트`
(`카페트리`, "Cafe Tree") and `스타킹` (`스타킹크랩`, "Star King Crab"). `유니버시티`, `머스타드` and
`피스타치오` were asked for by name, and stay with fewer than 5. Approved exceptions, noticed
in counts:

- `차이나타운` and `오션`, in the results of this change.
- `이니스프리`, `모닝글로리`, `야키토리`, `스시로`, `돈부리`, `코인워시` and `투다리`, in the counts of #20.

**Names of roads** (Overture 2026-11-18.0, 76,830 distinct pairs):

| | Before | After | Gained | Lost |
| --- | ---: | ---: | ---: | ---: |
| Same letters | 74,322 | 74,842 | 554 | 34 |
| Spaces and hyphens the same too | 73,672 | 74,136 | 496 | 32 |
| Share a variant in `expand` | 74,188 | 74,668 | 514 | 34 |

The 34 lost ones have an official name by sound: 17 with `밸리` (`Asanbaelli-ro`), 6 with
`터미널` (`Teomineol-gil`), 3 with `벤처` (`Sihwabencheo-ro`), and one each with `아카데미`, `타워`,
`센터`, `타운`, `힐링`, `하이테크`, `랜드` and `파크`. For `밸리`, `터미널` and `벤처`, other roads have the
English word. People type it: `valley` 17 times, `terminal` 57 and `venture` 5, and none of
them by sound.

**Wrong matches.** 300 matches were picked at random and read by hand, half from the Hangul
addresses (27,460 of 305,050 have a loanword) and half from the names of businesses (54,022
of 378,382). This was done twice, because the first round changed the list.

| | Addresses | Names of businesses |
| --- | ---: | ---: |
| First round, wrong of 150 | 1 | 1 |
| Final list, wrong of 150 | 0 | 4 |
| Overlaps that still read wrongly | 15 | 24 |

`카이스트` was taken out after the second round, as the name of a university.

The five in the names are `아파트먼트` ("apartment"), `구스타프` ("Gustav"), `도스타코스` ("Dos Tacos"),
and two in doubt, `하버디안` and `빌라트`. The one in the addresses is `카페인그린` ("Cafe in Green").
Of the overlaps, 20 are the brand `하우스토리`, which no split gives. The others include
`쥬비스타워`, `뷰비스타운` and `아트윈`.

**Typed in Latin addresses**, in English / by sound, as whole words:

| Word | Typed | Word | Typed | Word | Typed |
| --- | ---: | --- | ---: | --- | ---: |
| `월드컵` world cup | 252 / 0 | `오피스` office | 17 / 0 | `테크놀러지` technology | 4 / 0 |
| `올림픽` olympic | 193 / 0 | `킨텍스` kintex | 17 / 0 | `테크놀로지` technology | 4 / 0 |
| `빌딩` building | 192 / 0 | `빌라쥬` village | 15 / 0 | `트윈` twin | 4 / 0 |
| `타워` tower | 181 / 0 | `빌리지` village | 15 / 0 | `갤러리` gallery | 3 / 0 |
| `디지털` digital | 145 / 0 | `스포츠` sports | 15 / 0 | `랜드` land | 3 / 0 |
| `시티` city | 130 / 0 | `차이나타운` chinatown | 12 / 0 | `레이크` lake | 3 / 0 |
| `센터` center | 88 / 0 | `아파트` apartment | 11 / 0 | `메트로` metro | 3 / 0 |
| `엑스포` expo | 71 / 0 | `사이언스` science | 10 / 0 | `빌라` villa | 3 / 0 |
| `파크` park | 63 / 0 | `글로벌` global | 9 / 0 | `오피스텔` officetel | 3 / 0 |
| `갤러리아` galleria | 62 / 0 | `비즈니스` business | 9 / 0 | `패션` fashion | 3 / 0 |
| `터미널` terminal | 57 / 0 | `하우스` house | 8 / 0 | `다운타운` downtown | 2 / 0 |
| `유니버시티` university | 56 / 0 | `그린` green | 7 / 0 | `디자인` design | 2 / 0 |
| `타운` town | 56 / 0 | `캐슬` castle | 7 / 0 | `로데오` rodeo | 2 / 2 |
| `테크노` techno | 56 / 0 | `그랜드` grand | 6 / 0 | `로봇` robot | 2 / 2 |
| `아울렛` outlet | 48 / 0 | `아일랜드` island | 6 / 0 | `벡스코` bexco | 2 / 0 |
| `유엔` un | 45 / 0 | `아카데미` academy | 6 / 0 | `브랜드` brand | 2 / 0 |
| `에어포트` airport | 42 / 0 | `카페` cafe | 6 / 0 | `스타디움` stadium | 2 / 0 |
| `호텔` hotel | 40 / 40 | `캠퍼스` campus | 6 / 0 | `팩토리` factory | 2 / 0 |
| `플라자` plaza | 39 / 0 | `벤처` venture | 5 / 0 | `히스토리` history | 2 / 0 |
| `센트럴` central | 37 / 0 | `스카이` sky | 5 / 0 | `뉴타운` new town | 1 / 0 |
| `컨벤시아` convensia | 32 / 0 | `에버랜드` everland | 5 / 0 | `랜드마크` landmark | 1 / 0 |
| `코엑스` coex | 29 / 0 | `힐스` hills | 5 / 0 | `모텔` motel | 1 / 1 |
| `스퀘어` square | 28 / 0 | `리조트` resort | 4 / 0 | `베이커리` bakery | 1 / 0 |
| `아트` art | 22 / 0 | `마리나` marina | 4 / 4 | `스마트` smart | 1 / 0 |
| `스타필드` starfield | 21 / 0 | `메디컬` medical | 4 / 0 | `스토리` story | 1 / 0 |
| `마트` mart | 19 / 0 | `바이오` bio | 4 / 0 | `아카데미아` academia | 1 / 0 |
| `마린` marine | 18 / 0 | `스타` star | 4 / 0 | `컨벤션` convention | 1 / 0 |
| `밸리` valley | 17 / 0 | `에코` eco | 4 / 0 | `하버` harbor | 1 / 0 |
| `오션` ocean | 17 / 0 | `테크` tech | 4 / 0 | `힐링` healing | 1 / 0 |

`un` is also counted where it is not `유엔`. The other 55 words are not typed in either
spelling. Most of them are in names of businesses, or protect a shorter word.

Transliteration of Hangul takes 59 ns per character, where it took 26, against 327 for
libpostal. `expand` takes as long as before on 60,000 addresses in Hangul, and about 3 %
longer on 60,000 names of businesses. Truncated at 100 variants, before and after: 1 of the
addresses, and 2 of the names.

Still missed:

- **Names with a spelling of their own:** `성균관로` `Sungkyunkwan-ro`, `명지대` `Myongjidae`,
  `엘에스로` `LS-ro`, `기아로` `Kia-ro`, `삼성로` where it is `Samsung-ro`. `이마트` is `i mart`.
- **Loanwords without an entry**, noticed only in this count, so not added: `아시아드`
  "Asiad", `알파` "alpha", `하모니` "harmony", `잼버리` "jamboree", `비즈` "biz", `센텀` "centum",
  `에듀` "edu", `비지니스` (another spelling of `비즈니스`), `아파트먼트`.
- **Others that are no loanwords:** `Beonnyeong-ro` for `번영로`, translations
  (`Bicycle Path`), and names whose spaces or letters don't follow the standard.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection) (Transliteration
row); `addrs-translit` (`loanwords`, `hangul`), `addrs-expand` (tests); #93.

## 2026-12-29 — Entries for Hindi, Marathi and Nepali: when a word gets its English form

Context: `hi` had 6 small files from libpostal, and `mr` and `ne` none. `रोड` gave `rod` and
`दिल्ली` `dilli`, so neither met `Road` or `Delhi`, which no rule of letters can change
(#187).

Decision:

- **One entry holds everything:** the standard form in Latin letters, as in `hi` before
  (`mandir`), with the Devanagari phrases, both Latin spellings that transliteration gives
  and the abbreviations. An English word has its English form, so `रोड`, `Rod` and `Rd`
  give `road`, as `Rd` does in `en`.
- **English abbreviations are in all three languages too.** Each language is expanded by
  itself, so `Rd, Dilli` would not become `road delhi` if only `en` had `rd`.
- **A word that labels a number or an area gets the English form when people nearly always
  type the English word in Latin letters.** So `नं`, `क्र`, `क्रमांक` and `संख्या` give
  `number`, Nepali `वडा` gives `ward`, and `जिला`, `जिल्हा` and `जिल्ला` give `district`.
  Words that are typed as they sound keep their own form: `सड़क`, `मार्ग`, `नगर`.

  | In Latin addresses | English word | Word as it sounds |
  | --- | ---: | ---: |
  | Nepali, `Ward` / `Wada`, `Woda` | 709 | 18 |
  | Hindi, `Dist`, `Distt` / `Zila`, `Jila`, `Jilla` | 8,770 | 840 |
  | Marathi, the same | 6,088 | 40 |

  With `Zilla`, `Jilha` and `Zilha`, which is often `Zilla Parishad`, it is 284 in Marathi.

- **An entry with a Latin spelling also has the Devanagari spelling that gives it.** With
  `gali` in the entry `galli` but not `गली`, `Gali` becomes `galli` and `गली` stays `gali`,
  so the two no longer match. Where the Devanagari is another word, the Latin form is kept
  as typed too: `nam` (`नं`, but also `नाम`) and Nepali `vada` (`वडा`, but also `वाडा`).
- **Nepali has the full spelling as well:** `marga`, `shiva` and `buddha`, next to `marg`,
  `shiv` and `buddh`. This settles what
  [silent vowels](#2026-12-25--silent-vowels-in-devanagari-a-step-before-the-table) left
  open for these three words.
- **Short forms that are also words or names stay as typed too:** `ji` (`जि.`), `raj`
  (`राज.`), `up`, `get` (`गेट`), `bag` (`बाग`), `tal`, `ist`
  (`ईस्ट`, but `Ist Floor` is "1st").
- **`सिंह` as `singh` is in the everyday table**, so that it covers names that end in it.
  Its counts are in
  [Everyday Devanagari](#2026-12-28--everyday-devanagari-one-more-spelling-chosen-by-counts).

**Where the words come from.** General knowledge. A list of 306 lines was written before any
new count, and counts then only removed from it. An entry stayed if one of its Devanagari
forms is in 5 texts or more, or an additional Latin form in 20 or more of every fourth
address. A form that was found nowhere was left out. Not chosen blind:

- 22 cities and `Haryana`, counted in #154, and `Ghaziabad`, `Purnia` and `Deoria`, which
  were examples in its entry. `Thane` was counted too, but needs no entry.
- `marga`, `shiva` and `buddha`, noticed in the counts of #24.
- `Beed`, `Wakad` and `Narsimhapur`, noticed in counts, as approved exceptions.
- Other spellings of words already on the list, noticed in counts, as an approved exception:
  `बजार`, `गल्ली`, `साहेब` (`hi`), `गली`, `नासिक`, `बजार` (`mr`), and `बाज़ार`, `मार्गा`, `गली`,
  `गाउ`, `गाउपालिका`, `बिरगंज`, `बीरगन्ज`, `सहिद`, `तोल` (`ne`).

Left out:

| | Reason |
| --- | --- |
| `कर्नल` "colonel" | Its Latin form is the city `Karnal`: 1,892 of every fourth address |
| Marathi `प.` "west" and `पू.` "east" | Mostly `जि. प.`, a district council, and an honorific |
| `मकान नं`, `घर नं` as phrases | The entry for `नं` covers them |
| `kharka` | Noticed only in counts |

Pairs that share a variant in `expand`, main against this change, the table included. The
samples are those of Everyday Devanagari. "With English" passes the language and `en`,
"local alone" only the language. English keeps the text as typed, so it hides losses: the
first version of the entries lost 4 pairs with English, but 1,076 without it.

| | Pairs | With English | | Local alone | |
| --- | ---: | ---: | ---: | ---: | ---: |
| | | Before | After | Before | After |
| Names of places, Hindi | 19,669 | 9,304 | 9,448 | 9,301 | 9,443 |
| Names of places, Marathi | 1,890 | 1,266 | 1,329 | 1,266 | 1,329 |
| Names of places, Nepali | 6,234 | 3,515 | 3,775 | 3,515 | 3,772 |
| Names of places, other states | 2,157 | 1,021 | 1,047 | 1,021 | 1,047 |
| Names of streets, Hindi | 1,106 | 219 | 469 | 217 | 468 |
| Names of streets, Marathi | 1,017 | 218 | 290 | 218 | 290 |
| Names of streets, Nepali | 1,215 | 356 | 517 | 356 | 517 |
| Made-up street and town, Hindi | 10,000 | 1,008 | 2,337 | 996 | 2,329 |
| Made-up street and town, Marathi | 10,000 | 1,605 | 2,246 | 1,605 | 2,246 |
| Made-up street and town, Nepali | 10,000 | 2,056 | 3,194 | 2,056 | 3,194 |
| Typed addresses, Hindi | 30,000 | 18,256 | 18,954 | 17,711 | 18,927 |
| Typed addresses, Marathi | 30,000 | 16,103 | 17,680 | 16,084 | 17,655 |
| Typed addresses, Nepali | 20,629 | 13,168 | 14,051 | 13,168 | 14,038 |
| Lost, of 143,917 | | | 4 | | 74 |

With English, all four are lost through `singh`: `Pratapsinh` three times and `Narsinh` once,
in Maharashtra, where `narsinh` (19) is about as common as `narsingh` (13). In the
Hindi-speaking states it is 1 against 179, and all languages share the table.

The other 70 have a Devanagari spelling that no entry has, next to a Latin one that an entry
has: `Rae बरेली` (13), `पुड़बा` for `Purba` (11), `गल्लि` (9), and `वडा` for the town `Vada` in
Maharashtra (9). Most are in the typed addresses, whose Devanagari side was made from the
Latin.

Truncated at 100 variants:

| Texts | Number | With English | | Local alone | |
| --- | ---: | ---: | ---: | ---: | ---: |
| | | Before | After | Before | After |
| In Devanagari, Hindi | 66,616 | 87 | 94 | 0 | 5 |
| In Devanagari, Marathi | 20,307 | 66 | 69 | 0 | 2 |
| In Devanagari, Nepali | 14,612 | 5 | 5 | 0 | 0 |
| In Devanagari, other states | 18,970 | 36 | 35 | 0 | 4 |
| Mostly Latin, all four | 120,000 | 297 | 302 | 0 | 0 |
| Devanagari side of the typed addresses | 80,629 | 703 | 707 | 0 | 0 |

With English, the mean number of variants of the texts in Devanagari goes from 6.1 to 7.4.
They take about 4 % longer, and the mostly Latin ones about 13 %. With the local language
alone it is 8 % and 19 %.

Known limits:

- **Words that are written both ways** do not match their English translation: `पश्चिम` and
  `West` (`Bandra West`), Nepali `नगरपालिका` and `Municipality`, `मकान नं` and `House No`
  (#190).
- **The old and the new name of a renamed city** do not match: `Allahabad` and `Prayagraj`
  (#189).
- An entry is a whole word: `चार बाग` is `char bagh`, but `चारबाग` is `charbag`.

Affects: `dictionaries/hi`, `dictionaries/mr`, `dictionaries/ne`, `dictionaries/README.md`,
`addrs-translit` (everyday table), `addrs-expand` (tests); #189, #190.

## 2026-12-28 — Everyday Devanagari: one more spelling, chosen by counts

Context: the Devanagari table follows ISO 15919, so without accents `चंडीगढ़` gave
`candigarh`, `शिमला` `simla` and `चौक` `cauk`, which nobody types (#154). libpostal has only
the standard with every vowel (`simala`, `jayapura`), and forms with letters missing (`शमल`).

Decision:

- **One everyday spelling for the whole text**, next to the standard one, as for
  [Greek](#2026-12-28--everyday-greek-one-more-spelling-chosen-by-counts):
  `devanagari-everyday.toml`, in plain ASCII. The standard table, and what is compared
  with ICU4X, do not change. The step for
  [silent vowels](#2026-12-25--silent-vowels-in-devanagari-a-step-before-the-table) comes
  first, except in Sanskrit, which gets the same table with every vowel (`marga`).
- **Letters:** `च` ch, `छ` and `च्छ` chh, `श` and `ष` sh, `क्ष` ksh, `ज्ञ` gy, `फ` f, `ग़` gh,
  `ृ` ri, `ँ` and a final `ं` n, `ॅ` a. `श्च` stays sch (`paschim`) and `ष्ठ` sth.
- **`व` is w before `a` and `ā` inside a word** (`swami`, `bhawan`), and v at its start,
  before other vowels and with none (`varanasi`, `devi`, `dev`). Names that start with
  `शिव` keep the v (`shivaji`, `shivam`): it was counted 10,218 times, and w 224 times.
- **`य` is i before a consonant** (`jaipur`, `raigarh`), and has no form in `-iyā-`
  (`ghaziabad`, `purnia`). The first syllable of a word keeps it (`siya`, `miyan`,
  `siyaram`), and so do `प्रिया` and `क्रिया`, also at the end of a word (`supriya`). In such
  words y was counted 1,447 times, and no y 376 times.
- **Words that follow no rule:** `chowk`, `chowki`, `wala`, `wali`, `wale`, `ward` and `wadi`
  as whole words, `gaon` for `गाव`, `गांव` and `गाँव` at the end of a word, and `laxm-` in
  `laxmi` and `laxman`.
- **One table for all languages.** Marathi writes some of it in its own way (`krupa`,
  `dnyaneshwar`, `wakad`). A table of its own would cover 1,897 more of the 234,510
  addresses in Maharashtra, 0.8 %.
- **Latin phrases in `dictionaries/hi` have both spellings:** `daksin`, `pascim`, `purv`
  and `srimati` were missing. The test that writes every phrase in both has Hindi too.
- **`सिंह` is singh** at the end of a word (`singh`, `ramsingh`) and before `प`, `फ`, `ब`,
  `भ` and `म` (`narsinghpur`, `singhbhum`), but not in `सिंहगड` (`sinhgad`). Added with
  #187. In Sanskrit it stays `sinha`.
- **Cities whose English name follows no rule** (`Delhi`, `Lucknow`, `Noida`) go in the
  dictionary, not in the table, so that `Dilli` and `Delhi` meet as well (#187).
- **License** `(MIT OR Apache-2.0) AND Unicode-3.0`: the changes are ours, all else is
  from CLDR's rules, through `devanagari.toml`.

**Where the words come from.** The rules and words are general knowledge, and the counts
decided which to keep. `chowk`, `laxmi` and `ward` are from the issue. `chowki`, `wala`,
`wali` and `wadi` were put on the list only after the first counts had shown them.
`ward` could not be counted, because it was taken for an English word.

Reason, from the Latin addresses of places in India and Nepal (Overture 2026-11-18.0,
distinct street and locality). Each word is read as a word in the Devanagari names and
addresses there, and common English words are passed over. "Effect" is on the addresses in
which each of the other words of four letters or more was found: 580,715 in the Hindi-speaking
states, 234,510 in Maharashtra and 30,722 in Nepal. It is how many more are written wholly
in one of the two spellings because the change is in the table.

| Change | Standard | Everyday | Effect: Hindi | Maharashtra | Nepal |
| --- | ---: | ---: | ---: | ---: | ---: |
| `श`, `ष` as sh | 17,180 | 237,562 | +48,798 | +29,407 | +949 |
| `व` as w, as above | 48,973 | 169,760 | +38,653 | +15,974 | +1,938 |
| `य` as i before a consonant | 4,494 | 60,998 | +31,304 | +602 | −4 |
| `च` as ch | 4,341 | 105,496 | +22,435 | +10,983 | +1,428 |
| `-iyā-` as ia | 13,807 | 36,891 | +12,712 | +475 | −83 |
| `ग़` as gh | 207 | 22,485 | +11,653 | +69 | 0 |
| `चौक` as chowk | 0 | 38,421 | +11,629 | +5,112 | +1,174 |
| `फ` as f | 10,033 | 32,179 | +10,079 | +338 | +15 |
| `ृ` as ri | 237 | 19,346 | +5,395 | +1,552 | +155 |
| `ँ`, final `ं` as n | 1,655 | 16,190 | +4,559 | +266 | +448 |
| `गाव`, `गांव` as gaon | 97 | 23,842 | +2,802 | +7,637 | +2 |
| `छ` as chh | 5,922 | 14,046 | +2,406 | +2,140 | +177 |
| `क्ष` as ksh | 80 | 5,333 | +1,615 | +587 | +44 |
| `laxm-` | 4 | 7,447 | +1,558 | +1,662 | +42 |
| `wala`, `wali`, `wale` | 155 | 3,356 | +854 | +33 | 0 |
| `ज्ञ` as gy | 23 | 1,446 | +581 | +81 | +6 |
| `चौकी` as chowki | 0 | 1,373 | +500 | +126 | 0 |
| `वाडी` as wadi | 36 | 1,404 | 0 | +481 | 0 |
| `सिंह` as singh, at the end (#187) | 14 | 7,283 | +2,589 | +363 | +8 |
| `सिंह` as singh, before `प` to `म` (#187) | 0 | 990 | +520 | +3 | 0 |

Left out, with the effect that each would have:

| Change | Standard | Everyday | Hindi | Maharashtra | Nepal |
| --- | ---: | ---: | ---: | ---: | ---: |
| `ी` at the end as ee | 435,083 | 10,029 | −52,177 | −28,821 | −1,908 |
| `ी` inside a word as ee | 140,481 | 33,375 | −20,973 | −1,813 | −347 |
| `ू` as oo | 106,672 | 12,648 | −10,023 | −10,150 | +1 |
| `ड़` as d | 47,221 | 10,426 | −9,387 | +239 | +1 |
| `ृ` as ru | 237 | 4,827 | −5,368 | +314 | −156 |
| `व` as w at the start, before `ā` | 13,258 | 5,940 | −2,247 | +1,127 | +1 |
| `व` as w at the start, before `a` | 13,223 | 5,937 | −881 | +430 | +4 |
| `ज्ञ` as dny | 23 | 362 | −583 | +76 | −6 |
| `च्च` as ch | | | +88 | +48 | 0 |

`च्च` is written in three ways (`kachi`, `kacchi`, `kachchi`), none of them much more than
the others. The rule for `-iyā-` costs 83 addresses in Nepal (`bardiya`), and gains more
than 13,000 in India.

In all, the share written wholly in one of the two spellings goes

| | Before | After | With the cities in a dictionary |
| --- | ---: | ---: | ---: |
| Hindi-speaking states | 16 % | 42 % | 59 % |
| Maharashtra | 24 % | 49 % | 52 % |
| Nepal | 23 % | 40 % | 58 % |

Pairs that share a variant in `expand`, with the language and English:

| | Pairs | Before | After |
| --- | ---: | ---: | ---: |
| Names of places, Hindi | 19,669 | 6,826 | 9,304 |
| Names of places, Marathi | 1,890 | 813 | 1,266 |
| Names of places, Nepali | 6,234 | 2,564 | 3,515 |
| Names of streets, Hindi | 1,106 | 121 | 219 |
| Names of streets, Marathi | 1,017 | 126 | 218 |
| Names of streets, Nepali | 1,215 | 235 | 356 |
| Made-up street and town, all three | 30,000 | 2,058 | 4,669 |
| Typed addresses, Hindi | 30,000 | 7,109 | 18,256 |
| Typed addresses, Marathi | 30,000 | 7,250 | 16,103 |
| Typed addresses, Nepali | 20,629 | 7,577 | 13,168 |

- **Typed addresses** are real Latin ones. Their Devanagari side was made from the Latin,
  word by word, with the English words left in Latin. So the rows show which spellings are
  covered, not how well two sources match, and nothing about addresses with `रोड`.
- In the other rows, many Latin names are translations: `Road` for `मार्ग` or `रोड`.
- No pair that matched before is lost.

Truncated at 100 variants, and the time. The limit stays at 100.

| Texts | Number | Truncated before | After | Time |
| --- | ---: | ---: | ---: | ---: |
| Addresses with the name in front, mostly Latin | 120,000 | 294 | 297 | no clear change |
| Names and addresses in Devanagari | 120,505 | 143 | 194 | +8 to 9 % |
| Devanagari side of the typed addresses | 80,629 | 470 | 703 | +8 to 9 % |

The mean number of variants of the texts in Devanagari goes from 5.1 to 6.1.

Known limits:

- **An address that mixes the two spellings does not match** (`Siv Chowk, Chandigarh`).
  92,400 of the 580,715 addresses in the Hindi-speaking states write one letter in two
  ways, counting every way that was seen, also those in neither table (`Pooja`, `Geeta`).
- Nor does one with a change that is not in the table: `Pooja`, `Krupa`.
- Two Latin spellings of a name, `Simla` and `Shimla`, do not match each other.
- `Narsinh` and `Pratapsinh`, which some write in Maharashtra, match only next to words in
  the standard spelling: 4 of 143,917 pairs lost their match when `सिंह` became `singh`.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Transliteration row); `addrs-translit` (table, `route`), `dictionaries/hi`, `fuzz/`,
`NOTICE`; #187.

## 2026-12-28 — Our own Greek entries: six forms for `Αγ.`, one single letter

Context: the Greek abbreviations in libpostal's dictionaries came from the OpenStreetMap
wiki, so they were [left out](#2026-12-22--libpostal-dictionary-lines-from-the-osm-wiki-and-its-chain-lists-are-not-converted).
`Λεωφ. Κηφισίας` and `Λεωφόρος Κηφισίας` shared no variant, and neither did `Αγ.` and
`Αγίου`, nor their Latin forms (#122).

Decision:

- **The entries come from general knowledge, not from the counts.** The abbreviations
  were written down first. Addresses of places in Greece and Cyprus (Overture
  2026-11-18.0) then decided which to keep. Some full forms were added after that, when
  the words next to an abbreviation showed that it has another meaning too: `Ηρώων` for
  `Ηρ.`, `Χαριλάου` for `Χαρ.`, `Παναγή` for `Παν.` and `παλαιάς` for `Παλ.`. So were
  inflected forms and some whole words. The wiki and libpostal's excluded lines were not
  consulted.
- **Two abbreviations are an approved exception.** They were noticed in the counts:
  `Επαρ.Οδ.` / `Epar.Od.` (3,767 addresses), where `επαρ.` is another short form of a phrase
  that was already on the list, and `Π.Ε.Ο.` / `PEO` (643), the standard abbreviation of
  `Παλαιά Εθνική Οδός`. The rule stays for everything else, so given names that were
  noticed in the same way (`Γρ.`, `Χρ.`, `Ανδρ.`, `Μιχ.`) are left out.
- **`Αγ.` has all six forms:** `αγίου`, `αγίας`, `αγίων`, `άγιος`, `αγία`, `άγιοι`. With the
  first two only, 12,480 of 17,259 addresses of saints matched in a prototype, with six
  17,167.
- **Latin `Ag.` has a seventh**, `agii`, the everyday spelling of `άγιοι`. Without it, 463
  of 476 Greek addresses with `Άγιοι` do not match `Ag. Anargiri` or `Ag. Theodori`.
- **One single letter has a meaning:** `Λ.` and `L.` are "avenue", and are kept as typed
  too. `ν`, `κ`, `δ`, `π` and `γ` are left out: they are mostly initials, and have several
  meanings.
- **An abbreviation with periods inside is listed in three forms:** `ε.ο`, `ε. ο` and `εο`.
  The last period is left out, or `ΒΙ.ΠΕ` is not found. Those of roads stand for the
  nominative and the genitive (`Εθνική Οδός`, `5ο χλμ Εθνικής Οδού`).
- **Given names are in the genitive**, as in street names, and only for abbreviations of
  two letters or more. The nominative is there where the ending shows it (`Κων/νος`).
- **Kept as typed too**, because they are also ordinary words: `Ελ` and `Αλ` (`El
  Alamein`), `Απ`, Latin `str` (`Ermou Str.`) and `in`, which is `ιν` in Latin letters.
- **New Latin entries have no accents:** `agias`, not `agías`, and libpostal's `agías`
  and `stratigoú` are variants now. Hardly anyone types the accents, and an accented
  form doubles the variants without a match more.
- **`χλμ.` is in `qualifiers`**, where Spanish has `km`.

Left out, of the candidates:

| | Reason |
| --- | --- |
| `Αντ.` "αντιστάσεως" | Mostly a given name |
| `Αδ.` "αδελφών" | Mostly a given name (`Αδ. Κοραή`) |
| `Συντ.` "συνταγματάρχου" | Probably a regiment (`Συντ. Κρητών`) |
| `Στ.`, `Ξεν.`, `Αθ.` for `Αθήνα`, `Ηρ.` for `Ηράκλειο` | Mostly names, and `Ηρ.` is `Ηρώων Πολυτεχνείου` |
| `Πρ.`, `Δρ.`, `Πολ.`, `Κτ.`, `Νοσ.`, `Οσ.` | Too rare, or unclear |

Pairs that share a variant in `expand`. The first four are the samples of
[Everyday Greek](#2026-12-28--everyday-greek-one-more-spelling-chosen-by-counts):

| | Pairs | Before | After | Lost |
| --- | ---: | ---: | ---: | ---: |
| Typed addresses, corrected | 30,000 | 29,208 | 29,217 | 0 |
| Names of places | 7,478 | 6,277 | 6,302 | 0 |
| Names of streets | 5,243 | 3,178 | 3,210 | 0 |
| Made-up street and town | 15,000 | 7,878 | 8,021 | 0 |

The Greek side of the typed addresses was made from the Latin one, and still had 396 Latin
`Od` in it, mostly right after a Greek word (`επαρ.Od.`), which no real address has. They
are written in Greek now, and so is `Ep.` before two of them. Without this correction the
sample shows 372 lost.

For the abbreviations, the full words of real addresses were abbreviated. This shows that
the entries work together and fit under the limit, not how often people abbreviate:

| Full form against abbreviation | Pairs | Before | After |
| --- | ---: | ---: | ---: |
| Greek, one in the street | 12,000 | 0 | 11,998 |
| Greek, two or more different ones in the street | 10,140 | 0 | 10,127 |
| Greek, only the town | 2,474 | 0 | 2,474 |
| Greek, one in the street, and the town | 1,524 | 0 | 1,498 |
| Greek, two or more different ones, and the town | 422 | 0 | 382 |
| Latin, one in the street | 12,000 | 0 | 11,977 |
| Latin, two or more different ones in the street | 3,457 | 0 | 3,410 |
| Latin, only the town | 4,519 | 0 | 4,518 |
| Latin, one in the street, and the town | 820 | 0 | 598 |
| Latin, two or more different ones, and the town | 297 | 0 | 65 |
| Greek abbreviated, Latin full, standard spelling | 26,665 | 0 | 26,478 |
| Greek abbreviated, Latin full, everyday spelling | 26,665 | 0 | 26,477 |
| Both abbreviated, standard spelling | 26,665 | 26,665 | 26,657 |
| Both abbreviated, everyday spelling | 26,665 | 26,665 | 26,658 |

`Επαρ.Οδ.` (918 pairs in Greek) and `Π.Ε.Ο.` (428) were measured by themselves in the same
way, also in both Latin spellings: all match, and none is lost.

The last two rows matched before because nothing was replaced. The 9 addresses that lose
a match have too many variants, or a Greek word that is not found although its Latin
form is: `Λεοφ.`, `Ἁγ.` with a breathing mark, `Εθν. Αντιστάσεις`.

Truncated at 100 variants, of 30,000 addresses of places in each country with the name in
front: Greece 0 → 7, Cyprus 0 → 1. The mean number of variants goes from 5.41 to 5.86 and
from 4.40 to 4.54.

Known limits:

- **A saint's street in a town named after a saint, both abbreviated** (`Αγ. Δημητρίου 5,
  Αγ. Παρασκευή`), matches the full form in 840 of 1,114 addresses. In 273 of the other
  274 the cause is the limit of 100 variants: six forms times six, in two scripts. The
  rows with an abbreviated town are low for the same reason. As typed, 12 of 487,845
  addresses have a saint abbreviated in both.
- `Αρχ. Ολυμπίας` ("ancient Olympia") is also read as "archbishop", and `Βασ.` never as the
  given name Βασίλειος. Text that is typed the same still matches.

Affects: `dictionaries/el`, `dictionaries/README.md`, `addrs-expand` (tests); #87, #90, #122,
#183, #184, #185.

## 2026-12-28 — Everyday Greek: one more spelling, chosen by counts

Context: the Greek table follows the UN's system, so `Πειραιάς` gave `peiraias` but not
`Pireas`, and `Κύπρου` gave `kyprou` but not `Kiprou` (#151). libpostal has `iraklio` and
`kiprou`, but `piraias` and no `halkidiki`, and forms that nobody writes (`kyπprou`,
`eakleio`).

Decision:

- **One everyday spelling for the whole text**, next to the standard one, as for
  [Ukrainian and Bulgarian](#2026-12-28--national-spellings-for-ukrainian-and-bulgarian-a-second-spelling-for-the-whole-text):
  `greek-everyday.toml`. The standard table, and what is compared with ICU4X, do not
  change.
- **What differs:** `ει`, `οι` and `υ` are i, `αι` is e, `γγ` is gg (`Aggelou`), and
  `μπ` is mp also where the standard has b. Of the Latin streets, 900 of 209,425 have an
  acute at all, so this spelling has no accents.
- **`μπ` is mp everywhere:** at the start of a word (`Mpotsari`), at its end and next to a
  number. So `ΕΜΠ` gives `emp`, next to `eb`. Only the start was counted.
- **`Halkidiki` and `Hersonissos` are exceptions**, as whole words, with and without the
  accent. In addresses and names, `halkidiki` occurs 319 times and `chalkidiki` 227,
  `hersonissos` 127 and the standard `chersonisos` 22. The genitives stay standard:
  `chalkidikis` 66 and `halkidikis` 46, `chersonisou` 24 and `hersonisou` 2.
- **Latin phrases in `dictionaries/el` have both spellings:** `plateía` and `platia`,
  `polytechneíou` and `politechniou`, and so on. `Τ.Κ.` and `Τ.Τ.` had no Latin entry.
  Two typing errors of libpostal's are put right: `isogelo`, and `t th` run together
  with the next phrase. The test that writes every phrase in both spellings has Greek
  too.
- **License** `(MIT OR Apache-2.0) AND Unicode-3.0`: the changes are ours, all else is
  from CLDR's rules, through `greek.toml`.

Reason, from 205,429 Latin street addresses of places in Greece and Cyprus (Overture
2026-11-18.0). Each word is read as a word in the Greek names of streets and places
there, which leaves out `hotel` and `group`. "Effect" is on the 149,439 addresses in
which every word of four letters or more was found: how many more, or fewer, are
written wholly in one of the two spellings if the change is in the table.

| Change | Standard | Everyday | Effect | |
| --- | ---: | ---: | ---: | --- |
| `υ` as i | 6,544 | 16,304 | +13,614 | yes |
| `ει` as i | 2,333 | 7,043 | +6,122 | yes |
| `αι` as e | 3,293 | 5,096 | +4,215 | yes |
| `γγ` as gg | 224 | 1,794 | +1,531 | yes |
| `μπ` as mp at the start | 391 | 1,273 | +1,213 | yes |
| `οι` as i | 933 | 1,070 | +771 | yes |
| `ντ` as d at the start | 134 | 108 | +38 | no |
| `γκ` as g inside a word | 773 | 106 | +9 | no |
| `γκ` as g at the start | 318 | 100 | −14 | no |
| `μπ` as mb inside a word | 3,147 | 221 | −562 | no |
| `μπ` as b inside a word | 3,147 | 197 | −602 | no |
| `ντ` as nd inside a word | 11,810 | 319 | −1,198 | no |
| `ντ` as d inside a word | 11,810 | 275 | −1,253 | no |
| `σ` between vowels as ss | 19,278 | 1,231 | −1,800 | no |
| `χ` as h | 15,327 | 829 | −3,087 | no |

A change that people make less often than not costs more than it brings, because it
also changes all the other words of the address. The two with a small gain were left
out: they are rarer than the standard. In all, 119,970 of the 149,439 are in the standard
spelling and 24,804 more in the everyday one, 97 % together. A third spelling would
add at most 2,013.

Pairs that share a variant in `expand`:

| | Pairs | Before | After |
| --- | ---: | ---: | ---: |
| Typed addresses | 30,000 | 24,215 | 29,208 |
| Names of places | 7,478 | 5,717 | 6,277 |
| Names of streets | 5,243 | 2,881 | 3,178 |
| Made-up street and town | 15,000 | 6,751 | 7,878 |

- **Typed addresses** are real Latin ones. Their Greek side was made from the Latin, word
  by word, so the row shows how many spellings are covered, not how well two sources
  match. `Leof.`, `od.`, `pl.` and `ag.` stay in Latin on the Greek side, so it does not
  count the matches that are lost to abbreviations (#122). 3,271 of the pairs have one.
- The other rows are names that Overture has in both scripts, where people keep to
  the standard more often.
- No pair that matched before is lost.

Truncated at 100 variants, of 30,000 addresses of places in each country with the name
in front: none, before and after. The mean number of variants goes from 4.78 to 5.41 in
Greece and from 4.18 to 4.40 in Cyprus. Expanding the 60,000 takes 8 % longer (3.05 to
3.30 s).

Known limits:

- An address that mixes the two does not match (`Kyprou 5, Pireas`): 403 of the 149,439.
- Nor does one with a change that is not in the table (`Thassos`, `Terpsihoris`,
  `Paphos`): 4,262, with typing errors.
- Two Latin spellings of a name, `Kyprou` and `Kiprou`, do not match each other, as with
  `Kyyiv` and `Kyiv`.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Transliteration row); `addrs-translit` (table, `route`), `dictionaries/el`, `NOTICE`;
#122, #145.

## 2026-12-28 — National spellings for Ukrainian and Bulgarian: a second spelling for the whole text

Context: our tables follow CLDR's older BGN/PCGN rules, so `Київ` gave `kyyiv` and
`Велико Търново` gave `veliko turnovo`, but not `Kyiv` and `Veliko Tarnovo` (#149).
libpostal has the older spelling and a scholarly one without its accents (`kiiv`,
`zaporizza`), so it lacks these too, but has `sofia` and `hristo`.

Decision:

- **Both spellings.** The national one comes next to today's. Today's tables, and what is
  compared with ICU4X, do not change.
- **One more spelling for the whole text**, not one for each word. `transliterate_both`
  gives the usual spelling and, if there is one, the other, each also without the marks
  that transliteration adds. In a text with several scripts, a script without another
  spelling is written as usual in both. `OTHER_TABLES` in `route.rs` lists the tables,
  so #151, #154 and #145 can add theirs. A third spelling would need a list instead.
- **Two tables of our own**, written from the laws: `cyrillic-uk-national.toml` from
  Resolution No. 55 of the Cabinet of Ministers of Ukraine of 27 January 2010
  ([UN document](https://unstats.un.org/UNSD/geoinfo/UNGEGN/docs/10th-uncsgn-docs/econf/E_CONF.101_84_Roman_system_Ukraine_eng.pdf)),
  and `cyrillic-bg-national.toml` from articles 4 to 6 of the
  [Transliteration Act](https://www.mrrb.bg/static/media/ups/articles/attachments/TRANSLITERATION%20ACT48938c89238d30492f9d6456d4b8ee7e.pdf)
  of Bulgaria of 2009. The first is under our own license. The second is also under
  Unicode-3.0: the Act has nothing about `ѣ` and the mute final `ъ`, which are as in
  CLDR's rules.
- **Ukrainian:** `є ї й ю я` are `ye yi y yu ya` at the start of a word and `ie i i iu ia`
  elsewhere, `зг` is `zgh`, and the soft sign and the apostrophe are left out. The
  examples of the resolution show that what follows an apostrophe is not the start of a
  word: `Знам'янка` is `Znamianka`. A hyphen ends a word.
- **Bulgarian:** `ъ` is a, `ь` y, `х` h, and `ия` at the end of a word `ia`, also before a
  hyphen (`Sofia-Grad`). `България` is `Bulgaria`, which article 6 names. `ѫ` is a, as the
  `ъ` that replaced it.
- **A text with a letter that the language lacks** is read whole by the generic table, as
  before, and has no national spelling.
- **Latin phrases in the `uk` and `bg` dictionaries have both spellings too.** `vul`,
  `vulytsya` and `vulytsia` all give `vulytsya` and `vulytsia`. Otherwise `vul. X, Kyiv`
  would be half in one system and half in the other, and match nothing. A test writes
  every Cyrillic phrase and abbreviation of the two languages by each system, next to a
  name written by each, and all of them match. For that, some Latin forms were added
  that were missing: bg `vh`, `zh.k.`; uk `prov`, `prosp`, `pr-d`, `pr-kt`, `p-t`,
  `mikrorayon` and its abbreviations, `abonementna skrynka`, and `pivnich`, which
  libpostal has as `pivnikh`.

Reason, from names of one place or street in both scripts (Overture 2026-11-18.0,
distinct pairs, without the word for street). Only those where the systems differ and
one of them fits:

| | National only | Older only | Both in one name |
| --- | ---: | ---: | ---: |
| Ukraine, places | 4,626 | 76 | 5 |
| Ukraine, streets | 7,152 | 1,170 | 36 |
| Bulgaria, places | 704 | 22 | 0 |
| Bulgaria, streets with `ъ` | 905 | 16 | 8 |

Replacing today's tables would lose the second column. It would also lose
`vulytsya`, which 4,515 addresses have and which mostly stands next to a place in Cyrillic.

**Whole addresses mix the two more often than single names do.** Of the addresses of
places in Ukraine that are all in Latin and have a word that shows the system, 76 of 992
(8 %) have words of both. Without the words for street and square it is 42 of 885 (5 %).
In Bulgaria it is 33 of 1,850 (2 %). Variants for each word would cover those, but they
multiply, so they were rejected.

Pairs that share a variant in `expand`:

| | Pairs | Before | After |
| --- | ---: | ---: | ---: |
| Place names, Ukraine | 20,641 | 13,635 | 18,216 |
| Place names, Bulgaria | 5,458 | 3,586 | 4,351 |
| `vul. X 5, Town` | 15,000 | 5,652 | 10,269 |
| `vulytsya X 5, Town` | 15,000 | 5,652 | 10,269 |
| `vulytsia X 5, Town` | 15,000 | 0 | 10,269 |
| `ul. X 5, Town`, Bulgaria | 15,000 | 7,127 | 10,770 |

The addresses are made up, from a random street and a random town that each have a name
in both scripts. Without the dictionary entries, the rows with `vul.` and `vulytsya` stay
at 5,652. No pair that matched before is lost. In most of 20 others looked at, the Latin name is
a translation, a typo or in no system (`Karadjalovo`).

Truncated at 100 variants, of 30,000 addresses of places with the name in front: none in
either country, before and after. The mean number of variants goes from 4.90 to 6.16 in
Ukraine and from 2.92 to 3.66 in Bulgaria.

Known limits:

- An address with a name in one system and a place in the other does not match
  (`vulytsya Sahaydachnoho, Kyiv`): ours have `sahaidachnoho` with `kyiv`, and
  `sahaydachnoho` with `kyyiv`.
- Two Latin spellings of a name, `Kyyiv` and `Kyiv`, do not match each other.
- Russian text in Ukrainian without a letter that Ukrainian lacks is read as Ukrainian in
  both systems.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Transliteration row); `addrs-translit` (tables, `route`), `addrs-expand`,
`dictionaries/uk`, `dictionaries/bg`, `fuzz/`, `NOTICE`; #145, #151, #154.

## 2026-12-28 — Italian saints: `S.` is "sant'" only before a vowel or a `j`

Context: `S.` gave "san", "santa" and "santo", but not "sant'", so `Via S. Antonio` and
`Via Sant'Antonio` shared no variant (#174). libpostal has the same gap.

Decision:

- **`s` is a variant of the title `sant'`, and `s'` of the elision `sant'`.** `s` is in
  `personal_titles` and not in `elisions`, because an elision is cut off the start of a
  word: there, `s` would be found in every word that starts with it, such as `Sassari`.
- **An abbreviation of an elision is read as it only before a vowel or a `j`**, in a word
  of two letters or more. Only a period, an apostrophe and spaces can be between them,
  and no line break. So `S. Giovanni`, `Scala S - Edificio A`, `5 S; Empoli` and
  `S.a.s.` keep the variants they had. `j` counts because people write `Sant'Jacopo` (26
  addresses) as often as `S. Jacopo` (27). The rule is in `addrs-expand`. It is for every
  language, but only Italian has such abbreviations.
- **`S'Antonio` stays as typed too.** Before a vowel, `S'` is mostly the article of
  Sardinian names (`S'Arrulloni`): about 13 of 232 are saints.

Reason, from the place addresses of Italy (Overture 2026-11-18.0, 3.8 million):

| Written | Addresses |
| --- | ---: |
| `S.` before a consonant other than `j` | 31,414 |
| `S.` before a vowel | 2,526 |
| `S.` before `j` | 91 |

2,526 is the number in the issue, and all three are counted like it: `S.` at the start,
or after a space, a comma or an opening bracket, before a word of three letters or more.
The plan for this change had 2,783, which also counted `S.` right after any other
character. Most of those 257 are the second half of `S.S. Appia`, a state road.

Of the 2,526, with `S.` replaced by `Sant'`, 2,503 pairs share a variant now, and none
did before. In the other 23, `S.` is mostly part of a longer phrase (`V. S.`, `Str. S.`,
`S. S. Aurelia`).

Truncated at 100 variants:

| | Addresses | Before | After | Mean variants |
| --- | ---: | ---: | ---: | --- |
| `it`, places with the name in front | 30,000 | 2 | 2 | 2.151 → 2.154 |
| `it`, `S.` before a vowel | 2,526 | 5 | 7 | 7.71 → 8.95 |
| `it`, `S.` before a consonant | 23,306 | 24 | 24 | 7.041 → 7.044 |

In the last row, 12 addresses changed, those that also have a saint with a vowel or a
`j`. With the entries alone and no rule, 5 of the 30,000 would be truncated, because of
stray letters (`s, o, L, o`). Nothing changed in 200,000 addresses of nine other
countries.

Known limits:

- `S. Antonio` does not match `Santantonio` in one word (308 addresses have such a
  form). `Sant'Antonio` does.
- The same gap elsewhere, only written down here (#179): Portuguese `S. António` and
  `Santo António`, `Sant'Ana` and `Sant Ana`; Catalan `S. Antoni` and `Sant Antoni`;
  Italian `S.ta` and `Sta.`, which are "stazione" and "società", and `S.to`, which is
  "stretto". Spanish has none: `S.`, `Sta.` and `Sto.` all match.

Affects: [docs/spec/dictionaries.md](../spec/dictionaries.md#abbreviations-of-elisions),
`dictionaries/it/`, `addrs-core` (`is_line_break` is public), `addrs-expand`; refines
"Suffixes and elisions: added or made separable where people write them so"; #92, #170,
#174, #179.

## 2026-12-28 — Common street words as suffixes: listed first, then checked by counts

Context: libpostal's lists of suffixes lack many words that people write both joined
and apart, so `Kesselse Dijk` and `Kesselsedijk` shared no variant (#175). "Suffixes
and elisions: added or made separable where people write them so" (#170) changed only
suffixes that were listed already.

Decision:

- **The words come from general knowledge, not from the counts.** 292 words for the
  five languages were written down first. Overture addresses (2026-11-18.0) then only
  decided which of them to add.
- **A word becomes a separable suffix if** at least 3 streets have both spellings in
  one postcode, it ends more street names than names of towns in place addresses, it
  does not mostly end other words, and it does not lose more matches of whole
  addresses than it adds. 42 words are new (number of streets):

  | | Separable |
  | --- | --- |
  | `de` | `ring` 78, `park` 68, `promenade` 35, `kamp` 27, `graben` 25, `passage` 18, `ufer` 18, `wall` 14, `mühle` 13, `höhe` 11, `chaussee` 10, `deich` 9, `kai` 9, `steig` 8, `zeile` 6, `bogen` 5, `pfad` 5, `stieg` 5, `winkel` 5, `twiete` 4 |
  | `nl` | `baan` 46, `dijk` 24, `kade` 16, `boulevard` 12, `pad` 12, `dreef` 11, `steeg` 10, `passage` 9, `vaart` 5, `kamp` 4, `wal` 4, `bos` 3, `kaai` 3, `laantje` 3, `werf` 3, `zijde` 3 |
  | `sv` | `torget` 9, `leden` 3 |
  | `nb` | `plass` 7, `torget` 3 |
  | `da` | `allé` 16 (with `alle`), `vænget` 3 |

- **Left out**, though at least 3 streets have both spellings:

  | | Streets | Reason |
  | --- | ---: | --- |
  | `de` `feld`, `bach`, `tal`, `see` | 45, 34, 15, 8 | They end 3 to 8 times as many names of towns as of streets (Bielefeld, Offenbach, Wuppertal), like `berg` and `dorf` |
  | `de` `garten` | 20 | In whole addresses it adds 1 match and loses 2 |
  | `de` `tor`, `gang` | 11, 4 | Mostly other words: Viktor, Motor; Wolfgang, Eingang |
  | `nl` `poort` | 4 | Towns: Nieuwpoort, Santpoort |
  | `sv` `strand` | 4 | Towns: Hunnebostrand |
  | `sv` `gård` | 3 | Mostly other words: `trädgård`, `kyrkogård` |

  The other words of the list have at most 2 such streets.
- **Norwegian `plass` stays**, although it ends 663 words in names of places
  (`badeplass`, `flyplass`) and only 77 streets, a higher ratio than that of Swedish
  `gård` (5,413 to 1,543). Streets with `plass` are normally written apart, 1,691
  times in the same addresses, so the 77 are the exception that the suffix is for.
  With both spellings, there are 0.4 names for each street with `plass`, and 1.6 with
  `gård`. In whole addresses `plass` adds 13 matches and loses none.
- **Abbreviations**, each with and without its period: Dutch `kd.` for `kade` (45
  addresses) and `dk.` for `dijk` (10), and German `prom.` for `promenade` (277:
  `Südprom`, `Bloch-Bauer-Prom`). Left out are Dutch `plnts` (5 addresses) and German
  `gr` (8), and `ch` and `all`, which end other words (`Bach`, `hall`).
- **Norwegian `pl.` and `pl` are "plass" and "plassen"**, inside a word and as a word
  of its own. They were only "plassen", which is a word of its own 8 times. Three
  words in names end in `pl`: `dipl` and `simpl` (2 each), and `badepl`, which is
  `badeplass`.
- **Norwegian `allé` and `alléen` are the standard forms.** libpostal has `allè` and
  `allèen`, a misspelling, so `Kirkeallé` and `Kirke allé` did not match. Place
  addresses have `allé` 1,705 times and `allè` 38 times. libpostal's forms stay as
  variants.

Street names in place addresses that are not spelled like an official street of the
same postcode, and how many share a variant with one (Germany: a quarter of the
postcodes):

| | Names | Before | After |
| --- | ---: | ---: | ---: |
| Germany | 13,374 | 8,741 | 8,766 |
| Austria | 28,529 | 17,097 | 17,176 |
| Switzerland | 32,699 | 5,592 | 5,627 |
| Netherlands | 18,647 | 4,524 | 4,665 |
| Belgium | 27,675 | 4,819 | 4,867 |
| Norway | 15,623 | 1,454 | 1,465 |
| Denmark | 8,323 | 3,183 | 3,206 |

362 are new and none is lost. **Street names alone hide the losses**, so whole
addresses were compared too: the same name of the place in front and the same town
behind, with the two spellings of the street between them. Only places whose street
matches an official one before or after are counted. Sweden has no official addresses,
so there the spellings of other places in the postcode were used, and a pair of
spellings counts from both sides.

| | Addresses | New | Lost |
| --- | ---: | ---: | ---: |
| Germany | 132,314 | 121 | 7 |
| Austria | 54,858 | 320 | 7 |
| Switzerland | 16,835 | 78 | 2 |
| Netherlands | 18,203 | 354 | 0 |
| Belgium | 17,569 | 183 | 0 |
| Norway | 4,055 | 14 | 0 |
| Denmark | 12,349 | 27 | 1 |
| Sweden | 119,808 | 193 | 0 |

By suffix, the matches that need it and those that come back without it: `park` 27 and
6, `ring` 32 and 4, `graben` 4 and 3, `ufer` 3 and 3, `mühle` 10 and 2, `höhe` 6 and
1, `kai` 5 and 1, Danish `allé` 24 and 1. No other loses any.

Truncated at 100 variants, of 30,000 addresses of places with the name in front:
Germany 20 → 22. Austria (12), Switzerland (8), Denmark (3), Norway (3), Belgium (1),
the Netherlands (1) and Sweden (0) do not change. The mean number of variants grows by
0.08 at most (Germany 6.10 → 6.18, the Netherlands 2.34 → 2.42).

Known limits:

- **A suffix in the name can hide a match of the street.** `Friedhofstraße 5` and
  `Friedhof Straße 5` match, but with `Einkaufspassage` in front of both they no
  longer do. `Friedhof` has the suffix `hof`, so the form in common, `friedhof straße`,
  is the joined one of `Friedhof Straße` and the divided one of `Friedhofstraße`. An
  address has one form of the marks for all its words, so the name is
  `einkaufspassage` in one and `einkaufs passage` in the other: see [Phrases inside a
  token](#2026-12-27--phrases-inside-a-token-rests-elisions-as-hyphens-the-number-sign).
  The 17 that are lost are of this kind.
- Other words that end like a suffix get a second form: `Catering` is also `cate ring`,
  `Moerdijk` is `moer dijk`. The text as typed stays.
- The Danish town `Bredballe` is also read as `bredb allé`.

Affects: `dictionaries/`, `addrs-expand` (tests); refines "Suffixes and elisions: added
or made separable where people write them so"; #125, #170, #175.

## 2026-12-28 — Numbers written as words: everything meets in the bare number

Context: #78 brings the rules for numbers in words, English and German first, and
the ordinals, for which a number with two letters or more stayed whole until now.
Whether libpostal's rules were worth converting was open, and so was the limit of
100 variants.

Decision:

- **libpostal's rules are converted**, once for each language, into
  `crates/addrs-expand/numbers/`. The format, the reading and the conversion are in
  [their own spec](../spec/number-words.md). They are compiled into the crate, as the
  transliteration tables are: rules are not phrases, and in the dictionaries they
  would have needed new versions of the lookup files.
- **What they lacked was added by hand:** the German forms with `-n` and `-m` (`Zum
  Ersten Sportplatz`), `siebente`, the endings `te`, `ste` and so on, four English
  misspellings that addresses have (`nineth`, 61 addresses), and that `ein`, `eine`
  and `einer` are articles unless more of a number follows.
- **The ending of an ordinal is a loose mark**, as an apostrophe is. The first
  combination has `23rd street`, all others `23 street`.
- **Words become digits, never the other way round.**
- **The words as written always stay as a choice**, after the digits: `Four Seasons`,
  and Low German `Achter de Kark` ("behind the church").
- **Numbers next to each other.** In English, two cardinals can be one number:
  `Seventeen Eighty` is `1780`. They are given apart too, so `One Ten Mile Rd`
  matches `1 Ten Mile Rd` and `110 Mile Rd`. An ordinal never joins the number
  before it, and digits never join a word: `One First Street` is `1 1st street`, and
  `20 Third St` is not `23rd st`.
- **Letters after a number are read as if a space had been typed**, in every
  language, and looked up like that: `12bis`, Danish `4th` ("til højre"), Dutch
  `1071ST`. Only the endings of ordinals in the language of the expansion stay with
  their number. The rules for single letters stay as they were. The loose forms of
  transliterated text have letters and digits apart too, so that `2층` still matches
  `2cheung`.
- **The limit stays at 100.**

Reason: places in the United States were joined with the official addresses that
have the same postcode, house number and number of the street. Of 1,186,913 pairs,
184,282 (15.5 %) spell that number differently: 143,583 have `5th` and `5`, 40,197
`5th` and `Fifth`, 502 `Fifth` and `5`. The bare number is the only form in which all
three meet. As a loose mark it costs at most one more form of a text, not another
combination. Of a sample of 60,000 such pairs, 42,055 have a variant in common now,
and none had before. In those looked at that still have none, something else differs: a
suite or a floor that only one of them has, or another street.

- **No digits to words**, because two spellings already meet in the digits. `twenty
  third` for each `23rd` would add no match, and 8.6 % of the addresses of the United
  States have such a number.
- **libpostal** reads `One First Street` as `11st street`, gives only `4 seasons` and
  `8 de kark`, and does not read `Siebente Gasse`, `Zum Ersten Sportplatz` or `3te
  Straße`.
- **The limit.** On the same 930,000 addresses (Overture places, 31 countries, 30,000
  each, name in front), truncated at 100 variants, before and after: Canada 0.85 % and
  0.85 %, United States 0.66 % and 0.66 %, India 0.28 % and 0.30 %, United Kingdom
  0.08 % and 0.14 %, all 0.09 % and 0.10 %. So nothing had to be done about the French
  reading of `1st Ave` in Canada (`1 saint avenue`). With a random variant of each
  address as its second spelling, 200,000 addresses each, this many pairs have no
  variant in common:

  | | Limit 100 | Limit 200 | No limit |
  | --- | ---: | ---: | ---: |
  | Canada | 606 | 221 | 129 |
  | United States | 272 | 208 | 181 |

  A limit of 200 would save 449 of 400,000 pairs (0.11 %), and no country is above the
  line of 1 %.

Known limits:

- `Third St` matches `Three St`: both give `3 street`. That is the cost of the loose
  ending.
- Until a language has its own rules (#85), its ordinals are split and looked up:
  Spanish `2da` also gives `2 doña`. The form as typed stays.
- A wrong ending is none: `3th` and `21th` (about 200 addresses).
- An ending after a hyphen or a space (`5-th`, 21 addresses) is not read.
- The inner part of a British postcode is looked up as well: `1DR` can be `1 drive`.
  It is the same with and without the space.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Numbers written as words row); refines "Text forms in expansion: as typed once, then
only loose marks"; `docs/spec/number-words.md`; `addrs-expand`, `xtask`, `fuzz/`,
`NOTICE`; #85, #87, #128.

## 2026-12-28 — Suffixes and elisions: added or made separable where people write them so

Context: phrases inside a token are found since #125, but the lists of suffixes and
elisions came from libpostal with gaps: Swedish `g.` was only "gata", Dutch `pln.`
was "plain", and `St. Olavs gate` did not match `St. Olavsgate` (#170).

Decision:

- **An abbreviation gives the form with the article too**, as a suffix and as a word
  of its own: Swedish `g.`, `v.`, `pl.`, `st.` and Norwegian `g.`, `gt.`. Swedish
  `gr.` (90 addresses as a suffix) is new for `gränd` and `gränden`, and `gränden` is
  new as a word of its own.
- **Danish `pl.`** is "plads" and "pladsen", which was missing (`pladsen` ends a word
  1,605 times). `pl.` is there 503 times, always as a word of its own; as a suffix
  (`Rådhuspl.`) it is added because no other word ends like that. **Danish `g.` is
  left out:** in 421,846 addresses it never stands for "gade" inside a word, and
  `opg.` is "opgang".
- **A suffix without its period** is listed only if words and names do not end like
  it:

  | | Added | Left out |
  | --- | --- | --- |
  | `de` | `str` | `pl` (the names Köppl, Riepl, Appl); `wg`, `stg`, `sdlg`, `mkt` (9 uses at most) |
  | `nl` | `str`, `wg`, `stwg`, `pln`, `sngl`, `ln` | `gr` (6 uses), `mkt`, `vlt` (at most 1) |
  | `af` | `str`, `wg`, `stwg`, `pln`, `sngl` | `ln` (209 of 275 are Lincoln) |
  | `sv` | `pl`, `gr` | `g` (`väg`, `torg`), `v` (Gustav, `hov`) |
  | `nb` | | `gt` (Bengt, `stengt`, `ungt`), `vn` (`havn`, `lufthavn`) |
  | `da` | `pl` | |

  An abbreviation that is new with its period needs the form without it too, if no word
  ends like it: with only `gr.`, `Skolgr. 5` and `Skolgr 5` would not match any more,
  and the same goes for Danish `pl.`. The five words in Swedish addresses that end in
  `gr` are all streets (`Aktörgr`), and none in Danish addresses ends in `pl`. The union
  BUPL keeps its name as typed too, because only two letters are left before `pl`.
  Dutch `stwg` has to come with `wg`, or `Naamsestwg` is `naamsest weg`. Dutch `ln`
  keeps the text as typed too, for foreign names (Köln, Lincoln).
- **A suffix is separable if both spellings of a street occur in one postcode**
  (place addresses and official streets together, number of streets):

  | | Now separable | Stays inseparable |
  | --- | --- | --- |
  | `nb` | `gate` 145, `gata` 21, `svingen` 3, `gaten` 2, `bakken` 2 | `park` 1 |
  | `sv` | `torg` 10, `gränd` 10 (and `gränden`), `plan` 7 | |
  | `is` | `vegur` 12, `gata` 7, `hlíð` 3, `braut` 3, `torg` 2, `gerði` 2, `stræti` 1 | |
  | `nl` | `park` 11, and 5 in Belgium | `berg` 2 |
  | `da` | `parken` 5 | `park` 0 |

  `stræti` is there as the word for "street"; Iceland has few addresses. **Danish
  `park`** ends a word 563 times and is a word of its own 476 times, but these are
  different places. **Dutch `park`** has more such streets than `singel` (8) and
  `hof` (4), which were separable already. Dutch `berg` and German `berg`, `burg` and
  `dorf` stay as they are: they mostly end names of places (`Hamburg`).
- **The Icelandic file of separable suffixes is ours** (`sources = ["addrs"]`).
  libpostal has no such file, so an entry of libpostal's cannot be moved there: L7
  wants the name of the upstream file, and C5 the file it was converted to. The
  entries are the plain words, written by us. libpostal's variants `hlio` and `geroi`
  (`ð` read as `o`) are therefore no longer found inside words. They are still found
  as whole words. `straeti`, `hlid` and `gerdi` are plain forms, which the build
  makes.
- **Elisions:** Catalan `d'`, `s'`, `n'`, as in the place addresses of the
  Catalan-speaking provinces (35,273, 1,367 and 376), Italian `l'`, `all'`, `nell'`,
  `sull'`, `coll'`, `un'`, `s'`, and Occitan `d'`. **Occitan `s'` and `n'` are left
  out:** in Catalan they are articles, in Occitan pronouns before a verb. None is in
  the addresses of the Val d'Aran, where `d'` is there 156 times.
- **`l'aquila` is a phrase of its own**, so its apostrophe is not the one of an
  elision. It has `l aquila` and `l' aquila` as variants.

Truncated at 100 variants, of 30,000 addresses of places with the name in front, on
the final dictionaries:

| | Before | After | Mean variants |
| --- | ---: | ---: | --- |
| Sweden (`sv`) | 2 | 3 | 4.77 → 4.95 |
| Norway (`nb`) | 1 | 1 | 3.55 → 3.88 |

Iceland (19,186 addresses) has none, with 2.95 → 3.88 variants. In Denmark, Germany,
Austria, Switzerland, the Netherlands, Belgium, Italy, Catalonia and South Africa the
number truncated did not change.

The street names in place addresses that are not spelled like an official street
(Overture addresses) of the same postcode, and how many share a variant with one:

| | Names | Before | After |
| --- | ---: | ---: | ---: |
| Netherlands | 29,207 | 6,323 | 6,642 |
| Norway | 15,795 | 1,216 | 1,465 |
| Denmark | 8,560 | 3,034 | 3,190 |
| Germany (a quarter of the postcodes) | 13,572 | 8,652 | 8,751 |
| Iceland | 1,750 | 114 | 136 |
| Catalan-speaking provinces of Spain | 115,297 | 4,598 | 4,618 |

868 are new, and 3 are lost. **Sweden and Italy are not in it:**
Overture has no official addresses for Sweden, and those for Italy have no postcodes.
Their entries, and those of `af` and `oc`, were checked only by pairs of spellings and
by truncation (`oc` only by pairs).

Known limits:

- The 3 lost are `Stationsplein Zuid-West` and `Stationsplein-ZW`, in three postcodes.
  `plein` is a suffix now, and an address has one form of the marks for all of them:
  see [Phrases inside a
  token](#2026-12-27--phrases-inside-a-token-rests-elisions-as-hyphens-the-number-sign).
- German `mstr` is "meister": `Friseurmstr` now gives `friseurmstrasse`, as
  `Friseurmstr.` did.
- Readings are sorted by their standard form, so the first variant of `Kungsg.` is
  `kungsgata`, although `gatan` is more common.
- Many common words are in no list yet, such as Dutch `dijk` and German `ring` (#175).
- `S. Antonio` and `Sant'Antonio` do not match (#174).

Affects: `dictionaries/`, `addrs-dict` and `addrs-expand` (tests); refines "Phrases
inside a token: rests, elisions as hyphens, the number sign"; #78, #87, #125, #170,
#174, #175.

## 2026-12-28 — Our own dictionary entries: when the text as typed stays too

Context: #141 adds common forms that libpostal's dictionaries lack or get wrong
(`đ.`, `пр-т`, `ถ.`, `서울시`). An abbreviation written out can also lose a match
that the text had before. The issue left open how to treat phrases of several
words that hide the abbreviation of the last one (`High Road` gave only `highroad`,
`High Rd` gives `high road`).

Decision:

- **A phrase of several words whose standard form is spelled otherwise is
  `also_literal`** if its last word is a street type: `High Road` gives `highroad`
  and `high road`. A test checks every such phrase of every language against each
  abbreviation of its last word, and lists the exceptions with their reason. A new
  phrase that fails it gets the mark, or the abbreviated phrase as a variant.
- **A short form that is a phrase by itself is `also_literal` too** (`shopping`
  for "shopping center"), or `shopping ctr` gives `shopping center center`.
- **Thai `ถ.` and `ซ.` are written with their period and kept as typed.** Without
  that, `ถ. สุขุมวิท` and `ถ.สุขุมวิท`, which match today, would not: they give
  `ถนน สุขุมวิท` and `ถนนสุขุมวิท`. `ต.`, `อ.` and `จ.` wait for the words of #22
  (#172).
- **Korean first-level regions have their current official names**, with the older
  and the short names as variants, all kept as typed: `서울시` still matches
  `Seoul-si`, and `광주시` is also a city in `경기도`. `광주광역시` and `전라남도` are
  both `전남광주통합특별시`, which they became on 1 July 2026. So there are 16.
- **Short forms with another common meaning are kept as typed:** Bulgarian `ет`
  (also a sole trader), Ukrainian `м-н` (also a shop), Vietnamese `đh` (before a
  number in 90 of 290 addresses, where it is probably a road).

Reason: counts in addresses of places (Overture 2026-11-18.0). `đ.` 96,103, `ถ.`
49,374, `ซ.` 14,611, `пр-кт` 3,356 and `пр-т` 2,778 in Russia, `서울시` 2,818. A short
Korean name comes before a city or district in 16,544 of 510,823 (`서울` 3,903,
`경기` 3,661). In a tenth of the addresses in six English-speaking countries,
`high road` is there 1,108 times, `high rd` 518 and `highroad` twice.

Listing `high rd` as a variant of `highroad` instead was rejected: every
abbreviation of every last word would need its own variant.

Truncated at 100 variants, of 30,000 addresses of places with the name in front:

| | Before | After | Mean variants |
| --- | ---: | ---: | --- |
| Canada (`en` and `fr`) | 269 | 269 | 12.84 → 12.85 |
| United States | 200 | 201 | 9.76 → 9.77 |
| Russia | 90 | 52 | 7.47 → 7.17 |
| United Kingdom | 24 | 24 | 3.96 → 3.97 |
| Korea | 0 | 0 | 4.56 → 5.30 |
| Ukraine | 0 | 0 | 4.94 → 4.93 |
| Vietnam | 0 | 0 | 3.67 → 3.87 |
| Thailand | 0 | 0 | 1.28 → 1.32 |

Known limits:

- `Highroad` and `High Rd` do not match.
- `ถ. สุขุมวิท` and `ถนนสุขุมวิท` do not match (#22).

Affects: `dictionaries/`, `addrs-expand` (tests); #22, #78, #141, #170, #171, #172.

## 2026-12-28 — Expansion: truncated only when a variant did not fit

Context: the fuzz target `expand` found a text with 16 variants at a limit of 61
that counted as truncated (#167). Expansion went through at most as many rounds of
combinations as the limit, and most of them repeated variants that were already
there. `A.` in that text had two choices, the phrase `a` and the text as typed, and
no variant keeps the period.

Decision:

- **`A.` and `a` are one choice**, the one as typed. This makes an existing rule
  hold: "A letter that is also a phrase still counts" ([Text forms in
  expansion](#2026-12-25--text-forms-in-expansion-as-typed-once-then-only-loose-marks),
  Initials). It failed where the canonical form of the phrase is the letter itself,
  because the canonical form has no period.
- **Only rounds that give no new variant are counted**, and expansion stops after
  1,000 of them in all. Otherwise it goes on until a variant does not fit or no
  combination is left. If it stops at the 1,000, `is_truncated` is set as well, so
  nothing is silent.
- **If the fuzz target ever gets to the 1,000**, its assertion fails (truncated,
  with fewer variants than the limit). That input shows another pair of choices that
  give the same text. Fix that pair. Do not raise the bound or loosen the assertion.

Effect on variants:

- `И.` is a phrase in Bulgarian and Russian ("and"), so `Е. И. Тотлебен` only gave
  `е и тотлебен`. It now gives `еи тотлебен` too, and matches `ЕИ Тотлебен`. In
  Slovak, `S. K. Neumanna` matches `SK Neumanna`.
- The first variant can change too: `A. B. O'Connor Rd` now starts with `ab o'connor
  road`, not `a b o'connor road`. `a b oconnor road` is still there.
- Of 155,000 place addresses from Overture (31 countries, 5,000 each), 21 have new
  variants and 7 lose some. Those that are gone are either mixtures (`we a` for
  `W. E. A.`) or have initials apart next to other marks as typed.

Reason: a higher limit on rounds alone is not enough. `m a.$1`, 14 times over, has 2
variants, and 3,000 rounds without a new one did not get through its combinations.
With one choice for `A.`, the most rounds without a new variant were:

| | Most |
| --- | --- |
| The 155,000 addresses, limit 100 | 36 |
| Every dictionary phrase, 5 and 14 times over, with 12 separators (431,808 texts), limit 100 | 46 |
| 1.3 million random mixtures of phrases, limits up to 400 | 128 |

No real address was wrongly truncated before: at a limit of 100, 137 of the 155,000
were, all of them rightly, and 136 are now. That the bound is out of reach is not
proven for every text. Two forms of one phrase of which one is the other repeated
(`x` and `x x`) would get there, and no dictionary has such a pair.

Affects: refines [Expansion: order, limit, and what is never
silent](#2026-12-23--expansion-order-limit-and-what-is-never-silent) and the Initials
rule; `addrs-expand`; #90, #167.

## 2026-12-27 — Phrases inside a token: rests, elisions as hyphens, the number sign

Context: phrase lookups start and end where tokens do, so `straße` in
`Hauptstraße`, `l'` in `l'Église` and `#` in `#5` were never found (#125).
libpostal looks up the longest prefix and suffix of each token and accepts any
rest of one character or more, which splits `Mgr.` into `m` and `gr.`
("gracht"). The issue left open how short a rest may be, whether lookup files
need another structure, what a period after a suffix does, and how expansion
writes what it finds.

Decision (lookup rules in full in [the dictionary
spec](../spec/dictionaries.md#phrases-inside-a-token)):

- **Lookup.** `find_inside` finds a suffix at the end of a token, and a prefix,
  an elision or the number sign at its start, in the lookup files as they are.
  Each possible start of a suffix is one walk from the root of the FST, which
  stops at the first byte that no key has. No new structure, no new
  `body_version`.
- **Rests.** A part is short when it has fewer letters than its canonical form,
  with or without a period, so a `str` without one (#170) is short too. The rest
  needs 3 letters after a short part of one letter (`Storg.`), 2 after any other
  prefix or suffix (`Austr.`, `Bygade`), a letter or digit after an elision, and
  anything after a number sign. A part of one letter, and a short one whose rest
  has two letters, may be literal: expansion keeps the text as typed as the last
  choice (`Weth.` gives `wet hof` and `weth`, `Distr.` gives `di strasse` and
  `distr`). Such a suffix counts only if no other fits: `Postwg.` is `post weg`,
  not `po steenweg`.
- **Prefix and suffix together.** With an inseparable suffix, the prefix is
  searched in the whole token, so `Oberdorf Str.` and `Oberdorfstr.` both give
  `ober dorf strasse`.
- **A period** after a suffix belongs to it, as after a phrase.
- **The rest is never looked up**, so `Oberst` never gives "straße". What
  follows a number sign is: `#PH`, `#STE 5`, `#BSMT` and `#N° 9` match `# PH`,
  `# STE 5`, `# BSMT` and `# N° 9`. A single letter after it counts only as the
  start of a longer phrase: `#C` is not "center".
- **Expansion, as typed.** A prefix or suffix stays joined to the rest
  (`Hauptstr.` gives `hauptstrasse`), the number sign gets a space (`#2f` gives
  `number 2f`), and an elision stays as typed (`l'eglise`).
- **Expansion, the second reading** (letters and digits apart): a separable
  suffix or a prefix is divided from the rest by a mark with the two loose forms
  of a hyphen: `haupt strasse`, `hauptstrasse`. An inseparable suffix stays
  joined (`Hambg.` gives `hamburg` and `hamberg`), except right after a prefix.
  A separable one stays joined too if the word with the suffix written out is a
  phrase: `Hoofdstr. 4B` gives `hoofdstraat 4 b`, as `Hoofdstraat 4 b` does.
- **The apostrophe of an elision is a hyphen too**, with the same choice for
  the whole address. `Rue de l'Hay-les-Roses 4B` now gives `rue de l hay les
  roses 4 b` where [Text forms in
  expansion](#2026-12-25--text-forms-in-expansion-as-typed-once-then-only-loose-marks)
  gave `rue de lhay les roses 4 b`, and still `rue de lhaylesroses 4 b`. So
  `l'Église` matches both `l Eglise` and `Leglise`.
- **The limit stays at 100.**

Reason, from distinct street names in Overture (DE AT CH NL BE DK NO FI IS LU),
counted in addresses:

| | Split | Text as typed kept too | Left out (rest too short) |
| --- | ---: | ---: | ---: |
| `de` | 13,214,649 | 3,070 (`Distr.` 1,751, `Gebr.`, `Geschw.`, `Austr.`) | 1,284 (`Kbg.`, `Iberg`, `Adorf`) |
| `nl` | 9,652,844 | 840 (`Weth.` 595, `Anth.`, `Alph.`) | 9,555 (`Mgr.` 6,826, `Th.` 1,248, `Joh.` 561) |
| `fi` | 3,352,252 | 0 | 8 |
| `da` | 2,896,692 | 135 (`Enev.`, `Stationsv.`) | 10,533 (`Åvej`, `Ågade`, `Åparken`, `Skrænten`) |
| `nb` | 2,204,212 | 128 (`Ludv.`) | 749 (`Åvegen`, `Valle`, `Ing.`, `Aug.`) |
| `is`, `gsw`, `lb` | 114,436 | 0 | 55 |

What is left out is mostly a person's title or name (`Mgr.`, `Th.`, `Joh.`,
`Ing.`, `Aug.`), and in Danish and Norwegian the one-letter words `å` and `ø`.
What is kept as typed is mostly a word that is not a street (`Distr.`,
`Gebr.`, `Weth.`), which then still matches as it was written. Overture mostly
spells names out, so low counts for abbreviations do not show that people do
not type them.

The limit was measured on Overture places with the place name in front (915,078
addresses, 31 countries, up to 30,000 each, region codes without the country
prefix). This sample is not the one of [Text forms in
expansion](#2026-12-25--text-forms-in-expansion-as-typed-once-then-only-loose-marks):
Canada is at 0.82 % on main here, 0.91 % there. Truncation at 100 is unchanged
in Canada (245 of 30,000) and the United States (207), 0.04 % in Germany (0.02 %
before) and 0.092 % of all (0.090 %); Colombia stays at 8. That is the reason
for 100.

153,929 pairs of spellings were made by changing only what this issue adds: a
suffix short or in full, joined or apart (apart only if it is separable), `#5`
or `# 5`, and an elision with an apostrophe, a space or nothing. 150,883 shared
no variant before, 3,472 now, at a limit of 100 (3,468 at 200, 3,467 without a
limit). Only 1,614 pairs are from Canada and the United States, so they say
little about the limit.

- **The text as typed** costs nothing measurable.
- **Two loose forms** for elisions, prefixes and separable suffixes: with one
  form, 4,169 more pairs share no variant. About 4,100 of them are elisions in
  France, Luxembourg, Italy, Portugal and Brazil; 66 are prefixes and suffixes
  in Austria, Belgium, Switzerland, Germany and the Netherlands. The forms for
  prefixes and suffixes are there mainly because an address must match its own
  variants: `Dr.-Karl-Renner-Str.` without hyphens gives
  `doktorkarlrennerstraße`, which, with only the divided form, gives only
  `doktorkarlrenner straße` and no longer meets its address.
- **Looking up what follows a number sign** took the Colombian pairs that share
  no variant from 115 to 0, and left truncation in the United States, Canada
  and Colombia as it was.

A new structure for suffixes (keys read backwards) was rejected: it would need a
new `body_version`, and a walk from each start of the token costs about as much
per byte as finding phrases.

Known limits:

- A rest of one letter is too short: `Åvej` and `Å Vej` do not match.
- The rest after a prefix, a suffix or an elision is never looked up: `l'Av.
  Foch` does not give "avenue".
- An inseparable suffix typed apart does not match it joined: this is most of
  the 3,472 pairs. Norwegian `gate` and `gata` alone are 2,070 (`St. Olavs
  gate` and `St. Olavsg.`), then Swedish `torg`, Icelandic suffixes (151 of 347
  pairs), German `berg` and `dorf`, and Dutch and Danish `park`. The lists
  change in #170.
- The pairs are made from our own dictionaries, so they cannot show what these
  lack: Swedish `Kungsg.` gives `kungsgata`, not `kungsgatan`, and `Sveav.`
  gives `sveaväg`, not `sveavägen`; Norwegian `Storgt.` does not give
  `storgaten` (#170).
- `Friedhofstraße` and `Friedhof Straße` match by themselves, but not when
  another word of the address has a prefix, a suffix or a hyphen (`Tierarzt
  Oberlaa, Friedhofstraße 19`): one form of the marks for the whole address.
- Elisions with different marks in one address (`d'Industrie d Ajaccio`) do
  not match one with the same mark for all.
- A word that ends like a suffix is split too: `Bischof` also gives `bisc hof`.

Affects: [docs/spec/dictionaries.md](../spec/dictionaries.md) (Phrase lookups,
Phrases inside a token), [plan.md](plan.md#normalization-expansion-and-language-detection)
(Dictionary outputs and Expansion rows); refines "Text forms in expansion: as
typed once, then only loose marks"; `addrs-dict`, `addrs-expand`; #78, #87,
#141.

## 2026-12-27 — One pinned Rust version, in rust-toolchain.toml

Context: every CI job installed the latest stable Rust. Rust 1.101.0
(22 December 2026) flagged three lines in `addrs-eval` that had not changed,
so clippy failed on #146 until #147 fixed them, while clippy passed locally
on 1.100.1. A new Rust release could make any pull request fail for reasons
unrelated to it, and local results did not predict CI.

Decision:

- **One exact version, `1.101.0`, in `rust-toolchain.toml`,** with the
  `minimal` profile and the components `clippy`, `rustfmt` and `rust-src`
  (rust-analyzer needs it; listing it here means it is there again after
  every version bump). rustup reads the file, so local work uses this version
  in the repository without any setup.
- **The file is the only place the version is written.** The six CI jobs
  that need Rust (`fmt`, `clippy`, `test` and `cuda` in `ci.yml`; `clippy`
  and `test` in `macos.yml`) install it with
  `rustup toolchain install --no-self-update`, which with no toolchain named
  installs the one the file sets, and then print `rustc --version`. The
  `deny` job needs no step: `cargo-deny-action` runs `rustup show` or
  `rustup toolchain install` in its container, which reads the same file.
- **Dependabot raises the version** (`rust-toolchain` ecosystem, weekly on
  Monday, 7-day cooldown; see "Weekly grouped dependency updates"). New
  clippy lints or warnings that the new version brings are fixed in that
  Dependabot PR, before it merges, never in an unrelated one.
- **Fuzzing stays on nightly.** `cargo +nightly fuzz` overrides the file, as
  libFuzzer needs; `cargo +nightly fuzz build` was checked after the change.

Reason: a pinned version makes a new Rust release a change of its own, with
its own PR and CI run, instead of a failure that appears on whichever PR runs
next. One place means nothing to keep in step, so no check is needed for
copies that differ. `dtolnay/rust-toolchain`, used before, does not read
`rust-toolchain.toml`, so keeping it would have meant writing the version in
each workflow as well, plus a check that all copies agree. Keeping
`stable` and fixing lints as they came was rejected: that is how #146 failed.

Affects: `rust-toolchain.toml`, `.github/workflows/ci.yml`,
`.github/workflows/macos.yml`, `.github/dependabot.yml`,
[plan.md](plan.md) ("Workspace layout and conventions" → Conventions,
"Language and lints"), `fuzz/README.md`; #146, #147, #148.

## 2026-12-25 — Text forms in expansion: as typed once, then only loose marks

Context: #129 adds the forms of what is in no phrase: punctuation, hyphens,
apostrophes, initials, slashes, letters with digits, and case. The issue left
open how the forms combine, and several rules for hyphens, slashes and letters.

### How the forms combine

Decision:

- **As typed, then loose.** The first combination of phrases is given with its
  marks as they were typed. All else has only loose marks: letters and digits are
  apart, apostrophes and the `·` of `Paral·lel` are gone, and slashes between
  numbers are spaces.
- **Three kinds keep two loose forms:** hyphens (a space, or removed), initials
  (`a b`, `ab`) and hyphens with spaces around them between numbers (`12-14`,
  `12 14`). No single form is where all ways to write them meet: `12-14` never
  becomes `12 14`, and `AB` never becomes `a b`.
- **One choice for the whole address.** All hyphens of a variant have the same
  form, those that transliteration adds included. A hyphen that always stays
  (`209-1`) does not decide for them.
- **Mixtures are left out**, and so are typed marks in all but the first
  combination. `Rue de l'Hay-les-Roses 4B` gives `rue de l'hay-les-roses 4b`,
  `rue de lhay les roses 4 b` and `rue de lhaylesroses 4 b`, but not `rue de l'hay
  les roses 4b`. `4B Main St` gives `4 b main saint`, but not `4b main saint`.
- **Order.** All forms of one combination come before the next combination. The
  loosest form comes right after the one as typed, so that a low limit does not cut
  it off: that is where two spellings meet.
- **`is_truncated`** means cut off by the limit. The forms left out here on purpose
  do not count.
- **The limit stays at 100.**

Reason: two ways to write an address meet in the loose forms, whatever marks each
of them has, so the mixtures only use up the limit. A third of the addresses with a
hyphen between letters (32,269 of 101,680) have more than one: with a form for each
there would be 9 to 243. Share of addresses truncated, with the name of the place in
front (904,323 addresses, 31 countries, up to 30,000 each):

| | Canada | United States | India | All |
| --- | ---: | ---: | ---: | ---: |
| Before | 0.35 % | 0.59 % | 0.17 % | 0.05 % |
| All mixtures | 4.27 % | 0.98 % | 0.68 % | 0.27 % |
| As typed for every combination, then loose | 1.57 % | 0.94 % | 0.50 % | 0.15 % |
| **As typed for the first only, then loose** | 0.91 % | 0.69 % | 0.24 % | 0.09 % |
| The same with a limit of 200 | 0.30 % | 0.21 % | 0.10 % | 0.03 % |

Every other country is below 0.3 %. The aim was at most 1 % in any country. Leaving out
only the mixtures of kept and loose marks was measured too, on addresses without
names: 1.40 % of the Canadian ones, against 1.62 % with all mixtures and 0.29 % as
decided. Canada is highest because it is expanded in two languages and nearly every
postcode is split.

**On the sample of #75** (38,447 addresses, [Expansion: order, limit, and what is
never silent](#2026-12-23--expansion-order-limit-and-what-is-never-silent)), the
shares are higher: 3.60 % in Canada (0.80 % before), 1.80 % in the United States
(0.67 %), 1.07 % in India (0.47 %), 0.31 % of all (0.09 %). It has Overture's codes
for regions, such as `US-CA`, which add a hyphen and two ambiguous words to every
address. People do not type them, so the table above has `CA` instead, and is the
one to judge by.

**What it costs in matches.**

- Of 201,454 addresses with names, typed again with their hyphens, apostrophes,
  slashes, ranges and spaces next to digits changed at random, 198,757 share a
  variant with the original, against 198,710 with all mixtures, which are cut off
  more often.
- That test changes no words. So a random variant of each address in the sample of
  #75, from an expansion without a limit, was taken as its second spelling. 93 of
  38,447 pairs share no variant at a limit of 100, 85 at 200, and 82 without a limit.
  So the limit costs 11 of 38,447.

### Rules

- **Hyphens and dashes** (U+2010 to U+2015, the minus sign, all widths) are one
  mark.
  - One **stays** if the tokens on both sides have a digit (`12-14`, `12A-14B`), so a
    range never becomes one number, and next to a script without spaces
    (`7樓-4`).
  - Any other between two words has the three forms, also between a letter and a
    digit (`B-1050`).
  - **Removed, it leaves a space where the text would be split anyway**: between a
    letter and a digit (`HWY-1`), and between a number and a single letter (`4-B`).
    `hwy1` is no loose form of `HWY1`, so the two would not meet there. This is
    decided after transliteration: `5-я` is `5-ya`, and `5ya` stays whole.
  - **With a space on one side or both, between two numbers**, it is a range or
    divides two parts: `23 - 25` is mostly a range in Europe, and `335 - 105` in
    Brazil a house number and an apartment. It is in 3,486 of 3.4 million
    addresses.
  - Next to a word for a floor, before or after the number, it is a **minus** and
    stays: `level -1`, `-1. OG`. libpostal also gives `level 1`, which is another
    floor.
- **Letters with digits** are split at every change, with two exceptions: a number
  with two letters or more (`25th`; since #78, only
  [ordinals](#2026-12-28--numbers-written-as-words-everything-meets-in-the-bare-number)),
  and map codes (`F8M7+C9`). Phrases are
  looked up in the split text, except for some single letters:
  - **Right after a number, only in English, and only N, E, S and W.** In 200,000
    addresses of the United States and Canada, 77 % of these letters are A or B, and
    12 % C or D, which libpostal turns into `12 center`. The 6 % with N, E, S or W
    are often directions (`214E Hemlock Ln`). The category `directionals` alone
    is not enough: it also has `c` for "center" (en, fr, da), Turkish `b` and `d`,
    Hungarian `d` and `e`, and French `e`, which would make `3e étage` an "est".
  - **Never in a token that changes more than once**, which is mostly a postcode or
    another code: `L5B 3N4` would give "lane", "level", "left" and "north". Two
    letters or more are still looked up: `Apt4B` gives `apartment 4 b`.
- **Slashes** next to a letter are spaces (`9/A`). Between two numbers they stay in
  the form as typed, and are spaces in the loose ones, so `U3/25 Smith St` and
  `Unit 3, 25 Smith St` match. **`1/2` is a fraction only right after a number**
  (`12 1/2`), wherever it stands, and is never split then. Elsewhere it is mostly a
  unit and a number, or a building and an apartment (`Unit 1/2 Forge Pl`,
  `Kauppakatu 36 A 1/3`): 1,627 addresses, against 138 with a number before it.
- **Initials** are single letters with a period after each, with or without spaces
  between them. A letter that is also a phrase still counts: `E. B. White`.
- **Punctuation and symbols** are dropped and leave a space, except `& + @ # %`,
  periods in numbers, and characters that stand for letters (`№`). `°` after a letter
  or a digit is written `º`: 3,937 addresses have the first and 10,606 the
  second.
- **A colon between letters** is a space, and the words on both sides are looked up
  too: Turkish `D:B` gives `daire b` (1.6 % of the Turkish addresses). `S:t` is still
  found whole.
- **A middle dot between two letters** stays in the form as typed and is removed in
  the loose ones, for Catalan (`Paral·lel`) and for what our own transliteration
  writes (`Sovet·skaya`). This was added after the test with random variants above,
  and took its misses from 163 to 93. That is mostly because the second spellings in
  that test include our own transliterations: people rarely type the dot. In the
  sample of #75, only two of 38,447 addresses have it between letters outside Chinese
  and Japanese.
- **Turkish and Azerbaijani `I`** becomes `ı`.
- An address of nothing but punctuation has no variants.

Known limits:

- A space inside only one end of a range: `H3-H5` and `H3-H 5`.
- `½` against `1/2` when the right reading is not the first, as in `½ Doctor Smith Dr`
  and `1/2 Dr Smith Dr`: only the form as typed has `1/2` for the second, and only the
  first combination has that form.
- A number with two letters or more stays whole, so `28B-C` and `28BC` do not match,
  nor `4H-yhdistys` and `4Hyhdistys`. (They do since #78.)
- Where a middle dot divides words, it does not match a space: `Café·Bar` and
  `Café Bar`, or Korean `금호·옥수` and `금호 옥수` (#164).
- `12/14` and `12-14`; `O' Connell` and `OConnell`; Swedish `Gustav III:s` gives
  `iii s`.
- An address with hyphens both as spaces and left out (`Champselysees, Saint Denis`)
  does not match one with all of them.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Expansion row); refines "Expansion: order, limit, and what is never silent";
`addrs-expand`, `addrs-core` (`is_typed_apostrophe`), `fuzz/`; #78, #87, #125, #143,
#163, #164.

## 2026-12-25 — Tokenizer: every character typed for an apostrophe stays inside a word

Context: UAX #29 joins letters across `'`, `‘` and `’`, but not across the
backtick or `´`, so ``O`Connell`` and `L´Hospitalet` were three tokens each
(#136). The match form writes all of these as `'`.

Decision: the backtick, `´` (U+00B4), `‛` (U+201B), `′` (U+2032) and the
full-width backtick (U+FF40) stay inside a word when they stand between two
letters. So do U+1FEF and U+1FFD, the canonical equivalents of the first two. At
the start or the end of a word, doubled, or next to a digit, each is a token of
its own, as before. With this, every character that the match form writes as `'`
joins two letters; a test goes through all of them.

Before the segmenter sees the text, each of these characters is replaced by one
of UAX #29's class `MidLetter` with as many bytes (`:`, U+00B7 or U+2027), so the
boundaries hold for the text itself.

Reason: between two letters they are nearly always apostrophes. In Overture
2026-11-18.0, rows with one between two letters:

| | Backtick | `´` | `′` | `‛` |
| --- | --- | --- | --- | --- |
| Addresses of places | 1,365 | 1,631 | 8 | 0 |
| Names of places | 4,179 | 15,191 | 34 | 2 |
| Streets of addresses | 2,580 | 1,499 | 0 | 0 |
| Names of divisions | 146 | 90 | 1 | 0 |

All of those with `′` and `‛` are apostrophes (`Via dell′Edilizia`). After a digit,
`′` is mostly minutes or feet, which the rule leaves alone. libpostal joins the
backtick and `´`, but also at the edges of a word (`` `Main` `` with both backticks)
and to digits (``5`B``), and does not join `‛` and `′`. Joining the pieces after the
segmenter was rejected: that would repeat what UAX #29 does with marks and
invisible characters.

Effect on expansion:

- **Gain:** ``O`Connell St`` no longer gives ``office`connell street``, from an `O`
  taken for a word.
- **Loss until #129:** ``12 rue d`Artois`` and `12 rue d'Artois` share no variant,
  and neither do ``Via dell`Edilizia`` and `Via dell'Edilizia`. Before, `d'` was found
  as a phrase in the first and written with `'`. Plain ASCII leaves the backtick as it
  is, so nothing else joins them. `d´Artois` still matches, because plain ASCII
  writes `´` as `'`. #129 has to treat all these characters as one apostrophe.

Known limit: a few texts have a backtick between two words instead of a space
(``Glencoe`Road``). They are one token, as they would be with `'`.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Tokenizer row); refines "Tokenizer rules: join only what is never two parts";
`addrs-core`; #125, #129.

## 2026-12-25 — Pinyin in words: a name, and the generic word after it

Context: the Han table wrote every syllable apart (`běi jīng shì cháo yáng qū`),
and libpostal joins them all (`běijīngshìcháoyángqū`). Hardly any name is typed
either way (#157).

Decision: `crates/addrs-translit/src/pinyin.rs` finds where words start, and the
table writes a space only there: `běijīng shì cháoyáng qū jiànguó lù 88 hào`. This
replaces the form with every syllable apart.

1. **Generic words** (`市 区 县 镇 乡 村 路 街 大道 街道 社区 …`, Simplified and
   Traditional) end a name, and are words of their own.
2. **Another generic word directly after one** makes the first part of the name:
   `zhàocūn zhèn`, `zhōngshānlù jiēdào`. Not so after a province, city,
   county or district with a name of two characters or more, if more text follows:
   `sūzhōu shì zhènhú jiēdào`. Words that often start a name, such as `公园` and
   `花园`, never join what is before them.
3. **Directions and numerals** between a name of two characters or more and a road
   are words: `qìngchūn dōng lù`, `zhōngshān běi yī lù`. After one character they
   are part of the name: `chéngdōng lù`.
4. **`村`** after one character is joined (`zhàocūn`: 36 of 46 names in the tuning
   half). After two or more it is a word, also before a direction and a road:
   `lóngtián cūn běi èr lù`. `中关村` is a fixed name, never split, like `景德镇`:
   `zhōngguāncūn nán dàjiē`, `zhōngguāncūn ruǎnjiànyuán`. A rule that made any `村`
   part of the name before a direction and a road was tried and dropped. In the
   addresses of places in China and Taiwan it was right 56 times, but 53 of these
   are `中关村`. For all other villages it was right 3 times and wrong 22 times.
5. **`道`, `里` and `线`** count only after two characters, and only where the Han
   text ends or a number follows: `jièyuán xī dào`, but `xīncūn jiēdào` and
   `sānlǐtún lù`.
6. **Ethnic groups** are words before `自治区`, `自治州`, `自治县`, `乡`, `镇`, `村` and
   `区`: `éshān yízú zìzhìxiàn`. Before the first three, `维吾尔 蒙古 哈萨克 柯尔克孜
   塔吉克 锡伯` count without `族` too: `xīnjiāng wéiwú’ěr zìzhìqū`. `内蒙古` is one word.
7. **Units after a number** are words: `3 hào lóu`, `sān duàn shí hào`.
8. **An apostrophe** goes before a, o and e inside a word: `xī’ān shì`. It is one of
   the marks that `transliterate_both` takes out, so expansion gives `xian shi` too.
   People typed it in 250 of the 345 divisions of the tuning half that need one,
   and in 17 of 23 roads.
9. **`省道 县道 乡道 村道 大院`** are two words, because the dictionary makes `shěng
   dào` of both `shengdao` and `sheng dao`. Other generic words are joined, also as
   in the dictionary (`dàdào`, `hútòng`).

**The list is in Rust**, not in `dictionaries/zh`: the rules need the kind of each
word and the breaks inside it, and the dictionary has neither, nor words such as
`社区` and `开发区`. A test in `addrs-expand` compares the two, for each phrase alone,
and for street types and qualifiers after a name too. Exceptions: `弄`, which the
table reads as lòng and the dictionary as nòng, and `段` and `鄰`, which come after a
number.

**Counts.** Whole names in Overture 2026-11-18.0 with the same words as the pinyin
there, without tones, capitals and apostrophes, each name with its pinyin counted
once. The names were split in two by a hash. The rules were tuned on one half, and
this is the other. #19 had looked at some names of both halves.

| | Divisions (17,353) | Roads (1,690) |
| --- | ---: | ---: |
| Every syllable apart | 995 (5.7 %) | 207 (12.2 %) |
| Everything joined, as libpostal does | 1,099 (6.3 %) | 44 (2.6 %) |
| These rules | 15,605 (89.9 %) | 1,086 (64.3 %) |
| These rules, `Donglu` and `Dong Lu` counted as the same | 89.9 % | 71.0 % |
| Letters are right, whatever the spaces | 96.2 % | 92.3 % |

On the tuning half it is 89.5 % and 61.9 %. The first count on the other half gave
15,604 and 1,087. Two mistakes were fixed after it, found by the test against the
dictionary and in the tuning half: `大街` and `高新区` without a name before them.
Leaving out the rule for `村` (4.) cost one road.

Of the names in the other half that are missed although their letters are right,
908 divisions and 206 roads are typed with every syllable apart.

**Whole addresses**: 28,128 chains of a province down to a town or neighborhood,
with a road at the end, written without spaces. Every break between two names is
kept in 99.7 % of them.

**`Dong Lu`, not `Donglu`.** Road names are split: 136 against 99 in the tuning
half. Latin addresses of places in China are not: 398 against 49. The dictionary can
make both the same (#171).

Known limits:

- **Spaces inside a name** are not found: `Tonghui He Binhe Nan Lu`.
- **Words outside the list** are joined to what is next to them: `běimèngzhōngxīn
  shèqū`, `yǔzhōngshān lù` for `与中山路`.
- **A generic word inside a name** ends it, if it is not at its start: `谢旗营镇` is
  `xiè qí yíng zhèn`, `西乡塘区` `xī xiāng táng qū`.
- **A city with a name of one character** is not split from what follows: `芒市`, `冷市`.
- **A reading that matches across two words** also hides the break: `学校长安校区` is
  read with `校长` (`xuéxiàozhǎng’ānxiào qū`).
- **`Donglu`, `Da Dao` and `Da Jie`** don't match until the dictionary has them (#171).

**Speed**: the step makes Han slower, from 0.5 to 0.8 of libpostal's time per
character on the laptop, which is not a baseline. The desktop run for #19 has to
come after this change.

Reason: the forms are for matching what people type. A second form with every
syllable apart would find 5 % more divisions and 12 % more roads, but takes a place in
the limit on variants for every address.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Transliteration row); `addrs-translit` (`pinyin`, table engine, `route`),
`addrs-expand` (tests); #19, #129, #141.

## 2026-12-25 — Hangul: Revised Romanization, with a hyphen before units

Context: #20 gives Korean addresses a transliterated form. ICU4X and libpostal go
letter by letter (`종로구` is `jonglogu`, `테헤란로` `tehelanlo`), so neither is a
reference. libpostal also loses the last digit of `세종대로 110` (`sejongdaelo 11`). The reference is the standard itself, and the official Latin names in
Overture.

Decision: `crates/addrs-translit/src/hangul.rs`, a Rust function behind the routing
of #68, for every language and country.

1. **Sound changes** between the syllables of a word are written: `jongno`,
   `sillim`, `wangsimni`. As the standard says for nouns, `ㄱ`, `ㄷ` and `ㅂ` keep the
   `h` after them (`mukho`), and tense sounds are not written (`apgujeong`). So the
   known limitation that #20 allowed a first version is not needed.
2. **Units have a hyphen**, and no sound changes across it: `si gun gu eup myeon ri
   dong`, `ro daero gil`, and the provinces in `do`. `teheran-ro`, not `teherallo`.
   One syllable before `대로` is the road of a place in `대`: `hadae-ro` (277 roads
   to 1).
3. **Before a number**, a road is a unit (`dunnae-ro 15-gil`), and a village or dong
   is part of the name of the road (`seojungni 4-gil`, `myeongdong 10-gil`). Before
   `가`, the road is part of the name too: `jongno 3-ga`, `sinmunno 2-ga`.
4. **`종로`** is `jong-ro`, its official name as a road, alone and before a building
   or a side street. It is `jongno` in `종로구` and `종로3가`.
5. **After a number**, `길 로 대로 동 호 가 리 구` have a hyphen (`15-gil`,
   `101-dong`), and other text is joined (`147beon-gil`, `5cheung`). A unit that
   stands alone after a number and a space reads as if joined: `세종대로 14 길` is
   `세종대로14길`. That holds for `번길`, `번지` and `층` too (`5 층` is in 999 of the
   addresses below). After a Latin letter it is `A-dong`.
6. Spaces next to numbers, letters and punctuation as for [Han](#2026-12-25--han-table-cldrs-readings-with-our-own-for-addresses).

**Until #129, Hangul only matches Latin that is typed with the hyphen.** `종로구`
shares a variant with `Jongno-gu`, not with `Jongno gu` or `Jongnogu`. The rules of
#129 see the text before transliteration, so they need an addition for these
hyphens (comment there). `-` is not one of the marks that `transliterate_both`
takes out: the kana table writes `ー` as `-`, and `5ー7ー1` would become `571`. In
the Latin addresses of places in Korea, `-gu` is in 3,675, `gu` joined to the name
in 1,111, and after a space in 222.

**Official names** (Overture 2026-11-18.0) with the same letters, without capitals,
spaces, hyphens and additions such as `(il)`. The rules were tuned on one half of
the names, and this is the other half. Only the groups of ordinary words (below)
were checked against all of them. Divisions are those whose Latin name has the unit.

| | Divisions (6,058) | Roads (38,165) |
| --- | ---: | ---: |
| libpostal's `hangul-latin` | 29.9 % | 18.6 % |
| Each syllable by itself | 93.2 % | 91.3 % |
| These rules | 98.4 % | 97.3 % |
| These rules, spaces and hyphens the same too | 95.6 % | 96.4 % |

**Ordinary words that end like a unit** (`입구`, `관리`, `베이커리`) have no hyphen.
The names above can't show these, because nearly all of them end in a real unit.
The lists are in `ordinary`, in three groups:

- whole words: `도시`, `장군`, `대구`
- words that also end compounds of two more syllables: `카페거리`, `개인택시`. After
  one syllable, real names end in them: `평택시`, `분당구`, and the village `의관리`
- words that are ordinary at the end of any word: `출입구`, `아트갤러리`

`가` is a unit only after a number, so `상가`, `요가` and `명가` need no entry. `도` is
one only in the names of provinces, so `지하도` and `강화도` need none either. The words
come from general knowledge, and were written down before any names of businesses
were looked at. Overture then decided only the group of a word, and removed 16
that are more often a village or a dong in addresses, such as `이동`, `중동` and `정리`.

The words of two or more syllables that end like a unit, no number after them, in
places in Korea:

| | Names of businesses (463,417) | Addresses (335,310) |
| --- | ---: | ---: |
| Words that end like a unit | 35,828 | 247,201 |
| Split by the rules as first planned, almost without a list | 34,922 | 221,161 |
| Split now | 16,080 | 217,916 |
| Of 300 of these, picked at random and checked by hand, split wrongly | 179 (60 %) | 0 |

So about 9,600 words in names of businesses still have a wrong hyphen (between
8,700 and 10,500), against some 28,000 with the rules as first planned. In 35 of
the 179 the letters are wrong too (`aesyul-ri`, not `aesyulli`), in the others only
the hyphen. None of 150 words left whole, for either column, should have been split.

What is still missed, with the number of times in the names:

- **Brands**: `투다리` 183, `애슐리` 132, `유니클로` 97, `이니스프리` 48, `모닝글로리` 26.
- **Foreign words and names** in `리`, `로` and `시`: `삿뽀로` 43, `야키토리` 21,
  `코인워시` 19, `돈부리` 18, `스시로` 12.
- **Korean words** without an entry: `닭한마리` 35, `체대입시` 29, `알파문구` 23,
  `용우동` 20, `막걸리` 15, `코끼리` 14. They were seen in the count, so they were not
  added.

Other known limits:

- **Loanwords** have an official spelling of their own: `디지털로` is `Digital-ro`, not
  `dijiteol-ro`. They are the most common mismatch in roads (#159, now
  [in a list](#2026-12-29--korean-loanwords-their-own-spelling-with-a-space)).
- **A sound added between two words** is not written: `학여울` is `hagyeoul`, officially
  `Hangnyeoul`.
- **A road and more in one word** is read as one name: `경춘로양골2길` is
  `gyeongchulloyanggol 2-gil`. In text without spaces, only the last unit has a
  hyphen: `서울시강남구테헤란로`.
- **Villages named like a word** in the lists have no hyphen: `관리`, `거리`, `오리`.
- **Single letters** (`ㄱ동`) have no reading, so the text has no form. `㈜` stays as
  it is.
- Some official names don't follow the standard: `Yakmok-myeon`, where the rules
  give `yangmok-myeon`.

Reason: the forms are for matching what people type, and in Korean addresses that is
mostly the official spelling with its hyphens. Rules across syllables look at both
sides and at the word, which the conditions of a table do not.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Transliteration row, unchanged); `addrs-translit` (`hangul`, `route`),
`addrs-eval` (`translit-speed`), `fuzz/`; #75, #90, #129, #159.

## 2026-12-25 — Han table: CLDR's readings, with our own for addresses

Context: #19 gives Chinese addresses a transliterated form, with
`crates/addrs-translit/tables/han.toml`. When it applies was decided in
[Transliteration tables](#2026-12-23--transliteration-tables-toml-compiled-into-the-crate-one-routing-interface):
never for Japanese, Hong Kong or Macau.

Decision:

1. **CLDR's readings** are those of its general Han-Latin rules
   (`und-Latn-t-und-hans` in ICU4X, Unicode-3.0), one for each of 44,545
   characters, Simplified and Traditional. `examples/han_readings.rs` prints them,
   and a test compares them with ICU4X.
2. **Our own readings** take their place for 26 characters (`长` cháng, `都` dū,
   `重` chóng, `幢` zhuàng, `弄` lòng), and there are 143 words, counting Simplified
   and Traditional apart (`厦门` xià mén, `银行` yín háng, `单县` shàn xiàn). Some of
   them put CLDR's reading back where ours is wrong: `重工` zhòng gōng, `校长` xiào
   zhǎng, `收藏` shōu cáng, `大埔县` dà bù xiàn. They are in `[letters]`, and CLDR's
   in `[readings]`. A character in both, or twice in `[readings]`, is a build
   error. A test fails if a character of ours no longer differs from ICU4X, or if a
   word is what its characters give anyway.
3. **No surname rule.** CLDR's variant for names reads the first character of a
   text as a surname (`区` as ōu, `华` as huà). A place name does not start with one
   more often than not.
4. **Syllables are written apart** (`běi jīng shì`), as in ICU4X. A table says so
   with `spaced = true`. Since #157 they are joined into
   [words](#2026-12-25--pinyin-in-words-a-name-and-the-generic-word-after-it).
5. **Spaces next to numbers, letters and punctuation**, where ICU4X has them only
   in part: `jiàn guó lù 88 hào`, not `jiàn guó lù88 hào`. The rules are in
   `crates/addrs-translit/tables/README.md`.

**How our readings were chosen.** From general knowledge: a list of about 700 common
address words, provinces, cities, districts of Taiwan and well-known places with an
irregular reading was written down with its readings, and what CLDR's rules gave
otherwise became an entry. Overture was not a source of entries, only a check of
the result. The list is not blind, though: before it was written, mismatches between
CLDR and the pinyin in Overture had been seen, among them `长`, `都`, `地`, `佛`, `埔`,
`勒`, `咀`, `藏`, `重`, `兴`, `任`, `仔`, `什`, `卜`, `翟`, `更`, `单县`, `泌阳`, `浚县`,
`枞阳`, `涡阳`, `蚌埠`, `乐清`, `无为`, `犍为`, `闵行` and `畜牧`. So the counts below
flatter it a little.

The words that put CLDR's reading back were chosen the same way, by going through
the 26 characters. Then addresses and names of places in Overture were searched for
each of them, for places where it is only the end of one word and the start of the
next. So `院长`, `市长`, `区长` and the like have no entry: they are in
`学院|长安校区` and `市|长安路`. `重機` has one, although two of the 516 texts that have
it are `三重機車行`, a shop in Sanchong. `厦禾` and `莘松路` were added because they came
out wrong in the addresses of a test.

Whole names that are the same as the pinyin in Overture 2026-11-18.0, without tones
and spaces, each name with its pinyin counted once:

| | Divisions (34,633) | Roads (3,331) |
| --- | ---: | ---: |
| CLDR's readings | 94.0 % | 89.5 % |
| With our characters | 96.0 % | 90.8 % |
| With our words too | 96.1 % | 90.9 % |

**libpostal**'s `han-latin` has CLDR's general rules too, and joins all syllables:
`cháoyángqūjiànguólù88hào`, and `zhǎngānjiē` for `长安街`. Its rule for `重庆` is
broken: that text comes out unchanged, and `重庆市` as `qìngqìngshì`. So
`translit-speed` leaves out samples with `重庆`.

Known limits:

- **One reading for a character** outside the words. `堡` can be bǎo, bǔ or pù, `圩`
  wéi or xū, `陂` pí (`黄陂`) or bēi, `泊` pō or bó, `涌` yǒng or chōng, `朝` cháo or
  zhāo, `莘` shēn or xīn (in Shanghai). `行` is háng in `车行`, `重` zhòng in `重汽`, and `长` zhǎng in `院长` and
  `市长`: as words, these would match in `车行道`, `三重汽車` and `市长安路`.
- **A word can match across two words**: `三重機車行` is read `sān zhòng jī chē xíng`.
- **Names that are also part of other words** have an entry only with `县`, `市` or
  `区`: `东阿县`, `乐亭县`, `江干区`, `丽水市`, `天台县`, `大城县`, `六合区`, `六安市`.
  `山东阿` would match `东阿`. `华山` has none, because of `九华山`.
- **Taiwan's own standard** reads some characters otherwise (`弄` nòng, `幢` chuáng,
  `柏` bó). There is one table for both.
- `々` has no reading, so the text has no form. ICU4X writes `⓶`, a placeholder of its
  own rules. The same goes for `ㄧ` (Bopomofo), which is typed for `一` 303 times in
  902,730 addresses of places in China and Taiwan, and for a few rare characters.
- Until words are joined (#157), hardly any form is what people type: 5.7 % of the divisions
  and 12.4 % of the roads above.

**The first call takes longer, in every language**, because all tables are opened
then: about 1.7 ms instead of 0.23 ms on the laptop, for Russian text as well. #133
is to open each table only when it is needed.

Reason: the names variant of CLDR has better readings for a few characters (`长`), but
only in Simplified, so `長安` was `zhǎng ān`. `長` is 5,210 times in the addresses of
places in Taiwan. Its rule for surnames does more harm than good in addresses.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Transliteration row, unchanged); `addrs-translit` (table, engine, `route`),
`addrs-eval` (`translit-speed`), `NOTICE`, `fuzz/`; #20, #23, #75, #90, #157.

## 2026-12-25 — Silent vowels in Devanagari: a step before the table

Context: #24. A consonant without a vowel sign has the vowel `a`, and Hindi,
Marathi and Nepali do not say many of them. The table writes them all, as the
standard and ICU4X do: `मार्ग` was `mārga`, and `जयपुर` was `jayapura`. libpostal's
only transform for the script does the same, so it finds neither `Marg` nor
`Jaypur`.

Decision: `crates/addrs-translit/src/schwa.rs` writes a virama where a vowel is
silent (`जय्पुर्`), and the table then reads that. The table is unchanged and is
still compared with ICU4X by itself.

For each word, which ends at anything but a letter or a mark, so also at a digit
(`मार्ग५` is `mārg5`):

1. **Exceptions.** 23 whole words are read as a list says: `वाराणसी`, `केरल`,
   `भारतीय`, `पोखरा`. A word is in it only if its usual Latin name can't be reached
   without that.
2. **Endings.** The second part of a compound is read as a word of its own:
   `राम|नगर` is `rāmnagar`, not `rāmangar`. The endings are `नगर`, `नगरी`, `पुरा`,
   `पुरी`, `गढ़`, `गढ़ी`, `गढी`, `शहर`, `पालिका`, `महल`, `भवन`, `सदन`, `सभा`, `पति`, `पती`,
   `मति`, `मती`, `चरण`, and for English words `मेंट`, `मेन्ट`, `मेण्ट`, `हाउस`, `हाऊस`,
   `पोर्ट`.
   There is no `पुर`: it would make `bhaktpur` of `भक्तपुर`.
3. **The last vowel is silent**, except in a word of one letter, in `-iya` and
   `-īya`, in `-ālaya` except in Marathi (see below), and after a cluster that ends in

   | Last letter | Keeps its vowel after | Examples |
   | --- | --- | --- |
   | `य` | any consonant | `rājya`, `ācārya` |
   | `र`, `ल`, `व` | any but `र` and `ल` | `kṣētra`, `śukla`, `viśva`; not `pūrv`, `mall` |
   | `न`, `ण`, `म`, `ञ` | any but `र`, `ल` and a nasal | `kr̥ṣṇa`, `ratna`, `viśēṣajña`; not `dharm`, `film`, `janm` |

   So it is silent after every other cluster: `mārg`, `pārk`, `vārḍ`, `buddh`.
4. **A vowel inside a word is silent** between vowel and consonant on the left and
   consonant and vowel on the right, from right to left: `lakhnaū`. It stays before
   `य`, and after `व` unless a stop of the throat or the lips follows (`क` to `घ`,
   `प` to `भ`): `amrāvatī`, but `śivpur` and `dēvghar`.

**Languages.** Sanskrit (`sa`) reads every vowel, so it has the table alone. Nepali
also keeps the vowel after `ह`, and before a consonant with `ि` or `ी`: `śaharī`.
That is for `ne`, and in Nepal when there is no language or one not written in
Devanagari. All others share one set of rules, but for `-ālaya` in Marathi (`mr`).

**`-ालय`** (`विद्यालय`, `कार्यालय`, `हिमालय`) is one pattern, so it was counted by
itself: words in Latin names that fit one of the Devanagari words in `-ालय`, once
per name (Overture 2026-11-18.0).

| | `-alaya` | `-alay` |
| --- | ---: | ---: |
| Hindi-speaking states, names of businesses and buildings | 3,556 | 1,604 |
| Nepal, names of businesses and buildings | 502 | 14 |
| Maharashtra, names of businesses and buildings | 2,316 | 2,319 |
| Hindi-speaking states, divisions | 0 | 0 |
| Nepal, divisions | 15 | 0 |
| Maharashtra, divisions | 1 | 1 |

So Hindi and Nepali keep the last vowel: `vidyālaya`. In Marathi neither spelling
wins, and it stays silent as in other words: `vidyālay`. The exception for `मेघालय`
is needed only there. The addresses of the same places in Maharashtra, which are
often in English, have `-alaya` 1,443 times and `-alay` 1,112 times.

**One form.** The full spelling (`mārga`) is no longer a variant. A transform can give
one other spelling since #149, which #154 is to use for the everyday one. `mārga` too
would need a third.

**Where the lists come from.** The exceptions and endings were chosen from general
knowledge: lists of 381 states, cities and common address words, written by hand
and then read with the rules. Overture data was used only to check them and to
decide the rules, and nothing extracted from it is in the repository. Some of the
words, `लोकसभा` among them, had been seen in an earlier list of words that the rules
get wrong.

**Counts.** Words of a Devanagari name and a Latin name of the same place whose
consonants agree. Divisions are names of places in India and Nepal. The last two
rows are names of businesses and buildings that have both scripts in one name. Those
of India are read as Hindi, also where they are Marathi. They were used to decide
only which clusters keep the last vowel (Overture 2026-11-18.0).

| Words | | Ignoring the spellings of #154 | | Share a variant in `expand` | |
| --- | ---: | ---: | ---: | ---: | ---: |
| | Number | Before | Now | Before | Now |
| Hindi, divisions | 14,488 | 39 % | 90 % | 26 % | 57 % |
| Marathi, divisions | 1,673 | 42 % | 87 % | 31 % | 62 % |
| Nepali, divisions | 4,086 | 54 % | 90 % | 39 % | 65 % |
| India, names | 3,598 | 36 % | 89 % | 25 % | 57 % |
| Nepal, names | 1,099 | 56 % | 89 % | 39 % | 61 % |

The first pair of columns takes `ch` for `c`, `sh` for `ś`, `w` for `v`, `oo` for `ū`
and the like as equal, so it measures the vowels alone. The second is what
`expand` does today. Whole names that share a variant: Hindi 3,254 to 7,785 of
22,151, Marathi 423 to 903 of 2,085, Nepali 1,497 to 2,554 of 6,252.

With the last vowel alone, Hindi would be at 61 %, Marathi at 68 % and Nepali at
78 % in the first pair of columns. The hand-written samples of #4 that match go
from 4 to 7 of 10. Of 62,570 distinct names, addresses and localities, 57,951 come
out differently. None lost its form, and none has too many variants.

**What gets worse.** Some words are written with the vowel, always or by some. The
numbers are pairs of words, as in the table: those that agree now and did not
before, and those that did and no longer do.

| Words | Gained | Lost | Common words among the lost |
| --- | ---: | ---: | --- |
| Hindi, divisions | 7,965 | 619 | `sarvodaya`, `panchavati`, `tihari`, `kesariya`, `vasundhara`, `bagamati` |
| Marathi, divisions | 879 | 131 | `sarvodaya`, `panchavati`, `bauddha`, `chintamani`, `murali`, `bhosari`, `anjani`, `takali` |
| Nepali, divisions | 1,652 | 193 | `marga`, `shiva`, `adarsha`, `buddha`, `devabhumi`, `amaravati`, `bagamati` |
| India, names | 2,059 | 142 | `datta`, `buddha`, `aushadhi`, `patanjali`, `chaurasiya`, `samuha`, `vivekananda` |
| Nepal, names | 428 | 74 | `marga`, `shiva`, `yoga`, `shubha`, `jagadamba`, `sadhana`, `upadhyaya`, `janma` |

Known limits:

- A silent vowel after a cluster inside a word stays, except before one of the
  endings: `dharmaśālā`, `karmacārī`, `pōsṭamāsṭar`.
- Compounds with other second parts can lose the wrong vowel: `auṣdhālaya` for
  `औषधालय`, which is `औषध` and `आलय`.
- An exception with a case ending is read by the rules: `दोलखामा` is `dōlkhāmā`.
- `खर्क`, common in Nepal, is `khark`. People write `kharka`. The same rule gives
  `mārg` and `pārk`.
- `jaypur` is not `Jaipur`. Of 90 such words that are written in one of the two
  ways, 46 have `ay` and 44 have `ai`, so this is left to #154.

Reason: a table's conditions see one character on each side, and whether a vowel
inside a word is silent depends on more. Changing the source text keeps the table
equal to the standard and testable against ICU4X. A rule for the last vowel alone
would have been possible in the table, but leaves out half of the gain.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Transliteration row); `addrs-translit` (`schwa`, `route`), `fuzz/`; #48 (the speed
run on the desktop includes this step), #90, #149, #154.

## 2026-12-25 — Devanagari table: ISO 15919, and where it differs from ICU4X

Context: #48 replaces ICU4X's `und-Latn-t-und-deva` in expansion with
`crates/addrs-translit/tables/devanagari.toml`, one table for Hindi, Marathi,
Nepali and every other language written in it. ICU4X writes an apostrophe where
its text would otherwise not be reversible, so `नई दिल्ली` is `na'ī dillī`.
libpostal's matching transform has no such apostrophe in the fixtures.

Decision: the table equals ICU4X, except for the differences below. The counts
are of 62,570 distinct names, addresses and localities of places with
Devanagari letters (Overture 2026-11-18.0). In all, 13,728 of them come out
differently. A text can have several of the differences.

1. **No apostrophe that only makes the text reversible**: `naī dillī`, `nyū`,
   `ammā`, `om`. 10,232 texts. In 185 of them ICU4X also puts a mark (U+0314) on
   the vowel after it: `डीह` is `ḍ'̔īha`.
2. **The anusvara before `च छ ज झ ञ` is `ñ`**, as before other consonants it is
   their nasal: `pañjāba`, where ICU4X has `pan̄jāba`. 3,607 texts. `ñ` is what
   [ISO 15919](https://en.wikipedia.org/wiki/ISO_15919) has. This follows the
   standard but adds no match: without accents both are `panjaba`.
3. **A vowel typed as two signs is read as the one it looks like**: `ाे` as `ो`,
   `ाॅ` as `ॉ`, `अा` as `आ`, `अॅ` as `ॲ`. `phōṭō`, not `phāēṭāē`. 425 texts.
4. **A nukta on a letter that has no form with one is dropped**: `म़` is `ma`, not
   `mạ`. Also one typed after a vowel sign, or twice. 56 texts.
5. **Zero-width joiners are dropped**: `sṭēśana`, where ICU4X leaves the joiner
   in. 41 texts. A joiner between a consonant and a vowel sign, a virama or a
   nukta does not bring the `a` back.
6. **Rare signs.** A vowel sign without a letter before it has no mark (ICU4X
   has U+0314). `ऽ` is `’`, which the form without marks leaves out. `ॕ` is read
   as `ॅ`, which it is typed for, and `ऄ` is `a`. About 25 texts.

Digits (`०` to `९`), `॰` and `।` are 0 to 9 and a period, as in ICU4X.

189 of the 62,570 texts have no transliterated form, with ICU4X and with the
table, and they are the same texts. The cause is always another script without a
route. 168 have a letter of one, most often Arabic or Bengali, and 21 have only
its signs or digits, nearly all ornaments such as `꧁` and `༒`. These letters of the
Devanagari block have no rule, as in ICU4X, and none of the texts has one of
them: `ॱ ॳ ॴ ॵ ॶ ॷ ॸ ॹ ॺ ॻ ॼ ॾ ॿ`.

Known limits:

- Vowels that are not pronounced stay, as in ICU4X: `jayapura`, `mārga`. (Changed in
  #24: the table is the same, but a step before it takes them out. See
  [silent vowels](#2026-12-25--silent-vowels-in-devanagari-a-step-before-the-table).)
- One table gives one spelling, that of the standard. People write `ch` for `c`,
  and `sh` for `ś` and `ṣ`. (Since #154, they have
  [a table of their own](#2026-12-28--everyday-devanagari-one-more-spelling-chosen-by-counts).)
- `।` after Latin text stays as typed (`Hardware ।`), because it belongs to no
  script and so to the Latin part. 24 texts.
- Three nuktas or joiners in a row can lose the `a` of the consonant before them,
  and a nukta typed after `ं` hides the consonant that decides its nasal. Two
  texts have three in a row, and both come out right. One has a nukta after `ं`.
- Marks without a rule (`ऀ ऺ ऻ ॎ ॏ ॖ ॗ`) stay in the text: 3 texts, typos for
  others.

**ICU4X stays in the routing code, unused**, until #133 removes it: no script
has a route to it now.

Reason: an apostrophe that nobody types is in one of six texts, also in the
forms without accents and in ASCII, so those could not match what people write.
Reading two signs as one is safe, because no word has two vowel signs on one
consonant.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Transliteration row, unchanged); `addrs-translit` (table, `route`),
`addrs-eval` (`translit-speed` report), `NOTICE`; #24, #90, #133, #154.

## 2026-12-24 — Greek table: the UN system, and where it differs from ICU4X

Context: #46 replaces ICU4X's `und-Latn-t-und-grek-m0-ungegn` in expansion with
`crates/addrs-translit/tables/greek.toml`. ICU4X's rules agree with the UN's
table on the ten fixtures, but not on other common words: `ΛΕΥΚΑΔΑ` is
`LEU̱KADA`, and `Γκύζη` is `Nkýzi̱`. libpostal's matching transform is worse. It
leaves Greek letters in Latin words: `Leyκkáda`, `Nkyζzi̱`.

Decision: the table equals ICU4X, except for the differences below. They were
checked against the UN's system of 1987, in the
[UNGEGN report, version 4.0](https://arhiiv.eki.ee/wgrs/rom1_el.htm). The counts
are of 326,508 distinct Greek names, addresses and localities of places in
Greece and Cyprus (Overture 2026-11-18.0). In all, 9,019 of them come out
differently.

1. **`γκ` is `gk`**, where ICU4X has `nk`: 5,632 texts. The UN converts it letter
   by letter; only `γγ`, `γξ` and `γχ` start with an n. In the Latin texts of the
   same places, words with `γκ` are written with `gk` 1,887 times and with `nk` 53
   times.
2. **Capital `ΑΥ`, `ΕΥ` and `ΗΥ` follow the rule for v and f**, as small letters do,
   with the accent on the vowel before: `LEF̱KADA`, `ÉV̱VOIA`. 816 texts. This does
   not change `expand`, which lowercases before it transliterates: `ΛΕΥΚΑΔΑΣ`
   already gave `lefkadas`. It matters only to direct callers of
   `addrs-translit`. The UN's table does not mention capitals.
3. **`υ` with a diaeresis is read by itself, as `ÿ`**: `Taÿgétou`, not `Taf̱̈gétou`, and
   `thermoÿdrav̱liká`. 123 texts. That it is read by itself is the UN's rule. That
   the result is `ÿ` is our reading, after its `αϊ`, `aï`: the page gives no result
   for `ϋ`.
4. **`υ` after `ι` is `y`**: `Diylisti̱río̱n`, not `Div̱listi̱río̱n`. 15 texts, some of them
   typos. The UN has no combination `ιυ`.
5. **No marks that only make the text reversible.** ICU4X has `s̱` for a `σ` at the end
   of a word (1,721 texts, such as `Κωσ/νου` or `Αττικησ`), and an apostrophe in
   `Flémin'nk` and `AP'S` (527 texts). The UN has neither.
6. **Punctuation stays as typed**: 492 texts have some of it. ICU4X makes `?` of
   `;`, and `:` of `·`. It also puts the macron below on a colon or a question
   mark, so `ΟΔΟΣ: 5` gave `odos:̱ 5` in `expand`.
7. **Breathings are dropped after `ευ` too**, and a circumflex there is an acute:
   `Ev̱angelistrías`, not `E̓v̱angelistrías`. 17 texts. They are dropped everywhere else
   in ICU4X. The UN does not mention them.

The marks below `i̱`, `o̱`, `v̱` and `f̱` stay, as in ICU4X. The UN allows them and does
not require them, and the form without accents gives the plain spelling.

Known limits:

- One table gives one spelling, that of the standard. People also write `Iraklio`,
  `Pireas` and `Kiprou`: since #151 those come from
  [a table of their own](#2026-12-28--everyday-greek-one-more-spelling-chosen-by-counts).
- Latin letters typed inside a Greek word (`Aγιου` with a Latin A) stay as they are.
  They come out right only if they look like their own transliteration (#152).
- `μπ` is b at the end of a word, as in the UN's table, also in `ΕΜΠ`, which is an
  abbreviation. 66 texts have a word like that.
- `ϛ`, `ϝ`, `ϟ` and `ϡ` have no rule, as in ICU4X. None of the texts has them. 27 of the
  texts have no transliterated form, with the table and with ICU4X, nearly all
  because they also have another script without a route.

Reason: the difference that matters most for matching is `γκ`, in 1.7 % of all
texts. Reading `γκ` as plain `g` was rejected for this table: it is common (6,919
times in the same Latin texts, many of them words such as `group` and `parking`),
but it is not the standard.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Transliteration row, unchanged); `addrs-translit` (table, `route`),
`addrs-eval` (wording of the `translit-speed` report), `NOTICE`; #48 (same
engine), #90, #133, #151, #152.

## 2026-12-24 — Cyrillic tables: one generic table that covers every letter; differences from ICU4X

Context: #45 replaces ICU4X's Cyrillic transforms in expansion with nine tables
in `crates/addrs-translit/tables/`. ICU4X leaves letters that a language does not
have, and a text with one left has no transliterated form. That is most Russian
text in Belarus: `и` is not a Belarusian letter.

Decision:

- **Nine tables.** `cyrillic.toml` is the generic one. It follows CLDR's rules for
  Russian, so Russian has no table of its own. be, bg, kk, ky, mk, mn, sr and uk
  have one each, with only the letters of the language.
- **Fallback.** If a text has a Cyrillic letter that the table of its language
  lacks, the generic table reads the whole text. This is decided once per text,
  from all its Cyrillic parts: in `улица Shell этаж` in Ukrainian, only the second
  part has such a letter. `cyrillic.toml` has every letter of the other tables,
  which a test checks, so the fallback always gives a form.
- **A Roman numeral does not switch the reading.** `І`, typed as the Ukrainian
  letter (`Краља Петра І`), is in the tables for bg, ky, mk, mn and sr too.
- **uk and bg follow CLDR's older BGN/PCGN rules.** BGN/PCGN has since adopted the
  national systems, for Bulgarian in 2013 and for Ukrainian in 2019. Those
  spellings (`Kyiv`, `Sofia`, `Tarnovo`) are given next to these since #149; see
  [the national spellings](#2026-12-28--national-spellings-for-ukrainian-and-bulgarian-a-second-spelling-for-the-whole-text).

Differences from ICU4X:

1. **The generic table is BGN/PCGN** (`Pervomayskaya`), where ICU4X's
   `und-Latn-t-und-cyrl` has `Pervomajskaâ`.
2. **The fallback**: `этаж 2` in Ukrainian is `etazh 2`, not `эtazh 2`.
3. **`й` is y in bg, kk and ky**, as CLDR's rules say. In ICU4X these rules never
   apply, because it takes `й` apart first: `Nikolaĭ`, and `Nīkolaī̆` in Kazakh.
   `ё` has the same problem in kk and ky, but stays `ë` as in ICU4X, not `yo`:
   `Королёва` gives `koroleva` through the form without accents.
4. **A mute `ъ` at the end of a Bulgarian word is dropped** (`Клубъ`), as CLDR's
   rule says. That rule never applies in ICU4X either.
5. **`І` in bg, ky, mk, mn and sr, `ѝ` in bg, `ѐ` and `ѝ` in mk** have a form.
   ICU4X leaves them.
6. **Conditions see the text**, not what it has become. This matters only where
   two of `е ё ы э` follow another letter in Russian: `аеы` is `aye·y`, not `ayey`.
7. **Capitals**: ICU4X has `KH·eppi` for `Хэппи`, `YAdzguur` for `Язгуур`, `CHölööt`
   for `Чөлөөт`, and `SushiEm` for `СушиЕм`. The tables have `Kh·eppi`,
   `Yadzguur`, `Chölööt` and `SushiYem`.
8. **Latin text next to Cyrillic is left alone.** ICU4X makes `ʺ` of the `’` in
   `Men’s` if the text also has Ukrainian or Belarusian in it, and `Nano·Estetik`
   of `NanoЭстетик`. The tables have `Men’s` and `NanoEstetik`.

**Macedonian `ѓ` and `ќ` are `ǵ` and `ḱ`**, as in ICU4X's output, although CLDR's
rules say đ and ć (g and k before `е` and `и`) and fail for the same reason as
`й`. The BGN/PCGN table for Macedonian of 2013 also has ǵ and ḱ. Of places in
North Macedonia, 45 write `Ѓорче` as `Gjorče` or `Gorče` (or with a c), one as
`Djorče`, and none as `Đorče` or `Dorče`.

**Letters that none of CLDR's transforms has** are in the generic table, from the
tables that BGN/PCGN publishes for Abkhaz, Adyghe, Azerbaijani, Bashkir, Chuvash,
Kabardian, Ossetian, Tajik, Turkmen, Udmurt, Uzbek and Yakut. No other letter is
from those: they are newer than CLDR's rules and differ from them. Where two
languages differ, the table has one value and says so: `ҷ` is j (Tajik, not ch’ as
in Abkhaz), `җ` is j (Turkmen, not c as in Tatar), `ӏ` is ’ (Kabardian, not j as in
Chechen). `ў` is w after a vowel, for Belarusian, and `o‘` elsewhere, for Uzbek:
`кўча` is `ko‘cha`. The mark `‘` is left out in the form without marks, like `’`.

Known limits:

- Russian text without a foreign letter keeps the reading of the language given:
  `улица Ленина` in Ukrainian is `ulytsa Lenyna`.
- Some borrowed Bulgarian names end in an `ъ` that is not mute, such as `Алатлъ`,
  which becomes `Alatl`. About 300 of the 165,672 texts have an `ъ` at the end of a
  word, most of them in the old spelling (`Балканъ`, `Клубъ`).
- The generic table reads Kazakh, Kyrgyz and Mongolian words by the Russian rules
  when only the country is known or a letter switches the text.
- Letters without a value in any of these sources have no rule, such as the Mari
  `ӹ`, and `ѳ`, which some type for the Mongolian `ө`.

Reason: on distinct names and addresses of places from Overture 2026-11-18.0 that
have Cyrillic, in the main language of the country, these many had no form:

| Country | Texts | With ICU4X | With the tables |
| --- | ---: | ---: | ---: |
| Belarus | 46,703 | 24,556 (52.6 %) | 8 |
| Ukraine | 293,398 | 20,319 (6.9 %) | 54 |
| Bulgaria | 165,672 | 353 | 14 |
| Serbia | 26,432 | 165 | 0 |
| North Macedonia | 16,973 | 62 | 0 |
| Russia | 776,975 | 92 | 97 |
| Mongolia | 16,234 | 10 | 23 |
| Kazakhstan | 52,464 | 5 | 10 |
| Kyrgyzstan | 7,680 | 1 | 6 |

Those left nearly all have another script without a route. ICU4X alone, as counted
here, passes those over, so the last four rows are not worse than before.

Reading only the foreign letters with the generic table was rejected: `улица
Ленина 5` in Belarusian would be `ulitsa Lyenina 5`, which nobody writes. Of the
texts that switch, 0.5 % in Belarus and 1.5 % in Ukraine also have a letter that
Russian lacks.

`й` costs a spelling: `nikolaĭ` also gave `nikolai`, through the form without
accents. In places in Bulgaria, `nikolay` is written 178 times and `nikolai` 14
times. In Kazakhstan and Kyrgyzstan neither occurs. So all words with `й` in the
Cyrillic texts were looked up in the Latin ones, spelled with y and with i:

| Country | Words where y is ahead | Words where i is ahead | `й` or `ё` in texts |
| --- | ---: | ---: | ---: |
| Bulgaria | 301 | 162 | 15,869 of 165,672 (`й` only) |
| Kazakhstan | 319 | 217 | 14,853 of 52,464 |
| Kyrgyzstan | 48 | 31 | 2,037 of 7,680 |

The words with i include foreign ones that are not transliterated (`nails`,
`point`). In Kazakhstan some names do prefer it (`abylai` 113, `abylay` 26).

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Transliteration row, unchanged); `addrs-translit` (tables, `route`), `NOTICE`;
#46, #48 (same engine), #90, #133, #149.

## 2026-12-24 — Kana table: every kana gets a form; six differences from ICU4X

Context: #47 replaces ICU4X's `ja-Latn-t-ja-hrkt-m0-bgn` in expansion with
`crates/addrs-translit/tables/kana.toml`. ICU4X leaves the kana in place in
2,603 of the 8,281 pairs of katakana, and a text with a kana left has no
transliterated form. That is every loanword with a small vowel (`カフェ`,
`ビルディング`), and every `ッ` before a consonant other than k, s, t and p
(`ビッグ`, `ベッド`).

Decision: the table equals ICU4X, BGN/PCGN for both kana, except for these six
differences.

1. **Combinations with a small kana** in the usual extended Hepburn spelling:
   `birudingu`, `shiti`, `famirī`, `vira`, `cherī`, `dyuo`, `wingu`.
2. **`ッ` doubles every consonant** (`biggu`, `beddo`, `kizzu`, `sutaffu`); `t`
   before `チ`, as in ICU4X. Before a vowel, `ン` or the end of a word it is
   dropped.
3. **`ヴ` is `vu`**, where ICU4X has `v` (`ravu`, `rūvuru`). `ヂャ` is `ja`, and
   `ヷ ヸ ヹ ヺ` are `va vi ve vo`.
4. **Small kana in no combination** are read like the large ones (`haa`). `ヵ` is
   `ka`, and `ヶ` is `ga`, as in place names. **Iteration marks** repeat the kana
   before them: `いすゞ` is `isuzu`.
5. **`ー` with no kana before it is `-`.** It was typed as a hyphen: ICU4X makes
   `ginza571` of `ギンザ5ー7ー1`, which is another address. The digits stay as
   typed, so `ハイツ１ー２０３` is `haitsu１-２０３`. After a kana without a vowel
   (`ッ`, `ン`), and after another `ー`, it is dropped, as in ICU4X.
6. **A full-width kana with a halfwidth voicing mark** is one letter: `カﾞ` is
   `ga`.

**Halfwidth kana are put in full width by the engine**, before NFC, if the table
says `widen_halfwidth_kana = true`. This replaces "keys of their own" in
[Transliteration tables](#2026-12-23--transliteration-tables-toml-compiled-into-the-crate-one-routing-interface).

**Conditions stay within one script**, as in ICU4X: `レストランやまだ` is
`resutoranyamada`, not `resutoran’yamada`, because a change of script is usually
a new word.

Known limits:

- `ー` typed as a hyphen in a text with kanji (`銀座5ー7ー1`), which has no
  transliterated form, or in a Latin run (`ギンザB5ー7` gives `ginzaB5ー7`). It has
  to count as a hyphen before transliteration. (In expansion it does since #143.)
- Long vowels are ICU4X's: `oosaka`, `yuurakuchō`, `marunōchi` (#145).
- `ゟ`, `ヿ`, the small kana for Ainu (`ㇷ゚`), and an iteration mark with nothing to
  repeat have no rule, so the text has no form.
- In text that lost its voicing marks to spaces, `ー` can follow a space
  (`カ ーテ ンホテル`), and becomes a hyphen there too. ICU4X drops it. Neither gives
  a useful form.

Reason: on names and addresses of places in Japan from Overture 2026-11-18.0 that
have kana and no kanji, these many have a transliterated form:

| | Distinct | With ICU4X | With the table |
| --- | ---: | ---: | ---: |
| Names | 279,412 | 213,765 (76.5 %) | 279,353 (99.98 %) |
| Addresses | 22,860 | 19,795 (86.6 %) | 22,859 (all but one) |

Of the 59 names without a form, 56 have another script without a route, such as
Hangul or Thai. `ゝ`, `ゞ`, `ヽ` or `ヾ` are in 44 of the names and 15 of the
addresses (`いすゞビル`, `ニューすゝきのビル`), so they have rules.

In halfwidth, the voicing mark is a character of its own, so a condition can't
see which letter it is on. `ｶﾞｰ`, `ｺﾞｳ`, `ｯｶﾞ` and `ﾝﾊﾞ` would each have to be a key,
about 180 for the voiced letters alone. ICU4X widens them too. The long vowels are
left alone because no rule is always right: `ゆう` is long in `ゆうらくちょう`, but
`つう` is not in `まつうら` (Matsuura).

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Transliteration row, unchanged); `addrs-translit` (table, engine, `route`),
`NOTICE`, `fuzz/`; #45, #46, #48 (same engine), #133, #143, #145.

## 2026-12-23 — Expansion: order, limit, and what is never silent

Context: #75 builds `expand` in `addrs-expand` on the phrase lookup, the
accent-free and plain-ASCII forms and the transliteration routing. How they
are combined, what comes first under the limit, and whether there is a country
were left to it.

Decision:

- **Choices.** A phrase becomes the canonical form of each of its readings.
  The text as written stays too if a reading is `also_literal`, and always if
  the phrase was only found by reading initials without their periods: `J.R.`
  is "junior", but can also be a person's. `Phrase::joins_initials` tells.
- **Spaces.** A replaced phrase gets a space next to a word or a number that
  touches it (`St.Louis`, `C/Mayor`, `1/F`), and so do two numbers that touch
  (`12½`). Not next to Han, kana, Thai, Lao, Khmer or Burmese, and not next to
  punctuation.
- **Forms** are made from each whole combination, not from the typed text: as
  it is, in the language's ASCII spelling, in plain ASCII, without accents. Its
  transliteration gets the same forms. So `ул. Ленина` gives `улица ленина`
  and from that `ulitsa lenina`.
- **Marks that transliteration adds** are left out in an extra form: `ʹ` and
  `ʺ` for the soft and the hard sign, `’` (Bulgarian soft sign, `shin’ichi`)
  and `·` (`Sovet·skaya`). `addrs_translit::transliterate_both` gives both
  spellings. Marks that the text itself has stay in this form as they were
  typed, even where the transform changes them: Ukrainian and Belarusian write
  the apostrophe `’` as `ʺ`, so `Кам’янецька` gives `kamʺyanetsʹka`, and
  `kam’yanetska` without marks. For this, private-use characters stand in for
  the text's own marks while it is transliterated. Whenever marks were added,
  there is such a form, unless nothing else is left of the text. Only in a text
  with nearly all 6,400 private-use characters would its own marks go too.
- **Order.** First the combination with the first choice of every phrase, then
  those one step away from it, then two, earlier phrases changing first. The
  choices of a phrase are in the order of the
  [categories](../spec/dictionaries.md#categories), so street types come first,
  and the text as written comes last. All forms of a combination come
  together. Several languages take turns.
- **Limit.** 100 variants by default for the whole address, all languages and
  forms together. The caller can set another. A lower limit gives the first
  variants of a higher one. What is past the limit is never built, so time and
  memory do not depend on how many combinations there are.
- **Nothing is silent.** The result says whether variants were left out, and
  which of the requested languages have no dictionary. An `Expander` can't be
  made without the lookup file for every language (`all`).
- **Languages.** The primary subtag in lowercase picks the dictionary and the
  ASCII spelling, so `de-AT` works like `de`. `no` and `nn` use the `nb`
  dictionary, which already has `veg`, `vegen` and `gata`. Transliteration gets
  the whole tag, for its region.
- **Country.** An optional hint about the address. Today it picks the
  transliteration, and language detection (#98) may use it too. SQL gets it as
  well, in the same order as `addrs_parse`:
  `addrs_expand(addr [, country, languages])`.
- **Lowercase.** `İ` becomes `i` in every language, never `i` with U+0307,
  which is what Unicode's rule gives. Turkish and Azerbaijani `I` to `ı` is
  #129.

Open: a plain `LIST(VARCHAR)` can't show that variants were left out, or that a
language has no dictionary. This is to be settled when the SQL function is
built.

Known limits: a spelling with only some of its phrases or letters in ASCII is
not among the variants. Punctuation, apostrophes and hyphens stay as typed
until #129.

Reason: on a sample of 38,447 place addresses from Overture (31 countries, up
to 1,500 each, expanded in the main language of the country, for Canada in
two), with the repository's dictionaries and all forms counted, 34 are
truncated at 100 variants (0.09 %):

| | Median | 90 % | 99 % | 99.9 % | Most | Truncated |
| --- | --- | --- | --- | --- | --- | --- |
| All | 2 | 6 | 24 | 96 | 432 | 0.09 % |
| Canada (`en` and `fr`) | 9 | 24 | 98 | 237 | 392 | 0.80 % |
| United States | 5 | 18 | 64 | 288 | 384 | 0.67 % |
| India (`en`) | 2 | 8 | 54 | 192 | 432 | 0.47 % |
| Russia | 4 | 9 | 28 | 60 | 216 | 0.07 % |

ASCII text has no extra forms, and all English canonical forms are ASCII, so
English addresses are truncated only for their ambiguous phrases. The forms of
#129 multiply the count, so it has to measure again.

Without the form without marks, `пл. Ленина` and `pl. Lenina` would have no
variant in common (`ploshchad' lenina`, `ploshchad lenina`). In the sample,
612 of 1,496 transliterated Russian addresses and 413 of 696 Ukrainian ones got
such a mark, 153 of the Russian ones a `·`. Transliterating the typed text
first and looking phrases up in the result was rejected: it only works where
the dictionary also lists the Latin abbreviation. Going through combinations
like an odometer was rejected, because under the limit the first phrases would
never change. libpostal gives up at 100 combinations and returns the text
almost as it was, without saying so.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Expansion row), [plan.md](plan.md#sql-functions) (`addrs_expand`);
`addrs-expand`, `addrs-translit`, `addrs-dict`, `addrs-core`, `fuzz/`; #45,
#47, #87, #98, #125, #129.

## 2026-12-23 — Root expansion moves to v1.1

Context: libpostal has a second kind of expansion that drops the words that
don't tell two addresses apart (`E 106th St` gives `106`). 74 of the 89 checks
in its `test_expand.c` are for it. It was not in the plan.

Decision: it comes in v1.1 (#128), together with deduplication. v1.0 has only
full expansion. The category of each reading is known where a phrase's choices
are made (`choices` in `crates/addrs-expand/src/parts.rs`), so v1.1 can drop
phrases by category there. It is not in the public API.

Reason: libpostal uses root expansion mainly to find duplicates, and that is
v1.1 work here. Without it there is nothing to test its rules against.

Affects: [plan.md](plan.md#summary) (v1.1 scope),
[plan.md](plan.md#relationship-to-libpostal) (v1.1 features); `addrs-expand`;
#75, #87, #128.

## 2026-12-23 — Phrases are found without their accents, through extra keys

Context: `find_phrases` looks up the text as typed, so `direccion`, `boite` and
`gard` were missed where the dictionaries have only `dirección`, `boîte` and
`gård` (#131). 228 phrases lack at least one of the forms from "Accent-free and
plain-ASCII forms".

Decision (full text in [the dictionary spec](../spec/dictionaries.md#plain-forms)):
when lookup files are compiled, each phrase also gets its accent-free form, its
plain-ASCII form and its language's ASCII spelling as keys, with the same
readings. The TOML files and `find_phrases` do not change.

- **What is written wins, unless it means the same.** A form that the directory
  already has as a phrase gets the extra reading only if that phrase has the
  same canonical form. So no written phrase becomes ambiguous.
- **Short forms.** One or two letters: no key. Three letters: always
  `also_literal`. Four or more: like the phrase. Letters count, not characters.
- **The last period does not count** when a form is compared with the written
  phrases, because the lookup reads `Ost.` both with and without it.
- **`plain_form_version`** is a new required header field, starting at 1. A
  reader refuses another version, as with `match_form_version`. A test hashes
  the forms of every code point and the keys and readings of the fixture
  `testdata/dict/plain-forms/`, so that a change of the forms or of the rules
  needs a new version. **A change to the ASCII table therefore means that
  published models are built again.**
- **The Parquet export leaves the forms out.**

Known limits: a phrase typed with only some of its accents is not found. 29
plain forms do not lead to their phrase: 14 are written with another meaning or
as an entry of their own, 14 have one or two letters, and `ost.` is the last
period. A test lists each with its reason, and fails if one is missing or no
longer needed. Another test fails if a plain form adds a meaning that neither
the accented phrase nor a written one has. Today none does.

Reason: extra keys cover entries that are added later, and cost nothing at
lookup time. The lookup files grow from 513,375 to 519,080 bytes
(+1.1 %), for 234 more keys and the header field.
Without the exception for the same meaning, Swedish `vagen` would be a street
type but not the suffix `vägen`, which #125 needs. Of the 14 keys left out for
their length, most are something else in an address: Welsh `sw` would be `sŵ`
(zoo), and `P.A. Hansen` would hold the Danish `på`. The few that are useful can
be written as variants. Three letters are often a word or a name too, as in
`van Gogh`, but `van 2` is worth finding, so expansion keeps both. Raising
`body_version` instead was rejected, because the layout stays the same. Leaving
the ASCII table out of the version was rejected too: an older file would miss
phrases with no sign of it.

Affects: [docs/spec/dictionaries.md](../spec/dictionaries.md) (Terms, Lookup
files, Plain forms, Phrase lookups, Parquet export),
[plan.md](plan.md#normalization-expansion-and-language-detection) (Dictionary
outputs row); `addrs-dict`; #75, #87, #122, #125.

## 2026-12-23 — One apostrophe and one hyphen in the match form; phrase lookups read slashes loosely

Context: the converted dictionaries store slashes with spaces (`s / n`, `c /`),
apostrophes as `'` and hyphens as `-`, so #127 found that `s/n`, `C/` and
`Int’l` were missed as people type them. #135 is a rare mistake in the order of
combining marks. Both change the match form, so they share one new version.

Decision (full text in [the dictionary spec](../spec/dictionaries.md), Terms
and Phrase lookups):

- **Apostrophes.** The match form writes these as `'`: the backtick, `´`
  (U+00B4, and U+1FFD, its canonical equivalent), `ʹ ʻ ʼ ʽ ˈ ‘ ’ ‛ ′` and the
  Hebrew geresh. `´` is replaced before NFKC, which would make a space and an
  accent of it, and the others after it, because NFKC gives some of them.
- **Hyphens.** U+2010, U+2011 and the Hebrew maqaf become `-`.
- **What stays:** dashes and the minus sign, which are not hyphens to the
  tokenizer either; the quotation marks `‚ ‹ ›`; and `ꞌ ʾ ʿ`, which are letters.
- **The plain-ASCII form** gets `´` as `'`, so that both forms agree. A test
  compares them for every code point. ICU4X's transform leaves `´` as it is,
  so this is one more difference from it. The geresh and the maqaf stay as they are
  there, because the ASCII form leaves other scripts alone.
- **Marks around U+0345** are sorted as in the whole string (#135). Case folding
  turns this mark into the letter `ι`, and the marks after it were taken for
  those of a new letter.
- **`MATCH_FORM_VERSION` is 3.** Scoring is unchanged: `fold` in `addrs-eval` is
  frozen, and the test that compares the two lists the apostrophes and hyphens
  as their third intended difference.
- **Spaces next to a slash** do not count in phrase lookups, whether the text or
  the phrase has them. What was found never ends with such a space. The
  dictionaries stay as they are.
- **Single letters joined by slashes** (`s/n`, `c/o`) are found all together or
  not at all. When a period follows the last letter, it is an initial, and the
  rule does not apply: `C/J. Costa` is still a "calle".

Known limits: `C/A Coruña` without a space is not found as "calle", though
`C/ A Coruña` is, and `N/W` no longer gives "north" and "west".

Reason: without the rule for single letters, Spanish `c/o` would be a "calle",
from `c /` or from `c` alone. The tokenizer already treats `N.W.` the same way.
In the first 300,000 rows of each of five Spanish files of OpenAddresses, `C/`
with a single letter after it occurs twice, and with a longer word 60 times.
Official registers mostly write the street type in another way, so people may
type it more often than that. Storing the phrases without spaces was rejected: the text may have
them too, so the lookup would need the same rule. Dashes were left out because
they often stand between two parts of an address. The backtick and `´` split a
word into three tokens, but phrases are compared across tokens, so all of them
are found. Keeping such words in one token is #136.

Affects: [docs/spec/dictionaries.md](../spec/dictionaries.md) (Terms, Phrase
lookups), [plan.md](plan.md#normalization-expansion-and-language-detection)
(Unicode normalization row); `addrs-core`, `addrs-dict`, `addrs-eval` (test
only); #75, #87, #122, #125, #129, #131, #136, #137.

## 2026-12-23 — Transliteration tables: TOML compiled into the crate; one routing interface

Context: #68 builds what the six table issues (#19, #20, #45, #46, #47, #48)
fill in: one table format with its engine, and one place that picks what
transliterates a script. The needs were checked against ICU4X's compiled CLDR
rules for the transforms #45 to #48 replace: keys of up to three characters,
conditions on the character before and after, the edges of a word, and looking
past combining marks. None of them needs regular expressions or a second pass.

Decision:

- **Tables** are TOML files in `crates/addrs-translit/tables/`, each with its
  source and license. The README there is the format. `build.rs` compiles them
  into the crate, so a mistake in a table is a build error and nothing
  generated is committed.
- **Compiled form:** an FST from each key to its rules, as in the dictionary
  lookup files, with the source and license kept next to it. No container with
  versions and checksums: the bytes are always built with the code that reads
  them.
- **Matching:** the longest key with a rule whose conditions hold. Conditions
  look at the source text around the key, while ICU4X's look at text before
  the key that is already Latin. A case that can't be written our way is a
  listed difference in the issue of its script.
- **Halfwidth kana** are put in full width by the engine, if the table asks for
  it (`widen_halfwidth_kana`). Only U+FF61 to U+FF9F, before NFC or NFD, which
  leave them alone. NFKC on the whole text would change `12½`. (Changed in #47.
  They were to be keys of their own; see
  [the kana table](#2026-12-24--kana-table-every-kana-gets-a-form-six-differences-from-icu4x).)
- **`transliterate(text, language, country)` works on whole texts**, never
  token by token: the tokenizer splits kana and Han into single characters, so
  `きょうと` would become `ki ょ u to`, and `长安` could not be matched as a
  word.
- **All or nothing.** The result is `None` if the text has nothing to
  transliterate (`Main St 5`), and also if any of it is in a script without a
  route, whether we know the script (`新宿区ギンザビル`, where kana has a
  route and kanji does not) or not (`ул. Руставели, თბილისი`). It is also
  `None` if the result still has a letter of a script other than Latin, because
  no rule covers it: ICU4X makes `birudeィngu` of `ビルディング`, and `эtazh 2`
  of `этаж 2` in Ukrainian. This is checked after all scripts are done, so it
  holds for our own tables too. Marks, digits and punctuation do not count.
  Latin text passes through.
- **Han gets pinyin** for language `zh`, or for country CN or TW unless the
  language is `ja`, `ko` or `yue`. So `en` with CN gets it. Never for Hong Kong
  or Macau, whether as the country or as the region of the tag (`zh-HK`), and
  never in a text that also has kana. `zh-Hant` without a region gets it.
- **Cyrillic**, in this order: the language's own table (be, bg, kk, ky, mk,
  mn, ru, sr, uk); for another language written in Cyrillic, the generic one;
  with no language, or one not written in Cyrillic, that of the country: RU
  `ru`, UA `uk`, BG `bg`, RS `sr`, MK `mk`, MN `mn`. All other countries get the
  generic one. "Written in Cyrillic" means that CLDR's likely subtags give
  `Cyrl` for the language, or that the tag says so (`uz-Cyrl`).
  (Changed in #45: Russian uses the generic one, which also reads a text with a
  letter that the language's table lacks. See
  [the Cyrillic tables](#2026-12-24--cyrillic-tables-one-generic-table-that-covers-every-letter-differences-from-icu4x).)
- **The region of the tag** stands in for a country that is not given.
- **ICU4X until the tables are there.** Cyrillic, Greek, kana and Devanagari
  use the same ICU4X transforms as before, Han and Hangul nothing. ICU4X's
  transliterator is neither `Send` nor `Sync`, so only its transform ID is
  kept, and it is built for every call, in about 1 µs. `translit-speed` now
  times what the routing picks, and says for each sample what that was. For
  ICU4X its times include building the transform, which those in "Transliteration
  speed against libpostal" do not.

Reason: a half-transliterated address is a spelling nobody uses, so it would
only use up the limit on variants. Place names in Hong Kong and Macau have
Cantonese spellings (Central, Tsim Sha Tsui), which pinyin does not give.
Belarus, Kazakhstan and Kyrgyzstan write two languages in Cyrillic, so the
country does not say which it is. One interface lets each table replace ICU4X
by changing one line, without its callers noticing.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Transliteration row); `addrs-translit`, `addrs-eval` (`translit-speed`, report
format 2), `fuzz/`, CI; #19, #20, #23, #45, #46, #47, #48, #75, #90.

## 2026-12-23 — Accent-free and plain-ASCII forms

Context: #71 builds the two extra forms of the plan's Unicode normalization
row. Its text asked for combining marks to be removed and also for other
scripts to stay unchanged, and wanted ICU4X's Latin-ASCII transform as the
reference, with every deliberate difference listed here.

Decision:

- **Where.** `addrs_core::Normalized` has `accent_free`, `ascii` and
  `ascii_in(language)`. All keep the map back to the stored string and give
  NFC, so composed and decomposed text have the same forms. They start from
  `Normalized::visible`: the text without
  [invisible characters](../spec/dictionaries.md#terms), otherwise unchanged.
  The match form is not for output, so it is not where they start.
- **Accents.** Latin and Greek letters lose every combining mark. Cyrillic `ё`
  becomes `е`, and Cyrillic vowels lose the acute and the grave that mark
  stress (also `ѐ` and `ѝ`). `й`, `ї`, `ў`, `ѓ` and `ќ` stay, and every other
  script keeps its marks. libpostal strips the marks of every script.
- **Plain ASCII** is for Latin text and common punctuation. Accents go first.
  Then a table applies, and for characters it does not have, the compatibility
  decomposition if that is ASCII. What is left stays as it is: other scripts,
  and 512 Latin letters (Script=Latin, General_Category L or Nl) without a
  usual ASCII spelling that we know of, which a snapshot lists. Most are from
  phonetic notation and old manuscripts, but some are in use today, such as
  the click letters `ǀ ǁ ǂ ǃ` in Namibian names.
- **Both cases alike.** Either both letters of a case pair have an ASCII form
  or neither has, and the two are the same after lowercasing. A test checks
  every pair, so expansion can lowercase before or after `ascii`.
- **Language forms.** German, Estonian and Swiss German write `ä ö ü` as
  `ae oe ue`; Danish, Norwegian (`nb`, `nn`, `no`) and Swedish write `ø å` as
  `oe aa`. All other letters are as in the plain form. libpostal has the same
  rules, but the first only for `de` and `et`, and the second for `da`, `nb`
  and `sv`: `gsw`, `nn` and `no` are our addition. Luxembourgish has no rule.
  `ascii_in` gives `None` for a text where the language form is the plain form.
- **The table's source** is CLDR's Latin-ASCII rules, through ICU4X. It is
  under the Unicode License V3, named in the file and in `NOTICE`.

Differences from ICU4X's transform:

| Characters | ICU4X | Ours |
| --- | --- | --- |
| `ə ǝ`, `ɔ ɵ`, `ɣ`, `ʊ`, `ʒ` and their capitals | unchanged | `e`, `o`, `g`, `u`, `z` |
| `ɩ`, whose capital `Ɩ` ICU4X does have | unchanged | `i` |
| `Ʀ Ƕ Ƞ Ɡ Ɬ Ɪ Ʝ Ʂ Ᶎ` and U+A7E2, capitals of letters ICU4X does have | unchanged | `R`, `HV`, `N`, `G`, `L`, `I`, `J`, `S`, `Z`, `R` |
| Superscript, subscript, circled, squared and mathematical letters and digits (`ª`, `²`, `①`), and other characters whose compatibility decomposition is ASCII (`™`, `㎡`) | unchanged | that ASCII |
| `·` between two l (Catalan) | unchanged | left out: `Paral·lel` gives `Parallel` |
| `„ « »` and `‚ ‹ ›` | `,,` `<<` `>>` and `,` `<` `>` | `"` and `'` |
| Fractions (`½`) | always a space before | a space only next to a digit |
| Invisible characters | soft hyphen `-`, others unchanged | left out |
| `、 。 〇`, brackets and quotation marks of Chinese and Japanese | ASCII | unchanged |
| `ℌ` | `x` | `H` |

- **Numbers do not run together.** `12½`, `12²` and `3①` give `12 1/2`, `12 2`
  and `3 1`. The rule sees only the text a form is called on. Expansion (#75)
  calls it token by token, where `½` gives `1/2`, and adds the space between
  two number tokens that touch.

Known limits: `°`, `´` and `·` elsewhere have no ASCII form, so `N° 5` and
`O´Connell` keep them. (`´` has one since "One apostrophe and one hyphen in the
match form; phrase lookups read slashes loosely".)

Reason: removing marks from every script breaks words (`が` would become `か`,
and Hindi, Thai and Hebrew lose vowels). Greek is often typed without accents:
of the 34 phrases with accents in our `el` dictionary, 29 are also listed
without them. `й` and `ї` are letters that people do type, so a variant without
them would only use up the limit on variants. `ə` is `e` because our `az`
dictionary writes `küçə` as `kuce` too. A `0` for `〇` would turn `二〇三号`
into `二0三号`, which nobody writes. `<<` around a name and a hyphen inside a word
that had a soft one are not spellings anyone looks for either.

The table's apostrophes and hyphens must stay the same as those the match form
turns into `'` and `-`, once #127 adds them there. Dictionary phrases typed
without their accents are #131.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Unicode normalization row); `addrs-core`, `addrs-translit` (reference test),
`fuzz/`, `NOTICE`; #75, #90, #127, #129, #131.

## 2026-12-23 — Normalization drops invisible characters; phrase lookups read periods loosely

Context: #73 finds dictionary phrases in address text. Soft hyphens, direction
marks and zero width spaces inside a word kept it from matching, which
[normalization by token](#2026-12-22--normalization-by-token-fractions-with-a-plain-slash)
left open. Periods did too: `P.O.` is one token and `St.` is two, and address
text often has no space after a period. The issue also asked for each entry's
variants, which the lookup files do not hold.

Decision (full text in [the dictionary spec](../spec/dictionaries.md), Terms,
T4 and Phrase lookups):

- **`addrs_core::normalize` drops invisible characters**: U+00AD, U+061C,
  U+200B, U+200E, U+200F, U+202A to U+202E, U+2060, U+2066 to U+2069 and
  U+FEFF. ZWNJ and ZWJ stay, since words are spelled with them. The match form
  changes, so `MATCH_FORM_VERSION` is 2. A token of nothing else normalizes to
  nothing, and the map back skips what was dropped. T4 rejects all of them in
  dictionaries.
- **Scoring is unchanged.** `fold` in `addrs-eval` is frozen. The test that
  compares the two lists this as their second intended difference.
- **Longest phrase first, from left to right, without overlaps**, in a
  language's file and `all.fst` together.
- **Periods.** One right after a word may be left out, whether it is its own
  token or the last of initials, and what was found includes it. After a
  period, a space of the phrase may be missing in the text. At most 8 ways to
  read them are followed at a time.
- **Initials without their periods.** A token of initials may also be read with
  none of its periods (`N.W.` as `nw`), but only when no phrase matches the
  same tokens otherwise.
- **Results have the canonical form, not the variants.** Expansion produces
  the canonical form, as libpostal does.
- **Phrases inside a token** (`straße` in `Hauptstraße`, `l'`, `#5`) are a
  lookup of their own: #125.

Known limit: a period that only the phrase has does not match (`PO Box` and
`p.o. box`), and letters with spaces between them are not joined (`N W` and
`N. W.` do not match `nw`).

Reason: skipping the characters only in lookups was rejected, because
expansion, the parser's features and the duplicate check in #95 need the same.
Of the converted dictionaries' 303 phrases that are initials without a last
period (`p.o`), 90 have no form with it, and would never match `P.O.`. When a
language has a phrase both with and without its last period, the two can mean
different things (23 of 266 pairs, such as `c.p.` and `c.p` in Spanish), so a
result has the readings of both. libpostal drops the periods of initials by
default (`delete_acronym_periods`), and its lists rely on it: `en` has `nw` but
not `n.w.`. All phrases of 2 to 4 letters in the converted dictionaries, typed
as initials with and without the last period, give 13,636 spellings, and 12,932 of them match only without
their periods. The other 704 also match a phrase that has them. Those keep only
that phrase, or `C.R.` would be a creek and a crescent on top of a county road.
The converted dictionaries need at most 4 ways
at a time, and a test finds every one of their phrases. Storing variants was
rejected: nothing needs them at run time, and they would add at least 62 KB to
513 KB of lookup files and need a new `body_version`.

Affects: [docs/spec/dictionaries.md](../spec/dictionaries.md) (Terms, T3, T4,
Phrase lookups), [plan.md](plan.md#normalization-expansion-and-language-detection)
(Unicode normalization row); `addrs-core`, `addrs-dict`, `addrs-eval` (test
only); #22, #75, #87, #95, #125.

## 2026-12-22 — libpostal dictionary lines from the OSM wiki and its chain lists are not converted

Context: libpostal's dictionaries are MIT, but its git history (#65) names
outside sources for some of them, besides the two Wikipedia name lists already
left out.

- Five commits took lines from the OpenStreetMap wiki, whose text is
  CC BY-SA 2.0: e23951a9 (`uk/place_names`), 0bcaf816 (`ru/place_names`),
  cc89b768 (`ja/place_names`, `ja/street_types`), ecfdbc3e (`de/toponyms`) and
  8d33b62d (9 Greek files). The Greek one says "Nominatim NameFinder wiki",
  which is the page `Name finder/Abbreviations` of the same wiki.
- 6ec14f11 says the chain lists were derived from frequent OSM venue names.
- libpostal's README says that most of the dictionaries started from counts of
  the most common words in OSM street and venue names.

Decision (full text in
[the dictionary spec](../spec/dictionaries.md#lines-left-out)):

- **OSM wiki lines** are left out: 431 lines in 13 files, for the reason
  `share_alike_source`, like the Wikipedia lists.
- **Lines the Greek commit only extended** (10) are converted with the phrases
  they had before it.
- **Every `chains.txt`** is left out (18 files, 629 lines), for the new reason
  `osm_derived`. The category stays, for a list of our own from Overture
  places (#121).
- **The word-count dictionaries are kept.** The license review before release
  has to confirm this.
- **Lines from other named sources are kept too**, and listed in the spec for
  the same review: Polish street types from the TERYT register, English ones
  from New York State's address standard, Hindi words from an n-gram list, and
  English lines from two contributors' own data. So are the earlier Greek
  lists, which may have drawn on the same wiki page.
- **`configs/libpostal-exclusions.toml`** lists what is left out, and the
  converter reads it. It gives line numbers with a SHA-256 of the lines, not
  the text.
- **Coverage.** The summary counts `lines_dropped`, and the new check C6
  compares it with the list. The conversion now gives 763 files, 9,142 entries
  and 20,599 phrases.

Reason: a share-alike license cannot be replaced by libpostal's MIT license,
the same argument as for the name lists. Russian, Ukrainian, Greek, Japanese
and German lose entries; #122 writes our own. The dictionaries go into every
profile, and `permissive` holds no OSM data, so a list made from OSM names
cannot be in them. Word counts are different: they only showed which ordinary
words to translate and sort by hand. Quoting the lines in the list was
rejected, because the repository would then hold the text that is being left
out. `git blame` alone was rejected for finding the lines: it also names lines
of which only the final line break changed.

Affects: [docs/spec/dictionaries.md](../spec/dictionaries.md) (Categories,
Converting libpostal's dictionaries),
[plan.md](plan.md#licensing-and-data-provenance) (Code license and Before
release rows), [plan.md](plan.md#normalization-expansion-and-language-detection)
(Dictionaries row); `configs/libpostal-exclusions.toml`; `xtask`; #65, #121, #122.

## 2026-12-22 — Stages open only the inputs they name; expected output on main is final

Context: building the stage runner (#66) raised questions that the stage spec
leaves open: what stops a stage from reading something its `stage.toml` doesn't
record, and what stops expected output from being edited without a new revision.

Decision:

- **A stage gets its inputs from the runner,** by the names it gave before it
  started. Opening anything else is an error. This includes DuckDB, which opens
  files by path in SQL: its paths come from the runner too. #64 has to make
  sure that SQL can't open any other.
- **Config files and templates are read once.** The stage gets the bytes that
  were hashed. A file that has to be opened by path (large, or read by DuckDB)
  is hashed again after the stage, which fails if it changed.
- **One fixture test for every stage,** `check_stage` in
  `addrs_datagen::stage::testing`. Expected output is stored as text under
  `testdata/stages/<stage>/r<revision>/<fixture>/`. The test also fails if
  expected output that is already on `main` was changed, added to or deleted
  under its revision, so CI's test jobs check out the full history.
- **`configs/` has LF line endings on every platform; `templates/` is `-text`,**
  because it is a vendored copy whose bytes must match the upstream commit.

Reason: an input that isn't recorded makes a later run skip wrongly, and
nothing would show it. A file edited between hashing and reading would leave an
output that records the wrong input. Comparing with `main` was preferred to
hashes stored beside the expected output, which can be edited along with it.

Affects: #64, #69 and every later stage; `.gitattributes`; `ci.yml` and
`macos.yml`.

## 2026-12-22 — ICU4X upgrades are deliberate, together with a model release

Context: the match form depends on the Unicode data in ICU4X, and lookup files
work only with the match form version they were built with (see the entry
below). The workspace asked for ICU4X `2.4.0`, which also allows every later
2.x release, and Dependabot proposed those each week.

Decision:

- **`icu_normalizer`, `icu_casemap` and `icu_properties` are limited to
  `~2.4.0`** in the workspace, so 2.4 patches only. Each of them limits its own
  data crate the same way.
- **Dependabot leaves ICU4X minors and majors to us,** for every `icu_*` crate,
  in the main workspace and in `fuzz/`. Patches still come through, and the
  hash test in `addrs-core` fails if one changes the match form.
- **An ICU4X upgrade goes together with a model release.** If it changes the
  match form, `MATCH_FORM_VERSION` is raised and every published model has to
  be built again before the new version of addrs can use it.

Reason: a program that uses addrs as a library resolves its own versions.
With `2.4.0` it could get a later ICU4X with other Unicode data while
`MATCH_FORM_VERSION` stays the same. A lookup file would then open normally and
some lookups would find nothing, and the hash test never runs there. In our
own workspace the test would catch the change, but a weekly update is the wrong
place to decide that all published models become unusable.

Affects: `Cargo.toml`, `.github/dependabot.yml`; `addrs-core`;
[Weekly grouped dependency updates](#2026-12-20--weekly-grouped-dependency-updates).

## 2026-12-22 — Lookup files name their match form version; one libpostal commit; the dictionary build behind a feature

Context: building the lookup files (#67) showed three gaps in the dictionary
spec. A file says nothing about the normalization its keys were made with. Its
header holds one libpostal commit, but no check made the files of a directory
agree on one. And `addrs-dict`, which users get, would have brought Arrow and
Parquet along.

Decision (full text in [the dictionary spec](../spec/dictionaries.md)):

- **`match_form_version`** is a required header field. The number is
  `MATCH_FORM_VERSION` in `addrs-core`, beside `normalize`, starting at 1. It
  is raised whenever the match form of any text changes, also through an
  ICU4X or Unicode upgrade. A reader refuses a file with another version, and
  the error names both.
- **A test guards the number.** It hashes the match form of every code point,
  each one's canonical decomposition, combining class and whitespace property,
  and a few texts for the rules no single character shows. The hashes are
  listed by version, and the hash of an existing version never changes.
- **L9: one libpostal commit** for every file under `dictionaries/` and for
  `libpostal-conversion.toml`. Newer entries from libpostal mean converting
  the whole set again at one commit, not file by file.
- **The `build` feature of `addrs-dict`** holds the TOML loader, the checks,
  the compiler and the Parquet export. `xtask` turns it on. Without it, the
  crate only reads lookup files. The `clippy` and `test` jobs also run on
  `addrs-dict` alone, because the workspace runs always have the feature on.
- **`fst` 0.4.7** (Unlicense or MIT, no dependencies of its own), without its
  optional feature.
- **Checks when a file is opened.** The full checks compare the FST with its
  checksum, then check every position in the tables and that each key's value
  in the FST is the key's position. The walk over the keys stops at the first
  one more than the header has. A caller whose bytes already matched a trusted
  SHA-256 can skip all of this. Every lookup checks the positions it uses in
  both cases.
- **Known limit.** A crafted file with a correct checksum can still make the
  `fst` crate panic. A bundle's SHA-256 helps only if its manifest is trusted,
  and a panic must never reach DuckDB, so the extension catches panics when it
  loads a model (#11).

Reason: without the version, an older file would open normally and some
lookups would silently find nothing. Hashing single characters alone would
miss some Unicode upgrades: a new letter composed of older ones is its own
match form before and after, and only its parts written in sequence change.
The decompositions show that. A build error instead of L9 was rejected,
because the mistake would then show long after the edit that made it. The full
checks visit every key. That is cheap for dictionaries, but gazetteers may use
the same reader, and a model has 1 second to load. On bytes that already
matched their SHA-256 the checks would find nothing.

Affects: [docs/spec/dictionaries.md](../spec/dictionaries.md) (Terms, L9,
Compiled outputs, Converting libpostal's dictionaries),
[plan.md](plan.md#normalization-expansion-and-language-detection) (Dictionary
outputs row; `addrs-dict` in the crate table); `addrs-core`, `addrs-dict`,
`xtask`; `ci.yml`, `macos.yml`; #11, #65, #67, #73.

## 2026-12-22 — Stage outputs: revisions for code, digests for data, clean runs for the gate

Context: #62 asked how a `datagen` stage knows its inputs are unchanged,
what the run manifest records, and which hashes the Phase 2 gate compares,
before the first stage is built. The crate version is `0.0.0` until release,
so it can't say whether the code changed.

Decision (full text in
[the manifest spec](../spec/manifest.md#stage-outputs-stagetoml)):

- **Code counts through a revision number per stage,** raised by hand when
  the stage's output changes, whether the cause is its own code or shared
  code (`addrs-core`, `addrs-render`, ICU4X, DuckDB). A test per stage
  compares fixture rows, schema and reports, not Parquet bytes, with the
  expected output of the current revision. The git commit is recorded for
  tracing and never decides a skip.
- **Adopted datasets count by raw file hashes and license ID,** not by the
  hash of the adopted manifest. Config files, templates and other files are
  hashed whole, except `configs/upstream-sources.toml`: the two ingests that
  read it hash its parsed values without the fields that only describe an
  entry (names, terms, attribution, reasons). The spec lists the fields left
  out, so a new field counts by default.
- **Later stages depend on a digest of the upstream output,** not on the
  hash of its `stage.toml`, which #62 suggested. A stage that runs again and
  writes the same files doesn't make later stages run.
- **A third check before a dataset is used:** the adopted license entry must
  equal the current one in `configs/sources.toml`, compared by value. The
  error names the fields that differ. Built in #31.
- **Byte-identical Parquet:** one shared Rust writer with every setting
  fixed, batches of 8,192 rows, row groups of 1,048,576 rows, 8 row groups
  per file, source order. DuckDB never writes a stage's output.
- **Randomness per record:** each generator is seeded from the stage, its
  seed, the purpose and the record's ID. Each stage has its own seed.
- **Atomic folders:** a staging folder, `stage.toml` last, then a rename.
  The earlier output stays until the new one is complete.
- **The gate compares `run.toml`,** byte for byte, from two clean runs of
  one commit with no uncommitted changes. Published builds also come from
  clean runs. A clean run uses no output of an earlier run.
- **A `--force` run can be resumed and stay clean,** from the same commit
  with no uncommitted changes. It keeps only stages it completed itself,
  listed in `runs/progress.toml`, and hashes their outputs again first.
- `rejections.toml` loses its `tool` field; `stage.toml` has it.

Reason: using the commit, or a hash of the source files, would repeat hours
of ingest after a change to a comment or to another crate. A revision can be
forgotten, which the fixture test catches where fixtures cover the change
and a clean run catches otherwise. Parquet bytes are left out of that test
because a `parquet` update can change them without changing data. The
commit and version in `stage.toml`, and the attribution text in the adopted
manifest, would each have caused needless reruns if those files were hashed
as inputs; the version in `rejections.toml` would have done the same through
the output digest. Batches are fixed because page boundaries depend on them:
in a test with parquet 60.2.0, 300,000 rows written 777 or 1,000 at a time
gave different files from the same rows written 8,192 at a time. A second
run that skips every stage would match the first without testing anything.
Resuming keeps the plan's "runs restartable by stage" for the runs that
take longest. The record of progress is a file of its own because
`stage.toml` and `run.toml` must be the same in both runs of the gate.

Affects: [manifest.md](../spec/manifest.md) (two new sections),
[data-layout.md](../spec/data-layout.md) (third check),
[records.md](../spec/records.md) (`rejections.toml`, pointers),
[plan.md](plan.md) ("Data pipeline" → Stages); #31, #64, #66, #74, #77,
#80, #84, #94, #96, #97, #106.

## 2026-12-22 — taplo 0.10.0 in the `fmt` job; ambiguity checks wait for readable files

Context: the dictionary spec left two things to #63: how CI installs taplo
for rule F1, and what the checks do when a broken file hides entries that
other files name.
Decision:

- **Installing taplo.** The `fmt` job of `ci.yml` installs taplo with
  `taiki-e/install-action`, which the test jobs already use, as
  `taplo@0.10.0`. The action, pinned by commit, holds the SHA-256 of that
  release's binary. taplo is a tool, not a dependency of any crate.
- **What it formats.** `.taplo.toml` covers `dictionaries/` only (and the
  F1 fixture), with taplo's default layout, except that it allows one blank
  line in a row instead of two. The repository's other TOML files stay as
  they are.
- **Checking the check.** taplo passes when it finds no files, so the job
  also copies a badly formatted fixture into `dictionaries/` and requires
  taplo to fail.
- **Ambiguity.** While a directory, or `all/`, has a file that cannot be
  read in full, A1 to A4 are not checked for that directory. The output
  names the file and the directories.
- **Rule IDs.** An `ambiguous_with.language` other than `"all"` breaks L4;
  `language` in a file of `all/` breaks A2.
- **Upstream files.** L7 requires the exact paths: the file's own libpostal
  category file, then only that language's `ambiguous_expansions.txt`. The
  conversion (#65) generates these lists, so a wrong path would be wrong
  provenance.

Reason: `fmt` is already a required check on `main`, so a step there needs
no change to the branch rules, unlike a job of its own. Building taplo from
source (`cargo install`) would slow every run down. An unpinned version could
change the layout, and with it the files' hashes, without a change here.
Comparing entries while some are missing would report correct references as
wrong; skipping silently would make the errors that appear after a fix look
like a regression.

Affects: [docs/spec/dictionaries.md](../spec/dictionaries.md#checks) (L4, L7,
A2, F1 and the introduction to Checks); `addrs-dict`; `.taplo.toml`; `ci.yml`;
#63, #65.

## 2026-12-22 — The match form treats İ, I, i and ı as one letter

Context: case folding does not depend on the language. It turns `İ` into `i`
and a combining dot, and `I` into `i`, not `ı`. With it alone, 26 of the 86
phrases in libpostal's `tr` files and 29 of the 70 in `az` stop matching when
written in Turkish capitals, among them `mahallesi`, `caddesi`, `sokağı` and
`bulvarı`. That breaks dictionary lookups, so it had to be settled before
the lookup files (#67).

Decision:

- **Rule.** The match form writes `İ`, `I`, `i` and `ı` all as `i`, for every
  language. After case folding and before the last NFKC, every U+0307
  directly after `i` or `ı` is dropped, and `ı` becomes `i`.
- **One match form.** The [dictionary spec](../spec/dictionaries.md#terms)
  and `addrs_core::normalize` change together.
- **Stored text keeps its spelling** (`sokağı`, `caddesi`). The match form is
  for comparing, not for output: `sokaği` is not a real spelling.
- **Scoring is unchanged.** `fold` in `addrs-eval` is frozen. The test that
  compares the two lists this as their one intended difference.

`SOKAGI` still does not match `sokağı`, because of the `ğ`. The accent-free
forms (#71) cover that.

Reason: over the 86 `tr` and 70 `az` phrases in capitals, this rule misses
none, whether they are typed with `İ` or with a plain `I`. Turkish case rules
(`I` to `ı`) were rejected: they miss 21 and 27 when typed with a plain `I`,
and they need the language to be known first. The rule merges little: across
all of libpostal's languages only four pairs of spellings become one, all in
`tr` and each the same word (`arasinda`/`arasında`, `bati`/`batı`,
`bulvari`/`bulvarı`, `hanim`/`hanım`).

The dictionary spec's survey of libpostal at 25099c50 was computed again with
the new match form. Its counts of ambiguous phrases (580), entries marked
(1,077), phrases involving `all/` (11), merged lines (26) and matched
`ambiguous_expansions` (539 of 555) are the same. Spellings that share a
match form with another phrase of their entry go from 134 to 138. The survey
also corrects one figure: libpostal's `ambiguous_expansions` files mark 133 of
the ambiguous phrases in their own language, under either match form, not 93.

Affects: [dictionary spec](../spec/dictionaries.md) (Terms),
[plan.md](plan.md#normalization-expansion-and-language-detection) (Unicode
normalization row), `addrs-core`, `addrs-eval` (test only); #63, #67, #71,
#73, #75.

## 2026-12-22 — Normalization by token; fractions with a plain slash

Context: #61 builds the plan's matching normalization. NFKC turns `½` into
`1⁄2` with U+2044 FRACTION SLASH. On a whole string that makes `12½` into
`121⁄2`, which reads as 121/2, and a typed `1/2` still does not match it.

Decision:

- **`addrs_core::normalize`** gives exactly the match form of the
  [dictionary spec](../spec/dictionaries.md#terms), for any string.
- **`addrs_core::normalize_tokens`** is what address text goes through. It
  gives what `normalize` gives for each token on its own, with one
  difference: in number tokens, U+2044 becomes `/`. So `12½`, `12 ½`,
  `12 1/2` and `12 1／2` all have the tokens `12` and `1/2`. The result is
  not the match form of the whole string: `12½` differs, and nothing is
  composed or collapsed across two tokens.
- **The map back** gives whole grapheme clusters of the stored string.
  Clusters that only normalize correctly together share one range: Hangul
  letters that compose (`ㄱㅏ` is `가`), marks that start a cluster of their
  own, and whitespace runs.

Known limit: soft hyphens, right-to-left marks and other invisible format
characters are kept, so a word with one inside does not match its dictionary
entry. Left to #73.

Reason: Changing U+2044 in `normalize` too was rejected because it would
depart from the match form in the spec. No phrase in libpostal's dictionaries
has a character that normalizes to U+2044, so lookups are not affected; a
phrase added later with `½` in it would not match. Normalizing the whole
string and cutting it at token boundaries was rejected because text can
compose across one: the tokens `㉠` and `ㅏ` would become a single `가`.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Unicode normalization row), `addrs-core`, `fuzz/`; #67, #71, #73, #75.

## 2026-12-22 — Upstream address sources: text and URL matched together, licenses before deduplication, share-alike limits

Context: #29 asked for the format of `configs/upstream-sources.toml` and for
how ingest resolves licenses through it. All 3,151 `.meta` files of the
`addresses` layer in the 2026-12-14 collection were read (3,121 sources,
835.1M records), and `sources[]` was counted over Overture addresses
2026-11-18.0 (475.2M records, 449 upstream datasets):

- 794 files (476.3M records) have a license text or URL. 2,074 files
  (247.9M) have `"license": false`, and 283 (110.8M) have a block with
  neither, so 43% of records can be covered only by source entries.
- Text or URL alone is ambiguous: `CC BY 4.0` stands beside 11 URLs, and
  `https://data.gov.tw/license` beside two different licenses.
- For 96 sources (12.3M Overture records), Overture gives a license of its
  own while OpenAddresses gives no text or URL.
- Overture has five address providers besides `open_addresses`. Four of
  them (13.7M records) deliver registers that OpenAddresses has under
  another name.

Decision (full text in
[the manifest spec](../spec/manifest.md#upstream-address-sources-configsupstream-sourcestoml)):

- **License entries match text and URL together,** exactly, an absent field
  counting as absent. A block with neither never matches. An entry is only
  for terms that are exactly the license named; terms with added conditions
  need a source entry and a `LicenseRef-…` identifier (G-NAF adds a
  restriction on mail use to CC BY 4.0).
- **Flagged blocks** (`share-alike` or `presumed` true) and share-alike
  licenses always need a source entry.
- **Source entries may name several sources or files** with the same terms
  and attribution, by exact name. A file's entry wins over its source's. The
  same name in two entries is an error.
- **Licenses are resolved before deduplication.** The Overture copy is kept
  when no OpenAddresses file of the source is covered. A share-alike block
  or a refusal applies on both paths.
- **Matching.** `provider = "open_addresses"` with `dataset` equal to the
  OpenAddresses source name is the same source. Every other provider needs
  a source entry, which says whether OpenAddresses has the source too.
- **Profiles.** A share-alike license is refused in `permissive`; in `full`
  only ODbL-1.0 is accepted, and CC BY-SA stays out until decided
  separately. `-NC` and `-ND` licenses are refused everywhere. A source
  whose terms add a condition that ODbL-1.0 may not allow, such as G-NAF's
  restriction on mail, is kept out of `full` until the legal review before
  release.
- **Attribution.** Each license entry says whether its license requires
  nothing, the name or prescribed wording. The name is OpenAddresses'
  `attribution name`, kept with its URLs and marked as recorded by
  OpenAddresses. Prescribed wording needs a source entry.
- **Refusals are recorded,** in either kind of entry, with the terms' URL
  and date. New rejection reason: `license_refused`.
- **New releases.** The file names the releases it was reviewed against.
  Ingest refuses any other, and `datagen` prints what changed between the
  two.

Corrections to earlier entries: Iceland's Staðfangaskrá *is* in the
OpenAddresses collection, as `is/countrywide` (140,100 records), so all 102
sources behind Overture's `LicenseRef-Proprietary` records arrive by both
paths. And the OpenAddresses copy is preferred only when it is covered.

Reason: matching on text alone would license sources whose URL points to
other terms, such as Spain's IGN conditions. Deduplicating first would drop
a usable Overture copy in favour of an OpenAddresses copy that is then
rejected, losing the source. `full` data is published under ODbL, which
CC BY-SA data can't simply join. OpenAddresses' names are not the sources'
own wording, but without them every CC BY source would need its own entry;
marking who recorded them keeps the record honest. A check on the release
catches changed license metadata without a version on every entry.

Affects: [manifest.md](../spec/manifest.md) ("Upstream address sources"),
[records.md](../spec/records.md) (reasons, attribution keys),
[plan.md](plan.md) (Training sources and Share-alike sources rows); refines
"Duplicate upstream address sources: the OpenAddresses copy by default" and
"One reviewed list of upstream address sources"; #30, #70, #72, #79, #88,
#99.

## 2026-12-22 — Tokenizer rules: join only what is never two parts

Context: #60 builds the tokenizer. The plan's Tokenizer row named four things
the address rules keep together (`4B`, `1/2`, `N.W.`, `#5`) but not where
each rule stops. Plain UAX #29 also joins text that belongs to different
parts: `12,75001 Paris` starts with one token holding a house number and a
postcode.

Decision: a token gets one label. Two tokens of one part can still get the
same label, but one token covering two parts can never be labelled right. So
the rules join only what is never two parts, and split when unsure:

- **Fractions.** `1/2` is one token only when it is a proper single-digit
  fraction right after a number, with whitespace or one hyphen between
  (`12 1/2`, `12-1/2`). This narrows the plan, which kept every `1/2`
  together. `12½` is `12` and `½`, both numbers.
- **Initials.** At least two single letters with periods between them are one
  token with their last period (`N.W.`, `P.O.`). Any other period outside a
  number is its own token, so `St.Louis` and `St. Louis` give the same word
  and punctuation tokens.
- **Number sign.** `#` joins the letter or digit after it (`#5`, `#4B`),
  unless a digit comes right before it (`5#301`).
- **Splits beyond UAX #29.** Periods between words; commas and similar marks
  between digits; digits next to Hangul (`101동202호` is four tokens).
- **Han and kana** use the scoring rules' definition (`Script_Extensions`),
  so `ー` and `々` are tokens in both. A test in `addrs-eval` compares the
  two on every character. They differ in one way: a character with a
  combining mark is one token here, because ranges sit on grapheme cluster
  boundaries, while scoring counts the half-width `ﾊﾟ` as two.
- **Kinds.** Word, number, alphanumeric, ideograph, punctuation, symbol,
  whitespace, other. A joined token's kind follows its letters and digits:
  `#5` and `1/2` are numbers, `#4B` is alphanumeric, `N.W.` is a word.

The full rules are in the documentation of `addrs_core::tokenize`.

Known limit: `Unit 3 1/2 Smith St` reads `1/2` as a fraction, although it can
be unit 3, then unit 1, number 2.

Fuzz targets live in `fuzz/`, a workspace of its own with its own lockfile,
so normal builds never compile libFuzzer. `libfuzzer-sys` is licensed
`(MIT OR Apache-2.0) AND NCSA`; `deny.toml` allows NCSA for that crate only.
It is never shipped.

Reason: Australia and New Zealand write unit 5, number 12 as `5/12`, so
joining every fraction would lose the unit for good. In a 1% sample of
Overture 2026-11-18.0 addresses, 1,578 of the 1,583 US house numbers with a
slash were a number then a fraction, and none was a bare fraction; in
Slovakia, Estonia and Croatia `1/2` is two house numbers. Requiring a number
before it keeps nearly every fraction in that sample whole and leaves a bare
`1/2` apart.
Leaving `St.Louis` or `д.5` joined would hide words from the dictionaries.

Affects: [plan.md](plan.md) ("Normalization, expansion and language
detection" → Tokenizer; "Workspace layout and conventions" → Other folders,
Conventions → Fuzzing), `addrs-core`, `fuzz/`, `deny.toml`, `.gitignore`,
`.github/workflows/ci.yml`, `.github/dependabot.yml` (a second cargo entry
for `/fuzz`, so up to five update PRs a week); #22, #61, #73, #80.

## 2026-12-22 — macOS CI in its own workflow, off pull requests

Context: GitHub's macOS runners are short of capacity, and jobs are
cancelled after 15 minutes without getting one. That happened to
`test / macos` on #111 and in the runs on `main` for #107 and #108, both the
first time and when they were re-run a day later, while every other job
passed. Runs on `main` share one concurrency group and don't cancel each
other, so each wait also held up the runs behind it.

Decision:

- **`clippy / macos` and `test / macos` move to
  `.github/workflows/macos.yml`,** with the same steps and names. It runs on
  every push to `main`, weekly (Thursdays, 05:17 UTC) and by hand, not on
  pull requests.
- **Its own concurrency group with `cancel-in-progress: true`,** so a newer
  run replaces a stuck one and CI on `main` never waits for macOS.
- **The two jobs are no longer required checks** on `main`. Linux and
  Windows stay in `ci.yml` under the same names and stay required.

This can be reversed once capacity recovers: put the `macos` entries back in
the `clippy` and `test` matrices in `ci.yml`, delete `macos.yml`, and add
`clippy / macos` and `test / macos` to the required checks again.

Reason: a required job that never starts blocks every merge without saying
anything about the change. The cost is that a break on macOS alone,
including one from a dependency update, shows up only after the merge.
Leaving the jobs on pull requests as optional checks would still turn runs
red when they are cancelled, and would still hold up `main`. Dropping macOS
altogether would leave a supported platform untested.

Affects: `.github/workflows/ci.yml`, `.github/workflows/macos.yml`,
[plan.md](plan.md#repository-and-ci) "Repository and CI"; the platforms in
"CI checks the train and cuda features of addrs-neural".

## 2026-12-21 — Shared record format: parts as a list, line-based OpenAddresses IDs, every dataset a record draws on checked by profile builds

Context: #59 asked for the one Parquet format every address source is
converted into, the GeoNames tables, the ingest work layout and the
rejection report, before any ingest code. The plan's "Shared record format"
row lists the fields but not their types, how repeated labels and names in
several languages are held, or the licensing of values that enrich adds
from another dataset. Samples of the adopted data (OpenAddresses
2026-12-14, Overture addresses 2026-11-18.0, GeoNames 2026-12-16) shaped
the details.

Decision (full text in [the record spec](../spec/records.md)):

- **Provenance columns on every table.** `dataset` (the adopted dataset as
  `<pipeline>/<product>/<version>`), `file` (the raw data file, so
  `sources.toml` notices such as Royal Mail's follow their rows),
  `license` (an SPDX expression, never a default) and `record_id`.
  Address records add `upstream_source`, null exactly for fixed-license
  datasets: the OpenAddresses `source_name`, or the `dataset` of the
  Overture record's whole-record `sources[]` entry. The two are the same
  string for OpenAddresses-delivered Overture records.
- **Address parts** are one list of `{label, value, language}`. Each pair
  of label and language appears once per record; names in other languages
  are extra parts with a language tag. Values are stored as the source
  gives them; normalize cleans them. There is no record-level language.
- **Points** are `lon`/`lat` doubles (WGS 84), nullable together.
- **Datasets a record draws on.** A record draws on its own dataset and,
  once enriched, `admin_dataset`, each with its license. A profile build
  checks every one of them: a record whose own license is outside the
  allowlist is not selected, and admin values outside it are not used.
  Overture divisions are ODbL and OSM-derived, so `permissive` records keep
  only their own admin parts. #72 sets the allowlists only.
- **OpenAddresses record IDs** are the GeoJSON file's path inside the
  collection plus the 1-based line number. OpenAddresses' own `id` and
  `hash` are kept as columns when present.
- **GeoNames tables.** `postcodes` (CA, GB and NL from the `_full` files
  only), `countries` (from `countryInfo.txt`, with the postal code formats
  and languages), `places` (feature classes A and P, the island codes of
  class T, and L.RGN) and `place_names` (real language codes and `abbr`,
  with GeoNames' preferred, short, colloquial and historic flags).
  Language tags use ISO 639-1 where one exists, as the dictionaries do.
- **Work layout.** `$ADDRS_WORK_DIR/ingest/<pipeline>/<product>/<version>/
  <table>/part-NNNNN.zstd.parquet`, ZSTD level 3 for every intermediate
  stage, and `rejections.toml` beside the tables: counts per table, per
  upstream source (every source seen) and per reason, sources dropped as
  duplicates named with the dataset kept, no address text.

Reason: one list of parts handles repeated labels and languages without
twenty nullable columns per language, and matches the test sets' spans.
OpenAddresses' `id` and `hash` repeat within a source (in
`za/wc/george-addresses-city.geojson`, 22,596 distinct `id` values and
39,891 distinct `hash` values across 39,894 features), so neither can be
the record ID. Admin names from an ODbL dataset would otherwise put
OSM-derived text into `permissive` records; checking every dataset a
record draws on keeps that decision in one rule rather than in each stage.
The postal code formats live in the gazetteer's `countryInfo.txt`, not in
the postal-code files, so that table belongs to the gazetteer ingest. The
kept GeoNames features (about 5.98 million of 13.5 million) are the ones
that address labels name; island and region codes give `island`,
`country_region` and `world_region` some examples.

Affects: [records.md](../spec/records.md) (new),
[data-layout.md](../spec/data-layout.md) (pointer to the ingest layout),
[plan.md](plan.md) (licensing rule 2; "Data pipeline" → Shared record
format and Compression); #30, #62, #69, #72, #79, #81, #82, #84, #88, #89.

## 2026-12-21 — Dictionary schema: NFC lowercase text, ambiguity across a language, libpostal's name lists dropped

Context: #58 asked for the dictionary schema before any dictionary code, so
the checks (#63), the libpostal conversion (#65), the compiled outputs
(#67) and datagen's abbreviation variations follow one contract. The plan's
Dictionaries, Dictionary checks and Dictionary outputs rows left the
details open. A survey of libpostal's `resources/dictionaries` at commit
25099c50 (833 files, 61 folders) shaped them.

Decision (full text in [the dictionary spec](../spec/dictionaries.md)):

- **Layout.** `dictionaries/<lang>/<category>.toml`, where `<lang>` is the
  lowercase BCP 47 language subtag (ISO 639-1, else 639-3, as libpostal's
  folders). Language-independent lists go in `dictionaries/all/`, loaded
  with every language.
- **Text.** Stored in NFC and lowercase, otherwise as written. Checks and
  lookups compare the match form: NFKC, case folding, NFKC, whitespace
  runs collapsed (the plan's matching normalization). Control characters
  (`Cc`) are rejected, and so are U+200B ZERO WIDTH SPACE and U+FEFF
  (never part of a spelling; the converter strips libpostal's two stray
  U+200B). Other format characters, such as ZWNJ and ZWJ, are allowed,
  since Persian and several Indic scripts need them.
- **Sources and licenses in `[meta]`.** `sources` comes from a table in the
  spec: `libpostal` (MIT, credited in `NOTICE` with the commit) and `addrs`
  (`MIT OR Apache-2.0`). The allowed combinations are `libpostal` → `MIT`,
  `addrs` → `MIT OR Apache-2.0`, and both → `MIT`. Converted files also
  record the libpostal commit and upstream files. Adding a source (CLDR,
  the OSM wiki, …) is a spec change.
- **Entries.** `canonical`, plus optional `variants`, `also_literal` and
  `ambiguous_with`. `also_literal` replaces libpostal's
  `ambiguous_expansions` file: phrases of an entry that may also be
  ordinary text.
- **Categories.** 39: libpostal's 40 file names minus
  `ambiguous_expansions`. The three types libpostal declares without files
  (`categories`, `categories_plural`, `organizations`) are left out.
  `stopwords`, `synonyms` and `nulls` are ordinary categories.
- **Duplicates.** Compared on stored text: no two phrases of one entry are
  identical as stored. Two spellings with the same match form (`straße`
  and `strasse`, `№` and `no`) may both stay. The lookup file collapses
  them into one key. Canonical forms are unique by match form within a
  file. The converter merges libpostal's repeated canonical lines.
- **Ambiguity across a language.** A phrase that stands for two different
  canonical forms anywhere in a language's directory, or between it and
  `all/`, must be marked. Within one directory both entries name each
  other. Between a language and `all/` only the language entry names the
  `all/` entry (`language = "all"`), and that link covers both directions.
  References are `{category, canonical}` tables, because canonical forms
  may contain `/`. Same-entry collisions, and the same canonical form in
  two categories, are not ambiguous.
- **Lookup files.** One `<lang>.fst` per directory: the magic `ADDRSDIC`, a
  `u16` container version and a `u32` header length (little-endian), then
  a TOML header (sources, licenses, categories, counts, input hash,
  builder). The input hash is SHA-256 over the sorted relative paths, each
  with its length prefix, followed by the file's length and bytes. The
  body layout is internal to `addrs-dict`, under its own version. One
  file per directory, because a lookup asks every category of a language
  at once. Its license is the sources table applied to the union of the
  directory's sources, the same rule as for a mixed TOML file.
  `ambiguous_with` is not stored: a key with more than one canonical form
  is ambiguous by definition. The Parquet export keeps the markings.
- **Parquet export.** `dictionaries.zstd.parquet`, one row per phrase per
  entry, with match form, flags, references, sources, license and file.
- **libpostal's `all/given_names` and `all/surnames` are not converted**
  (62,090 lines). libpostal's README says they were taken from Wikipedia,
  whose text is CC BY-SA. A share-alike license means relicensing a list
  taken from it under MIT is doubtful. The per-language `given_names` and
  `surnames` files are abbreviations and are converted. The conversion
  summary counts the dropped lists, and the 16 `ambiguous_expansions`
  phrases that match no entry, as expected drops with their reasons, so
  the coverage test stays exact.
- **Conversion record.** Converted files list every libpostal file they
  used in `upstream_files`: the category file, plus
  `ambiguous_expansions.txt` when it supplied `also_literal` values. The
  summary records each output's SHA-256 and is never edited after the
  conversion. While a file's hash matches, its counts must match the
  summary. Once it differs, the file has been edited by hand, and its
  `meta.sources` must include `addrs`. The coverage test lists such
  files.

Reason: Storing the match form itself was rejected because case folding
turns Greek final ς into σ and ß into ss, and NFKC turns № into "no", which
editors cannot read. Duplicates compared by match form would have dropped
134 real spellings that datagen's variations use. Ambiguity within one file
only would miss the cases that matter, such as `st` as a street type and as
"saint". libpostal's own files mark 133 of the 580 ambiguous phrases the
language-wide check finds. Keeping libpostal's `ambiguous_expansions` as a
category was rejected: it marks a phrase, not a canonical form.

Affects: [docs/spec/dictionaries.md](../spec/dictionaries.md) (new),
[docs/spec/README.md](../spec/README.md),
[plan.md](plan.md#licensing-and-data-provenance) Code license row,
[plan.md](plan.md#normalization-expansion-and-language-detection)
Dictionaries, Dictionary checks and Dictionary outputs rows; `addrs-dict`;
#58, #63, #65, #67, #73, #75.

## 2026-12-20 — CI checks the train and cuda features of addrs-neural

Context: CI ran clippy and nextest with default features only, so the
`train` and `cuda` features of `addrs-neural` were never compiled on pull
requests, and a dependency bump that broke them passed CI (#15). That is
why Dependabot ignored `llvm-sys` entirely ("Burn on CUDA for the neural
track: go").

Decision:

- **`train` on every platform.** The `clippy / …` jobs also run
  `cargo clippy -p addrs-neural --all-targets --features train`, and the
  `test / …` jobs `cargo nextest run -p addrs-neural --features train`, on
  Linux, macOS and Windows. The steps sit inside the existing jobs, so the
  required check names on `main` do not change.
- **`cuda` compiled on Linux only,** in a new job `cuda / linux`: clippy
  and nextest for `addrs-neural --features cuda`. Compiling needs no GPU and
  no CUDA toolkit: cudarc loads CUDA at run time, and without `nvcc` it
  assumes the newest CUDA version it knows. The tests run on the CPU
  backend; building them also checks that the bundled LLVM links. The LLVM
  archive (≈44 MB, unpacked to ≈320 MB) is cached in `~/.cache/tracel`,
  keyed by the `tracel-llvm-bundler` version in `Cargo.lock`. Not on macOS
  (no CUDA) or Windows (not a training platform).
- **The `llvm-sys` ignore is narrowed to 231.0.6, not removed.** This
  departs from #15 on purpose: pliron-llvm 0.19.0 still fails with 231.0.6,
  so without the ignore every weekly cargo PR would carry that bump and fail
  `cuda / linux` until Burn is upgraded. Later `llvm-sys` releases come
  through and the job judges them. The ignore goes once `Cargo.lock` no
  longer has pliron-llvm 0.19.0.
- `cuda / linux` becomes a required check on `main` once it has passed
  reliably (set by hand in the repository ruleset).

Reason: `train` is pure Rust and cheap to build everywhere. Compiling `cuda`
costs one Burn/cubecl build and a small download, and is the only way CI
can catch a bump that breaks GPU training. Running the CUDA backend itself
would need a GPU runner; the self-hosted machine runs no pull-request jobs
(plan, "Repository and CI").

Affects: `.github/workflows/ci.yml`, `.github/dependabot.yml`,
[plan.md](plan.md#repository-and-ci) "Repository and CI"; #15.

## 2026-12-20 — libpostal and Senzing baselines; v1.0 targets

Context: the plan's "v1.0 targets" were proposed before anything was
measured, to be confirmed after the first baselines (#36). `addrs-eval run`
(#35) and `addrs-eval translit-speed` (#18) now measure libpostal's
default model and Senzing's model on the reference desktop.

Decision:

- **Baseline reports** are committed under `docs/baselines/<date>-<what>/`:
  the Markdown and pretty-printed JSON reports, plus a README naming the
  commands, the addrs and libpostal commits, the build, the data folder each
  model loaded from, and the machine. The reports hold numbers and record
  IDs only, never address text. The first is
  [docs/baselines/2026-12-20-libpostal/](../baselines/2026-12-20-libpostal/).
- **Baseline numbers.** Senzing test set version 1: 12,755 records scored,
  113 excluded (101 `label_not_found`, 12 `labels_overlap`), 66 flagged
  `tie_filled`. libpostal 1.1.4 (master `25099c50`), release build, one
  thread, AMD Ryzen 9 7950X3D. No output part was left unplaced and no
  parse failed, for either model.

  | | libpostal default (v1.0.0) | Senzing (parser v1.2.0) |
  | --- | ---: | ---: |
  | Full parse | 85.57% (10,914 / 12,755) | 92.58% (11,809 / 12,755) |
  | Full parse, without `tie_filled` | 85.79% (10,886 / 12,689) | 92.80% (11,776 / 12,689) |
  | Precision / recall / F1, all labels | 94.92% / 93.46% / 94.18% | 97.74% / 97.21% / 97.48% |
  | Token accuracy | 95.00% | 97.88% |
  | Records per second, one thread | 29,917 | 29,075 |
  | Median / p99 per record | 31.8 / 71.2 µs | 32.6 / 75.8 µs |
  | Load, warm | 1.41 s | 2.00 s |
  | Peak memory (`VmHWM`) | 1.98 GB | 3.10 GB |
  | Data folder / parser folder on disk | 1.98 GB / 1.87 GB | 3.09 GB / 2.98 GB |

  These are the committed reports' numbers. An earlier run the same day
  gave the same accuracy, size and memory; speed differed by up to 3%
  (28,949 and 29,276 records per second) and warm load by up to 0.25 s
  (1.36 s and 1.75 s), which is why speed is compared within one run.
  Transliteration: see "Transliteration speed against libpostal"; its
  report sits in the same folder, and its ratios fall inside the ranges
  recorded there.
- **v1.0 targets.** Each is measured against libpostal's default model,
  with the same scoring and harness, on the reference desktop, in the same
  run as libpostal where the measure is speed:

  1. **Accuracy.** Full-parse accuracy at least 1 point higher than
     libpostal's default model: on the Senzing set, at least 86.57%
     (whole set; the figure without `tie_filled` is reported too). Also on
     the geographic hold-out: libpostal's numbers there are measured once
     the set exists (Phase 2), with the same scoring. Senzing's 92.58% is a
     stretch goal, reported in every comparison but not a v1.0 blocker.
  2. **Countries.** Among countries with at least 200 test records, none
     more than 1 point below libpostal's default model in full-parse
     accuracy. On the Senzing set that is 11 countries, with these floors:

     | Country | Records | libpostal default | Floor |
     | --- | ---: | ---: | ---: |
     | US | 2,232 | 90.46% | 89.46% |
     | DE | 2,014 | 89.57% | 88.57% |
     | NL | 1,150 | 99.74% | 98.74% |
     | PL | 627 | 97.61% | 96.61% |
     | RU | 521 | 92.13% | 91.13% |
     | CA | 432 | 83.80% | 82.80% |
     | IT | 336 | 96.73% | 95.73% |
     | DK | 303 | 98.35% | 97.35% |
     | NO | 287 | 96.86% | 95.86% |
     | GB | 252 | 78.17% | 77.17% |
     | AT | 227 | 94.71% | 93.71% |

  3. **Speed.** At least libpostal's single-thread speed on the Senzing set
     (29,917 records per second here, measured in the same run), and at least
     12× our own single-thread speed on 16 threads, one per physical core
     (not 32 hardware threads).
  4. **Size.** The whole model bundle on disk, everything `addrs` loads for
     parsing, expansion and language detection, under 25% of libpostal's
     whole default-model data folder (1,979,250,174 bytes): under 495 MB.
  5. **Load.** Ready to parse in under 1 second, warm, measured as for
     libpostal (1.41 s). A cold number comes from #41.
  6. **Memory.** Peak memory under 660 MB, one third of libpostal's
     1.98 GB, measured the same way: `VmHWM` of one process parsing the
     Senzing set. Memory shared across processes (a mapped model) may be
     reported, but is not targeted.

- **Notes on the set,** for anyone reading per-label numbers:
  - `level` (293 spans): 276 are a bare number after the road with no word
    marking a floor ("…road 2, …"), so no model can tell them from a unit
    or house number. Both libpostal models find 4–5% of them. This costs
    every model the same records, about 2.3% of the set, so it does not
    change the targets, but no model can reach much above 97.7% full-parse
    accuracy on this set.
  - `house` (81 spans): building and venue names, as libpostal means the
    label. Precision is low (22% / 33%) because libpostal labels `house`
    too often. Too few spans to shape a target.

Reason:

- One point is about three standard errors of full-parse accuracy on
  12,755 records (0.31 points at 85.6%), so a model that meets it is
  better, not just lucky.
- Senzing's model is a stretch goal, not a requirement, because Senzing's
  test set includes hard cases from Senzing's own support and customer
  feedback, which its model was improved on.
- The geographic hold-out is the main accuracy measure, so libpostal is
  scored on it too, the same way, rather than compared with its published
  99.45%.
- Scaling is counted over the 16 physical cores, so the target does not
  depend on what the second hardware thread on each core adds. The
  7950X3D's two CCDs have different caches (only one has the 3D V-Cache),
  so scaling may be uneven across the 16 cores; 12× is 75% efficiency.
- Size compares the whole bundle with the whole data folder because both
  hold everything needed for parsing, expansion and language detection.
  The plan's 1.8 GB came from libpostal's README; the measured folder
  replaces it.
- Memory is measured exactly as libpostal's was, so the two numbers
  compare directly. Memory shared across processes depends on how a host
  runs them, so it is reported, not targeted.

Affects: [plan.md](plan.md) ("Summary" → Goals; "Workspace layout and
conventions" → "Other folders"; "Evaluation, benchmarks and quality gates"
→ "v1.0 targets"; "Open questions and risks"); `docs/baselines/`; #36,
#41, #42.

## 2026-12-20 — Transliteration speed against libpostal

Context: #4 kept ICU4X's transliterator for Cyrillic, Greek, kana and
Devanagari, subject to a speed benchmark next to the libpostal baselines
(#18). The plan's Transliteration row gives any ICU4X script that misses
"the speed target" a table of our own, but no target was set: the v1.0
targets cover parsing only.

Decision:

- **Target.** Each ICU4X transform is at least as fast per character as
  libpostal's matching transliterator, on the same samples, with the same
  timing loop, on one thread. Up to 1.5× slower is a near miss, reported
  for a decision. Slower than that gets an issue for a table of our own
  in Phase 1.
- **When a script gets its own table, ICU4X becomes the reference:** the
  table's outputs must equal ICU4X's on the fixtures in `testdata/translit/`,
  apart from deliberate differences listed in this log. Data generation may
  keep using ICU4X.
- **Measurement.** `addrs-eval translit-speed` times both sides on the
  fixture samples of the four scripts (42 of 104) and writes
  `translit-speed.md` and `.json` into `--out-dir`. Each call is repeated
  in batches: the batch size doubles until a batch takes 5 ms, then the
  median time per call over 21 batches is kept. Time per character is a
  script's total time divided by its input code points. ICU4X runs in the
  parent through `addrs-translit`, libpostal in a child process with only
  its base data set up. `libpostal_expand_address` with the sample's
  language is timed too, for scale. The report states the build kind,
  since a debug build makes ICU4X 34–51× slower.
- **Matching transforms.**

  | Script | ICU4X | libpostal |
  | --- | --- | --- |
  | Cyrillic | `{lang}-Latn-t-{lang}-m0-bgn` (ru, uk, bg, sr, mk, be, kk, ky, mn), else `und-Latn-t-und-cyrl` | `<language>-latin-bgn`, else `cyrillic-latin` |
  | Greek | `und-Latn-t-und-grek-m0-ungegn` | `greek-latin-ungegn` |
  | Kana | `ja-Latn-t-ja-hrkt-m0-bgn` | `katakana-latin-bgn`; `hiragana-latin` for text with hiragana (libpostal has no BGN/PCGN hiragana transform) |
  | Devanagari | `und-Latn-t-und-deva` | `devanagari-latin` |

- **libpostal's `transliterate()`.** libpostal's public API runs
  transliteration only inside expansion:
  `LIBPOSTAL_NORMALIZE_STRING_TRANSLITERATE` is accepted by
  `libpostal_normalize_string` but never read. The library exports the
  internal `char *transliterate(char *trans_name, char *str, size_t len)`,
  so `libpostal::ffi` declares it with the signature copied from
  `src/transliterate.h:154` at the recorded commit, and frees its result
  with the C library's `free`, declared in the same module. Before timing,
  the worker checks a known output (`russian-latin-bgn`: Москва → Moskva)
  and stops if it differs.
- **criterion** 0.8.2 is a dev-dependency of `addrs-translit`, with default
  features off: no plots (plotters) and no rayon. Its
  `cargo_bench_support` feature is not needed: 0.8.2 declares it but no
  code reads it. The `transliterate` benchmark (one group per kept
  transform, plus building each transliterator) is the per-PR regression
  check. Numbers from CI runners only catch large regressions; headline
  numbers come from `translit-speed` on the reference desktop.

Results, release build, AMD Ryzen 9 7950X3D, three runs, ICU4X
`icu_experimental` 0.7.0, libpostal 1.1.4 (master 25099c50), data from
`libpostal-default` (the Senzing model's `transliteration.dat` is the same
file):

| Script | Samples | ICU4X ns/char | libpostal ns/char | ICU4X ÷ libpostal | Verdict |
| --- | ---: | ---: | ---: | ---: | --- |
| Cyrillic | 12 | 623–628 | 146–155 | 4.1–4.3× | misses (#45) |
| Greek | 10 | 1,168–1,299 | 169–178 | 6.6–7.3× | misses (#46) |
| Kana | 10 | 911–964 | 313–329 | 2.9–3.0× | misses (#47) |
| Devanagari | 10 | 3,778–3,941 | 305–320 | 12.3–12.4× | misses (#48) |

Median time per address (sample), in µs:

| Script | ICU4X | libpostal transliterate | libpostal whole expansion |
| --- | ---: | ---: | ---: |
| Cyrillic | 12.0–12.3 | 2.8–2.9 | 31–36 |
| Greek | 8.9–9.4 | 1.3–1.4 | 22–23 |
| Kana | 3.1–3.2 | 0.6 | 12 |
| Devanagari | 25.9–27.0 | 2.4–2.5 | 10 |

Notes from the run:

- ICU4X's Devanagari alone takes longer per address than libpostal's whole
  expansion of the same text.
- ICU4X's cost depends on the rule set, not only on length: per
  character, Serbian ran at about 143 ns, Bulgarian 190 ns, Ukrainian
  280 ns and Russian 660–1,120 ns, against 118–202 ns for libpostal. Even
  the Serbian sample is 1.2× libpostal's time.
- libpostal's outputs are worse on some samples (quality is not what
  this measures): `greek-latin-ungegn` adds a macron below to s
  (Thes̱s̱aloníki̱) and once left a Greek ν in place (Syνntágmatos);
  `katakana-latin-bgn` leaves voicing marks unjoined on precomposed kana
  (ギンザ → ki゙nsa゙); `russian-latin-bgn` gives Ekaterinburg where ICU4X
  gives Yekaterinburg.

Reason: the plan aims to beat libpostal on speed, and transliteration is
one step of expansion, so each transform is held to libpostal's own speed
rather than to the budget of the whole expansion, which would hide its
cost. A margin of 1.5× leaves room for measurement noise (about ±10%
between runs) without letting a clear miss through. Timing
`transliterate()` directly measures libpostal's transliterator alone;
timing expansion with and without the script's language would have been
indirect and noisy. Keeping ICU4X as the reference keeps CLDR's
romanization standards while the tables provide the speed.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Transliteration row), `addrs-translit` (`kept_transform`, `ICU4X`,
`benches/transliterate.rs`), `addrs-eval` (`translit-speed`,
`libpostal::ffi`), `Cargo.toml`; #18, #24, #36 (the report section for
the baseline report), #45, #46, #47, #48.

## 2026-12-20 — Postal marks trimmed in scoring; the number sign kept

Context: on #35's fixture, libpostal kept the postal mark in a Japanese
postcode (`〒150-0001`). `〒` is a symbol (General_Category `So`), not
punctuation, so the scoring rules left it on the span and the postcode
could never match one written without it. Trimming every symbol was
rejected: `№` is content. Checking that showed `#` (`Po`) was being trimmed
as punctuation, so `#5` scored as `5`, although `#5` is a unit.

Decision:

- Scoring keeps two explicit lists, applied the same way to expected and
  predicted spans (`addrs_eval::unicode`):
  - **Postal marks**, trimmed like punctuation: U+3012 `〒` POSTAL MARK and
    U+3036 `〶` CIRCLED POSTAL MARK.
  - **Punctuation kept as content**, never trimmed: U+0023 `#` NUMBER SIGN
    and U+FF03 `＃` FULLWIDTH NUMBER SIGN.
- Any later addition to either list gets its own entry here, naming the
  characters, why they are a writing convention rather than content (or the
  reverse), and how many test records it changes.
- Records changed in Senzing's set (`senzing-test` version 1, 12,755
  records):
  - Postal marks: 3 records, all `JP`, contain `〒` (none contain `〶`); in
    each the expected postcode starts with it. Those 3 expected spans now
    lose it.
  - Number sign: 18 expected spans in 18 records (14 `unit`, 4
    `house_number`, 3 countries) start or end with `#` or `＃`; they now keep
    it.
  - How a model's own spans change shows up in the first full run (#36).

Reason: `〒` and `〶` are a Japanese writing convention that marks the next
number as a postcode, like the "Postcode:" a form prints, not part of the
code; models and sources disagree on including it. `#` reads as "number"
in a unit or house number ("#5", "Apt #2"), so dropping it changes what the
part says. An explicit list states exactly what is trimmed, where a whole
Unicode category would sweep in content.

Affects: the entry "How evaluation reports score parses and measure speed;
`--out-dir` for output folders" (Matching); `addrs-eval` (`unicode`,
`score`, `report`); #35, #36.

## 2026-12-20 — How evaluation reports score parses and measure speed; `--out-dir` for output folders

Context: #35 scores libpostal's default model and Senzing's model on the
frozen test sets. The plan's "Measures" row names the measures but not how a
predicted part is matched to an expected one, how libpostal's output (which
has no offsets) becomes character ranges, or how load time is taken.

Decision:

- **Matching.** A predicted span counts only if its label, start and end all
  equal an expected span's. Before comparing, both expected and predicted
  spans are trimmed of leading and trailing whitespace (Unicode
  `White_Space`), punctuation (General_Category `P*`) except the number
  signs `#` and `＃`, and the postal marks `〒` and `〶` (see "Postal marks
  trimmed in scoring; the number sign kept"). A span with nothing left after
  trimming is dropped. Text the set leaves unlabelled but a model
  labels counts as an extra span.
- **Measures.** Full-parse accuracy (a record whose predicted spans equal its
  expected spans) is the headline. Alongside it: precision, recall and F1 per
  label and over all labels; results per country; and token-level accuracy as
  a secondary number. Each is given for the whole set and for the set without
  records flagged `tie_filled`.
- **Tokens.** A token is a UAX #29 word segment holding at least one letter or
  digit, except that Han, Hiragana and Katakana are split one character per
  token, as the plan's Tokenizer row does. Thai, Lao, Khmer and Burmese use
  ICU4X's dictionary segmenter. A token gets the label of the span holding
  its first code point, or none. Token-level accuracy is the share of tokens
  whose predicted label equals the expected one, "none" included.
- **Lining up libpostal's output.** libpostal returns each part as normalized
  text. Parts are matched left to right against `raw`, comparing text after
  NFKC and full case folding, so libpostal's own normalization is not counted
  as an error. Two characters that are both punctuation or symbols (neither
  letters, digits nor whitespace) also match each other, since libpostal
  rewrites those one for one (`’` → `'`, `–` → `-`) before parsing. A part that cannot be placed counts as a false positive for its
  label and makes its record wrong. Reports give the number of such records
  and up to ten example record IDs (IDs only, never address text). If more
  than 1% of a set's records have such a part, the report says so, and the
  alignment is investigated before any baseline is recorded.
- **Speed and size.** Each model is loaded twice, each time in its own child
  process. The first load is reported as "first run, cache state unknown",
  the second as warm. The second process parses the set. Load time is the
  time to set libpostal up for parsing (the language classifier is not
  loaded). Speed is records per second over the time spent inside the parse
  call, on one thread, plus median and p99 time per record. Peak memory is
  the parsing process's peak resident set (`VmHWM`). Size on disk is
  given for the whole installed data folder and for its parser folder. A real
  cold load time comes in Phase 3 (#41).
- **Reports.** Markdown and JSON, written into the folder `--out-dir` names.
  The JSON format is documented in `addrs-eval` until a quality gate reads it
  (#42).
- **Command-line flags.** A flag naming an output folder is `--out-dir`; a
  flag naming one output file is `-o` / `--output`, as in rustc and cargo.
  Every command follows this.
- `addrs-eval` takes `icu_casemap`, `icu_properties` and `icu_normalizer`
  (ICU4X 2.4, already in `Cargo.lock` through `icu_experimental`) for case
  folding, General_Category and NFKC.

Reason: exact ranges are the strictest comparison the test-set format allows,
and trimming the same way on both sides keeps a trailing "." or a quote from
deciding a match. Splitting Chinese and Japanese per character keeps token
counts stable when a later ICU4X version changes its dictionaries. Lining up
on normalized text keeps libpostal's lowercasing and ASCII folding from being
counted against it; the 1% limit catches an alignment bug before it becomes a
baseline. Two loads in separate processes give a warm number without root
access; a cold one needs page-cache eviction, left for Phase 3.

Affects: [plan.md](plan.md) ("Workspace layout and conventions" →
"Conventions"; "Evaluation, benchmarks and quality gates" → "Measures");
[eval-data.md](../spec/eval-data.md); `addrs-eval`; #35, #36, #41, #42.

## 2026-12-20 — Character ranges in code points; one test-set format; Senzing records placed or left out

Context: #34 specifies one format for every frozen test set and converts
Senzing's test set into it. The plan says "character ranges" for test sets
and training data without fixing the unit. Senzing's file gives each label's
text, lowercased, with no offsets, so the converter has to find each value in
the string. Of its 12,868 records, 12,689 place unambiguously; 101 have a
label whose text is not in the string, 12 have labels that cannot all be
placed without overlapping, and 66 have one value under two labels (for
example "Madrid Madrid" as city and state).

Decision:

- A character range is a pair of 0-based, end-exclusive offsets in Unicode
  code points over the stored string, before any normalization. Normalization
  keeps its own offset mapping and never rewrites stored ranges. A range must
  start and end on an extended grapheme cluster boundary (UAX #29). This is
  the unit for test sets and training data.
- Records whose labels cannot be placed are left out of the set, listed in
  `test-set.toml` by ID and reason code, with no address text. Every model,
  libpostal included, is scored on the same reduced set, and reports state
  how many were left out.
- When one value sits under two labels, occurrences are assigned left to
  right in libpostal's label order. Each such record is flagged `tie_filled`,
  and reports give accuracy with and without them.
- Reading the CSV and writing Parquet use `csv`, `arrow` and `parquet`
  (features `arrow`, `zstd`), as workspace dependencies with default features
  off.

Reason: code points work unchanged in DuckDB, Python and Arrow and cannot
split a character; UTF-8 bytes would suit only Rust. Grapheme boundaries keep
a range from splitting a base character from its marks. Fixing the 113 records
by hand would mean a corrections file built from test rows that may not be
committed. Leaving the 66 ties out would lose records that label order
settles correctly in every case checked. The pure-Rust Parquet crates are
needed by training anyway; the `duckdb` crate with `bundled` would compile
DuckDB's C++ on every CI platform.

Affects: [plan.md](plan.md) ("Training data generation" → "Storage";
"Evaluation, benchmarks and quality gates" → "Test sets");
[test-sets.md](../spec/test-sets.md); `addrs-eval`; #34, #35, #36.

## 2026-12-20 — xtask loads `.env` like the other internal programs

Context: `cargo xtask fetch-eval-data` needs `$ADDRS_EVAL_DIR`, but the
"Local paths" row allowed only `datagen`, `addrs-train` and `addrs-eval` to
load `.env`, so xtask needed `--eval-dir` or an exported variable (#33).

Decision: xtask loads `.env` with `dotenvy` at the start of `main` and reads
each path as a `clap` flag with an environment fallback (`--eval-dir`,
`env = "ADDRS_EVAL_DIR"`): flag, then environment variable, then `.env`. The
library, CLI and DuckDB extension still never load it.

Reason: xtask is a developer program like the other three, run from the
repository; the same path rules keep it consistent with them.

Affects: [plan.md](plan.md) ("Workspace layout and conventions" →
"Conventions" → "Local paths"); `.env.example`; `xtask`.

## 2026-12-20 — Evaluation data: pinned downloads, licenses as stated, libpostal through one unsafe module

Context: #6 needs libpostal's default model, the Senzing model and the
Senzing test set, downloaded by `cargo xtask fetch-eval-data` and checked
against SHA-256 hashes that nobody publishes. It also needs libpostal called
from `addrs-eval`, which takes `unsafe`. #6 was split into #33 (download),
#34 (test-set format and Senzing converter), #35 (libpostal adapter, metrics,
reports) and #36 (baseline run and v1.0 targets; #18 attaches there).

Decision:

- The files are listed in `configs/eval-data.toml`, each with URL, version,
  license, SHA-256, size and download date. `--pin` records the hash, size and
  date of files that have none, and refuses to change a recorded hash;
  `--repin` is required for that. Changes to the list are reviewed in a normal
  pull request. `$ADDRS_EVAL_DIR/manifest.toml` records what is installed and
  the libpostal build the baselines run against (`--libpostal-src`),
  recorded in reports and the manifest as
  `libpostal 1.1.4 (built from <master | tag v1.1.4>, commit <hash>)`.
  libpostal is found at `/usr/local/lib` (or `LIBPOSTAL_LIB_DIR`), never
  through pkg-config, and each model gets an explicit data directory, never
  libpostal's compiled-in one.
- Pinned versions: libpostal's default model is the `v1.0.0` release data
  that libpostal's `versions/` files name. The Senzing model is `v1.1.0` base
  data and language classifier plus the `v1.2.0` parser. The test set is
  `files/tests/v1.2.0/test_data.csv` at Senzing/libpostal-data commit
  `c8ccb2b`.
- Licenses are recorded exactly as the sources state them:
  - Default model: "No license stated for the model files. Code: MIT
    (libpostal repository). Training data: ODbL and CC-BY (v1.0.0 release
    notes)."
  - Senzing model: "Apache-2.0 (repository license)."
  - Senzing test set: "Apache-2.0 (repository license); addresses derived from
    OpenStreetMap."
- All three are evaluation-only: never committed, shipped or published, test
  set rows included.
- `unsafe` is allowed in one hand-written `ffi` module in `addrs-eval`, behind
  a `libpostal` feature and wrapped in a small safe API. Every other module
  keeps `#![forbid(unsafe_code)]`. The `libpostal` feature stays out of CI build
  and test runs. libpostal's setup is global to the process, so each model
  runs in its own child process.

Reason: hashes recorded on first download (trust on first use) are the best
available when the sources publish none, and the guards keep a recorded hash
from changing unnoticed. Downloads use the system `curl` and `tar`, as
libpostal's own script does, so no new dependency. Wording the licenses as
stated avoids claiming a license nobody granted. The alternatives to the
`ffi` module were the unmaintained `postal` crate (a new dependency) or a C
wrapper program (more moving parts).

Affects: [plan.md](plan.md) ("Workspace layout and conventions" → "Conventions" → `unsafe`;
"Evaluation, benchmarks and quality gates"); `configs/eval-data.toml`,
`xtask`, `addrs-eval`; #6, #33–#36.

## 2026-12-20 — Duplicate upstream address sources: the OpenAddresses copy by default

Context: 101 of the 102 upstream sources behind Overture's
`LicenseRef-Proprietary` address records are also in our OpenAddresses
collection (#28), and an upstream source that arrives by both paths is kept
once. Which path to keep was open (#29).

Decision:

- Deduplicate whole sources, not records. When an upstream source arrives
  through both OpenAddresses and Overture, ingest drops all its records from
  the path not preferred. A source that only one path has is kept from that
  path.
- The OpenAddresses copy is preferred by default.
- Per-source overrides are allowed: a source entry in
  `configs/upstream-sources.toml` names the source in both systems (its
  OpenAddresses source ID, and how Overture records name it in `sources[]`)
  and may set `prefer = "overture"` with a one-line reason.
- The rejection report lists every source dropped as a duplicate, with
  record counts.

Reason: the OpenAddresses copy is closer to the upstream register, comes
from a newer collection (2026-12-14, against Overture's 2026-11-18.0 build),
and carries the license metadata the review list maps. Deduplicating whole
sources keeps each source's records from one consistent snapshot; matching
individual records across the two paths would be costly and error-prone.

Affects: [manifest.md](../spec/manifest.md) ("Upstream address sources");
#29. Refined and corrected by "Upstream address sources: text and URL matched
together, licenses before deduplication, share-alike limits".

## 2026-12-20 — One reviewed list of upstream address sources

Context: in Overture addresses 2026-11-18.0, every record has a
`sources[].license`, but 181,604,446 records are labelled
`LicenseRef-Proprietary` (#28). They come from 102 upstream sources: 101
from OpenAddresses, every one of them also in our OpenAddresses collection
(2026-12-14), and Iceland's Staðfangaskrá. The largest are national and
state registers: `mx/countrywide` 30.7M, `br/sp/statewide` 17.4M,
`au/countrywide` 15.7M, `ca/countrywide` 11.6M. The top 20 cover 81% of
these records and the top 40 cover 97%. Overture's attribution page lists
several of them under custom open licenses, so the label means "not on the
SPDX list", not "closed". OpenAddresses' own `.meta` files give no SPDX
license either.

Decision:

- These records are neither rejected wholesale nor treated as open.
- The planned OpenAddresses allowlist becomes one reviewed list of upstream
  address sources, `configs/upstream-sources.toml`, covering sources that
  arrive through OpenAddresses or through Overture. Each entry gives the
  upstream source, its license name, the URL of its terms, its attribution
  copied verbatim with the URL and date, and the build profiles it may be
  used in.
- Ingest resolves through this list every OpenAddresses record (their
  `.meta` files record a license text or URL, never an SPDX ID) and every
  Overture record labelled `LicenseRef-Proprietary`. Share-alike sources
  stay excluded until reviewed.
- To keep the review tractable, the list has two kinds of entry, both
  reviewed by the maintainer. A **license entry** maps one license text or
  URL, exactly as OpenAddresses records it, to an SPDX or `LicenseRef-…` ID,
  and covers every source with that license. A **source entry** covers one
  upstream source with special terms and takes precedence over license
  entries.
- Anything not covered stays rejected and is counted in the rejection report
  under its upstream source.
- An upstream source that arrives by both paths is kept once.
- Candidate entries are presented for review in order of the number of
  records they would cover, largest first.

Reason: rejecting every `LicenseRef-Proprietary` record would drop the
largest national registers. Treating them as open would ship data whose
terms nobody has read. One list for both paths means each upstream source's
terms are reviewed once, whichever aggregator delivers it, and makes the
overlap visible, so the same addresses aren't counted twice.

Affects: [manifest.md](../spec/manifest.md) (new section "Upstream address
sources"),
[plan.md](plan.md) ("Share-alike sources" row; `configs/` row of Other
folders), `configs/sources.toml` (`license_from` of `overture/addresses` and
`openaddresses/global`); #28, #29. Replaces the
`configs/openaddresses-allowlist.toml` of the entry "Source licenses in a
committed registry; one adopted manifest per dataset version". Refined and corrected
by "Upstream address sources: text and URL matched together, licenses before
deduplication, share-alike limits".

## 2026-12-20 — Path rules exclude backslashes and control characters

Context: `datagen adopt` rejected `\` and NUL in manifest paths as a reading
of "uses `/` between components" ([data-layout.md](../spec/data-layout.md)).

Decision: the path rules now say so explicitly. A path never contains `\`,
NUL, or any other control character (U+0001–U+001F, U+007F).

Reason: `\` is a separator on Windows, so it could split one component into
two. Control characters can't be part of a portable file name, and they make
reports and logs misleading.

Affects: [data-layout.md](../spec/data-layout.md) (Paths inside a version
folder), `addrs-datagen` (adopt's path check).

## 2026-12-20 — Source licenses in a committed registry; one adopted manifest per dataset version

Context: issue #5 asks `datagen adopt` to fail on missing license info, but
the Python pipeline's manifests (eltr format 1) carry no license field. The
issue also described one `manifest.toml` under `$ADDRS_WORK_DIR`.

Decision:

- Licenses and attribution live in a committed registry,
  `configs/sources.toml`, with one entry per `pipeline/product`. A source
  with no entry can't be adopted. Each entry has either one SPDX `license`
  expression (`LicenseRef-…` where SPDX has no identifier) or
  `per_record = true`, for sources whose license varies by record
  (OpenAddresses; Overture, whose records carry `sources[].license`).
- For a per-record source, ingest rejects any record whose license it can't
  resolve. There is no default to fall back to.
- OpenAddresses share-alike sources stay excluded until reviewed, through a
  separate `configs/openaddresses-allowlist.toml`, not inside
  `sources.toml`.
- Attribution and notice texts are copied verbatim from each source's own
  documentation, with the URL and date recorded. The Royal Mail notice for
  GeoNames' `GB_full` comes from GeoNames' readme.
- `datagen adopt` writes one `manifest.toml` per adopted dataset version, at
  `$ADDRS_WORK_DIR/sources/<pipeline>/<product>/<version>/`, with file paths
  relative to `ADDRS_RAW_DIR`. This replaces the issue's single file.
- Data files in a raw folder that its manifest doesn't list are warnings,
  each named in the report, not errors: `datagen` reads only listed files.
- Symlinks are never followed: a symlink in a listed path is an error, and
  the scan for unlisted files reports symlinks without following them.
  Paths are compared byte for byte, with no Unicode normalization.
- A source is `per_record` only if its provider doesn't license the dataset
  as a whole. Ingest reports records rejected for licensing per dataset and
  per upstream source; a per-record dataset that loses every record is an
  error.
- Adopt is the only step that hashes raw files in full. Before reading a
  dataset, later stages check that `_manifest.json` still hashes to
  `raw.manifest_sha256` and that every listed file's size matches.

Reason: a registry in git keeps every license choice reviewed and versioned,
and leaves eltr unchanged. Adding a license field to eltr's format (a format
2) was rejected: the Python pipeline would then decide licensing for addrs.
One manifest per dataset version means adopting one dataset never rewrites
another's record, and each can be referred to by its own hash.

Affects: [data-layout.md](../spec/data-layout.md),
[manifest.md](../spec/manifest.md), [plan.md](plan.md) (Other folders,
Open questions), `addrs-datagen`, `configs/`; issue #5.

## 2026-12-20 — zip 0.6.6 in Cargo.lock: never built, alerts dismissed

Context: Dependabot reports two advisories for `zip` 0.6.6 in `Cargo.lock`:
one critical (fixed in 9.0.0) and one medium (fixed in 9.0.5). The plan uses
only Burn's CUDA and CPU backends, so any feature of ours that turns on
Burn's libtorch (`tch`) backend was to be removed.

Decision: nothing to remove. `zip` 0.6.6 stays in `Cargo.lock`, and its
Dependabot alerts are dismissed as "vulnerable code is not actually used".
`deny.toml` already has `all-features = true` under `[graph]` (since #7)
and is unchanged.

Reason: `cargo tree -i zip@0.6.6 -e features --all-features` prints nothing,
with or without `--target all`. No build of the workspace, with any
combination of our features, compiles `zip`. It is in the lockfile only
because Cargo records every optional dependency of every package, whatever
features are on. The chain is Burn's optional `tch` feature → `burn-core` /
`burn-dispatch` → `burn-tch` → `tch` 0.22.0 and `torch-sys` 0.22.0 → `zip`
0.6.6. `addrs-neural` uses `burn` with `default-features = false` and only
the Flex and CUDA backends. Burn's other unused backends (`burn-wgpu`,
`burn-rocm`, `burn-ndarray`) are in the lockfile for the same reason.

`all-features` turns on every feature of the workspace's own crates, not of
dependencies, so `cargo deny` checks the graph that can actually be built,
while Dependabot reads every lockfile entry. No `deny.toml` setting makes
the two agree. Check this again at each Burn upgrade, and if `tch` is ever
turned on, it needs `zip` ≥ 9.0.5.

Affects: Dependabot alerts only; `Cargo.lock` and `deny.toml` unchanged.

## 2026-12-20 — ICU4X transliteration and segmentation: partial go

Context: Phase 0 go/no-go (#4) for the Transliteration row and the
segmenter part of the Tokenizer row in
[plan.md](plan.md#normalization-expansion-and-language-detection). ICU4X's
transliterator is `icu_experimental` `=0.7.0` (ICU4X 2.4 data, CLDR rules);
the segmenter is `icu_segmenter` `=2.4.0`. The check is
`cargo run --release -p addrs-translit --example translit_check`, over
hand-written fixtures in `testdata/translit/` (104 transliteration samples,
28 segmentation samples with hand-marked word boundaries). Quality was
checked by hand on every output; "exact" counts outputs equal to the usual
Latin spelling after lower-casing, removing accents and keeping only a-z
and 0-9. Expected spellings and boundaries were written by a non-native
speaker of these languages.

Decision: **partial go.** ICU4X stays for the scripts where it passed. Han
and Hangul get our own tables. The rest is not transliterated, at least in
v1. ICU4X's dictionary segmenter (not its default LSTM models) splits Thai,
Lao, Khmer and Burmese.

Transliteration **never runs during parsing**: the parser works on the
original script plus normalized forms. It is used only for expansion
variants and data generation.

| Script | Best ICU4X transform | Exact | ns/char | Rules KiB | Verdict |
| --- | --- | --- | --- | --- | --- |
| Cyrillic | `{lang}-Latn-t-{lang}-m0-bgn` (BGN/PCGN; ru, uk, bg, sr, mk, be, kk, ky, mn) | 12/12 | 240–300 | 26.5 (4 languages) | ICU4X; `und-Latn-t-und-cyrl` for other languages |
| Greek | `und-Latn-t-und-grek-m0-ungegn` (UNGEGN, the ELOT 743 standard) | 10/10 | 1,200–1,600 | 44 | ICU4X |
| Kana | `ja-Latn-t-ja-hrkt-m0-bgn` (both kana) | 8/10 | 900–1,600 | 10 | ICU4X |
| Devanagari | `und-Latn-t-und-deva` (ISO 15919) | 4/10 | 4,000–6,800 | 13.5 | ICU4X for now; it keeps every inherent vowel (jayapura, not Jaipur) |
| Han, Chinese | `und-Latn-t-und-hani-m0-prprname` (pinyin) | 10/13 (10/10 Chinese) | 73,000–112,000 | 314 | Own table, readings from CLDR |
| Han, Japanese kanji | none (ICU4X gives Chinese readings: 東京 → dōng jīng) | 0/3 | – | – | Not done in v1 |
| Hangul | `und-Latn-t-und-hang` | 3/10 | 3,300–5,300 | 4 | Own table: Revised Romanization |
| Arabic | `und-Latn-t-und-arab` | 0/10 | 600–750 | 4 | Not needed; in-script normalization instead |
| Hebrew | `und-Latn-t-und-hebr` | 0/10 | 180–270 | 2 | Not needed; in-script normalization instead |
| Thai, Lao, Khmer | none in ICU4X's data | – | – | – | Deferred past v1 |
| Burmese | `my-Latn-t-my` | 1/5 | 3,500–6,300 | 4 | Deferred past v1 |

Speeds are per input character, one thread, release build, and vary by
about ±40% between runs. Building a transliterator takes 0.5–2 µs. Rules
KiB is the serialized rule data, including the rule sets each one calls.

Details that hold from here on:

- **Speed is ICU4X's weak point.** It applies CLDR rules one by one at every
  position, and the cost grows linearly with input length: about 70 µs for
  a 40-character Cyrillic address, and 73–112 µs *per character* for Han.
  A lookup table is 10–100× faster. A transliteration benchmark next to
  #6's libpostal baselines decides whether the ICU4X scripts meet the
  speed target; any that miss get our own table.
- **Han table.** Character-to-pinyin readings taken from CLDR's Han-Latin
  rules (Unicode-3.0, credited in `NOTICE`; the table's license header names
  it, and it goes in a model bundle's `LICENSES/` if it ships there). It is
  applied only to Chinese addresses, chosen by language or country, and
  never to Japanese kanji. A character with more than one reading gets one
  reading, so the output will sometimes be wrong: 长安街 came out as
  zhǎng ān jiē from the general rules and as cháng ān jiē from the
  names variant.
- **Hangul table.** Revised Romanization, the official system on Korean
  address signs, follows from the syllable structure plus a small set of
  sound-change rules. ICU4X romanizes letter by letter (jonglo, not
  Jongno; tehelanlo, not Teheran-ro), and its Korean BGN transform returns
  its input unchanged.
- **Arabic and Hebrew: in-script normalization, not transliteration.**
  Neither script writes short vowels, so no table can produce the usual
  Latin spellings (القاهرة came out as ạlqạhrẗ, not al-Qahira). ICU4X's
  BGN transforms for Arabic, Persian and Hebrew also leave letters
  untransliterated. Instead, expansion gets a small in-script table:
  Arabic removes short-vowel marks, folds alef variants, and maps ى → ي and
  ة → ه; Hebrew removes vowel points.
- **Thai, Lao, Khmer and Burmese transliteration is deferred:** a known v1
  limitation, revisited after Phase 4's per-country results. ICU4X has no
  rules for the first three, and its Burmese rules are poor (ရန်ကုန် came
  out as raankone, not Yangon). Segmentation for these scripts is still
  required.
- **Japanese kanji are not romanized in v1;** kana keep ICU4X's BGN/PCGN
  transform.
- **Segmenter: the dictionary model.** Boundary F1 against the hand-marked
  fixtures:

  | Script | auto (LSTM) | dictionary | Data KiB, LSTM / dictionary |
  | --- | --- | --- | --- |
  | Thai | 0.83 | 0.98 | 70 / 129 |
  | Lao | 0.70 | 0.71 | 70 / 164 |
  | Khmer | 0.91 | 0.90 | 73 / 461 |
  | Burmese | 0.75 | 0.83 | 89 / 258 |

  The dictionary model is also 60–100× faster (under 1 µs per sample, against
  45–75 µs for the LSTM). The LSTM splits common words (ถนน "road" became
  ถ|นน). The cost is data: 1,012 KiB for the four languages, against 302 KiB.
  `WordSegmenter::new_auto` uses the LSTM for these scripts, so the
  tokenizer must ask for the dictionary model explicitly.
- **Data size.** ICU4X's compiled data links all 416 transliterators
  (about 2 MB), because the transform ID is chosen at run time. The ones kept
  here come to about 100 KiB (with four Cyrillic languages). Shipping only
  those needs our own ICU4X data export.
- **Threads.** An ICU4X `Transliterator` is neither `Send` nor `Sync`, so
  each thread builds its own. That takes 0.5–2 µs.
- **No panics** in property tests on arbitrary strings or on random text
  from the scripts under test, for any transliterator or segmenter.

Reason: ICU4X's output is good where CLDR has a standard romanization
(Cyrillic, Greek, kana), but its rule engine is far too slow for Han, and
its rules are missing or weak for the rest. Tables of our own are fast and
small where the mapping is regular (Han readings, Hangul). Where any
romanization would be poor (abjads, scripts without word spaces), in-script
normalization or deferral costs less than a bad transliteration.

Affects: [plan.md](plan.md#normalization-expansion-and-language-detection)
(Tokenizer, Unicode normalization and Transliteration rows), `addrs-translit`,
`addrs-core` (tokenizer), `addrs-expand`, `NOTICE`, `Cargo.toml`;
follow-ups #18 (speed benchmark next to #6), #19 (Han table), #20 (Hangul
table), #21 (Arabic and Hebrew normalization), #22 (tokenizer segmentation),
#23 (cut-down ICU4X data), #24 (Hindi inherent vowels) and #25 (revisit
Thai, Lao, Khmer and Burmese after Phase 4).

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
(#8). The DuckDB extension (#2) added two more pins: the
`crates/addrs-duckdb/extension-ci-tools` submodule and the uv-managed test
tools in `crates/addrs-duckdb/uv.lock` (#13).

Decision: Dependabot version updates (`.github/dependabot.yml`) for
`github-actions`, `rust-toolchain`, `cargo`, `gitsubmodule` (directory `/`),
`cargo` again for `/fuzz`, and `uv` (directory `/crates/addrs-duckdb`),
weekly on Monday. Every bump in an entry is grouped into one PR, majors
included, so a week brings at most six PRs. Each waits 7 days after a release
before proposing it. Commit titles are `ci: …` (actions) and
`chore(deps): …` (all the others). Nothing is merged automatically; the PRs
run the normal CI, including `cargo deny check`.

- **Added later.** The `/fuzz` cargo entry came with the fuzz targets'
  own workspace (2026-12-22, "Tokenizer rules: join only what is never two
  parts"), and `rust-toolchain` with the pinned Rust version (2026-12-27,
  "One pinned Rust version, in rust-toolchain.toml"). This entry first
  listed four ecosystems and at most four PRs a week.

- **Submodule.** Dependabot moves the submodule to the latest commit on the
  branch set in `.gitmodules` (`v2.0-cyanoptera`), not the default branch,
  and never changes the branch itself.
- **DuckDB minor releases are left to us.** Dependabot proposes DuckDB patch
  releases within the current minor, but no new minor or major, for the Rust
  `duckdb` crate (ignored from `1.20100.0`, since the crate puts the DuckDB
  version into its own minor: `1.20001.0` is DuckDB 2.0.1) and the Python
  `duckdb` the SQLLogicTests run against (semver minor and major ignored).
  The test runner `duckdb-sqllogictest` is ignored entirely: it stays on the
  commit extension-ci-tools installs.
- **ICU4X minor releases are left to us too** (added 2026-12-22, see
  [ICU4X upgrades are deliberate](#2026-12-22--icu4x-upgrades-are-deliberate-together-with-a-model-release)).
- **Each new DuckDB minor gets an issue, opened by hand**, to move the Rust
  crate, the extension-ci-tools branch and the test runner together, check
  that the v1 C API extension still loads, raise the cargo ignore range, and
  update plan.md's DuckDB rows if needed.

Reason: Separate PRs per dependency mean many rebases and merges each week.
Splitting majors into their own group was rejected: for 0.x crates a breaking
release counts as a "minor" update, so it would not isolate breakage. If a
large crate keeps blocking the batch, give it its own group. The cooldown
leaves time for a bad or compromised release to be found and pulled. A DuckDB
minor upgrade must move the Rust crate, the extension-ci-tools branch and the
test runner together, which a bot can't do; patch updates within a minor
still come through. The upgrade can't be left to wait either: DuckDB's
community extensions repository builds only for the latest stable release,
which is why each minor gets its own issue.

Until #9 builds the extension and runs its SQLLogicTests in CI, submodule and
uv bumps pass CI without being exercised; check them with
`make configure debug test` in `crates/addrs-duckdb` before merging.

Affects: `.github/dependabot.yml`, CI, `crates/addrs-duckdb`; #9.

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
