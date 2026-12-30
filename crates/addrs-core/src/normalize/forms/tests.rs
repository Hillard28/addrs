use std::fmt::Write as _;

use icu_casemap::CaseMapper;
use icu_properties::props::NamedEnumeratedProperty as _;
use proptest::prelude::*;

use super::*;
use crate::normalize::tests::{any_text, check_map, mapped, visible};
use crate::{TokenKind, normalize_tokens, tokenize};

fn accent_free(text: &str) -> String {
    Normalized::visible(text).accent_free().text
}

fn ascii(text: &str) -> String {
    Normalized::visible(text).ascii().text
}

fn ascii_in(text: &str, language: &str) -> Option<String> {
    Normalized::visible(text)
        .ascii_in(language)
        .map(|form| form.text)
}

fn plain_letters(text: &str) -> Option<String> {
    Normalized::visible(text)
        .plain_letters()
        .map(|form| form.text)
}

/// One entry per input: the string, its form, and each part that changed
/// with its stored range in code points.
fn render(inputs: &[&str], form: impl Fn(&Normalized) -> Normalized) -> String {
    let mut out = String::new();
    for input in inputs {
        let form = form(&Normalized::visible(input));
        writeln!(out, "{}\n    {}", visible(input), visible(form.text())).expect("writes");
        for (text, stored) in mapped(&form) {
            let from = &input[stored.bytes];
            if from != text {
                let (from, text) = (visible(from), visible(text));
                writeln!(out, "      {:?} [{from}] -> [{text}]", stored.chars).expect("writes");
            }
        }
    }
    out
}

#[test]
fn only_invisible_characters_are_left_out() {
    insta::assert_snapshot!(render(
        &[
            "Haupt\u{AD}straße  5",
            "\u{FEFF}\u{200F}רחוב",
            "e\u{AD}\u{301}",
            "خیابان\u{200C}ها",
            "क्\u{200D}ष",
            "a \r\n\tB",
            "Ａ½ｶﾞ",
            "\u{AD}",
        ],
        Normalized::clone
    ));
}

#[test]
fn accents_of_latin_and_greek() {
    insta::assert_snapshot!(render(
        &[
            "Champs-Élysées",
            "Champs-E\u{301}lyse\u{301}es",
            "Straße Łódź Ærøskøbing",
            "Đường Trần Hưng Đạo",
            "sokağı İSTİKLAL",
            "Οδός Αθηνάς ΐ ᾧ",
            "o\u{AD}\u{308}",
        ],
        Normalized::accent_free
    ));
}

/// `ё` and stress marks. The other letters with marks stay, composed or not.
#[test]
fn accents_of_cyrillic() {
    insta::assert_snapshot!(render(
        &[
            "посёлок городско́го ти́па",
            "ОРЁЛ",
            "ѐ ѝ",
            "е\u{308}\u{301}",
            "Набережный",
            "и\u{306} і\u{308} г\u{301} к\u{301} у\u{306}",
            "й ї ѓ ќ ў",
            "ї\u{301}",
            "ӧ ӹ",
        ],
        Normalized::accent_free
    ));
}

/// Other scripts keep their marks. Only their composition can change.
#[test]
fn accents_of_other_scripts() {
    let inputs = [
        "が か\u{3099} ガ",
        "नई दिल्ली",
        "ถนนสุขุมวิท",
        "رَقْم",
        "שָׁלוֹם",
        "ရန်ကုန်",
        "강남대로",
        "\u{1100}\u{1161}\u{11A8}",
        "5\u{301} \u{301}",
    ];
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    for input in inputs {
        assert_eq!(accent_free(input), nfc.normalize(input));
        assert_eq!(ascii(input), nfc.normalize(input));
    }
}

#[test]
fn plain_letters_of_arabic_and_hebrew() {
    insta::assert_snapshot!(render(
        &[
            "شَارِع الإِمَام أحمد آل ٱلسعود",
            "ا\u{654}حمد ا\u{655}مام ا\u{653}ل",
            "مؤسسة حدائق مستشفى",
            "قنـا جـــدّة",
            "ـقنا",
            "١٢ـ١٤ 12ـ14 5ـب",
            "خیابان کوچه",
            "طبقه\u{654} طبقۀ طبقه",
            "لاہور لاھور لاهور ھەولێر ۂ ۃ ۓ",
            "ﻻ ﷲ ﺷﺎﺭﻉ ﭘﺎﺭﮎ ﹰ ﹱ",
            "שְׁדֵרוֹת רְחוֹב־הֶרְצֵל",
            "\u{FB2A}ד\u{FB4B} ﬠﬡ ﭏ",
        ],
        |text| text.plain_letters().expect("changes")
    ));
}

/// Each way to write a word gives the same.
#[test]
fn plain_letters_join_spellings() {
    for spellings in [
        &["أ", "إ", "آ", "ٱ", "ا", "ا\u{654}", "ﺃ", "ﺍ"][..],
        &["مؤسسة", "موسسه", "مـوسسة"],
        &["حدائق", "حدايق"],
        &["طبقه\u{654}", "طبقۀ", "طبقه"],
        &["خیابان", "خيابان"],
        &["جادة", "جاده"],
        &["لاہور", "لاھور", "لاهور"],
        &["שָׁלוֹם", "שלום", "\u{FB2A}לום"],
    ] {
        let forms: Vec<_> = spellings
            .iter()
            .map(|text| plain_letters(text).unwrap_or_else(|| (*text).to_owned()))
            .collect();
        assert!(forms.iter().all(|form| *form == forms[0]), "{forms:?}");
    }
}

#[test]
fn plain_letters_leave_the_rest() {
    for text in [
        "",
        "Müller ş",
        "سينا",
        "سيناء",
        "گل\u{200C}ها",
        "٥ ۵",
        "רח' ת״ד שד׳ תל־אביב",
        "ﬁ が नई",
        "ـ",
        "ــ",
        "\u{FD3E}",
    ] {
        assert_eq!(plain_letters(text), None, "{text}");
    }
    // Marks on anything else stay.
    let form = plain_letters("é 5\u{64E} ة").expect("has a teh marbuta");
    assert_eq!(form, "é 5\u{64E} ه");
}

/// Every code point outside the presentation forms that changes by itself.
#[test]
fn plain_letters_by_code_point() {
    let mut out = String::new();
    for c in '\0'..=char::MAX {
        let form = plain_letters(c.encode_utf8(&mut [0; 4]));
        if is_presentation_form(c) {
            let nfkc = ComposingNormalizerBorrowed::new_nfkc();
            let letters = nfkc.normalize(c.encode_utf8(&mut [0; 4])).into_owned();
            // A mark by itself has a space in its compatibility decomposition,
            // and is nothing in plain letters.
            if letters.starts_with([' ', TATWEEL]) {
                assert_eq!(form, None, "{c:?}");
            } else {
                let expected = plain_letters(&letters).unwrap_or(letters);
                let form = form.unwrap_or_else(|| c.to_string());
                assert_eq!(form, expected, "{c:?}");
            }
        } else if let Some(form) = form {
            writeln!(out, "{:04X} {c} -> {form}", u32::from(c)).expect("writes");
        }
    }
    insta::assert_snapshot!(out);
}

#[test]
fn ascii_letters() {
    insta::assert_snapshot!(render(
        &[
            "Straße STRAẞE",
            "Łódź",
            "Ærøskøbing",
            "Þórsgata Laugavegur Suðurgata",
            "Đường",
            "İSTİKLAL ıstıklal",
            "küçə Əliyev",
            "Ɔkɔ Ŋ ĸ",
            "Œuvre",
            "2ª Nº ﬁ Ｍａｉｎ",
            "Ⅷ ǆ ŉ",
            // Letters it does not have lose only their marks.
            "ʔ\u{301}",
        ],
        Normalized::ascii
    ));
}

/// The dot of Catalan `l·l`, also as part of `ŀ`.
#[test]
fn ascii_middle_dot() {
    assert_eq!(ascii("Paral·lel"), "Parallel");
    assert_eq!(ascii("Paraŀlel"), "Parallel");
    assert_eq!(ascii("PARAL·LEL"), "PARALLEL");
    assert_eq!(ascii("Paral\u{387}lel"), "Parallel");
    assert_eq!(ascii("ł·l·ĺ"), "lll");
    assert_eq!(ascii("a·l l· l··l ·"), "a·l l· l··l ·");
    // Only in the ASCII form.
    assert_eq!(accent_free("l·ĺ"), "l·l");
    // The match form has written ŀ as two characters.
    assert_eq!(crate::normalize("Paraŀlel").ascii().text, "parallel");
    insta::assert_snapshot!(render(&["Paral·lel", "Paraŀlel"], Normalized::ascii));
}

#[test]
fn ascii_punctuation() {
    insta::assert_snapshot!(render(
        &[
            "L’Avenue L‘Avenue Lʼʹʻ′",
            "12–14 a‐b‑c—d−e",
            "„Zur Post“ »Zur Post« ‚x‘ ‹x› “y”",
            "№5 ℅ © … ¿?",
            "１，２（３）\u{3000}\u{A0}５",
            // Belongs to another script, or looks as if it did.
            "二〇三号、東京。「港区」",
            "רח׳ בן־יהודה",
            "5° · ´",
        ],
        Normalized::ascii
    ));
}

/// Both forms agree on what an apostrophe and a hyphen is. The ASCII form
/// leaves the backtick, which is ASCII, and Hebrew punctuation.
#[test]
fn ascii_has_the_apostrophes_and_hyphens_of_the_match_form() {
    let mut left = Vec::new();
    for c in char::MIN..=char::MAX {
        let mut buffer = [0; 4];
        let text: &str = c.encode_utf8(&mut buffer);
        let normalized = crate::normalize(text);
        if matches!(normalized.text(), "'" | "-") && ascii(text) != normalized.text() {
            left.push(c);
        }
    }
    // U+1FEF and U+FF40 are written as the backtick.
    assert_eq!(left, ['`', '\u{5BE}', '\u{5F3}', '\u{1FEF}', '\u{FF40}']);
}

#[test]
fn ascii_leaves_other_scripts() {
    for text in ["Οδός Αθηνάς", "посёлок й", "東京都", "강남대로", "רחוב"]
    {
        assert_eq!(ascii(text), text);
    }
    assert_eq!(ascii("Οδός Müller"), "Οδός Muller");
}

#[test]
fn language_forms() {
    let mut out = String::new();
    for (language, texts) in [
        ("de", &["König", "KÖNIG Übel ä", "Straße", "Ærø"][..]),
        ("et", &["Pärnu mnt", "Õismäe"]),
        ("gsw", &["Züri"]),
        ("da", &["Århus Ærø", "Nørrebrogade", "Malmö"]),
        ("nb", &["Ålesund", "ǿ"]),
        ("nn", &["Å"]),
        ("no", &["Tromsø"]),
        ("sv", &["Malmö", "Västerås"]),
        ("lb", &["Lëtzebuerg Dräi"]),
        ("fi", &["Hämeenkatu"]),
        ("DE", &["König"]),
        ("", &["König"]),
    ] {
        for text in texts {
            let form = ascii_in(text, language).unwrap_or("None".to_owned());
            writeln!(out, "{language:3} {text}: {form} | {}", ascii(text)).expect("writes");
        }
    }
    insta::assert_snapshot!(out);
}

#[test]
fn language_forms_of_decomposed_letters() {
    assert_eq!(ascii_in("a\u{308}", "de").as_deref(), Some("ae"));
    assert_eq!(ascii_in("O\u{308}", "et").as_deref(), Some("OE"));
    assert_eq!(ascii_in("A\u{30A}", "da").as_deref(), Some("AA"));
    assert_eq!(ascii_in("ø\u{301}", "nb").as_deref(), Some("oe"));
    // Too late: the umlaut is gone.
    let accent_free = Normalized::visible("König").accent_free();
    assert_eq!(accent_free.ascii_in("de"), None);
}

/// `None` is for one text, not for the address: what #75 does with tokens.
#[test]
fn language_form_token_by_token() {
    let text = "König Straße";
    let form: String = tokenize(text)
        .iter()
        .map(|token| {
            let token = Normalized::visible(token.text(text).expect("is in the text"));
            token.ascii_in("de").unwrap_or_else(|| token.ascii()).text
        })
        .collect();
    assert_eq!(form.to_lowercase(), "koenig strasse");
}

/// The ASCII forms of the tokens of `text`, with a space between two number
/// tokens that touch: what #75 does when it puts tokens together again.
fn ascii_by_token(text: &str) -> String {
    let mut out = String::new();
    let mut after_number = false;
    for token in tokenize(text) {
        let is_number = token.kind == TokenKind::Number;
        if after_number && is_number {
            out.push(' ');
        }
        after_number = is_number;
        out.push_str(&ascii(token.text(text).expect("is in the text")));
    }
    out
}

#[test]
fn numbers_do_not_run_together() {
    for (text, expected) in [
        ("12½", "12 1/2"),
        ("12²", "12 2"),
        ("3①", "3 1"),
        ("12 ½", "12 1/2"),
        ("½", "1/2"),
        ("①②", "1 2"),
    ] {
        assert_eq!(ascii(text), expected, "{text}");
        assert_eq!(ascii_by_token(text), expected, "{text} by token");
    }
    for (text, expected) in [
        ("½5", "1/2 5"),
        ("m²", "m2"),
        ("12１", "121"),
        ("1⁄2", "1/2"),
        ("５", "5"),
        ("٥½", "٥ 1/2"),
    ] {
        assert_eq!(ascii(text), expected, "{text}");
    }
    // The space belongs to the symbol.
    insta::assert_snapshot!(render(&["12½", "½5"], Normalized::ascii));
}

#[test]
fn forms_of_normalized_text() {
    let normalized = crate::normalize("SOKAĞI  5");
    let form = normalized.accent_free();
    assert_eq!(form.text(), "sokagi 5");
    let stored = form.stored_range(4..7).expect("is mapped");
    assert_eq!(stored.chars, 4..8);

    let text = "ﬁß’ é";
    let tokens = normalize_tokens(text, &tokenize(text));
    check_map(text, &tokens.normalized().ascii()).expect("is a map");
    assert_eq!(tokens.normalized().ascii().text(), "fiss' e");
}

/// Either both cases of a letter have an ASCII form or neither has, and it is
/// the same one. So text can be lowercased before or after.
#[test]
fn case_pairs_have_the_same_ascii_form() {
    let case = CaseMapper::new();
    let form = |c: char| ascii(c.encode_utf8(&mut [0; 4]));
    let mut pairs = 0;
    for c in '\0'..=char::MAX {
        for other in [case.simple_lowercase(c), case.simple_uppercase(c)] {
            if other == c {
                continue;
            }
            let (form, other_form) = (form(c), form(other));
            assert_eq!(form.is_ascii(), other_form.is_ascii(), "{c} {other}");
            if form.is_ascii() {
                pairs += 1;
                let (form, other_form) = (form.to_lowercase(), other_form.to_lowercase());
                assert_eq!(form, other_form, "{c} {other}");
            }
        }
    }
    // Not an empty check: there are 919, each pair counted from both sides.
    assert!(pairs > 900, "{pairs}");
}

/// The Latin letters that have no plain form.
///
/// The set: every code point whose Script property is Latin and whose
/// General_Category is a letter or a letter number (L or Nl), in the Unicode
/// version of ICU4X's data, whose ASCII form is not ASCII. It holds more than
/// the characters with LATIN in their name: phonetic letters are often called
/// MODIFIER LETTER SMALL something.
#[test]
fn latin_letters_without_an_ascii_form() {
    let mut left = Vec::new();
    for c in '\0'..=char::MAX {
        let is_letter = GeneralCategoryGroup::Letter.contains(category(c))
            || category(c) == GeneralCategory::LetterNumber;
        if script(c) == Script::Latin && is_letter {
            let form = ascii(c.encode_utf8(&mut [0; 4]));
            if !form.is_ascii() {
                left.push(c);
            }
        }
    }
    let mut out = format!(
        "{} code points with Script=Latin, General_Category L or Nl and an ASCII form that is \
         not ASCII\n",
        left.len()
    );
    for block in left.chunk_by(|a, b| u32::from(*a) >> 8 == u32::from(*b) >> 8) {
        write!(out, "{:04X}:", u32::from(block[0]) >> 8 << 8).expect("writes");
        for c in block {
            write!(out, " {c}").expect("writes");
        }
        out.push('\n');
    }
    insta::assert_snapshot!(out);
}

/// Letters, marks and symbols of the three scripts that lose accents.
fn accented() -> impl Strategy<Value = String> {
    let letter = |script: Script| {
        any::<char>()
            .prop_union(proptest::char::range('\u{C0}', '\u{58F}'))
            .or(proptest::char::range('\u{1E00}', '\u{1FFF}'))
            .prop_filter(script.long_name(), move |&c| super::script(c) == script)
    };
    let mark = proptest::sample::select(vec![
        '\u{300}', '\u{301}', '\u{302}', '\u{303}', '\u{306}', '\u{307}', '\u{308}', '\u{30A}',
        '\u{313}', '\u{31B}', '\u{323}', '\u{327}', '\u{345}',
    ]);
    let base =
        proptest::sample::select("aAouUOøØeilєеиіїйгкуАЕУаοωιΑρ ".chars().collect::<Vec<_>>());
    let part = prop_oneof![
        letter(Script::Latin),
        letter(Script::Greek),
        letter(Script::Cyrillic),
        base.clone(),
        base,
        mark.clone(),
        mark,
    ];
    proptest::collection::vec(part, 0..12).prop_map(String::from_iter)
}

/// Text of Latin letters that have a plain form, with marks, digits,
/// punctuation and symbols.
fn latin() -> impl Strategy<Value = String> {
    let letter = proptest::char::range('\u{AA}', '\u{24F}')
        .prop_union(proptest::char::range('\u{1E00}', '\u{1EFF}'))
        .or(proptest::char::range('\u{2C60}', '\u{2C7F}'))
        .or(proptest::char::range('\u{FB00}', '\u{FB06}'))
        .or(proptest::char::range('\u{FF21}', '\u{FF5A}'))
        .prop_filter("has a plain form", |&c| {
            script(c) == Script::Latin && ascii(c.encode_utf8(&mut [0; 4])).is_ascii()
        });
    let mark = proptest::char::range('\u{300}', '\u{36F}');
    let other = proptest::sample::select(
        "’‘“”„«»–‐‑…№½²①１／（ \u{A0}\u{AD}lL"
            .chars()
            .collect::<Vec<_>>(),
    );
    // A mark goes to a letter: on anything else it stays.
    let part = prop_oneof![
        4 => letter.clone().prop_map(String::from),
        2 => (letter, mark).prop_map(|(letter, mark)| format!("{letter}{mark}")),
        2 => proptest::char::range(' ', '~').prop_map(String::from),
        2 => other.prop_map(String::from),
    ];
    proptest::collection::vec(part, 0..12).prop_map(|parts| parts.concat())
}

/// Arabic and Hebrew letters and presentation forms, with marks of any kind,
/// tatweels, digits and a few other letters.
fn arabic_and_hebrew() -> impl Strategy<Value = String> {
    let part = prop_oneof![
        3 => proptest::char::range('\u{620}', '\u{6FF}'),
        1 => proptest::char::range('\u{590}', '\u{5F4}'),
        1 => proptest::char::range('\u{FB1D}', '\u{FDFF}'),
        1 => proptest::char::range('\u{FE70}', '\u{FEFC}'),
        1 => proptest::char::range('\u{64B}', '\u{65F}'),
        3 => proptest::sample::select(
            "ـــ 1٥½eل·\u{301}\u{308}\u{34F}\u{200C}\u{200D}\u{AD}".chars().collect::<Vec<_>>()
        ),
    ];
    proptest::collection::vec(part, 0..12).prop_map(String::from_iter)
}

const LANGUAGES: [&str; 8] = ["de", "et", "gsw", "da", "nb", "nn", "no", "sv"];

/// Every form of `text`.
fn forms(text: &Normalized) -> Vec<Normalized> {
    let mut out = vec![text.accent_free(), text.ascii()];
    out.extend(LANGUAGES.iter().filter_map(|l| text.ascii_in(l)));
    out.extend(text.plain_letters());
    out
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn visible_drops_only_invisible_characters(text in any_text()) {
        let kept: String = text.chars().filter(|&c| !is_ignored(c)).collect();
        let normalized = Normalized::visible(&text);
        prop_assert_eq!(normalized.text(), kept);
        check_map(&text, &normalized)?;
    }

    #[test]
    fn forms_are_idempotent(text in prop_oneof![any_text(), accented(), latin(), arabic_and_hebrew()]) {
        let visible = Normalized::visible(&text);
        let once = visible.accent_free();
        prop_assert_eq!(once.accent_free().text, once.text);
        let once = visible.ascii();
        prop_assert_eq!(once.ascii().text, once.text);
        if let Some(once) = visible.plain_letters() {
            prop_assert_eq!(once.plain_letters(), None);
        }
        for language in LANGUAGES {
            if let Some(once) = visible.ascii_in(language) {
                prop_assert_eq!(once.ascii_in(language), None);
                prop_assert_eq!(once.ascii().text, once.text);
            }
        }
    }

    #[test]
    fn forms_keep_the_map(text in prop_oneof![any_text(), accented(), latin(), arabic_and_hebrew()]) {
        for form in forms(&Normalized::visible(&text)) {
            check_map(&text, &form)?;
        }
        for form in forms(&crate::normalize(&text)) {
            check_map(&text, &form)?;
        }
        for form in forms(normalize_tokens(&text, &tokenize(&text)).normalized()) {
            check_map(&text, &form)?;
        }
    }

    #[test]
    fn composition_changes_nothing(text in prop_oneof![accented(), any_text(), arabic_and_hebrew()]) {
        let composed = ComposingNormalizerBorrowed::new_nfc().normalize(&text);
        let decomposed = DecomposingNormalizerBorrowed::new_nfd().normalize(&text);
        let texts = |text: &str| -> Vec<Option<String>> {
            let text = Normalized::visible(text);
            let mut out = vec![Some(text.accent_free().text), Some(text.ascii().text)];
            out.extend(LANGUAGES.map(|l| text.ascii_in(l).map(|form| form.text)));
            out.push(text.plain_letters().map(|form| form.text));
            out
        };
        prop_assert_eq!(texts(&composed), texts(&decomposed));
        prop_assert_eq!(texts(&composed), texts(&text));
    }

    #[test]
    fn forms_are_in_nfc(text in prop_oneof![any_text(), accented(), latin(), arabic_and_hebrew()]) {
        for form in forms(&Normalized::visible(&text)) {
            prop_assert!(ComposingNormalizerBorrowed::new_nfc().is_normalized(form.text()));
        }
    }

    #[test]
    fn ascii_forms_of_latin_text_are_ascii(text in latin()) {
        let text = Normalized::visible(&text);
        prop_assert!(text.ascii().text().is_ascii(), "{}", text.ascii().text());
        for language in LANGUAGES {
            prop_assert!(text.ascii_in(language).is_none_or(|form| form.text().is_ascii()));
        }
    }

    /// Leaving a tatweel out never makes one number of two.
    #[test]
    fn plain_letters_join_no_numbers(text in arabic_and_hebrew()) {
        let numbers = |text: &str| {
            text.split(|c: char| !c.is_numeric()).filter(|n| !n.is_empty()).map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let visible = Normalized::visible(&text);
        if let Some(form) = visible.plain_letters() {
            prop_assert_eq!(numbers(form.text()), numbers(visible.text()));
        }
    }

    /// Without Latin, Greek and Cyrillic letters, only composition changes.
    #[test]
    fn other_scripts_keep_their_accents(text in any_text()) {
        let text: String = text
            .chars()
            .filter(|&c| !matches!(script(c), Script::Latin | Script::Greek | Script::Cyrillic))
            .collect();
        let visible = Normalized::visible(&text);
        let nfc = ComposingNormalizerBorrowed::new_nfc().normalize(visible.text());
        prop_assert_eq!(visible.accent_free().text, nfc);
    }
}
