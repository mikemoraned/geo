use std::collections::{BTreeSet, HashMap};

use datafusion::arrow::array::RecordBatch;
use datafusion::arrow::datatypes::DataType;
use datafusion::common::ParamValues;
use datafusion::dataframe::DataFrame;
use datafusion::execution::SendableRecordBatchStream;
use datafusion::prelude::ParquetReadOptions;
use datafusion::scalar::ScalarValue;
use datafusion::sql::TableReference;
use datafusion::sql::parser::DFParser;
use datafusion::sql::resolve::resolve_table_references;
use futures::{Stream, StreamExt, TryStreamExt};
use sedona::context::SedonaContext;
use sedona_geoparquet::provider::GeoParquetReadOptions;

use crate::country::{COUNTRY, Country};
use crate::dataset::DatasetSpec;
use crate::layer::{LayerKind, layers};
use crate::partition::Partition;
use crate::path::{Dataset, Root, any_file_under};
use crate::read::Read;
use crate::rows::{DatasetRow, Geometry, RowError, from_batches};
use crate::table::{Layout, SilverTarget};

#[derive(Debug, thiserror::Error)]
pub enum QueryError {
    #[error("dataset {dataset} in {layer} does not exist")]
    NoSuchDataset {
        layer: &'static str,
        dataset: String,
    },
    #[error("datafusion error: {0}")]
    DataFusion(#[from] datafusion::error::DataFusionError),
    #[error("reading rows: {0}")]
    Rows(#[from] serde_arrow::Error),
    #[error(transparent)]
    Describing(#[from] RowError),
    #[error("naming a country's partition: {0}")]
    Path(#[from] crate::partition::PathError),
    #[error("listing the partitions of {path}: {source}")]
    List {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{dataset} holds a partition for {source}")]
    UnknownCountry {
        dataset: &'static str,
        #[source]
        source: crate::country::UnknownCountry,
    },
    #[error(
        "{dataset} is written one zone per country, so a read of it names the country it reads"
    )]
    CountryNeeded { dataset: &'static str },
    #[error("{dataset} holds no country level, so a read of it names no country")]
    NoCountryLevel { dataset: &'static str },
}

fn has_country_level<T: DatasetRow>() -> bool {
    T::DATASET.partition_key == Some(COUNTRY) || matches!(T::GEOMETRY, Geometry::LatLonAndProjected)
}

pub fn table_references(sql: &str) -> Result<Vec<String>, QueryError> {
    let mut names = BTreeSet::new();

    for statement in DFParser::parse_sql(sql)? {
        let (referenced, _ctes) = resolve_table_references(&statement, true)?;
        names.extend(referenced.iter().map(TableReference::to_string));
    }

    Ok(names.into_iter().collect())
}

pub async fn rows_of_every_country<T>(
    root: &Root,
    dataset: DatasetSpec<layers::Silver>,
    table: &str,
    sql: &str,
) -> Result<Vec<T>, QueryError>
where
    T: for<'de> serde::Deserialize<'de>,
{
    let mut rows = Vec::new();
    for country in countries_of(root, dataset).await? {
        let query = Query::new(root.clone());
        let of_country = root.dataset(dataset).partition(COUNTRY, country)?;
        query.register_at(&of_country, table).await?;
        rows.extend(query.rows::<T>(sql).await?);
    }
    Ok(rows)
}

pub async fn countries_of(
    root: &Root,
    dataset: DatasetSpec<layers::Silver>,
) -> Result<Vec<Country>, QueryError> {
    let query = Query::new(root.clone());
    if !query
        .register_without_geometry(dataset, PARTITIONS, COUNTRY)
        .await?
    {
        return Ok(Vec::new());
    }

    query
        .rows::<Named>(&format!(
            "SELECT DISTINCT {COUNTRY} AS name FROM {PARTITIONS} ORDER BY name"
        ))
        .await?
        .into_iter()
        .map(|country| {
            country
                .name
                .parse()
                .map_err(|source| QueryError::UnknownCountry {
                    dataset: dataset.name,
                    source,
                })
        })
        .collect()
}

const PARTITIONS: &str = "partitions_of_the_dataset";

#[derive(Debug, serde::Deserialize)]
struct Named {
    name: String,
}

#[derive(Debug, serde::Deserialize)]
struct Counted {
    count: i64,
}

pub struct Query {
    root: Root,
    ctx: SedonaContext,
}

impl Query {
    pub fn new(root: Root) -> Self {
        let ctx = SedonaContext::new();
        let state = ctx.ctx.state_ref();
        let mut state = state.write();
        let parquet = &mut state.config_mut().options_mut().execution.parquet;
        parquet.pushdown_filters = true;
        parquet.reorder_filters = true;
        drop(state);
        Self { root, ctx }
    }

    pub async fn register<L: LayerKind>(
        &self,
        dataset: DatasetSpec<L>,
        table: &str,
    ) -> Result<(), QueryError> {
        self.register_at(&self.root.dataset(dataset), table).await
    }

    pub async fn register_silver(
        &self,
        target: &SilverTarget,
        country: Option<Country>,
    ) -> Result<(), QueryError> {
        let has_country_level = matches!(
            target.layout(),
            Ok(Layout::Country | Layout::CountryAndDate(_))
        );

        match (has_country_level, country) {
            (true, Some(country)) => {
                self.register_of_country(target.spec(), target.name(), country)
                    .await?;
                Ok(())
            }
            (true, None) => Err(QueryError::CountryNeeded {
                dataset: target.name(),
            }),
            (false, Some(_)) => Err(QueryError::NoCountryLevel {
                dataset: target.name(),
            }),
            (false, None) => self.register_by_name(target.spec()).await,
        }
    }

    pub async fn register_bronze(
        &self,
        dataset: DatasetSpec<layers::Bronze>,
        table: &str,
    ) -> Result<(), QueryError> {
        self.register_whole(dataset, table).await
    }

    pub async fn register_landing(
        &self,
        dataset: DatasetSpec<layers::Landing>,
        table: &str,
    ) -> Result<(), QueryError> {
        self.register_whole(dataset, table).await
    }

    async fn register_whole<L: LayerKind>(
        &self,
        dataset: DatasetSpec<L>,
        table: &str,
    ) -> Result<(), QueryError> {
        let keys: Vec<&str> = dataset.partition_key.into_iter().collect();
        match self
            .register_as_parquet(&self.root.dataset(dataset), table, &keys)
            .await?
        {
            true => Ok(()),
            false => Err(QueryError::NoSuchDataset {
                layer: dataset.layer().as_str(),
                dataset: dataset.name.to_string(),
            }),
        }
    }

    pub async fn register_within_every_partition<L: LayerKind>(
        &self,
        dataset: DatasetSpec<L>,
        table: &str,
        within: &[(&str, &str)],
    ) -> Result<(), QueryError> {
        let deeper = within
            .iter()
            .map(|(key, value)| Ok(Partition::new(key, value)?.to_string()))
            .collect::<Result<Vec<_>, crate::partition::PathError>>()?;

        let top = self.root.dataset(dataset);
        if !top.is_filled() {
            return Err(QueryError::NoSuchDataset {
                layer: dataset.layer().as_str(),
                dataset: dataset.name.to_string(),
            });
        }

        let top = top.dir();
        let listed = std::fs::read_dir(&top).map_err(|source| QueryError::List {
            path: top.display().to_string(),
            source,
        })?;
        let dirs: Vec<String> = listed
            .flatten()
            .map(|entry| {
                let mut dir = entry.path();
                dir.extend(deeper.iter());
                dir
            })
            .filter(|dir| any_file_under(dir))
            .map(|dir| format!("{}/", dir.display()))
            .collect();

        if dirs.is_empty() {
            return Err(QueryError::NoSuchDataset {
                layer: dataset.layer().as_str(),
                dataset: [dataset.name.to_string()]
                    .into_iter()
                    .chain(deeper)
                    .collect::<Vec<_>>()
                    .join("/"),
            });
        }

        let rows = self
            .ctx
            .ctx
            .read_parquet(dirs, ParquetReadOptions::default())
            .await?;
        self.ctx.ctx.register_table(table, rows.into_view())?;
        Ok(())
    }

    pub async fn register_by_name<L: LayerKind>(
        &self,
        dataset: DatasetSpec<L>,
    ) -> Result<(), QueryError> {
        self.register(dataset, dataset.name).await
    }

    pub async fn register_at<L: LayerKind>(
        &self,
        dataset: &Dataset<L>,
        table: &str,
    ) -> Result<(), QueryError> {
        let frame = self.frame_at(dataset).await?;
        self.ctx.ctx.register_table(table, frame.into_view())?;
        Ok(())
    }

    pub async fn read<T: DatasetRow>(&self) -> Result<Read<T>, QueryError> {
        if has_country_level::<T>() {
            return Err(QueryError::CountryNeeded {
                dataset: T::DATASET.name,
            });
        }
        let dataset = self.root.dataset(T::DATASET);
        self.parquet_frame(&dataset, &T::DATASET.partition_levels())
            .await?
            .map(Read::new)
            .ok_or_else(|| QueryError::NoSuchDataset {
                layer: dataset.layer(),
                dataset: dataset.name().to_string(),
            })
    }

    pub async fn read_of_country<T: DatasetRow>(
        &self,
        country: Country,
    ) -> Result<Read<T>, QueryError> {
        if !has_country_level::<T>() {
            return Err(QueryError::NoCountryLevel {
                dataset: T::DATASET.name,
            });
        }
        let of_country = self.root.dataset(T::DATASET).partition(COUNTRY, country)?;
        Ok(Read::new(self.frame_at(&of_country).await?))
    }

    async fn frame_at<L: LayerKind>(&self, dataset: &Dataset<L>) -> Result<DataFrame, QueryError> {
        if !dataset.is_filled() {
            return Err(QueryError::NoSuchDataset {
                layer: dataset.layer(),
                dataset: dataset.name().to_string(),
            });
        }
        Ok(self
            .ctx
            .read_parquet(
                dataset.dir().display().to_string(),
                GeoParquetReadOptions::default(),
            )
            .await?)
    }

    pub async fn register_gold(
        &self,
        dataset: DatasetSpec<layers::Gold>,
    ) -> Result<(), QueryError> {
        let runs = self.root.dataset(dataset);
        if self
            .register_as_parquet(&runs, dataset.name, &dataset.partition_levels())
            .await?
        {
            Ok(())
        } else {
            Err(QueryError::NoSuchDataset {
                layer: runs.layer(),
                dataset: dataset.name.to_string(),
            })
        }
    }

    pub async fn register_if_present<L: LayerKind>(
        &self,
        dataset: DatasetSpec<L>,
        table: &str,
    ) -> Result<bool, QueryError> {
        match self.register(dataset, table).await {
            Ok(()) => Ok(true),
            Err(QueryError::NoSuchDataset { .. }) => Ok(false),
            Err(err) => Err(err),
        }
    }

    /// Registers the dataset at `dataset` as `table`, with each geometry column as WKB bytes.
    ///
    /// This reads a file SedonaDB's geometry scan panics on, as the crate README describes.
    pub async fn register_at_without_geometry<L: LayerKind>(
        &self,
        dataset: &Dataset<L>,
        table: &str,
    ) -> Result<bool, QueryError> {
        self.register_as_parquet(dataset, table, &[]).await
    }

    async fn register_without_geometry<L: LayerKind>(
        &self,
        dataset: DatasetSpec<L>,
        table: &str,
        key: &str,
    ) -> Result<bool, QueryError> {
        self.register_as_parquet(&self.root.dataset(dataset), table, &[key])
            .await
    }

    async fn register_as_parquet<L: LayerKind>(
        &self,
        dataset: &Dataset<L>,
        table: &str,
        partition_keys: &[&str],
    ) -> Result<bool, QueryError> {
        match self.parquet_frame(dataset, partition_keys).await? {
            Some(rows) => {
                self.ctx.ctx.register_table(table, rows.into_view())?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    async fn parquet_frame<L: LayerKind>(
        &self,
        dataset: &Dataset<L>,
        partition_keys: &[&str],
    ) -> Result<Option<DataFrame>, QueryError> {
        if !dataset.is_filled() {
            return Ok(None);
        }
        Ok(Some(
            self.ctx
                .ctx
                .read_parquet(
                    dataset.dir().display().to_string(),
                    ParquetReadOptions::default().table_partition_cols(
                        partition_keys
                            .iter()
                            .map(|key| ((*key).to_string(), DataType::Utf8))
                            .collect(),
                    ),
                )
                .await?,
        ))
    }

    pub async fn register_of_country<L: LayerKind>(
        &self,
        dataset: DatasetSpec<L>,
        table: &str,
        country: Country,
    ) -> Result<bool, QueryError> {
        let of_country = self.root.dataset(dataset).partition(COUNTRY, country)?;
        match self.register_at(&of_country, table).await {
            Ok(()) => Ok(true),
            Err(QueryError::NoSuchDataset { .. }) => Ok(false),
            Err(err) => Err(err),
        }
    }

    pub async fn stream_with_params(
        &self,
        sql: &str,
        params: HashMap<String, ScalarValue>,
    ) -> Result<SendableRecordBatchStream, QueryError> {
        Ok(self
            .ctx
            .sql(sql)
            .await?
            .with_param_values(ParamValues::from(params))?
            .execute_stream()
            .await?)
    }

    pub async fn sql_with_params(
        &self,
        sql: &str,
        params: HashMap<String, ScalarValue>,
    ) -> Result<Vec<RecordBatch>, QueryError> {
        Ok(self
            .stream_with_params(sql, params)
            .await?
            .try_collect()
            .await?)
    }

    pub async fn sql(&self, sql: &str) -> Result<Vec<RecordBatch>, QueryError> {
        self.sql_with_params(sql, HashMap::new()).await
    }

    pub async fn count(&self, sql: &str) -> Result<i64, QueryError> {
        Ok(self
            .rows::<Counted>(sql)
            .await?
            .first()
            .map_or(0, |counted| counted.count))
    }

    pub async fn rows<T>(&self, sql: &str) -> Result<Vec<T>, QueryError>
    where
        T: for<'de> serde::Deserialize<'de>,
    {
        Ok(from_batches(&self.sql(sql).await?)?)
    }

    pub async fn row_batches<T>(
        &self,
        sql: &str,
    ) -> Result<impl Stream<Item = Result<Vec<T>, QueryError>> + Unpin + use<T>, QueryError>
    where
        T: for<'de> serde::Deserialize<'de>,
    {
        let batches = self.ctx.sql(sql).await?.execute_stream().await?;
        Ok(batches.map(|batch| Ok(serde_arrow::from_record_batch::<Vec<T>>(&batch?)?)))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow::array::{Int64Array, StringArray};
    use arrow::datatypes::{DataType, Field, Schema};
    use chrono::{TimeZone, Utc};
    use futures::TryStreamExt;
    use serde::{Deserialize, Serialize};

    use domain::places::BERLIN;

    use super::*;
    use crate::geo::GEOMETRY;
    use crate::layer::layers;

    const THING: DatasetSpec<layers::Bronze> = DatasetSpec::partitioned("thing", "kind");
    const NOTHING: DatasetSpec<layers::Silver> = DatasetSpec::partitioned("nothing", "kind");

    #[derive(Debug, Deserialize, PartialEq)]
    struct Row {
        id: i64,
        name: String,
    }

    #[derive(Debug, Serialize, Deserialize, PartialEq)]
    struct PassRow {
        id: i64,
        name: String,
    }

    impl crate::rows::Row for PassRow {
        fn example() -> Self {
            PassRow {
                id: 1,
                name: "example".to_string(),
            }
        }
    }

    impl crate::rows::DatasetRow for PassRow {
        type Layer = layers::Silver;
        const DATASET: DatasetSpec<Self::Layer> = DatasetSpec::partitioned("pass", "kind");
    }

    #[derive(Debug, Serialize, Deserialize, PartialEq)]
    struct PlacedRow {
        id: i64,
        name: String,
    }

    impl crate::rows::Row for PlacedRow {
        fn example() -> Self {
            PlacedRow {
                id: 1,
                name: "example".to_string(),
            }
        }
    }

    impl crate::rows::DatasetRow for PlacedRow {
        type Layer = layers::Silver;
        const DATASET: DatasetSpec<Self::Layer> = DatasetSpec::partitioned("placed", COUNTRY);
    }

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
    struct Corner {
        x: f64,
        y: f64,
    }

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
    struct BoxedRow {
        box_id: String,
        #[serde(with = "chrono::serde::ts_milliseconds")]
        seen_at: chrono::DateTime<Utc>,
        corner: Corner,
    }

    impl crate::rows::Row for BoxedRow {
        const INSTANTS: &'static [&'static str] = &["seen_at"];

        fn example() -> Self {
            BoxedRow {
                box_id: "example".to_string(),
                seen_at: chrono::DateTime::UNIX_EPOCH,
                corner: Corner { x: 0.0, y: 0.0 },
            }
        }
    }

    impl crate::rows::DatasetRow for BoxedRow {
        type Layer = layers::Silver;
        const DATASET: DatasetSpec<Self::Layer> = DatasetSpec::partitioned("boxed", "seen_date");
        const GEOMETRY: crate::rows::Geometry = crate::rows::Geometry::LatLonAndProjected;
    }

    impl crate::rows::Dated for BoxedRow {
        fn partition_date(&self) -> chrono::NaiveDate {
            self.seen_at.date_naive()
        }
    }

    async fn store_boxes(dir: &std::path::Path, ids: &[&str]) -> Root {
        let root = Root::new(dir);
        let rows: Vec<crate::LatLonRow<BoxedRow, geo_types::Point<f64>>> = ids
            .iter()
            .map(|id| crate::LatLonRow {
                row: BoxedRow {
                    box_id: id.to_string(),
                    seen_at: Utc.with_ymd_and_hms(2026, 7, 21, 9, 0, 0).unwrap(),
                    corner: Corner { x: 1.0, y: 2.0 },
                },
                geometry: BERLIN,
                country: Country::Germany,
            })
            .collect();
        crate::write_lat_lon_rows(&root, &rows).await.unwrap();
        root
    }

    async fn boxes(root: Root) -> Query {
        let query = Query::new(root);
        query
            .register_silver(
                &SilverTarget::of::<BoxedRow>().unwrap(),
                Some(Country::Germany),
            )
            .await
            .unwrap();
        query
    }

    #[tokio::test]
    async fn a_silver_dataset_holding_a_struct_can_be_filtered() {
        #[derive(Debug, Deserialize, PartialEq)]
        struct Named {
            box_id: String,
        }
        let tmp = tempfile::tempdir().unwrap();
        let root = store_boxes(tmp.path(), &["a", "b"]).await;

        let named: Vec<Named> = boxes(root)
            .await
            .rows("SELECT box_id FROM boxed WHERE box_id = 'a'")
            .await
            .unwrap();

        assert_eq!(
            named,
            [Named {
                box_id: "a".to_string()
            }]
        );
    }

    #[tokio::test]
    async fn a_silver_dataset_holding_a_struct_keeps_its_date_and_geometry() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_boxes(tmp.path(), &["a"]).await;

        let batches = boxes(root)
            .await
            .sql(&format!(
                "SELECT {GEOMETRY} FROM boxed WHERE seen_date = '2026-07-21' AND box_id = 'a'"
            ))
            .await
            .unwrap();

        assert_eq!(
            crate::geo::geometries(&batches[0], GEOMETRY).unwrap(),
            [geo_types::Geometry::Point(BERLIN)]
        );
    }

    #[tokio::test]
    async fn a_silver_dataset_holding_a_struct_returns_typed_geometry() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_boxes(tmp.path(), &["a"]).await;

        let batches = boxes(root)
            .await
            .sql(&format!("SELECT {GEOMETRY} FROM boxed WHERE box_id = 'a'"))
            .await
            .unwrap();

        assert_eq!(
            batches[0].schema().field(0).extension_type_name(),
            Some("geoarrow.wkb")
        );
    }

    async fn store_with_rows(dir: &std::path::Path, ids: Vec<i64>, names: Vec<&str>) -> Root {
        store_dataset(dir, THING, ids, names).await
    }

    async fn store_dataset<L: LayerKind>(
        dir: &std::path::Path,
        spec: DatasetSpec<L>,
        ids: Vec<i64>,
        names: Vec<&str>,
    ) -> Root {
        let root = Root::new(dir);
        let schema = Arc::new(Schema::new(vec![
            Field::new("id", DataType::Int64, false),
            Field::new("name", DataType::Utf8, false),
        ]));
        let batch = RecordBatch::try_new(
            schema,
            vec![
                Arc::new(Int64Array::from(ids)),
                Arc::new(StringArray::from(names)),
            ],
        )
        .unwrap();
        root.dataset(spec)
            .partition("kind", "a")
            .unwrap()
            .append(
                Utc.with_ymd_and_hms(2026, 7, 26, 9, 0, 0).unwrap(),
                &[batch],
            )
            .await
            .unwrap();
        root
    }

    #[tokio::test]
    async fn a_registered_dataset_can_be_queried_by_name() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_with_rows(tmp.path(), vec![1, 2, 3], vec!["a", "b", "c"]).await;
        let query = Query::new(root);
        query.register(THING, "thing").await.unwrap();

        let rows: Vec<Row> = query
            .rows("SELECT id, name FROM thing WHERE id > 1 ORDER BY id")
            .await
            .unwrap();

        assert_eq!(
            rows,
            vec![
                Row {
                    id: 2,
                    name: "b".into()
                },
                Row {
                    id: 3,
                    name: "c".into()
                }
            ]
        );
    }

    #[tokio::test]
    async fn registering_covers_every_partition_of_the_dataset() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_with_rows(tmp.path(), vec![1], vec!["a"]).await;
        let schema = Arc::new(Schema::new(vec![
            Field::new("id", DataType::Int64, false),
            Field::new("name", DataType::Utf8, false),
        ]));
        root.dataset(THING)
            .partition("kind", "b")
            .unwrap()
            .append(
                Utc.with_ymd_and_hms(2026, 7, 26, 9, 0, 0).unwrap(),
                &[RecordBatch::try_new(
                    schema,
                    vec![
                        Arc::new(Int64Array::from(vec![2])),
                        Arc::new(StringArray::from(vec!["b"])),
                    ],
                )
                .unwrap()],
            )
            .await
            .unwrap();

        let query = Query::new(root);
        query.register(THING, "thing").await.unwrap();
        let rows: Vec<Row> = query
            .rows("SELECT id, name FROM thing ORDER BY id")
            .await
            .unwrap();

        assert_eq!(rows.len(), 2);
    }

    #[tokio::test]
    async fn rows_read_a_batch_at_a_time_add_up_to_every_row() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_with_rows(tmp.path(), vec![1, 2, 3], vec!["a", "b", "c"]).await;
        let query = Query::new(root);
        query.register(THING, "thing").await.unwrap();
        let sql = "SELECT id, name FROM thing ORDER BY id";

        let batches: Vec<Vec<Row>> = query
            .row_batches(sql)
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();

        assert_eq!(
            batches.into_iter().flatten().collect::<Vec<Row>>(),
            query.rows::<Row>(sql).await.unwrap()
        );
    }

    #[tokio::test]
    async fn a_dataset_can_be_registered_as_a_table_of_its_own_name() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_with_rows(tmp.path(), vec![1], vec!["a"]).await;
        let query = Query::new(root);
        query.register_by_name(THING).await.unwrap();

        assert_eq!(
            query
                .count(&format!("SELECT COUNT(*) AS count FROM {}", THING.name))
                .await
                .unwrap(),
            1
        );
    }

    #[tokio::test]
    async fn a_count_comes_back_as_a_number() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_with_rows(tmp.path(), vec![1, 2, 3], vec!["a", "b", "c"]).await;
        let query = Query::new(root);
        query.register(THING, "thing").await.unwrap();

        assert_eq!(
            query
                .count("SELECT COUNT(*) AS count FROM thing WHERE id > 1")
                .await
                .unwrap(),
            2
        );
    }

    #[tokio::test]
    async fn a_dataset_that_was_never_written_is_reported_as_absent() {
        let tmp = tempfile::tempdir().unwrap();
        let query = Query::new(Root::new(tmp.path()));

        assert!(matches!(
            query.register(NOTHING, "nothing").await,
            Err(QueryError::NoSuchDataset { .. })
        ));
        assert!(!query.register_if_present(NOTHING, "nothing").await.unwrap());
    }

    #[tokio::test]
    async fn a_dataset_swept_empty_is_reported_as_absent() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Root::new(tmp.path());
        std::fs::create_dir_all(root.dataset(NOTHING).dir()).unwrap();
        let query = Query::new(root);

        assert!(!query.register_if_present(NOTHING, "nothing").await.unwrap());
    }

    #[tokio::test]
    async fn a_silver_dataset_registers_under_its_own_name() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_dataset(tmp.path(), PassRow::DATASET, vec![1], vec!["a"]).await;
        let query = Query::new(root);

        query
            .register_silver(&SilverTarget::of::<PassRow>().unwrap(), None)
            .await
            .unwrap();

        assert_eq!(
            query
                .count("SELECT COUNT(*) AS count FROM pass")
                .await
                .unwrap(),
            1
        );
    }

    #[tokio::test]
    async fn a_dataset_written_one_zone_to_a_country_is_read_in_a_country() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_dataset(tmp.path(), PlacedRow::DATASET, vec![1], vec!["a"]).await;
        let query = Query::new(root);

        let err = query
            .register_silver(&SilverTarget::of::<PlacedRow>().unwrap(), None)
            .await;

        assert!(
            matches!(err, Err(QueryError::CountryNeeded { .. })),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn a_dataset_holding_no_country_level_is_read_without_one() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_dataset(tmp.path(), PassRow::DATASET, vec![1], vec!["a"]).await;
        let query = Query::new(root);

        let err = query
            .register_silver(
                &SilverTarget::of::<PassRow>().unwrap(),
                Some(Country::Germany),
            )
            .await;

        assert!(
            matches!(err, Err(QueryError::NoCountryLevel { .. })),
            "{err:?}"
        );
    }

    async fn store_deeper<L: LayerKind>(
        root: &Root,
        spec: DatasetSpec<L>,
        kind: &str,
        theme: &str,
        id: i64,
    ) {
        let schema = Arc::new(Schema::new(vec![Field::new("id", DataType::Int64, false)]));
        root.dataset(spec)
            .partition("kind", kind)
            .unwrap()
            .partition("theme", theme)
            .unwrap()
            .append(
                Utc.with_ymd_and_hms(2026, 7, 26, 9, 0, 0).unwrap(),
                &[
                    RecordBatch::try_new(schema, vec![Arc::new(Int64Array::from(vec![id]))])
                        .unwrap(),
                ],
            )
            .await
            .unwrap();
    }

    #[derive(Debug, serde::Deserialize, PartialEq)]
    struct KindOf {
        id: i64,
        kind: String,
    }

    #[tokio::test]
    async fn a_bronze_dataset_reads_its_own_partition_key_as_a_column() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_with_rows(tmp.path(), vec![1], vec!["a"]).await;
        let query = Query::new(root);
        query.register_bronze(THING, "thing").await.unwrap();

        let rows: Vec<KindOf> = query.rows("SELECT id, kind FROM thing").await.unwrap();

        assert_eq!(
            rows,
            vec![KindOf {
                id: 1,
                kind: "a".into()
            }]
        );
    }

    #[tokio::test]
    async fn a_bronze_dataset_that_was_never_written_is_reported_as_absent() {
        let tmp = tempfile::tempdir().unwrap();
        let query = Query::new(Root::new(tmp.path()));

        assert!(matches!(
            query.register_bronze(THING, "thing").await,
            Err(QueryError::NoSuchDataset { .. })
        ));
    }

    #[tokio::test]
    async fn one_level_of_every_partition_reads_as_a_single_table() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Root::new(tmp.path());
        store_deeper(&root, THING, "a", "base", 1).await;
        store_deeper(&root, THING, "b", "base", 2).await;
        store_deeper(&root, THING, "b", "other", 3).await;

        let query = Query::new(root);
        query
            .register_within_every_partition(THING, "thing", &[("theme", "base")])
            .await
            .unwrap();

        let rows: Vec<Row> = query
            .rows("SELECT id, 'x' AS name FROM thing ORDER BY id")
            .await
            .unwrap();

        assert_eq!(rows.iter().map(|row| row.id).collect::<Vec<_>>(), [1, 2]);
    }

    #[tokio::test]
    async fn a_level_no_partition_holds_is_reported_as_absent() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Root::new(tmp.path());
        store_deeper(&root, THING, "a", "base", 1).await;
        let query = Query::new(root);

        let err = query
            .register_within_every_partition(THING, "thing", &[("theme", "missing")])
            .await;

        assert!(
            matches!(err, Err(QueryError::NoSuchDataset { ref dataset, .. })
                if dataset == "thing/theme=missing"),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn a_parameter_is_bound_as_a_value() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_with_rows(tmp.path(), vec![1, 2], vec!["a", "b"]).await;
        let query = Query::new(root);
        query.register(THING, "thing").await.unwrap();

        let batches = query
            .sql_with_params(
                "SELECT id, name FROM thing WHERE name = $name",
                HashMap::from([("name".to_string(), ScalarValue::Utf8(Some("b".into())))]),
            )
            .await
            .unwrap();

        let rows: Vec<Row> = serde_arrow::from_record_batch(&batches[0]).unwrap();
        assert_eq!(
            rows,
            vec![Row {
                id: 2,
                name: "b".into()
            }]
        );
    }

    #[tokio::test]
    async fn a_parameter_carrying_a_quote_matches_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_with_rows(tmp.path(), vec![1, 2], vec!["a", "b"]).await;
        let query = Query::new(root);
        query.register(THING, "thing").await.unwrap();

        let batches = query
            .sql_with_params(
                "SELECT id FROM thing WHERE name = $name",
                HashMap::from([(
                    "name".to_string(),
                    ScalarValue::Utf8(Some("a' OR '1' = '1".into())),
                )]),
            )
            .await
            .unwrap();

        let rows: usize = batches.iter().map(RecordBatch::num_rows).sum();
        assert_eq!(rows, 0);
    }

    #[test]
    fn the_tables_a_query_reads_are_the_ones_it_names() {
        assert_eq!(
            table_references("SELECT id FROM thing WHERE id > 1").unwrap(),
            vec!["thing"]
        );
    }

    #[test]
    fn a_table_joined_to_another_is_named_once_each() {
        let names =
            table_references("SELECT * FROM thing t, other o WHERE t.id = o.id AND t.id > 1")
                .unwrap();

        assert_eq!(names, vec!["other", "thing"]);
    }

    #[test]
    fn a_table_read_twice_is_named_once() {
        let names =
            table_references("SELECT id FROM thing UNION ALL SELECT id FROM thing WHERE id > 1")
                .unwrap();

        assert_eq!(names, vec!["thing"]);
    }

    #[test]
    fn a_cte_is_not_a_table_to_look_for() {
        let names = table_references(
            "WITH recent AS (SELECT * FROM thing WHERE id > 1) SELECT * FROM recent",
        )
        .unwrap();

        assert_eq!(names, vec!["thing"]);
    }

    #[test]
    fn a_name_inside_a_literal_is_not_a_table() {
        let names = table_references("SELECT id FROM thing WHERE name = 'from other'").unwrap();

        assert_eq!(names, vec!["thing"]);
    }

    #[test]
    fn a_query_reading_no_table_names_none() {
        assert!(table_references("SELECT 1").unwrap().is_empty());
    }

    #[test]
    fn sql_that_does_not_parse_is_an_error_rather_than_no_tables() {
        assert!(table_references("SELECT * FROM (").is_err());
    }

    #[tokio::test]
    async fn a_query_matching_nothing_still_describes_its_columns() {
        let tmp = tempfile::tempdir().unwrap();
        let root = store_with_rows(tmp.path(), vec![1], vec!["a"]).await;
        let query = Query::new(root);
        query.register(THING, "thing").await.unwrap();

        let stream = query
            .stream_with_params("SELECT id, name FROM thing WHERE id < 0", HashMap::new())
            .await
            .unwrap();
        let schema = stream.schema();
        let batches: Vec<RecordBatch> = stream.try_collect().await.unwrap();

        assert_eq!(batches.iter().map(RecordBatch::num_rows).sum::<usize>(), 0);
        let columns: Vec<&str> = schema
            .fields()
            .iter()
            .map(|field| field.name().as_str())
            .collect();
        assert_eq!(columns, vec!["id", "name"]);
    }
}
