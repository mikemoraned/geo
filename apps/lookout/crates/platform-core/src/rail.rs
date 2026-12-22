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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lines::fixtures::*;

    const RAIL_A_KILOMETRE_LONG: [(f64, f64); 2] = [(13.73, 51.04), (13.73, 51.049)];

    #[test]
    fn a_long_rail_line_gains_points_no_further_than_200_m_apart_between_its_ends() {
        let rail = LineString::from(RAIL_A_KILOMETRE_LONG.to_vec());
        let tile = TileWkb::new(written(rail.into())).expect("a line");

        let rail = Rail::from_tiles(vec![tile]);

        let [line] = rail.lines() else {
            panic!("one line, not {:?}", rail.lines());
        };
        assert!(longest_segment_metres(line) <= 200.0, "{line:?}");
        assert_eq!(
            line.0.first().map(|coord| (coord.x, coord.y)),
            Some((13.73, 51.04))
        );
        assert_eq!(
            line.0.last().map(|coord| (coord.x, coord.y)),
            Some((13.73, 51.049))
        );
    }
}
