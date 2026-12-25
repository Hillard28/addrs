//! The samples timed: rows of a transliteration fixture such as
//! `testdata/translit/samples.tsv`, and the transform each side runs on
//! them.

use std::path::Path;

use addrs_translit::{Script, Transform, route};
use anyhow::{Context as _, bail, ensure};

/// Columns a sample file must have, in this order; more may follow.
pub const COLUMNS: [&str; 4] = ["id", "script", "lang", "text"];

/// One row of the sample file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
    pub id: String,
    pub script: Script,
    pub lang: String,
    pub text: String,
}

/// A sample whose script both sides transliterate, with the transform each
/// side runs.
#[derive(Debug, Clone)]
pub struct Timed {
    pub sample: Sample,
    /// What addrs-translit picks ([`route`]).
    pub addrs: Transform,
    /// libpostal's matching transliterator ([`libpostal_transform`]).
    pub libpostal: &'static str,
}

/// Reads a tab-separated sample file: `#` lines are comments, the first
/// other line is the header, which must start with [`COLUMNS`].
pub fn read_samples(path: &Path) -> anyhow::Result<Vec<Sample>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    parse_samples(&text).with_context(|| format!("in {}", path.display()))
}

fn parse_samples(text: &str) -> anyhow::Result<Vec<Sample>> {
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.starts_with('#') && !l.trim().is_empty());
    let Some((_, header)) = lines.next() else {
        bail!("no header row");
    };
    let header: Vec<&str> = header.split('\t').collect();
    ensure!(
        header.len() >= COLUMNS.len() && header[..COLUMNS.len()] == COLUMNS,
        "the header must start with {}",
        COLUMNS.join(", ")
    );
    let mut samples: Vec<Sample> = Vec::new();
    for (index, line) in lines {
        let number = index + 1;
        let fields: Vec<&str> = line.split('\t').collect();
        ensure!(
            fields.len() == header.len(),
            "line {number} has {} fields, the header {}",
            fields.len(),
            header.len()
        );
        ensure!(
            fields[..COLUMNS.len()].iter().all(|f| !f.trim().is_empty()),
            "line {number} has an empty id, script, lang or text"
        );
        let script = fields[1]
            .parse::<Script>()
            .with_context(|| format!("line {number}"))?;
        let id = fields[0].to_owned();
        ensure!(
            samples.iter().all(|s| s.id != id),
            "line {number}: sample ID {id:?} appears twice"
        );
        samples.push(Sample {
            id,
            script,
            lang: fields[2].to_owned(),
            text: fields[3].to_owned(),
        });
    }
    Ok(samples)
}

/// The samples both sides time, in file order: those whose script has a
/// route in addrs-translit and a libpostal match. The rest are left out.
pub fn timed(samples: &[Sample]) -> Vec<Timed> {
    samples
        .iter()
        .filter_map(|sample| {
            let addrs = route(sample.script, Some(&sample.lang), None)?;
            let libpostal = libpostal_transform(sample.script, &sample.lang, &sample.text)?;
            Some(Timed {
                sample: sample.clone(),
                addrs,
                libpostal,
            })
        })
        .collect()
}

/// libpostal's transliterator matching the transform [`route`] picks for a
/// script and language (libpostal's src/transliteration_scripts_data.c at
/// the recorded commit):
///
/// | Script | libpostal transliterator |
/// | --- | --- |
/// | Cyrillic | `<language>-latin-bgn` for ru, uk, bg, sr, mk, be, kk, ky and mn; `cyrillic-latin` otherwise |
/// | Greek | `greek-latin-ungegn` |
/// | Kana | `hiragana-latin` if the text holds hiragana (libpostal has no BGN/PCGN hiragana transform), else `katakana-latin-bgn` |
/// | Devanagari | `devanagari-latin` |
/// | Hangul | `hangul-latin` |
/// | Han | `han-latin`, but none for a text with `重庆`: libpostal's rule for it is broken, and gives `重庆` unchanged and `qìngqìngshì` for `重庆市` |
pub fn libpostal_transform(script: Script, lang: &str, text: &str) -> Option<&'static str> {
    let primary = lang.split(['-', '_']).next().unwrap_or(lang);
    match script {
        Script::Cyrillic => Some(match primary.to_ascii_lowercase().as_str() {
            "ru" => "russian-latin-bgn",
            "uk" => "ukrainian-latin-bgn",
            "bg" => "bulgarian-latin-bgn",
            "sr" => "serbian-latin-bgn",
            "mk" => "macedonian-latin-bgn",
            "be" => "belarusian-latin-bgn",
            "kk" => "kazakh-latin-bgn",
            "ky" => "kirghiz-latin-bgn",
            "mn" => "mongolian-latin-bgn",
            _ => "cyrillic-latin",
        }),
        Script::Greek => Some("greek-latin-ungegn"),
        Script::Kana if text.chars().any(is_hiragana) => Some("hiragana-latin"),
        Script::Kana => Some("katakana-latin-bgn"),
        Script::Devanagari => Some("devanagari-latin"),
        Script::Hangul => Some("hangul-latin"),
        Script::Han if text.contains("重庆") => None,
        Script::Han => Some("han-latin"),
        _ => None,
    }
}

fn is_hiragana(c: char) -> bool {
    ('\u{3041}'..='\u{309F}').contains(&c)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# comment\n\
        id\tscript\tlang\ttext\texpected\n\
        c1\tCyrl\tru\tМосква\tMoskva\n\
        c2\tCyrl\ttt\tКазан\tKazan\n\
        k1\tHrkt\tja\tしんじゅく\tshinjuku\n\
        k2\tHrkt\tja\tギンザ\tginza\n\
        h1\tHani\tzh\t北京\tbeijing\n\
        h2\tHani\tzh\t重庆\tchongqing\n\
        g1\tHang\tko\t종로\tJong-ro\n";

    #[test]
    fn reads_and_picks_transforms() {
        let samples = parse_samples(FILE).expect("parses");
        assert_eq!(samples.len(), 7);
        let timed = timed(&samples);
        let picked: Vec<(&str, &str, &str)> = timed
            .iter()
            .map(|t| (t.sample.id.as_str(), t.addrs.name(), t.libpostal))
            .collect();
        assert_eq!(
            picked,
            [
                ("c1", "cyrillic", "russian-latin-bgn"),
                ("c2", "cyrillic", "cyrillic-latin"),
                ("k1", "kana", "hiragana-latin"),
                ("k2", "kana", "katakana-latin-bgn"),
                ("h1", "han", "han-latin"),
                ("g1", "revised-romanization", "hangul-latin"),
            ]
        );
    }

    #[test]
    fn refuses_bad_files() {
        assert!(parse_samples("").is_err());
        assert!(parse_samples("id\tlang\tscript\ttext\n").is_err());
        assert!(parse_samples("id\tscript\tlang\ttext\nx\tLatn\ten\tElm St\n").is_err());
        assert!(parse_samples("id\tscript\tlang\ttext\nx\tCyrl\tru\n").is_err());
        assert!(parse_samples("id\tscript\tlang\ttext\nx\tCyrl\tru\t \n").is_err());
        assert!(parse_samples("id\tscript\tlang\ttext\nx\tCyrl\tru\tа\nx\tCyrl\tru\tб\n").is_err());
    }

    #[test]
    fn every_script_with_a_route_has_a_libpostal_match() {
        for script in Script::ALL {
            // Han has a route only for Chinese.
            let language = if script == Script::Han { "zh" } else { "und" };
            assert_eq!(
                route(script, Some(language), None).is_some(),
                libpostal_transform(script, language, "テスト").is_some(),
                "{script}"
            );
        }
    }
}
