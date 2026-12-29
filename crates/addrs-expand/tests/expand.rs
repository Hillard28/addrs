//! Expands hand-written addresses with the dictionaries of
//! `testdata/expand/dictionaries/`, and some with the repository's own.

mod common;

use std::collections::HashSet;
use std::fmt::Write as _;
use std::sync::LazyLock;

use addrs_dict::Category;
use addrs_expand::{DEFAULT_LIMIT, Expander, ExpanderError, Expansions, Options};
use icu_normalizer::ComposingNormalizerBorrowed;
use proptest::prelude::*;

const FIXTURE: &str = "testdata/expand/dictionaries";

type Fixture = Expander<Vec<u8>>;

static EXPANDER: LazyLock<Fixture> =
    LazyLock::new(|| Expander::new(common::lookups(FIXTURE)).expect("has `all`"));

fn expand_in(languages: &[&str], address: &str) -> Expansions {
    let options = Options {
        languages,
        ..Options::default()
    };
    EXPANDER.expand(address, &options)
}

/// All variants in `languages`, none of them left out.
fn variants(languages: &[&str], address: &str) -> Vec<String> {
    let expansions = expand_in(languages, address);
    assert!(!expansions.is_truncated(), "{address}");
    assert!(expansions.languages_without_dictionary().is_empty());
    expansions.into_variants()
}

/// Each address with its variants, in order.
fn render(languages: &[&str], addresses: &[&str]) -> String {
    let mut out = String::new();
    for address in addresses {
        writeln!(out, "{}", address.escape_debug()).expect("writes");
        for variant in variants(languages, address) {
            writeln!(out, "    {}", variant.escape_debug()).expect("writes");
        }
    }
    out
}

/// Whether two ways to write an address have a variant in common.
fn share(languages: &[&str], one: &str, other: &str) -> bool {
    let one = variants(languages, one);
    variants(languages, other).iter().any(|v| one.contains(v))
}

#[test]
fn english() {
    insta::assert_snapshot!(render(
        &["en"],
        &[
            "12 MAIN Street",
            "12 Main Ave",
            // Two readings, and the text as written.
            "12  Main\tSt",
            "Dr. Smith Dr",
            // Phrases of `all`.
            "5 MLK Ave",
            "",
            " \n ",
        ]
    ));
}

#[test]
fn spaces_next_to_replaced_phrases() {
    insta::assert_snapshot!(render(
        &["en"],
        &[
            "St.Louis",
            "1/F Main Ave",
            "A&B",
            // Punctuation is dropped, and leaves a space.
            "(Main Ave), 5",
            "Main Ave,5",
            // A canonical form is not replaced.
            "Main-Avenue/5",
        ]
    ));
    insta::assert_snapshot!(render(&["es"], &["C/Mayor 5", "C/ Ocho", "C/Mayor s/n"]));
}

#[test]
fn numbers_that_touch() {
    insta::assert_snapshot!(render(
        &["en"],
        &["12½ Main Ave", "12² Ave", "3① Ave", "12 1/2 Ave"]
    ));
    assert!(share(&["en"], "12½ Main Ave", "12 1/2 Main Avenue"));
}

/// No space in scripts without them, whatever is replaced.
#[test]
fn scripts_without_spaces() {
    insta::assert_snapshot!(render(&["zh"], &["中山路12号", "人民大路5号 3室"]));
    insta::assert_snapshot!(render(&["ja"], &["銀座ビルヂング5"]));
    insta::assert_snapshot!(render(&["th"], &["ถ.สุขุมวิท 5"]));
}

#[test]
fn initials_keep_the_text_as_written() {
    insta::assert_snapshot!(render(&["en"], &["J.R. Smith", "JR Smith", "5 N.W. Ave"]));
}

#[test]
fn accents_and_ascii() {
    insta::assert_snapshot!(render(
        &["de"],
        &["König Straße 5", "Koenig Str. 5", "Konig Strasse 5"]
    ));
    insta::assert_snapshot!(render(&["sv"], &["van Gogh", "Van 2"]));
    insta::assert_snapshot!(render(&["pt"], &["Rua Marco Polo"]));

    let polo = variants(&["pt"], "Rua Marco Polo");
    for expected in ["rua marco polo", "rua março polo"] {
        assert!(polo.iter().any(|v| v == expected), "{expected}");
    }
}

#[test]
fn composed_and_decomposed_text_give_the_same() {
    let composed = variants(&["de"], "K\u{F6}nig Str. 5");
    assert_eq!(variants(&["de"], "Ko\u{308}nig Str. 5"), composed);
}

#[test]
fn invisible_characters_are_left_out() {
    assert_eq!(
        variants(&["en"], "\u{200E}Ma\u{AD}in \u{200B} Ave\u{FEFF}"),
        ["main avenue"]
    );
}

#[test]
fn transliteration() {
    insta::assert_snapshot!(render(
        &["ru"],
        &[
            "пл. Ленина",
            "pl. Lenina",
            "ул. Большая 5",
            "ул. Советская 5"
        ]
    ));
    insta::assert_snapshot!(render(&["el"], &["Λεωφ. Αθηνών 5"]));
    insta::assert_snapshot!(render(&["ja"], &["しんいちビル 5", "東京ビル"]));
}

/// A final sigma is one before punctuation too, and the marks that ICU4X puts
/// on it (`odos:\u{331} 5`) are not there.
#[test]
fn punctuation_after_greek_is_dropped() {
    for (greek, latin) in [
        ("ΟΔΟΣ: 5", "odos 5"),
        ("Αθήνα; 5?", "athina 5"),
        // Lowercased before it is transliterated, so capitals change nothing.
        ("ΛΕΥΚΑΔΑΣ 5", "lefkadas 5"),
    ] {
        let forms = variants(&["el"], greek);
        assert!(forms.iter().any(|v| v == latin), "{greek}: {forms:?}");
        assert!(
            !forms.iter().any(|v| v.contains([':', ';', '?'])),
            "{greek}: {forms:?}"
        );
    }
}

/// ICU4X writes `na'ī dillī` and `phāēṭāē`, which nobody types.
#[test]
fn devanagari_has_no_added_apostrophes() {
    for (devanagari, latin) in [
        ("नई दिल्ली", "nai dilli"),
        ("न्यू रोड ५", "nyu rod 5"),
        ("मुंबई, Sector ५", "mumbai sector 5"),
        ("फाेटाे", "photo"),
        ("पंजाब", "panjab"),
    ] {
        let forms = expand_in(&["hi"], devanagari).into_variants();
        assert!(forms.iter().any(|v| v == latin), "{devanagari}: {forms:?}");
        assert!(!forms.iter().any(|v| v.contains('\'')), "{forms:?}");
    }
}

/// People leave out the vowels that they do not say.
#[test]
fn devanagari_matches_what_people_type() {
    for (language, devanagari, latin) in [
        ("hi", "महात्मा गांधी मार्ग ५", "Mahatma Gandhi Marg 5"),
        ("hi", "लखनऊ", "Lakhnau"),
        ("hi", "रामनगर", "Ramnagar"),
        (
            "hi",
            "सरदार पटेल भवन, वाराणसी",
            "Sardar Patel Bhavan, Varanasi",
        ),
        ("mr", "सोलापूर", "Solapur"),
        ("ne", "पोखरा महानगरपालिका", "Pokhara Mahanagarpalika"),
    ] {
        let forms = expand_in(&[language], devanagari).into_variants();
        let latin = expand_in(&[language], latin).into_variants();
        assert!(
            latin.iter().any(|v| forms.contains(v)),
            "{devanagari}: {forms:?}"
        );
    }
    // One form, not two.
    let forms = expand_in(&["hi"], "मार्ग").into_variants();
    assert!(!forms.iter().any(|v| v == "marga"), "{forms:?}");
}

/// People type the hyphens of the standard, or a space, or nothing.
#[test]
fn hangul_matches_latin_with_and_without_hyphens() {
    let forms = expand_in(&["ko"], "종로구 종로 3가 5, 101 동 2층").into_variants();
    insta::assert_snapshot!(forms.join("\n"));
    let share = |hangul: &str, latin: &str| {
        let forms = expand_in(&["ko"], hangul).into_variants();
        let latin = expand_in(&["ko"], latin).into_variants();
        latin.iter().any(|v| forms.contains(v))
    };
    for (hangul, latin) in [
        ("강남구 테헤란로 152", "Gangnam-gu Teheran-ro 152"),
        ("종로구 종로 3가", "Jongno-gu Jongno 3-ga"),
        ("신림동 101동 202호", "Sillim-dong 101-dong 202-ho"),
        ("세종대로 14 길", "Sejong-daero 14-gil"),
        ("종로구", "Jongno-gu"),
        ("종로구", "Jongno gu"),
        ("종로구", "Jongnogu"),
        // The hyphen between two numbers does not stand for the others.
        ("종로구 세종대로 209-1", "Jongno-gu Sejong-daero 209-1"),
        ("종로구 세종대로 209-1", "Jongno gu Sejong daero 209-1"),
        ("종로구 세종대로 209-1", "Jongnogu Sejongdaero 209-1"),
        // Loanwords, in their own spelling.
        ("디지털로 300", "Digital-ro 300"),
        ("월드컵북로 396", "World Cup buk-ro 396"),
        ("가산디지털1로 168", "Gasan digital 1-ro 168"),
        (
            "올림픽로 300, 롯데월드타워",
            "Olympic-ro 300, Rotdewoldeu Tower",
        ),
        ("연세로 50", "Yonsei-ro 50"),
    ] {
        assert!(share(hangul, latin), "{hangul}");
    }
    assert!(share("세종대로 14 길", "세종대로14길"));
}

/// People leave out the soft and the hard sign, and the dot of `Sovet·skaya`.
#[test]
fn transliterated_text_matches_what_people_type() {
    for (cyrillic, latin) in [
        ("пл. Ленина", "pl. Lenina"),
        ("площадь Ленина", "ploshchad Lenina"),
        ("ул. Большая 5", "ul. Bolshaya 5"),
        ("ул. Большая 5", "ul. Bol'shaya 5"),
        ("ул. Подъездная 5", "ul. Podyezdnaya 5"),
        ("ул. Советская 5", "ul. Sovetskaya 5"),
    ] {
        assert!(share(&["ru"], cyrillic, latin), "{cyrillic} {latin}");
    }
    // An apostrophe of the address itself is not such a mark: it goes in the
    // loose form of the whole text, not only where transliteration adds marks.
    let mixed = variants(&["ru"], "Большая O'Connell");
    for expected in ["bolshaya o'connell", "bolshaya oconnell"] {
        assert!(mixed.iter().any(|v| v == expected), "{mixed:?}");
    }
}

/// Each apostrophe that people type, although the Ukrainian transform writes
/// `’` as `ʺ` and leaves the others as they are.
#[test]
fn ukrainian_apostrophes_match() {
    for apostrophe in ["'", "’", "ʼ"] {
        let cyrillic = format!("вул. Кам{apostrophe}янецька 5");
        assert!(
            share(&["uk"], &cyrillic, "vul. Kam'yanetska 5"),
            "{cyrillic}"
        );
        let latin = format!("vul. Kam{apostrophe}yanetska 5");
        assert!(share(&["uk"], &cyrillic, &latin), "{latin}");
    }
    insta::assert_snapshot!(render(
        &["uk"],
        &["вул. Кам’янецька 5", "вул. Кам’янецька 5, “Дружба”"]
    ));
}

/// The routing gets the whole tag and the country.
#[test]
fn country_and_region() {
    let first_latin = |languages: &[&str], country| {
        let options = Options {
            languages,
            country,
            ..Options::default()
        };
        let all = EXPANDER.expand("Горица 5", &options).into_variants();
        all.into_iter().find(|v| v.starts_with(|c: char| c < 'Ͱ'))
    };
    let serbian = Some("gorica 5".to_owned());
    assert_eq!(first_latin(&["sr"], None), serbian);
    assert_eq!(first_latin(&["en"], Some("RS")), serbian);
    assert_eq!(first_latin(&["en-RS"], None), serbian);
    assert_eq!(first_latin(&[], Some("RS")), serbian);
    // The generic table.
    let generic = Some("goritsa 5".to_owned());
    assert_eq!(first_latin(&["en"], None), generic);
}

#[test]
fn the_primary_subtag_picks_the_dictionary() {
    let expected = variants(&["de"], "König Str. 5");
    assert!(expected.iter().any(|v| v == "koenig strasse 5"));
    for tag in ["de-AT", "DE", "de_CH", "De-Latn-DE"] {
        assert_eq!(variants(&[tag], "König Str. 5"), expected, "{tag}");
    }
    let expected = variants(&["nb"], "Østre Gt 5");
    for expected in ["østre gate 5", "oestre gate 5", "ostre gate 5"] {
        assert!(
            variants(&["no"], "Østre Gt 5")
                .iter()
                .any(|v| v == expected)
        );
    }
    for tag in ["no", "nn", "nn-NO"] {
        assert_eq!(variants(&[tag], "Østre Gt 5"), expected, "{tag}");
    }
}

#[test]
fn a_language_without_a_dictionary_is_reported() {
    let expansions = expand_in(&["en", "xx-YY", "fr", "all", "", "und"], "5 MLK Ave");
    assert_eq!(
        expansions.languages_without_dictionary(),
        ["xx-YY", "all", "", "und"]
    );
    // It is still expanded, with `all`.
    assert_eq!(
        expand_in(&["xx"], "5 MLK Ave").variants(),
        ["5 martin luther king junior ave"]
    );
    // No language was asked for, so none is missing.
    let expansions = expand_in(&[], "5 MLK Ave");
    assert_eq!(expansions.variants(), ["5 martin luther king junior ave"]);
    assert!(expansions.languages_without_dictionary().is_empty());
}

#[test]
fn all_is_required_and_no_language_comes_twice() {
    let without_all = common::lookups(FIXTURE)
        .into_iter()
        .filter(|lookup| lookup.header().language != "all");
    assert_eq!(
        Expander::new(without_all).expect_err("has no `all`"),
        ExpanderError::NoAll
    );
    let twice = common::lookups(FIXTURE)
        .into_iter()
        .chain(common::lookups(FIXTURE));
    assert_eq!(
        Expander::new(twice).expect_err("has all of them twice"),
        ExpanderError::Duplicate("all".to_owned())
    );
}

#[test]
fn dotted_i_in_any_language() {
    for language in ["en", "tr", "de"] {
        for address in ["İstanbul 5", "I\u{307}stanbul 5", "i\u{307}stanbul 5"] {
            assert_eq!(
                variants(&[language], address),
                ["istanbul 5"],
                "{language} {address}"
            );
        }
    }
    // Also with another mark between the two.
    assert_eq!(
        variants(&["en"], "I\u{323}\u{307} 5"),
        ["\u{1ECB} 5", "i 5"]
    );
}

#[test]
fn several_languages_take_turns() {
    let options = |limit| Options {
        languages: &["en", "fr"],
        limit,
        ..Options::default()
    };
    // `R` is only French, and `St` only English.
    let expansions = EXPANDER.expand("R St", &options(DEFAULT_LIMIT));
    assert_eq!(
        expansions.variants(),
        ["r street", "rue st", "r saint", "r st"]
    );
    let first_two = EXPANDER.expand("R St", &options(2));
    assert_eq!(first_two.variants(), ["r street", "rue st"]);
    assert!(first_two.is_truncated());
}

/// Each `St` has three choices, and each `Dr` two.
const AMBIGUOUS: &str = "St Dr St Dr St";

fn with_limit(address: &str, limit: usize) -> Expansions {
    let options = Options {
        languages: &["en"],
        limit,
        ..Options::default()
    };
    EXPANDER.expand(address, &options)
}

#[test]
fn the_limit_is_deterministic_and_never_silent() {
    let expansions = with_limit(AMBIGUOUS, DEFAULT_LIMIT);
    assert_eq!(expansions.variants().len(), DEFAULT_LIMIT);
    assert!(expansions.is_truncated());
    for _ in 0..5 {
        assert_eq!(with_limit(AMBIGUOUS, DEFAULT_LIMIT), expansions);
        // Nor does it depend on the instance: hash maps have random seeds.
        let other = Expander::new(common::lookups(FIXTURE)).expect("has `all`");
        let options = Options {
            languages: &["en"],
            ..Options::default()
        };
        assert_eq!(other.expand(AMBIGUOUS, &options), expansions);
    }
    insta::assert_snapshot!(with_limit(AMBIGUOUS, 20).variants().join("\n"));
}

#[test]
fn the_limit_is_exact() {
    let count = 3 * 2 * 3 * 2 * 3;
    let all = with_limit(AMBIGUOUS, count);
    assert_eq!(all.variants().len(), count);
    assert!(!all.is_truncated());
    assert_eq!(with_limit(AMBIGUOUS, usize::MAX), all);
    for limit in 0..count {
        let some = with_limit(AMBIGUOUS, limit);
        assert_eq!(some.variants(), &all.variants()[..limit]);
        assert!(some.is_truncated(), "{limit}");
    }
    // In the middle of the forms of one combination.
    let options = |limit| Options {
        languages: &["de"],
        limit,
        ..Options::default()
    };
    let forms = EXPANDER.expand("König Straße", &options(4));
    assert_eq!(forms.variants().len(), 4);
    assert!(!forms.is_truncated());
    assert!(EXPANDER.expand("König Straße", &options(3)).is_truncated());
    // Nothing to leave out.
    assert_eq!(with_limit("", 0), Expansions::default());
}

/// The combinations of this text have more digits than fit in any integer.
#[test]
fn a_long_ambiguous_text_ends() {
    let expansions = with_limit(&"St Dr. ".repeat(5_000), DEFAULT_LIMIT);
    assert_eq!(expansions.variants().len(), DEFAULT_LIMIT);
    assert!(expansions.is_truncated());
}

/// `a` and `A.` are one choice. As two, they would double the combinations each
/// time, and none of them would give a new variant.
#[test]
fn repeated_variants_are_not_left_out() {
    let expander = Expander::new(common::lookups("dictionaries")).expect("has `all`");
    // Found by the fuzz target `expand`.
    let options = Options {
        languages: &["xx", "en-RU"],
        country: Some("CN"),
        limit: 61,
    };
    let expansions = expander.expand("&2&\0.A.$1.A.$1\u{8}r", &options);
    assert_eq!(expansions.variants().len(), 16);
    assert!(!expansions.is_truncated());

    for address in ["m a.$1", "b a.$1", "m p a.$1"] {
        let options = Options {
            languages: &["en"],
            ..Options::default()
        };
        let expansions = expander.expand(&address.repeat(14), &options);
        assert!(!expansions.is_truncated(), "{address}");
        assert_eq!(expansions.variants().len(), 2, "{address}");
    }
}

#[test]
fn can_be_shared_between_threads() {
    fn is_shared<T: Send + Sync>(_: &T) {}
    is_shared(&*EXPANDER);
}

/// The repository's dictionaries have more readings than the fixture, so this
/// only looks for some variants.
#[test]
fn with_the_dictionaries_of_the_repository() {
    let expander = Expander::new(common::lookups("dictionaries")).expect("has `all`");
    for (language, address, expected) in [
        ("en", "123 Main St.Louis", "123 main saint louis"),
        ("en", "P.O. Box 5", "post office box 5"),
        ("en", "J.R. Smith", "jr smith"),
        ("en", "J.R. Smith", "j r smith"),
        ("en", "J.R. Smith", "junior smith"),
        ("de-AT", "König Straße 5", "koenig strasse 5"),
        ("es", "C/ Ocho 5", "calle ocho 5"),
        ("fr", "12 Bd. Voltaire", "12 boulevard voltaire"),
        ("nn", "Store Gt 5", "store gata 5"),
        ("no", "Lange V. 5", "lange veg 5"),
        ("pt-BR", "R. Marco Polo", "rua marco polo"),
        ("ru", "ул. Большая 5", "ulitsa bolshaya 5"),
        ("ru", "ul. Bolshaya 5", "ulitsa bolshaya 5"),
        ("ru", "пл. Ленина", "ploshchad lenina"),
        ("ru", "pl. Lenina", "ploshchad lenina"),
        ("uk", "вул. Кам'янецька 5", "vulytsya kam'yanetska 5"),
        ("uk", "вул. Кам’янецька 5", "vulytsya kam'yanetska 5"),
        ("uk", "вул. Камʼянецька 5", "vulytsya kam'yanetska 5"),
        ("uk", "vul. Kam'yanetska 5", "vulytsia kam'yanetska 5"),
        ("uk", "vul. Kam'yanetska 5", "vulytsya kamyanetska 5"),
        ("be", "улица Ленина 5", "ulitsa lenina 5"),
        ("uk", "улица Shell этаж", "ulitsa shell etazh"),
        ("sr", "Краља Петра І 5", "kralja petra i 5"),
        (
            "uk",
            "вул. Кам’янецька 5, “Дружба”",
            "vulytsya kam'yanetska 5 druzhba",
        ),
        (
            "ko",
            "강남구 테헤란로 14 길 5, 101동",
            "gangnam-gu teheran-ro 14-gil 5 101-dong",
        ),
        ("zh", "中山路12号", "中山路12号"),
        ("zh", "长安街12号", "chang'an jie 12 hao"),
        ("zh", "长安街12号", "changan jie 12 hao"),
        ("zh-TW", "長安街12號", "chang'an jie 12 hao"),
        (
            "zh",
            "厦门市重庆路5幢，2楼",
            "xiamen shi chongqing lu 5 zhuang 2 lou",
        ),
    ] {
        let options = Options {
            languages: &[language],
            ..Options::default()
        };
        let expansions = expander.expand(address, &options);
        assert!(expansions.languages_without_dictionary().is_empty());
        assert!(
            expansions.variants().iter().any(|v| v == expected),
            "{language} {address}: {:?}",
            expansions.variants()
        );
    }
}

/// A letter before a character typed for an apostrophe is not a word: the `O`
/// of ``O`Connell`` is not an "office".
#[test]
fn a_typed_apostrophe_keeps_the_word_whole() {
    let expander = Expander::new(common::lookups("dictionaries")).expect("has `all`");
    let variants = |address| {
        let options = Options {
            languages: &["en"],
            ..Options::default()
        };
        expander.expand(address, &options).variants().to_vec()
    };
    for address in [
        "O'Connell St",
        "O`Connell St",
        "O’Connell St",
        "O´Connell St",
        "O′Connell St",
    ] {
        let variants = variants(address);
        assert!(
            variants.iter().any(|v| v == "o'connell street"),
            "{variants:?}"
        );
        assert!(
            !variants.iter().any(|v| v.contains("office")),
            "{variants:?}"
        );
    }
}

/// The lookup files of `dictionaries/` for Chinese.
static CHINESE: LazyLock<Fixture> = LazyLock::new(|| {
    let lookups = common::lookups("dictionaries").into_iter();
    let chinese = lookups.filter(|lookup| matches!(&*lookup.header().language, "zh" | "all"));
    Expander::new(chinese).expect("has `all`")
});

#[test]
fn pinyin_as_people_type_it() {
    let variants = |address| {
        let options = Options {
            languages: &["zh"],
            ..Options::default()
        };
        let expansions = CHINESE.expand(address, &options);
        assert!(!expansions.is_truncated(), "{address}");
        expansions.into_variants()
    };
    for (han, latin) in [
        (
            "北京市朝阳区建国路88号",
            "Beijing Shi Chaoyang Qu Jianguo Lu 88 Hao",
        ),
        (
            "臺北市中山區民生東路",
            "Taibei Shi Zhongshan Qu Minsheng Dong Lu",
        ),
        ("中关村南大街5号", "Zhongguancun Nan Dajie 5 Hao"),
        ("西安市", "Xi'an Shi"),
        ("西安市", "Xi’an Shi"),
        ("西安市", "Xian Shi"),
        ("S202省道", "S202 Shengdao"),
        ("S202省道", "S202 Sheng Dao"),
    ] {
        let typed = variants(latin);
        assert!(
            variants(han).iter().any(|variant| typed.contains(variant)),
            "{han}: {typed:?}"
        );
    }
}

/// What transliteration makes of the Han phrases in `dictionaries/zh` is what
/// the dictionary makes of their pinyin, by itself and after a name.
#[test]
fn pinyin_agrees_with_the_dictionary() {
    // The table reads it as lòng, as in Shanghai, and the dictionary has nòng.
    const OTHER_READING: [&str; 1] = ["弄"];
    // `三段` and `五鄰`: they come after a number, not after a name.
    const AFTER_NUMBERS: [&str; 2] = ["段", "鄰"];

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dictionaries");
    let dictionaries = addrs_dict::load(&root).unwrap_or_else(|err| panic!("{err}"));
    let files = dictionaries
        .files
        .iter()
        .filter(|file| file.directory == "zh");
    let latin = |text: &str| addrs_translit::transliterate(text, Some("zh"), None);
    let (mut readings, mut after_names) = (0, 0);
    let mut exceptions = Vec::new();
    for file in files {
        let canonicals: HashSet<&str> = file.entries.iter().map(|e| &*e.canonical).collect();
        for phrase in file.entries.iter().flat_map(addrs_dict::Entry::phrases) {
            let Some(pinyin) = latin(phrase) else {
                continue;
            };
            if OTHER_READING.contains(&phrase) {
                assert!(!canonicals.contains(&*pinyin), "{phrase} is no exception");
                exceptions.push(phrase);
            } else {
                assert!(canonicals.contains(&*pinyin), "{phrase}: {pinyin}");
                readings += 1;
            }
            if !matches!(file.category, Category::StreetTypes | Category::Qualifiers) {
                continue;
            }
            let after_name = latin(&format!("中山{phrase}")).expect("has a form");
            let is_word = after_name == format!("zhōngshān {pinyin}");
            assert_eq!(is_word, !AFTER_NUMBERS.contains(&phrase), "{after_name}");
            if is_word {
                after_names += 1;
            } else {
                exceptions.push(phrase);
                let after_number = latin(&format!("中山三{phrase}")).expect("has a form");
                assert_eq!(after_number, format!("zhōngshān sān {pinyin}"));
            }
        }
    }
    exceptions.sort_unstable();
    assert_eq!(exceptions, ["弄", "段", "鄰"]);
    assert!(
        readings > 40 && after_names > 20,
        "{readings}, {after_names}"
    );
}

/// Text with phrases of the fixture, punctuation and any characters.
fn addresses() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        4 => prop::sample::select(vec![
            "St", "St.", "Dr", "J.R.", "C/", "/F", "&", "ул.", "Большая", "Straße", "Van",
            "12", "½", "²", "路", "号", "しんいち", "ถ.", "İ", "I\u{307}", "’", "ʹ", "·",
            "\u{AD}", "\u{200B}", "\u{301}", ".", ",",
        ]).prop_map(str::to_owned),
        2 => Just(" ".to_owned()),
        1 => any::<char>().prop_map(String::from),
    ];
    prop::collection::vec(piece, 0..14).prop_map(|pieces| pieces.concat())
}

proptest! {
    #[test]
    fn invariants(
        address in addresses(),
        languages in prop::sample::subsequence(
            vec!["en", "de-AT", "es", "ru", "sv", "ja", "zh-HK", "th", "xx"], 0..3),
        country in prop::option::of(prop::sample::select(vec!["RU", "CN", "??"])),
        limit in 0usize..40,
    ) {
        let options = Options { languages: &languages, country, limit };
        let expansions = EXPANDER.expand(&address, &options);
        let variants = expansions.variants();
        prop_assert!(variants.len() <= limit);
        prop_assert!(!expansions.is_truncated() || variants.len() == limit);
        prop_assert_eq!(variants.iter().collect::<HashSet<_>>().len(), variants.len());
        for variant in variants {
            prop_assert!(!variant.is_empty());
            prop_assert!(ComposingNormalizerBorrowed::new_nfc().is_normalized(variant));
            prop_assert_eq!(&variant.split_whitespace().collect::<Vec<_>>().join(" "), variant);
            let has_dotted_i = variant.contains("i\u{307}");
            prop_assert!(!has_dotted_i);
            prop_assert_eq!(&variant.to_lowercase(), variant);
        }
        let more = EXPANDER.expand(&address, &Options { limit: limit + 5, ..options });
        prop_assert!(more.variants().starts_with(variants));
        prop_assert!(expansions.is_truncated() || more == expansions);
    }
}

/// Four phrases of the Russian and Ukrainian dictionaries are transliterated
/// ones with a `ʹ`. What the Ukrainian table makes of their Cyrillic form is
/// that phrase, with and without the mark.
#[test]
fn the_soft_sign_matches_the_dictionaries() {
    let expander = Expander::new(common::lookups("dictionaries")).expect("has `all`");
    for (language, cyrillic, phrase) in [
        ("ru", "абонементних скринька", "abonementnykh skrynʹka"),
        ("uk", "абонементних скринька", "abonementnykh skrynʹka"),
        ("uk", "цокольний поверх", "tsokolʹnyy poverkh"),
        ("uk", "близько", "blyzʹko"),
    ] {
        let latin = addrs_translit::transliterate_both(cyrillic, Some("uk"), None);
        let latin = latin.expect("has a form").usual;
        assert_eq!(latin.text, phrase);
        let without_marks = latin.without_marks.expect("has a mark");
        let options = Options {
            languages: &[language],
            ..Options::default()
        };
        // Only the dictionary leads from the text without the mark to the
        // phrase with it.
        let expansions = expander.expand(&without_marks, &options);
        assert!(
            expansions
                .variants()
                .iter()
                .any(|variant| variant == phrase),
            "{language} {without_marks}: {:?}",
            expansions.variants()
        );
        let with_mark = expander.expand(phrase, &options);
        assert!(with_mark.variants().iter().any(|variant| variant == phrase));
    }
}
