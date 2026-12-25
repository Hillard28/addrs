//! The table engine. `tables/README.md` describes the tables and how they are
//! matched.

#[cfg(any(test, feature = "build"))]
mod compile;
#[cfg(test)]
pub(crate) mod tests;

use std::borrow::Cow;
use std::fmt;
use std::sync::LazyLock;

use fst::Streamer as _;
use fst::raw::{Fst, Output};
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup};
use icu_properties::{CodePointMapData, CodePointMapDataBorrowed};

#[cfg(any(test, feature = "build"))]
pub use compile::CompileError;

use crate::runs::{RunText, is_letter_outside_latin};

/// As in `compile`, which `build.rs` has too.
const EDGE: u32 = 0x7FFF_FFFF;
const NEGATED: u32 = 0x8000_0000;

/// The most marks a condition looks past: as many as a text in Unicode's
/// Stream-Safe Text Format has in a row. Without a limit, a long row of marks
/// would take quadratic time.
const MAX_MARKS: usize = 30;

/// The vowels that a syllable of pinyin can start with, with their tones.
const VOWELS: [char; 19] = [
    'a', 'ā', 'á', 'ǎ', 'à', 'o', 'ō', 'ó', 'ǒ', 'ò', 'e', 'ē', 'é', 'ě', 'è', 'ê', 'ế', 'ề', 'ḗ',
];

/// What U+FF61 to U+FF9F become if a table widens halfwidth kana: the same as
/// in NFKC. The last two are the voicing marks, which NFC joins to the kana
/// before them.
const WIDENED: [char; 63] = [
    '。', '「', '」', '、', '・', 'ヲ', 'ァ', 'ィ', 'ゥ', 'ェ', 'ォ', 'ャ', 'ュ', 'ョ', 'ッ', 'ー',
    'ア', 'イ', 'ウ', 'エ', 'オ', 'カ', 'キ', 'ク', 'ケ', 'コ', 'サ', 'シ', 'ス', 'セ', 'ソ', 'タ',
    'チ', 'ツ', 'テ', 'ト', 'ナ', 'ニ', 'ヌ', 'ネ', 'ノ', 'ハ', 'ヒ', 'フ', 'ヘ', 'ホ', 'マ', 'ミ',
    'ム', 'メ', 'モ', 'ヤ', 'ユ', 'ヨ', 'ラ', 'リ', 'ル', 'レ', 'ロ', 'ワ', 'ン', '\u{3099}',
    '\u{309A}',
];

/// The compiled files of `tables/`, by name: `TABLES: &[(&str, &[u8])]`.
mod embedded {
    include!(concat!(env!("OUT_DIR"), "/tables.rs"));
}

/// The tables this crate ships, in the order of their names.
pub fn tables() -> &'static [Table] {
    static OPEN: LazyLock<Vec<Table>> = LazyLock::new(|| {
        // Bytes that `compile` wrote always open, and a test opens them all.
        let open = |&(name, bytes)| Table::open(Cow::Borrowed(name), Cow::Borrowed(bytes));
        embedded::TABLES.iter().filter_map(open).collect()
    });
    &OPEN
}

/// A table that turns one script into Latin.
pub struct Table {
    name: Cow<'static, str>,
    source: String,
    license: String,
    form: Form,
    widens_kana: bool,
    is_spaced: bool,
    /// Each in order.
    classes: Vec<Vec<char>>,
    outputs: String,
    rules: Vec<Rule>,
    /// The rules of a key, in the order they are tried.
    lists: Vec<Vec<u32>>,
    keys: Fst<Cow<'static, [u8]>>,
    /// The keys of one character, in order.
    singles: Vec<char>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    Nfc,
    Nfd,
}

struct Rule {
    skip_marks: bool,
    before: Vec<u32>,
    after: Vec<u32>,
    to: std::ops::Range<usize>,
}

impl fmt::Debug for Table {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Table")
            .field("name", &self.name)
            .field("source", &self.source)
            .field("license", &self.license)
            .field("keys", &self.keys.len())
            .finish_non_exhaustive()
    }
}

impl Table {
    /// Compiles a table from the text of a file as in `tables/`.
    #[cfg(any(test, feature = "build"))]
    pub fn compile(name: &str, text: &str) -> Result<Self, CompileError> {
        let bytes = compile::compile(text)?;
        Self::open(Cow::Owned(name.to_owned()), Cow::Owned(bytes)).ok_or_else(|| CompileError {
            problems: vec!["the compiled table does not open".to_owned()],
        })
    }

    /// Opens what `compile` wrote. `None` if the bytes are something else.
    fn open(name: Cow<'static, str>, bytes: Cow<'static, [u8]>) -> Option<Self> {
        let mut read = Read { bytes: &bytes };
        let flags = read.number()?;
        if flags > 7 {
            return None;
        }
        let form = if flags & 1 == 0 { Form::Nfc } else { Form::Nfd };
        let (widens_kana, is_spaced) = (flags & 2 != 0, flags & 4 != 0);
        let source = read.text()?;
        let license = read.text()?;
        let classes = read.list(|read| read.list(|read| char::from_u32(read.number()?)))?;
        let outputs = read.text()?;
        let rules = read.list(|read| {
            let skip_marks = read.number()? != 0;
            let before = read.list(Read::number)?;
            let after = read.list(Read::number)?;
            let start = usize::try_from(read.number()?).ok()?;
            let to = start..start.checked_add(usize::try_from(read.number()?).ok()?)?;
            outputs.get(to.clone())?;
            Some(Rule {
                skip_marks,
                before,
                after,
                to,
            })
        })?;
        let lists = read.list(|read| read.list(Read::number))?;
        let len = read.block()?.len();
        let start = bytes.len().checked_sub(len)?;
        let keys = match bytes {
            Cow::Borrowed(bytes) => Cow::Borrowed(bytes.get(start..)?),
            Cow::Owned(mut bytes) => Cow::Owned(bytes.split_off(start)),
        };
        let keys = Fst::new(keys).ok()?;
        let singles = singles(&keys);
        Some(Self {
            name,
            source,
            license,
            form,
            widens_kana,
            is_spaced,
            classes,
            outputs,
            rules,
            lists,
            keys,
            singles,
        })
    }

    /// The name of its file, without the extension.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where its rules come from.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The license of the table, as an SPDX expression.
    pub fn license(&self) -> &str {
        &self.license
    }

    /// Whether every letter of `text`, which is in NFC, is a key by itself. For
    /// a table in NFC, and text in its script.
    pub(crate) fn has_letters_of(&self, text: &str) -> bool {
        text.chars().all(|c| {
            c.is_ascii() || self.singles.binary_search(&c).is_ok() || !is_letter_outside_latin(c)
        })
    }

    /// Transliterates a text that is all in the table's script, apart from
    /// digits, spaces and punctuation. The result is in NFC.
    pub fn transliterate(&self, text: &str) -> String {
        crate::runs::whole(text, |run, out| self.apply(run, out))
    }

    /// Appends the run, transliterated. A character without a rule stays.
    pub(crate) fn apply(&self, run: &RunText<'_>, out: &mut String) {
        self.apply_words(run, None, out);
    }

    /// As [`apply`](Self::apply), but for a table that is `spaced`, and in NFC.
    /// `starts` has the places in the run where a word starts, in order. A key
    /// that does not start one is joined to the key before it, and so are the
    /// syllables of a key with several characters.
    pub(crate) fn apply_words(
        &self,
        run: &RunText<'_>,
        starts: Option<&[usize]>,
        out: &mut String,
    ) {
        // Before the form, which joins `カ` and its voicing mark to `ガ`.
        let text = if self.widens_kana && run.text.chars().any(|c| widened(c) != c) {
            Cow::Owned(run.text.chars().map(widened).collect())
        } else {
            Cow::Borrowed(run.text)
        };
        let text = match self.form {
            Form::Nfc => ComposingNormalizerBorrowed::new_nfc().normalize(&text),
            Form::Nfd => DecomposingNormalizerBorrowed::new_nfd().normalize(&text),
        };
        let mut at = 0;
        // For the spaces: the character before `at`, and whether what a key
        // became is there, perhaps with marks after it.
        let mut previous = run.before.chars().next_back();
        let mut is_after_key = false;
        while let Some(rest) = text.get(at..)
            && let Some(c) = rest.chars().next()
        {
            if let Some((len, to)) = self.longest(&text, at, run) {
                match starts {
                    Some(starts) => {
                        let key = text.get(at..at + len).unwrap_or("");
                        let chars = key.char_indices().map(|(index, _)| at + index);
                        for (at, syllable) in chars.zip(to.split(' ')) {
                            let starts_word = starts.binary_search(&at).is_ok();
                            push_syllable(syllable, starts_word, previous, out);
                            previous = text.get(at..).and_then(|rest| rest.chars().next());
                        }
                    }
                    None => {
                        if self.is_spaced && previous.is_some_and(has_space_after) {
                            out.push(' ');
                        }
                        out.push_str(to);
                    }
                }
                at += len;
                previous = text.get(..at).and_then(|done| done.chars().next_back());
                is_after_key = true;
            } else {
                if self.is_spaced && is_after_key && has_space_before(c) {
                    out.push(' ');
                }
                out.push(c);
                at += c.len_utf8();
                previous = Some(c);
                is_after_key &= is_mark(c);
            }
        }
        if self.is_spaced && is_after_key && run.after.chars().next().is_some_and(has_space_before)
        {
            out.push(' ');
        }
    }

    /// The longest key at `at` with a rule whose conditions hold: its length
    /// in bytes, and what it becomes.
    fn longest(&self, text: &str, at: usize, run: &RunText<'_>) -> Option<(usize, &str)> {
        let rest = text.get(at..)?;
        let mut best = None;
        let mut node = self.keys.root();
        let mut value = Output::zero();
        for (index, &byte) in rest.as_bytes().iter().enumerate() {
            let Some(next) = node.find_input(byte) else {
                break;
            };
            let transition = node.transition(next);
            value = value.cat(transition.out);
            node = self.keys.node(transition.addr);
            if node.is_final() {
                let len = index + 1;
                let list = value.cat(node.final_output()).value();
                if let Some(to) = self.pick(list, text, at..at + len, run) {
                    best = Some((len, to));
                }
            }
        }
        best
    }

    /// What the first rule of a list whose conditions hold makes of `key`.
    fn pick(
        &self,
        list: u64,
        text: &str,
        key: std::ops::Range<usize>,
        run: &RunText<'_>,
    ) -> Option<&str> {
        let list = self.lists.get(usize::try_from(list).ok()?)?;
        let mut rules = list
            .iter()
            .filter_map(|&rule| self.rules.get(rule as usize));
        let rule = rules.find(|rule| {
            (rule.before.is_empty() || {
                let inside = text.get(..key.start).unwrap_or("").chars().rev();
                let outside = run.before.chars().rev();
                let outside = outside.flat_map(|c| self.in_form(c).into_iter().rev());
                self.holds(
                    &rule.before,
                    neighbor(inside.chain(outside), rule.skip_marks),
                )
            }) && (rule.after.is_empty() || {
                let inside = text.get(key.end..).unwrap_or("").chars();
                let outside = run.after.chars().flat_map(|c| self.in_form(c));
                self.holds(
                    &rule.after,
                    neighbor(inside.chain(outside), rule.skip_marks),
                )
            })
        })?;
        self.outputs.get(rule.to.clone())
    }

    /// A character of the text around the run, which is in NFC, in the form
    /// of the table.
    fn in_form(&self, c: char) -> Vec<char> {
        let c = if self.widens_kana { widened(c) } else { c };
        match self.form {
            Form::Nfc => vec![c],
            Form::Nfd => DecomposingNormalizerBorrowed::new_nfd()
                .normalize(c.encode_utf8(&mut [0; 4]))
                .chars()
                .collect(),
        }
    }

    /// Whether any of `tests` holds for the character next to a key.
    fn holds(&self, tests: &[u32], neighbor: Option<char>) -> bool {
        tests.iter().any(|&test| {
            let holds = match test & !NEGATED {
                EDGE => !neighbor.is_some_and(is_word),
                class => neighbor.is_some_and(|c| {
                    let class = self.classes.get(class as usize);
                    class.is_some_and(|class| class.binary_search(&c).is_ok())
                }),
            };
            holds != (test & NEGATED != 0)
        })
    }
}

/// Appends a syllable of pinyin. Inside a word, one that starts with a vowel has
/// an apostrophe before it: `Xī’ān` is two syllables, and `xiān` is one.
fn push_syllable(syllable: &str, starts_word: bool, previous: Option<char>, out: &mut String) {
    if starts_word {
        if previous.is_some_and(has_space_after) {
            out.push(' ');
        }
    } else if syllable.starts_with(VOWELS) {
        out.push('’');
    }
    out.push_str(syllable);
}

/// The keys of one character, in order.
fn singles(keys: &Fst<Cow<'static, [u8]>>) -> Vec<char> {
    let mut singles = Vec::new();
    let mut stream = keys.stream();
    while let Some((key, _)) = stream.next() {
        let mut chars = std::str::from_utf8(key).unwrap_or("").chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            singles.push(c);
        }
    }
    singles
}

/// A halfwidth kana, or its punctuation or voicing mark, in full width. Any
/// other character as it is.
fn widened(c: char) -> char {
    let index = u32::from(c).checked_sub(0xFF61);
    let wide = index.and_then(|index| WIDENED.get(usize::try_from(index).ok()?));
    wide.copied().unwrap_or(c)
}

fn neighbor(mut chars: impl Iterator<Item = char>, skip_marks: bool) -> Option<char> {
    if skip_marks {
        chars.take(MAX_MARKS + 1).find(|&c| !is_mark(c))
    } else {
        chars.next()
    }
}

const CATEGORIES: CodePointMapDataBorrowed<'static, GeneralCategory> =
    CodePointMapData::<GeneralCategory>::new();

fn is_mark(c: char) -> bool {
    GeneralCategoryGroup::Mark.contains(CATEGORIES.get(c))
}

/// Whether Latin text has a space between `c` and a word after it: `c` ends a
/// word, a bracket or a part of a sentence, or is the `#` of a number (`5#`).
pub(crate) fn has_space_after(c: char) -> bool {
    is_word(c)
        || matches!(
            CATEGORIES.get(c),
            GeneralCategory::ClosePunctuation | GeneralCategory::FinalPunctuation
        )
        || ",.:;!?#，．：；！？＃、。".contains(c)
}

/// Whether Latin text has a space between a word and `c` after it: `c` starts a
/// word or a bracket. Not for a mark, which belongs to what is before it.
pub(crate) fn has_space_before(c: char) -> bool {
    is_word(c) && !is_mark(c)
        || matches!(
            CATEGORIES.get(c),
            GeneralCategory::OpenPunctuation | GeneralCategory::InitialPunctuation
        )
}

/// Whether `c` can be part of a word: a letter, a mark or a number.
fn is_word(c: char) -> bool {
    GeneralCategoryGroup::Letter
        .union(GeneralCategoryGroup::Mark)
        .union(GeneralCategoryGroup::Number)
        .contains(CATEGORIES.get(c))
}

/// Reads the layout described in `compile`.
struct Read<'a> {
    bytes: &'a [u8],
}

impl<'a> Read<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.bytes.split_at_checked(len)?;
        self.bytes = rest;
        Some(taken)
    }

    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn block(&mut self) -> Option<&'a [u8]> {
        let len = self.number()?;
        self.take(usize::try_from(len).ok()?)
    }

    fn text(&mut self) -> Option<String> {
        Some(std::str::from_utf8(self.block()?).ok()?.to_owned())
    }

    fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        (0..self.number()?).map(|_| item(self)).collect()
    }
}
