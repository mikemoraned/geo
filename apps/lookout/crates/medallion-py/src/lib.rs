use std::collections::HashMap;
use std::path::PathBuf;

use arrow::array::RecordBatch;
use arrow::datatypes::SchemaRef;
use chrono::NaiveDate;
use futures::TryStreamExt;
use medallion::{
    Country, DatasetSpec, Query, QueryError, Root, RunId, ScalarValue, UnknownCountry, layers,
};
use py_common::{
    gold_target_error, query_error, root_or_default, run_error, runtime, runtime_error,
    table_error, target_error, value_error,
};
use pyo3::prelude::*;
use pyo3_arrow::PyTable;

/// What a write left in the store.
#[pyclass(frozen, get_all, skip_from_py_object)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    /// Rows written, across every partition.
    rows: usize,
    /// Partitions the table covers, and so that were rewritten.
    partitions_written: usize,
    /// Partitions the table no longer covers, and so were deleted.
    partitions_removed: usize,
}

#[pymethods]
impl Written {
    fn __repr__(&self) -> String {
        format!(
            "Written(rows={}, partitions_written={}, partitions_removed={})",
            self.rows, self.partitions_written, self.partitions_removed
        )
    }
}

/// Write `table` as the whole of the silver dataset `dataset`, replacing what is there.
///
/// The table must hold every row: a partition it does not cover is deleted. `root` defaults to
/// the store in the repo the caller is working in. See `docs/medallion.md`.
#[pyfunction]
#[pyo3(signature = (dataset, table, *, root=None))]
fn write_silver(
    py: Python<'_>,
    dataset: &str,
    table: PyTable,
    root: Option<PathBuf>,
) -> PyResult<Written> {
    let target = medallion_model::silver_target(dataset).map_err(target_error)?;
    let root = root_or_default(root)?;
    let (batches, _) = table.into_inner();

    let written = py
        .detach(|| runtime().block_on(medallion::write_table(&root, &target, &batches)))
        .map_err(table_error)?;

    Ok(Written {
        rows: written.rows,
        partitions_written: written.partitions.written,
        partitions_removed: written.partitions.removed,
    })
}

#[derive(Debug, Clone, FromPyObject)]
enum Param {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

impl From<Param> for ScalarValue {
    fn from(param: Param) -> Self {
        match param {
            Param::Bool(value) => Self::Boolean(Some(value)),
            Param::Int(value) => Self::Int64(Some(value)),
            Param::Float(value) => Self::Float64(Some(value)),
            Param::Str(value) => Self::Utf8(Some(value)),
        }
    }
}

/// Query the store, returning an Arrow table: the datasets the query names are its tables.
///
/// `country` names the country to read, which a dataset holding one zone per country requires
/// and any other rejects. `params` binds the query's `$name` placeholders as values. The result
/// exposes the Arrow PyCapsule interface, so `pyarrow.table(...)` takes it directly. A dataset
/// the store does not define, or that has never been written, raises a `ValueError` naming it.
/// See `docs/medallion.md`.
#[pyfunction]
#[pyo3(signature = (sql, *, country=None, params=None, root=None))]
fn query_silver(
    py: Python<'_>,
    sql: &str,
    country: Option<&str>,
    params: Option<HashMap<String, Param>>,
    root: Option<PathBuf>,
) -> PyResult<PyTable> {
    let targets = medallion::table_references(sql)
        .map_err(query_error)?
        .iter()
        .map(|dataset| medallion_model::silver_target(dataset).map_err(target_error))
        .collect::<PyResult<Vec<_>>>()?;
    let country = country.map(country_of).transpose()?;
    let root = root_or_default(root)?;
    let params = scalars(params);

    let (schema, batches) = py
        .detach(|| {
            runtime().block_on(async {
                let query = Query::new(root);
                for target in &targets {
                    query.register_silver(target, country).await?;
                }
                answered(&query, sql, params).await
            })
        })
        .map_err(query_error)?;

    table_of(schema, batches)
}

/// Write `table` as one run of the gold dataset `dataset`, under `run_date` and `run_id`.
///
/// `run_date` is an ISO date such as `"2026-11-06"`. Each run is written once: a `run_id` the
/// dataset already holds, under any date, raises a `ValueError`, as does a table lacking a column
/// of the dataset or holding a column it does not define. `root` defaults to the store in the repo the caller is working in. See
/// `docs/medallion.md`.
#[pyfunction]
#[pyo3(signature = (dataset, table, *, run_date, run_id, root=None))]
fn write_gold(
    py: Python<'_>,
    dataset: &str,
    table: PyTable,
    run_date: &str,
    run_id: &str,
    root: Option<PathBuf>,
) -> PyResult<Written> {
    let target = medallion_model::gold_target(dataset).map_err(gold_target_error)?;
    let date = NaiveDate::parse_from_str(run_date, "%Y-%m-%d")
        .map_err(|err| value_error(format!("`run_date` {run_date:?} is not an ISO date: {err}")))?;
    let run_id = RunId::new(run_id).map_err(value_error)?;
    let root = root_or_default(root)?;
    let (batches, _) = table.into_inner();

    let written = py
        .detach(|| {
            runtime().block_on(medallion::write_run_table(
                &root, &target, date, &run_id, &batches,
            ))
        })
        .map_err(run_error)?;

    Ok(Written {
        rows: written.rows,
        partitions_written: written.partitions.written,
        partitions_removed: written.partitions.removed,
    })
}

/// Query the gold datasets, returning an Arrow table: the datasets the query names are its tables.
///
/// Each row carries the `run_date` and `run_id` of the run that wrote it, so a query picks runs in
/// its `WHERE`. `params` binds the query's `$name` placeholders as values. A dataset gold does not
/// define, or that has never been written, raises a `ValueError` naming it. See
/// `docs/medallion.md`.
#[pyfunction]
#[pyo3(signature = (sql, *, params=None, root=None))]
fn query_gold(
    py: Python<'_>,
    sql: &str,
    params: Option<HashMap<String, Param>>,
    root: Option<PathBuf>,
) -> PyResult<PyTable> {
    let targets = medallion::table_references(sql)
        .map_err(query_error)?
        .iter()
        .map(|dataset| medallion_model::gold_target(dataset).map_err(gold_target_error))
        .collect::<PyResult<Vec<_>>>()?;
    let root = root_or_default(root)?;
    let params = scalars(params);

    let (schema, batches) = py
        .detach(|| {
            runtime().block_on(async {
                let query = Query::new(root);
                for target in &targets {
                    query.register_gold(target.spec()).await?;
                }
                answered(&query, sql, params).await
            })
        })
        .map_err(query_error)?;

    table_of(schema, batches)
}

fn scalars(params: Option<HashMap<String, Param>>) -> HashMap<String, ScalarValue> {
    params
        .unwrap_or_default()
        .into_iter()
        .map(|(name, param)| (name, ScalarValue::from(param)))
        .collect()
}

async fn answered(
    query: &Query,
    sql: &str,
    params: HashMap<String, ScalarValue>,
) -> Result<(SchemaRef, Vec<RecordBatch>), QueryError> {
    let stream = query.stream_with_params(sql, params).await?;
    let schema = stream.schema();
    let batches = stream.try_collect().await?;
    Ok((schema, batches))
}

fn table_of(schema: SchemaRef, batches: Vec<RecordBatch>) -> PyResult<PyTable> {
    PyTable::try_new(batches, schema).map_err(runtime_error)
}

enum BronzeTable {
    Dataset(DatasetSpec<layers::Bronze>),
    Overture { theme: String, of_type: String },
}

fn within(named: &HashMap<String, String>, key: &str, table: &str) -> PyResult<String> {
    named.get(key).cloned().ok_or_else(|| {
        value_error(format!(
            "the table {table} names no {key} of the extracts to read"
        ))
    })
}

fn bronze_table(
    name: &str,
    tables: &HashMap<String, HashMap<String, String>>,
) -> PyResult<BronzeTable> {
    if let Some(named) = tables.get(name) {
        return Ok(BronzeTable::Overture {
            theme: within(named, "theme", name)?,
            of_type: within(named, "type", name)?,
        });
    }

    let dataset = medallion_model::bronze_dataset(name).map_err(value_error)?;
    match dataset.name == medallion_model::OVERTURE_EXTRACT.name {
        true => Err(value_error(format!(
            "{name} spans themes whose columns differ, so a read of it names the theme and type \
             it reads: tables={{\"{name}\": {{\"theme\": ..., \"type\": ...}}}}"
        ))),
        false => Ok(BronzeTable::Dataset(dataset)),
    }
}

/// Query bronze, returning an Arrow table: the datasets the query names are its tables.
///
/// `tables` names the theme and type of `overture_extract` a table reads, which covers every
/// extract taken, the rows carrying the `extract_id` they came from. `params` binds the query's
/// `$name` placeholders as values. Geometry comes back as the WKB the extract holds. See
/// `docs/medallion.md`.
#[pyfunction]
#[pyo3(signature = (sql, *, tables=None, params=None, root=None))]
fn query_bronze(
    py: Python<'_>,
    sql: &str,
    tables: Option<HashMap<String, HashMap<String, String>>>,
    params: Option<HashMap<String, Param>>,
    root: Option<PathBuf>,
) -> PyResult<PyTable> {
    let tables = tables.unwrap_or_default();
    let named = medallion::table_references(sql)
        .map_err(query_error)?
        .into_iter()
        .map(|name| Ok((bronze_table(&name, &tables)?, name)))
        .collect::<PyResult<Vec<_>>>()?;
    let root = root_or_default(root)?;
    let params = params
        .unwrap_or_default()
        .into_iter()
        .map(|(name, param)| (name, ScalarValue::from(param)))
        .collect();

    let (schema, batches) = py
        .detach(|| {
            runtime().block_on(async {
                let query = Query::new(root);
                for (table, name) in &named {
                    match table {
                        BronzeTable::Dataset(dataset) => {
                            query.register_bronze(*dataset, name).await?;
                        }
                        BronzeTable::Overture { theme, of_type } => {
                            query
                                .register_within_every_partition(
                                    medallion_model::OVERTURE_EXTRACT,
                                    name,
                                    &[("theme", theme), ("type", of_type)],
                                )
                                .await?;
                        }
                    }
                }
                answered(&query, sql, params).await
            })
        })
        .map_err(query_error)?;

    table_of(schema, batches)
}

/// Query landing, returning an Arrow table: the datasets the query names are its tables.
///
/// A landing dataset holds what has arrived since the last drain, so a read sees a capture while
/// it runs. `params` binds the query's `$name` placeholders as values. See `docs/medallion.md`.
#[pyfunction]
#[pyo3(signature = (sql, *, params=None, root=None))]
fn query_landing(
    py: Python<'_>,
    sql: &str,
    params: Option<HashMap<String, Param>>,
    root: Option<PathBuf>,
) -> PyResult<PyTable> {
    let datasets = medallion::table_references(sql)
        .map_err(query_error)?
        .into_iter()
        .map(|name| {
            medallion_model::landing_dataset(&name)
                .map(|dataset| (dataset, name))
                .map_err(value_error)
        })
        .collect::<PyResult<Vec<_>>>()?;
    let root = root_or_default(root)?;
    let params = scalars(params);

    let (schema, batches) = py
        .detach(|| {
            runtime().block_on(async {
                let query = Query::new(root);
                for (dataset, name) in &datasets {
                    query.register_landing(*dataset, name).await?;
                }
                answered(&query, sql, params).await
            })
        })
        .map_err(query_error)?;

    table_of(schema, batches)
}

/// The countries a silver dataset holds a partition for, as the codes a read of it names.
///
/// A dataset holding no country level answers with none. See `docs/medallion.md`.
#[pyfunction]
#[pyo3(signature = (dataset, *, root=None))]
fn countries_of(py: Python<'_>, dataset: &str, root: Option<PathBuf>) -> PyResult<Vec<String>> {
    let target = medallion_model::silver_target(dataset).map_err(target_error)?;
    let root = root_or_default(root)?;

    let countries = py
        .detach(|| runtime().block_on(medallion::countries_of(&root, target.spec())))
        .map_err(query_error)?;

    Ok(countries
        .into_iter()
        .map(|country| country.code().to_string())
        .collect())
}

fn country_of(code: &str) -> PyResult<Country> {
    code.parse().map_err(|err: UnknownCountry| value_error(err))
}

/// The CRS a country's projected geometry is stored in, as an authority string a python
/// geometry library takes (`"EPSG:25832"`). See `docs/medallion.md`.
#[pyfunction]
fn projected_crs(country: &str) -> PyResult<String> {
    Ok(format!("EPSG:{}", country_of(country)?.projected_epsg()))
}

/// The GERS id of the division a country's areas belong to, for matching against the
/// `division_id` column. See `docs/overture.md`.
#[pyfunction]
fn division_id(country: &str) -> PyResult<String> {
    Ok(medallion_model::division_id(country_of(country)?).to_string())
}

/// The store in the repo the caller is working in, as a path: what the writes here default to.
#[pyfunction]
fn default_root() -> PyResult<PathBuf> {
    Root::default_path().map_err(runtime_error)
}

#[pymodule]
fn lookout_medallion(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(write_silver, module)?)?;
    module.add_function(wrap_pyfunction!(query_silver, module)?)?;
    module.add_function(wrap_pyfunction!(write_gold, module)?)?;
    module.add_function(wrap_pyfunction!(query_gold, module)?)?;
    module.add_function(wrap_pyfunction!(query_bronze, module)?)?;
    module.add_function(wrap_pyfunction!(query_landing, module)?)?;
    module.add_function(wrap_pyfunction!(countries_of, module)?)?;
    module.add_function(wrap_pyfunction!(projected_crs, module)?)?;
    module.add_function(wrap_pyfunction!(division_id, module)?)?;
    module.add_function(wrap_pyfunction!(default_root, module)?)?;
    module.add_class::<Written>()?;
    Ok(())
}
