//! Fixtures and scoring shared by the ICU4X check's tests and its report
//! program (`examples/translit_check.rs` includes this file by path).

#![allow(dead_code)]

use std::path::PathBuf;

use addrs_translit::Script;
use icu_normalizer::DecomposingNormalizerBorrowed;

/// A transliteration sample from `testdata/translit/samples.tsv`.
#[derive(Debug, Clone)]
pub struct Sample {
    pub id: String,
    pub script: Script,
    pub lang: String,
    pub text: String,
    pub expected: Vec<String>,
    pub source: String,
    pub license: String,
}

/// A segmentation sample from `testdata/translit/segment.tsv`.
#[derive(Debug, Clone)]
pub struct SegmentSample {
    pub id: String,
    pub script: Script,
    pub lang: String,
    /// The text with the boundary marks removed.
    pub text: String,
    /// Byte offsets the segmenter must report (start and end excluded).
    pub required: Vec<usize>,
    /// Byte offsets the segmenter may report or not; not scored.
    pub optional: Vec<usize>,
    pub source: String,
    pub license: String,
}

/// One way to transliterate a script: a label and a transform ID, where
/// `{lang}` stands for the sample's primary language subtag.
#[derive(Debug, Clone, Copy)]
pub struct Candidate {
    pub label: &'static str,
    pub template: &'static str,
}

impl Candidate {
    pub fn id_for(&self, lang: &str) -> String {
        let primary = lang.split('-').next().unwrap_or(lang);
        self.template.replace("{lang}", primary)
    }
}

/// The ICU4X transforms tried for each script. Language-specific IDs exist
/// in ICU4X's data only for some languages; where one is missing for a
/// sample's language, that sample is reported as not covered.
pub fn candidates(script: Script) -> &'static [Candidate] {
    match script {
        Script::Cyrillic => &[
            Candidate {
                label: "generic",
                template: "und-Latn-t-und-cyrl",
            },
            Candidate {
                label: "BGN/PCGN",
                template: "{lang}-Latn-t-{lang}-m0-bgn",
            },
        ],
        Script::Greek => &[
            Candidate {
                label: "generic",
                template: "und-Latn-t-und-grek",
            },
            Candidate {
                label: "UNGEGN",
                template: "und-Latn-t-und-grek-m0-ungegn",
            },
            Candidate {
                label: "BGN/PCGN",
                template: "el-Latn-t-el-m0-bgn",
            },
        ],
        Script::Arabic => &[
            Candidate {
                label: "generic",
                template: "und-Latn-t-und-arab",
            },
            Candidate {
                label: "BGN/PCGN",
                template: "{lang}-Latn-t-{lang}-m0-bgn",
            },
        ],
        Script::Hebrew => &[
            Candidate {
                label: "generic",
                template: "und-Latn-t-und-hebr",
            },
            Candidate {
                label: "BGN/PCGN",
                template: "he-Latn-t-he-m0-bgn",
            },
        ],
        Script::Han => &[
            Candidate {
                label: "pinyin (Hans)",
                template: "und-Latn-t-und-hans",
            },
            Candidate {
                label: "pinyin (Hant)",
                template: "und-Latn-t-und-hant",
            },
            Candidate {
                label: "pinyin, names",
                template: "und-Latn-t-und-hani-m0-prprname",
            },
        ],
        Script::Kana => &[
            Candidate {
                label: "generic (Katakana)",
                template: "und-Latn-t-und-kana",
            },
            Candidate {
                label: "generic (Hiragana)",
                template: "und-Latn-t-und-hira",
            },
            Candidate {
                label: "BGN/PCGN",
                template: "ja-Latn-t-ja-hrkt-m0-bgn",
            },
        ],
        Script::Hangul => &[
            Candidate {
                label: "generic",
                template: "und-Latn-t-und-hang",
            },
            Candidate {
                label: "BGN/PCGN",
                template: "ko-Latn-t-ko-m0-bgn",
            },
        ],
        Script::Devanagari => &[Candidate {
            label: "generic",
            template: "und-Latn-t-und-deva",
        }],
        Script::Thai => &[Candidate {
            label: "generic",
            template: "und-Latn-t-und-thai",
        }],
        Script::Lao => &[Candidate {
            label: "generic",
            template: "und-Latn-t-und-laoo",
        }],
        Script::Khmer => &[Candidate {
            label: "generic",
            template: "und-Latn-t-und-khmr",
        }],
        Script::Myanmar => &[
            Candidate {
                label: "generic",
                template: "und-Latn-t-und-mymr",
            },
            Candidate {
                label: "CLDR my-Latn",
                template: "my-Latn-t-my",
            },
        ],
    }
}

fn testdata(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/translit")
        .join(name)
}

/// Reads a fixture: skips `#` comments and the header row, checks that the
/// header is the one expected, and returns the rows split on tabs.
fn read_rows(name: &str, header: &[&str]) -> Vec<Vec<String>> {
    let path = testdata(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let mut lines = text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty());
    let got: Vec<&str> = lines.next().expect("header row").split('\t').collect();
    assert_eq!(got, header, "{name}: unexpected header");
    lines
        .map(|line| {
            let row: Vec<String> = line.split('\t').map(str::to_owned).collect();
            assert_eq!(row.len(), header.len(), "{name}: bad row {line:?}");
            assert!(
                row.iter().all(|f| !f.trim().is_empty()),
                "{name}: empty field in {line:?}"
            );
            row
        })
        .collect()
}

pub fn load_samples() -> Vec<Sample> {
    let header = [
        "id", "script", "lang", "text", "expected", "source", "license",
    ];
    read_rows("samples.tsv", &header)
        .into_iter()
        .map(|r| Sample {
            id: r[0].clone(),
            script: r[1].parse().expect("script code"),
            lang: r[2].clone(),
            text: r[3].clone(),
            expected: r[4].split('|').map(str::to_owned).collect(),
            source: r[5].clone(),
            license: r[6].clone(),
        })
        .collect()
}

pub fn load_segment_samples() -> Vec<SegmentSample> {
    let header = ["id", "script", "lang", "words", "source", "license"];
    read_rows("segment.tsv", &header)
        .into_iter()
        .map(|r| {
            let (text, required, optional) = parse_words(&r[3]);
            SegmentSample {
                id: r[0].clone(),
                script: r[1].parse().expect("script code"),
                lang: r[2].clone(),
                text,
                required,
                optional,
                source: r[4].clone(),
                license: r[5].clone(),
            }
        })
        .collect()
}

/// Turns `a|b¦c d` into the plain text and its required and optional
/// boundary offsets. A space is a boundary on both of its sides.
fn parse_words(words: &str) -> (String, Vec<usize>, Vec<usize>) {
    let mut text = String::new();
    let mut required = Vec::new();
    let mut optional = Vec::new();
    for ch in words.chars() {
        match ch {
            '|' => required.push(text.len()),
            '¦' => optional.push(text.len()),
            ' ' => {
                required.push(text.len());
                text.push(' ');
                required.push(text.len());
            }
            _ => text.push(ch),
        }
    }
    let end = text.len();
    required.retain(|&b| b != 0 && b != end);
    required.sort_unstable();
    required.dedup();
    (text, required, optional)
}

/// Lower-cases, removes accents and keeps only ASCII letters and digits, so
/// that "Athína", "athina" and "Ath-ina" compare equal.
pub fn fold(s: &str) -> String {
    DecomposingNormalizerBorrowed::new_nfkd()
        .normalize(s)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != cb);
            cur[j + 1] = sub.min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// How an output compares with a sample's expected spellings: whether one
/// matches exactly after [`fold`], and the best similarity
/// (1 − edit distance / longer length) over all of them.
#[derive(Debug, Clone, Copy)]
pub struct Score {
    pub exact: bool,
    pub similarity: f64,
}

pub fn score(output: &str, expected: &[String]) -> Score {
    let out: Vec<char> = fold(output).chars().collect();
    let mut best = Score {
        exact: false,
        similarity: 0.0,
    };
    for e in expected {
        let exp: Vec<char> = fold(e).chars().collect();
        let longest = out.len().max(exp.len());
        let similarity = if longest == 0 {
            1.0
        } else {
            1.0 - levenshtein(&out, &exp) as f64 / longest as f64
        };
        best.exact |= out == exp;
        best.similarity = best.similarity.max(similarity);
    }
    best
}

/// Boundary counts for one segmented sample: true positives, false
/// positives and false negatives. Optional boundaries are ignored.
pub fn boundary_counts(predicted: &[usize], sample: &SegmentSample) -> (usize, usize, usize) {
    let end = sample.text.len();
    let predicted: Vec<usize> = predicted
        .iter()
        .copied()
        .filter(|&b| b != 0 && b != end && !sample.optional.contains(&b))
        .collect();
    let tp = predicted
        .iter()
        .filter(|b| sample.required.contains(b))
        .count();
    let fp = predicted.len() - tp;
    let fn_ = sample.required.len() - tp;
    (tp, fp, fn_)
}

/// Joins the pieces between boundaries with `|`.
pub fn show_segments(text: &str, boundaries: &[usize]) -> String {
    boundaries
        .windows(2)
        .map(|w| &text[w[0]..w[1]])
        .collect::<Vec<_>>()
        .join("|")
}
