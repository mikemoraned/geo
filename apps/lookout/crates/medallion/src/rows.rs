use std::sync::Arc;

use arrow::array::RecordBatch;
use arrow::datatypes::{DataType, Field, FieldRef};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_arrow::schema::{SchemaLike, TracingOptions};
use serde_json::json;

use crate::dataset::DatasetSpec;
use crate::layer::LayerKind;

const INSTANT_TYPE: &str = "Timestamp(Millisecond, Some(\"UTC\"))";
const DURATION_TYPE: &str = "Duration(Millisecond)";

#[derive(Debug, thiserror::Error)]
pub enum RowError {
    #[error("describing the rows: {0}")]
    Schema(#[from] serde_arrow::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Geometry {
    Absent,
    LatLonAndProjected,
}

pub trait Row: Serialize + for<'de> Deserialize<'de> {
    const INSTANTS: &'static [&'static str] = &[];

    const DURATIONS: &'static [&'static str] = &[];

    fn example() -> Self;
}

pub trait DatasetRow: Row {
    type Layer: LayerKind;

    const DATASET: DatasetSpec<Self::Layer>;

    const GEOMETRY: Geometry = Geometry::Absent;

    const UNIQUE: &'static [&'static str] = &[];
}

pub trait Projection: Serialize + for<'de> Deserialize<'de> {
    type Of: DatasetRow;

    fn example() -> Self;
}

pub fn projected_columns<P: Projection>() -> Result<Vec<String>, RowError> {
    let options = tracing_options();
    Ok(Vec::<FieldRef>::from_samples(&[P::example()], options)?
        .iter()
        .map(|field| field.name().clone())
        .collect())
}

fn tracing_options() -> TracingOptions {
    TracingOptions::default()
        .enums_without_data_as_strings(true)
        .map_as_struct(false)
}

pub trait Dated: DatasetRow {
    fn partition_date(&self) -> NaiveDate;
}

pub fn fields<T: Row>() -> Result<Vec<FieldRef>, RowError> {
    typed_fields(&T::example(), T::INSTANTS, T::DURATIONS)
}

pub fn fields_of<T: Serialize>(example: &T, instants: &[&str]) -> Result<Vec<FieldRef>, RowError> {
    typed_fields(example, instants, &[])
}

fn typed_fields<T: Serialize>(
    example: &T,
    instants: &[&str],
    durations: &[&str],
) -> Result<Vec<FieldRef>, RowError> {
    let options = instants
        .iter()
        .map(|&name| (name, INSTANT_TYPE))
        .chain(durations.iter().map(|&name| (name, DURATION_TYPE)))
        .try_fold(tracing_options(), |options, (name, data_type)| {
            options.overwrite(
                name,
                json!({"name": name, "data_type": data_type, "nullable": true}),
            )
        })?;
    Ok(Vec::<FieldRef>::from_samples([example], options)?
        .iter()
        .map(undictionary)
        .collect())
}

fn undictionary(field: &FieldRef) -> FieldRef {
    match field.data_type() {
        DataType::Dictionary(_, values) => Arc::new(
            Field::new(field.name(), values.as_ref().clone(), field.is_nullable())
                .with_metadata(field.metadata().clone()),
        ),
        _ => field.clone(),
    }
}

pub fn batch<T: Row>(rows: &[T]) -> Result<RecordBatch, RowError> {
    Ok(serde_arrow::to_record_batch(&fields::<T>()?, &rows)?)
}

pub fn from_batches<T: for<'de> Deserialize<'de>>(
    batches: &[RecordBatch],
) -> Result<Vec<T>, RowError> {
    let mut rows = Vec::new();
    for batch in batches {
        rows.extend(serde_arrow::from_record_batch::<Vec<T>>(batch)?);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use arrow::datatypes::TimeUnit;
    use chrono::{DateTime, TimeDelta, Utc};

    use super::*;

    #[derive(Debug, Serialize, Deserialize, PartialEq)]
    struct Reading {
        id: i64,
        t: i64,
        name: Option<String>,
        source: Source,
    }

    #[derive(Debug, Serialize, Deserialize, PartialEq)]
    #[serde(rename_all = "snake_case")]
    enum Source {
        Measured,
        Inferred,
    }

    impl Row for Reading {
        const INSTANTS: &'static [&'static str] = &["t"];

        fn example() -> Self {
            Reading {
                name: Some("a reading".to_string()),
                ..row(1)
            }
        }
    }

    impl DatasetRow for Reading {
        type Layer = crate::layer::layers::Bronze;
        const DATASET: DatasetSpec<Self::Layer> =
            DatasetSpec::partitioned("reading", "ingested_date");
    }

    fn row(id: i64) -> Reading {
        Reading {
            id,
            t: 1_700_000_000_000,
            name: None,
            source: Source::Measured,
        }
    }

    #[derive(Debug, Serialize, Deserialize, PartialEq)]
    struct Waited {
        #[serde(with = "crate::duration::milliseconds")]
        waited: TimeDelta,
        #[serde(with = "crate::duration::milliseconds_option")]
        lead: Option<TimeDelta>,
    }

    impl Row for Waited {
        const DURATIONS: &'static [&'static str] = &["waited", "lead"];

        fn example() -> Self {
            Waited {
                waited: TimeDelta::zero(),
                lead: Some(TimeDelta::zero()),
            }
        }
    }

    impl DatasetRow for Waited {
        type Layer = crate::layer::layers::Bronze;
        const DATASET: DatasetSpec<Self::Layer> = DatasetSpec::unpartitioned("waited");
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct Nameless {
        name: Option<String>,
    }

    impl Row for Nameless {
        fn example() -> Self {
            Nameless { name: None }
        }
    }

    impl DatasetRow for Nameless {
        type Layer = crate::layer::layers::Bronze;
        const DATASET: DatasetSpec<Self::Layer> = DatasetSpec::unpartitioned("nameless");
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct Inferred {
        source: Source,
    }

    impl Row for Inferred {
        fn example() -> Self {
            Inferred {
                source: Source::Inferred,
            }
        }
    }

    impl DatasetRow for Inferred {
        type Layer = crate::layer::layers::Bronze;
        const DATASET: DatasetSpec<Self::Layer> = DatasetSpec::unpartitioned("inferred");
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(try_from = "String", into = "String")]
    struct Code(String);

    impl TryFrom<String> for Code {
        type Error = String;

        fn try_from(text: String) -> Result<Self, Self::Error> {
            if text.is_empty() {
                Err("a code cannot be empty".to_string())
            } else {
                Ok(Self(text))
            }
        }
    }

    impl From<Code> for String {
        fn from(code: Code) -> Self {
            code.0
        }
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct Coded {
        id: i64,
        code: Option<Code>,
    }

    impl Row for Coded {
        fn example() -> Self {
            Coded {
                id: 1,
                code: Some(Code("a".to_string())),
            }
        }
    }

    impl DatasetRow for Coded {
        type Layer = crate::layer::layers::Bronze;
        const DATASET: DatasetSpec<Self::Layer> = DatasetSpec::unpartitioned("coded");
    }

    #[test]
    fn a_named_instant_column_is_typed_as_a_utc_millisecond_timestamp() {
        let fields = fields::<Reading>().unwrap();

        let t = fields.iter().find(|f| f.name() == "t").unwrap();
        assert_eq!(
            t.data_type(),
            &DataType::Timestamp(TimeUnit::Millisecond, Some("UTC".into()))
        );
    }

    #[test]
    fn a_named_duration_column_is_typed_as_a_millisecond_duration() {
        let fields = fields::<Waited>().unwrap();

        assert_eq!(
            fields
                .iter()
                .map(|field| (field.name().as_str(), field.data_type().clone()))
                .collect::<Vec<_>>(),
            [
                ("waited", DataType::Duration(TimeUnit::Millisecond)),
                ("lead", DataType::Duration(TimeUnit::Millisecond)),
            ]
        );
    }

    #[test]
    fn a_duration_round_trips_through_a_batch() {
        let rows = vec![
            Waited {
                waited: TimeDelta::milliseconds(90_500),
                lead: Some(TimeDelta::milliseconds(-5_000)),
            },
            Waited {
                waited: TimeDelta::zero(),
                lead: None,
            },
        ];

        let read: Vec<Waited> = from_batches(&[batch(&rows).unwrap()]).unwrap();

        assert_eq!(read, rows);
    }

    #[test]
    fn other_integer_columns_are_left_alone() {
        let fields = fields::<Reading>().unwrap();

        let id = fields.iter().find(|f| f.name() == "id").unwrap();
        assert_eq!(id.data_type(), &DataType::Int64);
    }

    #[test]
    fn an_example_holding_none_shows_no_type_to_trace() {
        assert!(fields::<Nameless>().is_err());
    }

    #[test]
    fn an_example_holding_a_later_variant_of_a_dataless_enum_fails_to_trace() {
        assert!(fields::<Inferred>().is_err());
    }

    #[test]
    fn a_row_holding_a_value_that_refuses_an_empty_string_is_traced_from_its_example() {
        let fields = fields::<Coded>().unwrap();

        let code = fields.iter().find(|f| f.name() == "code").unwrap();
        assert!(
            matches!(code.data_type(), DataType::Utf8 | DataType::LargeUtf8),
            "{code:?}"
        );
        assert!(code.is_nullable(), "{code:?}");
    }

    #[test]
    fn a_value_that_refuses_an_empty_string_still_checks_what_is_read_back() {
        let batch = batch(&[Coded {
            id: 1,
            code: Some(Code(String::new())),
        }])
        .unwrap();

        assert!(serde_arrow::from_record_batch::<Vec<Coded>>(&batch).is_err());
    }

    #[test]
    fn rows_become_a_batch_of_the_same_length() {
        let batch = batch(&[row(1), row(2)]).unwrap();

        assert_eq!(batch.num_rows(), 2);
        assert_eq!(batch.num_columns(), 4);
    }

    #[test]
    fn a_column_of_dataless_variants_is_stored_as_a_string() {
        let fields = fields::<Reading>().unwrap();

        let source = fields.iter().find(|f| f.name() == "source").unwrap();
        assert!(
            matches!(source.data_type(), DataType::Utf8 | DataType::LargeUtf8),
            "expected a string column, got {:?}",
            source.data_type()
        );
    }

    #[test]
    fn a_variant_round_trips_through_a_batch() {
        let batch = batch(&[row(1)]).unwrap();

        let rows: Vec<Reading> = serde_arrow::from_record_batch(&batch).unwrap();
        assert_eq!(rows[0].source, Source::Measured);
    }

    #[test]
    fn an_instant_round_trips_through_a_batch() {
        let batch = batch(&[row(1)]).unwrap();

        let rows: Vec<Reading> = serde_arrow::from_record_batch(&batch).unwrap();
        assert_eq!(
            DateTime::from_timestamp_millis(rows[0].t),
            DateTime::<Utc>::from_timestamp_millis(1_700_000_000_000)
        );
    }

    #[test]
    fn rows_survive_a_round_trip_through_a_batch() {
        let rows = vec![row(1), row(2)];

        let read: Vec<Reading> = from_batches(&[batch(&rows).unwrap()]).unwrap();

        assert_eq!(read, rows);
    }

    #[test]
    fn a_batch_lacking_a_column_of_the_row_is_refused() {
        let batch = batch(&[row(1)]).unwrap();
        let without_source = batch
            .project(
                &(0..batch.num_columns())
                    .filter(|&index| batch.schema().field(index).name() != "source")
                    .collect::<Vec<_>>(),
            )
            .unwrap();

        assert!(from_batches::<Reading>(&[without_source]).is_err());
    }
}
