use geo_types::{Geometry, LineString};

use crate::densify::densified;
use crate::lines::TileWkb;

#[derive(Debug, Clone, PartialEq)]
pub struct Rail {
    lines: Vec<LineString<f64>>,
}

impl Rail {
    pub(crate) fn from_tiles(tiles: Vec<TileWkb>) -> Self {
        Self {
            lines: tiles
                .into_iter()
                .flat_map(|tile| lines_of(tile.into_geometry()))
                .map(densified)
                .collect(),
        }
    }

    pub fn lines(&self) -> &[LineString<f64>] {
        &self.lines
    }
}

fn lines_of(geometry: Geometry<f64>) -> Vec<LineString<f64>> {
    match geometry {
        Geometry::LineString(line) => vec![line],
        Geometry::MultiLineString(lines) => lines.0,
        Geometry::GeometryCollection(members) => members.into_iter().flat_map(lines_of).collect(),
        Geometry::Point(_)
        | Geometry::MultiPoint(_)
        | Geometry::Line(_)
        | Geometry::Polygon(_)
        | Geometry::MultiPolygon(_)
        | Geometry::Rect(_)
        | Geometry::Triangle(_) => Vec::new(),
    }
}
