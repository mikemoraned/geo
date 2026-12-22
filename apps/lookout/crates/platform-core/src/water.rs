use geo_types::{Geometry, LineString, MultiPolygon};

use crate::lines::TileWkb;

#[derive(Debug, Clone, PartialEq)]
pub struct Water {
    areas: MultiPolygon<f64>,
    lines: Vec<LineString<f64>>,
}

impl Water {
    pub(crate) fn from_tiles(tiles: Vec<TileWkb>) -> Self {
        let mut water = Self {
            areas: MultiPolygon::new(Vec::new()),
            lines: Vec::new(),
        };
        for tile in tiles {
            water.take(tile.into_geometry());
        }
        water
    }

    fn take(&mut self, geometry: Geometry<f64>) {
        match geometry {
            Geometry::Polygon(polygon) => self.areas.0.push(polygon),
            Geometry::MultiPolygon(parts) => self.areas.0.extend(parts),
            Geometry::LineString(line) => self.lines.push(line),
            Geometry::MultiLineString(lines) => self.lines.extend(lines),
            Geometry::GeometryCollection(members) => {
                for member in members {
                    self.take(member);
                }
            }
            Geometry::Point(_)
            | Geometry::MultiPoint(_)
            | Geometry::Line(_)
            | Geometry::Rect(_)
            | Geometry::Triangle(_) => {}
        }
    }

    pub fn areas(&self) -> &MultiPolygon<f64> {
        &self.areas
    }

    pub fn lines(&self) -> &[LineString<f64>] {
        &self.lines
    }
}
