//! Finds where words start in Chinese text, which has no spaces: the pinyin of
//! `北京市朝阳区建国路` is `běijīng shì cháoyáng qū jiànguó lù`.
//!
//! The readings are in `tables/han.toml`. This only looks at the characters. A
//! stretch of Han is read from left to right. What comes before a [generic
//! word](GENERICS) is a name, and both are words:
//!
//! 1. If another generic word follows directly, the first one is part of the
//!    name: `中山路|街道`. Not so after a province, city, county or district with a
//!    name of two characters or more, because the next name can start with a
//!    generic word: `苏州|市|镇湖|街道`.
//! 2. A direction or a numeral between a name of two characters or more and a
//!    road is a word of its own: `庆春|东|路`, but `城东|路`.
//! 3. So are the ethnic groups in the name of an autonomous area or a township:
//!    `峨山|彝族|自治县`.
//! 4. A [unit](UNITS) after a number is a word, and so is a number that is
//!    written in characters: `三|段|十|號`.
//!
//! The decision log has the counts behind this: "Pinyin in words".

use std::collections::BTreeMap;
use std::sync::LazyLock;

use crate::runs::{RunText, is_han};

/// What a generic word is, as far as the rules differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Province, city, county or district.
    Upper,
    /// Town, township or village.
    Town,
    /// `自治区` and the like, after the names of ethnic groups.
    Autonomous,
    /// Can have a direction or a numeral before it.
    Road,
    /// `街道` and `社区`. They follow another generic word, as in `中山路|街道`, and
    /// never start a name.
    Office,
    Other,
    /// A word that is rarely added to a generic word, but often starts a name:
    /// `镇|花园|街`.
    Place,
}

/// Where a generic word counts as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Where {
    Anywhere,
    /// After a name of two characters or more: `陶公路` is `陶公|路`.
    AfterTwo,
    /// Also only at the end of the Han text or before a number: `三里屯`.
    AtEnd,
}

/// The generic words, Simplified and Traditional. `|` is a break inside one.
#[rustfmt::skip]
const GENERICS: &[(Kind, Where, &str)] = &[
    (Kind::Upper, Where::Anywhere, "省 市 县 縣 区 區 地区 地區"),
    (Kind::Town, Where::Anywhere, "乡 鄉 镇 鎮 村 民族|乡 民族|鄉"),
    (Kind::Autonomous, Where::Anywhere, "自治区 自治區 自治州 自治县 自治縣 自治旗"),
    (Kind::Road, Where::Anywhere, "路 街 巷 弄 大道 大街 胡同"),
    (Kind::Road, Where::AtEnd, "道"),
    (Kind::Other, Where::Anywhere, "盟 旗"),
    (Kind::Office, Where::Anywhere, "街道 街道|办事处 街道|辦事處 社区 社區"),
    (Kind::Other, Where::Anywhere,
        "高速 高速|公路 国道 國道 快速路 高架路 立交桥 立交橋 隧道"),
    (Kind::Other, Where::AfterTwo, "公路 环路 環路 支路 辅路 輔路 大路 大桥 大橋"),
    (Kind::Other, Where::AfterTwo, "矿区 礦區 片区 片區 特区 特區 新区 新區 园区 園區 高新区 高新區"),
    (Kind::Other, Where::AtEnd, "里 线 線"),
    // Two words, as in `dictionaries/zh`.
    (Kind::Other, Where::AtEnd, "省|道 县|道 縣|道 乡|道 鄉|道 村|道 大|院"),
    (Kind::Place, Where::Anywhere, "特别|行政区 特別|行政區 办事处 辦事處 嘎查 苏木 蘇木"),
    (Kind::Place, Where::Anywhere, "农场 農場 林场 林場 牧场 牧場"),
    (Kind::Place, Where::Anywhere,
        "开发区 開發區 经济|开发区 經濟|開發區 经济|技术|开发区 經濟|技術|開發區 \
         高新|技术|开发区 高新|技術|開發區 高新|技术|产业|开发区 高新|技術|產業|開發區 \
         管理区 管理區 工业园区 工業園區 工业园 工業園"),
    (Kind::Place, Where::AfterTwo, "工业区 工業區"),
    (Kind::Place, Where::Anywhere,
        "市场 市場 广场 廣場 大厦 大廈 大楼 大樓 小区 小區 新村 公园 公園 公寓 花园 花園"),
    (Kind::Place, Where::Anywhere, "邮政|信箱 郵政|信箱"),
];

/// Words for the unit of a number before them, in digits or in characters.
#[rustfmt::skip]
const UNITS: [&str; 22] = [
    "单元", "單元", "号", "號", "楼", "樓", "层", "層", "室", "栋", "棟", "幢", "座", "段", "鄰",
    "邻", "组", "組", "队", "隊", "期", "院",
];

/// More units after digits, but not after a number in characters, because names
/// have them: `五里`, `八一路`.
const UNITS_AFTER_DIGITS: [&str; 7] = ["巷", "弄", "路", "街", "里", "村", "道"];

/// Units that can come directly after `号`: `3号楼`, `5号院`.
const UNITS_AFTER_UNIT: [&str; 5] = ["楼", "樓", "院", "室", "座"];

/// Names that end like a generic word and are one word, whatever follows:
/// `中关村|软件园`, and `景德镇` also without `市`.
const FIXED_NAMES: [&str; 4] = ["中关村", "中關村", "景德镇", "景德鎮"];

/// The ethnic groups that have an autonomous area or a township. Those without
/// `族` count only before `自治区` and the like: `新疆|维吾尔|自治区`.
#[rustfmt::skip]
const ETHNIC_GROUPS: &[&str] = &[
    "蒙古族", "回族", "藏族", "维吾尔族", "維吾爾族", "苗族", "彝族", "壮族", "壯族", "布依族",
    "朝鲜族", "朝鮮族", "满族", "滿族", "侗族", "瑶族", "瑤族", "白族", "土家族", "哈尼族",
    "哈萨克族", "哈薩克族", "傣族", "黎族", "傈僳族", "佤族", "畲族", "畬族", "高山族", "拉祜族",
    "水族", "东乡族", "東鄉族", "纳西族", "納西族", "景颇族", "景頗族", "柯尔克孜族", "柯爾克孜族",
    "土族", "达斡尔族", "達斡爾族", "仫佬族", "羌族", "布朗族", "撒拉族", "毛南族", "仡佬族",
    "锡伯族", "錫伯族", "阿昌族", "普米族", "塔吉克族", "怒族", "乌孜别克族", "烏孜別克族",
    "俄罗斯族", "俄羅斯族", "鄂温克族", "鄂溫克族", "德昂族", "保安族", "裕固族", "京族",
    "塔塔尔族", "塔塔爾族", "独龙族", "獨龍族", "鄂伦春族", "鄂倫春族", "赫哲族", "门巴族",
    "門巴族", "珞巴族", "基诺族", "基諾族", "各族",
    "维吾尔", "維吾爾", "蒙古", "哈萨克", "哈薩克", "柯尔克孜", "柯爾克孜", "塔吉克", "锡伯",
    "錫伯",
];

#[rustfmt::skip]
fn is_numeral(c: char) -> bool {
    matches!(c, '〇' | '零' | '一' | '二' | '三' | '四' | '五' | '六' | '七' | '八' | '九' | '十' | '百')
}

fn is_direction(c: char) -> bool {
    matches!(c, '东' | '東' | '南' | '西' | '北' | '中')
}

/// Directions too, but only before a street: `朝阳门|外|大街`.
fn is_side(c: char) -> bool {
    matches!(c, '内' | '內' | '外' | '前' | '后' | '後')
}

struct Generic {
    chars: Vec<char>,
    /// Where its words start, apart from the first.
    breaks: Vec<usize>,
    kind: Kind,
    place: Where,
}

/// [`GENERICS`] by their first character, in order, and each list from the
/// shortest to the longest.
static BY_FIRST: LazyLock<Vec<(char, Vec<Generic>)>> = LazyLock::new(|| {
    let mut sorted: Vec<Generic> = GENERICS
        .iter()
        .flat_map(|&(kind, place, words)| {
            words.split_whitespace().map(move |word| {
                let (mut chars, mut breaks) = (Vec::new(), Vec::new());
                for part in word.split('|') {
                    if !chars.is_empty() {
                        breaks.push(chars.len());
                    }
                    chars.extend(part.chars());
                }
                Generic {
                    chars,
                    breaks,
                    kind,
                    place,
                }
            })
        })
        .collect();
    sorted.sort_by_key(|generic| generic.chars.len());
    let mut by_first: BTreeMap<char, Vec<Generic>> = BTreeMap::new();
    for generic in sorted {
        if let Some(&first) = generic.chars.first() {
            by_first.entry(first).or_default().push(generic);
        }
    }
    by_first.into_iter().collect()
});

/// Where words start in the Han of a run, as offsets into its text, in order.
/// The first character of each stretch of Han is one of them.
pub(crate) fn word_starts(run: &RunText<'_>) -> Vec<usize> {
    // As many as there can be: a character of Han has 3 bytes or more.
    let most = run.text.len() / 3;
    let mut starts = Vec::with_capacity(most);
    // One stretch of Han, and where each of its characters is.
    let mut chars = Vec::with_capacity(most);
    let mut offsets = Vec::with_capacity(most);
    let mut before = last_visible(run.before);
    let mut rest = run.text.char_indices().peekable();
    while let Some((at, c)) = rest.next() {
        if !is_han(c) {
            if !c.is_whitespace() {
                before = Some(c);
            }
            continue;
        }
        chars.push(c);
        offsets.push(at);
        if rest.peek().is_some_and(|&(_, next)| is_han(next)) {
            continue;
        }
        let is_after_number = before.is_some_and(|c| c.is_numeric() || c.is_ascii_alphanumeric());
        let words = Stretch::new(&chars, is_after_number).split();
        starts.extend(words.into_iter().filter_map(|word| offsets.get(word)));
        before = Some(c);
        chars.clear();
        offsets.clear();
    }
    starts
}

fn last_visible(text: &str) -> Option<char> {
    text.chars().rev().find(|c| !c.is_whitespace())
}

struct Stretch<'a> {
    chars: &'a [char],
    is_after_number: bool,
    starts: Vec<usize>,
}

impl<'a> Stretch<'a> {
    fn new(chars: &'a [char], is_after_number: bool) -> Self {
        Self {
            chars,
            is_after_number,
            starts: vec![0],
        }
    }

    /// Where the words start.
    fn split(mut self) -> Vec<usize> {
        // Where the name before `at` starts. Never after `at`: it only moves to
        // where `at` is, and `at` never goes back.
        let mut name = 0;
        let mut at = 0;
        if self.is_after_number {
            at = self.units_after_digits();
            name = at;
        }
        // Where the numerals directly before `at` start.
        let mut numeral = at;
        while let Some(&c) = self.chars.get(at) {
            // Only their first characters, because this is for every character.
            let fixed = match c {
                '中' | '景' => self.len_of(&FIXED_NAMES, at),
                _ => 0,
            };
            if fixed > 0 {
                at += fixed;
                self.start(at);
                numeral = at;
                continue;
            }
            if let Some(len) = self.unit(name, numeral, at) {
                self.start(numeral);
                self.start(at);
                at += len;
                at += self.unit_after_unit(at);
                self.start(at);
                (name, numeral) = (at, at);
                continue;
            }
            let Some(generic) = self.generic(name, at) else {
                at += 1;
                if !is_numeral(c) {
                    numeral = at;
                }
                continue;
            };
            let end = at + generic.chars.len();
            if self.is_part_of_name(name, at, generic) {
                at = end;
                numeral = at;
                continue;
            }
            if !(generic.chars == ['村'] && at - name == 1) {
                self.start(at);
            }
            self.split_name(name, at, generic);
            for inner in &generic.breaks {
                self.start(at + inner);
            }
            self.start(end);
            at = end;
            (name, numeral) = (at, at);
        }
        self.starts.sort_unstable();
        self.starts.dedup();
        self.starts
    }

    fn start(&mut self, at: usize) {
        if at < self.chars.len() {
            self.starts.push(at);
        }
    }

    fn get(&self, at: usize) -> Option<char> {
        self.chars.get(at).copied()
    }

    /// Whether the text ends at `at`, or a number is there.
    fn is_end(&self, at: usize) -> bool {
        self.get(at).is_none_or(is_numeral)
    }

    fn has(&self, at: usize, word: &str) -> bool {
        let rest = self.chars.get(at..).unwrap_or(&[]);
        let mut rest = rest.iter();
        word.chars().all(|c| rest.next() == Some(&c))
    }

    /// The length of the one of `units` that is at `at`, or 0.
    fn len_of(&self, units: &[&str], at: usize) -> usize {
        let unit = units.iter().find(|unit| self.has(at, unit));
        unit.map_or(0, |unit| unit.chars().count())
    }

    /// The end of the units that the text starts with, after digits.
    fn units_after_digits(&mut self) -> usize {
        let mut len = self.len_of(&UNITS, 0);
        if len > 0 {
            let next = self.unit_after_unit(len);
            self.start(len);
            len += next;
        } else {
            let other = self.len_of(&UNITS_AFTER_DIGITS, 0);
            // `5里店` is a name.
            if self.is_end(other) {
                len = other;
            }
        }
        self.start(len);
        len
    }

    fn unit_after_unit(&self, at: usize) -> usize {
        let is_after_number = at.checked_sub(1).and_then(|last| self.get(last));
        if is_after_number.is_some_and(|c| "号號".contains(c)) {
            self.len_of(&UNITS_AFTER_UNIT, at)
        } else {
            0
        }
    }

    /// The length of the unit at `at`, after a number in characters that starts
    /// at `numeral`. One character before the number is part of a name.
    fn unit(&self, name: usize, numeral: usize, at: usize) -> Option<usize> {
        if numeral == at || numeral == name + 1 {
            return None;
        }
        let len = self.len_of(&UNITS, at);
        // The town `七号镇`.
        let next = self.generic(at, at + len);
        let is_name = next.is_some_and(|next| matches!(next.kind, Kind::Town | Kind::Office));
        (len > 0 && !is_name).then_some(len)
    }

    /// The longest generic word at `at` that counts as one there.
    fn generic(&self, name: usize, at: usize) -> Option<&'static Generic> {
        let rest = self.chars.get(at..)?;
        let first = rest.first()?;
        let place = BY_FIRST.binary_search_by_key(first, |(first, _)| *first);
        let (_, same) = BY_FIRST.get(place.ok()?)?;
        let longest = same.iter().rev().find(|generic| {
            rest.starts_with(&generic.chars)
                    // `东大|街道`.
                    && !(generic.chars == ['大', '街'] && rest.get(2) == Some(&'道'))
                    && (generic.place != Where::AtEnd || self.is_end(at + generic.chars.len()))
        })?;
        let is_one = match longest.place {
            // With a break inside, it is more than one word also without a name.
            // No name starts with `街道`: it belongs to `新村` before it.
            // `大街` alone is one word, not a street `大`. A name can start with one
            // (`公园|路`), but not with `高新区`.
            _ if name == at => {
                let len = longest.chars.len();
                let is_area = matches!(longest.chars.last(), Some('区' | '區'));
                !longest.breaks.is_empty()
                    || longest.kind == Kind::Office
                    || (len > 1 && (is_area || self.is_end(at + len)))
            }
            Where::Anywhere => true,
            Where::AfterTwo | Where::AtEnd => {
                let is_numbered =
                    longest.chars == ['里'] && self.get(at - 1).is_some_and(is_numeral);
                at - name >= 2 && !is_numbered
            }
        };
        is_one.then_some(longest)
    }

    /// Whether the name goes on after a generic word.
    fn is_part_of_name(&self, name: usize, at: usize, generic: &Generic) -> bool {
        let end = at + generic.chars.len();
        let len = at - name;
        if len == 0 {
            return false;
        }
        if let Some(next) = self.generic(name, end)
            && next.kind != Kind::Place
        {
            let next_end = end + next.chars.len();
            let is_city = generic.kind == Kind::Town && next.chars == ['市'] && len >= 2;
            if next.chars == ['省'] || (is_city && end + 1 < self.chars.len()) {
                return false;
            }
            let is_upper = generic.kind == Kind::Upper && next.kind != Kind::Office;
            let starts_next = (is_upper && next_end < self.chars.len()) || self.has(at, "新村");
            return !(starts_next && len >= 2);
        }
        let Some(next) = self.get(end) else {
            return false;
        };
        match generic.chars.as_slice() {
            // `东乡族`.
            ['乡' | '鄉'] if next == '族' => true,
            // `珠市口`.
            ['市'] => len == 1,
            ['村'] => len == 1 && !self.is_end(end),
            ['路' | '街' | '巷'] => {
                let first = self.get(name).unwrap_or(next);
                len == 1 && !self.is_end(end) && !is_direction(first) && !is_side(first)
            }
            _ => false,
        }
    }

    /// Splits off the directions, the numeral or the ethnic groups that the name
    /// from `name` to `end` ends in. What is split off is never longer than it.
    fn split_name(&mut self, name: usize, end: usize, generic: &Generic) {
        let mut end = end;
        match generic.kind {
            Kind::Road => {
                // The road `北二路` of a village: `龍田|村|北|二|路`. At the start of
                // the text there is no village: `村北|二|路`.
                let before = name.checked_sub(1);
                let with_before = before.and_then(|before| self.chars.get(before..end));
                let is_of_village = matches!(
                    with_before,
                    Some(&['村', first, last]) if is_direction(first) && is_numeral(last)
                );
                // The shortest name that has something to split off.
                let least = if is_of_village { 2 } else { 3 };
                let is_street = matches!(generic.chars.as_slice(), ['街' | '巷'] | ['大', '街']);
                for _ in 0..2 {
                    let Some(last) = self.get(end.saturating_sub(1)) else {
                        break;
                    };
                    let is_word = if is_numeral(last) {
                        let before = self.get(end.saturating_sub(2));
                        !before.is_some_and(is_numeral)
                    } else {
                        is_direction(last) || (is_street && is_side(last))
                    };
                    if end - name < least || !is_word {
                        break;
                    }
                    end -= 1;
                    self.start(end);
                }
            }
            Kind::Town | Kind::Autonomous | Kind::Upper => {
                while let Some(len) = self.ethnic_group(name, end, generic.kind) {
                    end -= len;
                    self.start(end);
                }
            }
            _ => {}
        }
    }

    /// The length of the ethnic group that a name ends in.
    fn ethnic_group(&self, name: usize, end: usize, kind: Kind) -> Option<usize> {
        let text = self.chars.get(name..end)?;
        if kind != Kind::Autonomous && text.last() != Some(&'族') {
            return None;
        }
        let ends_in = |group: &&&str| {
            let len = group.chars().count();
            let start = text.len().checked_sub(len);
            start.is_some_and(|start| self.has(name + start, group))
                && (group.ends_with('族') || kind == Kind::Autonomous)
        };
        let groups = ETHNIC_GROUPS.iter().filter(ends_in);
        let len = groups.map(|group| group.chars().count()).max()?;
        // `内蒙古` is the name.
        let is_inner = |c: &char| "内內".contains(*c);
        let before = text.len().checked_sub(len + 1).and_then(|at| text.get(at));
        (!before.is_some_and(is_inner)).then_some(len)
    }
}

#[cfg(test)]
#[path = "pinyin_tests.rs"]
mod tests;
