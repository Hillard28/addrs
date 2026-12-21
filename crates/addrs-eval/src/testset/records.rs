//! `records.zstd.parquet`: one row per record, ZSTD-compressed.

use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use addrs_core::Label;
use anyhow::{Context as _, bail};
use arrow::array::{
    Array, ArrayRef, AsArray as _, BooleanArray, ListArray, RecordBatch, StringArray, StructArray,
    UInt32Array,
};
use arrow::buffer::OffsetBuffer;
use arrow::datatypes::{DataType, Field, Fields, Schema, SchemaRef, UInt32Type};
use parquet::arrow::ArrowWriter;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::properties::WriterProperties;

use super::{Record, Span};

const ZSTD_LEVEL: i32 = 3;

fn span_fields() -> Fields {
    Fields::from(vec![
        Field::new("label", DataType::Utf8, false),
        Field::new("start", DataType::UInt32, false),
        Field::new("end", DataType::UInt32, false),
    ])
}

fn span_item() -> Arc<Field> {
    Arc::new(Field::new("item", DataType::Struct(span_fields()), false))
}

fn flag_item() -> Arc<Field> {
    Arc::new(Field::new("item", DataType::Utf8, false))
}

/// The Arrow schema of `records.zstd.parquet` (docs/spec/test-sets.md,
/// "Record format").
pub fn schema() -> SchemaRef {
    Arc::new(Schema::new(vec![
        Field::new("set_id", DataType::Utf8, false),
        Field::new("set_version", DataType::UInt32, false),
        Field::new("record_id", DataType::Utf8, false),
        Field::new("raw", DataType::Utf8, false),
        Field::new("spans", DataType::List(span_item()), false),
        Field::new("country", DataType::Utf8, true),
        Field::new("language", DataType::Utf8, true),
        Field::new("origin", DataType::Utf8, false),
        Field::new("license", DataType::Utf8, false),
        Field::new("publishable", DataType::Boolean, false),
        Field::new("flags", DataType::List(flag_item()), false),
    ]))
}

/// Writes records to Parquet bytes, in order. Every record is checked first.
pub fn write_records(records: &[Record]) -> anyhow::Result<Vec<u8>> {
    for record in records {
        record
            .check()
            .with_context(|| format!("record {}", record.record_id))?;
    }
    let batch = to_batch(records)?;
    let props = WriterProperties::builder()
        .set_compression(Compression::ZSTD(ZstdLevel::try_new(ZSTD_LEVEL)?))
        .build();
    let mut bytes = Vec::new();
    let mut writer = ArrowWriter::try_new(&mut bytes, schema(), Some(props))?;
    writer.write(&batch)?;
    writer.close()?;
    Ok(bytes)
}

fn strings<'a>(values: impl Iterator<Item = &'a str>) -> ArrayRef {
    Arc::new(StringArray::from_iter_values(values))
}

fn optional_strings<'a>(values: impl Iterator<Item = Option<&'a str>>) -> ArrayRef {
    Arc::new(values.collect::<StringArray>())
}

pub(super) fn to_batch(records: &[Record]) -> anyhow::Result<RecordBatch> {
    let all_spans = || records.iter().flat_map(|r| r.spans.iter());
    let spans = StructArray::try_new(
        span_fields(),
        vec![
            strings(all_spans().map(|s| s.label.as_str())),
            Arc::new(all_spans().map(|s| s.start).collect::<UInt32Array>()),
            Arc::new(all_spans().map(|s| s.end).collect::<UInt32Array>()),
        ],
        None,
    )?;
    let spans = ListArray::try_new(
        span_item(),
        OffsetBuffer::from_lengths(records.iter().map(|r| r.spans.len())),
        Arc::new(spans),
        None,
    )?;
    let flags = ListArray::try_new(
        flag_item(),
        OffsetBuffer::from_lengths(records.iter().map(|r| r.flags.len())),
        strings(
            records
                .iter()
                .flat_map(|r| r.flags.iter().map(String::as_str)),
        ),
        None,
    )?;
    let columns: Vec<ArrayRef> = vec![
        strings(records.iter().map(|r| r.set_id.as_str())),
        Arc::new(
            records
                .iter()
                .map(|r| r.set_version)
                .collect::<UInt32Array>(),
        ),
        strings(records.iter().map(|r| r.record_id.as_str())),
        strings(records.iter().map(|r| r.raw.as_str())),
        Arc::new(spans),
        optional_strings(records.iter().map(|r| r.country.as_deref())),
        optional_strings(records.iter().map(|r| r.language.as_deref())),
        strings(records.iter().map(|r| r.origin.as_str())),
        strings(records.iter().map(|r| r.license.as_str())),
        Arc::new(
            records
                .iter()
                .map(|r| Some(r.publishable))
                .collect::<BooleanArray>(),
        ),
        Arc::new(flags),
    ];
    Ok(RecordBatch::try_new(schema(), columns)?)
}

/// Reads every record of a `records.zstd.parquet` file and checks each one.
pub fn read_records(path: &Path) -> anyhow::Result<Vec<Record>> {
    let file = File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)
        .with_context(|| format!("failed to read {}", path.display()))?
        .build()?;
    let mut records = Vec::new();
    for batch in reader {
        let batch = batch.with_context(|| format!("failed to read {}", path.display()))?;
        from_batch(&batch, &mut records).with_context(|| path.display().to_string())?;
    }
    Ok(records)
}

fn from_batch(batch: &RecordBatch, out: &mut Vec<Record>) -> anyhow::Result<()> {
    let expected = schema();
    let fields = batch.schema().fields().clone();
    if fields.len() != expected.fields().len()
        || fields.iter().zip(expected.fields()).any(|(got, want)| {
            got.name() != want.name()
                || got.data_type() != want.data_type()
                || got.is_nullable() != want.is_nullable()
        })
    {
        bail!("columns differ from the test-set format");
    }
    let text = |i: usize| batch.column(i).as_string::<i32>();
    let (set_id, record_id, raw) = (text(0), text(2), text(3));
    let (country, language, origin, license) = (text(5), text(6), text(7), text(8));
    let set_version = batch.column(1).as_primitive::<UInt32Type>();
    let spans = batch.column(4).as_list::<i32>();
    let publishable = batch.column(9).as_boolean();
    let flags = batch.column(10).as_list::<i32>();

    let span_values = spans.values().as_struct();
    let labels = span_values.column(0).as_string::<i32>();
    let starts = span_values.column(1).as_primitive::<UInt32Type>();
    let ends = span_values.column(2).as_primitive::<UInt32Type>();
    let flag_values = flags.values().as_string::<i32>();

    let optional = |a: &StringArray, i: usize| (!a.is_null(i)).then(|| a.value(i).to_owned());
    for row in 0..batch.num_rows() {
        let offsets = spans.value_offsets();
        let (lo, hi) = (offsets[row] as usize, offsets[row + 1] as usize);
        let spans = (lo..hi)
            .map(|i| {
                Ok(Span {
                    label: labels.value(i).parse::<Label>()?,
                    start: starts.value(i),
                    end: ends.value(i),
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let offsets = flags.value_offsets();
        let (lo, hi) = (offsets[row] as usize, offsets[row + 1] as usize);
        let record = Record {
            set_id: set_id.value(row).to_owned(),
            set_version: set_version.value(row),
            record_id: record_id.value(row).to_owned(),
            raw: raw.value(row).to_owned(),
            spans,
            country: optional(country, row),
            language: optional(language, row),
            origin: origin.value(row).to_owned(),
            license: license.value(row).to_owned(),
            publishable: publishable.value(row),
            flags: (lo..hi).map(|i| flag_values.value(i).to_owned()).collect(),
        };
        record
            .check()
            .with_context(|| format!("record {}", record.record_id))?;
        out.push(record);
    }
    Ok(())
}
