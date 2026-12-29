use std::io::{self, Write};

use domain::{Sample, SessionId};
use platform_core::replay::{Fix, PackError, Recorded, pack};
use session_crossings::gold::Replay;

#[derive(Debug, thiserror::Error)]
pub enum ReplayError {
    #[error("session {session} has no samples")]
    NoSamples { session: SessionId },
    #[error("session {session} has a sample {ms} ms from its start, outside what a replay holds")]
    OutOfSpan { session: SessionId, ms: i64 },
    #[error(transparent)]
    Pack(#[from] PackError),
    #[error("writing the replays: {0}")]
    Write(#[from] io::Error),
}

pub fn write_replays(replays: &[Replay], mut to: impl Write) -> Result<usize, ReplayError> {
    let journeys = replays.iter().map(journey).collect::<Result<Vec<_>, _>>()?;
    let packed = pack(&journeys)?;
    to.write_all(&packed)?;
    Ok(packed.len())
}

fn journey(replay: &Replay) -> Result<Recorded<Vec<Fix>>, ReplayError> {
    let start = replay
        .samples
        .first()
        .ok_or_else(|| ReplayError::NoSamples {
            session: replay.session.clone(),
        })?
        .t;
    let fixes = replay
        .samples
        .iter()
        .map(|sample| {
            let ms = (sample.t - start).num_milliseconds();
            let since_start_ms = u32::try_from(ms).map_err(|_| ReplayError::OutOfSpan {
                session: replay.session.clone(),
                ms,
            })?;
            Ok(fix(since_start_ms, sample))
        })
        .collect::<Result<_, ReplayError>>()?;
    Ok(Recorded { start, fixes })
}

fn fix(since_start_ms: u32, sample: &Sample<f64>) -> Fix {
    let gps = &sample.gps;
    Fix {
        since_start_ms,
        latitude: gps.latitude() as f32,
        longitude: gps.longitude() as f32,
        speed_mps: gps.speed_mps.map(|speed| speed as f32),
        heading_degrees: gps.heading_degrees.map(|heading| heading as f32),
        accuracy_metres: gps.accuracy_metres.map(|accuracy| accuracy as f32),
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use platform_core::replay::Replays;

    use super::*;

    const MANNHEIM: (f64, f64) = (49.479518, 8.469109);
    const NEXT_TO_MANNHEIM: (f64, f64) = (49.479479, 8.468973);
    const EDINBURGH: (f64, f64) = (55.952, -3.189);

    fn replay(session: &str, samples: Vec<Sample<f64>>) -> Replay {
        Replay {
            session: SessionId::new(session).unwrap(),
            crossings: 5,
            samples,
        }
    }

    fn sample(second: u32, (lat, lon): (f64, f64)) -> Sample<f64> {
        Sample::at(
            Utc.with_ymd_and_hms(2026, 7, 22, 14, 28, second).unwrap(),
            lat,
            lon,
        )
        .unwrap()
    }

    fn written(replays: &[Replay]) -> Vec<u32> {
        let mut bytes = Vec::new();
        let len = write_replays(replays, &mut bytes).unwrap();
        assert_eq!(len, bytes.len());
        bytes
            .chunks(4)
            .map(|word| u32::from_le_bytes(word.try_into().unwrap()))
            .collect()
    }

    fn two_sessions() -> Vec<Replay> {
        vec![
            replay(
                "a489b094-ff85-5c4d-8de7-8cf7cf753ec1",
                vec![
                    Sample {
                        gps: sample(10, MANNHEIM)
                            .gps
                            .with_speed_mps(Some(1.5))
                            .with_heading_degrees(Some(270.0))
                            .with_accuracy_metres(Some(4.0)),
                        ..sample(10, MANNHEIM)
                    },
                    sample(59, NEXT_TO_MANNHEIM),
                ],
            ),
            replay(
                "caa827e6-a38c-560f-9e6b-f63dba2af29d",
                vec![sample(30, EDINBURGH)],
            ),
        ]
    }

    #[test]
    fn each_session_becomes_a_journey_timed_from_its_first_sample() {
        let words = written(&two_sessions());
        let replays = Replays::new(bytemuck::cast_slice(&words)).unwrap();

        let read_back: Vec<Recorded<Vec<Fix>>> = replays
            .iter()
            .map(|journey| Recorded {
                start: journey.start(),
                fixes: journey.iter().collect(),
            })
            .collect();

        assert_eq!(
            read_back,
            [
                Recorded {
                    start: Utc.with_ymd_and_hms(2026, 7, 22, 14, 28, 10).unwrap(),
                    fixes: vec![
                        Fix {
                            since_start_ms: 0,
                            latitude: 49.47952,
                            longitude: 8.469109,
                            speed_mps: Some(1.5),
                            heading_degrees: Some(270.0),
                            accuracy_metres: Some(4.0),
                        },
                        Fix {
                            since_start_ms: 49_000,
                            latitude: 49.47948,
                            longitude: 8.468973,
                            speed_mps: None,
                            heading_degrees: None,
                            accuracy_metres: None,
                        },
                    ],
                },
                Recorded {
                    start: Utc.with_ymd_and_hms(2026, 7, 22, 14, 28, 30).unwrap(),
                    fixes: vec![Fix {
                        since_start_ms: 0,
                        latitude: 55.952,
                        longitude: -3.189,
                        speed_mps: None,
                        heading_degrees: None,
                        accuracy_metres: None,
                    }],
                },
            ]
        );
    }

    #[test]
    fn a_session_without_samples_is_refused() {
        let mut bytes = Vec::new();

        let error = write_replays(
            &[replay("a489b094-ff85-5c4d-8de7-8cf7cf753ec1", vec![])],
            &mut bytes,
        )
        .unwrap_err();

        assert!(matches!(error, ReplayError::NoSamples { .. }), "{error}");
        assert!(bytes.is_empty());
    }

    #[test]
    fn a_session_that_goes_back_in_time_is_refused() {
        let mut bytes = Vec::new();

        let error = write_replays(
            &[replay(
                "a489b094-ff85-5c4d-8de7-8cf7cf753ec1",
                vec![sample(30, MANNHEIM), sample(10, MANNHEIM)],
            )],
            &mut bytes,
        )
        .unwrap_err();

        assert!(
            matches!(error, ReplayError::OutOfSpan { ms: -20_000, .. }),
            "{error}"
        );
        assert!(bytes.is_empty());
    }
}
