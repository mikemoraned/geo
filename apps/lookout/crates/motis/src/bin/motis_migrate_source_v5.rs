use chrono::Utc;
use clap::Parser;
use tracing_subscriber::EnvFilter;

use medallion::{MedallionArgs, Query};
use medallion_model::{
    Area, CaptureMethod, MOTIS_SOURCE_V4, MotisSource, MotisSourceRowV4, MotisSourceRowV5,
    NotAV1Source, OvertureRegion,
};
use motis::source::recorded;

#[derive(Parser)]
#[command(about = "Copy bronze motis_source_v4 into motis_source_v5 as polled, keeping each id")]
struct Args {
    #[command(flatten)]
    medallion: MedallionArgs,
}

#[derive(Debug, thiserror::Error)]
enum Refused {
    #[error("source {held} differs from the V1 id its fields give, {computed}")]
    V1Id { held: String, computed: String },
    #[error("source {id}: {source}")]
    NotV1 { id: String, source: NotAV1Source },
    #[error("source {id} has a country without a release, or a release without a country")]
    Area { id: String },
    #[error("source {id} has a region id without a name, or a name without an id")]
    Region { id: String },
    #[error("source {id}: {source}")]
    Country {
        id: String,
        source: medallion::UnknownCountry,
    },
    #[error("source {id}: {source}")]
    BaseUrl { id: String, source: url::ParseError },
    #[error("motis_source_v5 already holds {rows} rows")]
    AlreadyMigrated { rows: usize },
}

fn source_of(row: &MotisSourceRowV4) -> Result<MotisSource, Refused> {
    let id = || row.source_id.to_string();
    let overture_region = match (row.overture_region_id, &row.overture_region_name) {
        (Some(region_id), Some(name)) => Some(OvertureRegion {
            id: region_id,
            name: name.clone(),
        }),
        (None, None) => None,
        _ => return Err(Refused::Region { id: id() }),
    };
    let area = match (&row.country, row.overture_release) {
        (Some(country), Some(overture_release)) => Some(Area {
            country: country
                .parse()
                .map_err(|source| Refused::Country { id: id(), source })?,
            overture_region,
            overture_release,
        }),
        (None, None) => None,
        _ => return Err(Refused::Area { id: id() }),
    };
    Ok(MotisSource {
        base_url: url::Url::parse(&row.base_url.to_string())
            .map_err(|source| Refused::BaseUrl { id: id(), source })?,
        motis_version: row.motis_version.clone(),
        feed: row.feed,
        area,
        label: row.label.clone(),
        method: CaptureMethod::Polled,
    })
}

fn migrated(row: &MotisSourceRowV4) -> Result<MotisSourceRowV5, Refused> {
    let held = row.source_id.to_string();
    let computed = source_of(row)?.v1_id().map_err(|source| Refused::NotV1 {
        id: held.clone(),
        source,
    })?;
    if computed != row.source_id {
        return Err(Refused::V1Id {
            held,
            computed: computed.to_string(),
        });
    }
    Ok(MotisSourceRowV5 {
        source_id: row.source_id,
        base_url: row.base_url.clone(),
        motis_version: row.motis_version.clone(),
        feed: row.feed,
        country: row.country.clone(),
        overture_region_id: row.overture_region_id,
        overture_region_name: row.overture_region_name.clone(),
        overture_release: row.overture_release,
        label: row.label.clone(),
        method: CaptureMethod::Polled,
        registered_at: row.registered_at,
    })
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "motis_migrate_source_v5=info".into()),
        )
        .init();

    let root = Args::parse().medallion.root()?;
    let existing = recorded(&root).await?;
    if !existing.is_empty() {
        return Err(Refused::AlreadyMigrated {
            rows: existing.len(),
        }
        .into());
    }

    let query = Query::new(root.clone());
    query.register_by_name(MOTIS_SOURCE_V4).await?;
    let old: Vec<MotisSourceRowV4> = query
        .rows(&format!("SELECT * FROM {}", MOTIS_SOURCE_V4.name))
        .await?;
    let new = old.iter().map(migrated).collect::<Result<Vec<_>, _>>()?;

    let written = root
        .rows_of::<MotisSourceRowV5>()
        .append_rows(Utc::now(), &new)
        .await?;
    for row in &new {
        tracing::info!(source_id = %row.source_id, label = ?row.label, "migrated a source as polled");
    }
    tracing::info!(rows = written, "wrote motis_source_v5");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn thuringia() -> MotisSourceRowV4 {
        serde_json::from_value(json!({
            "source_id": "70045828-c168-5bb0-ba31-0a273498bf80",
            "base_url": "https://api.transitous.org/",
            "motis_version": "v2.11.3",
            "feed": "transitous",
            "country": "DE",
            "overture_region_id": "e0ff5492-5758-4335-aabd-af1747925cd1",
            "overture_region_name": "Thüringen",
            "overture_release": "2026-09-23.1",
            "label": null,
            "registered_at": 1_791_839_079_520_i64,
        }))
        .unwrap()
    }

    fn gtfs_de() -> MotisSourceRowV4 {
        serde_json::from_value(json!({
            "source_id": "fe022bac-a65e-5a96-8e66-377dd523c2ac",
            "base_url": "http://127.0.0.1:8080/",
            "motis_version": "v2.10.2",
            "feed": "local",
            "country": null,
            "overture_region_id": null,
            "overture_region_name": null,
            "overture_release": null,
            "label": "gtfs.de",
            "registered_at": 1_792_282_376_967_i64,
        }))
        .unwrap()
    }

    #[test]
    fn a_row_keeps_its_id_and_every_field_and_is_marked_polled() {
        for old in [thuringia(), gtfs_de()] {
            let new = migrated(&old).unwrap();

            assert_eq!(new.source_id, old.source_id);
            assert_eq!(new.base_url, old.base_url);
            assert_eq!(new.motis_version, old.motis_version);
            assert_eq!(new.feed, old.feed);
            assert_eq!(new.country, old.country);
            assert_eq!(new.overture_region_id, old.overture_region_id);
            assert_eq!(new.overture_region_name, old.overture_region_name);
            assert_eq!(new.overture_release, old.overture_release);
            assert_eq!(new.label, old.label);
            assert_eq!(new.method, CaptureMethod::Polled);
            assert_eq!(new.registered_at, old.registered_at);
        }
    }

    #[test]
    fn a_row_whose_id_differs_from_its_fields_v1_id_is_refused() {
        let mut row = thuringia();
        row.label = Some("delfi".parse().unwrap());

        let err = migrated(&row).unwrap_err();

        assert!(matches!(err, Refused::V1Id { .. }), "{err}");
    }
}
