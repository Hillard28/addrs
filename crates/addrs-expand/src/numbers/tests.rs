use addrs_core::{normalize_tokens, tokenize};
use proptest::prelude::*;

use super::{Numbers, RULES};
use crate::marks::ORDINAL;

fn numbers(language: &str) -> &'static Numbers {
    Numbers::of(language).expect("has rules")
}

/// `text` with its numbers in digits. A pair is `[1780|17 80]`, and the ending
/// of an ordinal has a `^` before it.
fn read(language: &str, text: &str) -> String {
    let tokens = tokenize(text);
    let found = numbers(language).find(text, &tokens, &normalize_tokens(text, &tokens));
    let mut out = String::new();
    let mut done = 0;
    let typed = |range: std::ops::Range<usize>| -> String {
        let tokens = tokens[range].iter();
        tokens.filter_map(|token| token.text(text)).collect()
    };
    for number in found {
        out.push_str(&typed(done..number.tokens.start));
        match number.digits.as_slice() {
            [digits] => out.push_str(digits),
            pair => out.push_str(&format!("[{}]", pair.join("|"))),
        }
        done = number.tokens.end;
    }
    out.push_str(&typed(done..tokens.len()));
    // Every second piece is an ending.
    let pieces = out.split(ORDINAL).enumerate();
    pieces
        .flat_map(|(at, piece)| [if at % 2 == 1 { "^" } else { "" }, piece])
        .collect()
}

#[track_caller]
fn assert_read(language: &str, cases: &[(&str, &str)]) {
    for (text, expected) in cases {
        assert_eq!(read(language, text), *expected, "{text}");
    }
}

#[test]
fn english() {
    assert_read(
        "en",
        &[
            ("Third St", "3^rd St"),
            ("TWENTY-THIRD St", "23^rd St"),
            ("Twenty Third St", "23^rd St"),
            ("Twentythird St", "23^rd St"),
            ("Eleventh, Twelfth and Thirteenth", "11^th, 12^th and 13^th"),
            ("One Hundred and First St", "101^st St"),
            ("One Hundred First St", "101^st St"),
            ("hundredth", "100^th"),
            ("five hundred ninety-three", "593"),
            ("five hundred and ninety-three", "593"),
            ("one thousand two hundred", "1200"),
            ("twelve hundred", "1200"),
            ("one thousand twenty hundred", "1020 100"),
            ("three hundred thousand and five", "300005"),
            ("foo and bar", "foo and bar"),
            ("ten and four", "10 and 4"),
            ("fourth and a", "4^th and a"),
            ("five and sixth", "5 and 6^th"),
            ("thirty west twenty-sixth street", "30 west 26^th street"),
            ("Highway Sixty Eight", "Highway 68"),
            ("zero", "0"),
            // Nothing but one hyphen or space divides the words of a number.
            ("Twenty, Third St", "20, 3^rd St"),
            ("Twenty - Third St", "20 - 3^rd St"),
            ("Twenty\nThird St", "20\n3^rd St"),
            // Only whole words.
            ("Tenth Tennessee Oneida", "10^th Tennessee Oneida"),
            ("twentythirds", "twentythirds"),
        ],
    );
}

#[test]
fn numbers_next_to_each_other() {
    assert_read(
        "en",
        &[
            ("seventeen eighty", "[1780|17 80]"),
            ("One Ten Mile Rd", "[110|1 10] Mile Rd"),
            ("One Twenty-Three Main St", "[123|1 23] Main St"),
            ("Ten-Ten Rd", "[1010|10 10] Rd"),
            ("One First Street", "1 1^st Street"),
            ("One Twenty-First St", "1 21^st St"),
            ("Three Six", "3 6"),
            ("Two Four Nine North", "2 4 9 North"),
            ("One Ten Thousand", "1 10000"),
            ("20 Third St", "20 3^rd St"),
            ("20 Ten Mile Rd", "20 10 Mile Rd"),
            ("Nineteen oh one W El Segundo", "1901 W El Segundo"),
            ("one oh nine", "109"),
            ("Columbus OH", "Columbus OH"),
            ("Twenty OH", "20 OH"),
            ("Twenty oh First", "20 oh 1^st"),
            ("ten oh hundred", "10 oh 100"),
        ],
    );
    assert_read("de", &[("neunzehn achtzig", "19 80")]);
}

#[test]
fn german() {
    assert_read(
        "de",
        &[
            ("Dritte Straße", "3 Straße"),
            ("Zum Ersten Sportplatz", "Zum 1 Sportplatz"),
            ("Siebente Gasse", "7 Gasse"),
            ("dreiundzwanzigste", "23"),
            ("drei und zwanzig", "23"),
            ("sechs-und-fünfzig", "56"),
            ("SECHSUNDFUENFZIG", "56"),
            ("Dreißig Dreissig DREISSIG", "30 30 30"),
            ("hunderteinundzwanzigtausend", "121000"),
            ("tausendundeins", "1001"),
            ("eine Million", "1000000"),
            // Articles are no numbers.
            ("Der Eine Weg", "Der Eine Weg"),
            ("Von-Einem-Straße", "Von-Einem-Straße"),
            ("Eins", "1"),
            ("Achter de Kark", "8 de Kark"),
            ("drei zwanzig", "3 20"),
            (
                "Siebenbürgen Schulzehnten Achtstraße",
                "Siebenbürgen Schulzehnten Achtstraße",
            ),
        ],
    );
}

#[test]
fn french() {
    assert_read(
        "fr",
        &[
            ("Rue du Quatre Septembre", "Rue du 4 Septembre"),
            ("Quatre vingt douze", "92"),
            ("quatre-vingt-dix-sept", "97"),
            ("quatre-vingts", "80"),
            ("quatre-vingt-un", "81"),
            ("trois cent quatre-vingt-dix", "390"),
            ("soixante et onze", "71"),
            ("soixante-quinze", "75"),
            ("soixante vingt", "60 20"),
            ("trente et un", "31"),
            ("vingt-et-un", "21"),
            ("dix sept", "17"),
            ("dix huitième", "18^e"),
            ("Vingt et unième Avenue", "21^e Avenue"),
            ("quatre-vingt-dixième", "90^e"),
            ("Cinquième Rue", "5^e Rue"),
            // Its ending depends on what follows: `1er mai`, `1re avenue`.
            ("Première Avenue", "1 Avenue"),
            ("Rue de la Paix et une autre", "Rue de la Paix et une autre"),
            ("Dix, sept", "10, 7"),
        ],
    );
}

#[test]
fn spanish() {
    assert_read(
        "es",
        &[
            ("Calle Ocho", "Calle 8"),
            ("Avenida Quinta", "Avenida 5"),
            ("Treinta y Tres", "33"),
            ("Treinta y un", "31"),
            ("veintiuno", "21"),
            ("Diez y Seis de Septiembre", "16 de Septiembre"),
            ("Cinco y Diez", "5 y 10"),
            ("Séptima SEPTIMA", "7 7"),
            ("Décima Primera", "11"),
            ("Decimotercera Avenida", "13 Avenida"),
            ("Vigésimo Quinto", "25"),
            // Not the other way round, and not with a cardinal.
            ("Primera Décima", "1 10"),
            ("Décima Uno", "10 1"),
            ("Un Lugar", "Un Lugar"),
            ("Calle Uno", "Calle 1"),
            ("Mil Novecientos Diez", "1910"),
        ],
    );
}

#[test]
fn portuguese() {
    assert_read(
        "pt",
        &[
            ("Rua Vinte e Cinco de Março", "Rua 25 de Março"),
            ("Trinta e Um de Março", "31 de Março"),
            ("Rua Um", "Rua 1"),
            ("Quatorze Catorze", "14 14"),
            ("Cento e Vinte e Três", "123"),
            ("Décima Segunda Travessa", "12 Travessa"),
            ("Sete e Meia", "7 e Meia"),
            ("Primeiro de Maio", "1 de Maio"),
        ],
    );
}

#[test]
fn italian() {
    assert_read(
        "it",
        &[
            ("Corso Novantotto", "Corso 98"),
            ("Via Quattro Novembre", "Via 4 Novembre"),
            ("Primo Maggio", "1 Maggio"),
            ("ventitré ventitreesimo", "23 23"),
            ("Decimo Terzo", "13"),
            ("Via dei Mille", "Via dei 1000"),
            ("Via di Un Santo", "Via di Un Santo"),
            ("Settembrini", "Settembrini"),
        ],
    );
}

#[test]
fn dutch() {
    assert_read(
        "nl",
        &[
            ("Zevende Straat", "7^e Straat"),
            ("Eerste Weteringsewal", "1^e Weteringsewal"),
            ("drieënzestig drie\u{EB}ntwintigste", "63 23^e"),
            ("eenentwintig", "21"),
            ("Veertigste", "40^e"),
            ("Elf Julistraat", "11 Julistraat"),
            ("Een Weg", "Een Weg"),
            ("Achterom", "Achterom"),
        ],
    );
}

#[test]
fn endings_of_ordinals_in_digits() {
    let has = |language: &str, text: &str| {
        let ending = numbers(language).ending(text);
        ending.is_some_and(|ending| ending.end == text.len())
    };
    for text in [
        "1st", "2ND", "3rd", "4th", "11th", "12th", "13th", "21st", "113th", "100th",
    ] {
        assert!(has("en", text), "{text}");
    }
    for text in [
        "4st", "11st", "12nd", "3th", "21th", "12bis", "1", "st", "12a", "1st2", "3te",
    ] {
        assert!(!has("en", text), "{text}");
    }
    for text in ["3te", "1ster", "20STEN"] {
        assert!(has("de", text), "{text}");
    }
    assert!(!has("de", "1st"));
    for text in ["1er", "1RE", "1ère", "21ème", "3ième", "2nd", "2eme"] {
        assert!(has("fr", text), "{text}");
    }
    for text in [
        "1era", "3ero", "2da", "2DO", "4ta", "7ma", "8va", "11va", "11ava", "9no", "3º", "3ª",
    ] {
        assert!(has("es", text), "{text}");
    }
    for language in ["es", "pt", "it"] {
        assert!(has(language, "3º") && has(language, "12ª"), "{language}");
        // These depend on what is around them, or are none.
        for text in ["3o", "3a", "3e", "3r", "3bis"] {
            assert!(!has(language, text), "{language}: {text}");
        }
        assert_eq!(numbers(language).ending("3ºB"), Some(1..3));
    }
    for (language, text) in [
        ("es", "2ra"),
        ("es", "3da"),
        ("fr", "11er"),
        ("fr", "12bis"),
        ("fr", "12ter"),
        ("fr", "12e"),
        ("nl", "12e"),
    ] {
        assert!(!has(language, text), "{language}: {text}");
    }
}

/// What the ordinals in digits of `text` are that depend on what is around them, with
/// `Nord` and `Sur` as directions.
fn ordinals_here(language: &str, text: &str) -> Vec<String> {
    let tokens = tokenize(text);
    let normalized = normalize_tokens(text, &tokens);
    let is_direction = |at: usize| matches!(normalized.get(at), Some("nord" | "sur"));
    let found = numbers(language).ordinals_here(text, &tokens, &normalized, is_direction);
    let digits = found
        .into_iter()
        .map(|(start, ending)| text[start..start + ending.end].to_owned());
    digits.collect()
}

#[test]
fn endings_that_depend_on_what_is_around_them() {
    for (language, text, expected) in [
        // `before_any_word`, `start` and `number`.
        ("nl", "1e Middellandstraat 5", &["1e"][..]),
        ("nl", "Café Jan, 1e Middellandstraat 5", &["1e"]),
        ("nl", "Café Jan (1e Middellandstraat 5)", &["1e"]),
        ("nl", "Café Jan\n1e Middellandstraat 5", &["1e"]),
        ("nl", "87 1e Middellandstraat", &["1e"]),
        ("nl", "13a 1e Deltaweg", &["1e"]),
        ("nl", "  2de Kade", &["2de"]),
        ("nl", "Dorpsstraat 12e Utrecht", &[]),
        ("nl", "Dorpsstraat 12e", &[]),
        ("nl", "12e, Utrecht", &[]),
        ("nl", "123e Straat", &["123e"]),
        ("nl", "Dorpsstraat 5, 1012DE Amsterdam", &[]),
        ("fr", "1234e étage", &[]),
        ("es", "Calle Mayor 1234A planta", &[]),
        ("nl", "12e 3511 AB", &[]),
        ("nl", "5-12e Kade", &[]),
        // `before_words`, and a word that only starts like one.
        ("nl", "Rivium 2e straat 46", &["2e"]),
        ("nl", "Dorpsstraat 12 3e verd.", &["3e"]),
        ("nl", "Dorpsstraat 12e straatje", &[]),
        // `no_number`.
        ("nl", "Dorpsstraat 12e etage 3", &[]),
        ("nl", "Dorpsstraat 12e et. 3", &[]),
        ("nl", "Dorpsstraat 12, 3e etage", &["3e"]),
        ("fr", "12E étage 3", &[]),
        ("fr", "2 Rue X 3e étage", &["3e"]),
        ("fr", "29 Rue du 3e Zouaves", &["3e"]),
        // `nothing`.
        ("fr", "12e Rue Nord", &["12e"]),
        ("fr", "12e Rue", &["12e"]),
        ("fr", "12e Rue, Québec", &["12e"]),
        ("fr", "12e Av. Nord (Québec)", &["12e"]),
        ("fr", "12E rue de Paris", &[]),
        ("fr", "12e Rue Québec", &[]),
        ("fr", "123 12e Avenue de Paris", &["12e"]),
        ("fr", "123, 12E rue de Paris", &[]),
        ("fr", "49b-49e route de Bergues", &[]),
        ("fr", "123\n12E rue de Paris", &[]),
        // By gender.
        ("es", "5a. Avenida 12", &["5a"]),
        ("es", "Av 1 1o de Mayo", &["1o"]),
        ("es", "Calle Mayor 12 3o piso", &["3o"]),
        ("es", "Calle Mayor 12A piso 3", &[]),
        ("es", "Calle Mayor 12A planta 3", &[]),
        ("es", "2a. Cda. de Juárez 80", &["2a"]),
        ("es", "Av. Sol 2o nivel", &["2o"]),
        ("es", "Avenida 6A Calle 22", &[]),
        ("es", "Calle 46 607A Calle 103", &[]),
        ("es", "Calle 46 607A calle", &["607A"]),
        ("es", "6-44 4a calle", &["4a"]),
        ("es", "9a Sur Oriente", &["9a"]),
        ("es", "Carrera 21 20A Sur-64", &[]),
        ("es", "Calle 7A Sur", &[]),
        ("pt", "2a Travessa do Sol", &["2a"]),
        ("pt", "Rua X 12A andar 3", &[]),
        ("pt", "Rua X 12 3o andar", &["3o"]),
        ("pt", "23A Rua Casal da Serra", &[]),
        ("it", "12a Via Roma", &[]),
    ] {
        assert_eq!(
            ordinals_here(language, text),
            expected,
            "{language}: {text}"
        );
    }
}

/// W5.
#[test]
fn every_word_has_one_meaning() {
    for rules in RULES {
        assert_eq!(numbers(rules.language).repeated(), Vec::<String>::new());
    }
}

const ENGLISH: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const ENGLISH_TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

/// A number below 10,000 in words, for the reader to read back.
fn in_english(number: usize) -> String {
    let below_100 = |n: usize| match (n / 10, n % 10) {
        (0 | 1, _) => ENGLISH[n].to_owned(),
        (tens, 0) => ENGLISH_TENS[tens].to_owned(),
        (tens, ones) => format!("{}-{}", ENGLISH_TENS[tens], ENGLISH[ones]),
    };
    let mut parts = Vec::new();
    if number >= 1000 {
        parts.push(format!("{} thousand", ENGLISH[number / 1000]));
    }
    if number / 100 % 10 > 0 {
        parts.push(format!("{} hundred", ENGLISH[number / 100 % 10]));
    }
    if !number.is_multiple_of(100) || number == 0 {
        parts.push(below_100(number % 100));
    }
    parts.join(" ")
}

fn as_english_ordinal(words: &str) -> String {
    let start = words.rfind([' ', '-']).map_or(0, |at| at + 1);
    let (before, last) = words.split_at(start);
    let last = match last {
        "one" => "first".to_owned(),
        "two" => "second".to_owned(),
        "three" => "third".to_owned(),
        "five" => "fifth".to_owned(),
        "eight" => "eighth".to_owned(),
        "nine" => "ninth".to_owned(),
        "twelve" => "twelfth".to_owned(),
        last => match last.strip_suffix('y') {
            Some(tens) => format!("{tens}ieth"),
            None => format!("{last}th"),
        },
    };
    format!("{before}{last}")
}

const GERMAN: [&str; 20] = [
    "null",
    "ein",
    "zwei",
    "drei",
    "vier",
    "fünf",
    "sechs",
    "sieben",
    "acht",
    "neun",
    "zehn",
    "elf",
    "zwölf",
    "dreizehn",
    "vierzehn",
    "fünfzehn",
    "sechzehn",
    "siebzehn",
    "achtzehn",
    "neunzehn",
];
const GERMAN_TENS: [&str; 10] = [
    "", "", "zwanzig", "dreißig", "vierzig", "fünfzig", "sechzig", "siebzig", "achtzig", "neunzig",
];

/// The same in German, without the `s` of `eins`.
fn in_german(number: usize) -> String {
    let below_100 = |n: usize| match (n / 10, n % 10) {
        (0 | 1, _) => GERMAN[n].to_owned(),
        (tens, 0) => GERMAN_TENS[tens].to_owned(),
        (tens, ones) => format!("{}und{}", GERMAN[ones], GERMAN_TENS[tens]),
    };
    let mut out = String::new();
    if number >= 1000 {
        out.push_str(&format!("{}tausend", GERMAN[number / 1000]));
    }
    if number / 100 % 10 > 0 {
        out.push_str(&format!("{}hundert", GERMAN[number / 100 % 10]));
    }
    if !number.is_multiple_of(100) || number == 0 {
        out.push_str(&below_100(number % 100));
    }
    out
}

fn as_german_ordinal(number: usize, words: &str) -> String {
    let (last, ending) = match number % 100 {
        1 => ("ein", "erste"),
        3 => ("drei", "dritte"),
        7 => ("sieben", "siebte"),
        8 => ("acht", "achte"),
        0 if number > 0 => ("", "ste"),
        20.. => ("", "ste"),
        _ => ("", "te"),
    };
    let stem = words.strip_suffix(last).expect("ends with it");
    format!("{stem}{ending}")
}

#[test]
fn every_number_below_ten_thousand_is_read_back() {
    for number in 0..10_000 {
        let words = in_english(number);
        assert_eq!(read("en", &words), number.to_string(), "{words}");
        let ordinal = as_english_ordinal(&words);
        let ending = match (number % 10, number % 100) {
            (1, tens) if tens != 11 => "st",
            (2, tens) if tens != 12 => "nd",
            (3, tens) if tens != 13 => "rd",
            _ => "th",
        };
        if number > 0 {
            assert_eq!(
                read("en", &ordinal),
                format!("{number}^{ending}"),
                "{ordinal}"
            );
            let digits = format!("{number}{ending}");
            assert!(numbers("en").ending(&digits).is_some(), "{digits}");
        }

        let words = in_german(number);
        let cardinal = match number % 100 {
            1 => format!("{words}s"),
            _ => words.clone(),
        };
        assert_eq!(read("de", &cardinal), number.to_string(), "{cardinal}");
        let ordinal = as_german_ordinal(number, &words);
        assert_eq!(read("de", &ordinal), number.to_string(), "{ordinal}");
    }
}

/// A number below 1,000 in words.
fn in_words(language: &str, number: usize) -> String {
    let words = |text: &'static str| text.split(' ').collect::<Vec<_>>();
    let (small, tens, hundreds) = match language {
        "fr" => (
            "zéro un deux trois quatre cinq six sept huit neuf dix onze douze treize quatorze \
             quinze seize dix-sept dix-huit dix-neuf",
            "- - vingt trente quarante cinquante soixante soixante quatre-vingt quatre-vingt",
            "",
        ),
        "es" => (
            "cero uno dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce \
             quince dieciséis diecisiete dieciocho diecinueve veinte veintiuno veintidós \
             veintitrés veinticuatro veinticinco veintiséis veintisiete veintiocho veintinueve",
            "- - veinte treinta cuarenta cincuenta sesenta setenta ochenta noventa",
            "- ciento doscientos trescientos cuatrocientos quinientos seiscientos setecientos \
             ochocientos novecientos",
        ),
        "pt" => (
            "zero um dois três quatro cinco seis sete oito nove dez onze doze treze quatorze \
             quinze dezesseis dezessete dezoito dezenove",
            "- - vinte trinta quarenta cinquenta sessenta setenta oitenta noventa",
            "- cento duzentos trezentos quatrocentos quinhentos seiscentos setecentos \
             oitocentos novecentos",
        ),
        "it" => (
            "zero uno due tre quattro cinque sei sette otto nove dieci undici dodici tredici \
             quattordici quindici sedici diciassette diciotto diciannove",
            "- - venti trenta quaranta cinquanta sessanta settanta ottanta novanta",
            "",
        ),
        _ => (
            "nul een twee drie vier vijf zes zeven acht negen tien elf twaalf dertien veertien \
             vijftien zestien zeventien achttien negentien",
            "- - twintig dertig veertig vijftig zestig zeventig tachtig negentig",
            "",
        ),
    };
    let (small, tens, hundreds) = (words(small), words(tens), words(hundreds));
    let (ten, one) = (number / 10 % 10, number % 10);
    let below_100 = match number % 100 {
        n if n < small.len() => small[n].to_owned(),
        _ => match language {
            "fr" => {
                let one = if matches!(ten, 7 | 9) { one + 10 } else { one };
                match (ten, one) {
                    (8, 0) => "quatre-vingts".to_owned(),
                    (_, 0) => tens[ten].to_owned(),
                    (2..=7, 1 | 11) => format!("{} et {}", tens[ten], small[one]),
                    _ => format!("{}-{}", tens[ten], small[one]),
                }
            }
            _ if one == 0 => tens[ten].to_owned(),
            "es" => format!("{} y {}", tens[ten], small[one]),
            "pt" => format!("{} e {}", tens[ten], small[one]),
            // `ventuno`, `ventotto`.
            "it" if matches!(one, 1 | 8) => {
                format!("{}{}", &tens[ten][..tens[ten].len() - 1], small[one])
            }
            "it" => format!("{}{}", tens[ten], small[one]),
            _ => {
                let and = if matches!(one, 2 | 3) { "ën" } else { "en" };
                format!("{}{and}{}", small[one], tens[ten])
            }
        },
    };
    let hundred = number / 100;
    let of_hundred = |word: &str, space: &str| match hundred {
        1 => word.to_owned(),
        _ => format!("{}{space}{word}", small[hundred]),
    };
    let above = match language {
        _ if hundred == 0 => return below_100,
        "fr" => of_hundred("cent", " "),
        "it" => of_hundred("cento", ""),
        "nl" => of_hundred("honderd", ""),
        _ => hundreds[hundred].to_owned(),
    };
    match language {
        _ if number.is_multiple_of(100) => above,
        "pt" => format!("{above} e {below_100}"),
        "it" | "nl" => format!("{above}{below_100}"),
        _ => format!("{above} {below_100}"),
    }
}

#[test]
fn every_number_below_a_thousand_is_read_back() {
    for language in ["fr", "es", "pt", "it", "nl"] {
        for number in 0..1000 {
            let words = in_words(language, number);
            // An article by itself, and at the end of a number (`cent un`).
            let is_article = matches!(language, "fr" | "nl") && number % 100 == 1;
            if !is_article {
                assert_eq!(read(language, &words), number.to_string(), "{words}");
            }
        }
    }
}

const LANGUAGES: [&str; 7] = ["de", "en", "es", "fr", "it", "nl", "pt"];

proptest! {
    /// Any sequence of number words, which reach every state of the reader.
    #[test]
    fn any_words_are_read(
        language in prop::sample::select(LANGUAGES.to_vec()),
        words in prop::collection::vec((any::<prop::sample::Index>(), "[ -]|"), 1..12),
    ) {
        let mut all: Vec<String> = numbers(language).words.keys().cloned().collect();
        let phrases = numbers(language).phrases.iter();
        all.extend(phrases.flat_map(|(first, phrases)| {
            phrases.iter().map(move |(others, _)| format!("{first} {}", others.join(" ")))
        }));
        all.sort();
        let text: String = words
            .iter()
            .flat_map(|(index, between)| [index.get(&all).as_str(), between])
            .collect();
        prop_assert_eq!(read(language, &text), read(language, &text.to_uppercase()).to_lowercase());
    }

    #[test]
    fn any_text_is_read(text in ".{0,40}") {
        for language in LANGUAGES {
            read(language, &text);
            numbers(language).ending(&text);
        }
    }

    /// Texts of what the conditions of endings look at. Those found are in order, and
    /// their endings inside their tokens.
    #[test]
    fn any_ordinals_are_found(
        language in prop::sample::select(LANGUAGES.to_vec()),
        text in "(12e|3a|1o|2de|5|3º|°|rue|av|nord|etage|sur|[ .,;()\n-]|É){0,14}",
    ) {
        let tokens = tokenize(&text);
        let normalized = normalize_tokens(&text, &tokens);
        let found = numbers(language).ordinals_here(&text, &tokens, &normalized, |_| true);
        prop_assert!(found.is_sorted_by_key(|(start, _)| *start));
        for (start, ending) in found {
            prop_assert!(text[start..].get(ending).is_some());
        }
    }
}
