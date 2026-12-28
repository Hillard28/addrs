//! The national spellings of Ukrainian and Bulgarian, which `transliterate_both`
//! gives next to the usual ones. The rules and the examples are those of the
//! laws that the tables name.

use addrs_translit::{Latin, Table, tables, transliterate, transliterate_both};
use proptest::prelude::*;

fn both(language: &str, text: &str) -> Latin {
    let latin = transliterate_both(text, Some(language), None);
    latin.unwrap_or_else(|| panic!("no form: {text}"))
}

/// The national spelling, which is the usual one if there is no other.
fn national(language: &str, text: &str) -> String {
    let latin = both(language, text);
    let spelling = latin.other.unwrap_or(latin.usual);
    // Neither system has marks between letters.
    assert_eq!(spelling.without_marks, None, "{text}");
    spelling.text
}

#[track_caller]
fn assert_national(language: &str, names: &[(&str, &str)]) {
    for &(text, latin) in names {
        assert_eq!(national(language, text), latin, "{text}");
        assert_eq!(
            national(language, &text.to_uppercase()),
            latin.to_uppercase(),
            "{text}"
        );
        assert_eq!(
            national(language, &text.to_lowercase()),
            latin.to_lowercase(),
            "{text}"
        );
    }
}

fn table(name: &str) -> &'static Table {
    let table = tables().iter().find(|table| table.name() == name);
    table.expect("is there")
}

/// All examples of Resolution No. 55, as given to the UN (E/CONF.101/84),
/// except for `Рибчинський`, which has a typing error there.
#[test]
fn examples_of_the_ukrainian_resolution() {
    assert_national(
        "uk",
        &[
            ("Алушта Андрій", "Alushta Andrii"),
            ("Борщагівка Борисенко", "Borshchahivka Borysenko"),
            ("Вінниця Володимир", "Vinnytsia Volodymyr"),
            ("Гадяч Богдан Згурський", "Hadiach Bohdan Zghurskyi"),
            ("Ґалаґан Ґорґани", "Galagan Gorgany"),
            ("Донецьк Дмитро", "Donetsk Dmytro"),
            ("Рівне Олег Есмань", "Rivne Oleh Esman"),
            ("Єнакієве Гаєвич Короп'є", "Yenakiieve Haievych Koropie"),
            ("Житомир Жанна Жежелів", "Zhytomyr Zhanna Zhezheliv"),
            ("Закарпаття Казимирчук", "Zakarpattia Kazymyrchuk"),
            ("Медвин Михайленко", "Medvyn Mykhailenko"),
            ("Іванків Іващенко", "Ivankiv Ivashchenko"),
            ("Їжакевич Кадиївка Мар'їне", "Yizhakevych Kadyivka Marine"),
            ("Йосипівка Стрий Олексій", "Yosypivka Stryi Oleksii"),
            ("Київ Коваленко", "Kyiv Kovalenko"),
            ("Лебедин Леонід", "Lebedyn Leonid"),
            ("Миколаїв Маринич", "Mykolaiv Marynych"),
            ("Ніжин Наталія", "Nizhyn Nataliia"),
            ("Одеса Онищенко", "Odesa Onyshchenko"),
            ("Полтава Петро", "Poltava Petro"),
            ("Решетилівка Рибчинський", "Reshetylivka Rybchynskyi"),
            ("Суми Соломія", "Sumy Solomiia"),
            ("Тернопіль Троць", "Ternopil Trots"),
            ("Ужгород Уляна", "Uzhhorod Uliana"),
            ("Фастів Філіпчук", "Fastiv Filipchuk"),
            ("Харків Христина", "Kharkiv Khrystyna"),
            ("Біла Церква Стеценко", "Bila Tserkva Stetsenko"),
            ("Чернівці Шевченко", "Chernivtsi Shevchenko"),
            ("Шостка Кишеньки", "Shostka Kyshenky"),
            ("Щербухи Гоща Гаращенко", "Shcherbukhy Hoshcha Harashchenko"),
            ("Юрій Корюківка", "Yurii Koriukivka"),
            ("Яготин Ярошенко", "Yahotyn Yaroshenko"),
            (
                "Костянтин Знам'янка Феодосія",
                "Kostiantyn Znamianka Feodosiia",
            ),
            ("Згорани Розгон", "Zghorany Rozghon"),
        ],
    );
}

/// All examples of the BGN/PCGN agreement of 2013, and the letter groups and
/// the name of the state in articles 5 and 6 of the Transliteration Act.
#[test]
fn examples_of_the_bulgarian_system() {
    assert_national(
        "bg",
        &[
            ("Асеновград Бургас Враца", "Asenovgrad Burgas Vratsa"),
            ("Габрово Добрич Елхово", "Gabrovo Dobrich Elhovo"),
            ("Кърджали Златица Исперих", "Kardzhali Zlatitsa Isperih"),
            ("Айтос Казанлък Ловеч", "Aytos Kazanlak Lovech"),
            ("Монтана Никопол Омуртаг", "Montana Nikopol Omurtag"),
            ("Пловдив Разград София", "Plovdiv Razgrad Sofia"),
            ("Твърдица Угърчин Хасково", "Tvarditsa Ugarchin Haskovo"),
            ("Царево Чирпан Шумен", "Tsarevo Chirpan Shumen"),
            ("Търговище Гълъбово каньон", "Targovishte Galabovo kanyon"),
            ("Кюстендил Ямбол София-Град", "Kyustendil Yambol Sofia-Grad"),
            ("България", "Bulgaria"),
            ("джудже дзифт Синьо йод", "dzhudzhe dzift Sinyo yod"),
            ("Стара планина", "Stara planina"),
        ],
    );
}

#[test]
fn both_spellings_of_the_issue() {
    for (language, text, usual, other) in [
        ("bg", "Велико Търново", "Veliko Tŭrnovo", "Veliko Tarnovo"),
        ("bg", "София", "Sofiya", "Sofia"),
        ("bg", "Христо Ботев", "Khristo Botev", "Hristo Botev"),
        ("bg", "Синьо", "Sin’o", "Sinyo"),
        ("uk", "Київ", "Kyyiv", "Kyiv"),
        ("uk", "Запоріжжя", "Zaporizhzhya", "Zaporizhzhia"),
        ("uk", "вулиця", "vulytsya", "vulytsia"),
        ("uk", "район", "rayon", "raion"),
    ] {
        let latin = both(language, text);
        assert_eq!(latin.usual.text, usual);
        assert_eq!(
            transliterate(text, Some(language), None),
            Some(usual.into())
        );
        assert_eq!(latin.other.expect("has another").text, other);
    }
}

#[test]
fn where_a_ukrainian_word_starts() {
    for (text, expected) in [
        // A hyphen ends a word, a digit does not.
        ("Івано-Яворівськ", "Ivano-Yavorivsk"),
        ("Є Ї Й Ю Я", "YE YI Y YU YA"),
        ("(Ярослав)", "(Yaroslav)"),
        ("5-й", "5-y"),
        ("5й", "5i"),
        // Every apostrophe, but no quotation marks.
        (
            "Знам'янка Знам’янка Знамʼянка",
            "Znamianka Znamianka Znamianka",
        ),
        ("ЗНАМ'ЯНКА", "ZNAMIANKA"),
        ("Д'Артаньяна", "DArtaniana"),
        ("'Ювілейний' ’Яна’", "'Yuvileinyi' ’Yana’"),
        // The apostrophe of a Latin word is not a Ukrainian one.
        ("Кафе Men’s, Joe's", "Kafe Men’s, Joe's"),
    ] {
        let latin = both("uk", text);
        let other = latin.other.as_ref().unwrap_or(&latin.usual);
        assert_eq!(other.text, expected);
    }
}

#[test]
fn bulgarian_endings_and_old_letters() {
    for (text, expected) in [
        // Only at the end of a word.
        ("Мария Мариян Софийска", "Maria Mariyan Sofiyska"),
        ("линията", "liniyata"),
        ("България, Българията", "Bulgaria, Balgariyata"),
        // Before 1945.
        ("Клубъ Вѣра", "Klub Vyera"),
        ("вход Ъ", "vhod A"),
        ("пѫть", "paty"),
        // Two letters are never kept apart from one.
        ("Братска Шта", "Bratska Shta"),
        ("Петра І, ѝ", "Petra I, ì"),
    ] {
        assert_eq!(national("bg", text), expected, "{text}");
    }
}

#[test]
fn texts_without_another_spelling() {
    for (language, text) in [
        // The same in both systems.
        ("uk", "Полтава"),
        ("bg", "Пловдив"),
        // No national table.
        ("ru", "София, Запорожье"),
        ("sr", "Краља Петра"),
        ("el", "Αθήνα"),
        ("ja", "しんいち"),
        ("zh", "西安"),
        ("hi", "मार्ग"),
        // A letter that the language lacks: the generic table reads it all.
        ("uk", "Київ, этаж 2"),
        ("bg", "София, этаж 2"),
    ] {
        assert_eq!(both(language, text).other, None, "{text}");
    }
    assert_eq!(transliterate_both("Main St 5", Some("uk"), None), None);
    // The country and the region pick the table as they do for the usual one.
    for (language, country) in [(None, Some("UA")), (Some("en-UA"), None)] {
        let latin = transliterate_both("Київ", language, country).expect("has a form");
        assert_eq!(latin.other.expect("has another").text, "Kyiv");
    }
}

/// The other scripts of the text are written as usual, and lose only the marks
/// that transliteration adds.
#[test]
fn a_text_in_several_scripts() {
    let latin = both("uk", "Київ しんいち");
    let other = latin.other.expect("has another");
    assert_eq!(other.text, "Kyiv shin’ichi");
    assert_eq!(other.without_marks.as_deref(), Some("Kyiv shinichi"));
}

#[test]
fn the_licenses() {
    assert_eq!(table("cyrillic-uk-national").license(), "MIT OR Apache-2.0");
    // `ѣ` and the mute `ъ` are from CLDR.
    let license = "(MIT OR Apache-2.0) AND Unicode-3.0";
    assert_eq!(table("cyrillic-bg-national").license(), license);
}

proptest! {
    /// Both tables of a language read the same letters: a text has the national
    /// spelling whenever its own table reads it, and no letter is left over.
    #[test]
    fn both_tables_read_the_same(
        text in "[а-яёіїєґѣѫѝўА-ЯЁІЇЄҐѢѪЍЎ'’ʼ 5-]{1,12}",
        language in prop::sample::select(vec!["bg", "uk"]),
    ) {
        let usual = table(&format!("cyrillic-{language}"));
        let national = table(&format!("cyrillic-{language}-national"));
        let is_left = |latin: &str| latin.chars().any(|c| matches!(c, '\u{400}'..='\u{52F}'));
        prop_assert_eq!(
            is_left(&usual.transliterate(&text)),
            is_left(&national.transliterate(&text)),
            "{}", text
        );
    }

    /// What differs from the usual spelling is only what the two systems write
    /// differently.
    #[test]
    fn the_other_letters_are_the_same(
        uk in "[абвгґдежзиіклмнопрстуфхцчшщ ]{1,12}",
        bg in "[абвгдежзийклмнопрстуфцчшщю ]{1,12}",
    ) {
        for (language, text) in [("uk", uk), ("bg", bg)] {
            let usual = table(&format!("cyrillic-{language}")).transliterate(&text);
            let national = table(&format!("cyrillic-{language}-national")).transliterate(&text);
            let zgh = |text: &str| text.replace('·', "").replace("zgh", "zh");
            prop_assert_eq!(zgh(&usual), zgh(&national), "{}", text);
        }
    }
}
