//! Snapshot and invariant tests for the ICU4X check (issue #4). The numbers
//! (quality, speed, data size) come from `examples/translit_check.rs`.

mod common;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write as _;
use std::sync::OnceLock;

use addrs_translit::{Script, Transliterator};
use common::{candidates, fold, load_samples, load_segment_samples, score, show_segments};
use icu_segmenter::WordSegmenter;
use icu_segmenter::options::WordBreakInvariantOptions;
use proptest::prelude::*;

#[test]
fn fixtures_keep_provenance() {
    let samples = load_samples();
    let segments = load_segment_samples();
    let mut ids = HashSet::new();
    for (id, source, license) in samples
        .iter()
        .map(|s| (&s.id, &s.source, &s.license))
        .chain(segments.iter().map(|s| (&s.id, &s.source, &s.license)))
    {
        assert_eq!(source, "hand-written", "{id}");
        assert_eq!(license, "MIT OR Apache-2.0", "{id}");
        assert!(!id.is_empty());
    }
    for s in &samples {
        assert!(ids.insert(s.id.clone()), "duplicate sample {}", s.id);
        assert!(!s.expected.is_empty(), "{}", s.id);
    }
    for script in Script::ALL {
        assert!(
            samples.iter().any(|s| s.script == script),
            "no sample for {script}"
        );
    }
    for script in [Script::Thai, Script::Lao, Script::Khmer, Script::Myanmar] {
        assert!(
            segments.iter().any(|s| s.script == script),
            "no segmentation sample for {script}"
        );
    }
}

/// One snapshot per script: each sample's output under every candidate
/// transform, or a note that ICU4X has no data for it.
#[test]
fn transliteration_snapshots() {
    let samples = load_samples();
    for script in Script::ALL {
        let mut built: BTreeMap<String, Option<Transliterator>> = BTreeMap::new();
        let mut out = String::new();
        for s in samples.iter().filter(|s| s.script == script) {
            writeln!(out, "{} [{}] {}", s.id, s.lang, s.text).unwrap();
            for cand in candidates(script) {
                let id = cand.id_for(&s.lang);
                let t = built
                    .entry(id.clone())
                    .or_insert_with(|| Transliterator::new(&id).ok());
                let line = match t {
                    Some(t) => {
                        let o = t.transliterate(&s.text);
                        let mark = if score(&o, &s.expected).exact {
                            " ✓"
                        } else {
                            ""
                        };
                        format!("{o}{mark}")
                    }
                    None => "(not in ICU4X data)".into(),
                };
                writeln!(out, "  {:<20} {id}: {line}", cand.label).unwrap();
            }
        }
        insta::assert_snapshot!(format!("translit_{}", script.iso15924()), out);
    }
}

#[test]
fn segmentation_snapshot() {
    let opts = WordBreakInvariantOptions::default();
    let models = [
        ("auto", WordSegmenter::new_auto(opts)),
        ("lstm", WordSegmenter::new_lstm(opts)),
        ("dictionary", WordSegmenter::new_dictionary(opts)),
    ];
    let mut out = String::new();
    for s in load_segment_samples() {
        writeln!(out, "{} {}", s.id, s.text).unwrap();
        for (name, seg) in &models {
            let b: Vec<usize> = seg.segment_str(&s.text).collect();
            writeln!(out, "  {name:<10} {}", show_segments(&s.text, &b)).unwrap();
        }
    }
    insta::assert_snapshot!("segmentation", out);
}

#[test]
fn scoring_folds_accents_case_and_punctuation() {
    assert_eq!(fold("Athína, Ermoú-12"), "athinaermou12");
    assert_eq!(fold("Shchëlkovo"), "shchelkovo");
    assert_eq!(fold("ạlqạhrẗ"), "alqahrt");
    let s = score("tōkyō", &["Tokyo".into()]);
    assert!(s.exact);
    let s = score("oosaka", &["Osaka".into()]);
    assert!(!s.exact && s.similarity > 0.8);
}

#[test]
fn segment_fixture_boundaries() {
    let s = load_segment_samples()
        .into_iter()
        .find(|s| s.id == "thai-09")
        .unwrap();
    assert_eq!(s.text, "จังหวัดภูเก็ต");
    assert_eq!(s.required, vec!["จังหวัด".len()]);
    let s = load_segment_samples()
        .into_iter()
        .find(|s| s.id == "khmr-01")
        .unwrap();
    assert_eq!(s.optional.len(), 1);
    assert!(s.required.contains(&"ផ្លូវ".len()));
}

/// Every transform ID the check uses that ICU4X has data for.
fn available_ids() -> &'static [String] {
    static IDS: OnceLock<Vec<String>> = OnceLock::new();
    IDS.get_or_init(find_available_ids)
}

fn find_available_ids() -> Vec<String> {
    let samples = load_samples();
    let ids: BTreeSet<String> = Script::ALL
        .into_iter()
        .flat_map(|script| {
            let langs: BTreeSet<&str> = samples
                .iter()
                .filter(|s| s.script == script)
                .map(|s| s.lang.as_str())
                .collect();
            candidates(script)
                .iter()
                .flat_map(move |c| langs.iter().map(|l| c.id_for(l)).collect::<Vec<_>>())
        })
        .collect();
    ids.into_iter()
        .filter(|id| Transliterator::new(id).is_ok())
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Parsing must never panic, so neither may anything it calls.
    #[test]
    fn transliteration_never_panics(input in any::<String>()) {
        for id in available_ids() {
            let t = Transliterator::new(id).unwrap();
            let _ = t.transliterate(&input);
        }
    }

    /// Same, on text drawn from the scripts under test plus digits,
    /// punctuation and combining marks, which reaches far more rules than
    /// arbitrary code points do.
    #[test]
    fn transliteration_never_panics_on_script_text(
        input in "[\u{0400}-\u{04FF}\u{0370}-\u{03FF}\u{0600}-\u{06FF}\u{0590}-\u{05FF}\u{4E00}-\u{9FFF}\u{3040}-\u{30FF}\u{AC00}-\u{D7A3}\u{0900}-\u{097F}\u{1000}-\u{109F}\u{0300}-\u{036F}0-9 ,.#/-]{0,40}"
    ) {
        for id in available_ids() {
            let t = Transliterator::new(id).unwrap();
            let _ = t.transliterate(&input);
        }
    }

    #[test]
    fn segmentation_never_panics(
        input in "[\u{0E00}-\u{0E7F}\u{0E80}-\u{0EFF}\u{1780}-\u{17FF}\u{1000}-\u{109F}a-z0-9 ,.]{0,60}"
    ) {
        let opts = WordBreakInvariantOptions::default();
        for seg in [
            WordSegmenter::new_auto(opts),
            WordSegmenter::new_lstm(opts),
            WordSegmenter::new_dictionary(opts),
        ] {
            let b: Vec<usize> = seg.segment_str(&input).collect();
            prop_assert!(b.windows(2).all(|w| w[0] < w[1]));
            prop_assert!(b.iter().all(|&i| input.is_char_boundary(i)));
        }
    }
}
