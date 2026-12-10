use std::iter::successors;

use chrono::{DateTime, Utc};

use domain::Span;
use medallion::Root;
use medallion_model::{Area, CaptureMethod};

use crate::capture::{Capture, Coverage};
use crate::landing::CaptureInstants;
use crate::sample::{MotisSampleArgs, StartError, sample, start_capture};

#[derive(Debug, clap::Args)]
pub struct PredictArgs {
    #[command(flatten)]
    pub sample: MotisSampleArgs,
    /// The instant the first sample's window starts, in RFC 3339, such as 2026-12-14T00:00:00Z.
    #[arg(long)]
    pub from: DateTime<Utc>,
}

#[derive(Debug)]
pub struct Predictor {
    capture: Capture,
    from: DateTime<Utc>,
    interval: Span,
    duration: Span,
}

impl Predictor {
    pub async fn start(args: &PredictArgs, root: &Root, area: Area) -> Result<Self, StartError> {
        let sample = &args.sample;
        Ok(Self {
            capture: start_capture(sample, root, Some(area), CaptureMethod::Predicted).await?,
            from: args.from,
            interval: sample.sample_interval,
            duration: sample.sample_duration,
        })
    }

    pub async fn run(mut self, coverage: &Coverage) {
        for as_of in instants(self.from, self.interval, self.duration) {
            let instants = CaptureInstants {
                captured_at: Utc::now(),
                as_of,
            };
            sample(instants, coverage, &mut self.capture, None).await;
        }
        tracing::info!(sample_duration = %self.duration, "predicted the whole duration; stopping");
    }
}

fn instants(
    from: DateTime<Utc>,
    interval: Span,
    duration: Span,
) -> impl Iterator<Item = DateTime<Utc>> {
    let step = interval.time_delta();
    let end = from + duration.time_delta();
    successors(Some(from), move |start| Some(*start + step))
        .take_while(move |start| *start < end)
        .map(move |start| start + step / 2)
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;

    use super::*;

    fn windows(from: &str, interval: &str, duration: &str) -> Vec<(DateTime<Utc>, DateTime<Utc>)> {
        let half = TimeDelta::minutes(5);
        instants(
            from.parse().unwrap(),
            Span::new(interval).unwrap(),
            Span::new(duration).unwrap(),
        )
        .map(|as_of| (as_of - half, as_of + half))
        .collect()
    }

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    #[test]
    fn a_days_windows_run_back_to_back_from_its_start_to_its_end() {
        let windows = windows("2026-12-14T00:00:00Z", "10m", "1d");

        assert_eq!(windows.len(), 144);
        assert_eq!(windows.first().unwrap().0, at("2026-12-14T00:00:00Z"));
        assert_eq!(windows.last().unwrap().1, at("2026-12-15T00:00:00Z"));
        for pair in windows.windows(2) {
            assert_eq!(
                pair[0].1, pair[1].0,
                "a gap or an overlap after {:?}",
                pair[0]
            );
        }
    }

    #[test]
    fn a_duration_ending_partway_through_a_window_takes_that_whole_window() {
        let windows = windows("2026-12-14T00:00:00Z", "10m", "25m");

        assert_eq!(
            windows,
            [
                (at("2026-12-14T00:00:00Z"), at("2026-12-14T00:10:00Z")),
                (at("2026-12-14T00:10:00Z"), at("2026-12-14T00:20:00Z")),
                (at("2026-12-14T00:20:00Z"), at("2026-12-14T00:30:00Z")),
            ]
        );
    }
}
