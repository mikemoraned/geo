use std::num::NonZeroUsize;

use domain::{CoordinateError, Sample};
use platform_core::pointset::{self, Aligned, PointSet};
use platform_core::replay::{self, Replays};

use crate::kiosk::{Kiosk, Replayed};

include!(concat!(env!("OUT_DIR"), "/carried.rs"));

const _: () = assert!(
    pointset::check(&PACKED.0).is_ok(),
    "the carried crossings are not a point set this reader understands — repack them",
);

const _: () = assert!(
    replay::check(&REPLAYS.0).is_ok(),
    "the carried replays are not a replay file this reader understands — repack the map",
);

pub fn crossings() -> PointSet<'static> {
    #[expect(
        clippy::unwrap_used,
        reason = "the build runs every check on the carried set, and `Aligned` aligns it to 4 bytes"
    )]
    PointSet::new(&PACKED.0).unwrap()
}

pub fn replays() -> Replays<'static> {
    #[expect(
        clippy::unwrap_used,
        reason = "the build runs every check on the carried replays, and `Aligned` aligns them to 4 bytes"
    )]
    Replays::new(&REPLAYS.0).unwrap()
}

#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum ReplayedError {
    #[error("the carried replays hold no sample {sample} in journey {journey}")]
    NoSuchSample { journey: usize, sample: usize },
    #[error(transparent)]
    OffTheGlobe(#[from] CoordinateError),
}

pub fn kiosk() -> Option<Kiosk> {
    let samples = replays()
        .iter()
        .map(|journey| {
            #[expect(
                clippy::unwrap_used,
                reason = "the build refuses a replay file that holds an empty journey"
            )]
            let samples = NonZeroUsize::new(journey.len()).unwrap();
            samples
        })
        .collect();
    Kiosk::new(samples)
}

pub fn replayed(Replayed { journey, sample }: Replayed) -> Result<Sample<f64>, ReplayedError> {
    let no_such_sample = ReplayedError::NoSuchSample { journey, sample };
    let replay = replays().journey(journey).ok_or(no_such_sample)?;
    let fix = replay.get(sample).ok_or(no_such_sample)?;
    Ok(fix.sample(replay.start())?)
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};
    use domain::Sample;
    use domain::places::DRESDEN_HBF;
    use geo::Contains;
    use geo_types::Point;
    use medallion::Country;
    use predictor::{
        CrowFlies, DEFAULT_RADII, DEFAULT_STILL_WITHIN, Event, LastMove, Predict, nearest_first,
    };

    use crux_core::Core;
    use platform_core::notice::NoticeKind;
    use platform_core::{Effect, Event as LookoutEvent, Lookout};

    use crate::Device;
    use crate::kiosk::Showing;
    use crate::panel::CHARACTERS_PER_LINE;

    use super::*;

    #[test]
    fn the_carried_crossings_are_not_empty() {
        assert!(!crossings().is_empty());
    }

    #[test]
    fn the_carried_bytes_are_aligned_for_casting() {
        assert_eq!(PACKED.0.as_ptr() as usize % 4, 0);
        assert_eq!(REPLAYS.0.as_ptr() as usize % 4, 0);
    }

    #[test]
    fn the_carried_replays_are_not_empty() {
        assert!(!replays().is_empty());
    }

    #[test]
    fn the_carried_kiosk_plays_each_carried_replay_then_returns_to_live_data() {
        let mut kiosk = kiosk().unwrap();
        let now = std::time::Instant::now();

        let shown: Vec<Showing> = (0..=replays().len()).map(|_| kiosk.advance(now)).collect();

        let mut expected: Vec<Showing> = (0..replays().len()).map(Showing::Replay).collect();
        expected.push(Showing::Live);
        assert_eq!(shown, expected);
    }

    #[test]
    fn the_last_replay_label_fits_on_a_line() {
        let mut kiosk = kiosk().unwrap();
        let now = std::time::Instant::now();
        (0..replays().len()).for_each(|_| {
            kiosk.advance(now);
        });

        let label = kiosk.label().unwrap();

        assert!(label.chars().count() <= CHARACTERS_PER_LINE, "{label:?}");
    }

    #[test]
    fn replaying_a_carried_journey_notifies_the_device_of_an_alert() {
        let core: Core<Lookout<Device>> = Core::new();
        core.process_event(LookoutEvent::Reset);
        let journey = replays().journey(0).unwrap();

        let kinds: Vec<NoticeKind> = (0..journey.len())
            .flat_map(|sample| {
                let sample = replayed(Replayed { journey: 0, sample }).unwrap();
                core.process_event(LookoutEvent::Position(sample))
            })
            .filter_map(|effect| match effect {
                Effect::Notify(request) => Some(request.operation.0),
                _ => None,
            })
            .flatten()
            .map(|notice| notice.kind)
            .collect();

        assert!(kinds.contains(&NoticeKind::Alerted), "{kinds:?}");
    }

    #[test]
    fn a_replay_starts_when_its_journey_was_recorded() {
        let sample = replayed(Replayed {
            journey: 0,
            sample: 0,
        })
        .unwrap();

        assert_eq!(
            sample.t,
            DateTime::<Utc>::from_timestamp_millis(1_784_730_539_276).unwrap()
        );
    }

    #[test]
    fn a_sample_past_the_last_journey_is_refused() {
        let past = replays().len();

        assert!(matches!(
            replayed(Replayed {
                journey: past,
                sample: 0,
            }),
            Err(ReplayedError::NoSuchSample { journey, sample: 0 }) if journey == past
        ));
    }

    #[test]
    fn every_carried_fix_is_somewhere_in_a_supported_country() {
        for journey in replays().iter() {
            for fix in journey.iter() {
                let at = Point::new(fix.longitude as f64, fix.latitude as f64);
                assert!(
                    Country::ALL
                        .into_iter()
                        .any(|country| country.bbox().contains(&at)),
                    "{fix:?} is in none of {}",
                    Country::codes(),
                );
            }
        }
    }

    #[test]
    fn every_carried_crossing_is_somewhere_in_a_supported_country() {
        let crossings = crossings();

        for point in crossings.iter() {
            let at = Point::new(point.longitude as f64, point.latitude as f64);
            assert!(
                Country::ALL
                    .into_iter()
                    .any(|country| country.bbox().contains(&at)),
                "{point:?} is in none of {}",
                Country::codes(),
            );
        }
    }

    const NEAREST_TO_DRESDEN: [(u32, f32); 5] = [
        (0x5c9f_65c9, 2335.0),
        (0x3a81_47c0, 2338.4),
        (0xb85f_3371, 2343.1),
        (0xf51f_7627, 2347.4),
        (0xfd00_6a89, 2351.6),
    ];
    const TOLERANCE_M: f32 = 1.0;

    fn at_dresden() -> CrowFlies<f32, PointSet<'static>> {
        let mut predictor = CrowFlies::new(
            crossings(),
            DEFAULT_RADII,
            LastMove::new(DEFAULT_STILL_WITHIN),
        );
        let t = DateTime::<Utc>::from_timestamp_millis(1_785_098_609_000).expect("an instant");
        predictor
            .observe(Event::Sampled(
                Sample::at(t, DRESDEN_HBF.y(), DRESDEN_HBF.x()).expect("on the globe"),
            ))
            .expect("the first event");
        predictor
    }

    #[test]
    fn the_device_agrees_with_the_notebook_about_what_is_nearest() {
        let predictor = at_dresden();

        let ids: Vec<u32> = nearest_first(predictor.predictions())
            .into_iter()
            .take(NEAREST_TO_DRESDEN.len())
            .map(|(crossing_compact_id, _)| crossing_compact_id.get())
            .collect();

        assert_eq!(
            ids,
            NEAREST_TO_DRESDEN.map(|(id, _)| id).to_vec(),
            "a different five crossings, or a different order",
        );
    }

    #[test]
    fn the_device_agrees_with_the_notebook_about_how_far() {
        let predictor = at_dresden();

        for ((crossing_compact_id, prediction), (id, metres)) in
            nearest_first(predictor.predictions())
                .into_iter()
                .zip(NEAREST_TO_DRESDEN)
        {
            assert_eq!(crossing_compact_id.get(), id);
            assert!(
                (prediction.metres - metres).abs() < TOLERANCE_M,
                "{:08x}: the device says {}m, the notebook says {metres}m",
                id,
                prediction.metres,
            );
        }
    }

    #[test]
    fn the_device_agrees_with_the_notebook_about_what_is_near() {
        let predictor = at_dresden();

        assert_eq!(predictor.predictions().len(), 20);
    }
}
