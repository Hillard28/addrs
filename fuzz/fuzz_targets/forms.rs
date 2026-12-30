//! The accent-free, plain-ASCII and plain-letter forms on any string: no panic, writing a
//! form of a form changes nothing, composed and decomposed text give the
//! same, the result is in NFC, and the map covers the stored string in order,
//! on grapheme cluster boundaries, except for invisible characters.

#![no_main]

mod map;

use addrs_core::normalize::is_ignored;
use addrs_core::{Normalized, normalize, normalize_tokens, tokenize};
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use icu_segmenter::GraphemeClusterSegmenter;
use libfuzzer_sys::fuzz_target;
use map::check_map;

const LANGUAGES: [&str; 8] = ["de", "et", "gsw", "da", "nb", "nn", "no", "sv"];

fuzz_target!(|text: &str| {
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    let nfd = DecomposingNormalizerBorrowed::new_nfd();
    let boundaries: Vec<usize> = GraphemeClusterSegmenter::new().segment_str(text).collect();

    let visible = Normalized::visible(text);
    let kept: String = text.chars().filter(|&c| !is_ignored(c)).collect();
    assert_eq!(visible.text(), kept);
    check_map(text, &boundaries, &visible);

    let forms = forms_of(&visible);
    for form in forms.iter().flatten() {
        assert!(nfc.is_normalized(form.text()));
        check_map(text, &boundaries, form);
    }
    let [accent_free, ascii, plain_letters, in_languages @ ..] = forms.as_slice() else {
        unreachable!("every form has a place");
    };
    if let Some(form) = plain_letters {
        assert_eq!(form.plain_letters(), None);
    }
    let (accent_free, ascii) = (accent_free.as_ref(), ascii.as_ref());
    let accent_free = accent_free.expect("always has a form");
    assert_eq!(accent_free.accent_free().text(), accent_free.text());
    for form in ascii.into_iter().chain(in_languages.iter().flatten()) {
        assert_eq!(form.ascii().text(), form.text());
    }

    let texts = |text: &str| -> Vec<Option<String>> {
        let forms = forms_of(&Normalized::visible(text)).into_iter();
        forms.map(|f| f.map(|f| f.text().to_owned())).collect()
    };
    let expected: Vec<Option<String>> = forms
        .iter()
        .map(|f| f.as_ref().map(|f| f.text().to_owned()))
        .collect();
    assert_eq!(texts(&nfc.normalize(text)), expected);
    assert_eq!(texts(&nfd.normalize(text)), expected);

    // Of the match form too, whose map is not one character to one.
    let by_token = normalize_tokens(text, &tokenize(text));
    for normalized in [&normalize(text), by_token.normalized()] {
        for form in forms_of(normalized).iter().flatten() {
            check_map(text, &boundaries, form);
        }
    }
});

/// The accent-free form, the ASCII form, the one in plain letters, and the ASCII
/// form of each language.
fn forms_of(text: &Normalized) -> Vec<Option<Normalized>> {
    let mut out = vec![
        Some(text.accent_free()),
        Some(text.ascii()),
        text.plain_letters(),
    ];
    out.extend(LANGUAGES.map(|language| text.ascii_in(language)));
    out
}
