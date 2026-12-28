use std::collections::HashMap;
use std::fmt::Write as _;

use proptest::prelude::*;

use super::*;
use crate::route::tests::any_text;

pub(crate) const TEST: &str = include_str!("../../../../testdata/translit/tables/test.toml");
const TEST_NFD: &str = include_str!("../../../../testdata/translit/tables/test-nfd.toml");
const TEST_SPACED: &str = include_str!("../../../../testdata/translit/tables/test-spaced.toml");

pub(crate) fn test_table() -> &'static Table {
    static TABLE: LazyLock<Table> =
        LazyLock::new(|| Table::compile("test", TEST).expect("compiles"));
    &TABLE
}

fn nfd_table() -> &'static Table {
    static TABLE: LazyLock<Table> =
        LazyLock::new(|| Table::compile("test-nfd", TEST_NFD).expect("compiles"));
    &TABLE
}

fn spaced_table() -> &'static Table {
    static TABLE: LazyLock<Table> =
        LazyLock::new(|| Table::compile("test-spaced", TEST_SPACED).expect("compiles"));
    &TABLE
}

#[test]
fn compiler_and_reader_agree_on_the_constants() {
    assert_eq!((EDGE, NEGATED), (compile::EDGE, compile::NEGATED));
}

#[test]
fn widens_what_nfkc_does_and_nothing_else() {
    let nfkc = ComposingNormalizerBorrowed::new_nfkc();
    for c in '\0'..=char::MAX {
        let expected = match c {
            '\u{FF61}'..='\u{FF9F}' => nfkc.normalize(&c.to_string()).into_owned(),
            _ => c.to_string(),
        };
        assert_eq!(widened(c).to_string(), expected);
    }
}

/// Before the form, so that a letter and its voicing mark are one key.
#[test]
fn halfwidth_kana_are_widened_if_the_table_says_so() {
    let compile = |form: &str, key: &str| {
        let text = format!(
            "source = \"x\"\nlicense = \"MIT\"\nform = \"{form}\"\nwiden_halfwidth_kana = true\n\
             [classes]\nku = \"ク\"\n\
             [[rules]]\nafter = \"ku\"\nletters = {{ \"ッ\" = \"k\" }}\n\
             [letters]\n\"{key}\" = \"ga\"\n\"ク\" = \"ku\""
        );
        Table::compile("widens", &text).expect("compiles")
    };
    for table in [compile("nfc", "ガ"), compile("nfd", "カ\u{3099}")] {
        for text in ["ｶﾞ", "カﾞ", "ｶ\u{3099}", "ガ"] {
            assert_eq!(table.transliterate(text), "ga", "{text}");
        }
        assert_eq!(table.transliterate("ｯｸ 12½ ＡＢ ｱ｡"), "kku 12½ ＡＢ ア。");
        // Around the run too.
        let mut out = String::new();
        let run = RunText {
            before: "",
            text: "ッ",
            after: "ｸ",
        };
        table.apply(&run, &mut out);
        assert_eq!(out, "k");
    }
    // Any other table leaves them alone.
    assert_eq!(nfd_table().transliterate("ｶﾞ"), "ｶﾞ");
}

#[test]
fn every_shipped_table_opens() {
    assert_eq!(tables().len(), embedded::TABLES.len());
}

/// So the generic table can read any text that switches to it.
#[test]
fn the_generic_cyrillic_table_has_every_letter_of_the_others() {
    let (generic, others): (Vec<&Table>, Vec<&Table>) = tables()
        .iter()
        .filter(|table| table.name().starts_with("cyrillic"))
        .partition(|table| table.name() == "cyrillic");
    assert_eq!((generic.len(), others.len()), (1, 10));
    let is_cyrillic = |c| matches!(c, '\u{400}'..='\u{52F}');
    for table in others {
        for &c in table.singles.iter().filter(|&&c| is_cyrillic(c)) {
            assert!(generic[0].singles.contains(&c), "{}: {c}", table.name());
        }
        // Both cases, and no letter only inside a longer key.
        let keys = table.keys.stream().into_str_keys().expect("are text");
        for c in keys.iter().flat_map(|key| key.chars()) {
            assert!(table.singles.contains(&c), "{}: {c}", table.name());
            let upper = c.to_uppercase().next().expect("is one letter");
            assert!(table.singles.contains(&upper), "{}: {c}", table.name());
        }
    }
}

#[test]
fn keeps_name_source_and_license() {
    let table = test_table();
    assert_eq!(table.name(), "test");
    assert_eq!(table.source(), "hand-written");
    assert_eq!(table.license(), "MIT OR Apache-2.0");
}

#[test]
fn compiling_is_deterministic() {
    let bytes = compile::compile(TEST).expect("compiles");
    assert_eq!(bytes, compile::compile(TEST).expect("compiles"));
}

#[test]
fn engine_snapshots() {
    let mut out = String::new();
    for (table, groups) in [
        (
            test_table(),
            &[
                ("start of a word, after a vowel", "Ере ере 5е-е ае xе"),
                ("before a small letter", "Ша ША Ш Ца"),
                ("both sides", "ай айа й ай5 ай, ст"),
                ("negated", "га гд г"),
                ("falls back to a shorter key", "ого огон ого."),
                ("longest key", "тс тст キョウ キョ キ"),
                ("becomes nothing", "ть ь"),
                ("becomes a mark on the letter before", "ター カー ルー ー"),
                ("fullwidth and halfwidth kana", "ギンザビル ｷﾞﾝｻﾞﾋﾞﾙ ｻｰ ﾀｰ"),
                ("composed and decomposed", "ガ カ\u{3099} й и\u{306}"),
                ("no key", "ж 12½, № 5 Hôtel ｶ"),
            ][..],
        ),
        (
            nfd_table(),
            &[
                ("past marks", "Ψι Ψ\u{313}ι ΨΙ Θέ"),
                ("start, not past marks", "ντο πάντα άντ"),
                ("not at the start, before the end", "σ ισ ίσ σι ισ\u{301}"),
                ("the mark itself", "ή η"),
                ("decomposed letters", "ού ϋ ἀ"),
            ][..],
        ),
        (
            spaced_table(),
            &[
                ("next to each other", "山路 山 路 山川路"),
                ("next to a letter or number", "路88号 A号B ½路½ é路é"),
                ("a letter without a key", "ж路ж"),
                ("marks", "路\u{301}号 路\u{301}5"),
                ("brackets", "（路）号 路（号） (路)5 “路”号 路“号”"),
                ("ends of parts", "5#路 路，号 路，5 路。号 路、号 路:号"),
                ("other signs", "路-号 路/5 5-路 路,5 路+号 路’"),
                ("spaces already there", "路 5 号  路\t路"),
            ][..],
        ),
    ] {
        writeln!(out, "{}", table.name()).expect("writes");
        for (what, text) in groups {
            writeln!(
                out,
                "  {what}\n    {text}\n    {}",
                table.transliterate(text)
            )
            .expect("writes");
        }
    }
    insta::assert_snapshot!(out);
}

/// The conditions see what is around a run, in the form of the table.
#[test]
fn conditions_see_the_text_around_the_run() {
    let apply = |table: &Table, before, text, after| {
        let mut out = String::new();
        table.apply(
            &RunText {
                before,
                text,
                after,
            },
            &mut out,
        );
        out
    };
    let table = test_table();
    assert_eq!(apply(table, "", "е", ""), "ye");
    assert_eq!(apply(table, "x", "е", ""), "e");
    assert_eq!(apply(table, "x ", "е", ""), "ye");
    assert_eq!(apply(table, "", "ого", "x"), "ogo");
    // The last character of `έ` in NFD is a mark, and past it is `ε`.
    let table = nfd_table();
    assert_eq!(apply(table, "ν", "τ", ""), "d");
    assert_eq!(apply(table, "", "Θ", "έ"), "Th");
    assert_eq!(apply(table, "", "Θ", "\u{301}ε"), "Th");
}

/// Spaces too: a letter next to the run is in another script.
#[test]
fn spaces_see_the_text_around_the_run() {
    let apply = |before, after| {
        let mut out = String::new();
        let text = "路";
        spaced_table().apply(
            &RunText {
                before,
                text,
                after,
            },
            &mut out,
        );
        out
    };
    assert_eq!(apply("", ""), "lu");
    assert_eq!(apply("A", "B"), " lu ");
    assert_eq!(apply("A ", " B"), "lu");
    assert_eq!(apply("(", ")"), "lu");
    assert_eq!(apply(")", "("), " lu ");
}

/// All of them, also the rare ones.
#[test]
fn spaces_next_to_brackets_and_quotation_marks() {
    for (open, close) in [
        ('(', ')'),
        ('{', '}'),
        ('（', '）'),
        ('｛', '｝'),
        ('｢', '｣'),
        ('〔', '〕'),
        ('“', '”'),
        ('«', '»'),
    ] {
        let text = format!("路{open}路{close}路");
        let expected = format!("lu {open}lu{close} lu");
        assert_eq!(spaced_table().transliterate(&text), expected);
        assert_eq!(Reference::new(TEST_SPACED).transliterate(&text), expected);
    }
}

/// Marks in a row do not take quadratic time, and the limit is where the
/// README says it is.
#[test]
fn looks_past_30_marks() {
    let text = |marks: usize| format!("Θ{}ε", "\u{301}".repeat(marks));
    let table = nfd_table();
    assert!(table.transliterate(&text(30)).starts_with("Th"));
    assert!(table.transliterate(&text(31)).starts_with("TH"));
}

#[test]
fn compile_errors() {
    const HEAD: &str = "source = \"x\"\nlicense = \"MIT\"\nform = \"nfc\"\n";
    let cases = [
        ("not TOML", "source =".to_owned()),
        ("empty", String::new()),
        (
            "no license",
            "source = \"x\"\nform = \"nfc\"\nletters = { a = \"b\" }".to_owned(),
        ),
        (
            "bad form",
            "source = \"x\"\nlicense = \"MIT\"\nform = \"nfkc\"\nletters = { a = \"b\" }"
                .to_owned(),
        ),
        (
            "unknown field",
            format!("{HEAD}letter = {{}}\n[letters]\na = \"b\""),
        ),
        (
            "the same key twice",
            format!("{HEAD}[letters]\na = \"b\"\na = \"c\""),
        ),
        (
            "keys of a wrong length or form",
            format!(
                "{HEAD}[letters]\n\"\" = \"b\"\naaaaaaaaaaaaaaaaa = \"b\"\n\"e\\u0301\" = \"e\""
            ),
        ),
        ("not a text", format!("{HEAD}[letters]\na = 1")),
        (
            "classes",
            format!(
                "{HEAD}[classes]\nend = \"a\"\nnone = \"\"\ntwice = \"aa\"\n\
                 form = \"\\u212B\"\n[letters]\na = \"b\""
            ),
        ),
        (
            "unknown class, wrong edge",
            format!("{HEAD}[[rules]]\nbefore = [\"vowel\", \"!end\"]\nletters = {{ a = \"b\" }}"),
        ),
        (
            "widening",
            format!("{HEAD}widen_halfwidth_kana = \"yes\"\n[letters]\na = \"b\""),
        ),
        (
            "halfwidth kana that are widened",
            format!(
                "{HEAD}widen_halfwidth_kana = true\n[classes]\nka = \"カｶ\"\n\
                 [[rules]]\nafter = \"ka\"\nletters = {{ \"ｷﾞ\" = \"gi\", \"キ\" = \"ki\" }}"
            ),
        ),
        ("spaced", format!("{HEAD}spaced = 1\n[letters]\na = \"b\"")),
        (
            "a character twice in readings",
            format!("{HEAD}[readings]\nb = \"axa\"\nc = \"yx\""),
        ),
        (
            "a character in readings and letters",
            format!("{HEAD}[letters]\na = \"b\"\nxy = \"c\"\n[readings]\nb = \"xya\""),
        ),
        (
            "readings of no characters, or not in the form",
            format!("{HEAD}[readings]\nb = \"\"\nc = 1\nd = \"\\u212B\""),
        ),
        (
            "readings that are not a table",
            format!("readings = \"a\"\n{HEAD}"),
        ),
        (
            "a rule that never applies",
            format!(
                "{HEAD}[[rules]]\nbefore = \"start\"\nletters = {{ a = \"b\" }}\n\
                 [[rules]]\nbefore = \"start\"\nletters = {{ a = \"c\", b = \"d\" }}"
            ),
        ),
        (
            "rules without conditions or letters",
            format!(
                "{HEAD}[[rules]]\nletters = {{ a = \"b\" }}\n\
                 [[rules]]\nbefore = []\nskip_marks = 1\nto = \"x\""
            ),
        ),
    ];
    let mut out = String::new();
    for (what, text) in cases {
        let error = Table::compile("bad", &text).expect_err(what);
        writeln!(out, "## {what}\n{error}\n").expect("writes");
    }
    insta::assert_snapshot!(out);
}

/// Bytes that are cut off or changed never open as something that panics.
#[test]
fn damaged_bytes_do_not_panic() {
    let bytes = compile::compile(TEST).expect("compiles");
    let keys = test_table().keys.as_bytes().len();
    for len in 0..bytes.len() {
        let cut = bytes[..len].to_vec();
        assert!(Table::open(Cow::Borrowed("cut"), Cow::Owned(cut)).is_none());
    }
    // Not in the FST, which its crate trusts.
    for at in 0..bytes.len() - keys {
        let mut changed = bytes.clone();
        changed[at] ^= 0x55;
        if let Some(table) = Table::open(Cow::Borrowed("changed"), Cow::Owned(changed)) {
            table.transliterate("Ере ай огон タービ");
        }
    }
}

/// One rule as the table's file has it.
struct Naive {
    key: Vec<char>,
    to: String,
    before: Vec<String>,
    after: Vec<String>,
    skip_marks: bool,
}

/// The README's rules, written the simplest way: every key is tried at every
/// position.
struct Reference {
    is_nfd: bool,
    widens_kana: bool,
    is_spaced: bool,
    classes: toml::Table,
    /// By the first character of their key, which only saves time.
    rules: HashMap<char, Vec<Naive>>,
}

impl Reference {
    fn new(text: &str) -> Self {
        let toml: toml::Table = text.parse().expect("parses");
        let mut rules = Vec::new();
        let empty = toml::Table::new();
        let part = |name: &str| match toml.get(name) {
            Some(part) => part.as_table().expect("is a table"),
            None => &empty,
        };
        let mut read = |rule: &toml::Table| {
            let names = |field: &str| match rule.get(field) {
                None => Vec::new(),
                Some(toml::Value::Array(names)) => names
                    .iter()
                    .map(|name| name.as_str().expect("is a text").to_owned())
                    .collect(),
                Some(name) => vec![name.as_str().expect("is a text").to_owned()],
            };
            let letters = rule.get("letters").and_then(toml::Value::as_table);
            for (key, to) in letters.into_iter().flatten() {
                rules.push(Naive {
                    key: key.chars().collect(),
                    to: to.as_str().expect("is a text").to_owned(),
                    before: names("before"),
                    after: names("after"),
                    skip_marks: rule.contains_key("skip_marks"),
                });
            }
        };
        let conditional = toml.get("rules").and_then(toml::Value::as_array);
        conditional
            .into_iter()
            .flatten()
            .for_each(|rule| read(rule.as_table().expect("is a table")));
        read(&toml);
        for (to, chars) in part("readings") {
            for c in chars.as_str().expect("is a text").chars() {
                let letters = toml::Table::from_iter([(c.to_string(), to.clone().into())]);
                read(&toml::Table::from_iter([(
                    "letters".into(),
                    letters.into(),
                )]));
            }
        }
        // Stable, so rules of equal length stay in order.
        rules.sort_by_key(|rule| std::cmp::Reverse(rule.key.len()));
        let mut by_first: HashMap<char, Vec<Naive>> = HashMap::new();
        for rule in rules {
            by_first.entry(rule.key[0]).or_default().push(rule);
        }
        Self {
            is_nfd: toml["form"].as_str() == Some("nfd"),
            widens_kana: toml.contains_key("widen_halfwidth_kana"),
            is_spaced: toml.contains_key("spaced"),
            classes: part("classes").clone(),
            rules: by_first,
        }
    }

    fn holds(&self, names: &[String], neighbor: Option<char>) -> bool {
        names.is_empty()
            || names.iter().any(|name| {
                let class = name.trim_start_matches('!');
                let holds = if class == "start" || class == "end" {
                    neighbor.is_none_or(|c| !is_word(c))
                } else {
                    let class = self.classes[class].as_str().expect("is a text");
                    neighbor.is_some_and(|c| class.contains(c))
                };
                holds != name.starts_with('!')
            })
    }

    fn transliterate(&self, text: &str) -> String {
        let nfc = ComposingNormalizerBorrowed::new_nfc();
        let nfd = DecomposingNormalizerBorrowed::new_nfd();
        let nfkc = ComposingNormalizerBorrowed::new_nfkc();
        let widen = |c: char| match c {
            '｡'..='ﾟ' if self.widens_kana => nfkc.normalize(&c.to_string()).into_owned(),
            _ => c.to_string(),
        };
        let text: String = text.chars().map(widen).collect();
        let text = if self.is_nfd {
            nfd.normalize(&text)
        } else {
            nfc.normalize(&text)
        };
        let text: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut at = 0;
        // Where a key and the marks after it ended.
        let mut ends = Vec::new();
        while at < text.len() {
            let rules = self.rules.get(&text[at]).into_iter().flatten();
            let rule = { rules }.find(|rule| {
                let end = at + rule.key.len();
                let next = |mut chars: Vec<char>| {
                    if rule.skip_marks {
                        chars.retain(|&c| !is_mark(c));
                    }
                    chars.first().copied()
                };
                text[at..].starts_with(&rule.key)
                    && self.holds(
                        &rule.before,
                        next(text[..at].iter().rev().copied().collect()),
                    )
                    && self.holds(&rule.after, next(text[end..].to_vec()))
            });
            let end = at + rule.map_or(1, |rule| rule.key.len());
            let marks = text[end..].iter().take_while(|&&c| is_mark(c)).count();
            if self.is_spaced && at > 0 {
                let (left, right) = (text[at - 1], text[at]);
                // Every bracket and quotation mark that Unicode has.
                let opens = matches!(
                    CATEGORIES.get(right),
                    GeneralCategory::OpenPunctuation | GeneralCategory::InitialPunctuation
                );
                let closes = matches!(
                    CATEGORIES.get(left),
                    GeneralCategory::ClosePunctuation | GeneralCategory::FinalPunctuation
                );
                let after_a_key =
                    ends.contains(&at) && (is_word(right) && !is_mark(right) || opens);
                let before_a_key = rule.is_some()
                    && (is_word(left) || closes || "#,.:;!?＃，．：；！？、。".contains(left));
                if after_a_key || before_a_key {
                    out.push(' ');
                }
            }
            if rule.is_some() {
                ends.push(end + marks);
            }
            match rule {
                Some(rule) => out.push_str(&rule.to),
                None => out.push(text[at]),
            }
            at = end;
        }
        nfc.normalize(&out).into_owned()
    }
}

/// Text of the characters the test tables have rules for, and a few others.
fn table_text() -> impl Strategy<Value = String> {
    "[абвгдеийнорстуцчшщюяЕШЦьжアカガキギョウサザタダビルンーｷｻﾀﾋﾙﾝｰﾞ\
     αεηθινοπσςτυΘΨάέήίόύ\u{300}\u{301}\u{306}\u{313}\u{3099}a5½ ,’-]{0,24}\
     |[山川路道号Aжé5½#()（）“”，。、:/ \u{301}-]{0,24}"
}

proptest! {
    #[test]
    fn agrees_with_the_reference(text in prop_oneof![table_text(), any_text()]) {
        for (table, source) in [
            (test_table(), TEST),
            (nfd_table(), TEST_NFD),
            (spaced_table(), TEST_SPACED),
        ] {
            let expected = Reference::new(source).transliterate(&text);
            prop_assert_eq!(table.transliterate(&text), expected, "{}", table.name());
        }
    }

    #[test]
    fn shipped_tables_agree_with_the_reference(
        text in prop_oneof![
            any_text(),
            "[ぁ-ゟァ-ヿ｡-ﾟ\u{3099}\u{309A}5 -]{0,24}",
            "[\u{400}-\u{45F}\u{490}-\u{4FF}’\u{301}5 -]{0,24}",
            "[аеёиоуыэйъьАЕЁЫЭЙЪЖШтсшчЎў ]{0,24}",
            "([一-龥长重都胡同厦门銀行大栅栏〇]|六合区|[5A#()（）“”，。、 -]){0,16}",
        ],
    ) {
        static REFERENCES: LazyLock<Vec<Reference>> = LazyLock::new(|| {
            let source = |table: &Table| {
                let path = format!("{}/tables/{}.toml", env!("CARGO_MANIFEST_DIR"), table.name());
                std::fs::read_to_string(path).expect("reads")
            };
            tables().iter().map(|table| Reference::new(&source(table))).collect()
        });
        for (table, reference) in tables().iter().zip(REFERENCES.iter()) {
            prop_assert_eq!(table.transliterate(&text), reference.transliterate(&text), "{}", table.name());
        }
    }

    #[test]
    fn composed_and_decomposed_text_agree(text in prop_oneof![table_text(), any_text()]) {
        let nfc = ComposingNormalizerBorrowed::new_nfc().normalize(&text).into_owned();
        let nfd = DecomposingNormalizerBorrowed::new_nfd().normalize(&text).into_owned();
        for table in [test_table(), nfd_table(), spaced_table()].into_iter().chain(tables()) {
            let expected = table.transliterate(&text);
            prop_assert_eq!(&table.transliterate(&nfc), &expected);
            prop_assert_eq!(&table.transliterate(&nfd), &expected);
        }
    }

    /// Text without a key is only put in NFC.
    #[test]
    fn text_without_a_key_is_unchanged(text in "[a-zà-ÿ0-9½№ ,./()-]{0,40}") {
        let nfc = ComposingNormalizerBorrowed::new_nfc().normalize(&text).into_owned();
        prop_assert_eq!(test_table().transliterate(&text), nfc);
    }
}
