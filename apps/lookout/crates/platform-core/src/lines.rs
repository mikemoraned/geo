use domain::{Bbox, BboxError};
use geo::winding_order::{Winding, WindingOrder};
use geo::{Destination, Haversine};
use geo_traits::to_geo::ToGeoGeometry;
use geo_types::{Geometry, LineString, Point, Polygon};
use serde::{Deserialize, Serialize};
use serde_with::base64::Base64;
use serde_with::serde_as;
use uuid::Uuid;
use wkb::error::WkbError;
use wkb::writer::{WriteOptions, write_line_string};

use crate::app::Change;

const REACH_IN_RADII: f64 = 3.0;
const AHEAD_IN_RADII: f64 = 2.0;

#[derive(Debug, thiserror::Error)]
pub enum RefusedWkb {
    #[error(transparent)]
    Unreadable(#[from] WkbError),
    #[error("a polygon's exterior must run anticlockwise and its holes clockwise")]
    LeftHanded,
    #[error(
        "a polygon from a tile source must run its exterior clockwise and its holes anticlockwise"
    )]
    RightHanded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Encoded", into = "Encoded")]
pub struct Wkb(Vec<u8>);

impl Wkb {
    pub fn new(bytes: Vec<u8>) -> Result<Self, RefusedWkb> {
        let geometry = wkb::reader::read_wkb(&bytes)?.to_geometry();
        if !wound_as(&geometry, WindingOrder::CounterClockwise) {
            return Err(RefusedWkb::LeftHanded);
        }
        Ok(Self(bytes))
    }

    pub fn of_line(line: &LineString<f64>) -> Result<Self, WkbError> {
        let mut bytes = Vec::new();
        write_line_string(&mut bytes, line, &WriteOptions::default())?;
        Ok(Self(bytes))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Encoded", into = "Encoded")]
pub struct TileWkb(Vec<u8>);

impl TileWkb {
    pub fn new(bytes: Vec<u8>) -> Result<Self, RefusedWkb> {
        let geometry = wkb::reader::read_wkb(&bytes)?.to_geometry();
        if !wound_as(&geometry, WindingOrder::Clockwise) {
            return Err(RefusedWkb::RightHanded);
        }
        Ok(Self(bytes))
    }
}

impl TryFrom<Encoded> for TileWkb {
    type Error = RefusedWkb;

    fn try_from(Encoded(bytes): Encoded) -> Result<Self, RefusedWkb> {
        Self::new(bytes)
    }
}

impl From<TileWkb> for Encoded {
    fn from(TileWkb(bytes): TileWkb) -> Self {
        Self(bytes)
    }
}

impl From<TileWkb> for Wkb {
    fn from(TileWkb(bytes): TileWkb) -> Self {
        Self(bytes)
    }
}

impl AsRef<[u8]> for Wkb {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

#[serde_as]
#[derive(Serialize, Deserialize)]
struct Encoded(#[serde_as(as = "Base64")] Vec<u8>);

impl TryFrom<Encoded> for Wkb {
    type Error = RefusedWkb;

    fn try_from(Encoded(bytes): Encoded) -> Result<Self, RefusedWkb> {
        Self::new(bytes)
    }
}

fn wound_as(geometry: &Geometry<f64>, exterior: WindingOrder) -> bool {
    match geometry {
        Geometry::Polygon(polygon) => polygon_wound_as(polygon, exterior),
        Geometry::MultiPolygon(parts) => parts
            .iter()
            .all(|polygon| polygon_wound_as(polygon, exterior)),
        Geometry::GeometryCollection(members) => {
            members.iter().all(|member| wound_as(member, exterior))
        }
        _ => true,
    }
}

fn polygon_wound_as(polygon: &Polygon<f64>, exterior: WindingOrder) -> bool {
    let hole = match exterior {
        WindingOrder::Clockwise => WindingOrder::CounterClockwise,
        WindingOrder::CounterClockwise => WindingOrder::Clockwise,
    };
    polygon.exterior().winding_order() != Some(hole)
        && polygon
            .interiors()
            .iter()
            .all(|ring| ring.winding_order() != Some(exterior))
}

impl From<Wkb> for Encoded {
    fn from(Wkb(bytes): Wkb) -> Self {
        Self(bytes)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RequestId(Uuid);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Asked {
    pub(crate) id: RequestId,
    pub(crate) area: Bbox,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Nearby<T> {
    reach: Reach,
    requests: Requests<T>,
}

impl<T> Nearby<T> {
    pub(crate) fn follow(
        &mut self,
        fix: Point<f64>,
        radius_metres: f64,
    ) -> Result<Option<Asked>, BboxError> {
        Ok(self.reach.next(fix, radius_metres)?.map(|area| Asked {
            id: self.requests.ask(),
            area,
        }))
    }

    pub(crate) fn received(&mut self, id: RequestId, answer: T) -> Change {
        self.requests.answered(id, answer)
    }

    pub(crate) fn shown(&self) -> &T {
        self.requests.answer()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Reach {
    asked: Option<Bbox>,
}

impl Reach {
    fn next(&mut self, fix: Point<f64>, radius_metres: f64) -> Result<Option<Bbox>, BboxError> {
        let ahead = around(fix, AHEAD_IN_RADII * radius_metres)?;
        if self.asked.is_some_and(|asked| {
            asked.contains(ahead.min().into()) && asked.contains(ahead.max().into())
        }) {
            return Ok(None);
        }
        let area = around(fix, REACH_IN_RADII * radius_metres)?;
        self.asked = Some(area);
        Ok(Some(area))
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Requests<T> {
    reset: Uuid,
    made: u32,
    latest: Option<RequestId>,
    answer: T,
}

impl<T: Default> Default for Requests<T> {
    fn default() -> Self {
        Self {
            reset: Uuid::new_v4(),
            made: 0,
            latest: None,
            answer: T::default(),
        }
    }
}

impl<T> Requests<T> {
    fn ask(&mut self) -> RequestId {
        let id = RequestId(Uuid::new_v5(&self.reset, &self.made.to_be_bytes()));
        self.made = self.made.wrapping_add(1);
        self.latest = Some(id);
        id
    }

    fn answered(&mut self, id: RequestId, answer: T) -> Change {
        if self.latest == Some(id) {
            self.answer = answer;
            Change::moved()
        } else {
            Change::Unchanged
        }
    }

    fn answer(&self) -> &T {
        &self.answer
    }
}

fn around(centre: Point<f64>, metres: f64) -> Result<Bbox, BboxError> {
    let [north, east, south, west] =
        [0.0, 90.0, 180.0, 270.0].map(|bearing| Haversine.destination(centre, bearing, metres));
    Bbox::new(west.x(), south.y(), east.x(), north.y())
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;

    pub(crate) const RAIL_BY_THE_STATION: [(f64, f64); 2] = [(13.73, 51.04), (13.74, 51.05)];
    pub(crate) const ANTICLOCKWISE_SQUARE: [(f64, f64); 5] = [
        (13.73, 51.04),
        (13.74, 51.04),
        (13.74, 51.05),
        (13.73, 51.05),
        (13.73, 51.04),
    ];
    pub(crate) const CLOCKWISE_HOLE: [(f64, f64); 5] = [
        (13.734, 51.044),
        (13.734, 51.046),
        (13.736, 51.046),
        (13.736, 51.044),
        (13.734, 51.044),
    ];

    pub(crate) fn ring(points: [(f64, f64); 5]) -> LineString<f64> {
        LineString::from(points.to_vec())
    }

    pub(crate) fn reversed(points: [(f64, f64); 5]) -> LineString<f64> {
        LineString::from(points.into_iter().rev().collect::<Vec<_>>())
    }

    pub(crate) fn written(geometry: Geometry<f64>) -> Vec<u8> {
        let mut bytes = Vec::new();
        wkb::writer::write_geometry(&mut bytes, &geometry, &WriteOptions::default())
            .expect("a geometry writes");
        bytes
    }

    pub(crate) fn tile_water_by_the_station() -> TileWkb {
        TileWkb::new(written(
            Polygon::new(reversed(ANTICLOCKWISE_SQUARE), vec![]).into(),
        ))
        .expect("a polygon wound as tiles wind it")
    }

    pub(crate) fn base64(bytes: Vec<u8>) -> String {
        serde_json::to_value(Encoded(bytes))
            .expect("bytes encode")
            .as_str()
            .expect("base64 is a string")
            .to_string()
    }

    pub(crate) fn rail_by_the_station() -> Wkb {
        Wkb::of_line(&LineString::from(RAIL_BY_THE_STATION.to_vec())).expect("a line writes")
    }
}

#[cfg(test)]
mod tests {
    use geo_types::MultiPolygon;

    use super::fixtures::*;
    use super::*;

    #[test]
    fn a_line_in_wkb_is_taken() {
        let wkb: Result<Wkb, _> =
            serde_json::from_str(r#""AQIAAAACAAAA9ihcj8J1K0CF61G4HoVJQHsUrkfheitAZmZmZmaGSUA=""#);

        assert!(wkb.is_ok(), "{wkb:?}");
    }

    #[test]
    fn a_line_is_written_as_little_endian_wkb() {
        let line = LineString::from(vec![(13.73, 51.04), (13.74, 51.05)]);

        let wkb = Wkb::of_line(&line).expect("a line writes");

        assert_eq!(
            serde_json::to_string(&wkb).expect("serialize"),
            r#""AQIAAAACAAAA9ihcj8J1K0CF61G4HoVJQHsUrkfheitAZmZmZmaGSUA=""#
        );
    }

    #[test]
    fn a_polygon_wound_by_the_right_hand_rule_is_taken() {
        let polygon = Polygon::new(ring(ANTICLOCKWISE_SQUARE), vec![ring(CLOCKWISE_HOLE)]);

        let wkb = Wkb::new(written(polygon.into()));

        assert!(wkb.is_ok(), "{wkb:?}");
    }

    #[test]
    fn a_polygon_whose_exterior_runs_clockwise_is_refused() {
        let polygon = Polygon::new(reversed(ANTICLOCKWISE_SQUARE), vec![]);

        let wkb = Wkb::new(written(polygon.into()));

        assert!(matches!(wkb, Err(RefusedWkb::LeftHanded)), "{wkb:?}");
    }

    #[test]
    fn a_polygon_whose_hole_runs_anticlockwise_is_refused() {
        let polygon = Polygon::new(ring(ANTICLOCKWISE_SQUARE), vec![reversed(CLOCKWISE_HOLE)]);

        let wkb = Wkb::new(written(polygon.into()));

        assert!(matches!(wkb, Err(RefusedWkb::LeftHanded)), "{wkb:?}");
    }

    #[test]
    fn a_multipolygon_with_one_part_wound_by_the_left_hand_is_refused() {
        let parts = MultiPolygon::new(vec![
            Polygon::new(ring(ANTICLOCKWISE_SQUARE), vec![]),
            Polygon::new(reversed(CLOCKWISE_HOLE), vec![]),
            Polygon::new(ring(CLOCKWISE_HOLE), vec![]),
        ]);

        let wkb = Wkb::new(written(parts.into()));

        assert!(matches!(wkb, Err(RefusedWkb::LeftHanded)), "{wkb:?}");
    }

    #[test]
    fn a_tile_polygon_wound_as_the_mvt_specification_sets_out_is_taken() {
        let polygon = Polygon::new(
            reversed(ANTICLOCKWISE_SQUARE),
            vec![reversed(CLOCKWISE_HOLE)],
        );

        let tile = TileWkb::new(written(polygon.into()));

        assert!(tile.is_ok(), "{tile:?}");
    }

    #[test]
    fn a_tile_polygon_whose_exterior_runs_anticlockwise_is_refused() {
        let polygon = Polygon::new(ring(ANTICLOCKWISE_SQUARE), vec![]);

        let tile = TileWkb::new(written(polygon.into()));

        assert!(matches!(tile, Err(RefusedWkb::RightHanded)), "{tile:?}");
    }

    #[test]
    fn a_tile_polygon_whose_hole_runs_clockwise_is_refused() {
        let polygon = Polygon::new(reversed(ANTICLOCKWISE_SQUARE), vec![ring(CLOCKWISE_HOLE)]);

        let tile = TileWkb::new(written(polygon.into()));

        assert!(matches!(tile, Err(RefusedWkb::RightHanded)), "{tile:?}");
    }

    #[test]
    fn a_tile_line_is_taken() {
        let line = LineString::from(RAIL_BY_THE_STATION.to_vec());

        let tile = TileWkb::new(written(line.into()));

        assert!(tile.is_ok(), "{tile:?}");
    }

    #[test]
    fn bytes_that_are_not_wkb_are_refused() {
        let wkb: Result<Wkb, _> = serde_json::from_str(r#""AQIAAAA=""#);

        assert!(wkb.is_err(), "{wkb:?}");
    }
}
