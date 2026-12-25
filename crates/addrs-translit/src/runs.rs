//! Splits a text into runs of one script.

use std::ops::Range;

use icu_normalizer::ComposingNormalizerBorrowed;
use icu_properties::{CodePointMapData, props};

use crate::Script;

/// The script of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunScript {
    /// Stays as it is.
    Latin,
    Known(Script),
    /// One that [`Script`] does not have, such as Georgian.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) script: RunScript,
    pub(crate) range: Range<usize>,
}

/// A run, and the text around it, which its transform may look at. All of it
/// is in NFC.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RunText<'a> {
    pub(crate) before: &'a str,
    pub(crate) text: &'a str,
    pub(crate) after: &'a str,
}

/// The runs of `text`, which cover all of it. Characters of no script of
/// their own (digits, spaces, punctuation, combining marks, `ー`) belong to
/// the run before them, or at the start of the text to the first run. None if
/// the text has only such characters.
pub(crate) fn runs(text: &str) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        let script = script_of(c);
        match runs.last_mut() {
            Some(last) if script.is_none_or(|script| script == last.script) => {
                last.range.end = end;
            }
            last => {
                if let Some(script) = script {
                    let start = if last.is_some() { at } else { 0 };
                    runs.push(Run {
                        script,
                        range: start..end,
                    });
                }
            }
        }
    }
    runs
}

/// Puts `text` in NFC, lets `apply` transliterate it as one run, and puts the
/// result in NFC.
pub(crate) fn whole(text: &str, apply: impl FnOnce(&RunText<'_>, &mut String)) -> String {
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    let text = nfc.normalize(text);
    let mut out = String::with_capacity(text.len());
    let run = RunText {
        before: "",
        text: &text,
        after: "",
    };
    apply(&run, &mut out);
    to_nfc(out)
}

pub(crate) fn to_nfc(text: String) -> String {
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    if nfc.is_normalized(&text) {
        text
    } else {
        nfc.normalize(&text).into_owned()
    }
}

/// Whether `text` has a letter of a script other than Latin.
pub(crate) fn has_letter_outside_latin(text: &str) -> bool {
    text.chars().any(is_letter_outside_latin)
}

/// Whether `c` is a letter of a script other than Latin. Marks, digits and
/// punctuation are not, nor are letters of no script of their own, such as `ʹ`.
pub(crate) fn is_letter_outside_latin(c: char) -> bool {
    !c.is_ascii()
        && script_of(c).is_some_and(|script| script != RunScript::Latin)
        && props::GeneralCategoryGroup::Letter
            .contains(CodePointMapData::<props::GeneralCategory>::new().get(c))
}

pub(crate) fn is_han(c: char) -> bool {
    // Nearly all of it is in this block, which has nothing else.
    matches!(c, '一'..='鿿')
        || !c.is_ascii() && CodePointMapData::<props::Script>::new().get(c) == props::Script::Han
}

/// `None` for a character of no script of its own.
fn script_of(c: char) -> Option<RunScript> {
    if c.is_ascii() {
        return c.is_ascii_alphabetic().then_some(RunScript::Latin);
    }
    let script = match CodePointMapData::<props::Script>::new().get(c) {
        props::Script::Common | props::Script::Inherited | props::Script::Unknown => return None,
        props::Script::Latin => return Some(RunScript::Latin),
        props::Script::Cyrillic => Script::Cyrillic,
        props::Script::Greek => Script::Greek,
        props::Script::Arabic => Script::Arabic,
        props::Script::Hebrew => Script::Hebrew,
        props::Script::Han => Script::Han,
        props::Script::Hiragana | props::Script::Katakana => Script::Kana,
        props::Script::Hangul => Script::Hangul,
        props::Script::Devanagari => Script::Devanagari,
        props::Script::Thai => Script::Thai,
        props::Script::Lao => Script::Lao,
        props::Script::Khmer => Script::Khmer,
        props::Script::Myanmar => Script::Myanmar,
        _ => return Some(RunScript::Other),
    };
    Some(RunScript::Known(script))
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use proptest::prelude::*;

    use super::*;

    #[test]
    fn run_snapshots() {
        let mut out = String::new();
        for text in [
            "",
            "12-3, №",
            "Main St 5",
            "12 улица Ленина, д. 5",
            "Hotel Москва, Moscow",
            "ул. Руставели, თბილისი",
            "新宿区ギンザビル",
            "タワー・きょうと 1-2",
            "ｷﾞﾝｻﾞﾋﾞﾙ",
            "か\u{3099}っこう",
            "서울 Tower",
        ] {
            writeln!(out, "{text:?}").expect("writes");
            for run in runs(text) {
                let part = text.get(run.range).expect("on character boundaries");
                writeln!(out, "  {:?} {part:?}", run.script).expect("writes");
            }
        }
        insta::assert_snapshot!(out);
    }

    proptest! {
        #[test]
        fn runs_cover_the_text(text in crate::route::tests::any_text()) {
            let runs = runs(&text);
            let mut at = 0;
            for run in &runs {
                prop_assert_eq!(run.range.start, at);
                prop_assert!(text.get(run.range.clone()).is_some_and(|part| !part.is_empty()));
                at = run.range.end;
            }
            prop_assert!(runs.is_empty() || at == text.len());
            prop_assert!(runs.windows(2).all(|pair| pair[0].script != pair[1].script));
        }
    }
}
