//! The Parquet export (`docs/spec/dictionaries.md`, "Parquet export").

use std::sync::Arc;

use arrow::array::{ArrayRef, BooleanArray, ListArray, RecordBatch, StringArray, StructArray};
use arrow::buffer::OffsetBuffer;
use arrow::datatypes::{DataType, Field, Fields, Schema, SchemaRef};
use parquet::arrow::ArrowWriter;
use parquet::basic::{Compression, ZstdLevel};
use parquet::errors::Result;
use parquet::file::properties::{EnabledStatistics, WriterProperties, WriterVersion};

use crate::ALL;
use crate::dictionary::{DictionaryFile, Entry};
use crate::read::match_form;

/// Rows per batch and per row group, and the settings of `properties`: those
/// of the "Byte-identical outputs" section of `docs/spec/manifest.md`. Page
/// boundaries depend on the size of the batches.
const BATCH_ROWS: usize = 8_192;
const ROW_GROUP_ROWS: usize = 1_048_576;
const ZSTD_LEVEL: i32 = 3;
const PAGE_BYTES: usize = 1_048_576;
const PAGE_ROWS: usize = 20_000;
const WRITE_BATCH_ROWS: usize = 1_024;
const TRUNCATED_BYTES: usize = 64;
const CREATED_BY: &str = "addrs-dict";

struct Row<'a> {
    file: &'a DictionaryFile,
    entry: &'a Entry,
    phrase: &'a str,
    is_canonical: bool,
}

fn reference_fields() -> Fields {
    ["language", "category", "canonical"]
        .map(|name| Field::new(name, DataType::Utf8, false))
        .into_iter()
        .collect()
}

fn item(data_type: DataType) -> Arc<Field> {
    Arc::new(Field::new("item", data_type, false))
}

fn schema() -> SchemaRef {
    let references = DataType::List(item(DataType::Struct(reference_fields())));
    let fields = [
        ("language", DataType::Utf8),
        ("category", DataType::Utf8),
        ("canonical", DataType::Utf8),
        ("phrase", DataType::Utf8),
        ("is_canonical", DataType::Boolean),
        ("match_form", DataType::Utf8),
        ("also_literal", DataType::Boolean),
        ("ambiguous_with", references),
        ("sources", DataType::List(item(DataType::Utf8))),
        ("license", DataType::Utf8),
        ("file", DataType::Utf8),
    ]
    .map(|(name, data_type)| Field::new(name, data_type, false));
    Arc::new(Schema::new(Vec::from(fields)))
}

/// Every setting that decides the bytes, so that a new default in the
/// `parquet` crate changes nothing.
fn properties() -> Result<WriterProperties> {
    Ok(WriterProperties::builder()
        .set_writer_version(WriterVersion::PARQUET_1_0)
        .set_created_by(CREATED_BY.to_owned())
        .set_compression(Compression::ZSTD(ZstdLevel::try_new(ZSTD_LEVEL)?))
        .set_dictionary_enabled(true)
        .set_dictionary_page_size_limit(PAGE_BYTES)
        .set_data_page_size_limit(PAGE_BYTES)
        .set_data_page_row_count_limit(PAGE_ROWS)
        .set_write_batch_size(WRITE_BATCH_ROWS)
        .set_max_row_group_row_count(Some(ROW_GROUP_ROWS))
        .set_max_row_group_bytes(None)
        .set_statistics_enabled(EnabledStatistics::Page)
        .set_statistics_truncate_length(Some(TRUNCATED_BYTES))
        .set_column_index_truncate_length(Some(TRUNCATED_BYTES))
        .set_write_page_header_statistics(false)
        .set_offset_index_disabled(false)
        .set_bloom_filter_enabled(false)
        .set_coerce_types(false)
        .set_write_row_group_number_distinct_values(false)
        .set_write_path_in_schema(true)
        .set_content_defined_chunking(None)
        .build())
}

/// One row per phrase of every entry: `files`, sorted by path, then the
/// entries and phrases as they are in the file.
pub(crate) fn write(files: &[&DictionaryFile]) -> Result<Vec<u8>> {
    let rows: Vec<Row<'_>> = files
        .iter()
        .flat_map(|&file| file.entries.iter().map(move |entry| (file, entry)))
        .flat_map(|(file, entry)| {
            // The canonical form is the first phrase.
            let is_canonical = std::iter::once(true).chain(std::iter::repeat(false));
            entry
                .phrases()
                .zip(is_canonical)
                .map(move |(phrase, is_canonical)| Row {
                    file,
                    entry,
                    phrase,
                    is_canonical,
                })
        })
        .collect();
    let mut bytes = Vec::new();
    let mut writer = ArrowWriter::try_new(&mut bytes, schema(), Some(properties()?))?;
    // ROW_GROUP_ROWS is a multiple of BATCH_ROWS, so batches start with each
    // row group.
    for rows in rows.chunks(BATCH_ROWS) {
        writer.write(&to_batch(rows)?)?;
    }
    writer.close()?;
    Ok(bytes)
}

fn to_batch(rows: &[Row<'_>]) -> Result<RecordBatch> {
    let strings = |value: fn(&Row<'_>) -> String| -> ArrayRef {
        Arc::new(StringArray::from_iter_values(rows.iter().map(value)))
    };
    let flags = |value: fn(&Row<'_>) -> bool| -> ArrayRef {
        Arc::new(BooleanArray::from_iter(
            rows.iter().map(|row| Some(value(row))),
        ))
    };

    let references = || {
        rows.iter().flat_map(|row| {
            let references = row.entry.ambiguous_with.iter();
            references.map(move |reference| (row, reference))
        })
    };
    let languages = references().map(|(row, reference)| match reference.in_all {
        true => ALL,
        false => &row.file.directory,
    });
    let references = StructArray::try_new(
        reference_fields(),
        vec![
            Arc::new(StringArray::from_iter_values(languages)),
            Arc::new(StringArray::from_iter_values(
                references().map(|(_, reference)| reference.category.as_str()),
            )),
            Arc::new(StringArray::from_iter_values(
                references().map(|(_, reference)| &reference.canonical),
            )),
        ],
        None,
    )?;
    let references = ListArray::try_new(
        item(DataType::Struct(reference_fields())),
        OffsetBuffer::from_lengths(rows.iter().map(|row| row.entry.ambiguous_with.len())),
        Arc::new(references),
        None,
    )?;
    let sources = rows.iter().flat_map(|row| &row.file.meta.sources);
    let sources = ListArray::try_new(
        item(DataType::Utf8),
        OffsetBuffer::from_lengths(rows.iter().map(|row| row.file.meta.sources.len())),
        Arc::new(StringArray::from_iter_values(sources.map(|s| s.as_str()))),
        None,
    )?;

    let columns = vec![
        strings(|row| row.file.directory.clone()),
        strings(|row| row.file.category.as_str().to_owned()),
        strings(|row| row.entry.canonical.clone()),
        strings(|row| row.phrase.to_owned()),
        flags(|row| row.is_canonical),
        strings(|row| match_form(row.phrase)),
        flags(|row| row.entry.also_literal.iter().any(|l| l == row.phrase)),
        Arc::new(references),
        Arc::new(sources),
        strings(|row| row.file.meta.license.clone()),
        strings(|row| row.file.path.clone()),
    ];
    Ok(RecordBatch::try_new(schema(), columns)?)
}
