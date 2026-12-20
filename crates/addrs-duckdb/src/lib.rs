//! DuckDB extension for addrs.
//!
//! Built on DuckDB's stable v1 C extension API through the `duckdb` crate's
//! `loadable-extension` feature. `cargo build` produces a plain shared library;
//! `make debug` (see the crate's Makefile) appends the metadata footer DuckDB
//! needs and writes `build/debug/addrs.duckdb_extension`.
//!
//! The functions here are the Phase 0 go/no-go check (issue #2): they prove that
//! scalar functions, STRUCT returns and an extension setting work from Rust.
//! They are replaced by the real functions once the parser exists.

mod functions;
mod settings;

use std::error::Error;
use std::ffi::{CStr, CString};
use std::panic::{AssertUnwindSafe, catch_unwind};

use duckdb::Connection;
use duckdb::ffi;

/// The v1 C API version the extension asks DuckDB for.
///
/// DuckDB 2.0.1's v1 API struct has no unstable entries; everything the
/// `duckdb` crate binds is stable as of v1.5.6 (extension settings included).
/// Asking for that version means DuckDB refuses to load the extension on a
/// host too old to provide every function pointer, instead of handing out a
/// shorter struct. The Makefile passes the same value as
/// `TARGET_DUCKDB_VERSION`, which also goes into the metadata footer.
const C_API_VERSION: &str = match option_env!("DUCKDB_EXTENSION_MIN_DUCKDB_VERSION") {
    Some(version) => version,
    None => "v1.5.6",
};

/// Entry point DuckDB calls on `LOAD addrs`. The name is `<extension>_init_c_api`.
///
/// # Safety
///
/// Called by DuckDB with valid `info` and `access` pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn addrs_init_c_api(
    info: ffi::duckdb_extension_info,
    access: *const ffi::duckdb_extension_access,
) -> bool {
    // A panic must not unwind into DuckDB: report it as a load error instead.
    // SAFETY: DuckDB passes valid pointers for the duration of this call.
    let result = catch_unwind(AssertUnwindSafe(|| unsafe { init(info, access) }));
    let message = match result {
        Ok(Ok(loaded)) => return loaded,
        Ok(Err(error)) => error.to_string(),
        Err(_) => "addrs: extension initialization panicked".to_owned(),
    };
    // SAFETY: as above.
    unsafe { report_error(info, access, &message) };
    false
}

/// Fetches the API struct, then registers the setting and the functions.
///
/// Returns `Ok(false)` when DuckDB already knows why loading failed (for
/// example, the host's C API is older than [`C_API_VERSION`]).
unsafe fn init(
    info: ffi::duckdb_extension_info,
    access: *const ffi::duckdb_extension_access,
) -> Result<bool, Box<dyn Error>> {
    // SAFETY: `access` is valid for this call (DuckDB's contract).
    unsafe {
        if !ffi::duckdb_rs_extension_api_init(info, access, C_API_VERSION)? {
            return Ok(false);
        }
        let get_database = (*access)
            .get_database
            .ok_or("addrs: DuckDB passed no get_database function")?;
        let db_ptr = get_database(info);
        if db_ptr.is_null() {
            return Ok(false);
        }
        let db = *db_ptr;

        settings::register(db)?;

        // The connection does not own the database: dropping it leaves the
        // database open.
        let connection = Connection::open_from_raw(db.cast())?;
        functions::register(&connection)?;
    }
    Ok(true)
}

/// Hands an error message to DuckDB, which shows it as the `LOAD` error.
unsafe fn report_error(
    info: ffi::duckdb_extension_info,
    access: *const ffi::duckdb_extension_access,
    message: &str,
) {
    const FALLBACK: &CStr = c"addrs: extension initialization failed";
    // SAFETY: `access` is valid for this call (DuckDB's contract).
    let Some(set_error) = (unsafe { (*access).set_error }) else {
        return;
    };
    let message = CString::new(message).unwrap_or_else(|_| FALLBACK.to_owned());
    // SAFETY: `message` outlives the call; DuckDB copies it.
    unsafe { set_error(info, message.as_ptr()) };
}
