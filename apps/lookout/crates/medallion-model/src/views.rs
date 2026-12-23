#![cfg(test)]

use std::path::{Path, PathBuf};

use medallion::{Country, DatasetRow, Layer, duckdb_country_view, duckdb_view, duckdb_zone_macro};

use crate::{
    ALL, AccelReadingRowV2, DeviceSessionRowV2, EvaluationEpisodeRowV1, EvaluationOutcomeRowV3,
    EvaluationRunRowV7, EvaluationSessionRowV3, EvaluationSkewRowV2, EvaluationSplitRowV1,
    EvaluationSummaryRowV3, ExtractManifestRowV3, GpsReadingRowV2, MotisPolylineRowV2,
    MotisSegmentRowV4, MotisSourceRowV5, OVERTURE_EXTRACT, RawSampleRow, SessionCrossingRowV3,
    SessionRowV3, SessionSampleRowV3, TrainSegmentRowV4, TrainSessionCrossingRowV1,
    TrainSessionRowV4, TrainSessionSampleRowV3, WaterCrossingRowV2,
};

fn views_of<T: DatasetRow>(root: &Path) -> (&'static str, String) {
    let views: Vec<String> = std::iter::once(duckdb_view::<T>(root))
        .chain(
            Country::ALL
                .into_iter()
                .filter_map(|country| duckdb_country_view::<T>(root, country)),
        )
        .collect();
    (T::DATASET.name, views.join("\n"))
}

pub(crate) fn views(root: &Path) -> Vec<(&'static str, String)> {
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

pub(crate) fn views_sql(root: &Path) -> String {
    let zones: String = Country::ALL.into_iter().map(duckdb_zone_macro).collect();
    std::iter::once(zones)
        .chain(views(root).into_iter().map(|(_, views)| views))
        .collect::<Vec<_>>()
        .join("\n")
}

fn checked_in() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../views.sql")
}

#[test]
fn every_dataset_outside_landing_has_a_view() {
    let mut viewed: Vec<&str> = views(Path::new("data/medallion"))
        .into_iter()
        .map(|(name, _)| name)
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
    let path = checked_in();
    let held = std::fs::read_to_string(&path).unwrap_or_default();

    if held != generated {
        std::fs::write(&path, &generated).expect("write views.sql");
        panic!(
            "{} differed from the views the row types generate, and now holds them",
            path.display()
        );
    }
}
