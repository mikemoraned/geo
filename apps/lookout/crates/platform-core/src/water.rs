use geo::orient::{Direction, Orient};
use geo::unary_union;
use geo_types::{Geometry, LineString, MultiPolygon, Polygon};

use crate::densify::densified;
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
        let right_handed: Vec<Polygon<f64>> = water
            .areas
            .into_iter()
            .map(|area| area.orient(Direction::Default))
            .collect();
        water.areas = densified(unary_union(&right_handed));
        water.lines = water.lines.into_iter().map(densified).collect();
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

#[cfg(test)]
mod tests {
    use geo::Area;
    use geo::winding_order::Winding;

    use super::*;
    use crate::lines::fixtures::*;

    const SQUARE_HALF_EAST: [(f64, f64); 5] = [
        (13.735, 51.04),
        (13.745, 51.04),
        (13.745, 51.05),
        (13.735, 51.05),
        (13.735, 51.04),
    ];
    const STREAM_WEST_OF_THE_STATION: [(f64, f64); 3] =
        [(13.72, 51.035), (13.725, 51.042), (13.722, 51.05)];

    fn tile(geometry: Geometry<f64>) -> TileWkb {
        TileWkb::new(written(geometry)).expect("a geometry wound as tiles wind it")
    }

    fn assert_area_near(polygon: &Polygon<f64>, expected: f64) {
        let actual = polygon.unsigned_area();
        assert!(
            (actual - expected).abs() < 1e-9,
            "{actual} is not {expected}"
        );
    }

    #[test]
    fn each_area_is_wound_by_the_right_hand_rule() {
        let water = Water::from_tiles(vec![tile(
            Polygon::new(reversed(ANTICLOCKWISE_SQUARE), vec![]).into(),
        )]);

        let [area] = water.areas().0.as_slice() else {
            panic!("one area, not {:?}", water.areas());
        };
        assert!(area.exterior().is_ccw(), "{area:?}");
    }

    #[test]
    fn two_overlapping_areas_show_as_one() {
        let water = Water::from_tiles(vec![
            tile(Polygon::new(reversed(ANTICLOCKWISE_SQUARE), vec![]).into()),
            tile(Polygon::new(reversed(SQUARE_HALF_EAST), vec![]).into()),
        ]);

        let [area] = water.areas().0.as_slice() else {
            panic!("one area, not {:?}", water.areas());
        };
        assert_area_near(area, 1.5e-4);
    }

    #[test]
    fn a_hole_survives_and_winds_clockwise() {
        let water = Water::from_tiles(vec![tile(
            Polygon::new(
                reversed(ANTICLOCKWISE_SQUARE),
                vec![reversed(CLOCKWISE_HOLE)],
            )
            .into(),
        )]);

        let [area] = water.areas().0.as_slice() else {
            panic!("one area, not {:?}", water.areas());
        };
        let [hole] = area.interiors() else {
            panic!("one hole, not {:?}", area.interiors());
        };
        assert!(hole.is_cw(), "{hole:?}");
        assert_area_near(area, 9.6e-5);
    }

    #[test]
    fn a_water_line_is_kept_unchanged() {
        let stream = LineString::from(STREAM_WEST_OF_THE_STATION.to_vec());

        let water = Water::from_tiles(vec![tile(stream.clone().into())]);

        assert_eq!(water.lines(), [stream]);
    }
}
