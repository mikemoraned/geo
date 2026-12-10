use std::future::Future;
use std::time::Instant;

use chrono::{DateTime, Utc};
use futures::{Stream, StreamExt};
use tokio_stream::wrappers::IntervalStream;
use url::Url;

use domain::Span;
use medallion::{MedallionArgs, Root};
use medallion_model::{Area, CaptureMethod, Feed, Label, MotisSource};

use crate::capture::{Capture, Captured, Coverage, Unresolved};
use crate::client::{DEFAULT_BASE_URL, MotisClient, MotisError};
use crate::landing::SegmentLog;
use crate::realtime::{RealtimeFloor, RealtimeShare};
use crate::source::{SourceError, register};
use crate::zoom::Zoom;

#[derive(Debug, clap::Args)]
pub struct MotisSampleArgs {
    /// How long to sample for before stopping, such as 1h or 1d.
    #[arg(long)]
    pub sample_duration: Span,
    /// Time between samples, such as 30s or 10m. Each sample asks for the trains running within
    /// this span, centred on its instant.
    #[arg(long, default_value = "30s")]
    pub sample_interval: Span,
    /// Motis zoom level (higher adds subway/tram/bus on top of long-distance rail).
    #[arg(long, default_value_t = Zoom::default())]
    pub zoom: Zoom,
    /// Base URL of the Motis server.
    #[arg(long, default_value = DEFAULT_BASE_URL)]
    pub motis_url: Url,
    /// Which feed the Motis server answers from.
    #[arg(long)]
    pub feed: Feed,
    /// Free text telling two setups of one server apart, such as the timetable build.
    #[arg(long)]
    pub label: Option<Label>,
    #[command(flatten)]
    pub medallion: MedallionArgs,
}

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

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("asking the Motis server for its version: {0}")]
    Version(#[source] MotisError),
    #[error("recording the Motis source: {0}")]
    Source(#[from] SourceError),
}

impl Poller {
    pub async fn start(
        args: &PollArgs,
        root: &Root,
        area: Option<Area>,
    ) -> Result<Self, StartError> {
        let sample = &args.sample;
        let client = MotisClient::new(&sample.motis_url);
        let motis_version = client.motis_version().await.map_err(StartError::Version)?;
        let source = MotisSource {
            base_url: sample.motis_url.clone(),
            motis_version,
            feed: sample.feed,
            area,
            label: sample.label.clone(),
            method: CaptureMethod::Polled,
        };
        let registered = register(root, &source, Utc::now()).await?;
        tracing::info!(
            source_id = %registered.id,
            registration = ?registered.registration,
            "recorded the Motis source"
        );
        tracing::info!(
            motis_url = %sample.motis_url,
            medallion_root = %root.path().display(),
            sample_interval = %sample.sample_interval,
            sample_duration = %sample.sample_duration,
            zoom = %sample.zoom,
            "starting motis poll loop (Ctrl-C to stop early)"
        );
        Ok(Self {
            capture: Capture::new(
                client,
                SegmentLog::new(root.clone(), registered.id),
                sample.zoom,
                sample.sample_interval,
            ),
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
    let Some(coverage) = look.coverage(now).await else {
        return;
    };
    tracing::info!("polling motis");
    let started = Instant::now();
    let captured = capture.capture(now, &coverage).await;
    let took = started.elapsed();
    match captured {
        Ok(captured) => {
            let realtime_share = captured.realtime_share();
            let Captured {
                segments,
                realtime,
                outside,
                no_polyline,
                invalid_polylines,
                unresolved,
                requests,
                filter_took,
                log_took,
            } = captured;
            tracing::info!(
                segments,
                realtime,
                realtime_share = realtime_share.map(tracing::field::display),
                outside,
                no_polyline,
                invalid_polylines = invalid_polylines.len(),
                unresolved = unresolved.len(),
                ?took,
                map_trips_requests = requests.map_trips.requests,
                map_trips_took = ?requests.map_trips.took,
                trip_requests = requests.trip.requests,
                trip_took = ?requests.trip.took,
                ?filter_took,
                ?log_took,
                "polled motis"
            );
            if let Some(floor) = realtime_floor
                && let Some(share) = floor.breached_by(realtime, segments)
            {
                tracing::warn!(
                    %share,
                    floor = %floor.share,
                    "the share of realtime legs fell below the floor"
                );
            }
            if no_polyline > 0 {
                tracing::warn!(no_polyline, "legs without a polyline were not captured");
            }
            for reason in &invalid_polylines {
                tracing::error!(%reason, "a leg with an invalid polyline was ignored");
            }
            for failure in &unresolved {
                match failure {
                    Unresolved::Segment { reason } => {
                        tracing::error!(%reason, "a segment was not captured");
                    }
                    Unresolved::Details { trip_id, reason } => {
                        tracing::error!(%trip_id, %reason, "a trip was captured without its details");
                    }
                }
            }
        }
        Err(err) => tracing::error!(%err, ?took, "capturing from motis failed"),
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
