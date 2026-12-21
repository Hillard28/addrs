//! The libpostal binding: the declarations this crate uses from
//! `libpostal.h` (libpostal 1.1.x), and a small safe wrapper. This is the
//! only module of `addrs-eval` allowed `unsafe` code (decision log:
//! "Evaluation data: pinned downloads, licenses as stated, libpostal
//! through one unsafe module").
//!
//! libpostal keeps its models in process-global state, so only one
//! [`Libpostal`] may ever exist in a process; a second `load` is refused.

#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char};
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

#[link(name = "postal")]
unsafe extern "C" {
    fn libpostal_setup_datadir(datadir: *mut c_char) -> bool;
    fn libpostal_setup_parser_datadir(datadir: *mut c_char) -> bool;
    fn libpostal_teardown();
    fn libpostal_teardown_parser();
    fn libpostal_get_address_parser_default_options() -> RawOptions;
    fn libpostal_parse_address(address: *mut c_char, options: RawOptions) -> *mut RawResponse;
    fn libpostal_address_parser_response_destroy(response: *mut RawResponse);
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
}

/// libpostal set up for parsing from one data folder. Not `Send` or
/// `Sync`: libpostal's parser is used from one thread.
pub struct Libpostal {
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
        if !unsafe { libpostal_setup_parser_datadir(dir.as_ptr().cast_mut()) } {
            // SAFETY: the base modules were set up just above.
            unsafe { libpostal_teardown() };
            return Err(LoadError::Parser(shown));
        }
        Ok(Self {
            _not_send: PhantomData,
        })
    }

    /// Parses one address.
    pub fn parse(&self, address: &str) -> Result<Parsed, ParseError> {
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
}

impl Drop for Libpostal {
    fn drop(&mut self) {
        // SAFETY: both modules were set up in `load`; `LOADED` stays set, so
        // they are never set up again in this process.
        unsafe {
            libpostal_teardown_parser();
            libpostal_teardown();
        }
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
