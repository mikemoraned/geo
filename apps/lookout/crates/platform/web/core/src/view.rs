use chrono::{DateTime, Utc};
use domain::{CrossingCompact, CrossingCompactId, StateKind};
use geo_types::{LineString, Point};
use platform_core::lines::Wkb;
use platform_core::water::Water;
use platform_core::{Float, Model, Shell};
use predictor::{Crossings, Predictions};
use serde::{Deserialize, Serialize};
use wkb::error::WkbError;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Here {
    pub position: Point<Float>,
    pub speed_mps: Option<Float>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Predicted {
    pub position: Point<Float>,
    pub metres: Float,
    pub at: Option<DateTime<Utc>>,
    pub state: StateKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Rail,
    Trace,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub category: Category,
    pub wkb: Wkb,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewModel {
    pub now: Option<DateTime<Utc>>,
    pub crossings: usize,
    pub radius_metres: Float,
    pub pass_radius_metres: Float,
    pub here: Option<Here>,
    pub predicted: Vec<Predicted>,
    pub lines: Vec<Line>,
    pub water: Vec<Wkb>,
    pub trace_unwritten: Option<String>,
    pub water_unwritten: Option<String>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Browser;

impl Shell for Browser {
    type ViewModel = ViewModel;
    type Crossings = Vec<CrossingCompact<Float>>;

    fn carried() -> Option<Self::Crossings> {
        None
    }

    fn received(points: Vec<CrossingCompact<f64>>) -> Option<Self::Crossings> {
        Some(
            points
                .into_iter()
                .filter_map(|point| {
                    CrossingCompact::at(point.id, point.latitude(), point.longitude()).ok()
                })
                .collect(),
        )
    }

    fn draws_lines() -> bool {
        true
    }

    fn draws_notices() -> bool {
        true
    }

    fn project(model: &Model<Self>) -> ViewModel {
        let trace = traced(model);
        let water = model.water().map(watered).transpose();
        ViewModel {
            now: model.now(),
            crossings: model.crossings().map_or(0, Vec::len),
            radius_metres: model.radius_metres().unwrap_or_default(),
            pass_radius_metres: model.pass_radius_metres().unwrap_or_default(),
            here: model.fix().map(|fix| Here {
                position: fix.gps.position,
                speed_mps: model.speed_mps(),
            }),
            predicted: model
                .crossings()
                .map(|crossings| located(crossings, model.predictions(), |id| model.state(id)))
                .unwrap_or_default(),
            lines: model
                .lines()
                .into_iter()
                .flatten()
                .map(|wkb| Line {
                    category: Category::Rail,
                    wkb: wkb.clone(),
                })
                .chain(trace.as_ref().ok().cloned().flatten())
                .collect(),
            water: water.as_ref().ok().cloned().flatten().unwrap_or_default(),
            trace_unwritten: trace.err().map(|err| err.to_string()),
            water_unwritten: water.err().map(|err| err.to_string()),
        }
    }
}

fn traced(model: &Model<Browser>) -> Result<Option<Line>, WkbError> {
    let trace: LineString<f64> = model
        .trace()
        .map(|at| (f64::from(at.x()), f64::from(at.y())))
        .collect();
    (trace.0.len() > 1)
        .then(|| {
            Ok(Line {
                category: Category::Trace,
                wkb: Wkb::of_line(&trace)?,
            })
        })
        .transpose()
}

fn watered(water: &Water) -> Result<Vec<Wkb>, WkbError> {
    water
        .areas()
        .iter()
        .map(Wkb::of_polygon)
        .chain(water.lines().iter().map(Wkb::of_line))
        .collect()
}

fn located(
    crossings: &impl Crossings<Float>,
    predictions: &Predictions<Float>,
    state: impl Fn(CrossingCompactId) -> StateKind,
) -> Vec<Predicted> {
    let mut located: Vec<Predicted> = crossings
        .all()
        .filter_map(|crossing_compact| {
            let prediction = predictions.get(&crossing_compact.id)?;
            Some(Predicted {
                position: crossing_compact.position,
                metres: prediction.metres,
                at: prediction.at,
                state: state(crossing_compact.id),
            })
        })
        .collect();
    located.sort_by(|one, other| one.metres.total_cmp(&other.metres));
    located
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, TimeDelta, Utc};
    use crux_core::Core;
    use domain::places::DRESDEN_HBF;
    use domain::{Gps, Precision, Sample};
    use geo_traits::to_geo::ToGeoGeometry;
    use geo_types::{Geometry, Polygon};
    use platform_core::lines::TileWkb;
    use platform_core::{Effect, Event, Lookout};
    use predictor::{Confidence, Prediction};
    use wkb::writer::WriteOptions;

    use super::*;

    fn at_the_station() -> Gps<f64> {
        Gps::at(DRESDEN_HBF.y(), DRESDEN_HBF.x())
            .expect("on the globe")
            .with_accuracy_metres(Some(5.0))
            .with_speed_mps(Some(27.8))
    }

    fn short_of_the_station() -> Gps<f64> {
        Gps::at(DRESDEN_HBF.y() - 0.0025, DRESDEN_HBF.x())
            .expect("on the globe")
            .with_accuracy_metres(Some(5.0))
            .with_speed_mps(Some(27.8))
    }

    fn arrive_at_the_station(core: &Core<Lookout<Browser>>) {
        core.process_event(Event::Position(Sample::new(
            instant() - TimeDelta::seconds(10),
            short_of_the_station(),
        )));
        core.process_event(Event::Position(Sample::new(instant(), at_the_station())));
    }

    fn instant() -> DateTime<Utc> {
        DateTime::from_timestamp(1_785_098_609, 0).expect("an instant")
    }

    fn north_of_the_station(degrees: f64) -> Point<f64> {
        Point::new(DRESDEN_HBF.x(), DRESDEN_HBF.y() + degrees)
    }

    fn crossing<P: Precision>(id: u32, at: Point<f64>) -> CrossingCompact<P> {
        CrossingCompact::at(id, at.y(), at.x()).expect("on the globe")
    }

    fn crossings() -> Vec<CrossingCompact<Float>> {
        vec![
            crossing(2, north_of_the_station(0.02)),
            crossing(0, north_of_the_station(0.0)),
            crossing(1, north_of_the_station(0.01)),
        ]
    }

    fn prediction(
        id: u32,
        metres: Float,
        at: Option<DateTime<Utc>>,
    ) -> (CrossingCompactId, Prediction<Float>) {
        (
            CrossingCompactId::new(id),
            Prediction {
                metres,
                at,
                confidence: Confidence::Low,
            },
        )
    }

    fn candidates(_: CrossingCompactId) -> StateKind {
        StateKind::CandidatePass
    }

    #[test]
    fn a_prediction_carries_the_state_of_its_crossing() {
        let placed = located(
            &crossings(),
            &Predictions::from([prediction(0, 1_000.0, None), prediction(1, 2_000.0, None)]),
            |id| {
                if id == CrossingCompactId::new(0) {
                    StateKind::ActualPass
                } else {
                    StateKind::AlertedPass
                }
            },
        );

        let states: Vec<StateKind> = placed.iter().map(|one| one.state).collect();
        assert_eq!(states, vec![StateKind::ActualPass, StateKind::AlertedPass]);
    }

    #[test]
    fn each_crossing_shown_carries_the_state_its_fix_gives() {
        let core: Core<Lookout<Browser>> = Core::new();
        core.process_event(Event::Crossings(vec![
            crossing(1, north_of_the_station(0.01)),
            crossing(2, north_of_the_station(0.005)),
            crossing(3, north_of_the_station(0.0)),
        ]));

        arrive_at_the_station(&core);

        let states: Vec<StateKind> = core.view().predicted.iter().map(|one| one.state).collect();
        assert_eq!(
            states,
            vec![
                StateKind::ActualPass,
                StateKind::AlertedPass,
                StateKind::CandidatePass
            ]
        );
    }

    #[test]
    fn a_prediction_is_placed_where_its_crossing_is() {
        let placed = located(
            &crossings(),
            &Predictions::from([prediction(1, 2_000.0, None)]),
            candidates,
        );

        assert_eq!(placed.len(), 1);
        assert!((placed[0].position.y() - north_of_the_station(0.01).y() as Float).abs() < 1e-4);
        assert!((placed[0].position.x() - DRESDEN_HBF.x() as Float).abs() < 1e-4);
        assert_eq!(placed[0].metres, 2_000.0);
    }

    #[test]
    fn the_nearest_is_first_however_the_set_was_packed() {
        let placed = located(
            &crossings(),
            &Predictions::from([
                prediction(0, 1_000.0, None),
                prediction(2, 3_000.0, None),
                prediction(1, 2_000.0, None),
            ]),
            candidates,
        );

        let metres: Vec<Float> = placed.iter().map(|one| one.metres).collect();
        assert_eq!(metres, vec![1_000.0, 2_000.0, 3_000.0]);
    }

    #[test]
    fn a_prediction_naming_a_crossing_the_set_lacks_is_dropped() {
        let placed = located(
            &crossings(),
            &Predictions::from([prediction(99, 1_000.0, None)]),
            candidates,
        );

        assert!(placed.is_empty());
    }

    #[test]
    fn an_arrival_is_carried_as_the_instant_it_was_predicted_for() {
        let at = instant() + TimeDelta::seconds(84);

        let placed = located(
            &crossings(),
            &Predictions::from([prediction(0, 1_000.0, Some(at))]),
            candidates,
        );

        assert_eq!(placed[0].at, Some(at));
    }

    const RAIL_BY_THE_STATION: [(f64, f64); 2] = [(13.73, 51.04), (13.74, 51.05)];

    fn rail_by_the_station() -> Wkb {
        Wkb::of_line(&LineString::from(RAIL_BY_THE_STATION.to_vec())).expect("a line writes")
    }

    const CLOCKWISE_SQUARE: [(f64, f64); 5] = [
        (13.73, 51.04),
        (13.73, 51.05),
        (13.74, 51.05),
        (13.74, 51.04),
        (13.73, 51.04),
    ];

    fn tile_rail_by_the_station() -> TileWkb {
        TileWkb::new(rail_by_the_station().as_ref().to_vec()).expect("a line")
    }

    fn tile_water_by_the_station() -> TileWkb {
        let square = Polygon::new(LineString::from(CLOCKWISE_SQUARE.to_vec()), vec![]);
        let mut bytes = Vec::new();
        wkb::writer::write_polygon(&mut bytes, &square, &WriteOptions::default())
            .expect("a polygon writes");
        TileWkb::new(bytes).expect("a polygon wound as tiles wind it")
    }

    fn points(wkb: &Wkb) -> Vec<(f64, f64)> {
        match wkb::reader::read_wkb(wkb.as_ref())
            .expect("WKB the core wrote")
            .to_geometry()
        {
            Geometry::LineString(line) => line.coords().map(|coord| (coord.x, coord.y)).collect(),
            other => panic!("a line, not {other:?}"),
        }
    }

    fn assert_points_near(actual: &[(f64, f64)], expected: &[(f64, f64)]) {
        assert_eq!(
            actual.len(),
            expected.len(),
            "{actual:?} is not {expected:?}"
        );
        for ((x, y), (expected_x, expected_y)) in actual.iter().zip(expected) {
            assert!(
                (x - expected_x).abs() < 1e-5 && (y - expected_y).abs() < 1e-5,
                "{actual:?} is not {expected:?}"
            );
        }
    }

    fn a_kilometre_north() -> Gps<f64> {
        Gps::at(51.0403 + 1_000.0 / 111_195.0, 13.7322)
            .expect("on the globe")
            .with_speed_mps(Some(27.8))
    }

    fn located_at_the_station() -> Core<Lookout<Browser>> {
        let core: Core<Lookout<Browser>> = Core::new();
        core.process_event(Event::Crossings(vec![
            CrossingCompact::at(1, 51.0503, 13.7322).expect("on the globe"),
        ]));
        core
    }

    fn categories(view: &ViewModel) -> Vec<Category> {
        view.lines.iter().map(|line| line.category).collect()
    }

    #[test]
    fn the_rail_received_is_drawn_as_rail() {
        let core = located_at_the_station();
        let id = core
            .process_event(Event::Position(Sample::new(instant(), at_the_station())))
            .iter()
            .find_map(|effect| match effect {
                Effect::Lines(request) => Some(request.operation.id),
                _ => None,
            })
            .expect("a request for lines");

        core.process_event(Event::LinesFromTileSource {
            id,
            lines: vec![tile_rail_by_the_station()],
        });

        assert_eq!(
            core.view().lines,
            vec![Line {
                category: Category::Rail,
                wkb: rail_by_the_station(),
            }]
        );
    }

    #[test]
    fn the_water_received_is_drawn_as_water_rather_than_as_a_line() {
        let core = located_at_the_station();
        let id = core
            .process_event(Event::Position(Sample::new(instant(), at_the_station())))
            .iter()
            .find_map(|effect| match effect {
                Effect::Water(request) => Some(request.operation.id),
                _ => None,
            })
            .expect("a request for water");

        core.process_event(Event::WaterFromTileSource {
            id,
            water: vec![tile_water_by_the_station()],
        });

        let view = core.view();
        let [water] = view.water.as_slice() else {
            panic!("one water area, not {:?}", view.water);
        };
        let shape = wkb::reader::read_wkb(water.as_ref())
            .expect("WKB the core wrote")
            .to_geometry();
        assert!(matches!(shape, Geometry::Polygon(_)), "{shape:?}");
        assert!(view.lines.is_empty());
    }

    #[test]
    fn the_trace_is_one_line_from_the_oldest_fix_to_the_latest() {
        let core = located_at_the_station();
        core.process_event(Event::Position(Sample::new(instant(), at_the_station())));

        core.process_event(Event::Position(Sample::new(
            instant() + TimeDelta::seconds(36),
            a_kilometre_north(),
        )));

        let view = core.view();
        let [Line { category, wkb }] = view.lines.as_slice() else {
            panic!("one line, not {:?}", view.lines);
        };
        assert_eq!(*category, Category::Trace);
        assert_points_near(&points(wkb), &[(13.7322, 51.0403), (13.7322, 51.0493)]);
    }

    #[test]
    fn the_trace_is_drawn_over_the_rail() {
        let core = located_at_the_station();
        let id = core
            .process_event(Event::Position(Sample::new(instant(), at_the_station())))
            .iter()
            .find_map(|effect| match effect {
                Effect::Lines(request) => Some(request.operation.id),
                _ => None,
            })
            .expect("a request for lines");
        core.process_event(Event::LinesFromTileSource {
            id,
            lines: vec![tile_rail_by_the_station()],
        });

        core.process_event(Event::Position(Sample::new(
            instant() + TimeDelta::seconds(36),
            a_kilometre_north(),
        )));

        assert_eq!(
            categories(&core.view()),
            vec![Category::Rail, Category::Trace]
        );
    }

    #[test]
    fn a_single_fix_draws_no_trace() {
        let core = located_at_the_station();

        core.process_event(Event::Position(Sample::new(instant(), at_the_station())));

        assert!(core.view().lines.is_empty());
    }

    #[test]
    fn the_pass_radius_is_shown_once_there_are_crossings() {
        let core: Core<Lookout<Browser>> = Core::new();

        core.process_event(Event::Crossings(vec![crossing(
            1,
            north_of_the_station(0.01),
        )]));

        assert_eq!(core.view().pass_radius_metres, 250.0);
    }

    #[test]
    fn there_is_nothing_to_centre_on_before_a_fix() {
        let core: Core<Lookout<Browser>> = Core::new();

        let view = core.view();

        assert_eq!(view.here, None);
        assert_eq!(view.now, None);
        assert!(view.predicted.is_empty());
    }

    #[test]
    fn a_fix_is_shown_with_the_speed_it_was_predicted_at() {
        let core: Core<Lookout<Browser>> = Core::new();
        core.process_event(Event::Crossings(vec![crossing(
            1,
            north_of_the_station(0.01),
        )]));

        arrive_at_the_station(&core);

        let here = core.view().here.expect("a fix");
        assert!((here.position.y() - DRESDEN_HBF.y() as Float).abs() < 1e-4);
        assert!((here.position.x() - DRESDEN_HBF.x() as Float).abs() < 1e-4);
        let speed_mps = here.speed_mps.expect("a speed");
        assert!(
            (speed_mps - 27.8).abs() < 0.05,
            "{speed_mps} m/s is not 27.8 m/s"
        );
        assert_eq!(core.view().predicted.len(), 1);
    }

    #[test]
    fn nothing_is_shown_from_a_fix_that_beat_the_crossings() {
        let core: Core<Lookout<Browser>> = Core::new();

        core.process_event(Event::Position(Sample::new(instant(), at_the_station())));

        assert_eq!(core.view().here, None);
    }
}
