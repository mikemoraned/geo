#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "a test reports failure by panicking"
)]

use std::sync::Arc;

use arrow::array::{Array, BinaryArray, Float64Array, Int64Array, RecordBatch};
use arrow::datatypes::{DataType, Field, Schema};
use domain::places::{BERLIN, FRANKFURT, MUNICH};
use geo_types::{Geometry, Point};
use geoarrow_schema::{Edges, Metadata, WkbType};
use medallion::{DatasetSpec, Root, layers, wkb_field};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

const POINTS: [(i64, Point<f64>); 3] = [(1, BERLIN), (2, MUNICH), (3, FRANKFURT)];

fn expected_geometries() -> Vec<Geometry<f64>> {
    POINTS
        .iter()
        .map(|(_, point)| Geometry::Point(*point))
        .collect()
}

fn spherical(field: Field) -> Field {
    let crs = field.extension_type::<WkbType>().metadata().crs().clone();
    let metadata = Arc::new(Metadata::new(crs, Some(Edges::Spherical)));
    field.with_extension_type(WkbType::new(metadata))
}

fn silver_batch(geometry: Field) -> RecordBatch {
    let schema = Arc::new(Schema::new(vec![
        Field::new("id", DataType::Int64, false),
        geometry,
    ]));
    let wkb: Vec<Vec<u8>> = expected_geometries()
        .iter()
        .map(|geometry| {
            let mut buf = Vec::new();
            wkb::writer::write_geometry(&mut buf, geometry, &wkb::writer::WriteOptions::default())
                .unwrap();
            buf
        })
        .collect();

    RecordBatch::try_new(
        schema,
        vec![
            Arc::new(Int64Array::from(
                POINTS.iter().map(|(id, ..)| *id).collect::<Vec<_>>(),
            )),
            Arc::new(BinaryArray::from_iter_values(wkb)),
        ],
    )
    .unwrap()
}

fn decode(wkb_bytes: &[u8]) -> Geometry<f64> {
    let geometry = wkb::reader::read_wkb(wkb_bytes).unwrap();
    geo_traits::to_geo::ToGeoGeometry::to_geometry(&geometry)
}

fn decode_column(batch: &RecordBatch) -> Vec<Geometry<f64>> {
    let column =
        arrow::compute::cast(batch.column_by_name("geometry").unwrap(), &DataType::Binary).unwrap();
    let column = column.as_any().downcast_ref::<BinaryArray>().unwrap();
    (0..column.len()).map(|i| decode(column.value(i))).collect()
}

fn crs_id(projjson: &serde_json::Value) -> String {
    format!(
        "{}:{}",
        projjson["id"]["authority"].as_str().unwrap(),
        projjson["id"]["code"].as_str().unwrap()
    )
}

async fn write_fixture(dir: &std::path::Path, geometry: Field) -> std::path::PathBuf {
    const WATER_CROSSING: DatasetSpec<layers::Silver> =
        DatasetSpec::partitioned("water_crossing", "country");

    Root::new(dir)
        .dataset(WATER_CROSSING)
        .partition("country", "DE")
        .unwrap()
        .replace_with_geo(&[silver_batch(geometry)])
        .await
        .unwrap()
}

fn geo_metadata(builder: &ParquetRecordBatchReaderBuilder<std::fs::File>) -> serde_json::Value {
    let geo = builder
        .metadata()
        .file_metadata()
        .key_value_metadata()
        .unwrap()
        .iter()
        .find(|kv| kv.key == "geo")
        .and_then(|kv| kv.value.as_ref())
        .expect("no GeoParquet `geo` metadata");
    serde_json::from_str(geo).unwrap()
}

fn read_geo_metadata(path: &std::path::Path) -> serde_json::Value {
    let file = std::fs::File::open(path).unwrap();
    geo_metadata(&ParquetRecordBatchReaderBuilder::try_new(file).unwrap())
}

fn read_with_georust(path: &std::path::Path) -> (Vec<Geometry<f64>>, String) {
    let file = std::fs::File::open(path).unwrap();
    let builder = ParquetRecordBatchReaderBuilder::try_new(file).unwrap();

    let crs = crs_id(&geo_metadata(&builder)["columns"]["geometry"]["crs"]);

    let geometries = builder
        .build()
        .unwrap()
        .map(|batch| batch.unwrap())
        .flat_map(|batch| decode_column(&batch))
        .collect();

    (geometries, crs)
}

fn read_with_duckdb(path: &std::path::Path) -> (Vec<Geometry<f64>>, String) {
    let conn = duckdb::Connection::open_in_memory().unwrap();
    let path = path.display().to_string();

    let mut statement = conn
        .prepare("SELECT geometry FROM read_parquet(?) ORDER BY id")
        .unwrap();
    let geometries = statement
        .query_map([&path], |row| row.get::<_, Vec<u8>>(0))
        .unwrap()
        .map(|wkb_bytes| decode(&wkb_bytes.unwrap()))
        .collect();

    let mut statement = conn
        .prepare("SELECT value FROM parquet_kv_metadata(?) WHERE key = 'geo'")
        .unwrap();
    let geo: Vec<u8> = statement
        .query_row([&path], |row| row.get(0))
        .expect("no GeoParquet `geo` metadata");
    let geo: serde_json::Value = serde_json::from_slice(&geo).unwrap();

    (geometries, crs_id(&geo["columns"]["geometry"]["crs"]))
}

async fn read_with_sedona(path: &std::path::Path) -> (Vec<Geometry<f64>>, String) {
    let ctx = sedona::context::SedonaContext::new();
    let options = sedona_geoparquet::provider::GeoParquetReadOptions::default();
    let df = ctx
        .read_parquet(path.display().to_string(), options)
        .await
        .unwrap();
    ctx.ctx.register_table("silver", df.into_view()).unwrap();

    let batches = ctx
        .sql("SELECT ST_AsBinary(geometry) AS geometry FROM silver ORDER BY id")
        .await
        .unwrap()
        .collect()
        .await
        .unwrap();
    let geometries = batches.iter().flat_map(decode_column).collect();

    let schema = ctx.ctx.table("silver").await.unwrap().schema().clone();
    let field = schema.field_with_name(None, "geometry").unwrap();
    let extension = field
        .metadata()
        .get("ARROW:extension:metadata")
        .expect("no geoarrow extension metadata on the geometry field");
    let extension: serde_json::Value = serde_json::from_str(extension).unwrap();

    (geometries, crs_id(&extension["crs"]))
}

async fn assert_every_engine_reads_the_same_geometry_and_crs(geometry: Field) {
    let tmp = tempfile::tempdir().unwrap();
    let path = write_fixture(tmp.path(), geometry).await;

    let (georust_geometries, georust_crs) = read_with_georust(&path);
    let (duckdb_geometries, duckdb_crs) = read_with_duckdb(&path);
    let (sedona_geometries, sedona_crs) = read_with_sedona(&path).await;

    assert_eq!(
        georust_geometries,
        expected_geometries(),
        "georust geometry"
    );
    assert_eq!(duckdb_geometries, expected_geometries(), "duckdb geometry");
    assert_eq!(sedona_geometries, expected_geometries(), "sedona geometry");

    assert_eq!(georust_crs, "OGC:CRS84", "georust crs");
    assert_eq!(duckdb_crs, "OGC:CRS84", "duckdb crs");
    assert_eq!(sedona_crs, "OGC:CRS84", "sedona crs");
}

#[tokio::test]
async fn every_engine_reads_the_same_geometry_and_crs_from_one_silver_file() {
    assert_every_engine_reads_the_same_geometry_and_crs(wkb_field("geometry").unwrap()).await;
}

#[tokio::test]
async fn every_engine_reads_the_same_geometry_and_crs_from_a_spherical_column() {
    assert_every_engine_reads_the_same_geometry_and_crs(spherical(wkb_field("geometry").unwrap()))
        .await;
}

#[tokio::test]
async fn a_spherical_declaration_reaches_the_files_geo_metadata() {
    let tmp = tempfile::tempdir().unwrap();
    let path = write_fixture(tmp.path(), spherical(wkb_field("geometry").unwrap())).await;

    assert_eq!(
        read_geo_metadata(&path)["columns"]["geometry"]["edges"],
        "spherical"
    );
}

async fn sedona_over_a_spherical_column(dir: &std::path::Path) -> sedona::context::SedonaContext {
    let path = write_fixture(dir, spherical(wkb_field("geometry").unwrap())).await;
    let ctx = sedona::context::SedonaContext::new();
    let options = sedona_geoparquet::provider::GeoParquetReadOptions::default();
    let df = ctx
        .read_parquet(path.display().to_string(), options)
        .await
        .unwrap();
    ctx.ctx.register_table("silver", df.into_view()).unwrap();
    ctx
}

#[tokio::test]
async fn sedona_takes_the_coordinates_of_a_spherical_column() {
    let tmp = tempfile::tempdir().unwrap();
    let ctx = sedona_over_a_spherical_column(tmp.path()).await;

    let batches = ctx
        .sql("SELECT ST_X(geometry) AS x, ST_Y(geometry) AS y FROM silver ORDER BY id")
        .await
        .unwrap()
        .collect()
        .await
        .unwrap();
    let coordinates: Vec<(f64, f64)> = batches
        .iter()
        .flat_map(|batch| {
            let x = batch.column_by_name("x").unwrap();
            let y = batch.column_by_name("y").unwrap();
            let x = x.as_any().downcast_ref::<Float64Array>().unwrap().clone();
            let y = y.as_any().downcast_ref::<Float64Array>().unwrap().clone();
            x.values()
                .iter()
                .copied()
                .zip(y.values().iter().copied())
                .collect::<Vec<_>>()
        })
        .collect();

    let expected: Vec<(f64, f64)> = POINTS.iter().map(|(_, point)| point.x_y()).collect();
    assert_eq!(coordinates, expected);
}

#[tokio::test]
async fn sedona_refuses_a_measure_on_a_spherical_column() {
    let tmp = tempfile::tempdir().unwrap();
    let ctx = sedona_over_a_spherical_column(tmp.path()).await;

    for query in [
        "SELECT ST_Intersects(geometry, geometry) FROM silver",
        "SELECT ST_Distance(geometry, geometry) FROM silver",
        "SELECT ST_Length(geometry) FROM silver",
    ] {
        let refused = async { ctx.sql(query).await?.collect().await }
            .await
            .expect_err(query);
        assert!(
            refused.to_string().contains("(geography"),
            "{query}: {refused}"
        );
    }
}
