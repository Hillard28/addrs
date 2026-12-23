//! The one Parquet writer of every stage (docs/spec/manifest.md,
//! "Byte-identical outputs"): the same rows give the same bytes, however they
//! arrive.

use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use arrow::array::RecordBatch;
use arrow::compute::concat_batches;
use arrow::datatypes::{Schema, SchemaRef};
use arrow::error::ArrowError;
use parquet::arrow::ArrowWriter;
use parquet::basic::{Compression, Encoding, ZstdLevel};
use parquet::errors::ParquetError;
use parquet::file::metadata::KeyValue;
use parquet::file::properties::{EnabledStatistics, WriterProperties, WriterVersion};

/// Rows per batch given to the encoder, counted from the start of each row
/// group. Page boundaries depend on it.
const BATCH_ROWS: usize = 8_192;
const ZSTD_LEVEL: i32 = 3;
const PAGE_BYTES: usize = 1_048_576;
const PAGE_ROWS: usize = 20_000;
const WRITE_BATCH_ROWS: usize = 1_024;
const TRUNCATED_BYTES: usize = 64;
const CREATED_BY: &str = "datagen";

/// How a table is cut into row groups and files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sizes {
    pub row_group_rows: usize,
    pub file_row_groups: usize,
}

/// The sizes of every table whose spec doesn't set others.
impl Default for Sizes {
    fn default() -> Self {
        Self {
            row_group_rows: 1_048_576,
            file_row_groups: 8,
        }
    }
}

/// A table to write.
#[derive(Debug, Clone)]
pub struct Table {
    /// The table's name: its folder, and `addrs:table` in every file.
    pub name: String,
    /// `addrs:format`, the version of the table's format.
    pub format: u32,
    /// `addrs:label_set`, for tables that hold address labels.
    pub label_set: Option<u32>,
    /// Columns and their types. Metadata on the schema itself is left out.
    pub schema: SchemaRef,
    pub sizes: Sizes,
}

/// Why a table could not be written.
#[derive(Debug, thiserror::Error)]
pub enum TableError {
    #[error("the table's sizes must be at least 1")]
    ZeroSize,
    #[error("can't create {path}: {source}")]
    Create {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("table {table}: rows don't fit its schema: {source}")]
    Schema { table: String, source: ArrowError },
    #[error("can't write {path}: {source}")]
    Write { path: PathBuf, source: ParquetError },
}

/// Writes one table as `<table>/part-NNNNN.zstd.parquet`. Call
/// [`finish`](Self::finish) at the end: without it, the last file is not a
/// readable Parquet file.
#[derive(Debug)]
pub struct TableWriter {
    table: Table,
    folder: PathBuf,
    properties: WriterProperties,
    /// Rows waiting for a full batch.
    pending: Vec<RecordBatch>,
    pending_rows: usize,
    /// Rows already encoded in the file being written.
    file_rows: usize,
    files: usize,
    rows: u64,
    writer: Option<(PathBuf, ArrowWriter<File>)>,
    /// Counts the tables that are not finished, if someone wants to know.
    unfinished: Option<Arc<AtomicUsize>>,
}

impl TableWriter {
    /// Creates the table's folder in `parent`. The folder must not exist.
    pub fn create(parent: &Path, mut table: Table) -> Result<Self, TableError> {
        if table.sizes.row_group_rows == 0 || table.sizes.file_row_groups == 0 {
            return Err(TableError::ZeroSize);
        }
        table.schema = Arc::new(Schema::new_with_metadata(
            table.schema.fields().clone(),
            HashMap::new(),
        ));
        let folder = parent.join(&table.name);
        fs::create_dir(&folder).map_err(|source| TableError::Create {
            path: folder.clone(),
            source,
        })?;
        let properties = properties(&table).map_err(|source| TableError::Write {
            path: folder.clone(),
            source,
        })?;
        Ok(Self {
            table,
            folder,
            properties,
            pending: Vec::new(),
            pending_rows: 0,
            file_rows: 0,
            files: 0,
            rows: 0,
            writer: None,
            unfinished: None,
        })
    }

    /// Adds one to `unfinished` until [`finish`](Self::finish) succeeds. A
    /// writer dropped before that can lose rows without leaving a broken file.
    pub(crate) fn count_in(mut self, unfinished: &Arc<AtomicUsize>) -> Self {
        unfinished.fetch_add(1, Ordering::Relaxed);
        self.unfinished = Some(unfinished.clone());
        self
    }

    /// Adds rows. Their number doesn't matter to the bytes written.
    pub fn write(&mut self, batch: &RecordBatch) -> Result<(), TableError> {
        // Checks types and nulls, and drops metadata of the batch's schema.
        let batch = RecordBatch::try_new(self.table.schema.clone(), batch.columns().to_vec())
            .map_err(|source| self.schema_error(source))?;
        let mut start = 0;
        while start < batch.num_rows() {
            let missing = self.batch_rows() - self.pending_rows;
            let length = missing.min(batch.num_rows() - start);
            self.pending.push(batch.slice(start, length));
            self.pending_rows += length;
            start += length;
            if length == missing {
                self.write_pending()?;
            }
        }
        Ok(())
    }

    /// Writes what is left and closes the last file. A table with no rows is
    /// one file with no rows. Returns the rows written.
    pub fn finish(mut self) -> Result<u64, TableError> {
        if self.pending_rows > 0 {
            self.write_pending()?;
        }
        if self.files == 0 {
            self.open_file()?;
        }
        self.close_file()?;
        if let Some(unfinished) = &self.unfinished {
            unfinished.fetch_sub(1, Ordering::Relaxed);
        }
        Ok(self.rows)
    }

    /// Rows in the batch being collected: a full one, or what is left of the
    /// row group.
    fn batch_rows(&self) -> usize {
        let group = self.table.sizes.row_group_rows;
        BATCH_ROWS.min(group - self.file_rows % group)
    }

    fn write_pending(&mut self) -> Result<(), TableError> {
        let batch = concat_batches(&self.table.schema, &self.pending)
            .map_err(|source| self.schema_error(source))?;
        self.pending.clear();
        self.pending_rows = 0;
        if self.writer.is_none() {
            self.open_file()?;
        }
        if let Some((path, writer)) = &mut self.writer {
            // Starts a new row group by itself at `row_group_rows`.
            writer.write(&batch).map_err(|source| TableError::Write {
                path: path.clone(),
                source,
            })?;
        }
        self.file_rows += batch.num_rows();
        // usize to u64 never truncates on supported platforms.
        self.rows += batch.num_rows() as u64;
        let sizes = self.table.sizes;
        if self.file_rows / sizes.row_group_rows == sizes.file_row_groups {
            self.close_file()?;
        }
        Ok(())
    }

    fn open_file(&mut self) -> Result<(), TableError> {
        let path = self
            .folder
            .join(format!("part-{:05}.zstd.parquet", self.files));
        let file = File::create_new(&path).map_err(|source| TableError::Create {
            path: path.clone(),
            source,
        })?;
        let schema = self.table.schema.clone();
        let writer = ArrowWriter::try_new(file, schema, Some(self.properties.clone())).map_err(
            |source| TableError::Write {
                path: path.clone(),
                source,
            },
        )?;
        self.files += 1;
        self.file_rows = 0;
        self.writer = Some((path, writer));
        Ok(())
    }

    fn close_file(&mut self) -> Result<(), TableError> {
        if let Some((path, writer)) = self.writer.take() {
            writer
                .close()
                .map_err(|source| TableError::Write { path, source })?;
        }
        self.file_rows = 0;
        Ok(())
    }

    fn schema_error(&self, source: ArrowError) -> TableError {
        TableError::Schema {
            table: self.table.name.clone(),
            source,
        }
    }
}

/// Every setting that decides the bytes, so that a new default in the
/// `parquet` crate changes nothing.
fn properties(table: &Table) -> Result<WriterProperties, ParquetError> {
    let mut metadata = vec![
        KeyValue::new("addrs:table".to_owned(), table.name.clone()),
        KeyValue::new("addrs:format".to_owned(), table.format.to_string()),
    ];
    if let Some(label_set) = table.label_set {
        metadata.push(KeyValue::new(
            "addrs:label_set".to_owned(),
            label_set.to_string(),
        ));
    }
    Ok(WriterProperties::builder()
        .set_writer_version(WriterVersion::PARQUET_1_0)
        .set_created_by(CREATED_BY.to_owned())
        .set_key_value_metadata(Some(metadata))
        .set_compression(Compression::ZSTD(ZstdLevel::try_new(ZSTD_LEVEL)?))
        // Dictionaries first; this is the encoding once one grows too large.
        .set_dictionary_enabled(true)
        .set_encoding(Encoding::PLAIN)
        .set_dictionary_page_size_limit(PAGE_BYTES)
        .set_data_page_size_limit(PAGE_BYTES)
        .set_data_page_row_count_limit(PAGE_ROWS)
        .set_write_batch_size(WRITE_BATCH_ROWS)
        .set_max_row_group_row_count(Some(table.sizes.row_group_rows))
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::io::Write as _;

    use arrow::array::{
        Array as _, ArrayRef, Float64Array, Int64Array, ListArray, StringArray, StructArray,
    };
    use arrow::buffer::{NullBuffer, OffsetBuffer};
    use arrow::datatypes::{DataType, Field, Fields};
    use parquet::file::reader::{FileReader as _, SerializedFileReader};

    use super::*;

    /// Row groups that are not a multiple of the batch size, so that each one
    /// ends in a short batch.
    const SIZES: Sizes = Sizes {
        row_group_rows: 10_000,
        file_row_groups: 2,
    };

    fn part_fields() -> Fields {
        Fields::from(vec![
            Field::new("label", DataType::Utf8, false),
            Field::new("language", DataType::Utf8, true),
        ])
    }

    fn schema() -> SchemaRef {
        let part = Field::new("item", DataType::Struct(part_fields()), false);
        Arc::new(Schema::new(vec![
            Field::new("id", DataType::Int64, false),
            Field::new("name", DataType::Utf8, true),
            Field::new("lon", DataType::Float64, true),
            Field::new("parts", DataType::List(Arc::new(part)), false),
        ]))
    }

    /// `rows` rows with nulls, lists of zero to three structs, and strings
    /// too varied to stay in a dictionary page.
    fn rows(rows: usize) -> RecordBatch {
        let id = Int64Array::from_iter_values((0..rows).map(|i| i as i64));
        let name: StringArray = (0..rows)
            .map(|i| (i % 7 != 0).then(|| format!("{:0>120}", i * 7919)))
            .collect();
        let lon: Float64Array = (0..rows)
            .map(|i| (i % 5 != 0).then_some(i as f64 / 8.0))
            .collect();
        let lengths: Vec<usize> = (0..rows).map(|i| i % 4).collect();
        let total: usize = lengths.iter().sum();
        let labels = StringArray::from_iter_values((0..total).map(|i| format!("label{}", i % 20)));
        let languages: StringArray = (0..total).map(|i| (i % 3 == 0).then_some("de")).collect();
        let parts = StructArray::new(
            part_fields(),
            vec![Arc::new(labels), Arc::new(languages)],
            None::<NullBuffer>,
        );
        let parts = ListArray::new(
            Arc::new(Field::new("item", DataType::Struct(part_fields()), false)),
            OffsetBuffer::from_lengths(lengths),
            Arc::new(parts),
            None,
        );
        let columns: Vec<ArrayRef> =
            vec![Arc::new(id), Arc::new(name), Arc::new(lon), Arc::new(parts)];
        RecordBatch::try_new(schema(), columns).expect("valid rows")
    }

    fn table(sizes: Sizes) -> Table {
        Table {
            name: "demo".to_owned(),
            format: 1,
            label_set: Some(1),
            schema: schema(),
            sizes,
        }
    }

    /// Writes `rows` in chunks of the sizes in `chunks`, over and over.
    /// Returns every file by name.
    fn write(rows: &RecordBatch, chunks: &[usize], sizes: Sizes) -> BTreeMap<String, Vec<u8>> {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut writer = TableWriter::create(dir.path(), table(sizes)).expect("create");
        let mut start = 0;
        for chunk in chunks.iter().cycle() {
            if start == rows.num_rows() {
                break;
            }
            let length = (*chunk).min(rows.num_rows() - start);
            writer.write(&rows.slice(start, length)).expect("write");
            start += length;
        }
        assert_eq!(writer.finish().expect("finish"), rows.num_rows() as u64);
        fs::read_dir(dir.path().join("demo"))
            .expect("list")
            .map(|entry| {
                let entry = entry.expect("entry");
                let name = entry.file_name().into_string().expect("UTF-8");
                (name, fs::read(entry.path()).expect("read"))
            })
            .collect()
    }

    fn open(bytes: &[u8]) -> SerializedFileReader<File> {
        let mut file = tempfile::tempfile().expect("tempfile");
        file.write_all(bytes).expect("copy");
        SerializedFileReader::new(file).expect("a Parquet file")
    }

    /// Rows of each row group, for each file.
    fn row_groups(files: &BTreeMap<String, Vec<u8>>) -> Vec<Vec<i64>> {
        files
            .values()
            .map(|bytes| {
                let reader = open(bytes);
                let groups = reader.metadata().row_groups();
                groups.iter().map(|group| group.num_rows()).collect()
            })
            .collect()
    }

    #[test]
    fn chunk_sizes_do_not_change_the_bytes() {
        // Two full files of two row groups, then one row group and a bit.
        let rows = rows(53_211);
        let whole = write(&rows, &[rows.num_rows()], SIZES);
        assert_eq!(
            row_groups(&whole),
            [
                vec![10_000, 10_000],
                vec![10_000, 10_000],
                vec![10_000, 3_211]
            ]
        );
        for chunks in [
            &[1_usize, 2, 3][..],
            &[777],
            &[8_192],
            &[9_999],
            &[10_000],
            &[10_001],
            &[1, 20_000, 0, 4_095],
        ] {
            assert!(write(&rows, chunks, SIZES) == whole, "chunks of {chunks:?}");
        }
    }

    #[test]
    fn a_full_last_file_is_not_followed_by_an_empty_one() {
        let files = write(&rows(20_000), &[6_000], SIZES);
        assert_eq!(row_groups(&files), [vec![10_000, 10_000]]);
    }

    #[test]
    fn no_rows_is_one_file_with_no_rows() {
        let files = write(&rows(0), &[1], SIZES);
        assert_eq!(
            files.keys().collect::<Vec<_>>(),
            ["part-00000.zstd.parquet"]
        );
        assert_eq!(row_groups(&files), [Vec::<i64>::new()]);
    }

    #[test]
    fn default_sizes_are_the_specs() {
        let Sizes {
            row_group_rows,
            file_row_groups,
        } = Sizes::default();
        assert_eq!(row_group_rows * file_row_groups, 8_388_608);
    }

    #[test]
    fn file_metadata() {
        let files = write(&rows(3), &[3], Sizes::default());
        let reader = open(&files["part-00000.zstd.parquet"]);
        let metadata = reader.metadata().file_metadata();
        assert_eq!(metadata.created_by(), Some("datagen"));
        let ours: Vec<_> = metadata
            .key_value_metadata()
            .expect("metadata")
            .iter()
            .filter(|pair| pair.key.starts_with("addrs:"))
            .map(|pair| (pair.key.as_str(), pair.value.as_deref()))
            .collect();
        assert_eq!(
            ours,
            [
                ("addrs:table", Some("demo")),
                ("addrs:format", Some("1")),
                ("addrs:label_set", Some("1")),
            ]
        );
    }

    #[test]
    fn schema_metadata_does_not_reach_the_file() {
        let rows = rows(10);
        let noted = Schema::new_with_metadata(
            schema().fields().clone(),
            HashMap::from([("from".to_owned(), "a query".to_owned())]),
        );
        let noted = RecordBatch::try_new(Arc::new(noted), rows.columns().to_vec()).expect("rows");
        assert!(write(&noted, &[10], SIZES) == write(&rows, &[10], SIZES));
    }

    #[test]
    fn rows_that_do_not_fit_the_schema_are_an_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut writer = TableWriter::create(dir.path(), table(SIZES)).expect("create");
        let mut columns = rows(2).columns().to_vec();
        columns[0] = Arc::new(Int64Array::from(vec![Some(1), None]));
        assert!(columns[0].is_nullable());
        let loose = Schema::new(
            schema()
                .fields()
                .iter()
                .map(|field| field.as_ref().clone().with_nullable(true))
                .collect::<Vec<_>>(),
        );
        let batch = RecordBatch::try_new(Arc::new(loose), columns).expect("rows");
        assert!(matches!(
            writer.write(&batch),
            Err(TableError::Schema { .. })
        ));
    }
}
