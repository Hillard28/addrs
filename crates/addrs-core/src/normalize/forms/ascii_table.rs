// SPDX-License-Identifier: Unicode-3.0
//
// Copyright © 2020-2024 Unicode, Inc.
//
// The values of this table, except where a comment says otherwise, are those
// of the Latin-ASCII transform of the Unicode Common Locale Data Repository
// (CLDR), taken from ICU4X's compiled data under the Unicode License V3. The
// full text of the license is in NOTICE, at the root of the repository.

//! What the plain-ASCII form writes for the characters that neither
//! canonical nor compatibility decomposition turns into ASCII.

/// The ASCII spelling of `c`, or `None` if the table does not have it.
///
/// A letter with an accent is not here: the accent is removed first. Nor are
/// characters whose compatibility decomposition is enough, like `ª` and `№`.
#[rustfmt::skip]
pub(super) fn ascii(c: char) -> Option<&'static str> {
    Some(match c {
        // Letters.
        'Ⱥ' | 'ᴀ' => "A",
        'ᶏ' | 'ẚ' | 'ⱥ' => "a",
        'Ꜳ' => "AA",
        'ꜳ' => "aa",
        'Æ' | 'ᴁ' => "AE",
        'æ' => "ae",
        'Ꜵ' => "AO",
        'ꜵ' => "ao",
        'Ꜷ' => "AU",
        'ꜷ' => "au",
        'Ꜹ' | 'Ꜻ' => "AV",
        'ꜹ' | 'ꜻ' => "av",
        'Ꜽ' => "AY",
        'ꜽ' => "ay",
        'Ɓ' | 'Ƃ' | 'Ƀ' | 'ʙ' | 'ᴃ' => "B",
        'ƀ' | 'ƃ' | 'ɓ' | 'ᵬ' | 'ᶀ' => "b",
        'Ƈ' | 'Ȼ' | 'ᴄ' | 'Ꞓ' => "C",
        'ƈ' | 'ȼ' | 'ɕ' | 'ꞓ' => "c",
        'Ð' | 'Đ' | 'Ɖ' | 'Ɗ' | 'Ƌ' | 'ᴅ' | 'ᴆ' | 'Ꝺ' => "D",
        'ð' | 'đ' | 'ƌ' | 'ȡ' | 'ɖ' | 'ɗ' | 'ᵭ' | 'ᶁ' | 'ᶑ' | 'ꝱ' | 'ꝺ' => "d",
        'ȸ' => "db",
        'ʣ' | 'ʥ' => "dz",
        'Ɛ' | 'Ɇ' | 'ᴇ' => "E",
        'ɇ' | 'ɛ' | 'ᶒ' | 'ᶓ' | 'ⱸ' => "e",
        'Ƒ' | 'ꜰ' | 'Ꝼ' => "F",
        'ƒ' | 'ᵮ' | 'ᶂ' | 'ꝼ' => "f",
        'Ɠ' | 'Ǥ' | 'ɢ' | 'ʛ' | 'Ꞡ' => "G",
        'ǥ' | 'ɠ' | 'ɡ' | 'ᶃ' | 'ꞡ' => "g",
        'Ħ' | 'ʜ' | 'Ⱨ' | 'Ɦ' => "H",
        'ħ' | 'ɦ' | 'ɧ' | 'ⱨ' => "h",
        'ƕ' => "hv",
        'Ɩ' | 'Ɨ' | 'ɪ' | 'ᵻ' => "I",
        'ı' | 'ɨ' | 'ᶖ' => "i",
        'Ɉ' | 'ᴊ' => "J",
        'ȷ' | 'ɉ' | 'ɟ' | 'ʝ' => "j",
        'Ƙ' | 'ᴋ' | 'Ⱪ' | 'Ꝁ' | 'Ꝃ' | 'Ꝅ' | 'Ꞣ' => "K",
        'ƙ' | 'ᶄ' | 'ⱪ' | 'ꝁ' | 'ꝃ' | 'ꝅ' | 'ꞣ' => "k",
        'Ŀ' | 'Ł' | 'Ƚ' | 'ʟ' | 'ᴌ' | 'Ⱡ' | 'Ɫ' | 'Ꝇ' | 'Ꝉ' => "L",
        'ŀ' | 'ł' | 'ƚ' | 'ȴ' | 'ɫ' | 'ɬ' | 'ɭ' | 'ᶅ' | 'ⱡ' | 'ꝇ' | 'ꝉ' | 'ꝲ' => "l",
        'Ỻ' => "LL",
        'ỻ' => "ll",
        'ʪ' => "ls",
        'ʫ' => "lz",
        'ᴍ' | 'Ɱ' => "M",
        'ɱ' | 'ᵯ' | 'ᶆ' | 'ꝳ' => "m",
        'Ŋ' | 'Ɲ' | 'ɴ' | 'Ꞑ' | 'Ꞥ' => "N",
        'ŋ' | 'ƞ' | 'ȵ' | 'ɲ' | 'ɳ' | 'ᵰ' | 'ᶇ' | 'ꝴ' | 'ꞑ' | 'ꞥ' => "n",
        'Ø' | 'ᴏ' | 'Ꝋ' | 'Ꝍ' => "O",
        'ø' | 'ⱺ' | 'ꝋ' | 'ꝍ' => "o",
        'Œ' | 'ɶ' => "OE",
        'œ' => "oe",
        'Ƣ' => "OI",
        'ƣ' => "oi",
        'Ꝏ' => "OO",
        'ꝏ' => "oo",
        'Ƥ' | 'ᴘ' | 'Ᵽ' | 'Ꝑ' | 'Ꝓ' | 'Ꝕ' => "P",
        'ƥ' | 'ᵱ' | 'ᵽ' | 'ᶈ' | 'ꝑ' | 'ꝓ' | 'ꝕ' => "p",
        'Ꝗ' | 'Ꝙ' => "Q",
        'ĸ' | 'ʠ' | 'ꝗ' | 'ꝙ' => "q",
        'ȹ' => "qp",
        'Ɍ' | 'ʀ' | 'Ɽ' | 'ꝶ' | 'Ꞧ' => "R",
        'ɍ' | 'ɼ' | 'ɽ' | 'ɾ' | 'ᵲ' | 'ᵳ' | 'ᶉ' | 'ꝵ' | 'ꞧ' => "r",
        'Ȿ' | 'ꜱ' | 'Ꞩ' => "S",
        'ȿ' | 'ʂ' | 'ᵴ' | 'ᶊ' | 'ẜ' | 'ẝ' | 'ꞩ' => "s",
        'ẞ' => "SS",
        'ß' => "ss",
        'Ŧ' | 'Ƭ' | 'Ʈ' | 'Ⱦ' | 'ᴛ' | 'Ꞇ' => "T",
        'ŧ' | 'ƫ' | 'ƭ' | 'ȶ' | 'ʈ' | 'ᵵ' | 'ⱦ' | 'ꝷ' | 'ꞇ' => "t",
        'Þ' | 'Ꝥ' | 'Ꝧ' => "TH",
        'þ' | 'ᵺ' | 'ꝥ' | 'ꝧ' => "th",
        'ʦ' => "ts",
        'Ʉ' | 'ᴜ' | 'ᵾ' => "U",
        'ʉ' | 'ᶙ' => "u",
        'ᵫ' => "ue",
        'Ʋ' | 'ᴠ' | 'Ỽ' | 'Ꝟ' => "V",
        'ʋ' | 'ᶌ' | 'ỽ' | 'ⱱ' | 'ⱴ' | 'ꝟ' => "v",
        'Ꝡ' => "VY",
        'ꝡ' => "vy",
        'ᴡ' | 'Ⱳ' => "W",
        'ⱳ' => "w",
        'ᶍ' => "x",
        'Ƴ' | 'Ɏ' | 'ʏ' | 'Ỿ' => "Y",
        'ƴ' | 'ɏ' | 'ỿ' => "y",
        'Ƶ' | 'Ȥ' | 'ᴢ' | 'Ⱬ' | 'Ɀ' => "Z",
        'ƶ' | 'ȥ' | 'ɀ' | 'ʐ' | 'ʑ' | 'ᵶ' | 'ᶎ' | 'ⱬ' => "z",

        // Our own: letters of living languages that CLDR leaves as they are.
        // Azerbaijani writes ə as e when it has no ə (küçə, kuce).
        'Ǝ' | 'Ə' => "E",
        'Ɣ' => "G",
        'Ɔ' | 'Ɵ' => "O",
        'Ʊ' => "U",
        'Ʒ' => "Z",
        'ǝ' | 'ə' => "e",
        'ɣ' => "g",
        'ɔ' | 'ɵ' => "o",
        'ʊ' => "u",
        'ʒ' => "z",

        // Our own: the other half of case pairs of which CLDR has only one.
        // Kabiye writes ɩ; the rest are capitals.
        'ɩ' => "i",
        'Ɡ' => "G",
        'Ƕ' => "HV",
        'Ɪ' => "I",
        'Ʝ' => "J",
        'Ɬ' => "L",
        'Ƞ' => "N",
        'Ʀ' | '\u{A7E2}' => "R",
        'Ʂ' => "S",
        'Ᶎ' => "Z",

        // Quotation marks, apostrophes and hyphens. Our own: „ « » are " and
        // ‚ ‹ › are ', where CLDR has ,, << >> , < and >, and ´ is ', which CLDR
        // leaves as it is. What the match form of `normalize` writes as ' or -
        // must be here too, except the Hebrew geresh and maqaf.
        '\u{2BA}' | '“' | '”' | '„' | '\u{201F}' | '\u{2033}' | '«' | '»' => "\"",
        '\u{B4}' | '\u{2B9}' | '\u{2BB}' | '\u{2BC}' | '\u{2BD}' | '\u{2C8}' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' | '\u{2032}' | '\u{2039}' | '\u{203A}' => "'",
        '\u{2D7}' | '\u{2010}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2015}' | '\u{2212}' => "-",

        // Other punctuation and symbols.
        '¡' => "!",
        '¿' => "?",
        '\u{2D0}' => ":",
        '\u{F7}' | '\u{2044}' | '\u{2215}' => "/",
        '\u{2216}' => "\\",
        '\u{2223}' => "|",
        '\u{2016}' | '\u{2225}' => "||",
        '×' | '\u{204E}' => "*",
        '\u{2D6}' => "+",
        '±' => "+/-",
        '\u{2C2}' => "<",
        '\u{2C3}' => ">",
        '\u{226A}' => "<<",
        '\u{226B}' => ">>",
        '\u{2190}' => "<-",
        '\u{2192}' => "->",
        '\u{2194}' => "<->",
        '\u{2C4}' | '\u{2C6}' => "^",
        '\u{2CB}' => "`",
        '\u{2DC}' => "~",
        '\u{2985}' => "((",
        '\u{2986}' => "))",
        '\u{2045}' => "[",
        '\u{2046}' => "]",
        '©' => "(C)",
        '\u{2117}' => "(P)",
        '®' => "(R)",
        '\u{20A0}' => "CE",
        '\u{20A2}' => "Cr",
        '\u{20A3}' => "Fr.",
        '\u{20A4}' => "L.",
        '\u{2118}' => "P",
        '\u{33D7}' => "pH",
        '\u{20A7}' => "Pts",
        '\u{20B9}' => "Rs",
        '\u{211E}' => "Rx",
        '\u{20BA}' => "TL",

        _ => return None,
    })
}
