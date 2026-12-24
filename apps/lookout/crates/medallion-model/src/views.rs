#![cfg(test)]

use std::path::Path;

use chrono::{DateTime, NaiveDate};
use domain::places::{BERLIN, EDINBURGH};
use geo_types::Point;
use medallion::{
    COUNTRY, Country, DatasetRow, Geometry, Layer, Projector, Root, RunId, duckdb_country_view,
    duckdb_view, duckdb_zone_macro, geo_batch, geometry_fields, layers, write_run,
};

use crate::{
    ALL, AccelReadingRowV2, DeviceSessionRowV2, EvaluationEpisodeRowV1, EvaluationOutcomeRowV3,
    EvaluationRunRowV7, EvaluationSessionRowV3, EvaluationSkewRowV2, EvaluationSplitRowV1,
    EvaluationSummaryRowV3, ExtractManifestRowV3, GpsReadingRowV2, MotisPolylineRowV2,
    MotisSegmentRowV4, MotisSourceRowV5, OVERTURE_EXTRACT, RawSampleRow, SessionCrossingRowV3,
    SessionRowV3, SessionSampleRowV3, TrainSegmentRowV4, TrainSessionCrossingRowV1,
    TrainSessionRowV4, TrainSessionSampleRowV3, WaterCrossingRowV2,
};

struct Views {
    dataset: &'static str,
    sql: String,
    durations: &'static [&'static str],
    geometry: Geometry,
}

fn views_of<T: DatasetRow>(root: &Path) -> Views {
    let views: Vec<String> = std::iter::once(duckdb_view::<T>(root))
        .chain(
            Country::ALL
                .into_iter()
                .filter_map(|country| duckdb_country_view::<T>(root, country)),
        )
        .collect();
    Views {
        dataset: T::DATASET.name,
        sql: views.join("\n"),
        durations: T::DURATIONS,
        geometry: T::GEOMETRY,
    }
}

fn views(root: &Path) -> Vec<Views> {
    vec![
        views_of::<RawSampleRow>(root),
        views_of::<GpsReadingRowV2>(root),
        views_of::<AccelReadingRowV2>(root),
        views_of::<DeviceSessionRowV2>(root),
        views_of::<MotisSegmentRowV4>(root),
        views_of::<MotisPolylineRowV2>(root),
        views_of::<MotisSourceRowV5>(root),
        views_of::<TrainSegmentRowV4>(root),
        views_of::<SessionRowV3>(root),
        views_of::<SessionSampleRowV3>(root),
        views_of::<TrainSessionRowV4>(root),
        views_of::<TrainSessionSampleRowV3>(root),
        views_of::<WaterCrossingRowV2>(root),
        views_of::<SessionCrossingRowV3>(root),
        views_of::<TrainSessionCrossingRowV1>(root),
        views_of::<ExtractManifestRowV3>(root),
        views_of::<EvaluationRunRowV7>(root),
        views_of::<EvaluationSessionRowV3>(root),
        views_of::<EvaluationEpisodeRowV1>(root),
        views_of::<EvaluationOutcomeRowV3>(root),
        views_of::<EvaluationSummaryRowV3>(root),
        views_of::<EvaluationSkewRowV2>(root),
        views_of::<EvaluationSplitRowV1>(root),
    ]
}

fn views_sql(root: &Path) -> String {
    let zones: String = Country::ALL.into_iter().map(duckdb_zone_macro).collect();
    std::iter::once(zones)
        .chain(views(root).into_iter().map(|views| views.sql))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_dataset_outside_landing_has_a_view() {
    let mut viewed: Vec<&str> = views(Path::new("data/medallion"))
        .into_iter()
        .map(|views| views.dataset)
        .collect();
    let mut defined: Vec<&str> = ALL
        .iter()
        .filter(|dataset| dataset.layer != Layer::Landing && **dataset != OVERTURE_EXTRACT.info())
        .map(|dataset| dataset.name)
        .collect();
    viewed.sort_unstable();
    defined.sort_unstable();

    assert_eq!(viewed, defined);
}

#[test]
fn the_checked_in_views_are_those_the_row_types_generate() {
    let generated = views_sql(Path::new("data/medallion"));
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../views.sql");
    let held = std::fs::read_to_string(&path).unwrap_or_default();

    if held != generated {
        std::fs::write(&path, &generated).expect("write views.sql");
        panic!(
            "{} differed from the views the row types generate, and now holds them",
            path.display()
        );
    }
}

const DAY: &str = "2026-11-06";
const RUN: &str = "00000000-0000-0000-0000-000000000001";

fn point_in(country: Country) -> Point<f64> {
    match country {
        Country::Germany => BERLIN,
        Country::UnitedKingdom => EDINBURGH,
    }
}

async fn append_example<T: DatasetRow>(root: &Root) {
    let dataset = T::DATASET
        .partition_levels()
        .into_iter()
        .fold(root.rows_of::<T>(), |dataset, key| {
            dataset.partition(key, DAY).expect("a partition")
        });
    let batch = medallion::batch(&[T::example()]).expect("a batch of the example");
    dataset
        .append(DateTime::UNIX_EPOCH, &[batch])
        .await
        .expect("the example appended");
}

async fn write_run_example<T: DatasetRow<Layer = layers::Gold>>(root: &Root) {
    let run_date: NaiveDate = DAY.parse().expect("a date");
    write_run(
        root,
        run_date,
        &RunId::new(RUN).expect("a run id"),
        &[T::example()],
    )
    .await
    .expect("the example written in a run");
}

async fn write_geometry_examples<R: DatasetRow<Layer = layers::Silver>>(root: &Root) {
    for country in Country::ALL {
        let lat_lon = point_in(country);
        let projected = Projector::for_country(country)
            .expect("a projector for the country")
            .project(&lat_lon)
            .expect("the point projected");
        let [lat_lon_field, projected_field] =
            geometry_fields(country).expect("the country's geometry fields");
        let batch = geo_batch(
            &[R::example()],
            &[
                (lat_lon_field, &[lat_lon][..]),
                (projected_field, &[projected][..]),
            ],
        )
        .expect("a batch of the example");
        let dataset = R::DATASET
            .partition_levels()
            .into_iter()
            .filter(|key| *key != COUNTRY)
            .fold(
                root.rows_of::<R>()
                    .partition(COUNTRY, country)
                    .expect("a country partition"),
                |dataset, key| dataset.partition(key, DAY).expect("a partition"),
            );
        dataset
            .replace_with_geo(&[batch])
            .await
            .expect("the example written in the country");
    }
}

fn type_of(connection: &duckdb::Connection, view: &str, column: &str) -> String {
    connection
        .query_row(
            &format!("SELECT typeof(\"{column}\") FROM {view} LIMIT 1"),
            [],
            |row| row.get(0),
        )
        .unwrap_or_else(|error| panic!("{view}.{column}: {error}"))
}

fn columns_of(connection: &duckdb::Connection, view: &str) -> Vec<String> {
    let mut statement = connection
        .prepare(&format!("SELECT column_name FROM (DESCRIBE {view})"))
        .expect("a description of the view");
    statement
        .query_map([], |row| row.get(0))
        .expect("the view's columns")
        .collect::<Result<_, _>>()
        .expect("each column's name")
}

fn epsg_of(geometry_type: &str) -> serde_json::Value {
    let projjson = geometry_type
        .strip_prefix("GEOMETRY('")
        .and_then(|rest| rest.strip_suffix("')"))
        .unwrap_or_else(|| panic!("not a geometry with a CRS: {geometry_type}"));
    let projjson: serde_json::Value = serde_json::from_str(projjson).expect("a PROJJSON CRS");
    projjson["id"].clone()
}

#[tokio::test]
async fn every_view_reads_each_duration_as_an_interval_and_each_geometry_in_its_crs() {
    let tmp = tempfile::tempdir().expect("a temporary directory");
    let root = Root::new(tmp.path());
    append_example::<RawSampleRow>(&root).await;
    append_example::<GpsReadingRowV2>(&root).await;
    append_example::<AccelReadingRowV2>(&root).await;
    append_example::<DeviceSessionRowV2>(&root).await;
    append_example::<MotisSegmentRowV4>(&root).await;
    append_example::<MotisPolylineRowV2>(&root).await;
    append_example::<MotisSourceRowV5>(&root).await;
    append_example::<SessionCrossingRowV3>(&root).await;
    append_example::<TrainSessionCrossingRowV1>(&root).await;
    append_example::<ExtractManifestRowV3>(&root).await;
    write_run_example::<EvaluationRunRowV7>(&root).await;
    write_run_example::<EvaluationSessionRowV3>(&root).await;
    write_run_example::<EvaluationEpisodeRowV1>(&root).await;
    write_run_example::<EvaluationOutcomeRowV3>(&root).await;
    write_run_example::<EvaluationSummaryRowV3>(&root).await;
    write_run_example::<EvaluationSkewRowV2>(&root).await;
    write_run_example::<EvaluationSplitRowV1>(&root).await;
    write_geometry_examples::<TrainSegmentRowV4>(&root).await;
    write_geometry_examples::<SessionRowV3>(&root).await;
    write_geometry_examples::<SessionSampleRowV3>(&root).await;
    write_geometry_examples::<TrainSessionRowV4>(&root).await;
    write_geometry_examples::<TrainSessionSampleRowV3>(&root).await;
    write_geometry_examples::<WaterCrossingRowV2>(&root).await;

    let connection = duckdb::Connection::open_in_memory().expect("a DuckDB connection");
    connection
        .execute_batch(&views_sql(tmp.path()))
        .expect("every view created");

    for views in views(tmp.path()) {
        let dataset = views.dataset;
        let country_views: Vec<String> = match views.geometry {
            Geometry::Absent => vec![],
            Geometry::LatLonAndProjected => {
                assert_eq!(
                    type_of(&connection, dataset, "geometry"),
                    "GEOMETRY('OGC:CRS84')",
                    "{dataset}"
                );
                assert!(
                    !columns_of(&connection, dataset).contains(&"geometry_projected".to_string()),
                    "{dataset} reads a projected geometry across countries"
                );
                let country_views = [
                    (format!("{dataset}_de"), 25832),
                    (format!("{dataset}_gb"), 25830),
                ];
                for (view, code) in &country_views {
                    assert_eq!(
                        type_of(&connection, view, "geometry"),
                        "GEOMETRY('OGC:CRS84')",
                        "{view}"
                    );
                    assert_eq!(
                        epsg_of(&type_of(&connection, view, "geometry_projected")),
                        serde_json::json!({"authority": "EPSG", "code": code}),
                        "{view}"
                    );
                }
                country_views.map(|(view, _)| view).to_vec()
            }
        };
        for view in std::iter::once(dataset.to_string()).chain(country_views) {
            for duration in views.durations {
                assert_eq!(
                    type_of(&connection, &view, duration),
                    "INTERVAL",
                    "{view}.{duration}"
                );
            }
        }
    }
}
