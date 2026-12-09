use std::collections::BTreeMap;

use chrono::Utc;
use clap::Parser;
use serde::Deserialize;
use tracing_subscriber::EnvFilter;

use medallion::{DatasetSpec, MedallionArgs, Query, QueryError, Root, layers};
use medallion_model::{MOTIS_SEGMENT_V3, MOTIS_SEGMENT_V4, MotisSegmentRowV3, MotisSegmentRowV4};
use motis::landing_to_bronze_promotion::write_segments;

#[derive(Parser)]
#[command(
    about = "Copy bronze motis_segment_v3 into motis_segment_v4, with each row's as_of set to its captured_at"
)]
struct Args {
    #[command(flatten)]
    medallion: MedallionArgs,
}

#[derive(Debug, thiserror::Error)]
enum Refused {
    #[error("motis_segment_v4 already holds {rows} rows")]
    AlreadyMigrated { rows: u64 },
    #[error(
        "motis_segment_v4 holds {copied} rows polled on {polled_date}, against {held} in motis_segment_v3"
    )]
    Copied {
        polled_date: String,
        held: u64,
        copied: u64,
    },
}

fn migrated(row: MotisSegmentRowV3) -> MotisSegmentRowV4 {
    MotisSegmentRowV4 {
        source_id: row.source_id,
        captured_at: row.captured_at,
        as_of: row.captured_at,
        trip_id: row.trip_id,
        route_name: row.route_name,
        train_number: row.train_number,
        agency_id: row.agency_id,
        agency_name: row.agency_name,
        mode: row.mode,
        route_color: row.route_color,
        from_stop_id: row.from_stop_id,
        from_lat: row.from_lat,
        from_lon: row.from_lon,
        to_stop_id: row.to_stop_id,
        to_lat: row.to_lat,
        to_lon: row.to_lon,
        departure: row.departure,
        arrival: row.arrival,
        scheduled_departure: row.scheduled_departure,
        scheduled_arrival: row.scheduled_arrival,
        realtime: row.realtime,
        polyline_id: row.polyline_id,
    }
}

async fn rows_by_date(
    root: &Root,
    dataset: DatasetSpec<layers::Bronze>,
) -> Result<BTreeMap<String, u64>, QueryError> {
    #[derive(Deserialize)]
    struct Counted {
        polled_date: String,
        row_count: u64,
    }

    let query = Query::new(root.clone());
    if !query.register_if_present(dataset, dataset.name).await? {
        return Ok(BTreeMap::new());
    }
    let counted: Vec<Counted> = query
        .rows(&format!(
            "SELECT CAST(polled_date AS VARCHAR) AS polled_date, COUNT(*) AS row_count FROM {} \
             GROUP BY polled_date",
            dataset.name
        ))
        .await?;
    Ok(counted
        .into_iter()
        .map(|counted| (counted.polled_date, counted.row_count))
        .collect())
}

async fn polled_on(root: &Root, polled_date: &str) -> Result<Vec<MotisSegmentRowV3>, QueryError> {
    let query = Query::new(root.clone());
    query.register_by_name(MOTIS_SEGMENT_V3).await?;
    query
        .rows(&format!(
            "SELECT * FROM {} WHERE polled_date = '{polled_date}'",
            MOTIS_SEGMENT_V3.name
        ))
        .await
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "motis_migrate_segment_v4=info".into()),
        )
        .init();

    let root = Args::parse().medallion.root()?;
    let already = rows_by_date(&root, MOTIS_SEGMENT_V4).await?;
    if !already.is_empty() {
        return Err(Refused::AlreadyMigrated {
            rows: already.values().sum(),
        }
        .into());
    }

    let at = Utc::now();
    for (polled_date, held) in rows_by_date(&root, MOTIS_SEGMENT_V3).await? {
        let rows = polled_on(&root, &polled_date).await?;
        let written = write_segments(&root, at, rows.into_iter().map(migrated).collect()).await?;
        let copied = rows_by_date(&root, MOTIS_SEGMENT_V4)
            .await?
            .get(&polled_date)
            .copied()
            .unwrap_or_default();
        if copied != held {
            return Err(Refused::Copied {
                polled_date,
                held,
                copied,
            }
            .into());
        }
        tracing::info!(%polled_date, rows = written, "migrated the segments polled on a date");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use medallion::Row;

    #[test]
    fn a_row_keeps_every_field_and_takes_its_captured_at_as_its_as_of() {
        let old = MotisSegmentRowV3 {
            captured_at: chrono::DateTime::from_timestamp_millis(1_792_282_376_967)
                .expect("an instant"),
            ..MotisSegmentRowV3::example()
        };

        let new = migrated(old.clone());

        assert_eq!(
            new.as_of,
            chrono::DateTime::from_timestamp_millis(1_792_282_376_967).expect("an instant")
        );
        assert_eq!(new.captured_at, old.captured_at);
        assert_eq!(new.source_id, old.source_id);
        assert_eq!(new.trip_id, old.trip_id);
        assert_eq!(new.route_name, old.route_name);
        assert_eq!(new.train_number, old.train_number);
        assert_eq!(new.agency_id, old.agency_id);
        assert_eq!(new.agency_name, old.agency_name);
        assert_eq!(new.mode, old.mode);
        assert_eq!(new.route_color, old.route_color);
        assert_eq!(new.from_stop_id, old.from_stop_id);
        assert_eq!(new.from_lat, old.from_lat);
        assert_eq!(new.from_lon, old.from_lon);
        assert_eq!(new.to_stop_id, old.to_stop_id);
        assert_eq!(new.to_lat, old.to_lat);
        assert_eq!(new.to_lon, old.to_lon);
        assert_eq!(new.departure, old.departure);
        assert_eq!(new.arrival, old.arrival);
        assert_eq!(new.scheduled_departure, old.scheduled_departure);
        assert_eq!(new.scheduled_arrival, old.scheduled_arrival);
        assert_eq!(new.realtime, old.realtime);
        assert_eq!(new.polyline_id, old.polyline_id);
    }
}
