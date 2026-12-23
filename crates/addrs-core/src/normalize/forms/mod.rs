//! The accent-free and plain-ASCII forms of a text.

mod ascii_table;
#[cfg(test)]
mod tests;

use std::ops::Range;

use icu_normalizer::properties::CanonicalCompositionBorrowed;
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup, Script};
use icu_properties::{CodePointMapData, CodePointMapDataBorrowed};
use icu_segmenter::GraphemeClusterSegmenter;

use super::{Normalized, Piece, StoredRange, is_ignored};

const DIAERESIS: char = '\u{308}';
const RING_ABOVE: char = '\u{30A}';
const GRAVE: char = '\u{300}';
const ACUTE: char = '\u{301}';
const MIDDLE_DOT: &str = "\u{B7}";

impl Normalized {
    /// `text` without its [invisible characters](is_ignored), and otherwise
    /// as it is: not composed, not folded, whitespace untouched.
    ///
    /// ```
    /// use addrs_core::Normalized;
    ///
    /// let visible = Normalized::visible("Große  Haupt\u{AD}straße");
    /// assert_eq!(visible.text(), "Große  Hauptstraße");
    /// ```
    pub fn visible(text: &str) -> Self {
        let mut out = Self::default();
        out.text.reserve(text.len());
        // Without a carriage return, every ASCII character is a grapheme
        // cluster of its own.
        if text.is_ascii() && !text.contains('\r') {
            if !text.is_empty() {
                out.push(
                    text,
                    StoredRange {
                        chars: 0..text.len(),
                        bytes: 0..text.len(),
                    },
                );
                out.pieces.iter_mut().for_each(|p| p.is_bytewise = true);
            }
            return out;
        }
        let (mut char, mut byte) = (0, 0);
        for end in GraphemeClusterSegmenter::new().segment_str(text) {
            let cluster = text.get(byte..end).unwrap_or("");
            let chars = char..char + cluster.chars().count();
            let bytes = byte..end;
            (char, byte) = (chars.end, end);
            // An invisible character is always a cluster of its own.
            if !cluster.is_empty() && !cluster.starts_with(is_ignored) {
                out.push(cluster, StoredRange { chars, bytes });
            }
        }
        out
    }

    /// The text without accents: `Müller` gives `Muller`, `Αθήνα` gives
    /// `Αθηνα`.
    ///
    /// - Latin and Greek letters lose every combining mark.
    /// - Cyrillic `ё` becomes `е`, and vowels lose the grave and the acute
    ///   that mark stress. Everything else stays: `й`, `ї`, `ў`, `ѓ` and `ќ`
    ///   are letters of their own.
    /// - Other scripts keep all their marks, which their words need.
    ///
    /// Letters that do not decompose stay too: `ø`, `ł`, `ı`. The case does
    /// not change.
    ///
    /// The result is in NFC, whether the text was or not, so composed and
    /// decomposed text give the same.
    ///
    /// ```
    /// use addrs_core::Normalized;
    ///
    /// let form = Normalized::visible("Plac Łódzki").accent_free();
    /// assert_eq!(form.text(), "Plac Łodzki");
    /// assert_eq!(form.stored_range(7..8).unwrap().chars, 6..7);
    /// ```
    pub fn accent_free(&self) -> Self {
        self.rewrite(|base, marks, out| {
            let keep: fn(char, char) -> bool = match script(base) {
                Script::Latin | Script::Greek => |_, _| false,
                Script::Cyrillic => |base, mark| !is_cyrillic_accent(base, mark),
                _ => return Written::Unchanged,
            };
            if marks.chars().all(|mark| keep(base, mark)) {
                return Written::Unchanged;
            }
            let mut left = String::from(base);
            left.extend(marks.chars().filter(|&mark| keep(base, mark)));
            out.push_str(&ComposingNormalizerBorrowed::new_nfc().normalize(&left));
            Written::Text
        })
    }

    /// The text in plain ASCII, as far as it is Latin: `Łódź` gives `Lodz`,
    /// `Straße` gives `Strasse`, `’` gives `'`, `№` gives `No`.
    ///
    /// Latin letters lose their combining marks. Then what a table of our
    /// own or the compatibility decomposition writes in ASCII is replaced.
    /// Everything else stays: other scripts with their marks and
    /// punctuation (`、`, `〇`), and Latin letters without a usual ASCII
    /// spelling that we know of. Most of those are from phonetic notation and
    /// old manuscripts, but some are in use, like the click letter `ǂ` in
    /// Namibian names. The case does not change, and a letter is spelled
    /// alike in both cases, so text can be lowercased before or after. The
    /// result is in NFC, as in [`accent_free`](Self::accent_free).
    ///
    /// A dot between two l is left out: Catalan `Paral·lel` gives
    /// `Parallel`.
    ///
    /// # Numbers
    ///
    /// A number written as one symbol does not run into the digits next to
    /// it: `12½` gives `12 1/2`, `12²` gives `12 2`, `3①` gives `3 1`. This
    /// looks only at the text it is called on. Called on the token `½`
    /// alone, it gives `1/2`: whoever puts tokens together again adds the
    /// space between two number tokens that touch.
    ///
    /// ```
    /// use addrs_core::Normalized;
    ///
    /// let form = Normalized::visible("Łódź, 12½").ascii();
    /// assert_eq!(form.text(), "Lodz, 12 1/2");
    /// ```
    pub fn ascii(&self) -> Self {
        self.ascii_with(None)
    }

    /// The text in plain ASCII as `language` writes it, or `None` where that
    /// is what [`ascii`](Self::ascii) gives.
    ///
    /// | Language | Written |
    /// | --- | --- |
    /// | `de`, `et`, `gsw` | `ä ö ü` as `ae oe ue` |
    /// | `da`, `nb`, `nn`, `no`, `sv` | `ø å` as `oe aa` |
    ///
    /// `language` is one of these codes, spelled as here: a region or other
    /// capitals (`de-AT`, `DE`) is not understood. All other characters are
    /// written as `ascii` writes them, so the result is complete by itself.
    ///
    /// `None` means "use `ascii` for this text": the language has no rule, or
    /// the text has none of its letters. It does not mean that the address
    /// has no language form. In the tokens of `König Straße`, only `König`
    /// has one, and the address is `Koenig Strasse`.
    ///
    /// Call this on the text itself, not on what
    /// [`accent_free`](Self::accent_free) or `ascii` returns: the letters it
    /// looks for are gone there.
    ///
    /// ```
    /// use addrs_core::Normalized;
    ///
    /// let text = Normalized::visible("Königstraße");
    /// assert_eq!(text.ascii_in("de").unwrap().text(), "Koenigstrasse");
    /// assert_eq!(text.ascii().text(), "Konigstrasse");
    /// assert_eq!(Normalized::visible("Malmö").ascii_in("sv"), None);
    /// ```
    pub fn ascii_in(&self, language: &str) -> Option<Self> {
        let rule = match language {
            "de" | "et" | "gsw" => german,
            "da" | "nb" | "nn" | "no" | "sv" => scandinavian,
            _ => return None,
        };
        let form = self.ascii_with(Some(rule));
        (form.text != self.ascii().text).then_some(form)
    }

    fn ascii_with(&self, rule: Option<LanguageRule>) -> Self {
        self.rewrite(|base, marks, out| {
            let is_latin = script(base) == Script::Latin;
            if let Some(written) = rule.and_then(|rule| rule(base, marks)) {
                out.push_str(written);
            } else if is_latin || marks.is_empty() {
                if !push_ascii(base, out) {
                    if !is_latin || marks.is_empty() {
                        return Written::Unchanged;
                    }
                    out.push(base);
                }
            } else {
                return Written::Unchanged;
            }
            let is_digit = category(base) == GeneralCategory::DecimalNumber;
            if out.contains(|c: char| c.is_ascii_digit()) && !is_digit {
                Written::NumberSymbol
            } else {
                Written::Ascii
            }
        })
    }

    /// Writes the text anew, one [unit](Self::next_unit) at a time. `write`
    /// gets the first character of a unit's canonical decomposition, the rest
    /// of it, and an empty string to write to. What it leaves unchanged is
    /// put in NFC.
    fn rewrite(&self, write: impl Fn(char, &str, &mut String) -> Written) -> Self {
        // ASCII has no accents, and is its own plain form.
        if self.text.is_ascii() {
            return self.clone();
        }
        let nfc = ComposingNormalizerBorrowed::new_nfc();
        let nfd = DecomposingNormalizerBorrowed::new_nfd();
        let mut out = Self::default();
        out.text.reserve(self.text.len());
        let mut written = String::new();
        // Whether what was written last is a number symbol, and where a
        // middle dot is that was written last.
        let (mut after_symbol, mut dot) = (false, None);
        let mut start = 0;
        while let Some(unit) = self.next_unit(start) {
            start = unit.end;
            let source = self.text.get(unit.clone()).unwrap_or("");
            let Some(stored) = self.stored_range(unit) else {
                continue;
            };
            let decomposed = nfd.normalize(source);
            let mut rest = decomposed.chars();
            let Some(base) = rest.next() else {
                continue;
            };
            written.clear();
            let how = write(base, rest.as_str(), &mut written);
            if how == Written::Unchanged {
                written.push_str(&nfc.normalize(source));
            }

            let is_symbol = how == Written::NumberSymbol;
            let numbers_touch = out.text.ends_with(char::is_numeric)
                && written.starts_with(char::is_numeric)
                && (after_symbol || is_symbol);
            if let Some(at) = dot.take()
                && how == Written::Ascii
                && written.starts_with(['l', 'L'])
            {
                out.drop_last(at);
            }
            if numbers_touch {
                // The space belongs to the symbol.
                if is_symbol {
                    written.insert(0, ' ');
                } else {
                    out.text.push(' ');
                }
            }
            if written == MIDDLE_DOT && out.text.ends_with(['l', 'L']) {
                dot = Some(out.text.len());
            }
            after_symbol = is_symbol;
            out.push(&written, stored);
        }
        out
    }

    /// The next stretch of the text from `start` that is composed on its
    /// own: a character with the marks after it, or with the characters it
    /// composes with.
    fn next_unit(&self, start: usize) -> Option<Range<usize>> {
        let rest = self.text.get(start..)?;
        let mut chars = rest.char_indices();
        chars.next()?;
        let len = chars
            .find(|&(at, c)| !continues_unit(rest.get(..at).unwrap_or(""), c))
            .map_or(rest.len(), |(at, _)| at);
        Some(start..start + len)
    }

    /// Appends `text`, which came from `stored`. A range that overlaps the
    /// one before is joined with it.
    fn push(&mut self, text: &str, stored: StoredRange) {
        match self.pieces.last_mut() {
            Some(last) if stored.bytes.start < last.stored.bytes.end => {
                last.stored.chars.end = last.stored.chars.end.max(stored.chars.end);
                last.stored.bytes.end = last.stored.bytes.end.max(stored.bytes.end);
            }
            _ => self.pieces.push(Piece {
                start: self.text.len(),
                stored,
                is_bytewise: false,
            }),
        }
        self.text.push_str(text);
    }

    /// Takes the text from `at` on away again. Its stored range goes to what
    /// is before it.
    fn drop_last(&mut self, at: usize) {
        self.text.truncate(at);
        if let Some(dropped) = self.pieces.pop_if(|piece| piece.start >= at)
            && let Some(last) = self.pieces.last_mut()
        {
            last.stored.chars.end = dropped.stored.chars.end;
            last.stored.bytes.end = dropped.stored.bytes.end;
        }
    }
}

/// What a form did with a unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Written {
    /// Nothing: the unit stays as it is.
    Unchanged,
    /// Wrote it without some of its marks.
    Text,
    /// Wrote it for the ASCII form, which joins what is around a middle dot.
    Ascii,
    /// The same for a character that is a whole number: `½`, `²`.
    NumberSymbol,
}

/// How a language writes the letter that decomposes into `base` and `marks`,
/// if it has a way of its own.
type LanguageRule = fn(base: char, marks: &str) -> Option<&'static str>;

fn german(base: char, marks: &str) -> Option<&'static str> {
    if !marks.contains(DIAERESIS) {
        return None;
    }
    Some(match base {
        'a' => "ae",
        'A' => "AE",
        'o' => "oe",
        'O' => "OE",
        'u' => "ue",
        'U' => "UE",
        _ => return None,
    })
}

fn scandinavian(base: char, marks: &str) -> Option<&'static str> {
    Some(match base {
        'ø' => "oe",
        'Ø' => "OE",
        'a' if marks.contains(RING_ABOVE) => "aa",
        'A' if marks.contains(RING_ABOVE) => "AA",
        _ => return None,
    })
}

/// Whether `mark` on the Cyrillic letter `base` can be left out in writing:
/// the diaeresis of `ё`, and the stress marks of vowels. On a consonant, the
/// acute makes another letter (`ѓ`, `ќ`).
fn is_cyrillic_accent(base: char, mark: char) -> bool {
    match mark {
        DIAERESIS => matches!(base, 'е' | 'Е'),
        GRAVE | ACUTE => "аеєиіоуыэюяѣәөүұАЕЄИІОУЫЭЮЯѢӘӨҮҰ".contains(base),
        _ => false,
    }
}

/// Appends the ASCII spelling of `c`, a character without marks. Appends
/// nothing and returns `false` if it has none.
fn push_ascii(c: char, out: &mut String) -> bool {
    if c.is_ascii() {
        out.push(c);
        return true;
    }
    if let Some(ascii) = ascii_table::ascii(c) {
        out.push_str(ascii);
        return true;
    }
    let from = out.len();
    let mut buffer = [0; 4];
    let nfkd = DecomposingNormalizerBorrowed::new_nfkd();
    for part in nfkd.normalize(c.encode_utf8(&mut buffer)).chars() {
        if part.is_ascii() {
            out.push(part);
        } else if let Some(ascii) = ascii_table::ascii(part) {
            out.push_str(ascii);
        } else if !(is_mark(part) && out.ends_with(|c: char| c.is_ascii_alphabetic())) {
            out.truncate(from);
            return false;
        }
    }
    true
}

/// Whether `c` belongs to the unit that `unit` is the start of.
fn continues_unit(unit: &str, c: char) -> bool {
    // Nothing before the Hangul letters composes with what is before it
    // without being a mark.
    if c < '\u{1100}' {
        return is_mark(c);
    }
    if is_mark(c) {
        return true;
    }
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    let nfd = DecomposingNormalizerBorrowed::new_nfd();
    let mut buffer = [0; 4];
    let first = nfd.normalize(c.encode_utf8(&mut buffer)).chars().next();
    let last = nfc.normalize(unit).chars().next_back();
    last.zip(first)
        .and_then(|(last, first)| CanonicalCompositionBorrowed::new().compose(last, first))
        .is_some()
}

fn is_mark(c: char) -> bool {
    GeneralCategoryGroup::Mark.contains(category(c))
}

fn category(c: char) -> GeneralCategory {
    const CATEGORIES: CodePointMapDataBorrowed<'static, GeneralCategory> =
        CodePointMapData::<GeneralCategory>::new();
    CATEGORIES.get(c)
}

fn script(c: char) -> Script {
    const SCRIPTS: CodePointMapDataBorrowed<'static, Script> = CodePointMapData::<Script>::new();
    SCRIPTS.get(c)
}
