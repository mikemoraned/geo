use std::path::Path;

use crate::country::{COUNTRY, Country};
use crate::geo::{GEOMETRY, PROJECTED_GEOMETRY};
use crate::path::Root;
use crate::rows::{DatasetRow, Geometry};

pub fn duckdb_view<T: DatasetRow>(root: &Path) -> String {
    let (excluded, replaced): (Vec<String>, Vec<String>) = match T::GEOMETRY {
        Geometry::Absent => (vec![], durations::<T>().collect()),
        Geometry::LatLonAndProjected => (
            vec![quoted(PROJECTED_GEOMETRY)],
            std::iter::once(lat_lon_crs())
                .chain(durations::<T>())
                .collect(),
        ),
    };
    view(
        T::DATASET.name,
        &excluded,
        &replaced,
        &Root::new(root).rows_of::<T>().dir(),
    )
}

pub fn duckdb_country_view<T: DatasetRow>(root: &Path, country: Country) -> Option<String> {
    match T::GEOMETRY {
        Geometry::Absent => None,
        Geometry::LatLonAndProjected => {
            #[expect(
                clippy::unwrap_used,
                reason = "a country's code is a valid partition value"
            )]
            let of_country = Root::new(root)
                .rows_of::<T>()
                .partition(COUNTRY, country)
                .unwrap();
            Some(view(
                &format!("{}_{}", T::DATASET.name, country.code().to_lowercase()),
                &[],
                &[lat_lon_crs(), projected_crs(country)]
                    .into_iter()
                    .chain(durations::<T>())
                    .collect::<Vec<_>>(),
                &of_country.dir(),
            ))
        }
    }
}

pub fn duckdb_zone_macro(country: Country) -> String {
    let projjson: String = country
        .projected_projjson()
        .lines()
        .map(str::trim)
        .collect();
    format!(
        "CREATE OR REPLACE MACRO {zone}() AS '{projjson}';\n",
        zone = zone_macro(country),
        projjson = projjson.replace('\'', "''"),
    )
}

fn view(name: &str, excluded: &[String], replaced: &[String], dir: &Path) -> String {
    format!(
        "CREATE OR REPLACE VIEW {name} AS\n\
         SELECT *{excluded}{replaced}\n\
         FROM read_parquet('{files}', hive_partitioning = true);\n",
        excluded = clause("EXCLUDE", excluded),
        replaced = clause("REPLACE", replaced),
        files = dir
            .join("**/*.parquet")
            .display()
            .to_string()
            .replace('\'', "''"),
    )
}

fn lat_lon_crs() -> String {
    format!(
        "ST_SetCRS({column}, 'OGC:CRS84') AS {column}",
        column = quoted(GEOMETRY)
    )
}

fn projected_crs(country: Country) -> String {
    format!(
        "ST_SetCRS({column}, {zone}()) AS {column}",
        column = quoted(PROJECTED_GEOMETRY),
        zone = zone_macro(country),
    )
}

fn zone_macro(country: Country) -> String {
    format!("epsg_{}", country.projected_epsg())
}

fn durations<T: DatasetRow>() -> impl Iterator<Item = String> {
    T::DURATIONS.iter().map(|name| {
        format!(
            "to_milliseconds({column}) AS {column}",
            column = quoted(name)
        )
    })
}

fn clause(keyword: &str, columns: &[String]) -> String {
    if columns.is_empty() {
        String::new()
    } else {
        format!(" {keyword} ({})", columns.join(", "))
    }
}

fn quoted(column: &str) -> String {
    format!("\"{column}\"")
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, TimeDelta, Utc};
    use serde::{Deserialize, Serialize};

    use super::*;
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
    fn a_country_view_sets_each_geometry_to_its_crs() {
        assert_eq!(
            duckdb_country_view::<CrossingRow>(root(), Country::Germany).as_deref(),
            Some(
                "CREATE OR REPLACE VIEW crossing_de AS\n\
                 SELECT * REPLACE (ST_SetCRS(\"geometry\", 'OGC:CRS84') AS \"geometry\", ST_SetCRS(\"geometry_projected\", epsg_25832()) AS \"geometry_projected\")\n\
                 FROM read_parquet('data/medallion/silver/crossing/country=DE/**/*.parquet', hive_partitioning = true);\n"
            )
        );
    }

    #[test]
    fn a_country_view_names_the_zone_of_its_country() {
        assert_eq!(
            duckdb_country_view::<CrossingRow>(root(), Country::UnitedKingdom).as_deref(),
            Some(
                "CREATE OR REPLACE VIEW crossing_gb AS\n\
                 SELECT * REPLACE (ST_SetCRS(\"geometry\", 'OGC:CRS84') AS \"geometry\", ST_SetCRS(\"geometry_projected\", epsg_25830()) AS \"geometry_projected\")\n\
                 FROM read_parquet('data/medallion/silver/crossing/country=GB/**/*.parquet', hive_partitioning = true);\n"
            )
        );
    }

    #[test]
    fn a_country_view_converts_each_duration() {
        assert_eq!(
            duckdb_country_view::<StayRow>(root(), Country::Germany).as_deref(),
            Some(
                "CREATE OR REPLACE VIEW stay_de AS\n\
                 SELECT * REPLACE (ST_SetCRS(\"geometry\", 'OGC:CRS84') AS \"geometry\", ST_SetCRS(\"geometry_projected\", epsg_25832()) AS \"geometry_projected\", to_milliseconds(\"duration\") AS \"duration\")\n\
                 FROM read_parquet('data/medallion/silver/stay/country=DE/**/*.parquet', hive_partitioning = true);\n"
            )
        );
    }

    #[test]
    fn a_dataset_without_a_projected_geometry_has_no_country_view() {
        assert_eq!(
            duckdb_country_view::<SkewRow>(root(), Country::Germany),
            None
        );
    }

    #[test]
    fn a_zone_macro_returns_the_zone_projjson_on_one_line() {
        let defined = duckdb_zone_macro(Country::Germany);

        let projjson = defined
            .strip_prefix("CREATE OR REPLACE MACRO epsg_25832() AS '")
            .and_then(|rest| rest.strip_suffix("';\n"))
            .unwrap_or_else(|| panic!("not a macro of epsg_25832: {defined}"));
        assert!(!projjson.contains('\n'), "{projjson}");
        let projjson: serde_json::Value = serde_json::from_str(projjson).unwrap();
        assert_eq!(projjson["name"], "ETRS89 / UTM zone 32N");
        assert_eq!(
            projjson["id"],
            serde_json::json!({"authority": "EPSG", "code": 25832})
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
