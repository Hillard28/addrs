//! Picks what transliterates a script, and runs it on whole texts.

use std::cell::Cell;
use std::collections::HashSet;
use std::fmt;

use icu_normalizer::ComposingNormalizerBorrowed;

use crate::hangul::romanize;
use crate::pinyin::word_starts;
use crate::runs::{RunScript, RunText, has_letter_outside_latin, runs, to_nfc, whole};
use crate::schwa::{Reading, silence};
use crate::{Script, Table, Transliterator, tables};

/// Languages whose usual script is Cyrillic: those for which CLDR's likely
/// subtags give `Cyrl` (ICU4X 2.4 data), in order.
#[rustfmt::skip]
const CYRILLIC_LANGUAGES: &[&str] = &[
    "ab", "abq", "ady", "agx", "akv", "alr", "alt", "ani", "aqc", "atv", "av", "ba", "be", "bg",
    "bhh", "bph", "bua", "bxm", "ce", "chm", "cji", "ckt", "clw", "crh", "cu", "cv", "dar", "ddo",
    "dlg", "dng", "enf", "enh", "eve", "evn", "gdo", "gin", "gld", "huz", "inh", "itl", "jct",
    "jdt", "kaa", "kap", "kbd", "kca", "ket", "khv", "kim", "kjh", "kk", "koi", "kpt", "kpy",
    "krc", "krk", "kum", "kv", "kva", "ky", "lbe", "lez", "mdf", "mk", "mn", "mns", "mrj", "mtm",
    "mud", "myv", "ndf", "neg", "nio", "niv", "nog", "oaa", "oac", "omk", "orv", "os", "osd",
    "paq", "rsk", "ru", "rue", "rut", "sah", "sel", "sgh", "sia", "sjd", "sjt", "sr", "sty", "tab",
    "tg", "tin", "tt", "tyv", "ude", "udi", "udm", "ugh", "uk", "ulc", "xal", "xas", "xdq", "xpm",
    "xrm", "xrn", "xwo", "yai", "ykg", "ykh", "ynk", "yrk", "ysr", "yug", "yux", "zko", "zkz",
];

/// The tables of the Cyrillic languages that have one of their own. Russian has
/// not: the generic one follows its rules.
const CYRILLIC_TABLES: &[(&str, &str)] = &[
    ("be", "cyrillic-be"),
    ("bg", "cyrillic-bg"),
    ("kk", "cyrillic-kk"),
    ("ky", "cyrillic-ky"),
    ("mk", "cyrillic-mk"),
    ("mn", "cyrillic-mn"),
    ("sr", "cyrillic-sr"),
    ("uk", "cyrillic-uk"),
];

/// The tables with another spelling that people use as much as the usual one or
/// more, by the name of the usual table. Both read the same letters.
const OTHER_TABLES: &[(&str, &str)] = &[
    ("cyrillic-bg", "cyrillic-bg-national"),
    ("cyrillic-uk", "cyrillic-uk-national"),
    ("devanagari", "devanagari-everyday"),
    ("greek", "greek-everyday"),
];

/// The table for all other Cyrillic text, and for a whole text with a letter
/// that the table of its language lacks. It covers every letter they have.
const CYRILLIC_GENERIC: &str = "cyrillic";

/// The language of Cyrillic text in a country, where one is clear. Belarus,
/// Kazakhstan and Kyrgyzstan write both Russian and their own language in it.
const CYRILLIC_COUNTRIES: &[(&str, &str)] = &[
    ("BG", "bg"),
    ("MK", "mk"),
    ("MN", "mn"),
    ("RS", "sr"),
    ("RU", "ru"),
    ("UA", "uk"),
];

/// Languages whose usual script is Devanagari, by the same data, in order.
#[rustfmt::skip]
const DEVANAGARI_LANGUAGES: &[&str] = &[
    "agi", "ahr", "anp", "anq", "anr", "aph", "asr", "awa", "bap", "bee", "bfb", "bfy", "bfz",
    "bgc", "bgd", "bgq", "bgw", "bha", "bhb", "bhd", "bhi", "bhj", "bho", "bht", "bhu", "bix",
    "biy", "bjj", "bmj", "bns", "bpx", "bra", "brd", "brx", "btv", "byh", "byw", "cdh", "cdj",
    "cdm", "cdn", "chx", "cih", "ctn", "daq", "dhi", "dhw", "doi", "drq", "dry", "dty", "duh",
    "dus", "dwz", "emg", "emu", "fmu", "gbk", "gbm", "gdx", "ghe", "goj", "gok", "gon", "gra",
    "gvr", "gyo", "hi", "hif", "hlb", "hne", "hoc", "hoj", "hoy", "hut", "jee", "jml", "jnl",
    "jns", "jul", "kex", "kfb", "kfk", "kfp", "kfq", "kfr", "kfs", "kfu", "kfx", "kfy", "kgj",
    "khn", "kif", "kip", "kjl", "kjo", "kkt", "kle", "klr", "kmj", "knn", "kok", "kra", "kru",
    "ksz", "kte", "kwx", "kyv", "kyw", "kzq", "lae", "lbf", "lbm", "lbr", "lhm", "lif", "lmh",
    "loy", "luu", "mag", "mai", "mgp", "mjl", "mjt", "mjz", "mkb", "mke", "mr", "mrr", "mtr",
    "mut", "mwr", "nao", "ncd", "ne", "new", "nll", "nlx", "nmm", "noe", "noi", "nwx", "ola",
    "oon", "pch", "pci", "pgg", "phd", "phw", "pum", "pwr", "raa", "rab", "raf", "raj", "rav",
    "rji", "rjs", "rtw", "rwr", "sa", "sck", "scp", "sgj", "sjp", "skj", "soi", "srx", "suz",
    "swv", "syw", "taj", "tcn", "tdb", "tdg", "tdh", "tge", "the", "thf", "thl", "thq", "thr",
    "ths", "tij", "tkb", "tkt", "ttz", "vah", "vas", "vav", "vay", "vjk", "wbr", "wly", "wme",
    "wtm", "xnr", "xsr", "ybh", "ybi",
];

/// The marks that transforms write between letters: `ʹ` and `ʺ` for the soft
/// and the hard sign, `’` for the Bulgarian soft sign and in `shin’ichi` and
/// `xī’ān`, `‘` in the Uzbek `ko‘cha`, and `·` where two letters could be read as one
/// (`Sovet·skaya`, not a ц).
const MARKS: [char; 5] = ['ʹ', 'ʺ', '’', '‘', '·'];

/// Turns text in one script into Latin. It can be shared between threads and
/// is cheap to copy.
#[derive(Clone, Copy)]
pub struct Transform(Runs);

/// What a [`Transform`] runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TransformKind {
    /// ICU4X's transform. No script uses it now.
    Icu4x,
    /// A table of this crate.
    Table,
    /// Rules of this crate that are written in Rust.
    Rules,
}

#[derive(Clone, Copy)]
enum Runs {
    /// By its BCP 47 transform ID. ICU4X's transliterator is neither `Send`
    /// nor `Sync`, so it is built anew for every call, in about 1 µs.
    #[cfg_attr(not(test), expect(dead_code, reason = "no script uses it, #133"))]
    Icu4x(&'static str),
    Table(&'static Table),
    /// The table of a language, or the generic one for a text with a letter
    /// that it lacks.
    TableOr {
        own: &'static Table,
        generic: &'static Table,
    },
    /// The table for Devanagari, for text without the vowels that nobody says.
    Spoken {
        table: &'static Table,
        reading: Reading,
    },
    /// The table for Han, with its syllables joined into words.
    Words(&'static Table),
    Rules {
        name: &'static str,
        apply: fn(&RunText<'_>, &mut String),
    },
}

impl Transform {
    pub fn kind(&self) -> TransformKind {
        match self.0 {
            Runs::Icu4x(_) => TransformKind::Icu4x,
            Runs::Table(_) | Runs::TableOr { .. } | Runs::Spoken { .. } | Runs::Words(_) => {
                TransformKind::Table
            }
            Runs::Rules { .. } => TransformKind::Rules,
        }
    }

    /// ICU4X's BCP 47 transform ID, or the name of the table or the rules. For
    /// a language whose table lacks some letters, that is still its own table.
    pub fn name(&self) -> &'static str {
        match self.0 {
            Runs::Icu4x(name) | Runs::Rules { name, .. } => name,
            Runs::Table(table)
            | Runs::TableOr { own: table, .. }
            | Runs::Spoken { table, .. }
            | Runs::Words(table) => table.name(),
        }
    }

    /// The same with the table that has another spelling, if there is one.
    fn other_spelling(self) -> Option<Self> {
        let other = |table: &Table| find_table(find(OTHER_TABLES, table.name())?);
        Some(Self(match self.0 {
            Runs::Table(table) => Runs::Table(other(table)?),
            Runs::TableOr { own, generic } => Runs::TableOr {
                own: other(own)?,
                generic,
            },
            Runs::Spoken { table, reading } => Runs::Spoken {
                table: other(table)?,
                reading,
            },
            Runs::Words(table) => Runs::Words(other(table)?),
            Runs::Icu4x(_) | Runs::Rules { .. } => return None,
        }))
    }

    /// Transliterates a text that is all in the transform's script, apart
    /// from digits, spaces and punctuation. A letter without a rule stays as
    /// it is. The result is in NFC. For text that may hold several scripts,
    /// and for no result instead of a half-finished one, use
    /// [`transliterate`].
    pub fn transliterate(&self, text: &str) -> String {
        whole(text, |run, out| self.for_text([run.text]).apply(run, out))
    }

    /// What reads a text with these parts, in NFC, in the transform's script.
    /// Half a text with one table and half with another is a spelling that
    /// nobody uses, so one letter that a language lacks decides for all parts.
    fn for_text<'a>(self, parts: impl IntoIterator<Item = &'a str>) -> Self {
        match self.0 {
            Runs::TableOr { own, generic } => {
                let has_all = parts.into_iter().all(|part| own.has_letters_of(part));
                Self(Runs::Table(if has_all { own } else { generic }))
            }
            _ => self,
        }
    }

    fn apply(&self, run: &RunText<'_>, out: &mut String) {
        match self.0 {
            // No route has one, so this is never an ID that does not build.
            Runs::Icu4x(id) => match Transliterator::new(id) {
                Ok(transliterator) => out.push_str(&transliterator.transliterate(run.text)),
                Err(_) => out.push_str(run.text),
            },
            Runs::Table(table) | Runs::TableOr { own: table, .. } => table.apply(run, out),
            Runs::Spoken { table, reading } => {
                let text = silence(run.text, reading);
                table.apply(
                    &RunText {
                        text: &text,
                        ..*run
                    },
                    out,
                );
            }
            Runs::Words(table) => table.apply_words(run, Some(&word_starts(run)), out),
            Runs::Rules { apply, .. } => apply(run, out),
        }
    }
}

impl fmt::Debug for Transform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}({})", self.kind(), self.name())
    }
}

/// Transliterates `text` to Latin, in NFC. Latin text in it stays as it is.
///
/// Gives `None`, which means that the text has no transliterated form, when
///
/// - nothing in it needs one: `Main St 5`
/// - any of it is in a script without a [`route`], also one that [`Script`]
///   does not have. Nobody writes an address that is transliterated only in
///   part, so `新宿区ギンザビル` gives nothing, although kana has a route.
/// - a letter of another script is left over, because no rule covers it, such as
///   the Mari `ӹ`. Marks, digits and punctuation that are left over do not
///   matter.
///
/// A Cyrillic text with a letter that its language does not have, such as `этаж
/// 2` in Ukrainian, is in another language, mostly Russian. The generic table
/// reads all of it then.
///
/// Han in a text that also has kana is Japanese, whatever `language` and
/// `country` say, and has no route.
///
/// Call this on a **whole text, never token by token**. The tokenizer splits
/// kana and Han into single characters, but `きょう` is `kyō` only together,
/// and what a letter becomes can depend on the word around it.
///
/// `language` is a BCP 47 tag, and `country` an ISO 3166-1 alpha-2 code.
///
/// ```
/// use addrs_translit::transliterate;
///
/// let latin = transliterate("улица Ленина, 5", Some("ru"), None);
/// assert_eq!(latin.as_deref(), Some("ulitsa Lenina, 5"));
/// assert_eq!(transliterate("Main St 5", Some("en"), None), None);
/// assert_eq!(transliterate("ул. Руставели, თბილისი", Some("ru"), None), None);
/// ```
pub fn transliterate(text: &str, language: Option<&str>, country: Option<&str>) -> Option<String> {
    transliterate_with(text, |script| route(script, language, country))
}

/// A text in Latin letters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Latin {
    /// What [`transliterate`] gives: `Bolʹshaya`, `Sovet·skaya`, `Kyyiv`.
    pub usual: Spelling,
    /// The whole text in the other spelling that people use: the national one of
    /// Ukraine and Bulgaria (`Kyiv`), or the everyday one of Greek (`Pireas`) and
    /// Devanagari (`Shimla`), which has no accents. A script that has no other is
    /// written as usual. `None` if no script of the text has one, or if it is the
    /// same.
    pub other: Option<Spelling>,
}

/// One way to write a text in Latin letters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spelling {
    /// With the marks that transliteration adds: `Bolʹshaya`.
    pub text: String,
    /// The same without the marks that transliteration added between letters:
    /// `Bolshaya`, `Sovetskaya`. `None` only if it added none, or if nothing
    /// else would be left (`ь`).
    pub without_marks: Option<String>,
}

/// Transliterates `text` as [`transliterate`] does, and also in the other
/// spelling, if there is one. Each comes without the marks that transliteration
/// added too: `ʹ` and `ʺ` for the soft and the hard sign, `’`, `‘` and `·`. Hardly
/// anyone types those. Marks that the text itself has stay as they were typed,
/// and so do accents. That includes the apostrophe `’` that the Ukrainian and
/// Belarusian transforms write as `ʺ`: `Кам’янець` gives `Kamʺyanetsʹ`, and
/// `Kam’yanets` without marks. The national spelling of Ukrainian has no
/// apostrophe: `Kamianets`.
///
/// ```
/// use addrs_translit::transliterate_both;
///
/// let latin = transliterate_both("Большая, O’Connell", Some("ru"), None).unwrap();
/// assert_eq!(latin.usual.text, "Bolʹshaya, O’Connell");
/// assert_eq!(latin.usual.without_marks.as_deref(), Some("Bolshaya, O’Connell"));
/// assert_eq!(latin.other, None);
///
/// let latin = transliterate_both("Київ", Some("uk"), None).unwrap();
/// assert_eq!(latin.usual.text, "Kyyiv");
/// assert_eq!(latin.other.unwrap().text, "Kyiv");
/// ```
pub fn transliterate_both(
    text: &str,
    language: Option<&str>,
    country: Option<&str>,
) -> Option<Latin> {
    let has_other = Cell::new(false);
    let usual = spelling(text, |script| {
        let usual = route(script, language, country)?;
        has_other.set(has_other.get() || usual.other_spelling().is_some());
        Some(usual)
    })?;
    let other = || {
        let other = spelling(text, |script| {
            let usual = route(script, language, country)?;
            Some(usual.other_spelling().unwrap_or(usual))
        });
        other.filter(|other| *other != usual)
    };
    Some(Latin {
        other: has_other.get().then(other).flatten(),
        usual,
    })
}

fn spelling(text: &str, route: impl Fn(Script) -> Option<Transform>) -> Option<Spelling> {
    let latin = transliterate_with(text, &route)?;
    Some(Spelling {
        without_marks: without_added_marks(text, &latin, route),
        text: latin,
    })
}

/// `latin`, the transliterated `text`, without the marks that are not in
/// `text`. `None` if there are none, or if nothing would be left.
///
/// Marks that the text itself has are hidden from the transforms: another
/// character that no rule knows stands in for each of them. A transform can
/// change such a mark (`’` to `ʺ`), so they can't be told apart in `latin`.
fn without_added_marks(
    text: &str,
    latin: &str,
    route: impl Fn(Script) -> Option<Transform>,
) -> Option<String> {
    // NFC first: it makes a `ʹ` of U+0374, and a `·` of U+0387.
    let text = ComposingNormalizerBorrowed::new_nfc().normalize(text);
    let has_more = |mark: char| latin.matches(mark).count() > text.matches(mark).count();
    if !MARKS.into_iter().any(has_more) {
        return None;
    }
    let with_own_marks = || {
        let stand_ins = stand_ins(&text)?;
        let hidden = transliterate_with(&swap(&text, MARKS, stand_ins), route)?;
        Some(swap(&hidden.replace(MARKS, ""), stand_ins, MARKS))
    };
    let unmarked = if text.contains(MARKS) {
        // Without stand-ins, the text's own marks go too: better than no form.
        with_own_marks().unwrap_or_else(|| latin.replace(MARKS, ""))
    } else {
        latin.replace(MARKS, "")
    };
    let unmarked = to_nfc(unmarked);
    (!unmarked.trim().is_empty()).then_some(unmarked)
}

/// Five characters that are not in `text` and that no rule knows, one for each of
/// [`MARKS`]. Those for `’` and `‘` are quotation marks too, because the spaces
/// next to Han depend on that. `None` only if the text has nearly all there are.
fn stand_ins(text: &str) -> Option<[char; 5]> {
    let used: HashSet<char> = text.chars().filter(|c| !c.is_ascii()).collect();
    let mut private = ('\u{E000}'..='\u{F8FF}').filter(|c| !used.contains(c));
    let mut free = |quotes: [char; 4]| {
        let quote = quotes.into_iter().find(|c| !used.contains(c));
        quote.or_else(|| private.next())
    };
    let closing = free(['⸃', '⸅', '⸊', '⸍'])?;
    let opening = free(['⸂', '⸄', '⸉', '⸌'])?;
    Some([
        private.next()?,
        private.next()?,
        closing,
        opening,
        private.next()?,
    ])
}

/// Replaces each of `from` with the one at the same place in `to`.
fn swap(text: &str, from: [char; 5], to: [char; 5]) -> String {
    let swap = |c| match from.iter().position(|&other| other == c) {
        Some(at) => to[at],
        None => c,
    };
    text.chars().map(swap).collect()
}

fn transliterate_with(text: &str, route: impl Fn(Script) -> Option<Transform>) -> Option<String> {
    if text.is_ascii() {
        return None;
    }
    let text = ComposingNormalizerBorrowed::new_nfc().normalize(text);
    let runs = runs(&text);
    let has_kana = runs
        .iter()
        .any(|run| run.script == RunScript::Known(Script::Kana));
    let mut out = String::with_capacity(text.len());
    // Once per script, not per run: `улица Shell этаж` has two in Cyrillic.
    let mut picked: Vec<(Script, Transform)> = Vec::new();
    for run in &runs {
        let run_text = text.get(run.range.clone())?;
        match run.script {
            RunScript::Latin => out.push_str(run_text),
            RunScript::Other => return None,
            RunScript::Known(Script::Han) if has_kana => return None,
            RunScript::Known(script) => {
                let transform = match picked.iter().find(|(known, _)| *known == script) {
                    Some(&(_, transform)) => transform,
                    None => {
                        let same = runs.iter().filter(|other| other.script == run.script);
                        let parts = same.filter_map(|other| text.get(other.range.clone()));
                        let transform = route(script)?.for_text(parts);
                        picked.push((script, transform));
                        transform
                    }
                };
                let run_text = RunText {
                    before: text.get(..run.range.start)?,
                    text: run_text,
                    after: text.get(run.range.end..)?,
                };
                transform.apply(&run_text, &mut out);
            }
        }
    }
    let out = to_nfc(out);
    if out.trim().is_empty() || out == *text || has_letter_outside_latin(&out) {
        return None;
    }
    Some(out)
}

/// What transliterates `script`, or `None` if nothing does.
///
/// `language` is a BCP 47 tag, and `country` an ISO 3166-1 alpha-2 code. If
/// there is no `country`, the region of the tag stands in for it.
///
/// | Script | Transform, in its usual spelling |
/// | --- | --- |
/// | Cyrillic | BGN/PCGN, with tables of our own. That of the language, for be, bg, kk, ky, mk, mn, sr and uk. For Russian and any other language written in Cyrillic, the generic one, which follows the Russian rules. With no language, or one not written in Cyrillic, that of the country, for BG, MK, MN, RS and UA, and otherwise the generic one. The generic one also reads a text with a letter that the table of the language lacks |
/// | Greek | UNGEGN, with a table of our own |
/// | Han | Pinyin, with a table of our own, in words (`běijīng shì`) and with an apostrophe where a syllable inside one starts with a vowel (`xī’ān`), for language `zh`, or for country CN or TW unless the language is `ja`, `ko` or `yue`. Never for Hong Kong or Macau, given as the country or in the tag: place names there have Cantonese spellings |
/// | Hangul | Revised Romanization, with rules of our own in Rust and a hyphen before units (`jongno-gu`), for every language and country |
/// | Kana | BGN/PCGN, with a table of our own |
/// | Devanagari | ISO 15919, with a table of our own, but without each `a` that people do not say: `mārg`, not `mārga`. For Nepali, and in Nepal with no language or one not written in Devanagari, a few more are kept. Marathi drops one that the others keep: the last of `-ālaya`. Sanskrit keeps them all |
/// | Arabic, Hebrew, Thai, Lao, Khmer, Myanmar | None |
///
/// The language `zh` alone does not make a text Chinese if it also has kana:
/// [`transliterate`] sees that, `route` does not.
pub fn route(script: Script, language: Option<&str>, country: Option<&str>) -> Option<Transform> {
    let place = Place::new(language, country);
    match script {
        Script::Cyrillic => {
            let own = place.cyrillic_language();
            match own.and_then(|language| find(CYRILLIC_TABLES, language)) {
                Some(own) => Some(Transform(Runs::TableOr {
                    own: find_table(own)?,
                    generic: find_table(CYRILLIC_GENERIC)?,
                })),
                None => table(CYRILLIC_GENERIC),
            }
        }
        Script::Greek => table("greek"),
        Script::Kana => table("kana"),
        Script::Devanagari => {
            let table = find_table("devanagari")?;
            Some(Transform(match place.devanagari_reading() {
                Some(reading) => Runs::Spoken { table, reading },
                None => Runs::Table(table),
            }))
        }
        Script::Han if place.is_chinese() => Some(Transform(Runs::Words(find_table("han")?))),
        Script::Hangul => Some(Transform(Runs::Rules {
            name: "revised-romanization",
            apply: romanize,
        })),
        Script::Han
        | Script::Arabic
        | Script::Hebrew
        | Script::Thai
        | Script::Lao
        | Script::Khmer
        | Script::Myanmar => None,
    }
}

/// The table in `tables/<name>.toml`, if there is one.
fn find_table(name: &str) -> Option<&'static Table> {
    tables().iter().find(|table| table.name() == name)
}

fn table(name: &str) -> Option<Transform> {
    Some(Transform(Runs::Table(find_table(name)?)))
}

/// What a language tag and a country say, apart from capitals.
struct Place {
    /// The primary subtag. Empty for none and for `und`.
    language: String,
    /// Whether the tag names the script `Cyrl`.
    is_cyrillic: bool,
    /// Whether the tag names the script `Deva`.
    is_devanagari: bool,
    /// The region of the tag. Empty for none.
    region: String,
    /// The country, or else the region of the tag. Empty for none.
    country: String,
}

impl Place {
    fn new(language: Option<&str>, country: Option<&str>) -> Self {
        let mut subtags = language.unwrap_or("").split(['-', '_']);
        let mut language = subtags.next().unwrap_or("").to_ascii_lowercase();
        if language == "und" {
            language.clear();
        }
        let (mut is_cyrillic, mut is_devanagari) = (false, false);
        let mut region = String::new();
        // What follows a single letter is an extension.
        for subtag in subtags.take_while(|subtag| subtag.len() > 1) {
            match subtag.len() {
                2 if region.is_empty() => region = subtag.to_ascii_uppercase(),
                // Cantonese, in its older spelling `zh-yue`.
                3 if language == "zh" && subtag.eq_ignore_ascii_case("yue") => {
                    language = "yue".to_owned();
                }
                4 => {
                    is_cyrillic |= subtag.eq_ignore_ascii_case("Cyrl");
                    is_devanagari |= subtag.eq_ignore_ascii_case("Deva");
                }
                _ => {}
            }
        }
        let country = match country.map(str::trim) {
            Some(country) if !country.is_empty() => country.to_ascii_uppercase(),
            _ => region.clone(),
        };
        Self {
            language,
            is_cyrillic,
            is_devanagari,
            region,
            country,
        }
    }

    /// The language Cyrillic text is in, if that is known.
    fn cyrillic_language(&self) -> Option<&str> {
        let language = self.language.as_str();
        if self.is_cyrillic || CYRILLIC_LANGUAGES.binary_search(&language).is_ok() {
            return Some(language);
        }
        find(CYRILLIC_COUNTRIES, &self.country)
    }

    /// Which vowels people say in Devanagari text. `None` for Sanskrit, which
    /// says them all.
    fn devanagari_reading(&self) -> Option<Reading> {
        let language = self.language.as_str();
        let is_known = || DEVANAGARI_LANGUAGES.binary_search(&language).is_ok();
        Some(match language {
            "sa" => return None,
            "mr" => Reading::Marathi,
            "ne" => Reading::Nepali,
            _ if self.is_devanagari || is_known() => Reading::Common,
            _ if self.country == "NP" => Reading::Nepali,
            _ => Reading::Common,
        })
    }

    /// Whether Han text gets pinyin.
    fn is_chinese(&self) -> bool {
        let is_cantonese = |place: &str| matches!(place, "HK" | "MO");
        if is_cantonese(&self.country) || is_cantonese(&self.region) {
            return false;
        }
        match self.language.as_str() {
            "zh" => true,
            "ja" | "ko" | "yue" => false,
            _ => matches!(self.country.as_str(), "CN" | "TW"),
        }
    }
}

fn find(pairs: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    let (_, value) = pairs.iter().find(|(name, _)| *name == key)?;
    Some(value)
}

#[cfg(test)]
#[path = "route_tests.rs"]
pub(crate) mod tests;
