use std::time::Instant;

use chrono::Utc;
use url::Url;

use domain::Span;
use medallion::{MedallionArgs, Root};
use medallion_model::{Area, CaptureMethod, Feed, Label, MotisSource};

use crate::capture::{Capture, Captured, Coverage, Unresolved};
use crate::client::{DEFAULT_BASE_URL, MotisClient, MotisError};
use crate::landing::{CaptureInstants, SegmentLog};
use crate::realtime::RealtimeFloor;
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

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("asking the Motis server for its version: {0}")]
    Version(#[source] MotisError),
    #[error("recording the Motis source: {0}")]
    Source(#[from] SourceError),
}

pub async fn start_capture(
    args: &MotisSampleArgs,
    root: &Root,
    area: Option<Area>,
    method: CaptureMethod,
) -> Result<Capture, StartError> {
    let client = MotisClient::new(&args.motis_url);
    let motis_version = client.motis_version().await.map_err(StartError::Version)?;
    let source = MotisSource {
        base_url: args.motis_url.clone(),
        motis_version,
        feed: args.feed,
        area,
        label: args.label.clone(),
        method,
    };
    let registered = register(root, &source, Utc::now()).await?;
    tracing::info!(
        source_id = %registered.id,
        registration = ?registered.registration,
        method = method.as_ref(),
        "recorded the Motis source"
    );
    tracing::info!(
        motis_url = %args.motis_url,
        medallion_root = %root.path().display(),
        sample_interval = %args.sample_interval,
        sample_duration = %args.sample_duration,
        zoom = %args.zoom,
        "starting to sample motis"
    );
    Ok(Capture::new(
        client,
        SegmentLog::new(root.clone(), registered.id),
        args.zoom,
        args.sample_interval,
    ))
}

pub(crate) async fn sample(
    instants: CaptureInstants,
    coverage: &Coverage,
    capture: &mut Capture,
    realtime_floor: Option<RealtimeFloor>,
) {
    tracing::info!(as_of = %instants.as_of, "sampling motis");
    let started = Instant::now();
    let captured = capture.capture(instants, coverage).await;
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
                "sampled motis"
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
