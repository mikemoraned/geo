use std::path::Path;

use crate::geo::{GEOMETRY, PROJECTED_GEOMETRY};
use crate::rows::{DatasetRow, Geometry};

pub fn duckdb_view<T: DatasetRow>(root: &Path) -> String {
    let files = root
        .join(T::DATASET.layer().as_str())
        .join(T::DATASET.name)
        .join("**/*.parquet");
    format!(
        "CREATE OR REPLACE VIEW {name} AS\n\
         SELECT *{columns}\n\
         FROM read_parquet('{files}', hive_partitioning = true);\n",
        name = T::DATASET.name,
        columns = converted_columns::<T>(),
        files = files.display().to_string().replace('\'', "''"),
    )
}

fn converted_columns<T: DatasetRow>() -> String {
    let (excluded, geometry) = match T::GEOMETRY {
        Geometry::Absent => (None, None),
        Geometry::LatLonAndProjected => (
            Some(quoted(PROJECTED_GEOMETRY)),
            Some(format!(
                "ST_SetCRS({lat_lon}, 'OGC:CRS84') AS {lat_lon}",
                lat_lon = quoted(GEOMETRY)
            )),
        ),
    };
    let replaced: Vec<String> = geometry
        .into_iter()
        .chain(T::DURATIONS.iter().map(|name| {
            format!(
                "to_milliseconds({column}) AS {column}",
                column = quoted(name)
            )
        }))
        .collect();
    let excluded = excluded
        .map(|columns| format!(" EXCLUDE ({columns})"))
        .unwrap_or_default();
    let replaced = if replaced.is_empty() {
        String::new()
    } else {
        format!(" REPLACE ({})", replaced.join(", "))
    };
    format!("{excluded}{replaced}")
}

fn quoted(column: &str) -> String {
    format!("\"{column}\"")
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, TimeDelta, Utc};
    use serde::{Deserialize, Serialize};

    use super::*;
    use crate::country::COUNTRY;
    use crate::dataset::DatasetSpec;
    use crate::layer::layers;
    use crate::rows::{Geometry, Row};

    #[derive(Serialize, Deserialize)]
    struct ManifestRow {
        extract_id: String,
    }

    impl Row for ManifestRow {
        fn example() -> Self {
            ManifestRow {
                extract_id: "example".to_string(),
            }
        }
    }

    impl DatasetRow for ManifestRow {
        type Layer = layers::Bronze;
        const DATASET: DatasetSpec<Self::Layer> = DatasetSpec::unpartitioned("manifest");
    }

    #[derive(Serialize, Deserialize)]
    struct SkewRow {
        #[serde(with = "crate::duration::milliseconds")]
        offset_median: TimeDelta,
        #[serde(with = "crate::duration::milliseconds_option")]
        offset_p90: Option<TimeDelta>,
    }

    impl Row for SkewRow {
        const DURATIONS: &'static [&'static str] = &["offset_median", "offset_p90"];

        fn example() -> Self {
            SkewRow {
                offset_median: TimeDelta::zero(),
                offset_p90: Some(TimeDelta::zero()),
            }
        }
    }

    impl DatasetRow for SkewRow {
        type Layer = layers::Gold;
        const DATASET: DatasetSpec<Self::Layer> = DatasetSpec::partitioned("skew", "run_date");
    }

    #[derive(Serialize, Deserialize)]
    struct CrossingRow {
        crossing_id: String,
    }

    impl Row for CrossingRow {
        fn example() -> Self {
            CrossingRow {
                crossing_id: "example".to_string(),
            }
        }
    }

    impl DatasetRow for CrossingRow {
        type Layer = layers::Silver;
        const DATASET: DatasetSpec<Self::Layer> = DatasetSpec::partitioned("crossing", COUNTRY);
        const GEOMETRY: Geometry = Geometry::LatLonAndProjected;
    }

    #[derive(Serialize, Deserialize)]
    struct StayRow {
        #[serde(with = "chrono::serde::ts_milliseconds")]
        started_at: DateTime<Utc>,
        #[serde(with = "crate::duration::milliseconds")]
        duration: TimeDelta,
    }

    impl Row for StayRow {
        const INSTANTS: &'static [&'static str] = &["started_at"];
        const DURATIONS: &'static [&'static str] = &["duration"];

        fn example() -> Self {
            StayRow {
                started_at: DateTime::UNIX_EPOCH,
                duration: TimeDelta::zero(),
            }
        }
    }

    impl DatasetRow for StayRow {
        type Layer = layers::Silver;
        const DATASET: DatasetSpec<Self::Layer> = DatasetSpec::partitioned("stay", "start_date");
        const GEOMETRY: Geometry = Geometry::LatLonAndProjected;
    }

    fn root() -> &'static Path {
        Path::new("data/medallion")
    }

    #[test]
    fn a_dataset_of_plain_columns_is_viewed_as_its_files_hold_it() {
        assert_eq!(
            duckdb_view::<ManifestRow>(root()),
            "CREATE OR REPLACE VIEW manifest AS\n\
             SELECT *\n\
             FROM read_parquet('data/medallion/bronze/manifest/**/*.parquet', hive_partitioning = true);\n"
        );
    }

    #[test]
    fn each_duration_is_read_as_an_interval_from_its_milliseconds() {
        assert_eq!(
            duckdb_view::<SkewRow>(root()),
            "CREATE OR REPLACE VIEW skew AS\n\
             SELECT * REPLACE (to_milliseconds(\"offset_median\") AS \"offset_median\", to_milliseconds(\"offset_p90\") AS \"offset_p90\")\n\
             FROM read_parquet('data/medallion/gold/skew/**/*.parquet', hive_partitioning = true);\n"
        );
    }

    #[test]
    fn the_lat_lon_geometry_is_set_to_crs84_and_the_projected_one_is_left_out() {
        assert_eq!(
            duckdb_view::<CrossingRow>(root()),
            "CREATE OR REPLACE VIEW crossing AS\n\
             SELECT * EXCLUDE (\"geometry_projected\") REPLACE (ST_SetCRS(\"geometry\", 'OGC:CRS84') AS \"geometry\")\n\
             FROM read_parquet('data/medallion/silver/crossing/**/*.parquet', hive_partitioning = true);\n"
        );
    }

    #[test]
    fn a_geometry_and_a_duration_are_both_converted() {
        assert_eq!(
            duckdb_view::<StayRow>(root()),
            "CREATE OR REPLACE VIEW stay AS\n\
             SELECT * EXCLUDE (\"geometry_projected\") REPLACE (ST_SetCRS(\"geometry\", 'OGC:CRS84') AS \"geometry\", to_milliseconds(\"duration\") AS \"duration\")\n\
             FROM read_parquet('data/medallion/silver/stay/**/*.parquet', hive_partitioning = true);\n"
        );
    }

    #[test]
    fn a_quote_in_the_root_is_escaped() {
        assert_eq!(
            duckdb_view::<ManifestRow>(Path::new("o'brien")),
            "CREATE OR REPLACE VIEW manifest AS\n\
             SELECT *\n\
             FROM read_parquet('o''brien/bronze/manifest/**/*.parquet', hive_partitioning = true);\n"
        );
    }
}
