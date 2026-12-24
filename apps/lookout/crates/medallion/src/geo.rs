use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::Arc;

use datafusion::execution::SendableRecordBatchStream;
use futures::StreamExt;

use crate::country::Country;
use crate::layer::Layer;
use crate::rows::{DatasetRow, Geometry, Row, RowError, batch, fields};
use crate::write::WriteError;
use arrow::array::{Array, ArrayRef, BinaryArray, RecordBatch};
use arrow::datatypes::{DataType, Field, FieldRef, Schema, SchemaRef};
use geoarrow_schema::{Crs, Metadata, WkbType};
use geoparquet::writer::{GeoParquetRecordBatchEncoder, GeoParquetWriterOptions};
use object_store::ObjectStore;
use object_store::path::Path as ObjectPath;
use parquet::arrow::AsyncArrowWriter;
use parquet::arrow::async_writer::ParquetObjectWriter;
use serde::Serialize;

const CRS84_PROJJSON: &str = include_str!("crs84.projjson.json");

const CRS84_EPSG: u16 = 4326;

pub const GEOMETRY: &str = "geometry";

pub const PROJECTED_GEOMETRY: &str = "geometry_projected";

#[derive(Debug, thiserror::Error)]
pub enum GeoError {
    #[error("the bundled CRS84 PROJJSON is not valid json: {0}")]
    Crs(#[from] serde_json::Error),
    #[error("geoarrow error: {0}")]
    GeoArrow(#[from] geoarrow_schema::error::GeoArrowError),
    #[error(transparent)]
    Write(#[from] WriteError),
    #[error("parquet error: {0}")]
    Parquet(#[from] parquet::errors::ParquetError),
    #[error("projecting geometry: {0}")]
    Projection(#[from] proj4rs::errors::Error),
    #[error("wkb error: {0}")]
    Wkb(#[from] wkb::error::WkbError),
    #[error("reading the column: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    #[error("no geometry column named {0}")]
    NoSuchColumn(String),
    #[error("reading the batches to write: {0}")]
    DataFusion(#[from] datafusion::error::DataFusionError),
    #[error(transparent)]
    Row(#[from] RowError),
    #[error("building the columns: {0}")]
    Encode(#[from] serde_arrow::Error),
}

pub fn wkb_field(name: &str) -> Result<Field, GeoError> {
    let crs = Crs::from_projjson(serde_json::from_str(CRS84_PROJJSON)?);
    let metadata = Arc::new(Metadata::new(crs, None));
    Ok(Field::new(name, DataType::Binary, true).with_extension_type(WkbType::new(metadata)))
}

pub fn projected_wkb_field(name: &str, country: Country) -> Result<Field, GeoError> {
    let crs = Crs::from_projjson(serde_json::from_str(country.projected_projjson())?);
    let metadata = Arc::new(Metadata::new(crs, None));
    Ok(Field::new(name, DataType::Binary, true).with_extension_type(WkbType::new(metadata)))
}

pub fn geometry_fields(country: Country) -> Result<[Field; 2], GeoError> {
    Ok([
        wkb_field(GEOMETRY)?,
        projected_wkb_field(PROJECTED_GEOMETRY, country)?,
    ])
}

pub fn file_schema<T: DatasetRow>(country: Country) -> Result<SchemaRef, GeoError> {
    let none: &[geo_types::Point<f64>] = &[];
    let batch = match T::GEOMETRY {
        Geometry::Absent => batch::<T>(&[])?,
        Geometry::LatLonAndProjected => {
            let [plain, projected] = geometry_fields(country)?;
            geo_batch::<T, _>(&[], &[(plain, none), (projected, none)])?
        }
    };
    Ok(batch.schema())
}

pub struct Projector {
    country: Country,
    from: proj4rs::Proj,
    to: proj4rs::Proj,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZonedGeometry<G> {
    lat_lon: G,
    projected: G,
    country: Country,
}

impl<G> ZonedGeometry<G> {
    pub fn lat_lon(&self) -> &G {
        &self.lat_lon
    }

    pub fn projected(&self) -> &G {
        &self.projected
    }

    pub fn country(&self) -> Country {
        self.country
    }
}

impl Projector {
    pub fn for_country(country: Country) -> Result<Self, GeoError> {
        Ok(Self {
            country,
            from: proj4rs::Proj::from_epsg_code(CRS84_EPSG)?,
            to: proj4rs::Proj::from_epsg_code(country.projected_epsg())?,
        })
    }

    pub fn project<G>(&self, lat_lon: &G) -> Result<G, GeoError>
    where
        G: geo::MapCoords<f64, f64, Output = G>,
    {
        lat_lon.try_map_coords(|coord| {
            // proj4rs takes radians for a geographic system, whatever the source states.
            let mut point = (coord.x.to_radians(), coord.y.to_radians(), 0.0);
            proj4rs::transform::transform(&self.from, &self.to, &mut point)?;
            Ok::<_, GeoError>(geo_types::coord! { x: point.0, y: point.1 })
        })
    }

    pub fn zoned<G>(&self, lat_lon: G) -> Result<ZonedGeometry<G>, GeoError>
    where
        G: geo::MapCoords<f64, f64, Output = G>,
    {
        let projected = self.project(&lat_lon)?;
        Ok(ZonedGeometry {
            lat_lon,
            projected,
            country: self.country,
        })
    }
}

#[derive(Default)]
pub struct Projectors {
    by_country: HashMap<Country, Projector>,
}

impl Projectors {
    pub fn for_country(&mut self, country: Country) -> Result<&Projector, GeoError> {
        Ok(match self.by_country.entry(country) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(Projector::for_country(country)?),
        })
    }
}

pub fn wkb_column<'a, G>(
    field: Field,
    geometries: impl IntoIterator<Item = &'a G>,
) -> Result<(FieldRef, ArrayRef), GeoError>
where
    G: geo_traits::GeometryTrait<T = f64> + 'a,
{
    let encoded = geometries
        .into_iter()
        .map(|geometry| {
            let mut buf = Vec::new();
            wkb::writer::write_geometry(&mut buf, geometry, &wkb::writer::WriteOptions::default())?;
            Ok(buf)
        })
        .collect::<Result<Vec<_>, wkb::error::WkbError>>()?;
    Ok((
        Arc::new(field),
        Arc::new(BinaryArray::from_iter_values(encoded)),
    ))
}

pub fn geo_batch<T, G>(rows: &[T], geometry: &[(Field, &[G])]) -> Result<RecordBatch, GeoError>
where
    T: Row,
    G: geo_traits::GeometryTrait<T = f64>,
{
    let geometry = geometry
        .iter()
        .map(|(field, geometries)| wkb_column(field.clone(), *geometries))
        .collect::<Result<Vec<_>, _>>()?;
    batch_with_geometry_first::<T>(rows, geometry)
}

pub(crate) fn batch_with_geometry_first<T: Row>(
    rows: &(impl Serialize + ?Sized),
    geometry: Vec<(FieldRef, ArrayRef)>,
) -> Result<RecordBatch, GeoError> {
    let (mut columns, mut arrays): (Vec<FieldRef>, Vec<ArrayRef>) = geometry.into_iter().unzip();

    let own = fields::<T>()?;
    arrays.extend(serde_arrow::to_arrow(&own, rows)?);
    columns.extend(own);

    Ok(RecordBatch::try_new(
        Arc::new(Schema::new(columns)),
        arrays,
    )?)
}

pub fn geometries(
    batch: &RecordBatch,
    column: &str,
) -> Result<Vec<geo_types::Geometry<f64>>, GeoError> {
    let array = batch
        .column_by_name(column)
        .ok_or_else(|| GeoError::NoSuchColumn(column.to_string()))?;
    let binary = arrow::compute::cast(array, &DataType::Binary)?;
    let binary = binary
        .as_any()
        .downcast_ref::<BinaryArray>()
        .ok_or_else(|| GeoError::NoSuchColumn(column.to_string()))?;

    (0..binary.len())
        .map(|i| {
            let geometry = wkb::reader::read_wkb(binary.value(i))?;
            Ok(geo_traits::to_geo::ToGeoGeometry::to_geometry(&geometry))
        })
        .collect()
}

pub(crate) struct GeoParquetFile {
    encoder: GeoParquetRecordBatchEncoder,
    writer: AsyncArrowWriter<ParquetObjectWriter>,
}

impl GeoParquetFile {
    pub(crate) fn create(
        layer: Layer,
        store: Arc<dyn ObjectStore>,
        location: ObjectPath,
        schema: &Schema,
    ) -> Result<Self, GeoError> {
        let encoder =
            GeoParquetRecordBatchEncoder::try_new(schema, &GeoParquetWriterOptions::default())?;
        let writer = crate::write::writer_at(layer, store, location, encoder.target_schema())?;
        Ok(Self { encoder, writer })
    }

    pub(crate) async fn write(&mut self, batch: &RecordBatch) -> Result<(), GeoError> {
        let encoded = self.encoder.encode_record_batch(batch)?;
        self.writer
            .write(&encoded)
            .await
            .map_err(WriteError::from)?;
        Ok(())
    }

    pub(crate) async fn close(mut self) -> Result<(), GeoError> {
        self.writer
            .append_key_value_metadata(self.encoder.into_keyvalue()?);
        self.writer.close().await.map_err(WriteError::from)?;
        Ok(())
    }
}

pub(crate) async fn write_geo_batches(
    layer: Layer,
    store: Arc<dyn ObjectStore>,
    location: ObjectPath,
    batches: &[RecordBatch],
) -> Result<(), GeoError> {
    let Some(first) = batches.first() else {
        return Err(WriteError::Empty.into());
    };

    let mut file = GeoParquetFile::create(layer, store, location, first.schema().as_ref())?;
    for batch in batches {
        file.write(batch).await?;
    }
    file.close().await
}

pub(crate) async fn write_geo_stream(
    layer: Layer,
    store: Arc<dyn ObjectStore>,
    location: ObjectPath,
    mut batches: SendableRecordBatchStream,
) -> Result<usize, GeoError> {
    let mut file = GeoParquetFile::create(layer, store, location, batches.schema().as_ref())?;

    let mut rows = 0;
    while let Some(batch) = batches.next().await {
        let batch = batch?;
        rows += batch.num_rows();
        file.write(&batch).await?;
    }
    file.close().await?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use domain::places::{BERLIN, EDINBURGH, FRANKFURT};
    use serde::{Deserialize, Serialize};

    use super::*;
    use crate::dataset::DatasetSpec;
    use crate::layer::layers;
    use crate::rows::Geometry;

    #[derive(Serialize, Deserialize)]
    struct PlaceRow {
        place_id: String,
    }

    impl Row for PlaceRow {
        fn example() -> Self {
            PlaceRow {
                place_id: "example".to_string(),
            }
        }
    }

    impl DatasetRow for PlaceRow {
        type Layer = layers::Silver;
        const DATASET: DatasetSpec<Self::Layer> = DatasetSpec::partitioned("place", "seen_date");
        const GEOMETRY: Geometry = Geometry::LatLonAndProjected;
    }

    #[derive(Serialize, Deserialize)]
    struct NoteRow {
        note: String,
    }

    impl Row for NoteRow {
        fn example() -> Self {
            NoteRow {
                note: "example".to_string(),
            }
        }
    }

    impl DatasetRow for NoteRow {
        type Layer = layers::Silver;
        const DATASET: DatasetSpec<Self::Layer> = DatasetSpec::partitioned("note", "seen_date");
    }

    fn names(schema: &Schema) -> Vec<&str> {
        schema
            .fields()
            .iter()
            .map(|field| field.name().as_str())
            .collect()
    }

    #[test]
    fn a_file_lays_out_both_geometries_before_the_rows_columns() {
        let schema = file_schema::<PlaceRow>(Country::Germany).unwrap();

        assert_eq!(names(&schema), [GEOMETRY, PROJECTED_GEOMETRY, "place_id"]);
    }

    #[test]
    fn a_file_for_a_country_projects_into_that_countrys_crs() {
        let schema = file_schema::<PlaceRow>(Country::UnitedKingdom).unwrap();

        let projected = schema.field_with_name(PROJECTED_GEOMETRY).unwrap();
        let extension: serde_json::Value = serde_json::from_str(
            projected
                .metadata()
                .get("ARROW:extension:metadata")
                .unwrap(),
        )
        .unwrap();
        assert_eq!(extension["crs"]["id"]["code"], 25830);
    }

    #[test]
    fn a_file_without_geometry_holds_only_the_rows_columns() {
        let schema = file_schema::<NoteRow>(Country::Germany).unwrap();

        assert_eq!(names(&schema), ["note"]);
    }

    #[test]
    fn the_bundled_crs_is_projjson_for_crs84() {
        let crs: serde_json::Value = serde_json::from_str(CRS84_PROJJSON).unwrap();

        assert_eq!(crs["id"]["authority"], "OGC");
        assert_eq!(crs["id"]["code"], "CRS84");
        assert_eq!(crs["type"], "GeographicCRS");
    }

    #[test]
    fn a_projected_field_carries_the_projected_crs() {
        let field = projected_wkb_field("geometry_utm", Country::Germany).unwrap();

        let extension: serde_json::Value =
            serde_json::from_str(field.metadata().get("ARROW:extension:metadata").unwrap())
                .unwrap();
        assert_eq!(extension["crs"]["id"]["code"], 25832);
    }

    #[test]
    fn projecting_lat_lon_yields_metres_in_the_german_zone() {
        let projector = Projector::for_country(Country::Germany).unwrap();

        let projected = projector.project(&BERLIN).unwrap();

        assert!(
            (projected.x() - 798_809.63).abs() < 0.01
                && (projected.y() - 5_828_000.60).abs() < 0.01,
            "unexpected projection: {projected:?}"
        );
    }

    #[test]
    fn projecting_lat_lon_yields_metres_in_the_british_zone() {
        let projector = Projector::for_country(Country::UnitedKingdom).unwrap();

        let projected = projector.project(&EDINBURGH).unwrap();

        assert!(
            (projected.x() - 488_244.04).abs() < 0.01
                && (projected.y() - 6_200_892.57).abs() < 0.01,
            "unexpected projection: {projected:?}"
        );
    }

    #[test]
    fn projecting_a_line_string_projects_every_coordinate() {
        let projector = Projector::for_country(Country::Germany).unwrap();
        let line = geo_types::LineString::from(vec![BERLIN, FRANKFURT]);

        let projected = projector.project(&line).unwrap();

        let coords: Vec<_> = projected.coords().collect();
        assert!((coords[0].x - 798_809.63).abs() < 0.01);
        assert!((coords[1].x - 477_271.45).abs() < 0.01);
        assert!((coords[1].y - 5_551_012.24).abs() < 0.01);
    }

    #[test]
    fn a_zoned_geometry_holds_its_projection_under_the_projectors_country() {
        let projector = Projector::for_country(Country::Germany).unwrap();

        let zoned = projector.zoned(BERLIN).unwrap();

        assert_eq!(zoned.lat_lon(), &BERLIN);
        assert_eq!(zoned.projected(), &projector.project(&BERLIN).unwrap());
        assert_eq!(zoned.country(), Country::Germany);
    }

    #[test]
    fn projectors_give_each_country_its_own_zone() {
        let mut projectors = Projectors::default();

        let german = projectors
            .for_country(Country::Germany)
            .unwrap()
            .zoned(BERLIN)
            .unwrap();
        let british = projectors
            .for_country(Country::UnitedKingdom)
            .unwrap()
            .zoned(BERLIN)
            .unwrap();

        assert_eq!(german.country(), Country::Germany);
        assert_eq!(british.country(), Country::UnitedKingdom);
        assert_ne!(german.projected(), british.projected());
    }

    #[test]
    fn a_wkb_field_carries_the_geoarrow_extension_and_crs() {
        let field = wkb_field("geometry").unwrap();

        assert_eq!(
            field.metadata().get("ARROW:extension:name").unwrap(),
            "geoarrow.wkb"
        );
        let extension: serde_json::Value =
            serde_json::from_str(field.metadata().get("ARROW:extension:metadata").unwrap())
                .unwrap();
        assert_eq!(extension["crs"]["id"]["code"], "CRS84");
    }
}
