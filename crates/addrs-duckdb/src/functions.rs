//! Phase 0 scalar functions: one VARCHAR return and one STRUCT return.

use std::error::Error;

use duckdb::Connection;
use duckdb::core::{DataChunkHandle, Inserter, LogicalTypeHandle, LogicalTypeId};
use duckdb::ffi::duckdb_string_t;
use duckdb::types::DuckString;
use duckdb::vscalar::{ScalarFunctionSignature, VScalar};
use duckdb::vtab::arrow::WritableVector;

/// Registers every scalar function on `connection`.
pub(crate) fn register(connection: &Connection) -> duckdb::Result<()> {
    connection.register_scalar_function::<Hello>("addrs_hello")?;
    connection.register_scalar_function::<HelloStruct>("addrs_hello_struct")?;
    Ok(())
}

fn varchar() -> LogicalTypeHandle {
    LogicalTypeHandle::from(LogicalTypeId::Varchar)
}

/// Reads row `row` of a VARCHAR column, or `None` when it is NULL.
///
/// # Safety
///
/// `strings` must be the data of the flat vector `column`, covering `row`.
unsafe fn read_varchar(
    column: &duckdb::core::FlatVector<'_>,
    strings: &[duckdb_string_t],
    row: usize,
) -> Option<String> {
    if column.row_is_null(row as u64) {
        return None;
    }
    let mut raw = strings[row];
    Some(DuckString::new(&mut raw).as_str().into_owned())
}

/// `addrs_hello(VARCHAR) -> VARCHAR`: returns `Hello, <input>`.
struct Hello;

impl VScalar for Hello {
    type State = ();

    fn invoke(
        _: &Self::State,
        input: &mut DataChunkHandle,
        output: &mut dyn WritableVector,
    ) -> Result<(), Box<dyn Error>> {
        let rows = input.len();
        let column = input.flat_vector(0);
        // SAFETY: column 0 is VARCHAR (the only signature) with `rows` rows.
        let strings = unsafe { column.as_slice_with_len::<duckdb_string_t>(rows) };
        let mut out = output.flat_vector();
        for row in 0..rows {
            // SAFETY: `strings` is column 0's data and `row < rows`.
            match unsafe { read_varchar(&column, strings, row) } {
                Some(text) => out.insert(row, format!("Hello, {text}").as_str()),
                None => out.set_null(row),
            }
        }
        Ok(())
    }

    fn signatures() -> Vec<ScalarFunctionSignature> {
        vec![ScalarFunctionSignature::exact(vec![varchar()], varchar())]
    }
}

/// `addrs_hello_struct(VARCHAR) -> STRUCT(house_number VARCHAR, road VARCHAR,
/// confidence DOUBLE)`.
///
/// A stand-in with the shape of the future `addrs_parse`: label fields plus a
/// confidence. A leading run of ASCII digits becomes `house_number` and the
/// rest `road`; there is no real parsing here.
struct HelloStruct;

/// Field order of the returned STRUCT.
const HOUSE_NUMBER: usize = 0;
const ROAD: usize = 1;
const CONFIDENCE: usize = 2;

/// The split `addrs_hello_struct` returns for one input.
#[derive(Debug, PartialEq)]
struct Split<'a> {
    house_number: Option<&'a str>,
    road: Option<&'a str>,
    confidence: f64,
}

fn split(address: &str) -> Split<'_> {
    let address = address.trim();
    if let Some((first, rest)) = address.split_once(char::is_whitespace) {
        let rest = rest.trim_start();
        if !first.is_empty() && first.bytes().all(|b| b.is_ascii_digit()) && !rest.is_empty() {
            return Split {
                house_number: Some(first),
                road: Some(rest),
                confidence: 0.9,
            };
        }
    }
    Split {
        house_number: None,
        road: (!address.is_empty()).then_some(address),
        confidence: 0.5,
    }
}

impl VScalar for HelloStruct {
    type State = ();

    fn invoke(
        _: &Self::State,
        input: &mut DataChunkHandle,
        output: &mut dyn WritableVector,
    ) -> Result<(), Box<dyn Error>> {
        let rows = input.len();
        let column = input.flat_vector(0);
        // SAFETY: column 0 is VARCHAR (the only signature) with `rows` rows.
        let strings = unsafe { column.as_slice_with_len::<duckdb_string_t>(rows) };

        let mut result = output.struct_vector();
        let mut house_number = result.child(HOUSE_NUMBER, rows);
        let mut road = result.child(ROAD, rows);
        let mut confidence = result.child(CONFIDENCE, rows);
        // SAFETY: the CONFIDENCE field is DOUBLE and has room for `rows` rows.
        let confidence_values = unsafe { confidence.as_mut_slice_with_len::<f64>(rows) };

        for (row, confidence_value) in confidence_values.iter_mut().enumerate() {
            // SAFETY: `strings` is column 0's data and `row < rows`.
            let Some(address) = (unsafe { read_varchar(&column, strings, row) }) else {
                result.set_null(row);
                continue;
            };
            let parts = split(&address);
            match parts.house_number {
                Some(value) => house_number.insert(row, value),
                None => house_number.set_null(row),
            }
            match parts.road {
                Some(value) => road.insert(row, value),
                None => road.set_null(row),
            }
            *confidence_value = parts.confidence;
        }
        Ok(())
    }

    fn signatures() -> Vec<ScalarFunctionSignature> {
        let fields = [
            ("house_number", varchar()),
            ("road", varchar()),
            ("confidence", LogicalTypeHandle::from(LogicalTypeId::Double)),
        ];
        vec![ScalarFunctionSignature::exact(
            vec![varchar()],
            LogicalTypeHandle::struct_type(&fields),
        )]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_takes_leading_digits_as_house_number() {
        assert_eq!(
            split("10 Downing Street"),
            Split {
                house_number: Some("10"),
                road: Some("Downing Street"),
                confidence: 0.9
            }
        );
    }

    #[test]
    fn split_without_house_number_keeps_everything_as_road() {
        assert_eq!(
            split("  Baker Street "),
            Split {
                house_number: None,
                road: Some("Baker Street"),
                confidence: 0.5
            }
        );
        assert_eq!(
            split("221B Baker Street"),
            Split {
                house_number: None,
                road: Some("221B Baker Street"),
                confidence: 0.5
            }
        );
        assert_eq!(
            split("42"),
            Split {
                house_number: None,
                road: Some("42"),
                confidence: 0.5
            }
        );
    }

    #[test]
    fn split_of_blank_input_has_no_fields() {
        assert_eq!(
            split("   "),
            Split {
                house_number: None,
                road: None,
                confidence: 0.5
            }
        );
    }
}
