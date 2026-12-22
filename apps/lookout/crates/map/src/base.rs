use std::io::Write;

use arrow::array::RecordBatch;
use geo::unary_union;
use geo_types::Geometry as Shape;
use geojson::{Geometry, GeometryValue};
use medallion::{Country, GEOMETRY, GeoError, Query, QueryError, Root, geometries};
use medallion_model::{OVERTURE_EXTRACT, WATER_CROSSING_V2};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::feature::{Feature, FeatureError, Tippecanoe};

pub const BASE_MIN_ZOOM: u8 = 7;

#[derive(Debug, thiserror::Error)]
pub enum BaseError {
    #[error("reading the store: {0}")]
    Query(#[from] QueryError),
    #[error("{dataset} has not been derived yet, so there is no base map to draw")]
    Missing { dataset: &'static str },
    #[error(
        "{country}'s crossings name {named} distinct {layer} features, and their extracts hold \
         {found} of them"
    )]
    Unfound {
        layer: &'static str,
        country: Country,
        named: i64,
        found: usize,
    },
    #[error(transparent)]
    Geo(#[from] GeoError),
    #[error("reading a feature's properties: {0}")]
    Properties(#[from] serde_arrow::Error),
    #[error(transparent)]
    Feature(#[from] FeatureError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BaseWritten {
    pub rail: usize,
    pub water: usize,
}

#[derive(Debug, Serialize, Deserialize)]
struct RailProperties {
    #[serde(rename(deserialize = "overture_rail_class"))]
    class: Option<String>,
}

#[derive(Debug, Serialize)]
struct Unattributed {}

struct Layer {
    tippecanoe: Tippecanoe,
    theme: &'static str,
    of_type: &'static str,
    id: &'static str,
    described_by: &'static [&'static str],
}

const RAIL: Layer = Layer {
    tippecanoe: Tippecanoe {
        layer: "rail",
        minzoom: BASE_MIN_ZOOM,
        maxzoom: None,
    },
    theme: "transportation",
    of_type: "segment",
    id: "overture_rail_id",
    described_by: &["overture_rail_class"],
};

const WATER: Layer = Layer {
    tippecanoe: Tippecanoe {
        layer: "water",
        minzoom: BASE_MIN_ZOOM,
        maxzoom: None,
    },
    theme: "base",
    of_type: "water",
    id: "overture_water_id",
    described_by: &[],
};

const CROSSINGS: &str = "water_crossing_v2";
const FEATURE: &str = "feature";

pub async fn write_base_map(root: &Root, mut to: impl Write) -> Result<BaseWritten, BaseError> {
    let countries = medallion::countries_of(root, WATER_CROSSING_V2).await?;
    if countries.is_empty() {
        return Err(BaseError::Missing {
            dataset: WATER_CROSSING_V2.name,
        });
    }

    let mut written = BaseWritten::default();
    let mut water = Vec::new();
    for country in countries {
        written.rail += write_layer::<RailProperties>(root, country, &RAIL, &mut to).await?;
        for batch in &named(root, country, &WATER).await? {
            water.extend(geometries(batch, GEOMETRY)?);
        }
    }
    for shape in unioned(water) {
        Feature {
            tippecanoe: WATER.tippecanoe,
            geometry: Geometry::new(GeometryValue::from(&shape)),
            properties: Unattributed {},
        }
        .write_line(&mut to)?;
        written.water += 1;
    }
    Ok(written)
}

fn unioned(shapes: Vec<Shape<f64>>) -> Vec<Shape<f64>> {
    let mut polygons = Vec::new();
    let mut others = Vec::new();
    for shape in shapes {
        match shape {
            Shape::Polygon(polygon) => polygons.push(polygon),
            Shape::MultiPolygon(parts) => polygons.extend(parts),
            other => others.push(other),
        }
    }
    unary_union(&polygons)
        .into_iter()
        .map(Shape::Polygon)
        .chain(others)
        .collect()
}

async fn write_layer<P>(
    root: &Root,
    country: Country,
    layer: &Layer,
    mut to: impl Write,
) -> Result<usize, BaseError>
where
    P: DeserializeOwned + Serialize,
{
    let found = named(root, country, layer).await?;
    for batch in &found {
        let properties: Vec<P> = serde_arrow::from_record_batch(&without_geometry(batch)?)?;
        for (geometry, properties) in geometries(batch, GEOMETRY)?.iter().zip(properties) {
            Feature {
                tippecanoe: layer.tippecanoe,
                geometry: Geometry::new(GeometryValue::from(geometry)),
                properties,
            }
            .write_line(&mut to)?;
        }
    }
    Ok(found.iter().map(RecordBatch::num_rows).sum())
}

async fn named(
    root: &Root,
    country: Country,
    layer: &Layer,
) -> Result<Vec<RecordBatch>, BaseError> {
    let query = Query::new(root.clone());
    query
        .register_of_country(WATER_CROSSING_V2, CROSSINGS, country)
        .await?;
    query
        .register_within_every_partition(
            OVERTURE_EXTRACT,
            FEATURE,
            &[("theme", layer.theme), ("type", layer.of_type)],
        )
        .await?;

    let named = query
        .count(&format!(
            "SELECT COUNT(DISTINCT {id}) AS count FROM {CROSSINGS}",
            id = layer.id
        ))
        .await?;
    let found = query.sql(&named_features(layer)).await?;
    let found_rows: usize = found.iter().map(RecordBatch::num_rows).sum();
    if found_rows as i64 != named {
        return Err(BaseError::Unfound {
            layer: layer.tippecanoe.layer,
            country,
            named,
            found: found_rows,
        });
    }
    Ok(found)
}

fn named_features(layer: &Layer) -> String {
    let named: Vec<&str> = [layer.id]
        .into_iter()
        .chain(layer.described_by.iter().copied())
        .chain(["extract_id"])
        .collect();
    format!(
        "SELECT {columns}, {FEATURE}.{GEOMETRY}
         FROM (SELECT DISTINCT {listed} FROM {CROSSINGS}) AS named
         JOIN {FEATURE}
           ON {FEATURE}.id = named.{id} AND {FEATURE}.extract_id = named.extract_id",
        columns = named
            .iter()
            .map(|column| format!("named.{column}"))
            .collect::<Vec<_>>()
            .join(", "),
        listed = named.join(", "),
        id = layer.id,
    )
}

fn without_geometry(batch: &RecordBatch) -> Result<RecordBatch, GeoError> {
    let schema = batch.schema();
    let kept: Vec<usize> = (0..schema.fields().len())
        .filter(|index| schema.field(*index).name() != GEOMETRY)
        .collect();
    Ok(batch.project(&kept)?)
}

#[cfg(test)]
mod tests {
    use geo::Area;
    use geo_types::{LineString, Polygon, polygon};

    use super::*;

    fn square(west: f64, south: f64, side: f64) -> Polygon<f64> {
        polygon![
            (x: west, y: south),
            (x: west + side, y: south),
            (x: west + side, y: south + side),
            (x: west, y: south + side),
            (x: west, y: south),
        ]
    }

    fn areas(shapes: &[Shape<f64>]) -> Vec<f64> {
        shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Polygon(polygon) => Some(polygon.unsigned_area()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn overlapping_areas_become_one() {
        let shapes = unioned(vec![
            Shape::Polygon(square(0.0, 0.0, 2.0)),
            Shape::Polygon(square(1.0, 0.0, 2.0)),
        ]);

        assert_eq!(areas(&shapes), vec![6.0]);
    }

    #[test]
    fn the_parts_of_a_multipolygon_union_with_the_rest() {
        let shapes = unioned(vec![
            Shape::MultiPolygon(vec![square(0.0, 0.0, 2.0), square(10.0, 0.0, 1.0)].into()),
            Shape::Polygon(square(1.0, 0.0, 2.0)),
        ]);

        let mut found = areas(&shapes);
        found.sort_by(f64::total_cmp);
        assert_eq!(found, vec![1.0, 6.0]);
    }

    #[test]
    fn a_hole_survives_the_union() {
        let clockwise_hole = LineString::from(vec![
            (1.0, 1.0),
            (1.0, 2.0),
            (2.0, 2.0),
            (2.0, 1.0),
            (1.0, 1.0),
        ]);
        let holed = Polygon::new(
            square(0.0, 0.0, 4.0).exterior().clone(),
            vec![clockwise_hole],
        );

        let shapes = unioned(vec![Shape::Polygon(holed)]);

        assert_eq!(areas(&shapes), vec![15.0]);
        assert!(
            matches!(shapes.as_slice(), [Shape::Polygon(polygon)] if polygon.interiors().len() == 1)
        );
    }

    #[test]
    fn a_line_passes_unchanged() {
        let line = Shape::LineString(LineString::from(vec![(0.0, 0.0), (1.0, 1.0)]));

        assert_eq!(unioned(vec![line.clone()]), vec![line]);
    }
}
