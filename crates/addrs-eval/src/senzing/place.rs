//! Finding each label's value in the raw string (docs/spec/test-sets.md,
//! "Senzing test set" → "Matching rules").

use addrs_core::Label;

use crate::testset::{Reason, Span, Text};

/// The search gives up, and the record is `ambiguous`, after this many
/// candidate choices.
pub const SEARCH_LIMIT: usize = 100_000;

/// A record's spans, sorted by start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub spans: Vec<Span>,
    /// Label order decided which occurrence of a shared value is which.
    pub tie_filled: bool,
}

/// Places every label's value in `raw`. `labels` holds at most one value
/// per label; empty values must already be left out.
pub fn place(raw: &str, labels: &[(Label, &str)]) -> Result<Placed, Reason> {
    let mut labels = labels.to_vec();
    labels.sort_by_key(|&(label, _)| label);
    if labels.is_empty() || labels.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(Reason::InvalidField);
    }
    let text = Text::new(raw);
    let folded = Folded::new(text.chars());
    let mut candidates = Vec::with_capacity(labels.len());
    for &(_, value) in &labels {
        let found = find(&text, &folded, value);
        if found.is_empty() {
            return Err(Reason::LabelNotFound);
        }
        candidates.push(found);
    }
    let mut ties = Vec::new();
    for i in 0..labels.len() {
        for j in i + 1..labels.len() {
            if labels[i].1 == labels[j].1 {
                ties.push((i, j));
            }
        }
    }
    let mut search = Search {
        candidates: &candidates,
        ties: &ties,
        chosen: Vec::with_capacity(labels.len()),
        steps: 0,
        aborted: false,
        total: 0,
        first: None,
        in_order: 0,
        first_in_order: None,
    };
    search.run(0);
    let (chosen, tie_filled) = if search.aborted {
        return Err(Reason::Ambiguous);
    } else if search.total == 0 {
        return Err(Reason::LabelsOverlap);
    } else if search.total == 1 {
        (search.first, false)
    } else if search.in_order == 1 {
        (search.first_in_order, true)
    } else {
        return Err(Reason::Ambiguous);
    };
    let Some(chosen) = chosen else {
        return Err(Reason::Ambiguous);
    };
    let mut spans: Vec<Span> = labels
        .iter()
        .zip(chosen)
        .map(|(&(label, _), (start, end))| Span { label, start, end })
        .collect();
    spans.sort_by_key(|s| s.start);
    Ok(Placed { spans, tie_filled })
}

/// The raw string lowercased code point by code point, remembering where
/// each raw code point's lowercase form starts.
struct Folded {
    chars: Vec<char>,
    /// `starts[i]` is where raw code point `i` begins in `chars`; one more
    /// entry at the end. Strictly increasing.
    starts: Vec<usize>,
}

impl Folded {
    fn new(raw: &[char]) -> Self {
        let mut chars = Vec::with_capacity(raw.len());
        let mut starts = Vec::with_capacity(raw.len() + 1);
        for &c in raw {
            starts.push(chars.len());
            chars.extend(fold(c));
        }
        starts.push(chars.len());
        Self { chars, starts }
    }
}

/// Unicode's full lowercase mapping of one code point, with final sigma
/// counted as sigma.
fn fold(c: char) -> impl Iterator<Item = char> {
    c.to_lowercase().map(|l| if l == 'ς' { 'σ' } else { l })
}

fn is_word_char(c: char) -> bool {
    c.is_alphabetic() || c.is_numeric()
}

/// The candidates for one value (rules 1 and 2): aligned ones if there are
/// any, else all.
fn find(text: &Text<'_>, folded: &Folded, value: &str) -> Vec<(u32, u32)> {
    let value: Vec<char> = value.chars().flat_map(fold).collect();
    if value.is_empty() {
        return Vec::new();
    }
    let mut all = Vec::new();
    for start in 0..text.len() {
        let at = folded.starts[start];
        if !folded.chars[at..].starts_with(&value) {
            continue;
        }
        // The match must end where a raw code point's lowercase form ends.
        let Ok(end) = folded.starts.binary_search(&(at + value.len())) else {
            continue;
        };
        let space = |i: usize| text.char(i).is_none_or(char::is_whitespace);
        if !text.is_boundary(start) || !text.is_boundary(end) || space(start) || space(end - 1) {
            continue;
        }
        let (Ok(s), Ok(e)) = (u32::try_from(start), u32::try_from(end)) else {
            continue;
        };
        all.push((s, e));
    }
    let word = |i: Option<usize>| i.and_then(|i| text.char(i)).is_some_and(is_word_char);
    let aligned: Vec<_> = all
        .iter()
        .copied()
        .filter(|&(s, e)| !word((s as usize).checked_sub(1)) && !word(Some(e as usize)))
        .collect();
    if aligned.is_empty() { all } else { aligned }
}

/// Backtracking over one candidate per label (rules 4 to 7).
struct Search<'a> {
    candidates: &'a [Vec<(u32, u32)>],
    /// Pairs of labels `(i, j)`, `i` before `j` in label order, with the same
    /// value.
    ties: &'a [(usize, usize)],
    chosen: Vec<(u32, u32)>,
    steps: usize,
    aborted: bool,
    total: usize,
    first: Option<Vec<(u32, u32)>>,
    /// Placements in which every tie is in label order.
    in_order: usize,
    first_in_order: Option<Vec<(u32, u32)>>,
}

impl Search<'_> {
    fn run(&mut self, label: usize) {
        if self.aborted {
            return;
        }
        let Some(options) = self.candidates.get(label) else {
            self.total += 1;
            if self.first.is_none() {
                self.first = Some(self.chosen.clone());
            }
            let chosen = &self.chosen;
            if self.ties.iter().all(|&(i, j)| chosen[i].0 < chosen[j].0) {
                self.in_order += 1;
                if self.first_in_order.is_none() {
                    self.first_in_order = Some(chosen.clone());
                }
            }
            return;
        };
        for &(start, end) in options {
            self.steps += 1;
            if self.steps > SEARCH_LIMIT {
                self.aborted = true;
                return;
            }
            if self.chosen.iter().all(|&(s, e)| end <= s || e <= start) {
                self.chosen.push((start, end));
                self.run(label + 1);
                self.chosen.pop();
                if self.aborted {
                    return;
                }
            }
        }
    }
}
