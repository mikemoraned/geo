//! ```no_run
//! use chrono::Utc;
//! use medallion::{DatasetRow, DatasetSpec, Row, layers};
//! use serde::{Deserialize, Serialize};
//!
//! const GPS_READING: DatasetSpec<layers::Bronze> =
//!     DatasetSpec::partitioned("gps_reading", "ingested_date");
//!
//! #[derive(Serialize, Deserialize)]
//! struct GpsReadingRow {
//!     device_id: String,
//!     t: i64,
//!     lat: f64,
//!     lon: f64,
//! }
//!
//! impl Row for GpsReadingRow {
//!     const INSTANTS: &'static [&'static str] = &["t"];
//!
//!     fn example() -> Self {
//!         GpsReadingRow {
//!             device_id: "example".to_string(),
//!             t: 0,
//!             lat: 0.0,
//!             lon: 0.0,
//!         }
//!     }
//! }
//!
//! impl DatasetRow for GpsReadingRow {
//!     type Layer = layers::Bronze;
//!     const DATASET: DatasetSpec<Self::Layer> = GPS_READING;
//! }
//!
//! # async fn append(rows: &[GpsReadingRow]) -> Result<(), Box<dyn std::error::Error>> {
//! let now = Utc::now();
//! medallion::Root::new(medallion::Root::default_path()?)
//!     .rows_of::<GpsReadingRow>()
//!     .on_date(now.date_naive())?
//!     .append_rows(now, rows)
//!     .await?;
//! # Ok(())
//! # }
//! ```

mod args;
mod country;
mod dataset;
mod derive;
mod duckdb;
pub mod duration;
mod fingerprint;
mod geo;
mod layer;
mod partition;
mod path;
mod query;
mod read;
mod rows;
mod run;
pub mod summary;
mod table;
mod write;

pub use args::MedallionArgs;
pub use country::{COUNTRY, Countries, Country, UnknownCountry};
pub use datafusion::scalar::ScalarValue;
pub use dataset::{DatasetInfo, DatasetSpec};
pub use derive::{
    GeometryRow, GeometryRowWriter, LatLonRow, write_lat_lon_rows, write_lat_lon_rows_by_country,
    write_rows,
};
pub use duckdb::{duckdb_country_view, duckdb_view, duckdb_zone_macro};
pub use fingerprint::{Fingerprint, FingerprintError, fingerprint_in};
pub use geo::{
    GEOMETRY, GeoError, PROJECTED_GEOMETRY, Projector, Projectors, ZonedGeometry, file_schema,
    geo_batch, geometries, geometry_fields, projected_wkb_field, wkb_column, wkb_field,
};
pub use layer::{Layer, LayerKind, Replaceable, layers};
pub use partition::{Partition, PartitionKey, PartitionValue, PathError};
pub use path::{
    AppendError, Dataset, LandedFile, LandingError, ReplaceError, Replaced, Root, Written,
    gold_version,
};
pub use query::{Query, QueryError, countries_of, rows_of_every_country, table_references};
pub use read::Read;
pub use rows::{
    DatasetRow, Dated, Geometry, Projection, Row, RowError, batch, fields, fields_of, from_batches,
};
pub use run::{NotARunId, RUN_DATE, RUN_ID, RunError, RunId, write_run, write_run_table};
pub use table::{GoldTarget, SilverTarget, TableError, TableWritten, write_table};
pub use write::WriteError;
