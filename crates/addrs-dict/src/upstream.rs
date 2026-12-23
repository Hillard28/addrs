//! One libpostal commit for every converted file (L9).

use toml::de::DeTable;

use crate::layout::CONVERSION_SUMMARY;
use crate::problem::{Problem, Rule};
use crate::read::{Draft, is_commit};

/// The summary's field that names the commit.
const FIELD: &str = "libpostal_commit";

/// Compares the commits of `drafts`, sorted by path, with each other and with
/// `summary`, the bytes of the conversion summary.
///
/// The summary's commit is taken as the right one, or without a summary the
/// first file's.
pub(crate) fn check(drafts: &[Draft], summary: Option<&[u8]>, problems: &mut Vec<Problem>) {
    let mut report = |file: &str, line, message| {
        problems.push(Problem {
            file: file.to_owned(),
            line,
            rule: Rule::L9,
            entry: None,
            message,
        });
    };
    let summary = match summary.map(summary_commit) {
        Some(Ok(commit)) => Some((CONVERSION_SUMMARY.to_owned(), commit)),
        Some(Err(message)) => {
            report(CONVERSION_SUMMARY, None, message);
            None
        }
        None => None,
    };
    let mut files = drafts
        .iter()
        .filter_map(|draft| Some((&draft.file.path, draft.commit.as_ref()?)));
    let first = || files.next().map(|(path, (_, c))| (path.clone(), c.clone()));
    let Some((named_by, expected)) = summary.or_else(first) else {
        return;
    };
    for (path, (line, commit)) in files.filter(|(_, (_, commit))| *commit != expected) {
        let message = format!(
            "`upstream_commit` is {commit:?}, but {named_by} has {expected:?}; \
             every file must come from the same libpostal commit"
        );
        report(path, Some(*line), message);
    }
}

/// The commit in the conversion summary, or what is wrong with it.
fn summary_commit(bytes: &[u8]) -> Result<String, String> {
    let unreadable = |why: &str| format!("the libpostal commit can't be read: {why}");
    let text = std::str::from_utf8(bytes).map_err(|_| unreadable("not valid UTF-8"))?;
    let table = DeTable::parse(text).map_err(|err| unreadable(err.message()))?;
    let commit = table
        .get_ref()
        .get(FIELD)
        .and_then(|value| value.get_ref().as_str())
        .ok_or_else(|| unreadable(&format!("`{FIELD}` is missing or not a string")))?;
    if is_commit(commit) {
        Ok(commit.to_owned())
    } else {
        Err(format!(
            "`{FIELD}` {commit:?} is not 40 lowercase hexadecimal characters"
        ))
    }
}
