//! Writes Hangul in Latin letters by the Revised Romanization of Korean, the
//! official system on Korean street signs.
//!
//! A syllable is one character, and Unicode's formula takes it apart into a
//! first consonant, a vowel and a last consonant ([`Syllable`]). [`read`] writes
//! the syllables of a word, with the sounds that change between two of them:
//! `종로` is `jongno`, and `신림` is `sillim`.
//!
//! The rest is about units, such as `-gu`, `-ro` and `-dong`. They have a hyphen
//! before them, and no sound changes across it: `테헤란로` is `teheran-ro`, not
//! `teherallo`. For each word:
//!
//! 1. It has no unit if it is an ordinary word that only ends like one, such as
//!    `관리` or `입구` ([`is_ordinary`]).
//! 2. [`stem_len`] finds the unit at its end. That depends on what follows. Before
//!    the number of a side street, a road is still a unit (`dunnae-ro 15-gil`),
//!    but a village is part of the name (`seojungni 4-gil`). In `종로3가` the road
//!    is part of the name too (`jongno 3-ga`).
//! 3. A unit that follows a number has a hyphen (`101-dong`), also if there is a
//!    space in the text (`101 동`). Any other word is joined to the number
//!    (`147beon-gil`).
//!
//! Loanwords have the spelling of their own language, with a space next to them:
//! `월드컵북로` is `world cup buk-ro` ([`loanwords`](crate::loanwords)). The text before
//! one has no unit, and the text after it is read as a word of its own.
//!
//! The decision log has the counts behind this: "Hangul: Revised Romanization" and
//! "Korean loanwords".

use crate::loanwords::{Part, split};
use crate::runs::RunText;
use crate::table::{has_space_after, has_space_before};

/// The first consonants, in Unicode's order.
const FIRST: [&str; 19] = [
    "g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p",
    "h",
];

const VOWELS: [&str; 21] = [
    "a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo", "we",
    "wi", "yu", "eu", "ui", "i",
];

/// The last consonants: how each one sounds before a consonant or at the end,
/// and before a vowel, where all or a part of it moves to the next syllable.
#[rustfmt::skip]
const LAST: [Last; 28] = [
    Last::new("", "", ""),      // none
    Last::new("k", "", "g"),    // ㄱ
    Last::new("k", "", "kk"),   // ㄲ
    Last::new("k", "k", "s"),   // ㄳ
    Last::new("n", "", "n"),    // ㄴ
    Last::new("n", "n", "j"),   // ㄵ
    Last::new("n", "", "n"),    // ㄶ
    Last::new("t", "", "d"),    // ㄷ
    Last::new("l", "", "r"),    // ㄹ
    Last::new("k", "l", "g"),   // ㄺ
    Last::new("m", "l", "m"),   // ㄻ
    Last::new("l", "l", "b"),   // ㄼ
    Last::new("l", "l", "s"),   // ㄽ
    Last::new("l", "l", "t"),   // ㄾ
    Last::new("p", "l", "p"),   // ㄿ
    Last::new("l", "", "r"),    // ㅀ
    Last::new("m", "", "m"),    // ㅁ
    Last::new("p", "", "b"),    // ㅂ
    Last::new("p", "p", "s"),   // ㅄ
    Last::new("t", "", "s"),    // ㅅ
    Last::new("t", "", "ss"),   // ㅆ
    Last::new("ng", "ng", ""),  // ㅇ
    Last::new("t", "", "j"),    // ㅈ
    Last::new("t", "", "ch"),   // ㅊ
    Last::new("k", "", "k"),    // ㅋ
    Last::new("t", "", "t"),    // ㅌ
    Last::new("p", "", "p"),    // ㅍ
    Last::new("t", "", ""),     // ㅎ
];

struct Last {
    closed: &'static str,
    /// What stays before a vowel.
    kept: &'static str,
    /// What moves to the next syllable before a vowel.
    moved: &'static str,
}

impl Last {
    const fn new(closed: &'static str, kept: &'static str, moved: &'static str) -> Self {
        Self {
            closed,
            kept,
            moved,
        }
    }
}

/// Places in [`FIRST`].
mod first {
    pub(super) const G: usize = 0;
    pub(super) const N: usize = 2;
    pub(super) const D: usize = 3;
    pub(super) const R: usize = 5;
    pub(super) const M: usize = 6;
    pub(super) const NONE: usize = 11;
    pub(super) const J: usize = 12;
    pub(super) const H: usize = 18;
}

/// Places in [`LAST`].
mod last {
    pub(super) const NONE: usize = 0;
    pub(super) const N: usize = 4;
    pub(super) const NJ: usize = 5;
    pub(super) const NH: usize = 6;
    pub(super) const D: usize = 7;
    pub(super) const RH: usize = 15;
    pub(super) const J: usize = 22;
    pub(super) const T: usize = 25;
    pub(super) const H: usize = 27;
}

/// The place of `i` in [`VOWELS`].
const I: usize = 20;

/// The parts of a syllable, as places in [`FIRST`], [`VOWELS`] and [`LAST`].
#[derive(Debug, Clone, Copy)]
struct Syllable {
    first: usize,
    vowel: usize,
    last: usize,
}

impl Syllable {
    /// Unicode's formula. `None` if `c` is not a whole syllable.
    fn new(c: char) -> Option<Self> {
        if !is_syllable(c) {
            return None;
        }
        let index = (u32::from(c) - u32::from('가')) as usize;
        Some(Self {
            first: index / 588,
            vowel: index % 588 / 28,
            last: index % 28,
        })
    }
}

fn is_syllable(c: char) -> bool {
    matches!(c, '가'..='힣')
}

/// The length of a syllable in UTF-8.
const LEN: usize = '가'.len_utf8();

/// Units that have a hyphen after a number.
const AFTER_NUMBER: [&str; 8] = ["길", "로", "대로", "동", "호", "가", "리", "구"];

/// Units that are joined to a number without a hyphen, as in `147beon-gil`. They
/// and those of [`AFTER_NUMBER`] read the same with a space before them: `14 길`
/// is `14길`, and `5 층` is `5층`.
const JOINED_TO_NUMBER: [&str; 3] = ["번길", "번지", "층"];

/// Units that have a hyphen after a Latin letter: `A동`. `가` and `리` are not
/// among them: `KBS가` has a particle.
const AFTER_LETTER: [&str; 6] = ["길", "로", "대로", "동", "호", "구"];

/// The provinces. Any other word in `도` is an island or an ordinary word, such
/// as `강화도` or `지하도`, and is written without a hyphen.
#[rustfmt::skip]
const PROVINCES: [&str; 18] = [
    "강원도", "경기도", "경상남도", "경상도", "경상북도", "전라남도", "전라도", "전라북도",
    "제주도", "충청남도", "충청도", "충청북도", "평안남도", "평안도", "평안북도", "함경남도",
    "함경북도", "황해도",
];

/// Words that end like a unit and have none, by their last syllable.
struct Ordinary {
    /// Whole words only. Real names end in these too: `대전시` in `전시`, and
    /// `영등포구` in `포구`. Words that are more often the name of a village or a
    /// dong in addresses are left out, such as `이동` and `정리`.
    words: &'static [&'static str],
    /// Also after two or more syllables: `카페거리`, `건물관리`. After one, real
    /// names end in these: `평택시` in `택시`, `분당구` in `당구`, and the village
    /// `의관리` in `관리`.
    compounds: &'static [&'static str],
    /// At the end of any word: `출입구`, `신메뉴델리`.
    endings: &'static [&'static str],
}

/// `None` for a syllable that is no unit at the end of a word. `가` is one only
/// after a number, and `도` only in [`PROVINCES`].
#[rustfmt::skip]
fn ordinary(unit: char) -> Option<&'static Ordinary> {
    Some(match unit {
        '구' => &Ordinary {
            words: &[
                "기구", "대구", "동대구", "문구", "서대구", "연구", "영구",
                "완구", "요구", "인구", "전구", "지구", "창구", "포구", "항구",
            ],
            compounds: &["당구", "도구"],
            endings: &[
                "가구", "개발지구", "공구", "농구", "배구", "비상구",
                "사업지구", "야구", "입구", "족구", "축구", "출구", "친구",
                "침구", "탁구", "택지지구",
            ],
        },
        '군' => &Ordinary {
            words: &["공군", "국군", "육군", "장군", "해군"],
            compounds: &[],
            endings: &[],
        },
        '동' => &Ordinary {
            words: &[
                "감동", "강동", "공동", "냉동", "노동", "성동", "아동", "안동",
                "운동", "자동", "출동", "해동", "협동", "활동",
            ],
            compounds: &[],
            endings: &["가츠동", "규동", "사케동", "텐동"],
        },
        '로' => &Ordinary {
            words: &[
                "가로", "경로", "구로", "그대로", "난로", "대로", "도로",
                "따로", "미로", "바로", "별로", "새로", "서로", "선로", "세로",
                "솔로", "수로", "원로", "유로", "장로", "제로", "진로", "통로",
                "피로", "항로", "해로", "홀로", "화로", "회로",
            ],
            compounds: &[],
            endings: &[
                "고속도로", "교차로", "레트로", "마에스트로",
                "비스트로", "순환도로", "숯불화로", "연결통로", "으로",
                "자동차도로", "자전거도로", "전용도로", "지하통로", "참숯화로",
                "프로",
            ],
        },
        '리' => &Ordinary {
            words: &[
                "고리", "구리", "길거리", "네거리", "답십리", "돌다리",
                "먹거리", "목소리", "발리", "보리", "볼거리", "사거리",
                "삼거리", "수리", "오거리", "오리", "왕십리", "우리", "윤리",
                "총리", "파리",
            ],
            compounds: &["거리", "관리", "다리", "소리", "승리", "요리", "조리", "체리"],
            endings: &[
                "개나리", "그로서리", "꼬리", "나폴리", "너구리",
                "데일리", "델리", "도토리", "독수리", "동아리", "딜리버리",
                "라이브러리", "랑제리", "러블리", "로터리", "마무리", "머리",
                "메모리", "미나리", "밧데리", "배터리", "베리",
                "병아리", "보따리", "봉우리", "브로콜리", "빅토리",
                "시계수리", "악세사리", "액세서리", "옷수리",
                "울타리", "이태리", "일자리", "자동차수리", "자동차유리",
                "젤리", "주얼리", "쥬얼리", "커리", "코다리", "트리", "티세리",
                "항아리",
            ],
        },
        '면' => &Ordinary {
            words: &[
                "가면", "당면", "도면", "방면", "생면", "소면",
                "수면", "숙면", "신라면", "온면", "장면", "전면", "정면",
                "측면", "컵라면", "평면", "화면", "후면",
            ],
            compounds: &["라면"],
            endings: &["냉면", "밀면", "볶음면", "비빔면", "자장면", "짜장면", "쫄면", "탄탄면"],
        },
        '시' => &Ordinary {
            words: &[
                "가시", "다시", "도시", "동시", "모시", "역시", "임시", "잠시",
                "전시", "즉시", "콜택시", "표시",
            ],
            compounds: &["택시"],
            endings: &[
                "계획도시", "광역시", "낚시", "러시", "산업도시",
                "섹시", "스시", "신도시", "자치시", "접시", "캐시", "특별시",
                "프레시", "플래시",
            ],
        },
        '읍' => &Ordinary {
            words: &["정읍"],
            compounds: &[],
            endings: &[],
        },
        '길' => &Ordinary {
            words: &[],
            compounds: &[],
            endings: &[],
        },
        _ => return None,
    })
}

/// Whether `word` only ends like a unit.
fn is_ordinary(word: &str, unit: char) -> bool {
    if unit == '도' {
        return !PROVINCES.iter().any(|province| word.ends_with(province));
    }
    ordinary(unit).is_none_or(|ordinary| {
        let ends_in = |end: &&str, least: usize| {
            let before = word.strip_suffix(end);
            before.is_some_and(|before| before.is_empty() || before.len() >= least * LEN)
        };
        ordinary.words.contains(&word)
            || ordinary.compounds.iter().any(|end| ends_in(end, 2))
            || ordinary.endings.iter().any(|end| ends_in(end, 0))
    })
}

/// Writes a run of Hangul in Latin. Letters that are not a whole syllable stay
/// as they are.
pub(crate) fn romanize(run: &RunText<'_>, out: &mut String) {
    let mut done = 0;
    while let Some(rest) = run.text.get(done..)
        && !rest.is_empty()
    {
        let start = rest.find(is_syllable).unwrap_or(rest.len());
        let (between, rest) = rest.split_at(start);
        out.push_str(between);
        done += start;
        let word = leading_word(rest);
        if word.is_empty() {
            break;
        }
        let before = run.text.get(..done).unwrap_or("").chars().rev();
        join(before.chain(run.before.chars().rev()), word, out);
        let rest = rest.get(word.len()..).unwrap_or("");
        write_word(word, After::new(rest), out);
        let next = rest.chars().next().or_else(|| run.after.chars().next());
        if next.is_some_and(has_space_before) {
            out.push(' ');
        }
        done += word.len();
    }
}

/// The syllables that `text` starts with.
fn leading_word(text: &str) -> &str {
    let end = text.find(|c| !is_syllable(c)).unwrap_or(text.len());
    text.get(..end).unwrap_or("")
}

/// Puts a hyphen or a space before `word`, or nothing, or takes a space out.
/// `before` is the text before it, from its end.
fn join(before: impl Iterator<Item = char>, word: &str, out: &mut String) {
    let mut before = before.peekable();
    let mut has_space = false;
    while before.next_if(|c| c.is_whitespace()).is_some() {
        has_space = true;
    }
    let Some(previous) = before.next() else {
        return;
    };
    if previous.is_numeric() {
        let is_unit = AFTER_NUMBER.contains(&word);
        if has_space {
            if !is_unit && !JOINED_TO_NUMBER.contains(&word) {
                return;
            }
            out.truncate(out.trim_end().len());
        }
        // `수성4가동` is the dong of `4가`.
        if is_unit || (word == "가동" && !has_space) {
            out.push('-');
        }
    } else if !has_space && has_space_after(previous) {
        let is_unit = previous.is_alphabetic() && AFTER_LETTER.contains(&word);
        out.push(if is_unit { '-' } else { ' ' });
    }
}

/// What comes after a word, as far as it matters for its unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum After {
    /// A number with `가`: `종로3가`, `수성4가동`, `종로 3 가`.
    Ga,
    /// A number with a side street or a road: `중리4길`, and `명동 10길`, which has
    /// a space.
    Road {
        is_direct: bool,
    },
    /// Directly after it, a number with `동`: `답십리2동`.
    Dong,
    Other,
}

impl After {
    fn new(text: &str) -> Self {
        let number = text.trim_start();
        let is_direct = number.len() == text.len();
        // `·` as in `종로1·2·3·4가동`.
        let is_number = |c: char| c.is_numeric() || "·.,-".contains(c);
        if !number.starts_with(char::is_numeric) {
            return Self::Other;
        }
        let after = number.trim_start_matches(is_number);
        let mut word = leading_word(after);
        if word.is_empty() {
            // `종로3 가` is `종로3가`.
            let next = leading_word(after.trim_start());
            if AFTER_NUMBER.contains(&next) || JOINED_TO_NUMBER.contains(&next) {
                word = next;
            }
        }
        match word {
            "가" => Self::Ga,
            "가동" if after.starts_with(word) => Self::Ga,
            "동" if is_direct => Self::Dong,
            _ if word.ends_with(['길', '로']) => Self::Road { is_direct },
            _ => Self::Other,
        }
    }
}

/// A road that is named after a university with a spelling of its own. The rest of
/// `연세` is `yeonse`.
const YONSEI_RO: &str = "연세로";

fn write_word(word: &str, after: After, out: &mut String) {
    if word == YONSEI_RO {
        out.push_str("yonsei-ro");
        return;
    }
    let Some(parts) = split(word) else {
        write_korean(word, after, out);
        return;
    };
    for (at, part) in parts.iter().enumerate() {
        let is_last = at + 1 == parts.len();
        let is_unit = |text: &str| is_last && AFTER_LETTER.contains(&text);
        match part {
            Part::Korean(text) if at > 0 && is_unit(text) => out.push('-'),
            _ if at > 0 => out.push(' '),
            // `88올림픽로` is `88 olympic-ro`.
            Part::Loanword(_) if out.ends_with(char::is_numeric) => out.push(' '),
            _ => {}
        }
        match part {
            Part::Loanword(latin) => out.push_str(latin),
            Part::Korean(text) if is_last => write_korean(text, after, out),
            Part::Korean(text) => read(text, out),
        }
    }
}

/// Writes a word without loanwords, or what follows the last one.
fn write_korean(word: &str, after: After, out: &mut String) {
    let len = stem_len(word, after);
    let (stem, unit) = word.split_at_checked(len).unwrap_or((word, ""));
    if after == After::Ga
        && let Some(stem) = stem.strip_suffix('로')
        && let Some(end) = stem.chars().next_back().and_then(Syllable::new)
        && end.last == last::N
    {
        // `신문로2가` is `sinmunno`: the road is a word of its own, and there
        // `ㄴ` and `ㄹ` are `nn`, not `ll`.
        read(stem, out);
        out.push_str("no");
        return;
    }
    read(stem, out);
    if !unit.is_empty() {
        out.push('-');
        read(unit, out);
    }
}

/// The length in bytes of what is before the unit of `word`, or of all of it if
/// it has none.
fn stem_len(word: &str, after: After) -> usize {
    let whole = word.len();
    let syllables = whole / LEN;
    let Some(unit) = word.chars().next_back() else {
        return whole;
    };
    if syllables < 2 || is_ordinary(word, unit) {
        return whole;
    }
    let is_unit = match (unit, after) {
        ('로', After::Ga) => false,
        ('로', _) => {
            // The road of `하대` is `hadae-ro`, and that of `강남` `gangnam-daero`.
            if syllables > 3 && word.ends_with("대로") {
                return whole - 2 * LEN;
            }
            true
        }
        // `songgok-gil 87beon-gil`, but `gogil 3-gil`.
        ('길', After::Road { .. }) | ('동', After::Ga) => syllables > 2,
        // `서울 강북구 4.19로` is a road in a district, not one named after it.
        ('동' | '리', After::Road { .. }) | (_, After::Road { is_direct: true }) => false,
        ('리', After::Dong) | (_, After::Ga) => false,
        _ => true,
    };
    if is_unit { whole - LEN } else { whole }
}

/// Writes syllables without a unit, with the sounds that change between them.
fn read(word: &str, out: &mut String) {
    let mut syllables = word.chars().filter_map(Syllable::new).peekable();
    // What the syllable before makes of the first consonant.
    let mut changed = None;
    while let Some(syllable) = syllables.next() {
        out.push_str(changed.take().unwrap_or(FIRST[syllable.first]));
        out.push_str(VOWELS[syllable.vowel]);
        let closed = LAST[syllable.last].closed;
        let Some(next) = syllables.peek() else {
            out.push_str(closed);
            break;
        };
        let (end, start) = between(syllable.last, next).unwrap_or((closed, FIRST[next.first]));
        out.push_str(end);
        changed = Some(start);
    }
}

/// What the last consonant of a syllable and the first one of the next become.
/// `None` if they stay as they are.
///
/// `ㄱ`, `ㄷ` and `ㅂ` keep the `h` after them, as the standard says for nouns:
/// `묵호` is `mukho`. It leaves out the tense sounds: `압구정` is `apgujeong`.
fn between(end: usize, next: &Syllable) -> Option<(&'static str, &'static str)> {
    let Last {
        closed,
        kept,
        moved,
    } = LAST[end];
    // The last consonant without its `h`, which joins the next one.
    let before_h = match end {
        last::NH => "n",
        last::RH => "l",
        _ => "",
    };
    Some(match (end, next.first) {
        (last::NONE, _) => return None,
        (last::D, first::NONE) if next.vowel == I => ("", "j"),
        (last::T, first::NONE) if next.vowel == I => ("", "ch"),
        (_, first::NONE) => (kept, moved),
        (last::NH | last::RH | last::H, first::G) => (before_h, "k"),
        (last::NH | last::RH | last::H, first::D) => (before_h, "t"),
        (last::NH | last::RH | last::H, first::J) => (before_h, "ch"),
        (last::J, first::H) => ("", "ch"),
        (last::NJ, first::H) => ("n", "ch"),
        (_, first::N | first::M | first::R) => match (closed, next.first) {
            ("l", first::N | first::R) | ("n", first::R) => ("l", "l"),
            (_, first) => {
                let nasal = match closed {
                    "k" => "ng",
                    "t" => "n",
                    "p" => "m",
                    closed => closed,
                };
                (nasal, if first == first::M { "m" } else { "n" })
            }
        },
        _ => return None,
    })
}

#[cfg(test)]
#[path = "hangul_tests.rs"]
mod tests;
