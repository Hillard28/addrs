//! Extension settings (`SET addrs_model_path = '…'`).
//!
//! The `duckdb` crate does not wrap DuckDB's config-option functions (stable
//! since C API v1.5.6), so this module calls them directly. It is the only
//! place the extension touches them.

use std::ffi::CStr;
use std::ptr;

use duckdb::ffi;

/// Name of the setting that points the extension at a model directory.
pub(crate) const MODEL_PATH: &CStr = c"addrs_model_path";

const MODEL_PATH_DESCRIPTION: &CStr = c"Directory of the addrs model to load (empty: not set)";

/// Registers every extension setting on `db`.
pub(crate) unsafe fn register(db: ffi::duckdb_database) -> Result<(), String> {
    // SAFETY: `db` is the live database DuckDB handed to the entry point.
    unsafe {
        register_varchar(
            db,
            MODEL_PATH,
            MODEL_PATH_DESCRIPTION,
            c"",
            ffi::duckdb_config_option_scope_DUCKDB_CONFIG_OPTION_SCOPE_GLOBAL,
        )
    }
}

/// Registers one VARCHAR setting with a default value and default scope.
///
/// Registration needs a connection; a short-lived one is opened and closed
/// here, which leaves the setting registered on the database.
unsafe fn register_varchar(
    db: ffi::duckdb_database,
    name: &CStr,
    description: &CStr,
    default: &CStr,
    scope: ffi::duckdb_config_option_scope,
) -> Result<(), String> {
    let setting = name.to_string_lossy();
    // SAFETY: every handle created here is destroyed before returning, and
    // every pointer passed in is valid for the duration of its call.
    unsafe {
        let mut connection: ffi::duckdb_connection = ptr::null_mut();
        if ffi::duckdb_connect(db, &mut connection) != ffi::DuckDBSuccess {
            return Err(format!(
                "addrs: cannot connect to register setting {setting}"
            ));
        }

        let mut option = ffi::duckdb_create_config_option();
        ffi::duckdb_config_option_set_name(option, name.as_ptr());
        ffi::duckdb_config_option_set_description(option, description.as_ptr());

        let mut varchar = ffi::duckdb_create_logical_type(ffi::DUCKDB_TYPE_DUCKDB_TYPE_VARCHAR);
        ffi::duckdb_config_option_set_type(option, varchar);
        ffi::duckdb_destroy_logical_type(&mut varchar);

        let mut default_value = ffi::duckdb_create_varchar(default.as_ptr());
        ffi::duckdb_config_option_set_default_value(option, default_value);
        ffi::duckdb_destroy_value(&mut default_value);

        ffi::duckdb_config_option_set_default_scope(option, scope);

        let state = ffi::duckdb_register_config_option(connection, option);
        ffi::duckdb_destroy_config_option(&mut option);
        ffi::duckdb_disconnect(&mut connection);

        if state == ffi::DuckDBSuccess {
            Ok(())
        } else {
            Err(format!(
                "addrs: DuckDB refused to register setting {setting}"
            ))
        }
    }
}
