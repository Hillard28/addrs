//! `cargo xtask convert-libpostal-numbers`: converts libpostal's rules for
//! numbers written as words to TOML, once for each language
//! (`docs/spec/number-words.md`, "Converting libpostal's rules").

mod convert;
mod source;
#[cfg_attr(not(test), expect(dead_code, reason = "the checks are a test"))]
mod summary;
#[cfg(test)]
mod tests;

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail, ensure};

use self::convert::Rules;
use self::source::{SourceFile, UPSTREAM_DIR};
use self::summary::{FileRecord, Summary};
use crate::convert_dicts::{check_checkout, render};
use crate::eval_data::tools::hash_bytes;

/// The libpostal commit that is converted, the same as that of the dictionaries.
pub const COMMIT: &str = "25099c506612b34b23b1bfe286ca6321fcf06f35";
/// Where the number files are, from the workspace root.
pub const NUMBERS: &str = "crates/addrs-expand/numbers";

pub struct Options {
    /// The root of a libpostal checkout.
    pub libpostal_src: PathBuf,
    pub languages: Vec<String>,
    pub taplo_config: PathBuf,
    /// The folder of the number files.
    pub out_dir: PathBuf,
}

/// Converts the rules of each language, and adds them to the summary. Gives
/// their records.
pub fn run(options: &Options) -> anyhow::Result<Vec<FileRecord>> {
    check_checkout(&options.libpostal_src, COMMIT, UPSTREAM_DIR)?;
    render::check_taplo()?;
    let format = |text: &str| render::taplo(&options.taplo_config, text);
    write(
        &options.libpostal_src,
        &options.languages,
        &options.out_dir,
        &format,
    )
}

/// Everything after the checks of the checkout and of taplo. `format` lays out
/// a TOML file. Nothing is written if a language can't be converted.
fn write(
    libpostal: &Path,
    languages: &[String],
    out_dir: &Path,
    format: &dyn Fn(&str) -> anyhow::Result<String>,
) -> anyhow::Result<Vec<FileRecord>> {
    let mut summary = if out_dir.join(summary::FILE_NAME).exists() {
        Summary::load(out_dir)?
    } else {
        Summary {
            libpostal_commit: COMMIT.to_owned(),
            files: Vec::new(),
        }
    };
    ensure!(
        summary.libpostal_commit == COMMIT,
        "the files there are from another libpostal commit"
    );
    let mut outputs = Vec::new();
    let mut records = Vec::new();
    for language in languages {
        let output = format!("{language}.toml");
        if out_dir.join(&output).exists() || records.iter().any(|r: &FileRecord| r.output == output)
        {
            bail!("{output} is there already, and is edited by hand after the conversion");
        }
        let (rules, mut record) = convert_file(libpostal, language)?;
        let text = format(&render_rules(language, &rules))
            .with_context(|| format!("failed to format {output}"))?;
        record.output_sha256 = hash_bytes(text.as_bytes());
        records.push(record);
        outputs.push((output, text));
    }
    summary.files.extend(records.iter().cloned());
    summary.files.sort_by(|a, b| a.upstream.cmp(&b.upstream));
    let text = toml::to_string(&summary).context("failed to serialize the summary")?;
    outputs.push((summary::FILE_NAME.to_owned(), format(&text)?));

    fs::create_dir_all(out_dir)
        .with_context(|| format!("failed to create {}", out_dir.display()))?;
    for (name, text) in outputs {
        let path = out_dir.join(name);
        fs::write(&path, text).with_context(|| format!("failed to write {}", path.display()))?;
    }
    Ok(records)
}

/// The record has no hash yet.
fn convert_file(libpostal: &Path, language: &str) -> anyhow::Result<(Rules, FileRecord)> {
    let upstream = format!("{UPSTREAM_DIR}/{language}.yaml");
    let text = fs::read_to_string(libpostal.join(&upstream))
        .with_context(|| format!("failed to read {upstream}"))?;
    let convert = || convert::convert(language, &SourceFile::parse(&text)?);
    let (rules, record) = convert().with_context(|| format!("failed to convert {upstream}"))?;
    let record = FileRecord {
        upstream,
        output: format!("{language}.toml"),
        ..record
    };
    Ok((rules, record))
}

/// The text of a number file, valid but not formatted.
fn render_rules(language: &str, rules: &Rules) -> String {
    use render::{array, quote};

    let mut text = format!(
        "[meta]\nlanguage = {}\nsources = [\"libpostal\"]\nlicense = \"MIT\"\n\
         upstream_commit = {}\nupstream_files = {}\n",
        quote(language),
        quote(COMMIT),
        array([format!("{UPSTREAM_DIR}/{language}.yaml")]),
    );
    let list = |text: &mut String, name: &str, items: &[String]| {
        if !items.is_empty() {
            let _ = writeln!(text, "{name} = {}", array(items));
        }
    };
    for rule in &rules.rules {
        let _ = write!(
            text,
            "\n[[rule]]\nkind = {}\nvalue = {}\n",
            quote(&rule.kind),
            rule.value
        );
        list(&mut text, "words", &rule.words);
        if let Some(left) = &rule.left {
            let _ = writeln!(text, "left = {}", quote(left));
        }
        list(&mut text, "left_words", &rule.left_words);
        if let Some(right) = &rule.right {
            let _ = writeln!(text, "right = {}", quote(right));
        }
        list(&mut text, "right_words", &rule.right_words);
        if let Some(below) = rule.right_below {
            let _ = writeln!(text, "right_below = {below}");
        }
    }
    for ending in &rules.endings {
        text.push_str("\n[[ordinal_ending]]\n");
        if let Some(write) = &ending.write {
            let _ = writeln!(text, "write = {}", quote(write));
        }
        list(&mut text, "read", &ending.read);
        list(&mut text, "number_ends_with", &ending.number_ends_with);
        list(&mut text, "except", &ending.except);
    }
    text
}
