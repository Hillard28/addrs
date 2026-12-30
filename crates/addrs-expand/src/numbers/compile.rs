//! Checks the number files (`docs/spec/number-words.md`, W1 to W4 and W6) and writes
//! them as Rust. `build.rs` includes this file by path, so it uses nothing else
//! of the crate.

use std::fmt::Write as _;

use icu_normalizer::ComposingNormalizerBorrowed;
use toml::{Table, Value};

const COMMIT_LEN: usize = 40;
/// The sources and licenses that a dictionary file can have.
const LICENSES: [(&[&str], &str); 3] = [
    (&["libpostal"], "MIT"),
    (&["addrs"], "MIT OR Apache-2.0"),
    (&["libpostal", "addrs"], "MIT"),
];
const MAX_VALUE: u64 = 1_000_000_000_000_000;

/// The Rust expression of a `Rules` for the file of `language`, or everything
/// wrong with it.
pub fn compile(language: &str, text: &str) -> Result<String, Vec<String>> {
    let table = text
        .parse::<Table>()
        .map_err(|err| vec![err.to_string().trim_end().to_owned()])?;
    let mut problems = Vec::new();
    let mut file = Fields::new("the file", &table, &mut problems);
    file.only(&["meta", "reading", "rule", "ordinal_ending"]);
    let meta = file.table("meta");
    let reading = file.table("reading");
    let rules = file.tables("rule");
    let endings = file.tables("ordinal_ending");

    match meta {
        Some(meta) => check_meta(language, meta, &mut problems),
        None => problems.push("W1: there is no [meta]".to_owned()),
    }
    let mut joins_pairs = false;
    if let Some(reading) = reading {
        let mut fields = Fields::new("[reading]", reading, &mut problems);
        fields.only(&["joins_pairs"]);
        joins_pairs = fields.flag("joins_pairs");
    }
    if rules.is_empty() {
        problems.push("W1: there is no [[rule]]".to_owned());
    }
    let mut out = format!("Rules {{ language: {language:?}, joins_pairs: {joins_pairs}, words: &[");
    for (at, rule) in rules.iter().enumerate() {
        write_rule(&mut out, at + 1, rule, &mut problems);
    }
    out.push_str("], endings: &[");
    for (at, ending) in endings.iter().enumerate() {
        write_ending(&mut out, at + 1, ending, &mut problems);
    }
    out.push_str("] }");
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(problems)
    }
}

fn check_meta(language: &str, meta: &Table, problems: &mut Vec<String>) {
    let mut fields = Fields::new("[meta]", meta, problems);
    fields.only(&[
        "language",
        "sources",
        "license",
        "upstream_commit",
        "upstream_files",
    ]);
    if fields.text("language") != Some(language) {
        fields.report("W1", &format!("`language` is not {language:?}"));
    }
    let sources = fields.texts("sources");
    let license = fields.text("license");
    if !LICENSES.contains(&(sources.as_slice(), license.unwrap_or(""))) {
        fields.report("W2", "`sources` and `license` do not go together");
    }
    let commit = fields.text("upstream_commit");
    let files = fields.texts("upstream_files");
    let is_right = if sources.contains(&"libpostal") {
        let is_hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
        commit.is_some_and(|commit| commit.len() == COMMIT_LEN && commit.bytes().all(is_hex))
            && files == [format!("resources/numex/{language}.yaml")]
    } else {
        commit.is_none() && files.is_empty()
    };
    if !is_right {
        fields.report(
            "W2",
            "`upstream_commit` and `upstream_files` do not fit `sources`",
        );
    }
}

fn write_rule(out: &mut String, number: usize, rule: &Table, problems: &mut Vec<String>) {
    let mut fields = Fields::new(&format!("[[rule]] {number}"), rule, problems);
    fields.only(&[
        "kind",
        "value",
        "words",
        "left",
        "left_words",
        "right",
        "right_words",
        "right_below",
        "never_last",
    ]);
    let kind = fields.text("kind");
    if !matches!(kind, Some("cardinal" | "ordinal")) {
        fields.report("W1", "`kind` is not \"cardinal\" or \"ordinal\"");
    }
    let is_cardinal = kind == Some("cardinal");
    let value = rule.get("value").and_then(Value::as_integer);
    let value = value.and_then(|value| u64::try_from(value).ok());
    let value = value.filter(|&value| value <= MAX_VALUE);
    if value.is_none() {
        fields.report("W1", "`value` is not a number from 0 to 10^15");
    }
    let value = value.unwrap_or(0);
    let words = fields.phrases("words");
    if words.is_empty() {
        fields.report("W1", "there are no `words`");
    }
    let left_words = fields.words("left_words");
    let right_words = fields.words("right_words");
    let never_last = fields.flag("never_last");
    let has_right = match fields.text("right") {
        None => false,
        Some("add") => true,
        Some(_) => {
            fields.report("W1", "`right` is not \"add\"");
            true
        }
    };

    let is_power = value.checked_ilog10().map(|log| 10u64.pow(log)) == Some(value);
    let (left, fits) = match fields.text("left") {
        None => ("Left::None".to_owned(), true),
        Some("add") => (
            format!("Left::Add(&{left_words:?})"),
            (20..=90).contains(&value) && value.is_multiple_of(10) && !left_words.is_empty(),
        ),
        Some("multiply") => ("Left::Multiply".to_owned(), is_power && value >= 100),
        Some("digit") => (
            "Left::Digit".to_owned(),
            is_cardinal && value == 0 && !has_right && !never_last,
        ),
        Some(_) => {
            fields.report("W1", "`left` is not \"add\", \"multiply\" or \"digit\"");
            ("Left::None".to_owned(), true)
        }
    };
    if !fits {
        fields.report("W4", "`left` does not fit the rest of the rule");
    }
    if !left_words.is_empty() && fields.text("left") != Some("add") {
        fields.report("W4", "`left_words` without `left = \"add\"`");
    }
    if has_right && value < if is_cardinal { 20 } else { 10 } {
        fields.report(
            "W4",
            "`right` is only for cardinals from 20 up and ordinals from 10 up",
        );
    }
    if !right_words.is_empty() && !(has_right && is_cardinal) {
        fields.report("W4", "`right_words` without `right`, or for an ordinal");
    }
    let right_below = fields.get("right_below", |value| {
        value
            .as_integer()
            .and_then(|value| u64::try_from(value).ok())
    });
    if right_below.is_some_and(|below| !has_right || !(2..=value).contains(&below)) {
        fields.report("W4", "`right_below` does not fit the rest of the rule");
    }
    // Every number added is below the largest power of ten in the value.
    let place = value.checked_ilog10().map_or(0, |log| 10u64.pow(log));
    let room = if has_right {
        right_below.unwrap_or(place)
    } else {
        0
    };
    if never_last && !is_cardinal {
        fields.report("W4", "`never_last` is only for cardinals");
    }
    let _ = write!(
        out,
        "(&{words:?}, Word {{ value: {value}, is_ordinal: {}, left: {left}, \
         room: {room}, right_words: &{right_words:?}, never_last: {never_last} }}),",
        !is_cardinal
    );
}

fn write_ending(out: &mut String, number: usize, ending: &Table, problems: &mut Vec<String>) {
    let mut fields = Fields::new(&format!("[[ordinal_ending]] {number}"), ending, problems);
    fields.only(&[
        "write",
        "read",
        "number_ends_with",
        "except",
        "before_words",
        "before_any_word",
        "after",
        "then",
    ]);
    let write = fields.text("write");
    if let Some(write) = write {
        fields.check_word(write);
    }
    let read = fields.words("read");
    if write.is_none() && read.is_empty() {
        fields.report("W1", "it has neither `write` nor `read`");
    }
    let number_ends_with = fields.texts("number_ends_with");
    let except = fields.texts("except");
    let is_digits = |text: &&str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    if !number_ends_with.iter().chain(&except).all(is_digits) {
        fields.report("W1", "a condition is not digits");
    }
    let before_words = fields.words("before_words");
    let before_any_word = fields.flag("before_any_word");
    if !before_words.is_empty() && before_any_word {
        fields.report("W6", "both `before_words` and `before_any_word`");
    }
    let after = fields.texts("after");
    let mut places = String::new();
    for place in &after {
        places.push_str(match *place {
            "start" => "After::Start, ",
            "number" => "After::Number, ",
            _ => {
                fields.report(
                    "W1",
                    "`after` has something else than \"start\" and \"number\"",
                );
                continue;
            }
        });
    }
    if !after.is_empty() && before_words.is_empty() && !before_any_word {
        fields.report("W6", "`after` without `before_words` or `before_any_word`");
    }
    let then = match fields.text("then") {
        None => "None",
        Some("nothing") => "Some(Then::Nothing)",
        Some("no_number") => "Some(Then::NoNumber)",
        Some(_) => {
            fields.report("W1", "`then` is not \"nothing\" or \"no_number\"");
            "None"
        }
    };
    if then != "None" && before_words.is_empty() {
        fields.report("W6", "`then` without `before_words`");
    }
    let _ = write!(
        out,
        "Ending {{ write: {write:?}, read: &{read:?}, \
         number_ends_with: &{number_ends_with:?}, except: &{except:?}, \
         before_words: &{before_words:?}, before_any_word: {before_any_word}, \
         after: &[{places}], then: {then} }},"
    );
}

/// The fields of a table, with what is wrong with them.
struct Fields<'a, 'p> {
    name: String,
    table: &'a Table,
    problems: &'p mut Vec<String>,
}

impl<'a, 'p> Fields<'a, 'p> {
    fn new(name: &str, table: &'a Table, problems: &'p mut Vec<String>) -> Self {
        Self {
            name: name.to_owned(),
            table,
            problems,
        }
    }

    fn report(&mut self, rule: &str, problem: &str) {
        self.problems
            .push(format!("{rule}: {}: {problem}", self.name));
    }

    fn only(&mut self, names: &[&str]) {
        for name in self.table.keys() {
            if !names.contains(&name.as_str()) {
                self.report("W1", &format!("unknown field `{name}`"));
            }
        }
    }

    /// A field of the type that `read` takes, if it is there.
    fn get<T>(&mut self, name: &str, read: impl Fn(&'a Value) -> Option<T>) -> Option<T> {
        let value = self.table.get(name)?;
        let out = read(value);
        if out.is_none() {
            self.report("W1", &format!("`{name}` has the wrong type, or is empty"));
        }
        out
    }

    fn text(&mut self, name: &str) -> Option<&'a str> {
        self.get(name, Value::as_str)
    }

    fn flag(&mut self, name: &str) -> bool {
        self.get(name, Value::as_bool).unwrap_or(false)
    }

    fn table(&mut self, name: &str) -> Option<&'a Table> {
        self.get(name, Value::as_table)
    }

    fn list<T>(&mut self, name: &str, read: impl Fn(&'a Value) -> Option<T>) -> Vec<T> {
        let read_all = |value: &'a Value| {
            let items = value.as_array().filter(|items| !items.is_empty())?;
            items.iter().map(&read).collect()
        };
        self.get(name, read_all).unwrap_or_default()
    }

    fn tables(&mut self, name: &str) -> Vec<&'a Table> {
        self.list(name, Value::as_table)
    }

    fn texts(&mut self, name: &str) -> Vec<&'a str> {
        self.list(name, Value::as_str)
    }

    fn words(&mut self, name: &str) -> Vec<&'a str> {
        let words = self.texts(name);
        for word in &words {
            self.check_word(word);
        }
        words
    }

    /// Words, or several with single spaces between them.
    fn phrases(&mut self, name: &str) -> Vec<&'a str> {
        let phrases = self.texts(name);
        for word in phrases.iter().flat_map(|phrase| phrase.split(' ')) {
            self.check_word(word);
        }
        phrases
    }

    fn check_word(&mut self, word: &str) {
        let is_word = !word.is_empty()
            && word.chars().all(char::is_alphabetic)
            && word.to_lowercase() == word
            && ComposingNormalizerBorrowed::new_nfc().is_normalized(word);
        if !is_word {
            self.report(
                "W3",
                &format!("{word:?} is not letters in lowercase and NFC"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::compile;

    const META: &str =
        "[meta]\nlanguage = \"xx\"\nsources = [\"addrs\"]\nlicense = \"MIT OR Apache-2.0\"\n";
    const RULE: &str = "[[rule]]\nkind = \"cardinal\"\nvalue = 1\nwords = [\"one\"]\n";

    #[track_caller]
    fn assert_problem(text: &str, expected: &str) {
        let problems = compile("xx", text).expect_err("has a problem");
        assert!(
            problems.iter().any(|problem| problem.contains(expected)),
            "no {expected:?} in {problems:?}"
        );
    }

    #[test]
    fn accepts_a_small_file() {
        compile("xx", &format!("{META}{RULE}")).expect("compiles");
    }

    #[test]
    fn every_check_finds_its_problem() {
        let with_rule = |rule: &str| format!("{META}{RULE}[[rule]]\n{rule}");
        let with_ending = |ending: &str| format!("{META}{RULE}[[ordinal_ending]]\n{ending}");
        for (text, expected) in [
            ("[meta".to_owned(), "TOML"),
            (RULE.to_owned(), "W1: there is no [meta]"),
            (META.to_owned(), "W1: there is no [[rule]]"),
            (
                format!("{META}{RULE}[other]\n"),
                "W1: the file: unknown field `other`",
            ),
            (
                format!("{META}{RULE}[reading]\njoins_pairs = 1\n"),
                "W1: [reading]: `joins_pairs`",
            ),
            (
                format!("{META}{RULE}").replace("xx", "yy"),
                "W1: [meta]: `language`",
            ),
            (
                format!("{META}{RULE}").replace("MIT OR Apache-2.0", "MIT"),
                "W2",
            ),
            (format!("{META}upstream_commit = \"0\"\n{RULE}"), "W2"),
            (
                with_rule("kind = \"other\"\nvalue = 2\nwords = [\"two\"]"),
                "W1: [[rule]] 2: `kind`",
            ),
            (
                with_rule("kind = \"cardinal\"\nvalue = -2\nwords = [\"two\"]"),
                "`value`",
            ),
            (
                with_rule("kind = \"cardinal\"\nvalue = 2\nwords = []"),
                "`words`",
            ),
            (
                with_rule("kind = \"cardinal\"\nvalue = 2\nwords = [\"Two\"]"),
                "W3",
            ),
            (
                with_rule("kind = \"cardinal\"\nvalue = 2\nwords = [\"two-\"]"),
                "W3",
            ),
            (
                with_rule("kind = \"cardinal\"\nvalue = 200\nwords = [\"x\"]\nleft = \"multiply\""),
                "W4: [[rule]] 2: `left`",
            ),
            (
                with_rule("kind = \"cardinal\"\nvalue = 20\nwords = [\"x\"]\nleft = \"add\""),
                "W4: [[rule]] 2: `left`",
            ),
            (
                with_rule("kind = \"ordinal\"\nvalue = 0\nwords = [\"x\"]\nleft = \"digit\""),
                "W4: [[rule]] 2: `left`",
            ),
            (
                with_rule("kind = \"ordinal\"\nvalue = 9\nwords = [\"x\"]\nright = \"add\""),
                "W4: [[rule]] 2: `right`",
            ),
            (
                with_rule("kind = \"cardinal\"\nvalue = 10\nwords = [\"x\"]\nright = \"add\""),
                "W4: [[rule]] 2: `right`",
            ),
            (
                with_rule(
                    "kind = \"ordinal\"\nvalue = 20\nwords = [\"x\"]\nright = \"add\"\n\
                     right_words = [\"y\"]",
                ),
                "W4: [[rule]] 2: `right_words`",
            ),
            (
                with_rule("kind = \"cardinal\"\nvalue = 60\nwords = [\"x\"]\nright_below = 20"),
                "W4: [[rule]] 2: `right_below`",
            ),
            (
                with_rule(
                    "kind = \"cardinal\"\nvalue = 60\nwords = [\"x\"]\nright = \"add\"\n\
                     right_below = 70",
                ),
                "W4: [[rule]] 2: `right_below`",
            ),
            (
                with_rule("kind = \"cardinal\"\nvalue = 17\nwords = [\"dix  sept\"]"),
                "W3",
            ),
            (
                with_rule("kind = \"ordinal\"\nvalue = 2\nwords = [\"x\"]\nnever_last = true"),
                "W4: [[rule]] 2: `never_last`",
            ),
            (
                with_rule("kind = \"cardinal\"\nvalue = 2\nwords = [\"x\"]\nleft_words = [\"y\"]"),
                "W4: [[rule]] 2: `left_words`",
            ),
            (
                with_rule("kind = \"cardinal\"\nvalue = 2\nwords = [\"x\"]\nright_words = [\"y\"]"),
                "W4: [[rule]] 2: `right_words`",
            ),
            (
                with_ending("except = [\"1\"]"),
                "neither `write` nor `read`",
            ),
            (with_ending("write = \".\""), "W3"),
            (
                with_ending("write = \"th\"\nexcept = [\"x\"]"),
                "not digits",
            ),
            (
                with_ending("write = \"e\"\nbefore_words = [\"x\"]\nbefore_any_word = true"),
                "W6: [[ordinal_ending]] 1: both",
            ),
            (
                with_ending("write = \"e\"\nafter = [\"start\"]"),
                "W6: [[ordinal_ending]] 1: `after`",
            ),
            (
                with_ending("write = \"e\"\nbefore_any_word = true\nthen = \"nothing\""),
                "W6: [[ordinal_ending]] 1: `then`",
            ),
            (
                with_ending("write = \"e\"\nbefore_any_word = true\nafter = [\"word\"]"),
                "W1: [[ordinal_ending]] 1: `after`",
            ),
            (
                with_ending("write = \"e\"\nbefore_words = [\"x\"]\nthen = \"word\""),
                "W1: [[ordinal_ending]] 1: `then`",
            ),
            (with_ending("write = \"e\"\nbefore_words = [\"av.\"]"), "W3"),
        ] {
            assert_problem(&text, expected);
        }
    }
}
