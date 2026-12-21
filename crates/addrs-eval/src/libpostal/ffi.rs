//! The libpostal binding: the declarations this crate uses from
//! `libpostal.h` (libpostal 1.1.x), one internal function, and a small safe
//! wrapper. This is the only module of `addrs-eval` allowed `unsafe` code
//! (decision log: "Evaluation data: pinned downloads, licenses as stated,
//! libpostal through one unsafe module").
//!
//! libpostal keeps its models in process-global state, so only one
//! [`Libpostal`] may ever exist in a process; a second load is refused.
//!
//! `transliterate` is not in `libpostal.h`: libpostal's public API runs
//! transliteration only inside expansion (`LIBPOSTAL_NORMALIZE_STRING_TRANSLITERATE`
//! is accepted by `libpostal_normalize_string` but never read). The library
//! exports the symbol all the same, so it is declared here with the
//! signature from libpostal's source at the recorded commit, and the worker
//! checks a known output before timing anything (decision log:
//! "Transliteration speed against libpostal").

#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_void};
use std::marker::PhantomData;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// `libpostal_address_parser_response_t`.
#[repr(C)]
struct RawResponse {
    num_components: usize,
    components: *mut *mut c_char,
    labels: *mut *mut c_char,
}

/// `libpostal_address_parser_options_t`.
#[repr(C)]
#[derive(Clone, Copy)]
struct RawOptions {
    language: *mut c_char,
    country: *mut c_char,
}

/// `libpostal_normalize_options_t`, as declared in `libpostal.h`
/// (include/libpostal/libpostal.h:110 at commit 25099c50).
#[repr(C)]
#[derive(Clone, Copy)]
struct RawNormalizeOptions {
    languages: *mut *mut c_char,
    num_languages: usize,
    address_components: u16,
    latin_ascii: bool,
    transliterate: bool,
    strip_accents: bool,
    decompose: bool,
    lowercase: bool,
    trim_string: bool,
    drop_parentheticals: bool,
    replace_numeric_hyphens: bool,
    delete_numeric_hyphens: bool,
    split_alpha_from_numeric: bool,
    replace_word_hyphens: bool,
    delete_word_hyphens: bool,
    delete_final_periods: bool,
    delete_acronym_periods: bool,
    drop_english_possessives: bool,
    delete_apostrophes: bool,
    expand_numex: bool,
    roman_numerals: bool,
}

#[link(name = "postal")]
unsafe extern "C" {
    // include/libpostal/libpostal.h:138, 140 and 143 at commit 25099c50.
    fn libpostal_get_default_options() -> RawNormalizeOptions;
    fn libpostal_expand_address(
        input: *mut c_char,
        options: RawNormalizeOptions,
        n: *mut usize,
    ) -> *mut *mut c_char;
    fn libpostal_expansion_array_destroy(expansions: *mut *mut c_char, n: usize);
    // Not in libpostal.h. Copied from src/transliterate.h:154 at commit
    // 25099c506612b34b23b1bfe286ca6321fcf06f35:
    //     char *transliterate(char *trans_name, char *str, size_t len);
    // Returns a new string from malloc (freed with `free`), or NULL when the
    // transliterator is unknown or the module is not set up. Neither
    // argument is written to: `str` is copied with strndup, and `trans_name`
    // only when it is not lowercase.
    fn transliterate(trans_name: *mut c_char, str: *mut c_char, len: usize) -> *mut c_char;
    fn libpostal_setup_datadir(datadir: *mut c_char) -> bool;
    fn libpostal_setup_parser_datadir(datadir: *mut c_char) -> bool;
    fn libpostal_teardown();
    fn libpostal_teardown_parser();
    fn libpostal_get_address_parser_default_options() -> RawOptions;
    fn libpostal_parse_address(address: *mut c_char, options: RawOptions) -> *mut RawResponse;
    fn libpostal_address_parser_response_destroy(response: *mut RawResponse);
}

// The C library's `free`, for the strings `transliterate` returns. libpostal
// allocates them with the same C library's malloc.
unsafe extern "C" {
    fn free(ptr: *mut c_void);
}

/// Whether this process has set libpostal up. Never reset.
static LOADED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("libpostal was already set up in this process")]
    AlreadyLoaded,
    #[error("the data folder path is not valid UTF-8 or holds a NUL character")]
    BadPath,
    #[error("libpostal could not load its base data (transliteration, numex, expansions) from {0}")]
    BaseData(String),
    #[error("libpostal could not load the address parser from {0}/address_parser")]
    Parser(String),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("the address holds a NUL character")]
    Nul,
    #[error("libpostal returned no response")]
    NoResponse,
    #[error("libpostal returned a null label or part")]
    NullComponent,
    #[error("libpostal was set up without its address parser")]
    NoParser,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransliterateError {
    #[error("the text or transform name holds a NUL character")]
    Nul,
    #[error("libpostal has no transliterator named {0:?}")]
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExpandError {
    #[error("the text or language holds a NUL character")]
    Nul,
    #[error("libpostal returned no expansions")]
    NoResponse,
    #[error("libpostal returned a null expansion")]
    NullExpansion,
}

/// libpostal set up from one data folder: its base data (transliteration,
/// numex, expansions), and the address parser unless loaded with
/// [`Libpostal::load_base`]. Not `Send` or `Sync`: libpostal is used from
/// one thread.
pub struct Libpostal {
    parser: bool,
    _not_send: PhantomData<*mut ()>,
}

/// One parse: the parts as `(label, text)`, and the time inside
/// `libpostal_parse_address`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub components: Vec<(String, String)>,
    pub elapsed: Duration,
}

impl Libpostal {
    /// Sets libpostal up for parsing from `data_dir` (its base data and
    /// `address_parser/`). Check the folder with
    /// [`check_data_dir`](super::check_data_dir) first: libpostal is never
    /// allowed its compiled-in data folder.
    pub fn load(data_dir: &Path) -> Result<Self, LoadError> {
        Self::setup(data_dir, true)
    }

    /// Sets up only libpostal's base data from `data_dir`: enough for
    /// transliteration and for expansion with a language given (the language
    /// classifier is not loaded). [`parse`](Self::parse) is refused.
    pub fn load_base(data_dir: &Path) -> Result<Self, LoadError> {
        Self::setup(data_dir, false)
    }

    fn setup(data_dir: &Path, parser: bool) -> Result<Self, LoadError> {
        if LOADED.swap(true, Ordering::SeqCst) {
            return Err(LoadError::AlreadyLoaded);
        }
        let shown = data_dir.display().to_string();
        let dir = data_dir
            .to_str()
            .and_then(|s| CString::new(s).ok())
            .ok_or(LoadError::BadPath)?;
        // SAFETY: `dir` is a NUL-terminated string that outlives the call;
        // libpostal only reads it (it joins it into new paths).
        if !unsafe { libpostal_setup_datadir(dir.as_ptr().cast_mut()) } {
            return Err(LoadError::BaseData(shown));
        }
        // SAFETY: as above.
        if parser && !unsafe { libpostal_setup_parser_datadir(dir.as_ptr().cast_mut()) } {
            // SAFETY: the base modules were set up just above.
            unsafe { libpostal_teardown() };
            return Err(LoadError::Parser(shown));
        }
        Ok(Self {
            parser,
            _not_send: PhantomData,
        })
    }

    /// Parses one address.
    pub fn parse(&self, address: &str) -> Result<Parsed, ParseError> {
        if !self.parser {
            return Err(ParseError::NoParser);
        }
        let address = CString::new(address).map_err(|_| ParseError::Nul)?;
        // SAFETY: plain function returning a struct by value; the parser is
        // set up because `self` exists.
        let options = unsafe { libpostal_get_address_parser_default_options() };
        let start = Instant::now();
        // SAFETY: `address` is NUL-terminated and outlives the call;
        // libpostal reads it and returns a new response or null.
        let response = unsafe { libpostal_parse_address(address.as_ptr().cast_mut(), options) };
        let elapsed = start.elapsed();
        if response.is_null() {
            return Err(ParseError::NoResponse);
        }
        let response = Response(response);
        let components = response.components()?;
        Ok(Parsed {
            components,
            elapsed,
        })
    }

    /// Runs libpostal's transliterator `name` (for example
    /// `russian-latin-bgn`) on `input` and returns its output.
    pub fn transliterate(&self, name: &str, input: &str) -> Result<String, TransliterateError> {
        let c_name = CString::new(name).map_err(|_| TransliterateError::Nul)?;
        let c_input = CString::new(input).map_err(|_| TransliterateError::Nul)?;
        let out = self.transliterate_raw(&c_name, &c_input);
        if out.is_null() {
            return Err(TransliterateError::Unknown(name.to_owned()));
        }
        // SAFETY: a non-null result is a NUL-terminated string from malloc;
        // it is copied out, then freed exactly once.
        let text = unsafe { CStr::from_ptr(out) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: as above.
        unsafe { free(out.cast()) };
        Ok(text)
    }

    /// Runs libpostal's transliterator `name` on `input` and frees the
    /// output unread, for timing: the cost is libpostal's alone. Returns
    /// whether libpostal produced an output.
    pub fn transliterate_discard(&self, name: &CStr, input: &CStr) -> bool {
        let out = self.transliterate_raw(name, input);
        if out.is_null() {
            return false;
        }
        // SAFETY: a non-null result came from malloc and is freed once.
        unsafe { free(out.cast()) };
        true
    }

    fn transliterate_raw(&self, name: &CStr, input: &CStr) -> *mut c_char {
        // SAFETY: both strings are NUL-terminated and outlive the call;
        // libpostal reads them without writing (see the declaration). The
        // transliteration module is set up because `self` exists. `len` is
        // the input's length in bytes without the NUL.
        unsafe {
            transliterate(
                name.as_ptr().cast_mut(),
                input.as_ptr().cast_mut(),
                input.to_bytes().len(),
            )
        }
    }

    /// Expands `input` with libpostal's default options and `language`
    /// given (so the language classifier is not used).
    pub fn expand(&self, input: &str, language: &str) -> Result<Vec<String>, ExpandError> {
        let c_input = CString::new(input).map_err(|_| ExpandError::Nul)?;
        let c_language = CString::new(language).map_err(|_| ExpandError::Nul)?;
        let expansions = Expansions::new(&c_input, &c_language).ok_or(ExpandError::NoResponse)?;
        expansions.strings()
    }

    /// Expands `input` as [`expand`](Self::expand) does and frees the
    /// output unread, for timing. Returns the number of expansions, or
    /// `None` when libpostal returned nothing.
    pub fn expand_discard(&self, input: &CStr, language: &CStr) -> Option<usize> {
        Expansions::new(input, language).map(|e| e.len)
    }
}

impl Drop for Libpostal {
    fn drop(&mut self) {
        // SAFETY: the modules torn down here were set up in `setup`; `LOADED`
        // stays set, so they are never set up again in this process.
        unsafe {
            if self.parser {
                libpostal_teardown_parser();
            }
            libpostal_teardown();
        }
    }
}

/// Owns a non-null array of expansions and destroys it when dropped. Only
/// made through a [`Libpostal`], so the base modules are set up.
struct Expansions {
    ptr: *mut *mut c_char,
    len: usize,
}

impl Expansions {
    fn new(input: &CStr, language: &CStr) -> Option<Self> {
        let mut languages = [language.as_ptr().cast_mut()];
        // SAFETY: plain function returning a struct by value.
        let mut options = unsafe { libpostal_get_default_options() };
        options.languages = languages.as_mut_ptr();
        options.num_languages = 1;
        let mut len = 0usize;
        // SAFETY: `input` is NUL-terminated; `options.languages` points to
        // one NUL-terminated string; both outlive the call and libpostal only
        // reads them. `len` receives the array's length.
        let ptr = unsafe { libpostal_expand_address(input.as_ptr().cast_mut(), options, &mut len) };
        (!ptr.is_null()).then_some(Self { ptr, len })
    }

    fn strings(&self) -> Result<Vec<String>, ExpandError> {
        let mut out = Vec::with_capacity(self.len);
        for i in 0..self.len {
            // SAFETY: the array holds `len` entries.
            let s = unsafe { *self.ptr.add(i) };
            if s.is_null() {
                return Err(ExpandError::NullExpansion);
            }
            // SAFETY: NUL-terminated, alive until the array is destroyed.
            out.push(unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned());
        }
        Ok(out)
    }
}

impl Drop for Expansions {
    fn drop(&mut self) {
        // SAFETY: the array and its length came from
        // `libpostal_expand_address` and are destroyed exactly once.
        unsafe { libpostal_expansion_array_destroy(self.ptr, self.len) };
    }
}

/// Owns a non-null response and destroys it when dropped.
struct Response(*mut RawResponse);

impl Response {
    fn components(&self) -> Result<Vec<(String, String)>, ParseError> {
        // SAFETY: the pointer is non-null and points to a response libpostal
        // filled in; it lives until `self` is dropped.
        let raw = unsafe { &*self.0 };
        if raw.num_components == 0 {
            return Ok(Vec::new());
        }
        if raw.labels.is_null() || raw.components.is_null() {
            return Err(ParseError::NullComponent);
        }
        let mut out = Vec::with_capacity(raw.num_components);
        for i in 0..raw.num_components {
            // SAFETY: both arrays hold `num_components` entries.
            let (label, text) = unsafe { (*raw.labels.add(i), *raw.components.add(i)) };
            if label.is_null() || text.is_null() {
                return Err(ParseError::NullComponent);
            }
            // SAFETY: libpostal's strings are NUL-terminated and live until
            // the response is destroyed; they are copied out here.
            let (label, text) = unsafe { (CStr::from_ptr(label), CStr::from_ptr(text)) };
            out.push((
                label.to_string_lossy().into_owned(),
                text.to_string_lossy().into_owned(),
            ));
        }
        Ok(out)
    }
}

impl Drop for Response {
    fn drop(&mut self) {
        // SAFETY: the response came from `libpostal_parse_address` and is
        // destroyed exactly once.
        unsafe { libpostal_address_parser_response_destroy(self.0) };
    }
}
