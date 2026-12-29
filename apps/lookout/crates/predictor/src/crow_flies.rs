use chrono::{DateTime, TimeDelta, Utc};
use geo::{Distance, Haversine};

use domain::{CrossingCompact, Precision, Radius, Sample};

use crate::clock::{Clock, OutOfOrder};
use crate::crossings::Crossings;
use crate::estimate::{Estimate, Estimator, LastMove, Velocity};
use crate::predict::{Confidence, Event, Predict, Prediction, Predictions};
use crate::radii::Radii;

#[derive(Debug, Clone)]
pub struct CrowFlies<
    P: Precision,
    C: Crossings<P> = Vec<CrossingCompact<P>>,
    E: Estimator<P> = LastMove<P>,
> {
    crossings: C,
    radii: Radii,
    clock: Clock,
    latest: Option<Sample<P>>,
    estimator: E,
    estimate: Option<Estimate<P>>,
    predictions: Predictions<P>,
}

impl<P: Precision, C: Crossings<P>, E: Estimator<P>> CrowFlies<P, C, E> {
    pub fn new(crossings: C, radii: Radii, estimator: E) -> Self {
        Self {
            crossings,
            radii,
            clock: Clock::default(),
            latest: None,
            estimator,
            estimate: None,
            predictions: Predictions::new(),
        }
    }

    pub fn now(&self) -> Option<DateTime<Utc>> {
        self.clock.now()
    }

    pub fn latest(&self) -> Option<&Sample<P>> {
        self.latest.as_ref()
    }

    pub fn speed_mps(&self) -> Option<P> {
        self.velocity().map(|velocity| velocity.speed_mps)
    }

    pub fn velocity(&self) -> Option<Velocity<P>> {
        self.estimate.and_then(|estimate| estimate.velocity)
    }

    pub fn estimate(&self) -> Option<Estimate<P>> {
        self.estimate
    }

    pub fn watching_radius_metres(&self) -> P {
        metres(self.radii.watching().radius)
    }

    pub fn crossings(&self) -> &C {
        &self.crossings
    }

    fn sampled(&mut self, sample: Sample<P>) {
        self.estimator.observe(sample);
        self.latest = Some(sample);
        self.predict_at(sample.t);
    }

    fn predict_at(&mut self, now: DateTime<Utc>) {
        self.estimate = self.estimator.estimate_at(now);
        let Some(estimate) = self.estimate else {
            self.predictions = Predictions::new();
            return;
        };
        let speed = estimate.velocity.map(|velocity| velocity.speed_mps);
        let from = estimate.position;
        let alerting = self.radii.alerting();
        let watching_metres: P = metres(self.radii.watching().radius);
        let alerting_metres: P = metres(alerting.radius);
        let horizon = alerting.horizon.time_delta();

        self.predictions = self
            .crossings
            .all()
            .filter_map(|crossing| {
                let metres = Haversine.distance(from, crossing.position);
                (metres <= watching_metres).then(|| {
                    let at = speed.and_then(|speed| arrival(estimate.at, metres, speed));
                    let alerted = metres <= alerting_metres && arrives_within(now, at, horizon);
                    (
                        crossing.id,
                        Prediction {
                            metres,
                            at,
                            confidence: if alerted {
                                Confidence::High
                            } else {
                                Confidence::Low
                            },
                        },
                    )
                })
            })
            .collect();
    }
}

pub(crate) fn metres<P: Precision>(radius: Radius) -> P {
    P::from_f64_rounded(radius.as_metres())
}

pub(crate) fn arrives_within(
    now: DateTime<Utc>,
    at: Option<DateTime<Utc>>,
    horizon: TimeDelta,
) -> bool {
    at.is_some_and(|at| at - now <= horizon)
}

pub(crate) fn arrival<P: Precision>(
    at: DateTime<Utc>,
    metres: P,
    speed_mps: P,
) -> Option<DateTime<Utc>> {
    if speed_mps <= P::zero() {
        return None;
    }
    let seconds: f64 = (metres / speed_mps).into();
    let milliseconds = seconds * 1_000.0;
    at.checked_add_signed(TimeDelta::try_milliseconds(milliseconds as i64)?)
}

impl<P: Precision, C: Crossings<P>, E: Estimator<P>> Predict<P> for CrowFlies<P, C, E> {
    fn observe(&mut self, event: Event<P>) -> Result<(), OutOfOrder> {
        self.clock.observe(&event)?;
        match event {
            Event::Sampled(sample) => self.sampled(sample),
            Event::Elapsed(now) => self.predict_at(now),
        }
        Ok(())
    }

    fn predictions(&self) -> &Predictions<P> {
        &self.predictions
    }
}

#[cfg(test)]
mod tests {
    use num_traits::float::TotalOrder;

    use domain::Span;

    use geo::Destination;
    use geo_types::{Coord, Point};

    use crate::estimate::{DEFAULT_STILL_WITHIN, Placed};
    use crate::predict::nearest_first;
    use crate::radii::{Alerting, Watching};

    use super::*;

    const DEGREE_OF_LATITUDE_M: f64 = 111_195.0;
    const HUNDREDTH_DEGREE_M: f64 = DEGREE_OF_LATITUDE_M / 100.0;
    const TOLERANCE_M: f64 = 10.0;

    fn instant() -> DateTime<Utc> {
        DateTime::from_timestamp_millis(1_785_098_609_000).expect("an instant")
    }

    fn crossings<P: Precision>() -> Vec<CrossingCompact<P>> {
        vec![
            CrossingCompact::at(1, 50.01, 0.0).expect("on the globe"),
            CrossingCompact::at(2, 50.02, 0.0).expect("on the globe"),
            CrossingCompact::at(3, 50.03, 0.0).expect("on the globe"),
        ]
    }

    fn radius(metres: f64) -> Radius {
        Radius::new(metres).expect("a radius")
    }

    fn radii(watching_metres: f64, alerting_metres: f64, horizon: &str) -> Radii {
        Radii::new(
            Watching {
                radius: radius(watching_metres),
            },
            Alerting {
                radius: radius(alerting_metres),
                horizon: Span::new(horizon).expect("a span"),
            },
        )
        .expect("alerting within what it watches")
    }

    fn predictor() -> CrowFlies<f64> {
        CrowFlies::new(
            crossings(),
            radii(5_000.0, 5_000.0, "5m"),
            LastMove::new(DEFAULT_STILL_WITHIN),
        )
    }

    #[derive(Debug, Clone, Copy)]
    struct Steady<P: Precision> {
        velocity: Velocity<P>,
        latest: Option<Sample<P>>,
    }

    impl<P: Precision> Estimator<P> for Steady<P> {
        fn observe(&mut self, sample: Sample<P>) {
            self.latest = Some(sample);
        }

        fn estimate_at(&self, _at: DateTime<Utc>) -> Option<Estimate<P>> {
            self.latest.map(|latest| Estimate {
                at: latest.t,
                position: latest.gps.position,
                velocity: Some(self.velocity),
            })
        }
    }

    #[derive(Debug, Clone, Copy)]
    struct Northward {
        from: Point<f64>,
        speed_mps: f64,
        since: Option<DateTime<Utc>>,
    }

    impl Estimator<f64> for Northward {
        fn observe(&mut self, sample: Sample<f64>) {
            self.since.get_or_insert(sample.t);
        }

        fn estimate_at(&self, at: DateTime<Utc>) -> Option<Estimate<f64>> {
            let since = self.since?;
            let metres = self.speed_mps * (at - since).as_seconds_f64();
            Some(Estimate {
                at,
                position: Haversine.destination(self.from, 0.0, metres),
                velocity: Some(Velocity {
                    speed_mps: self.speed_mps,
                    heading_degrees: 0.0,
                }),
            })
        }
    }

    fn steady<P: Precision>(speed_mps: P) -> Steady<P> {
        Steady {
            velocity: Velocity {
                speed_mps,
                heading_degrees: P::zero(),
            },
            latest: None,
        }
    }

    fn at_speed(
        speed_mps: f64,
        alerting_radius_metres: f64,
        horizon: &str,
    ) -> CrowFlies<f64, Vec<CrossingCompact<f64>>, Steady<f64>> {
        CrowFlies::new(
            crossings(),
            radii(5_000.0, alerting_radius_metres, horizon),
            steady(speed_mps),
        )
    }

    fn fix_at(latitude: f64, after: i64) -> Sample<f64> {
        Sample::at(instant() + TimeDelta::seconds(after), latitude, 0.0).expect("on the globe")
    }

    fn fix() -> Sample<f64> {
        fix_at(50.0, 0)
    }

    fn assert_near(got: f64, want: f64) {
        assert!((got - want).abs() < TOLERANCE_M, "{got} is not near {want}");
    }

    fn ids<P: Precision + TotalOrder>(predictor: &impl Predict<P>) -> Vec<u32> {
        nearest_first(predictor.predictions())
            .into_iter()
            .map(|(crossing_compact_id, _)| crossing_compact_id.get())
            .collect()
    }

    fn nearest<P: Precision + TotalOrder>(
        predictor: &impl Predict<P>,
        rank: usize,
    ) -> Prediction<P> {
        *nearest_first(predictor.predictions())[rank].1
    }

    fn confidences<P: Precision + TotalOrder>(
        predictor: &impl Predict<P>,
    ) -> Vec<(u32, Confidence)> {
        nearest_first(predictor.predictions())
            .into_iter()
            .map(|(crossing_compact_id, prediction)| {
                (crossing_compact_id.get(), prediction.confidence)
            })
            .collect()
    }

    #[test]
    fn nothing_is_predicted_before_a_fix() {
        assert!(predictor().predictions().is_empty());
    }

    #[test]
    fn a_fix_predicts_every_crossing_inside_the_radius_nearest_first() {
        let mut predictor = predictor();

        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");

        assert_eq!(ids(&predictor), vec![1, 2, 3]);
    }

    #[test]
    fn a_crossing_outside_the_radius_is_not_predicted() {
        let mut predictor = CrowFlies::new(
            crossings(),
            radii(2_000.0, 2_000.0, "5m"),
            LastMove::new(DEFAULT_STILL_WITHIN),
        );

        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");

        assert_eq!(ids(&predictor), vec![1], "only the one inside 2km");
    }

    #[test]
    fn the_distance_is_the_straight_line_to_the_crossing() {
        let mut predictor = predictor();

        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");

        assert_near(nearest(&predictor, 0).metres, HUNDREDTH_DEGREE_M);
        assert_near(nearest(&predictor, 2).metres, 3.0 * HUNDREDTH_DEGREE_M);
    }

    #[test]
    fn the_time_is_the_distance_at_the_estimated_speed() {
        let mut predictor = at_speed(10.0, 5_000.0, "5m");

        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");

        let predicted = nearest(&predictor, 0).at.expect("a time");
        let seconds = (predicted - instant()).as_seconds_f64();
        assert!(
            (seconds - HUNDREDTH_DEGREE_M / 10.0).abs() < 1.0,
            "{seconds}s is not the time to cover {HUNDREDTH_DEGREE_M}m at 10m/s",
        );
    }

    #[test]
    fn a_crossing_arriving_within_the_horizon_is_predicted_with_high_confidence() {
        let mut predictor = at_speed(10.0, 5_000.0, "5m");

        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");

        assert_eq!(
            confidences(&predictor),
            vec![
                (1, Confidence::High),
                (2, Confidence::High),
                (3, Confidence::Low)
            ],
            "at 10m/s the crossings arrive in about 111s, 222s, and 334s, against a 5m horizon",
        );
    }

    #[test]
    fn a_shorter_horizon_holds_fewer_crossings_with_high_confidence() {
        let mut predictor = at_speed(10.0, 5_000.0, "2m");

        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");

        assert_eq!(
            confidences(&predictor),
            vec![
                (1, Confidence::High),
                (2, Confidence::Low),
                (3, Confidence::Low)
            ],
        );
    }

    #[test]
    fn a_crossing_beyond_the_alerting_radius_is_predicted_with_low_confidence() {
        let mut predictor = at_speed(10.0, 2_000.0, "5m");

        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");

        assert_eq!(
            confidences(&predictor),
            vec![
                (1, Confidence::High),
                (2, Confidence::Low),
                (3, Confidence::Low)
            ],
            "every crossing arrives within 5m at 10m/s, but only the first lies within 2km",
        );
    }

    #[test]
    fn a_crossing_with_no_time_of_arrival_is_predicted_with_low_confidence() {
        let mut predictor = at_speed(0.0, 5_000.0, "5m");

        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");

        assert_eq!(
            confidences(&predictor),
            vec![
                (1, Confidence::Low),
                (2, Confidence::Low),
                (3, Confidence::Low)
            ],
        );
    }

    #[test]
    fn nothing_is_said_about_speed_before_a_fix_has_been_predicted_from() {
        let predictor = predictor();

        assert_eq!(predictor.speed_mps(), None);
    }

    #[test]
    fn a_speed_the_receiver_reports_is_left_to_the_estimator() {
        let mut predictor = predictor();

        predictor
            .observe(Event::Sampled(fix().with_speed_mps(Some(10.0))))
            .expect("an event in order");

        assert_eq!(predictor.speed_mps(), None);
        assert_eq!(nearest(&predictor, 0).at, None);
    }

    #[test]
    fn the_speed_it_predicted_at_is_the_estimated_one() {
        let mut predictor = predictor();
        predictor
            .observe(Event::Sampled(fix_at(49.99, 0)))
            .expect("an event in order");

        predictor
            .observe(Event::Sampled(fix_at(50.0, 100)))
            .expect("an event in order");

        let estimated = predictor.speed_mps().expect("an estimated speed");
        assert!(
            (estimated - HUNDREDTH_DEGREE_M / 100.0).abs() < TOLERANCE_M,
            "{estimated}m/s is not a hundredth of a degree in a hundred seconds",
        );
    }

    #[test]
    fn a_fix_behind_the_clock_but_ahead_of_the_last_fix_is_taken() {
        let mut predictor = predictor();
        predictor
            .observe(Event::Sampled(fix_at(49.99, 0)))
            .expect("an event in order");
        predictor
            .observe(Event::Elapsed(instant() + TimeDelta::seconds(60)))
            .expect("a time signal");

        predictor
            .observe(Event::Sampled(fix_at(50.0, 10)))
            .expect("a fix newer than the last one");

        assert_eq!(predictor.latest().expect("a fix").latitude(), 50.0);
        assert_eq!(
            predictor.now(),
            Some(instant() + TimeDelta::seconds(60)),
            "the clock stays where the signal put it rather than winding back to the fix"
        );
    }

    #[test]
    fn a_fix_behind_the_last_fix_is_refused() {
        let mut predictor = predictor();
        predictor
            .observe(Event::Sampled(fix_at(50.0, 30)))
            .expect("an event in order");

        let refused = predictor.observe(Event::Sampled(fix_at(49.99, 10)));

        assert!(refused.is_err());
        assert_eq!(predictor.latest().expect("a fix").latitude(), 50.0);
    }

    #[test]
    fn the_crossings_it_predicts_against_are_the_ones_it_was_given() {
        let predictor = predictor();

        assert_eq!(predictor.crossings().len(), crossings::<f64>().len());
    }

    #[test]
    fn the_time_is_the_distance_at_the_speed_estimated_from_the_fixes_before() {
        let mut predictor = predictor();

        predictor
            .observe(Event::Sampled(fix_at(49.99, 0)))
            .expect("an event in order");
        predictor
            .observe(Event::Sampled(fix_at(50.0, 100)))
            .expect("an event in order");

        let predicted = nearest(&predictor, 0).at.expect("a time");
        let seconds = (predicted - (instant() + TimeDelta::seconds(100))).as_seconds_f64();
        assert!((seconds - 100.0f64).abs() < 1.0, "{seconds}s is not 100s");
    }

    #[test]
    fn the_first_fix_predicts_a_distance_and_no_time() {
        let mut predictor = predictor();

        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");

        assert_near(nearest(&predictor, 0).metres, HUNDREDTH_DEGREE_M);
        assert_eq!(nearest(&predictor, 0).at, None);
    }

    #[test]
    fn a_stationary_train_predicts_a_distance_and_no_time() {
        let mut predictor = at_speed(0.0, 5_000.0, "5m");

        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");

        assert_near(nearest(&predictor, 0).metres, HUNDREDTH_DEGREE_M);
        assert_eq!(nearest(&predictor, 0).at, None);
    }

    #[test]
    fn a_fix_that_has_not_moved_predicts_no_time() {
        let mut predictor = predictor();

        predictor
            .observe(Event::Sampled(fix_at(50.0, 0)))
            .expect("an event in order");
        predictor
            .observe(Event::Sampled(fix_at(50.0, 10)))
            .expect("an event in order");

        assert_eq!(nearest(&predictor, 0).at, None);
    }

    #[test]
    fn a_sample_advances_the_clock_to_its_own_timestamp() {
        let mut predictor = predictor();

        predictor
            .observe(Event::Sampled(fix_at(50.0, 30)))
            .expect("an event in order");

        assert_eq!(predictor.now(), Some(instant() + TimeDelta::seconds(30)));
    }

    #[test]
    fn time_passing_advances_the_clock_and_leaves_a_still_estimate_s_arrivals_alone() {
        let mut predictor = at_speed(10.0, 5_000.0, "5m");
        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");
        let predicted = distances_and_arrivals(&predictor);

        predictor
            .observe(Event::Elapsed(instant() + TimeDelta::seconds(60)))
            .expect("an event in order");

        assert_eq!(predictor.now(), Some(instant() + TimeDelta::seconds(60)));
        assert_eq!(
            distances_and_arrivals(&predictor),
            predicted,
            "the same instants"
        );
    }

    fn distances_and_arrivals(
        predictor: &impl Predict<f64>,
    ) -> Vec<(u32, f64, Option<DateTime<Utc>>)> {
        predictor
            .predictions()
            .iter()
            .map(|(id, prediction)| (id.get(), prediction.metres, prediction.at))
            .collect()
    }

    #[test]
    fn a_crossing_comes_within_the_horizon_as_time_passes() {
        let mut predictor = at_speed(10.0, 5_000.0, "1m");
        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");
        assert_eq!(nearest(&predictor, 0).confidence, Confidence::Low);

        predictor
            .observe(Event::Elapsed(instant() + TimeDelta::seconds(60)))
            .expect("an event in order");

        assert_eq!(nearest(&predictor, 0).confidence, Confidence::High);
    }

    #[test]
    fn time_passing_measures_from_where_the_estimate_has_moved_to() {
        const AT_THE_FIX: Point<f64> = Point(Coord { x: 0.0, y: 50.0 });
        let mut predictor = CrowFlies::new(
            crossings(),
            radii(5_000.0, 5_000.0, "5m"),
            Northward {
                from: AT_THE_FIX,
                speed_mps: 10.0,
                since: None,
            },
        );
        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");

        predictor
            .observe(Event::Elapsed(instant() + TimeDelta::seconds(60)))
            .expect("an event in order");

        assert_near(nearest(&predictor, 0).metres, HUNDREDTH_DEGREE_M - 600.0);
        let arrives = nearest(&predictor, 0).at.expect("a time");
        let seconds = (arrives - instant()).as_seconds_f64();
        assert!(
            (seconds - HUNDREDTH_DEGREE_M / 10.0).abs() < 1.0,
            "{seconds}s is not the time to cover {HUNDREDTH_DEGREE_M}m at 10m/s from the fix",
        );
    }

    #[test]
    fn a_time_behind_the_clock_is_refused() {
        let mut predictor = predictor();
        predictor
            .observe(Event::Sampled(fix_at(50.0, 30)))
            .expect("an event in order");

        let refused = predictor.observe(Event::Elapsed(instant()));

        assert_eq!(
            refused,
            Err(OutOfOrder {
                now: instant() + TimeDelta::seconds(30),
                at: instant(),
            })
        );
        assert_eq!(predictor.now(), Some(instant() + TimeDelta::seconds(30)));
    }

    #[test]
    fn a_sample_behind_the_clock_is_refused_and_predicts_nothing() {
        let mut predictor = predictor();
        predictor
            .observe(Event::Sampled(fix_at(50.0, 30)))
            .expect("an event in order");
        let predicted = predictor.predictions().clone();

        let refused = predictor.observe(Event::Sampled(fix_at(50.02, 0)));

        assert!(refused.is_err());
        assert_eq!(predictor.predictions(), &predicted);
        assert_eq!(predictor.now(), Some(instant() + TimeDelta::seconds(30)));
    }

    #[test]
    fn a_second_event_at_the_same_instant_is_accepted() {
        let mut predictor = predictor();
        predictor
            .observe(Event::Sampled(fix_at(49.99, 30)))
            .expect("an event in order");

        let again = predictor.observe(Event::Sampled(fix_at(50.0, 30)));

        assert!(again.is_ok());
        assert_eq!(predictor.latest().expect("a fix").latitude(), 50.0);
    }

    #[test]
    fn the_whole_prediction_runs_at_the_precision_the_device_uses() {
        let mut predictor = CrowFlies::new(
            crossings::<f32>(),
            radii(5_000.0, 5_000.0, "5m"),
            steady(10.0f32),
        );
        let fix = Sample::<f32>::at(instant(), 50.0, 0.0).expect("on the globe");

        predictor
            .observe(Event::Sampled(fix))
            .expect("an event in order");

        assert_eq!(ids(&predictor), vec![1, 2, 3]);
        assert_near(f64::from(nearest(&predictor, 0).metres), HUNDREDTH_DEGREE_M);

        let predicted = nearest(&predictor, 0).at.expect("a time");
        let seconds = (predicted - instant()).as_seconds_f64();
        assert!(
            (seconds - HUNDREDTH_DEGREE_M / 10.0).abs() < 1.0,
            "{seconds}s is not the time to cover {HUNDREDTH_DEGREE_M}m at 10m/s",
        );
    }

    #[test]
    fn distances_are_measured_from_the_estimate_rather_than_the_fix() {
        const PLACED_AT_SECOND_CROSSING: Point<f64> = Point(Coord { x: 0.0, y: 50.02 });
        let mut predictor = CrowFlies::new(
            crossings(),
            radii(5_000.0, 5_000.0, "5m"),
            Placed(Estimate {
                at: instant(),
                position: PLACED_AT_SECOND_CROSSING,
                velocity: None,
            }),
        );

        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");

        assert_eq!(ids(&predictor)[0], 2);
        assert_near(nearest(&predictor, 0).metres, 0.0);
        assert_near(nearest(&predictor, 1).metres, HUNDREDTH_DEGREE_M);
    }

    #[test]
    fn an_empty_set_of_crossings_predicts_nothing() {
        let mut predictor = CrowFlies::new(
            Vec::new(),
            radii(5_000.0, 5_000.0, "5m"),
            LastMove::<f64>::new(DEFAULT_STILL_WITHIN),
        );

        predictor
            .observe(Event::Sampled(fix()))
            .expect("an event in order");

        assert!(predictor.predictions().is_empty());
    }
}
