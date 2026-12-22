use core::marker::PhantomData;

use chrono::{DateTime, Utc};
use crux_core::{
    App, Command,
    capability::Operation,
    macros::effect,
    render::{self, RenderOperation},
};
use domain::{Bbox, CrossingCompact, CrossingCompactId, Sample, StateKind};
use geo_types::Point;
use predictor::{
    Crossings, CrowFlies, DEFAULT_HALF_WIDTH, DEFAULT_PASS_RADIUS, DEFAULT_RADII,
    DEFAULT_STILL_WITHIN, DetectPasses, Event as Observed, LastMove, LightCone, OnlineDetector,
    OutOfOrder, Parser, Predict, Predictions, Sentence, Tracker, Transition,
};
use serde::{Deserialize, Serialize};

use crate::Float;
use crate::battery::{Battery, Charge};
use crate::lines::{Asked, Nearby, RequestId, TileWkb};
use crate::notice::{Notice, Notify, noticed};
use crate::rail::Rail;
use crate::trace::Trace;
use crate::water::Water;

static NO_PREDICTIONS: Predictions<Float> = Predictions::new();

pub trait Shell: Sized + 'static {
    type ViewModel;

    type Crossings: Crossings<Float> + Clone + Default;

    fn carried() -> Option<Self::Crossings>;

    fn received(points: Vec<CrossingCompact<f64>>) -> Option<Self::Crossings>;

    fn draws_lines() -> bool;

    fn draws_notices() -> bool;

    fn project(model: &Model<Self>) -> Self::ViewModel;
}

pub struct Model<S: Shell> {
    parser: Parser<Float>,
    battery: Battery,
    predictor: Predicting<S>,
    rail: Nearby<Rail>,
    water: Nearby<Water>,
    trace: Trace,
}

enum Predicting<S: Shell> {
    Waiting,
    Ready(Box<Tracking<S::Crossings>>),
}

struct Tracking<C: Crossings<Float>> {
    predictor: LightCone<Float, C>,
    detector: OnlineDetector<Float, C>,
    tracker: Tracker,
}

impl<C: Crossings<Float> + Clone> Tracking<C> {
    fn new(crossings: C) -> Self {
        Self {
            predictor: LightCone::new(
                CrowFlies::new(
                    crossings.clone(),
                    DEFAULT_RADII,
                    LastMove::new(DEFAULT_STILL_WITHIN),
                ),
                DEFAULT_HALF_WIDTH,
            ),
            detector: OnlineDetector::new(crossings, DEFAULT_PASS_RADIUS),
            tracker: Tracker::new(),
        }
    }

    fn observe(&mut self, event: Observed<Float>) -> Result<Vec<Transition>, OutOfOrder> {
        let at = match event {
            Observed::Sampled(sample) => sample.t,
            Observed::Elapsed(now) => now,
        };
        self.predictor.observe(event)?;
        self.detector.observe(event)?;
        self.tracker
            .track(at, self.predictor.predictions(), self.detector.passing())
    }
}

impl<S: Shell> Default for Model<S> {
    fn default() -> Self {
        Self {
            parser: Parser::new(),
            battery: Battery::default(),
            predictor: match S::carried() {
                Some(crossings) => Predicting::Ready(Box::new(Tracking::new(crossings))),
                None => Predicting::Waiting,
            },
            rail: Nearby::default(),
            water: Nearby::default(),
            trace: Trace::default(),
        }
    }
}

impl<S: Shell> Model<S> {
    pub fn now(&self) -> Option<DateTime<Utc>> {
        self.ready().and_then(CrowFlies::now)
    }

    pub fn fix(&self) -> Option<&Sample<Float>> {
        self.ready().and_then(CrowFlies::latest)
    }

    pub fn predictions(&self) -> &Predictions<Float> {
        match &self.predictor {
            Predicting::Ready(tracking) => tracking.predictor.predictions(),
            Predicting::Waiting => &NO_PREDICTIONS,
        }
    }

    pub fn speed_mps(&self) -> Option<Float> {
        self.ready().and_then(CrowFlies::speed_mps)
    }

    pub fn radius_metres(&self) -> Option<Float> {
        self.ready().map(CrowFlies::watching_radius_metres)
    }

    pub fn pass_radius_metres(&self) -> Option<Float> {
        match &self.predictor {
            Predicting::Ready(tracking) => Some(tracking.detector.pass_radius_metres()),
            Predicting::Waiting => None,
        }
    }

    pub fn crossings(&self) -> Option<&S::Crossings> {
        self.ready().map(CrowFlies::crossings)
    }

    pub fn state(&self, crossing_compact_id: CrossingCompactId) -> StateKind {
        match &self.predictor {
            Predicting::Ready(tracking) => tracking.tracker.kind(crossing_compact_id),
            Predicting::Waiting => StateKind::OutOfReach,
        }
    }

    fn ready(&self) -> Option<&CrowFlies<Float, S::Crossings>> {
        match &self.predictor {
            Predicting::Ready(tracking) => Some(tracking.predictor.crow_flies()),
            Predicting::Waiting => None,
        }
    }

    pub fn charge(&self) -> Option<Charge> {
        self.battery.charge()
    }

    pub fn rail(&self) -> Option<&Rail> {
        self.rail.shown()
    }

    pub fn water(&self) -> Option<&Water> {
        self.water.shown()
    }

    pub fn trace(&self) -> impl Iterator<Item = Point<Float>> + '_ {
        self.trace.positions()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Event {
    Reset,
    Crossings(Vec<CrossingCompact<f64>>),
    Tick(DateTime<Utc>),
    Sentence(Sentence),
    Position(Sample<f64>),
    Battery(u16),
    LinesFromTileSource { id: RequestId, lines: Vec<TileWkb> },
    WaterFromTileSource { id: RequestId, water: Vec<TileWkb> },
}

#[effect(typegen)]
pub enum Effect {
    Render(RenderOperation),
    Crossings(GetCrossings),
    Lines(GetLines),
    Water(GetWater),
    Notify(Notify),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetCrossings;

impl Operation for GetCrossings {
    type Output = ();
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GetLines {
    pub id: RequestId,
    pub area: Bbox,
}

impl Operation for GetLines {
    type Output = ();
}

impl From<Asked> for GetLines {
    fn from(Asked { id, area }: Asked) -> Self {
        Self { id, area }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GetWater {
    pub id: RequestId,
    pub area: Bbox,
}

impl Operation for GetWater {
    type Output = ();
}

impl From<Asked> for GetWater {
    fn from(Asked { id, area }: Asked) -> Self {
        Self { id, area }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Change {
    Moved { notices: Vec<Notice> },
    Unchanged,
}

impl Change {
    pub(crate) fn moved() -> Self {
        Self::moved_with_notices(Vec::new())
    }

    pub(crate) fn moved_with_notices(notices: Vec<Notice>) -> Self {
        Self::Moved { notices }
    }
}

pub struct Lookout<S: Shell>(PhantomData<S>);

impl<S: Shell> Default for Lookout<S> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<S: Shell> Lookout<S> {
    fn absorb(&self, sentence: &Sentence, model: &mut Model<S>) -> Change {
        let Some(sample) = model.parser.absorb(sentence) else {
            return Change::Unchanged;
        };
        self.observe(Observed::Sampled(sample), model)
    }

    fn observe(&self, event: Observed<Float>, model: &mut Model<S>) -> Change {
        let Predicting::Ready(tracking) = &mut model.predictor else {
            return Change::Unchanged;
        };
        let sampled = match event {
            Observed::Sampled(sample) => Some(sample),
            Observed::Elapsed(_) => None,
        };
        match tracking.observe(event) {
            Ok(transitions) => {
                let notices = if S::draws_notices() {
                    noticed(&transitions, tracking.predictor.crow_flies().crossings())
                } else {
                    Vec::new()
                };
                if let Some(sample) = sampled
                    && S::draws_lines()
                {
                    model.trace.followed(sample);
                }
                Change::moved_with_notices(notices)
            }
            Err(_) => Change::Unchanged,
        }
    }

    fn lines_to_ask_for(&self, model: &mut Model<S>) -> Option<GetLines> {
        let (centre, radius_metres) = Self::watched(model)?;
        model
            .rail
            .follow(centre, radius_metres)
            .ok()
            .flatten()
            .map(GetLines::from)
    }

    fn water_to_ask_for(&self, model: &mut Model<S>) -> Option<GetWater> {
        let (centre, radius_metres) = Self::watched(model)?;
        model
            .water
            .follow(centre, radius_metres)
            .ok()
            .flatten()
            .map(GetWater::from)
    }

    fn watched(model: &Model<S>) -> Option<(Point<f64>, f64)> {
        if !S::draws_lines() {
            return None;
        }
        let fix = model.fix()?.gps.position;
        let radius_metres = model.radius_metres()?;
        Some((
            Point::new(f64::from(fix.x()), f64::from(fix.y())),
            f64::from(radius_metres),
        ))
    }
}

impl<S: Shell> App for Lookout<S> {
    type Event = Event;
    type Model = Model<S>;
    type ViewModel = S::ViewModel;
    type Effect = Effect;

    fn update(&self, event: Event, model: &mut Model<S>) -> Command<Effect, Event> {
        let change = match event {
            Event::Reset => {
                *model = Model::default();
                return match model.predictor {
                    Predicting::Waiting => {
                        Command::all([render::render(), Command::notify_shell(GetCrossings).into()])
                    }
                    Predicting::Ready(_) => render::render(),
                };
            }
            Event::Crossings(points) => match (&model.predictor, S::received(points)) {
                (Predicting::Waiting, Some(crossings)) => {
                    model.predictor = Predicting::Ready(Box::new(Tracking::new(crossings)));
                    Change::moved()
                }
                _ => Change::Unchanged,
            },
            Event::Tick(now) => self.observe(Observed::Elapsed(now), model),
            Event::Sentence(sentence) => self.absorb(&sentence, model),
            Event::Position(reported) => match reported.to_precision() {
                Ok(sample) => self.observe(Observed::Sampled(sample), model),
                Err(_) => Change::Unchanged,
            },
            Event::LinesFromTileSource { id, lines } => {
                model.rail.received(id, Rail::from_tiles(lines))
            }
            Event::WaterFromTileSource { id, water } => {
                model.water.received(id, Water::from_tiles(water))
            }
            Event::Battery(millivolts) => {
                let before = model.battery.charge();
                model.battery.measured(millivolts);
                if model.battery.charge() == before {
                    Change::Unchanged
                } else {
                    Change::moved()
                }
            }
        };

        match change {
            Change::Moved { notices } => Command::all(
                [
                    Some(render::render()),
                    self.lines_to_ask_for(model)
                        .map(|request| Command::notify_shell(request).into()),
                    self.water_to_ask_for(model)
                        .map(|request| Command::notify_shell(request).into()),
                    (!notices.is_empty()).then(|| Command::notify_shell(Notify(notices)).into()),
                ]
                .into_iter()
                .flatten(),
            ),
            Change::Unchanged => Command::done(),
        }
    }

    fn view(&self, model: &Model<S>) -> S::ViewModel {
        S::project(model)
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use crux_core::Core;
    use crux_core::bridge::{Bridge, JsonFfiFormat};
    use domain::Gps;
    use domain::places::DRESDEN_HBF;
    use geo::{Distance, Haversine};
    use geo_types::{Coord, Geometry, LineString, Point, Polygon};
    use test_predictor::{Fix, captured};

    use super::*;
    use crate::lines::fixtures::*;
    use crate::notice::NoticeKind;

    #[derive(Debug, Default, Clone, Copy)]
    struct Bare;

    #[derive(Debug, Default, Clone, Copy)]
    struct Late;

    #[derive(Debug, Default, Clone, Copy)]
    struct Noticing;

    #[derive(Debug, PartialEq)]
    struct State {
        now: Option<DateTime<Utc>>,
        latitude: Option<Float>,
        speed_mps: Option<Float>,
        charge: Option<Charge>,
        predicted: usize,
        traced: usize,
        states: Vec<(u32, StateKind)>,
    }

    #[derive(Debug, PartialEq)]
    struct Drawn {
        rail: Option<Rail>,
        water: Option<Water>,
        trace: Vec<Point<Float>>,
    }

    impl Shell for Bare {
        type ViewModel = State;
        type Crossings = Vec<CrossingCompact<Float>>;

        fn carried() -> Option<Self::Crossings> {
            Some(Vec::new())
        }

        fn received(points: Vec<CrossingCompact<f64>>) -> Option<Self::Crossings> {
            Some(taken(points))
        }

        fn draws_lines() -> bool {
            false
        }

        fn draws_notices() -> bool {
            false
        }

        fn project(model: &Model<Self>) -> State {
            observed(model)
        }
    }

    impl Shell for Late {
        type ViewModel = State;
        type Crossings = Vec<CrossingCompact<Float>>;

        fn carried() -> Option<Self::Crossings> {
            None
        }

        fn received(points: Vec<CrossingCompact<f64>>) -> Option<Self::Crossings> {
            Some(taken(points))
        }

        fn draws_lines() -> bool {
            false
        }

        fn draws_notices() -> bool {
            false
        }

        fn project(model: &Model<Self>) -> State {
            observed(model)
        }
    }

    impl Shell for Noticing {
        type ViewModel = State;
        type Crossings = Vec<CrossingCompact<Float>>;

        fn carried() -> Option<Self::Crossings> {
            None
        }

        fn received(points: Vec<CrossingCompact<f64>>) -> Option<Self::Crossings> {
            Some(taken(points))
        }

        fn draws_lines() -> bool {
            false
        }

        fn draws_notices() -> bool {
            true
        }

        fn project(model: &Model<Self>) -> State {
            observed(model)
        }
    }

    fn observed<S: Shell<Crossings = Vec<CrossingCompact<Float>>>>(model: &Model<S>) -> State {
        State {
            now: model.now(),
            latitude: model.fix().map(Sample::latitude),
            speed_mps: model.speed_mps(),
            charge: model.charge(),
            predicted: model.predictions().len(),
            traced: model.trace().count(),
            states: states(model),
        }
    }

    #[derive(Debug, Default, Clone, Copy)]
    struct Drawing;

    impl Shell for Drawing {
        type ViewModel = Drawn;
        type Crossings = Vec<CrossingCompact<Float>>;

        fn carried() -> Option<Self::Crossings> {
            Some(Vec::new())
        }

        fn received(points: Vec<CrossingCompact<f64>>) -> Option<Self::Crossings> {
            Some(taken(points))
        }

        fn draws_lines() -> bool {
            true
        }

        fn draws_notices() -> bool {
            true
        }

        fn project(model: &Model<Self>) -> Drawn {
            Drawn {
                rail: model.rail().cloned(),
                water: model.water().cloned(),
                trace: model.trace().collect(),
            }
        }
    }

    fn drawing() -> Core<Lookout<Drawing>> {
        Core::new()
    }

    fn asked(effects: &[Effect]) -> Option<GetLines> {
        effects.iter().find_map(|effect| match effect {
            Effect::Lines(request) => Some(request.operation),
            _ => None,
        })
    }

    fn asked_for_water(effects: &[Effect]) -> Option<GetWater> {
        effects.iter().find_map(|effect| match effect {
            Effect::Water(request) => Some(request.operation),
            _ => None,
        })
    }

    fn metres_north_of_the_station(metres: f64) -> Gps<f64> {
        Gps {
            position: Point::new(DRESDEN_HBF.x(), DRESDEN_HBF.y() + metres / 111_195.0),
            ..at_the_station()
        }
    }

    const STATION_BOX_SOUTH_WEST: Point<f64> = Point(Coord {
        x: 13.5177,
        y: 50.9054,
    });
    const STATION_BOX_NORTH_EAST: Point<f64> = Point(Coord {
        x: 13.9467,
        y: 51.1752,
    });
    const SIX_KM_NORTH_BOX_SOUTH_WEST: Point<f64> = Point(Coord {
        x: 13.5174,
        y: 50.9594,
    });
    const SIX_KM_NORTH_BOX_NORTH_EAST: Point<f64> = Point(Coord {
        x: 13.9470,
        y: 51.2292,
    });

    fn assert_corners(area: Bbox, south_west: Point<f64>, north_east: Point<f64>) {
        assert_near(area.min().x, south_west.x());
        assert_near(area.min().y, south_west.y());
        assert_near(area.max().x, north_east.x());
        assert_near(area.max().y, north_east.y());
    }

    fn assert_near(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-3,
            "{actual} is not {expected}"
        );
    }

    fn states<S: Shell<Crossings = Vec<CrossingCompact<Float>>>>(
        model: &Model<S>,
    ) -> Vec<(u32, StateKind)> {
        model
            .crossings()
            .into_iter()
            .flatten()
            .map(|crossing| (crossing.id.get(), model.state(crossing.id)))
            .collect()
    }

    fn taken(points: Vec<CrossingCompact<f64>>) -> Vec<CrossingCompact<Float>> {
        points
            .into_iter()
            .filter_map(|point| {
                CrossingCompact::at(point.id, point.latitude(), point.longitude()).ok()
            })
            .collect()
    }

    fn core() -> Core<Lookout<Bare>> {
        Core::new()
    }

    fn waiting() -> Core<Lookout<Late>> {
        Core::new()
    }

    fn noticing() -> Core<Lookout<Noticing>> {
        Core::new()
    }

    fn notified(effects: &[Effect]) -> Option<Vec<Notice>> {
        effects.iter().find_map(|effect| match effect {
            Effect::Notify(request) => Some(request.operation.0.clone()),
            _ => None,
        })
    }

    fn instant() -> DateTime<Utc> {
        DateTime::from_timestamp(1_785_098_609, 0).expect("an instant")
    }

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

    fn arriving_at_the_station(t: DateTime<Utc>) -> [Event; 2] {
        [
            reported(t - TimeDelta::seconds(10), short_of_the_station()),
            reported(t, at_the_station()),
        ]
    }

    fn north_of_the_station(degrees: f64) -> Point<f64> {
        Point::new(DRESDEN_HBF.x(), DRESDEN_HBF.y() + degrees)
    }

    fn near_the_station() -> Point<f64> {
        north_of_the_station(0.01)
    }

    fn up_the_rail_by_the_station() -> Point<f64> {
        north_of_the_station(1.0)
    }

    fn far_from_the_station() -> Point<f64> {
        north_of_the_station(9.0)
    }

    fn off_the_globe() -> Point<f64> {
        Point::new(DRESDEN_HBF.x(), 91.0)
    }

    fn crossing(id: u32, at: Point<f64>) -> CrossingCompact<f64> {
        CrossingCompact::at(id, at.y(), at.x()).expect("on the globe")
    }

    fn reported(t: DateTime<Utc>, gps: Gps<f64>) -> Event {
        Event::Position(domain::Sample::new(t, gps))
    }

    #[test]
    fn each_crossing_takes_the_state_its_distance_gives() {
        let core = waiting();
        core.process_event(Event::Reset);
        core.process_event(Event::Crossings(vec![
            crossing(1, DRESDEN_HBF),
            crossing(2, north_of_the_station(0.005)),
            crossing(3, near_the_station()),
            crossing(4, up_the_rail_by_the_station()),
        ]));

        for event in arriving_at_the_station(instant()) {
            core.process_event(event);
        }

        assert_eq!(
            core.view().states,
            vec![
                (1, StateKind::ActualPass),
                (2, StateKind::AlertedPass),
                (3, StateKind::CandidatePass),
                (4, StateKind::OutOfReach),
            ]
        );
    }

    #[test]
    fn arriving_at_a_crossing_notices_it_passed_and_the_one_ahead_alerted() {
        let core = noticing();
        core.process_event(Event::Reset);
        core.process_event(Event::Crossings(vec![
            crossing(1, DRESDEN_HBF),
            crossing(2, north_of_the_station(0.005)),
        ]));

        let [approaching, arriving] =
            arriving_at_the_station(instant()).map(|event| core.process_event(event));

        assert_eq!(
            [notified(&approaching), notified(&arriving)],
            [
                None,
                Some(vec![
                    Notice {
                        position: Point::new(13.7322, 51.0403),
                        kind: NoticeKind::Passed,
                    },
                    Notice {
                        position: Point::new(13.7322, 51.0453),
                        kind: NoticeKind::Alerted,
                    },
                ])
            ]
        );
    }

    #[test]
    fn a_round_with_notices_asks_to_render_and_to_notify() {
        let core = noticing();
        core.process_event(Event::Reset);
        core.process_event(Event::Crossings(vec![crossing(1, DRESDEN_HBF)]));

        let [approaching, arriving] =
            arriving_at_the_station(instant()).map(|event| core.process_event(event));

        assert!(matches!(approaching.as_slice(), [Effect::Render(_)]));
        assert!(matches!(
            arriving.as_slice(),
            [Effect::Render(_), Effect::Notify(_)]
        ));
    }

    #[test]
    fn a_shell_that_draws_no_notices_is_never_notified() {
        let core = waiting();
        core.process_event(Event::Reset);
        core.process_event(Event::Crossings(vec![crossing(1, DRESDEN_HBF)]));

        let [approaching, arriving] =
            arriving_at_the_station(instant()).map(|event| core.process_event(event));

        assert_eq!([notified(&approaching), notified(&arriving)], [None, None]);
    }

    #[test]
    fn a_crossing_behind_the_train_is_not_alerted() {
        let core = waiting();
        core.process_event(Event::Reset);
        core.process_event(Event::Crossings(vec![
            crossing(1, north_of_the_station(0.005)),
            crossing(2, north_of_the_station(-0.005)),
        ]));

        for event in arriving_at_the_station(instant()) {
            core.process_event(event);
        }

        assert_eq!(
            core.view().states,
            vec![(1, StateKind::AlertedPass), (2, StateKind::CandidatePass),]
        );
    }

    #[test]
    fn a_crossing_left_behind_leaves_its_pass() {
        let core = waiting();
        core.process_event(Event::Reset);
        core.process_event(Event::Crossings(vec![crossing(1, DRESDEN_HBF)]));
        for event in arriving_at_the_station(instant()) {
            core.process_event(event);
        }
        let passing = core.view().states;

        core.process_event(reported(
            instant() + TimeDelta::seconds(10),
            Gps::at(
                up_the_rail_by_the_station().y(),
                up_the_rail_by_the_station().x(),
            )
            .expect("on the globe")
            .with_speed_mps(Some(27.8)),
        ));

        assert_eq!(
            [passing, core.view().states],
            [
                vec![(1, StateKind::ActualPass)],
                vec![(1, StateKind::OutOfReach)]
            ]
        );
    }

    #[test]
    fn a_crossing_stays_passed_while_time_passes_at_it() {
        let core = waiting();
        core.process_event(Event::Reset);
        core.process_event(Event::Crossings(vec![crossing(1, DRESDEN_HBF)]));
        for event in arriving_at_the_station(instant()) {
            core.process_event(event);
        }

        core.process_event(Event::Tick(instant() + TimeDelta::seconds(5)));

        assert_eq!(core.view().states, vec![(1, StateKind::ActualPass)]);
    }

    #[test]
    fn a_shell_with_no_crossings_is_asked_for_them() {
        let core = waiting();

        let effects = core.process_event(Event::Reset);

        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::Crossings(_)))
        );
    }

    #[test]
    fn a_shell_that_brought_its_own_is_asked_for_nothing() {
        let core = core();

        let effects = core.process_event(Event::Reset);

        assert!(matches!(effects.as_slice(), [Effect::Render(_)]));
    }

    #[test]
    fn starting_again_asks_for_the_crossings_again() {
        let core = waiting();
        core.process_event(Event::Reset);

        core.process_event(Event::Crossings(vec![crossing(1, near_the_station())]));

        let effects = core.process_event(Event::Reset);

        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::Crossings(_)))
        );
        assert_eq!(core.view().predicted, 0);
    }

    #[test]
    fn a_fix_before_there_are_crossings_is_refused() {
        let core = waiting();

        let effects = core.process_event(reported(instant(), at_the_station()));

        assert_eq!(core.view().latitude, None);
        assert_eq!(core.view().now, None);
        assert!(effects.is_empty());
    }

    #[test]
    fn crossings_arriving_are_what_a_later_fix_is_measured_against() {
        let core = waiting();
        core.process_event(Event::Reset);

        core.process_event(Event::Crossings(vec![
            crossing(1, near_the_station()),
            crossing(2, far_from_the_station()),
        ]));
        core.process_event(reported(instant(), at_the_station()));

        assert_eq!(core.view().predicted, 1);
    }

    #[test]
    fn crossings_arriving_before_the_shell_starts_are_taken() {
        let core = waiting();

        core.process_event(Event::Crossings(vec![crossing(1, near_the_station())]));
        core.process_event(reported(instant(), at_the_station()));

        assert_eq!(core.view().predicted, 1);
    }

    #[test]
    fn a_second_set_leaves_the_first_in_place() {
        let core = core();
        core.process_event(reported(instant(), at_the_station()));

        let effects = core.process_event(Event::Crossings(vec![crossing(1, near_the_station())]));

        assert_eq!(core.view().predicted, 0);
        assert!(effects.is_empty());
    }

    #[test]
    fn a_point_off_the_globe_is_dropped_rather_than_losing_the_set() {
        let core = waiting();

        core.process_event(Event::Crossings(vec![
            CrossingCompact::new(1, off_the_globe()),
            crossing(2, near_the_station()),
        ]));
        core.process_event(reported(instant(), at_the_station()));

        assert_eq!(core.view().predicted, 1);
    }

    #[test]
    fn nothing_is_known_before_an_event() {
        let core = core();

        assert_eq!(
            core.view(),
            State {
                now: None,
                latitude: None,
                speed_mps: None,
                charge: None,
                predicted: 0,
                traced: 0,
                states: Vec::new(),
            }
        );
    }

    #[test]
    fn a_position_becomes_the_fix_everything_is_measured_from() {
        let core = core();
        let [short_of_it, at_it] = arriving_at_the_station(instant());
        core.process_event(short_of_it);

        let effects = core.process_event(at_it);

        let view = core.view();
        assert_eq!(view.now, Some(instant()));
        let speed_mps = view.speed_mps.expect("a speed");
        assert!(
            (speed_mps - 27.8).abs() < 0.05,
            "{speed_mps} m/s is not 27.8 m/s"
        );
        assert!((view.latitude.expect("a fix") - DRESDEN_HBF.y() as Float).abs() < 1e-4);
        assert!(matches!(effects.as_slice(), [Effect::Render(_)]));
    }

    #[test]
    fn a_position_and_a_sentence_move_the_same_fix() {
        let core = core();
        let sentence = Fix::at(20, 43, 29, DRESDEN_HBF.y(), DRESDEN_HBF.x());
        core.process_event(Event::Sentence(sentence.rmc()));

        core.process_event(reported(
            sentence.t() + TimeDelta::seconds(1),
            Gps {
                position: up_the_rail_by_the_station(),
                ..at_the_station()
            },
        ));

        assert!(
            (core.view().latitude.expect("a fix") - up_the_rail_by_the_station().y() as Float)
                .abs()
                < 1e-4
        );
    }

    #[test]
    fn a_position_off_the_globe_changes_nothing() {
        let core = core();
        core.process_event(reported(instant(), at_the_station()));

        let effects = core.process_event(reported(
            instant() + TimeDelta::seconds(1),
            Gps {
                position: off_the_globe(),
                ..at_the_station()
            },
        ));

        assert!((core.view().latitude.expect("a fix") - DRESDEN_HBF.y() as Float).abs() < 1e-4);
        assert!(effects.is_empty());
    }

    #[test]
    fn a_position_before_the_last_one_is_taken_after_starting_again() {
        let core = core();
        core.process_event(reported(instant(), at_the_station()));

        core.process_event(Event::Reset);
        core.process_event(reported(
            instant() - TimeDelta::seconds(3_600),
            Gps {
                position: up_the_rail_by_the_station(),
                ..at_the_station()
            },
        ));

        assert!(
            (core.view().latitude.expect("a fix") - up_the_rail_by_the_station().y() as Float)
                .abs()
                < 1e-4
        );
    }

    #[test]
    fn a_position_behind_the_clock_is_refused() {
        let core = core();
        core.process_event(reported(instant(), at_the_station()));

        let effects = core.process_event(reported(
            instant() - TimeDelta::seconds(1),
            Gps {
                position: up_the_rail_by_the_station(),
                ..at_the_station()
            },
        ));

        assert!((core.view().latitude.expect("a fix") - DRESDEN_HBF.y() as Float).abs() < 1e-4);
        assert!(effects.is_empty());
    }

    #[test]
    fn a_position_without_a_speed_leaves_one_estimated_from_the_fix_before() {
        let core = core();
        let took = TimeDelta::seconds(10);
        core.process_event(reported(
            instant(),
            Gps {
                speed_mps: None,
                ..at_the_station()
            },
        ));

        core.process_event(reported(
            instant() + took,
            Gps {
                position: near_the_station(),
                speed_mps: None,
                ..at_the_station()
            },
        ));

        let estimated = core.view().speed_mps.expect("an estimated speed");
        let expected = Haversine.distance(DRESDEN_HBF, near_the_station()) / took.as_seconds_f64();
        assert!(
            (f64::from(estimated) - expected).abs() < 0.1,
            "{estimated}m/s against {expected}m/s"
        );
    }

    #[test]
    fn a_sentence_that_is_not_one_changes_nothing() {
        let core = core();

        let effects = core.process_event(Event::Sentence(captured("$GPRMC,nonsense*00")));

        assert!(effects.is_empty());
    }

    #[test]
    fn a_reported_position_is_written_as_the_shell_sends_it() {
        let event = reported(instant(), at_the_station());

        let json = serde_json::to_string(&event).expect("serialize");

        assert_eq!(
            json,
            r#"{"Position":{"t":"2026-07-26T20:43:29Z","gps":{"lat":51.0403,"lon":13.7322,"alt":null,"acc":5.0,"speed":27.8,"heading":null}}}"#
        );
    }

    #[test]
    fn the_request_for_crossings_reaches_a_shell_as_json() {
        let bridge: Bridge<Lookout<Late>, JsonFfiFormat> = Bridge::new(Core::new());
        let mut requests = Vec::new();

        bridge
            .update(br#""Reset""#, &mut requests)
            .expect("an event this core knows");

        assert_eq!(
            String::from_utf8(requests).expect("utf-8"),
            r#"[{"id":0,"effect":{"Render":null}},{"id":1,"effect":{"Crossings":null}}]"#
        );
    }

    #[test]
    fn lines_arrive_from_a_shell_as_wkb_in_base64() {
        let event: Event = serde_json::from_str(
            r#"{"LinesFromTileSource":{"id":"6ba7b810-9dad-51d1-80b4-00c04fd430c8","lines":["AQIAAAACAAAA9ihcj8J1K0CF61G4HoVJQHsUrkfheitAZmZmZmaGSUA="]}}"#,
        )
        .expect("an event this core knows");

        let Event::LinesFromTileSource { id, lines } = event else {
            panic!("lines, not {event:?}");
        };
        assert_eq!(
            serde_json::to_string(&id).expect("serialize"),
            r#""6ba7b810-9dad-51d1-80b4-00c04fd430c8""#
        );
        let geometries: Vec<Geometry<f64>> =
            lines.into_iter().map(TileWkb::into_geometry).collect();
        assert_eq!(
            geometries,
            vec![Geometry::LineString(LineString::from(vec![
                (13.73, 51.04),
                (13.74, 51.05)
            ]))]
        );
    }

    #[test]
    fn water_from_a_tile_source_wound_by_the_right_hand_is_refused_as_an_event() {
        let anticlockwise_square = base64(written(
            Polygon::new(ring(ANTICLOCKWISE_SQUARE), vec![]).into(),
        ));

        let event: Result<Event, _> = serde_json::from_str(&format!(
            r#"{{"WaterFromTileSource":{{"id":"6ba7b810-9dad-51d1-80b4-00c04fd430c8","water":["{anticlockwise_square}"]}}}}"#
        ));

        assert!(event.is_err(), "{event:?}");
    }

    #[test]
    fn the_request_for_lines_carries_its_id_and_names_its_area_as_a_box() {
        let request = GetLines {
            id: serde_json::from_str(r#""6ba7b810-9dad-51d1-80b4-00c04fd430c8""#).expect("an id"),
            area: Bbox::new(13.66, 51.0, 13.81, 51.09).expect("a box"),
        };

        assert_eq!(
            serde_json::to_string(&request).expect("serialize"),
            r#"{"id":"6ba7b810-9dad-51d1-80b4-00c04fd430c8","area":{"xmin":13.66,"ymin":51.0,"xmax":13.81,"ymax":51.09}}"#
        );
    }

    #[test]
    fn a_fix_asks_for_the_lines_three_radii_around_it() {
        let core = drawing();

        let effects = core.process_event(reported(instant(), at_the_station()));

        let area = asked(&effects).expect("a request for lines").area;
        assert_corners(area, STATION_BOX_SOUTH_WEST, STATION_BOX_NORTH_EAST);
    }

    #[test]
    fn a_fix_keeping_two_radii_inside_the_box_asks_for_nothing() {
        let core = drawing();
        core.process_event(reported(instant(), at_the_station()));

        let effects = core.process_event(reported(
            instant() + TimeDelta::seconds(10),
            metres_north_of_the_station(4_000.0),
        ));

        assert!(matches!(effects.as_slice(), [Effect::Render(_)]));
    }

    #[test]
    fn a_fix_whose_two_radii_leave_the_box_asks_for_another_around_it() {
        let core = drawing();
        core.process_event(reported(instant(), at_the_station()));

        let effects = core.process_event(reported(
            instant() + TimeDelta::seconds(10),
            metres_north_of_the_station(6_000.0),
        ));

        let area = asked(&effects).expect("a request for lines").area;
        assert_corners(
            area,
            SIX_KM_NORTH_BOX_SOUTH_WEST,
            SIX_KM_NORTH_BOX_NORTH_EAST,
        );
    }

    #[test]
    fn lines_answering_the_request_are_shown() {
        let core = drawing();
        let request = asked(&core.process_event(reported(instant(), at_the_station())))
            .expect("a request for lines");

        let effects = core.process_event(Event::LinesFromTileSource {
            id: request.id,
            lines: vec![tile_rail_by_the_station()],
        });

        assert_eq!(
            core.view().rail,
            Some(Rail::from_tiles(vec![tile_rail_by_the_station()]))
        );
        assert!(matches!(effects.as_slice(), [Effect::Render(_)]));
    }

    #[test]
    fn lines_answering_an_earlier_request_are_dropped() {
        let core = drawing();
        let earlier = asked(&core.process_event(reported(instant(), at_the_station())))
            .expect("a request for lines");
        core.process_event(reported(
            instant() + TimeDelta::seconds(10),
            metres_north_of_the_station(6_000.0),
        ));

        let effects = core.process_event(Event::LinesFromTileSource {
            id: earlier.id,
            lines: vec![tile_rail_by_the_station()],
        });

        assert!(core.view().rail.is_none());
        assert!(effects.is_empty());
    }

    #[test]
    fn starting_again_forgets_the_lines_and_asks_afresh() {
        let core = drawing();
        let request = asked(&core.process_event(reported(instant(), at_the_station())))
            .expect("a request for lines");
        core.process_event(Event::LinesFromTileSource {
            id: request.id,
            lines: vec![tile_rail_by_the_station()],
        });

        core.process_event(Event::Reset);
        let effects = core.process_event(reported(instant(), at_the_station()));

        assert!(core.view().rail.is_none());
        assert_eq!(asked(&effects).map(|again| again.area), Some(request.area));
    }

    #[test]
    fn lines_answering_a_request_from_before_starting_again_are_dropped() {
        let core = drawing();
        let before = asked(&core.process_event(reported(instant(), at_the_station())))
            .expect("a request for lines");
        core.process_event(Event::Reset);
        core.process_event(reported(instant(), at_the_station()));

        let effects = core.process_event(Event::LinesFromTileSource {
            id: before.id,
            lines: vec![tile_rail_by_the_station()],
        });

        assert!(core.view().rail.is_none());
        assert!(effects.is_empty());
    }

    #[test]
    fn a_shell_that_draws_no_lines_is_never_asked_for_them() {
        let core = core();

        let effects = core.process_event(reported(instant(), at_the_station()));

        assert_eq!(asked(&effects), None);
    }

    #[test]
    fn a_fix_asks_for_the_water_three_radii_around_it() {
        let core = drawing();

        let effects = core.process_event(reported(instant(), at_the_station()));

        let area = asked_for_water(&effects).expect("a request for water").area;
        assert_corners(area, STATION_BOX_SOUTH_WEST, STATION_BOX_NORTH_EAST);
    }

    #[test]
    fn a_fix_whose_two_radii_leave_the_box_asks_for_water_around_it() {
        let core = drawing();
        core.process_event(reported(instant(), at_the_station()));

        let effects = core.process_event(reported(
            instant() + TimeDelta::seconds(10),
            metres_north_of_the_station(6_000.0),
        ));

        let area = asked_for_water(&effects).expect("a request for water").area;
        assert_corners(
            area,
            SIX_KM_NORTH_BOX_SOUTH_WEST,
            SIX_KM_NORTH_BOX_NORTH_EAST,
        );
    }

    #[test]
    fn water_answering_the_request_is_shown() {
        let core = drawing();
        let request = asked_for_water(&core.process_event(reported(instant(), at_the_station())))
            .expect("a request for water");

        let effects = core.process_event(Event::WaterFromTileSource {
            id: request.id,
            water: vec![tile_water_by_the_station()],
        });

        assert_eq!(
            core.view().water,
            Some(Water::from_tiles(vec![tile_water_by_the_station()]))
        );
        assert!(core.view().rail.is_none());
        assert!(matches!(effects.as_slice(), [Effect::Render(_)]));
    }

    #[test]
    fn water_answering_an_earlier_request_is_dropped() {
        let core = drawing();
        let earlier = asked_for_water(&core.process_event(reported(instant(), at_the_station())))
            .expect("a request for water");
        core.process_event(reported(
            instant() + TimeDelta::seconds(10),
            metres_north_of_the_station(6_000.0),
        ));

        let effects = core.process_event(Event::WaterFromTileSource {
            id: earlier.id,
            water: vec![tile_water_by_the_station()],
        });

        assert!(core.view().water.is_none());
        assert!(effects.is_empty());
    }

    #[test]
    fn water_answering_the_request_for_lines_is_dropped() {
        let core = drawing();
        let lines = asked(&core.process_event(reported(instant(), at_the_station())))
            .expect("a request for lines");

        let effects = core.process_event(Event::WaterFromTileSource {
            id: lines.id,
            water: vec![tile_water_by_the_station()],
        });

        assert!(core.view().water.is_none());
        assert!(effects.is_empty());
    }

    #[test]
    fn starting_again_forgets_the_water_and_asks_afresh() {
        let core = drawing();
        let request = asked_for_water(&core.process_event(reported(instant(), at_the_station())))
            .expect("a request for water");
        core.process_event(Event::WaterFromTileSource {
            id: request.id,
            water: vec![tile_water_by_the_station()],
        });

        core.process_event(Event::Reset);
        let effects = core.process_event(reported(instant(), at_the_station()));

        assert!(core.view().water.is_none());
        assert_eq!(
            asked_for_water(&effects).map(|again| again.area),
            Some(request.area)
        );
    }

    #[test]
    fn a_shell_that_draws_no_lines_is_never_asked_for_water() {
        let core = core();

        let effects = core.process_event(reported(instant(), at_the_station()));

        assert_eq!(asked_for_water(&effects), None);
    }

    #[test]
    fn each_fix_a_drawing_shell_is_sent_joins_its_trace() {
        let core = drawing();

        core.process_event(reported(instant(), at_the_station()));
        core.process_event(reported(
            instant() + TimeDelta::seconds(10),
            metres_north_of_the_station(1_000.0),
        ));

        let latitudes: Vec<Float> = core.view().trace.iter().map(|at| at.y()).collect();
        assert_eq!(latitudes.len(), 2);
        assert!((latitudes[0] - 51.0403).abs() < 1e-4);
        assert!((latitudes[1] - 51.0493).abs() < 1e-4);
    }

    #[test]
    fn a_refused_fix_stays_out_of_the_trace() {
        let core = drawing();
        core.process_event(reported(instant(), at_the_station()));

        core.process_event(reported(
            instant() - TimeDelta::seconds(1),
            metres_north_of_the_station(1_000.0),
        ));

        assert_eq!(core.view().trace.len(), 1);
    }

    #[test]
    fn starting_again_forgets_the_trace() {
        let core = drawing();
        core.process_event(reported(instant(), at_the_station()));

        core.process_event(Event::Reset);

        assert!(core.view().trace.is_empty());
    }

    #[test]
    fn a_shell_that_draws_no_lines_keeps_no_trace() {
        let core = core();

        core.process_event(reported(instant(), at_the_station()));

        assert_eq!(core.view().traced, 0);
    }

    #[test]
    fn a_battery_reading_is_judged_here_rather_than_by_the_shell() {
        let core = core();

        core.process_event(Event::Battery(4_200));

        assert_eq!(core.view().charge, Some(Charge::Full));
    }
}
