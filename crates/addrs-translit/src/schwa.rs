//! Finds the vowels `a` that Devanagari text implies and nobody says.
//!
//! A consonant without a vowel sign has the vowel `a`, but Hindi, Marathi and
//! Nepali leave many of these out: `जयपुर` is read `jaypur`, not `jayapura`.
//! [`silence`] writes a virama where the vowel is silent (`जय्पुर्`), so the
//! table, which knows nothing of this, gives what people say. A virama is all
//! it ever adds.
//!
//! The rules, for each word:
//!
//! 1. A word in [`EXCEPTIONS`] is read as it says there.
//! 2. The word is split before each of [`ENDINGS`] that it ends in. Each part
//!    is then read as a word: `राम|नगर` is `rāmnagar`, not `rāmangar`.
//! 3. The `a` at the end is silent, except as [`Reading::keeps_last`] says.
//! 4. Then, from right to left, an `a` is silent between a vowel and a
//!    consonant before it, and a consonant and a vowel after it, except as
//!    [`Reading::keeps`] says. Right to left, because a vowel that is already
//!    silent keeps the one before it: `लखनऊ` is `lakhnaū`.
//!
//! The decision log has the counts behind them: "Silent vowels in Devanagari".

use std::borrow::Cow;

const VIRAMA: char = '\u{94D}';
const NUKTA: char = '\u{93C}';

/// Second parts of compounds. A word that ends in one is read as two words.
/// Each is in NFC. The longest that fits is taken.
#[rustfmt::skip]
const ENDINGS: &[&str] = &[
    // Places.
    "नगर", "नगरी", "पुरा", "पुरी", "गढ़", "गढ़ी", "गढी", "शहर", "पालिका",
    // Buildings.
    "महल", "भवन", "सदन",
    // Assemblies: `लोक|सभा`.
    "सभा",
    // Names and titles.
    "पति", "पती", "मति", "मती", "चरण",
    // English words, after which the vowel is dropped even in a cluster:
    // `अपार्ट|मेंट`, `गेस्ट|हाउस`.
    "मेंट", "मेन्ट", "मेण्ट", "हाउस", "हाऊस", "पोर्ट",
];

/// Whole words that the rules read wrongly, with a virama for each silent
/// vowel, in order. Only words whose usual Latin name is out of reach without
/// it: `Kerala`, `Varanasi`. A word with a case ending is not one of them.
const EXCEPTIONS: &[(&str, &str)] = &[
    ("इचलकरंजी", "इचल्करंजी"),
    ("इटहरी", "इटहरी"),
    ("उपमहानगरपालिका", "उपमहानगर्पालिका"),
    ("कर्नाटक", "कर्नाटक"),
    ("केरल", "केरल"),
    ("गुजरात", "गुजरात्"),
    ("चौधरी", "चौधरी"),
    ("तुलसीपुर", "तुल्सीपुर्"),
    ("दोलखा", "दोलखा"),
    ("नगरी", "नगरी"),
    ("नवलपरासी", "नवल्परासी"),
    ("परभणी", "पर्भणी"),
    ("पोखरा", "पोखरा"),
    ("बेंगलुरु", "बेंगलुरु"),
    ("भारतीय", "भारतीय"),
    ("भैरहवा", "भैरहवा"),
    ("मधुबनी", "मधुबनी"),
    ("महाबळेश्वर", "महाबळेश्वर्"),
    ("मेघालय", "मेघालय"),
    ("रौतहट", "रौतहट्"),
    ("वडोदरा", "वडोदरा"),
    ("वाराणसी", "वाराणसी"),
    ("सीतामढ़ी", "सीतामढ़ी"),
];

/// How a language reads the vowels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reading {
    /// Hindi and all others but Sanskrit, which reads every vowel.
    Common,
    /// Marathi, which drops the last vowel of `-ालय` too.
    Marathi,
    /// Nepali keeps more of them.
    Nepali,
}

/// A letter with everything on it.
#[derive(Debug, Clone, Copy)]
struct Unit {
    /// The consonant or vowel without its nukta, or any other character.
    letter: char,
    vowel: Vowel,
    /// Whether a sign that needs the vowel is on it, such as `ं`.
    is_held: bool,
    /// Where a virama would go, in bytes from the start of the word.
    virama_at: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Vowel {
    /// The `a` that a consonant implies.
    Implied,
    /// A vowel sign, or a letter that is a vowel.
    Written(char),
    /// None: a virama, or a character that is no letter.
    None,
}

impl Unit {
    fn has_vowel(&self) -> bool {
        self.vowel != Vowel::None
    }

    fn is_consonant(&self) -> bool {
        is_consonant(self.letter)
    }

    /// Whether it has an `a` that may be silent.
    fn may_be_silent(&self) -> bool {
        self.vowel == Vowel::Implied && !self.is_held
    }
}

/// `text`, which is in NFC, with a virama after each consonant whose `a` is
/// silent.
pub(crate) fn silence(text: &str, reading: Reading) -> Cow<'_, str> {
    let mut out = String::new();
    // Up to where `text` is in `out`.
    let mut done = 0;
    let mut units = Vec::new();
    let mut rest = 0;
    while let Some((start, word)) = next_word(text, rest) {
        rest = start + word.len();
        if let Ok(at) = EXCEPTIONS.binary_search_by(|(known, _)| known.cmp(&word))
            && let Some((_, read)) = EXCEPTIONS.get(at)
        {
            out.push_str(text.get(done..start).unwrap_or(""));
            out.push_str(read);
            done = rest;
            continue;
        }
        read_units(word, &mut units);
        silence_word(word, &mut units, reading);
        for unit in units.iter().filter(|unit| unit.vowel == Vowel::None) {
            // One that was there has its virama after `virama_at`.
            let at = start + unit.virama_at;
            let (Some(before), Some(after)) = (text.get(done..at), text.get(at..)) else {
                continue;
            };
            if unit.is_consonant() && !after.starts_with(VIRAMA) {
                out.push_str(before);
                out.push(VIRAMA);
                done = at;
            }
        }
    }
    if done == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(text.get(done..).unwrap_or(""));
    Cow::Owned(out)
}

/// The first word at or after `from`, and where it starts. A digit is not part
/// of a word: `मार्ग५` has the word `मार्ग`.
fn next_word(text: &str, from: usize) -> Option<(usize, &str)> {
    let rest = text.get(from..)?;
    let start = from + rest.find(is_in_word)?;
    let word = text.get(start..)?;
    let len = word.find(|c| !is_in_word(c)).unwrap_or(word.len());
    Some((start, word.get(..len)?))
}

/// A letter or a mark of the script, or a zero-width joiner.
fn is_in_word(c: char) -> bool {
    matches!(c, '\u{900}'..='\u{963}' | '\u{971}'..='\u{97F}' | '\u{200C}' | '\u{200D}')
}

fn is_consonant(c: char) -> bool {
    matches!(c, 'क'..='ह')
}

fn read_units(word: &str, units: &mut Vec<Unit>) {
    units.clear();
    for (at, c) in word.char_indices() {
        let end = at + c.len_utf8();
        match (c, units.last_mut()) {
            (NUKTA | '\u{200C}' | '\u{200D}', Some(last)) => {
                // `क़` is one letter, and a joiner says nothing about vowels.
                if last.may_be_silent() {
                    last.virama_at = end;
                }
            }
            (VIRAMA, Some(last)) if last.may_be_silent() => last.vowel = Vowel::None,
            ('\u{93E}'..='\u{94C}' | '\u{955}' | 'ॢ' | 'ॣ', Some(last)) if last.has_vowel() => {
                // Of two signs, which look like one, the first decides.
                if last.vowel == Vowel::Implied {
                    last.vowel = Vowel::Written(c);
                }
            }
            // `ं`, and any mark that is rare enough to leave its word alone.
            ('\u{900}'..='\u{903}' | '\u{93A}'..='\u{963}', Some(last))
                if !matches!(c, 'ऽ' | 'ॐ' | '\u{958}'..='\u{961}') =>
            {
                last.is_held = true;
            }
            _ => {
                let vowel = match c {
                    'क'..='ह' => Vowel::Implied,
                    'ऄ'..='औ' | 'ॠ' | 'ॡ' | 'ॲ' => Vowel::Written(c),
                    _ => Vowel::None,
                };
                units.push(Unit {
                    letter: c,
                    vowel,
                    is_held: false,
                    virama_at: end,
                });
            }
        }
    }
}

/// Takes the vowel of each unit of `word` whose `a` is silent.
fn silence_word(word: &str, units: &mut [Unit], reading: Reading) {
    let (mut word, mut units) = (word, units);
    while let Some(stem) = stem(word) {
        // An ending starts with a consonant, so with a unit.
        let in_stem = units.iter().take_while(|unit| unit.virama_at <= stem.len());
        let (before, ending) = units.split_at_mut(in_stem.count());
        silence_part(ending, reading);
        (word, units) = (stem, before);
    }
    silence_part(units, reading);
}

/// What is before the longest of [`ENDINGS`] that `word` ends in.
fn stem(word: &str) -> Option<&str> {
    let stems = ENDINGS.iter().filter_map(|end| word.strip_suffix(end));
    // `स्नगर` is not two words: the virama joins what is around it.
    let is_whole = |stem: &&str| {
        let last = stem.trim_end_matches(['\u{200C}', '\u{200D}']);
        !last.is_empty() && !last.ends_with(VIRAMA)
    };
    stems.filter(is_whole).min_by_key(|stem| stem.len())
}

fn silence_part(units: &mut [Unit], reading: Reading) {
    if !reading.keeps_last(units)
        && let Some(last) = units.last_mut()
    {
        last.vowel = Vowel::None;
    }
    for at in (1..units.len().saturating_sub(1)).rev() {
        if let Some([before, unit, after]) = units.get(at - 1..=at + 1)
            && unit.may_be_silent()
            && before.has_vowel()
            && after.is_consonant()
            && after.has_vowel()
            && !reading.keeps(unit, after)
            && let Some(unit) = units.get_mut(at)
        {
            unit.vowel = Vowel::None;
        }
    }
}

/// Whether `units` end in `-ालय`, as in `विद्यालय`.
fn is_alaya(units: &[Unit]) -> bool {
    let [.., before, l, y] = units else {
        return false;
    };
    before.vowel == Vowel::Written('ा')
        && (l.letter, y.letter) == ('ल', 'य')
        && l.may_be_silent()
        && y.may_be_silent()
}

impl Reading {
    /// Whether the last unit of a word, or of a part of one, keeps its vowel.
    ///
    /// The last `a` is silent, except
    ///
    /// - in a word of one letter, such as `व`
    /// - in `य` after `ि` or `ी`: `rāṣṭrīya`
    /// - in `-ालय`, but not in Marathi: `vidyālaya`, `himālaya`
    /// - after a virama, if the cluster ends in
    ///   - `य`, after any consonant: `rājya`, `ācārya`
    ///   - `र`, `ल` or `व`, after any consonant but `र` and `ल`: `kṣētra`,
    ///     `śukla`, `viśva`, but `garv` and `mall`
    ///   - `न`, `ण`, `म` or `ञ`, after any consonant but `र`, `ल` and a nasal:
    ///     `kr̥ṣṇa`, `ratna`, `padma`, `viśēṣajña`, but `dharm`, `film` and `janm`
    ///
    /// So it is silent after every other cluster: `mārg`, `pārk`, `vārḍ`, `vasant`.
    fn keeps_last(self, units: &[Unit]) -> bool {
        let [.., before, last] = units else {
            return true;
        };
        if !last.may_be_silent() {
            return true;
        }
        if last.letter == 'य' && matches!(before.vowel, Vowel::Written('ि' | 'ी' | 'इ' | 'ई'))
        {
            return true;
        }
        if self != Self::Marathi && is_alaya(units) {
            return true;
        }
        if before.has_vowel() || !before.is_consonant() {
            return false;
        }
        let after_liquid = matches!(before.letter, 'र' | 'ऱ' | 'ल' | 'ळ' | 'ऴ');
        let after_nasal = matches!(before.letter, 'ङ' | 'ञ' | 'ण' | 'न' | 'ऩ' | 'म');
        match last.letter {
            'य' => true,
            'र' | 'ल' | 'व' => !after_liquid,
            'न' | 'ण' | 'म' | 'ञ' => !after_liquid && !after_nasal,
            _ => false,
        }
    }

    /// Whether the `a` of `unit` is said although it is between two consonants
    /// with vowels around them.
    ///
    /// - before `य`: `upayōg`
    /// - after `व`, unless a stop of the throat or the lips follows: `amrāvatī`,
    ///   `jāvalī`, but `śivpur` and `dēvghar`
    /// - in Nepali also after `ह`, and before a consonant with `ि` or `ी`:
    ///   `śaharī`, `pōkharī`
    fn keeps(self, unit: &Unit, after: &Unit) -> bool {
        let before_stop = matches!(after.letter, 'क'..='घ' | 'प'..='भ');
        after.letter == 'य'
            || (unit.letter == 'व' && !before_stop)
            || (self == Self::Nepali
                && (unit.letter == 'ह' || matches!(after.vowel, Vowel::Written('ि' | 'ी'))))
    }
}

#[cfg(test)]
#[path = "schwa_tests.rs"]
mod tests;
