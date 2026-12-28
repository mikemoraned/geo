use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;

use chrono::Utc;
use clap::{Parser, Subcommand};
use medallion::{Country, MedallionArgs, Root};
use medallion_model::{ExtractId, ExtractManifestRowV3, NotAnOvertureRelease, OvertureRelease};
use transport::{
    extract::{self, Extraction, Extractor},
    overture::{DEFAULT_RELEASE, Overture, Release, ReleaseChoice},
};

#[derive(Parser)]
#[command(about = "Extract Overture rail, water, and divisions into bronze")]
struct Args {
    #[command(subcommand)]
    command: Option<Command>,
    #[command(flatten)]
    medallion: MedallionArgs,
    /// Read the release from a local mirror of the bucket's `release/` prefix rooted
    /// here when the path is mounted, and from S3 when not. The path holds a directory
    /// per release, named by its id.
    #[arg(long, global = true)]
    mirror_if_mounted: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Command {
    /// Take a recorded extract again, from the release and bbox its manifest row
    /// records, under the id it was taken under. With no id, takes every extract the
    /// manifest records from the chosen releases, skipping the ones already filled in.
    Backfill {
        /// The extract to take again, e.g. `20260727T193628Z`.
        extract_id: Option<ExtractId>,
        /// The releases whose extracts to take again: `all`, `default` for the release
        /// this build pins, or a release such as `2026-07-22.0`.
        #[arg(long, default_value = "default", conflicts_with = "extract_id")]
        releases: Releases,
    },
    /// Take a new extract, under a new id, and record it in the manifest.
    New {
        /// Overture release to extract (see docs.overturemaps.org/release). Without
        /// one, the latest release the mirror or the bucket holds.
        #[arg(long)]
        overture_release: Option<OvertureRelease>,
        /// Country to extract, as an ISO 3166-1 alpha-2 code.
        #[arg(long, default_value = "DE")]
        country: Country,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Releases {
    All,
    DefaultRelease,
    Selected(OvertureRelease),
}

impl Releases {
    fn release(&self) -> Option<OvertureRelease> {
        match self {
            Self::All => None,
            Self::DefaultRelease => Some(DEFAULT_RELEASE),
            Self::Selected(release) => Some(*release),
        }
    }
}

impl FromStr for Releases {
    type Err = NotAnOvertureRelease;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "all" => Ok(Self::All),
            "default" => Ok(Self::DefaultRelease),
            release => release.parse().map(Self::Selected),
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "extract=info,transport=info".into()),
        )
        .init();

    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let root = args.medallion.root()?;
    let mirror = mirror_in_use(args.mirror_if_mounted);
    let at = Utc::now();

    match args.command.unwrap_or(Command::Backfill {
        extract_id: None,
        releases: Releases::DefaultRelease,
    }) {
        Command::Backfill {
            extract_id: None,
            releases,
        } => {
            let backfilled = backfill_recorded(&root, &mirror, &releases, at).await?;
            tracing::info!(
                filled = %named(&backfilled.filled),
                skipped = %named(&backfilled.skipped),
                "backfilled",
            );
        }
        Command::Backfill {
            extract_id: Some(id),
            ..
        } => {
            let recorded = extract::recorded_as(&root, &id).await?;
            report(&backfill(&root, &mirror, recorded, at).await?);
        }
        Command::New {
            overture_release,
            country,
        } => {
            let id = ExtractId::at(at);
            let release = ReleaseChoice::from(overture_release)
                .resolve(mirror)
                .await?;
            tracing::info!(
                %id,
                release = %release.id(),
                source = release.location(),
                %country,
                root = %root.path().display(),
                "extracting",
            );
            let overture = Overture::open(release);
            report(
                &Extractor::new(&overture, &root)
                    .extract(id, country, at)
                    .await?,
            );
        }
    }

    Ok(())
}

fn mirror_in_use(if_mounted: Option<PathBuf>) -> Option<PathBuf> {
    let if_mounted = if_mounted?;
    if if_mounted.is_dir() {
        return Some(if_mounted);
    }
    tracing::info!(mirror = %if_mounted.display(), "no mirror mounted; reading the public bucket");
    None
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Backfilled {
    filled: Vec<ExtractId>,
    skipped: Vec<ExtractId>,
}

async fn backfill_recorded(
    root: &Root,
    mirror: &Option<PathBuf>,
    releases: &Releases,
    at: chrono::DateTime<Utc>,
) -> Result<Backfilled, Box<dyn std::error::Error>> {
    let chosen = releases.release();
    let recorded: Vec<ExtractManifestRowV3> = extract::recorded(root)
        .await?
        .into_iter()
        .filter(|row| chosen.is_none_or(|release| release == row.overture_release))
        .collect();
    if recorded.is_empty() {
        return Err(match chosen {
            None => extract::ExtractError::NoExtract,
            Some(release) => extract::ExtractError::NoExtractFrom { release },
        }
        .into());
    }
    let in_the_order_taken: Vec<ExtractManifestRowV3> = recorded.into_iter().rev().collect();

    let mut skipped = Vec::new();
    let mut missing = Vec::new();
    for row in in_the_order_taken {
        let id = ExtractId::new(row.extract_id.clone())?;
        match extract::is_filled(root, &id)? {
            true => {
                tracing::info!(%id, country = %row.country, "already in the store");
                skipped.push(id);
            }
            false => missing.push(row),
        }
    }

    let mut filled = Vec::new();
    for row in missing {
        let extraction = backfill(root, mirror, row, at).await?;
        report(&extraction);
        filled.push(extraction.id);
    }

    Ok(Backfilled { filled, skipped })
}

fn named(ids: &[ExtractId]) -> String {
    match ids.is_empty() {
        true => "none".to_string(),
        false => ids
            .iter()
            .map(ExtractId::to_string)
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn report(extraction: &Extraction) {
    tracing::info!(
        id = %extraction.id,
        min_lon = extraction.bbox.min().x,
        min_lat = extraction.bbox.min().y,
        max_lon = extraction.bbox.max().x,
        max_lat = extraction.bbox.max().y,
        rows = extraction.rows.iter().map(|(_, rows)| rows).sum::<usize>(),
        "extracted",
    );
}

async fn backfill(
    root: &Root,
    mirror: &Option<PathBuf>,
    recorded: ExtractManifestRowV3,
    at: chrono::DateTime<Utc>,
) -> Result<Extraction, Box<dyn std::error::Error>> {
    let release = Release::at(recorded.overture_release, mirror.clone());
    tracing::info!(
        id = %recorded.extract_id,
        release = %recorded.overture_release,
        source = release.location(),
        country = %recorded.country,
        extracted_at = %recorded.extracted_at,
        root = %root.path().display(),
        "backfilling",
    );
    let overture = Overture::open(release);
    Ok(Extractor::new(&overture, root)
        .backfill(&recorded, at)
        .await?)
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use medallion::Country;

    use super::*;

    fn recorded_row(id: &str, hour: u32, release: &str) -> ExtractManifestRowV3 {
        ExtractManifestRowV3 {
            extract_id: id.to_string(),
            extracted_at: Utc.with_ymd_and_hms(2026, 9, 27, hour, 0, 0).unwrap(),
            overture_release: release.parse().expect("a release"),
            country: Country::Germany.code().to_string(),
            min_lon: 5.8,
            min_lat: 47.2,
            max_lon: 15.1,
            max_lat: 55.1,
        }
    }

    async fn store_filled_with(rows: &[ExtractManifestRowV3]) -> (tempfile::TempDir, Root) {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = Root::new(tmp.path());
        for row in rows {
            root.rows_of::<ExtractManifestRowV3>()
                .append_rows(row.extracted_at, std::slice::from_ref(row))
                .await
                .expect("record the extract");
            let extract = root
                .dataset(medallion_model::OVERTURE_EXTRACT)
                .for_id(&row.extract_id)
                .expect("an extract id")
                .partition("theme", "divisions")
                .expect("the divisions theme");
            std::fs::create_dir_all(extract.dir()).expect("the extract dir");
            std::fs::write(extract.dir().join("already.parquet"), b"rows").expect("rows");
        }
        (tmp, root)
    }

    async fn store_of_two_releases() -> (tempfile::TempDir, Root) {
        store_filled_with(&[
            recorded_row("20260927T090000Z", 9, "2026-07-22.0"),
            recorded_row("20260927T190000Z", 19, "2026-09-23.1"),
        ])
        .await
    }

    async fn skipped_in(root: &Root, releases: Releases) -> Vec<String> {
        let backfilled = backfill_recorded(root, &None, &releases, Utc::now())
            .await
            .expect("a backfill over the recorded extracts");
        assert_eq!(backfilled.filled, vec![]);
        backfilled
            .skipped
            .iter()
            .map(ExtractId::to_string)
            .collect()
    }

    #[tokio::test]
    async fn every_extract_already_filled_in_is_skipped_and_reported() {
        let (_tmp, root) = store_of_two_releases().await;

        assert_eq!(
            skipped_in(&root, Releases::All).await,
            ["20260927T090000Z", "20260927T190000Z"]
        );
    }

    #[tokio::test]
    async fn the_default_release_takes_only_the_extracts_recorded_from_it() {
        let (_tmp, root) = store_of_two_releases().await;

        assert_eq!(
            skipped_in(&root, Releases::DefaultRelease).await,
            ["20260927T190000Z"]
        );
    }

    #[tokio::test]
    async fn a_selected_release_takes_only_the_extracts_recorded_from_it() {
        let (_tmp, root) = store_of_two_releases().await;
        let selected = "2026-07-22.0".parse().expect("a release");

        assert_eq!(
            skipped_in(&root, Releases::Selected(selected)).await,
            ["20260927T090000Z"]
        );
    }

    #[tokio::test]
    async fn a_release_with_no_recorded_extract_is_refused() {
        let (_tmp, root) = store_of_two_releases().await;
        let selected = "2026-06-17.0".parse().expect("a release");

        let error = backfill_recorded(&root, &None, &Releases::Selected(selected), Utc::now())
            .await
            .expect_err("no extract from that release");

        assert_eq!(
            error.to_string(),
            "no extract has been recorded from release 2026-06-17.0, so there is none to take again"
        );
    }

    #[test]
    fn a_run_that_filled_or_skipped_nothing_says_so() {
        assert_eq!(named(&[]), "none");
        assert_eq!(
            named(&[ExtractId::new("20260927T090000Z").unwrap()]),
            "20260927T090000Z"
        );
    }

    #[test]
    fn a_backfill_takes_the_default_release_unless_told_otherwise() {
        let args = Args::parse_from(["extract", "backfill"]);

        let Some(Command::Backfill {
            extract_id: None,
            releases,
        }) = args.command
        else {
            panic!("expected a backfill of the recorded extracts");
        };
        assert_eq!(releases, Releases::DefaultRelease);
    }

    #[test]
    fn releases_are_all_the_default_or_a_named_one() {
        assert_eq!("all".parse(), Ok(Releases::All));
        assert_eq!("default".parse(), Ok(Releases::DefaultRelease));
        assert_eq!(
            "2026-07-22.0".parse(),
            Ok(Releases::Selected(
                "2026-07-22.0".parse().expect("a release")
            ))
        );
        assert!("latest".parse::<Releases>().is_err());
    }

    #[test]
    fn a_named_extract_takes_no_releases() {
        assert!(
            Args::try_parse_from([
                "extract",
                "backfill",
                "20260727T193628Z",
                "--releases",
                "all"
            ])
            .is_err()
        );
    }

    #[test]
    fn an_extract_to_take_again_is_named_by_its_id() {
        let args = Args::parse_from(["extract", "backfill", "20260727T193628Z"]);

        let Some(Command::Backfill {
            extract_id: Some(id),
            ..
        }) = args.command
        else {
            panic!("expected a backfill of a named extract");
        };
        assert_eq!(id.to_string(), "20260727T193628Z");
    }

    #[test]
    fn a_new_extract_defaults_to_the_latest_release_available_and_germany() {
        let args = Args::parse_from(["extract", "new"]);

        let Some(Command::New {
            overture_release,
            country,
        }) = args.command
        else {
            panic!("expected a new extract");
        };
        assert_eq!(
            ReleaseChoice::from(overture_release),
            ReleaseChoice::LatestReleaseAvailable
        );
        assert_eq!(country, Country::Germany);
    }

    #[test]
    fn a_new_extract_takes_a_named_release() {
        let args = Args::parse_from(["extract", "new", "--overture-release", "2026-07-22.0"]);

        let Some(Command::New {
            overture_release, ..
        }) = args.command
        else {
            panic!("expected a new extract");
        };
        assert_eq!(
            ReleaseChoice::from(overture_release),
            ReleaseChoice::NamedRelease("2026-07-22.0".parse().expect("a release"))
        );
    }

    #[test]
    fn a_mounted_mirror_is_read() {
        let mounted = tempfile::tempdir().expect("a temp dir");

        assert_eq!(
            mirror_in_use(Some(mounted.path().into())),
            Some(mounted.path().into())
        );
    }

    #[test]
    fn an_unmounted_mirror_leaves_the_bucket() {
        assert_eq!(mirror_in_use(Some(PathBuf::from("/no/such/mirror"))), None);
    }

    #[test]
    fn with_no_mirror_the_bucket_is_read() {
        assert_eq!(mirror_in_use(None), None);
    }
}
