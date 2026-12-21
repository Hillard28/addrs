# Transliteration speed: ICU4X against libpostal

- Target (decision log: "Transliteration speed against libpostal"): each ICU4X transform at least as fast per character as libpostal's matching transform. Up to 1.5× slower is a near miss, left for a decision.
- Samples: `testdata/translit/samples.tsv`, 42 timed (scripts that stay on ICU4X); 62 of other scripts left out.
- ICU4X: icu_experimental 0.7.0 (ICU4X 2.4 data, CLDR rules), through addrs-translit.
- libpostal: libpostal 1.1.4 (built from master, commit 25099c506612b34b23b1bfe286ca6321fcf06f35); `transliterate` with data from `libpostal-default` (base data set up in 0.05 s).
- Timing: one thread. Each call is repeated in batches of at least 5000 µs; the median of 21 batches is kept. Characters are the input's code points.
- CPU: AMD Ryzen 9 7950X3D 16-Core Processor
- Written by addrs-eval 0.0.0.

## By script

| Script | Samples | Characters | ICU4X ns/char | libpostal ns/char | ICU4X ÷ libpostal | Verdict |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Cyrillic (`Cyrl`) | 12 | 206 | 632 | 151 | 4.2× | misses |
| Greek (`Grek`) | 10 | 111 | 1189 | 176 | 6.8× | misses |
| Kana (`Hrkt`) | 10 | 43 | 944 | 331 | 2.9× | misses |
| Devanagari (`Deva`) | 10 | 87 | 3934 | 321 | 12.3× | misses |

## Per address

Microseconds per sample: minimum / median / maximum over the script's samples. libpostal's whole expansion (`libpostal_expand_address`, language given) is shown for scale.

| Script | ICU4X | libpostal transliterate | libpostal expand |
| --- | ---: | ---: | ---: |
| Cyrillic | 1.73 / 12.29 / 20.62 | 0.89 / 2.89 / 4.00 | 13.84 / 32.79 / 94.77 |
| Greek | 6.09 / 9.00 / 32.99 | 0.85 / 1.36 / 4.94 | 16.31 / 22.01 / 96.35 |
| Kana | 0.97 / 3.16 / 8.69 | 0.35 / 0.64 / 2.94 | 9.73 / 12.20 / 13.78 |
| Devanagari | 18.59 / 26.88 / 69.79 | 1.47 / 2.55 / 5.86 | 6.87 / 10.40 / 22.17 |

## Transforms

| Script | ICU4X | libpostal |
| --- | --- | --- |
| Cyrillic | `ru-Latn-t-ru-m0-bgn`, `uk-Latn-t-uk-m0-bgn`, `bg-Latn-t-bg-m0-bgn`, `sr-Latn-t-sr-m0-bgn` | `russian-latin-bgn`, `ukrainian-latin-bgn`, `bulgarian-latin-bgn`, `serbian-latin-bgn` |
| Greek | `und-Latn-t-und-grek-m0-ungegn` | `greek-latin-ungegn` |
| Kana | `ja-Latn-t-ja-hrkt-m0-bgn` | `katakana-latin-bgn`, `hiragana-latin` |
| Devanagari | `und-Latn-t-und-deva` | `devanagari-latin` |

## Samples

| ID | Language | Characters | ICU4X ns | libpostal ns | Ratio | ICU4X output | libpostal output |
| --- | --- | ---: | ---: | ---: | ---: | --- | --- |
| cyrl-01 | ru | 6 | 6244 | 1033 | 6.0× | Moskva | Moskva |
| cyrl-02 | ru | 15 | 15432 | 2891 | 5.3× | Sankt-Peterburg | Sankt-Peterburg |
| cyrl-03 | ru | 19 | 15593 | 3084 | 5.1× | ulitsa Lenina, dom 5 | ulitsa Lenina, dom 5 |
| cyrl-04 | ru | 11 | 12419 | 1914 | 6.5× | Novosibirsk | Novosibirsk |
| cyrl-05 | ru | 24 | 15977 | 3481 | 4.6× | prospekt Mira 12, kv. 34 | prospekt Mira 12, kv. 34 |
| cyrl-06 | ru | 15 | 15106 | 2546 | 5.9× | Nizhniy Novgorod | Nizhniy Novgorod |
| cyrl-07 | ru | 24 | 20620 | 3998 | 5.2× | Shchëlkovo, Sadovaya ulitsa 7 | Shchëlkovo, Sadovaya ulitsa 7 |
| cyrl-08 | ru | 12 | 12290 | 2373 | 5.2× | Yekaterinburg | Ekaterinburg |
| cyrl-09 | uk | 24 | 6620 | 2943 | 2.2× | Kyyiv, vulytsya Khreshchatyk 22 | Kyyiv, vulytsya Khreshchatyk 22 |
| cyrl-10 | uk | 6 | 1728 | 891 | 1.9× | Kharkiv | Kharkiv |
| cyrl-11 | bg | 25 | 4658 | 2955 | 1.6× | Sofiya, bulevard Vitosha 15 | Sofiya, bulevard Vitosha 15 |
| cyrl-12 | sr | 25 | 3541 | 2989 | 1.2× | Beograd, Kneza Mihaila 10 | Beograd, Kneza Mihaila 10 |
| grek-01 | el | 5 | 6093 | 925 | 6.6× | Athí̱na | Athí̱na |
| grek-02 | el | 11 | 12722 | 2166 | 5.9× | Thessaloníki̱ | Thes̱s̱aloníki̱ |
| grek-03 | el | 13 | 12266 | 1950 | 6.3× | odós Ermoú 12 | odós Ermoú 12 |
| grek-04 | el | 8 | 10309 | 1453 | 7.1× | Peiraiás | Peiraiás |
| grek-05 | el | 28 | 32995 | 4943 | 6.7× | Leo̱fóros Vasilíssi̱s Sofías 5 | Leo̱fóros Vas̱ilís̱s̱i̱s Sofías 5 |
| grek-06 | el | 8 | 8951 | 1316 | 6.8× | I̱rákleio | I̱rákleio |
| grek-07 | el | 5 | 7229 | 849 | 8.5× | Pátra | Pátra |
| grek-08 | el | 7 | 9001 | 1266 | 7.1× | Chalkída | Chalkída |
| grek-09 | el | 19 | 23544 | 3297 | 7.1× | plateía Syntágmatos | plateía Syνntágmatos |
| grek-10 | el | 7 | 8844 | 1356 | 6.5× | Ki̱fisiá | Ki̱fis̱iá |
| hrkt-01 | ja | 5 | 971 | 518 | 1.9× | tōkyō | tōkyō |
| hrkt-02 | ja | 5 | 7596 | 2727 | 2.8× | shinjuku | shinjuku |
| hrkt-03 | ja | 4 | 1060 | 564 | 1.9× | oosaka | oosaka |
| hrkt-04 | ja | 4 | 6505 | 2336 | 2.8× | sapporo | sahporo |
| hrkt-05 | ja | 4 | 2561 | 570 | 4.5× | yokohama | yokohama |
| hrkt-06 | ja | 5 | 8692 | 2945 | 3.0× | nihombashi | nihonbashi |
| hrkt-07 | ja | 3 | 3160 | 639 | 4.9× | ginza | ki゙nsa゙ |
| hrkt-08 | ja | 6 | 4639 | 2897 | 1.6× | chūōku | chuuouku |
| hrkt-09 | ja | 5 | 3245 | 682 | 4.8× | manshon | manshon |
| hrkt-10 | ja | 2 | 2176 | 351 | 6.2× | biru | hi゙ru |
| deva-01 | hi | 9 | 38952 | 2818 | 13.8× | na'ī dillī | naī dillī |
| deva-02 | hi | 5 | 23187 | 1821 | 12.7× | mumba'ī | mumbaī |
| deva-03 | hi | 19 | 69790 | 5863 | 11.9× | mahātmā gāndhī mārga | mahātmā gāndhī mārga |
| deva-04 | hi | 5 | 22177 | 1757 | 12.6× | jayapura | jayapura |
| deva-05 | hi | 4 | 18589 | 1466 | 12.7× | lakhana'ū | lakhanaū |
| deva-06 | hi | 10 | 26878 | 2911 | 9.2× | galī nambara 4 | galī nambara 4 |
| deva-07 | mr | 4 | 20915 | 1482 | 14.1× | puṇē | puṇē |
| deva-08 | ne | 8 | 32696 | 2864 | 11.4× | kāṭhamāḍauṁ | kāṭhamāḍauṁ |
| deva-09 | hi | 7 | 37972 | 2550 | 14.9× | vārāṇasī | vārāṇasī |
| deva-10 | hi | 16 | 51081 | 4363 | 11.7× | sēkṭara 15, nō'ēḍā | sēkṭara 15, nōēḍā |
