//! ICU4X's transliterator, which is still experimental, behind types of our
//! own: callers never see an ICU4X type.

use icu_experimental::transliterate::Transliterator as IcuTransliterator;
use icu_locale_core::Locale;

/// Errors from building a transliterator.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The transform ID is not a valid BCP 47 locale with a `-t-` extension.
    #[error("invalid transform ID {id:?}: {source}")]
    InvalidId {
        /// The ID as given.
        id: String,
        /// Why it did not parse.
        #[source]
        source: icu_locale_core::ParseError,
    },
    /// The compiled-in data has no transliterator with this ID, or it is one
    /// that may only be used inside other transliterators.
    #[error("no transliterator for {id:?}: {reason}")]
    Unavailable {
        /// The ID as given.
        id: String,
        /// ICU4X's explanation.
        reason: String,
    },
}

/// The transliterator behind [`Transliterator`] and its version, for
/// reports. `icu_experimental` is pinned exactly in the workspace manifest.
pub const ICU4X: &str = "icu_experimental 0.7.0 (ICU4X 2.4 data, CLDR rules)";

/// A transliterator to Latin built from ICU4X's compiled-in CLDR rules.
///
/// Building one takes microseconds, but it is neither `Send` nor `Sync`
/// (ICU4X keeps trait objects without those bounds inside), so each thread
/// builds its own.
#[derive(Debug)]
pub struct Transliterator {
    id: String,
    inner: IcuTransliterator,
}

impl Transliterator {
    /// Builds the transliterator named by a BCP 47 transform ID.
    pub fn new(id: &str) -> Result<Self, Error> {
        let locale = Locale::try_from_str(id).map_err(|source| Error::InvalidId {
            id: id.to_owned(),
            source,
        })?;
        let inner = IcuTransliterator::try_new(&locale).map_err(|e| Error::Unavailable {
            id: id.to_owned(),
            reason: e.to_string(),
        })?;
        Ok(Self {
            id: id.to_owned(),
            inner,
        })
    }

    /// The transform ID this transliterator was built from.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Transliterates `input`. Text the rules do not cover is left as it is.
    pub fn transliterate(&self, input: &str) -> String {
        self.inner.transliterate(input.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transliterates_cyrillic() {
        let t = Transliterator::new("ru-Latn-t-ru-m0-bgn").unwrap();
        assert_eq!(t.id(), "ru-Latn-t-ru-m0-bgn");
        assert_eq!(t.transliterate("Москва"), "Moskva");
    }

    #[test]
    fn rejects_bad_and_missing_ids() {
        assert!(matches!(
            Transliterator::new("not a locale"),
            Err(Error::InvalidId { .. })
        ));
        assert!(matches!(
            Transliterator::new("und-Latn-t-und-thai"),
            Err(Error::Unavailable { .. })
        ));
    }
}
