//! Finds the phrases of the fixture `testdata/dict/phrases/`, and of the
//! repository's dictionaries.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use addrs_core::normalize::NormalizedTokens;
use addrs_core::tokenize::is_han_or_kana;
use addrs_core::{Token, TokenKind, normalize, normalize_tokens, tokenize};
use addrs_dict::{
    ALL, Category, Checks, Dictionaries, DictionaryFile, Entry, Lookup, Meta, Phrase, Reading,
    Source, compile, find_phrases, load,
};
use proptest::prelude::*;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The lookup files by directory.
fn open(dictionaries: &Dictionaries) -> BTreeMap<String, Lookup<Vec<u8>>> {
    let compiled = compile(dictionaries).expect("compiles");
    let lookups = compiled.lookups.into_iter();
    lookups
        .map(|file| {
            let lookup = Lookup::open(file.bytes, Checks::Full).expect("opens");
            (file.directory, lookup)
        })
        .collect()
}

fn dictionaries(path: &str) -> Dictionaries {
    load(&workspace().join(path)).unwrap_or_else(|err| panic!("{err}"))
}

static FIXTURE: LazyLock<BTreeMap<String, Lookup<Vec<u8>>>> =
    LazyLock::new(|| open(&dictionaries("testdata/dict/phrases")));

fn of_language(language: &str) -> [&'static Lookup<Vec<u8>>; 2] {
    [&FIXTURE[language], &FIXTURE[ALL]]
}

/// Escapes what can't be seen.
fn visible(text: &str) -> String {
    let escape = |c: char| match c {
        '\'' | '"' => c.to_string(),
        c => c.escape_debug().to_string(),
    };
    text.chars().map(escape).collect()
}

/// One entry per text: the text, then each phrase found in it with its tokens,
/// its stored range in code points and its readings.
fn render(language: &str, texts: &[&str]) -> String {
    let mut out = String::new();
    for text in texts {
        writeln!(out, "{}", visible(text)).expect("writes");
        let tokens = tokenize(text);
        let normalized = normalize_tokens(text, &tokens);
        for phrase in find_phrases(of_language(language), &tokens, &normalized) {
            let stored = phrase.stored();
            let ambiguous = if phrase.is_ambiguous() {
                " ambiguous"
            } else {
                ""
            };
            writeln!(
                out,
                "    [{}] tokens {:?}, characters {:?}{ambiguous}",
                visible(&text[stored.bytes]),
                phrase.tokens(),
                stored.chars,
            )
            .expect("writes");
            for reading in phrase.readings() {
                write!(out, "        {}: {}", reading.category, reading.canonical).expect("writes");
                if reading.is_canonical {
                    out.push_str(", canonical");
                }
                if reading.also_literal {
                    out.push_str(", also literal");
                }
                out.push('\n');
            }
        }
    }
    out
}

#[test]
fn several_words_and_ambiguity() {
    insta::assert_snapshot!(render(
        "en",
        &[
            "12 Main St",
            "PO  Box 5, St Paul",
            "general post office",
            // The two files are one dictionary.
            "Martin Luther King Ave",
            "nothing here",
            "",
        ]
    ));
}

#[test]
fn overlapping_candidates() {
    insta::assert_snapshot!(render(
        "en",
        &[
            // "north east" comes before "east end".
            "North East End",
            "East End",
            "Farmers Market",
            // Starts like "general post office", then only "post" is found.
            "General Post St",
            // One word of "farmers market" is inside another token.
            "Farmers Marketplace",
        ]
    ));
}

#[test]
fn periods() {
    insta::assert_snapshot!(render(
        "en",
        &[
            "P.O. Box 5",
            "P.O.Box 5",
            "P. O. Box 5",
            "PO Box 5",
            "P.O Box 5",
            "St.",
            "St. Main",
            "St.Louis",
            "St.Paul",
            "N. W.",
            "N.W. Main",
            "N W",
            "N.W",
            // Read without any of their periods.
            "P.O.B. 5",
            "U.S. Hwy. 1",
            "U.S.Hwy 1",
            // Only where nothing keeps the periods: "cr" is a creek.
            "C.R. 5",
            "CR 5",
            // Only one period, and only right after a word.
            "Main St..",
            "Main St .",
        ]
    ));
}

#[test]
fn several_languages() {
    let mut out = String::new();
    for (language, texts) in [
        (
            "de",
            &[
                "Hauptstraße 5",
                "Lange Straße 5",
                "Lange Str. 5",
                "Ing. Müller",
                "z.B. H.Nr. 5",
                "Str.B",
            ][..],
        ),
        // Two entries, one with the last period and one without. The periods
        // of "m.l.k." in it/ rule out "mlk" in all/.
        ("it", &["P.O. 3", "P.O 3", "M.L.K.", "MLK"]),
        ("he", &["\u{200F}רח' הרצל 5, ת.ד. 12", "ר\u{200F}ח\u{AD}וב"]),
        ("ja", &["1丁目2番地3", "1丁2番3号"]),
    ] {
        writeln!(out, "# {language}\n{}", render(language, texts)).expect("writes");
    }
    insta::assert_snapshot!(out);
}

/// Dropped characters inside a phrase and around it.
#[test]
fn invisible_characters() {
    insta::assert_snapshot!(render(
        "en",
        &[
            "\u{FEFF}P.O. \u{200E} Box\u{200E}",
            "Main St\u{200B}\u{200B}.",
            "Main \u{200B}S\u{AD}t",
        ]
    ));
}

/// Two numbers that touch are not one: `12½` is not 121/2.
#[test]
fn numbers_are_not_joined() {
    let lookups = open(&one_entry(&["121/2", "1/2 mile"]));
    let count = |text: &str| {
        let tokens = tokenize(text);
        let normalized = normalize_tokens(text, &tokens);
        find_phrases([&lookups["en"]], &tokens, &normalized).count()
    };
    assert_eq!(count("121/2"), 1);
    assert_eq!(count("12½"), 0);
    assert_eq!(count("12\u{200B}½"), 0);
    assert_eq!(count("12½ mile"), 1);
}

/// Every way to write five initials with or without spaces, which is more than
/// are followed at once. The way the text is written is always found.
#[test]
fn too_many_ways_to_read_periods() {
    let spellings: Vec<String> = (0..16)
        .map(|spaces| {
            let mut out = String::from("a.");
            for at in 0..4 {
                out.push_str(if spaces >> at & 1 == 1 { " a." } else { "a." });
            }
            out
        })
        .collect();
    let phrases: Vec<&str> = spellings.iter().map(String::as_str).collect();
    let lookups = open(&one_entry(&phrases));
    for text in &spellings {
        let tokens = tokenize(text);
        let normalized = normalize_tokens(text, &tokens);
        let found: Vec<_> = find_phrases([&lookups["en"]], &tokens, &normalized).collect();
        assert_eq!(found.len(), 1, "{text}");
        assert_eq!(found[0].tokens(), 0..tokens.len(), "{text}");
    }
}

fn one_entry(phrases: &[&str]) -> Dictionaries {
    let (canonical, variants) = phrases.split_first().expect("a phrase");
    Dictionaries {
        files: vec![DictionaryFile {
            path: "en/synonyms.toml".to_owned(),
            directory: "en".to_owned(),
            category: Category::Synonyms,
            meta: Meta {
                sources: vec![Source::Addrs],
                license: "MIT OR Apache-2.0".to_owned(),
                upstream: None,
            },
            text: String::new(),
            entries: vec![Entry {
                canonical: (*canonical).to_owned(),
                variants: variants.iter().map(|&phrase| phrase.to_owned()).collect(),
                ..Entry::default()
            }],
        }],
    }
}

/// Every phrase of the repository's dictionaries is found as a whole, also
/// when its periods and spaces are written in the other ways that match. This
/// includes that no phrase needs more ways to be followed at once than there
/// is room for.
#[test]
fn repository_dictionaries_are_found() {
    let dictionaries = dictionaries("dictionaries");
    let lookups = open(&dictionaries);
    let mut missing = Vec::new();
    let mut count = 0;
    for file in &dictionaries.files {
        let searched = [&lookups[&file.directory], &lookups[ALL]];
        for entry in &file.entries {
            for phrase in entry.phrases() {
                for text in other_spellings(phrase) {
                    count += 1;
                    let tokens = tokenize(&text);
                    let normalized = normalize_tokens(&text, &tokens);
                    let is_found = find_phrases(searched, &tokens, &normalized)
                        .next()
                        .is_some_and(|found| {
                            found.tokens() == (0..tokens.len())
                                && found.readings().any(|reading| {
                                    (reading.category, reading.canonical)
                                        == (file.category, entry.canonical.as_str())
                                })
                        });
                    if !is_found {
                        missing.push(format!("{}: {phrase:?} as {text:?}", file.path));
                    }
                }
            }
        }
    }
    assert!(count > 20_000, "only {count} phrases");
    assert!(missing.is_empty(), "not found:\n{}", missing.join("\n"));
}

/// Ordinary initials with the English dictionaries that ship, which list many of
/// them only without periods.
#[test]
fn initials_in_the_repository_dictionaries() {
    let dictionaries = dictionaries("dictionaries");
    let files = dictionaries.files.into_iter();
    let files = files.filter(|file| file.directory == "en" || file.directory == ALL);
    let lookups = open(&Dictionaries {
        files: files.collect(),
    });
    for (text, expected) in [
        ("N.W.", vec!["northwest"]),
        ("S.W.", vec!["southwest"]),
        ("U.S. Hwy.", vec!["us highway"]),
        ("P.O.B.", vec!["post office box"]),
        ("P.O Box", vec!["post office box"]),
        ("L.L.C.", vec!["limited liability company"]),
        // Not also "creek" and "crescent", which are "cr".
        ("C.R.", vec!["county road", "county route"]),
    ] {
        let tokens = tokenize(text);
        let normalized = normalize_tokens(text, &tokens);
        let found = find_phrases([&lookups["en"], &lookups[ALL]], &tokens, &normalized)
            .map(|phrase| {
                let canonicals = phrase.readings().map(|reading| reading.canonical);
                (phrase.tokens(), canonicals.collect())
            })
            .collect::<Vec<(_, BTreeSet<_>)>>();
        let expected = expected.into_iter().collect();
        assert_eq!(found, [(0..tokens.len(), expected)], "{text}");
    }
}

/// Every phrase of 2 to 4 letters is found when typed as initials, `nw` as
/// `N.W.` and as `N.W`. If its entry is not among the readings, that is because
/// a phrase that has the periods is (`c.r.`).
#[test]
fn repository_phrases_are_found_as_initials() {
    let dictionaries = dictionaries("dictionaries");
    let lookups = open(&dictionaries);
    let (mut missing, mut count, mut ruled_out) = (Vec::new(), 0, 0);
    for file in &dictionaries.files {
        let searched = [&lookups[&file.directory], &lookups[ALL]];
        for entry in &file.entries {
            for phrase in entry.phrases() {
                let Some(letters) = initials(phrase) else {
                    continue;
                };
                let without_last = letters.join(".");
                for text in [format!("{without_last}."), without_last] {
                    count += 1;
                    let tokens = tokenize(&text);
                    let normalized = normalize_tokens(&text, &tokens);
                    let found = find_phrases(searched, &tokens, &normalized)
                        .next()
                        .filter(|found| found.tokens() == (0..tokens.len()));
                    let is_reading = found.is_some_and(|found| {
                        found.readings().any(|reading| {
                            (reading.category, reading.canonical)
                                == (file.category, entry.canonical.as_str())
                        })
                    });
                    let dotted = dotted_spellings(&text);
                    let is_ruled_out = searched
                        .iter()
                        .any(|lookup| dotted.iter().any(|form| lookup.get(form).next().is_some()));
                    if is_ruled_out {
                        ruled_out += 1;
                    } else if !is_reading {
                        missing.push(format!("{}: {phrase:?} as {text:?}", file.path));
                    }
                }
            }
        }
    }
    println!("{count} spellings, {ruled_out} with a phrase that has the periods");
    assert!(count > 1_000, "only {count} spellings");
    assert!(ruled_out < count / 2, "{ruled_out} of {count} ruled out");
    assert!(missing.is_empty(), "not found:\n{}", missing.join("\n"));
}

/// The phrase's letters, each with its marks (`रो`, `ड`), if there are 2 to 4 of
/// them, nothing else, and the script has initials: the tokenizer joins no
/// Hangul syllables, and Han, kana, Thai, Lao, Khmer and Burmese are tokens of
/// other kinds.
fn initials(phrase: &str) -> Option<Vec<String>> {
    let has_no_initials = |c: char| {
        is_han_or_kana(c)
            || matches!(c, '\u{E00}'..='\u{EFF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17FF}')
            || matches!(c, '가'..='힣')
    };
    let mut letters: Vec<String> = Vec::new();
    for c in phrase.chars() {
        // A mark is one token with whatever is before it.
        let is_mark = tokenize(&format!(".{c}")).len() == 1;
        match letters.last_mut() {
            Some(letter) if is_mark => letter.push(c),
            _ if c.is_alphabetic() && !has_no_initials(c) => letters.push(uppercase(c)),
            _ => return None,
        }
    }
    (2..=4).contains(&letters.len()).then_some(letters)
}

/// The capital, or the letter itself if it has none of one character (`ß`).
fn uppercase(letter: char) -> String {
    let upper: String = letter.to_uppercase().collect();
    if upper.chars().count() == 1 {
        upper
    } else {
        letter.to_string()
    }
}

/// The match forms that keep the periods inside `initials`: with or without
/// the last one, and with or without a space after each of the others.
fn dotted_spellings(initials: &str) -> Vec<String> {
    let form = normalize(initials).text().to_owned();
    let letters: Vec<&str> = form.split_terminator('.').collect();
    let mut out = vec![String::new()];
    for (at, letter) in letters.iter().enumerate() {
        let is_last = at + 1 == letters.len();
        let ends: &[&str] = match (is_last, form.ends_with('.')) {
            (false, _) => &[".", ". "],
            (true, true) => &["", "."],
            (true, false) => &[""],
        };
        out = out
            .iter()
            .flat_map(|start| ends.iter().map(move |end| format!("{start}{letter}{end}")))
            .collect();
    }
    out
}

/// The phrase as it is, without the spaces after periods, and with a period
/// after every word that has none.
fn other_spellings(phrase: &str) -> BTreeSet<String> {
    let tokens = tokenize(phrase);
    let mut periods = String::new();
    for (index, token) in tokens.iter().enumerate() {
        let text = token.text(phrase).expect("is in the text");
        periods.push_str(text);
        let next = tokens.get(index + 1).map(|next| next.kind);
        if matches!(token.kind, TokenKind::Word | TokenKind::Alphanumeric)
            && !text.ends_with('.')
            && next.is_none_or(|kind| kind == TokenKind::Whitespace)
        {
            periods.push('.');
        }
    }
    [phrase.to_owned(), phrase.replace(". ", "."), periods].into()
}

/// What a phrase says about itself: its tokens and readings.
type Summary = (Range<usize>, Vec<(Category, String, bool, bool)>);

fn summary<const N: usize>(phrase: &Phrase<'_, Vec<u8>, N>) -> Summary {
    let mut readings: Vec<_> = phrase.readings().map(parts).collect();
    readings.sort();
    (phrase.tokens(), readings)
}

fn parts(reading: Reading<'_>) -> (Category, String, bool, bool) {
    (
        reading.category,
        reading.canonical.to_owned(),
        reading.is_canonical,
        reading.also_literal,
    )
}

/// The match forms of every phrase of the fixture, in any language, and all
/// that they start with.
static STARTS: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
    let files = dictionaries("testdata/dict/phrases").files;
    let mut out = BTreeSet::new();
    for phrase in files
        .iter()
        .flat_map(|f| &f.entries)
        .flat_map(Entry::phrases)
    {
        let form = normalize(phrase).text().to_owned();
        out.extend(form.char_indices().map(|(at, _)| form[..at].to_owned()));
        out.insert(form);
    }
    out
});

/// All the ways to read the tokens of `range` as a phrase, one string each,
/// without a limit, and whether some initials were read without their periods
/// for it. Written from the rules in the spec, one character at a
/// time, and without the lookup file.
fn ways(
    tokens: &[Token],
    normalized: &NormalizedTokens,
    range: Range<usize>,
) -> Vec<(String, bool)> {
    let mut ways = vec![(String::new(), false)];
    // The text so far, and the kind of its last token.
    let (mut before, mut last_kind) = (String::new(), None);
    for index in range {
        let (kind, text) = (tokens[index].kind, normalized.get(index).expect("is there"));
        if text.is_empty() || (text == " " && before.ends_with(' ')) {
            continue;
        }
        if (last_kind, kind) == (Some(TokenKind::Number), TokenKind::Number) {
            return Vec::new();
        }
        let is_after_word = matches!(last_kind, Some(TokenKind::Word | TokenKind::Alphanumeric))
            && !before.ends_with('.');
        let count = text.chars().count();
        let letters = text.replace('.', "");
        let mut joined = Vec::new();
        if kind == TokenKind::Word && letters != text {
            for (way, _) in &ways {
                joined.push((format!("{way}{letters}"), true));
                if before.ends_with('.') {
                    joined.push((format!("{way} {letters}"), true));
                }
            }
        }
        for (at, c) in text.chars().enumerate() {
            let is_in_word = kind == TokenKind::Word;
            let is_optional = c == '.'
                && at + 1 == count
                && if count == 1 {
                    is_after_word
                } else {
                    is_in_word
                };
            let can_follow_space = before.ends_with('.') && c != ' ' && (at == 0 || is_in_word);
            let mut next = BTreeSet::new();
            for (way, is_joined) in ways {
                next.insert((format!("{way}{c}"), is_joined));
                if can_follow_space {
                    next.insert((format!("{way} {c}"), is_joined));
                }
                if is_optional {
                    next.insert((way, is_joined));
                }
            }
            // The ones that no phrase starts with only take time.
            ways = next
                .into_iter()
                .filter(|(way, _)| STARTS.contains(way))
                .collect();
            before.push(c);
        }
        joined.retain(|(way, _)| STARTS.contains(way));
        ways.extend(joined);
        last_kind = Some(kind);
    }
    ways
}

/// The search, done the slow way: from each token, every range from the
/// longest to the shortest, looked up as a whole. Initials without their
/// periods count only if nothing else is found for the range.
fn slow_search(language: &str, tokens: &[Token], normalized: &NormalizedTokens) -> Vec<Summary> {
    let is_visible = |index: usize| normalized.get(index) != Some("");
    let mut out = Vec::new();
    let mut start = 0;
    while start < tokens.len() {
        let ends = (start + 1..=tokens.len()).rev();
        let found = ends
            .filter(|end| is_visible(start) && is_visible(end - 1))
            .flat_map(|end| [(end, false), (end, true)])
            .find_map(|(end, joined)| {
                let mut readings: BTreeMap<(Category, String), (bool, bool)> = BTreeMap::new();
                let ways = ways(tokens, normalized, start..end).into_iter();
                for (way, _) in ways.filter(|(_, is_joined)| *is_joined == joined) {
                    for reading in of_language(language).iter().flat_map(|l| l.get(&way)) {
                        let (category, canonical, is_canonical, also_literal) = parts(reading);
                        let flags = readings.entry((category, canonical)).or_default();
                        flags.0 |= is_canonical;
                        flags.1 |= also_literal;
                    }
                }
                let readings = readings.into_iter();
                let readings: Vec<_> = readings.map(|((a, b), (c, d))| (a, b, c, d)).collect();
                (!readings.is_empty()).then_some((start..end, readings))
            });
        start = found.as_ref().map_or(start + 1, |(range, _)| range.end);
        out.extend(found);
    }
    out
}

/// Text made of the fixture's words and what is special around them, periods
/// above all.
fn addresses() -> impl Strategy<Value = String> {
    const PARTS: &[&str] = &[
        "P.O.", "P.O", "p", "o", "PO", "Box", "St", "str", "Str.", "b", "n", "w", "N.W.", "nw",
        "north", "east", "end", "post", "general", "office", "C.R.", "cr", "U.S.", "u.s", "hwy",
        "M.L.K.", "mlk", "N.W", "P.O.B.", "Paul", "ing", "Martin", "Luther", "King", "h", "nr",
        "z", "5", "½", "1/2", "5a", "番", "地", "丁", "目", "ת", "ד", "רח'", ",", "-", "\n",
        "\u{200F}", "\u{AD}", "\u{200B}", "\u{200D}", "．",
    ];
    let part = prop_oneof![
        3 => proptest::sample::select(PARTS),
        2 => Just("."),
        2 => Just(" "),
    ];
    proptest::collection::vec(part, 0..24).prop_map(|parts| parts.concat())
}

fn any_text() -> impl Strategy<Value = String> {
    prop_oneof![
        4 => addresses(),
        1 => "[aponwbst. ]{0,40}",
        1 => any::<String>(),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    /// The search gives what the slow one does, for any text. So it is in
    /// order, finds the longest phrase, and loses nothing to its limit here.
    #[test]
    fn equals_a_slow_search(
        text in any_text(),
        language in proptest::sample::select(&["en", "de", "it", "he", "ja"][..]),
    ) {
        let tokens = tokenize(&text);
        let normalized = normalize_tokens(&text, &tokens);
        let found: Vec<_> = find_phrases(of_language(language), &tokens, &normalized).collect();
        let summaries: Vec<Summary> = found.iter().map(summary).collect();
        prop_assert_eq!(summaries, slow_search(language, &tokens, &normalized));
        for phrase in &found {
            let covered = &tokens[phrase.tokens()];
            let (first, last) = (&covered[0], &covered[covered.len() - 1]);
            prop_assert_eq!(phrase.stored().chars, first.chars.start..last.chars.end);
            prop_assert_eq!(phrase.stored().bytes, first.bytes.start..last.bytes.end);
        }
    }

    /// Tokens and normalized text that don't belong together give no useful
    /// result, but no panic either.
    #[test]
    fn mismatched_input_does_not_panic(text in any_text(), other in any_text()) {
        let (tokens, other_tokens) = (tokenize(&text), tokenize(&other));
        let normalized = normalize_tokens(&other, &other_tokens);
        for phrase in find_phrases(of_language("en"), &tokens, &normalized) {
            prop_assert!(phrase.tokens().end <= tokens.len());
            prop_assert!(phrase.readings().count() > 0);
        }
    }
}
