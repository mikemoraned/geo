use std::future::Future;

use chrono::{DateTime, Utc};
use futures::{Stream, StreamExt};
use tokio_stream::wrappers::IntervalStream;

use domain::Span;
use medallion::Root;
use medallion_model::{Area, CaptureMethod};

use crate::capture::{Capture, Coverage};
use crate::landing::CaptureInstants;
use crate::realtime::{RealtimeFloor, RealtimeShare};
use crate::sample::{MotisSampleArgs, StartError, sample, start_capture};

#[derive(Debug, clap::Args)]
pub struct PollArgs {
    #[command(flatten)]
    pub sample: MotisSampleArgs,
    /// Warn when a poll's share of realtime legs falls below this, a number from 0 to 1.
    #[arg(long)]
    pub min_realtime_share: Option<RealtimeShare>,
    /// Leave a poll of fewer legs than this unwarned, whatever its share of realtime legs.
    #[arg(long, default_value_t = 0)]
    pub min_realtime_legs: usize,
}

pub trait Look {
    fn coverage(&mut self, now: DateTime<Utc>) -> impl Future<Output = Option<Coverage>>;
}

impl Look for Coverage {
    async fn coverage(&mut self, _now: DateTime<Utc>) -> Option<Coverage> {
        Some(self.clone())
    }
}

#[derive(Debug)]
pub struct Poller {
    capture: Capture,
    interval: Span,
    duration: Span,
    realtime_floor: Option<RealtimeFloor>,
}

impl Poller {
    pub async fn start(
        args: &PollArgs,
        root: &Root,
        area: Option<Area>,
    ) -> Result<Self, StartError> {
        let sample = &args.sample;
        Ok(Self {
            capture: start_capture(sample, root, area, CaptureMethod::Polled).await?,
            interval: sample.sample_interval,
            duration: sample.sample_duration,
            realtime_floor: args.min_realtime_share.map(|share| RealtimeFloor {
                share,
                min_legs: args.min_realtime_legs,
            }),
        })
    }

    pub async fn run(mut self, look: &mut impl Look) {
        let ticks = ticks(self.interval, self.duration);
        tokio::pin!(ticks);
        while ticks.next().await.is_some() {
            poll(Utc::now(), look, &mut self.capture, self.realtime_floor).await;
        }
    }
}

fn ticks(interval: Span, duration: Span) -> impl Stream<Item = tokio::time::Instant> {
    IntervalStream::new(tokio::time::interval(interval.duration())).take_until(stop(duration))
}

async fn stop(duration: Span) {
    tokio::select! {
        _ = tokio::signal::ctrl_c() => tracing::info!("interrupted; stopping"),
        () = tokio::time::sleep(duration.duration()) => {
            tracing::info!(sample_duration = %duration, "sample duration reached; stopping");
        }
    }
}

async fn poll(
    now: DateTime<Utc>,
    look: &mut impl Look,
    capture: &mut Capture,
    realtime_floor: Option<RealtimeFloor>,
) {
    if let Some(coverage) = look.coverage(now).await {
        sample(
            CaptureInstants::polled(now),
            &coverage,
            capture,
            realtime_floor,
        )
        .await;
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_tick_due_at_the_deadline_does_not_poll() {
        let polls = ticks(Span::new("10m").unwrap(), Span::new("2h").unwrap())
            .count()
            .await;

        assert_eq!(polls, 12);
    }
}
