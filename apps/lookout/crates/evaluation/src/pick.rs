use std::num::NonZeroUsize;
use std::str::FromStr;

use datafusion::prelude::{Expr, col, concat, lit, sha256};
use domain::Percentage;
use medallion::{Country, Query, QueryError, Read, Root};
use medallion_model::{CaptureMethod, TrainSessionRowV4};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Seed(pub u64);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pick {
    pub country: Country,
    pub realtime_at_least: Percentage,
    pub source_method: CaptureMethod,
    pub sessions: NonZeroUsize,
    pub seed: Seed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sessions {
    Count(NonZeroUsize),
    All,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{text}` is neither `all` nor a count of sessions above zero")]
pub struct NotSessions {
    text: String,
}

impl Sessions {
    pub fn new(text: &str) -> Result<Self, NotSessions> {
        if text == "all" {
            return Ok(Self::All);
        }
        text.parse().map(Self::Count).map_err(|_| NotSessions {
            text: text.to_string(),
        })
    }
}

impl FromStr for Sessions {
    type Err = NotSessions;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PickError {
    #[error("reading the train sessions: {0}")]
    Query(#[from] QueryError),
    #[error("no session passes the filter")]
    NoneEligible,
    #[error("{wanted} sessions were wanted, and only {eligible} pass the filter")]
    TooFew {
        wanted: NonZeroUsize,
        eligible: usize,
    },
}

pub async fn resolve(
    root: &Root,
    country: Country,
    realtime_at_least: Percentage,
    source_method: CaptureMethod,
    sessions: Sessions,
) -> Result<NonZeroUsize, PickError> {
    match sessions {
        Sessions::Count(count) => Ok(count),
        Sessions::All => NonZeroUsize::new(
            eligible(root, country, realtime_at_least, source_method)
                .await?
                .count()
                .await?,
        )
        .ok_or(PickError::NoneEligible),
    }
}

async fn eligible(
    root: &Root,
    country: Country,
    realtime_at_least: Percentage,
    source_method: CaptureMethod,
) -> Result<Read<TrainSessionRowV4>, PickError> {
    Ok(Query::new(root.clone())
        .read_of_country::<TrainSessionRowV4>(country)
        .await?
        .filter(
            col("realtime_percentage")
                .gt_eq(lit(f64::from(realtime_at_least)))
                .and(col("source_method").eq(lit(source_method.as_ref()))),
        )?)
}

pub async fn pick(root: &Root, asked: &Pick) -> Result<Vec<TrainSessionRowV4>, PickError> {
    let wanted = asked.sessions.get();
    let picked = eligible(
        root,
        asked.country,
        asked.realtime_at_least,
        asked.source_method,
    )
    .await?
    .sort(vec![
        pick_order(asked.seed).sort(true, false),
        col("session_id").sort(true, false),
    ])?
    .limit(wanted)?
    .sort(vec![col("session_id").sort(true, false)])?
    .rows()
    .await?;
    if picked.len() < wanted {
        return Err(PickError::TooFew {
            wanted: asked.sessions,
            eligible: picked.len(),
        });
    }
    Ok(picked)
}

fn pick_order(seed: Seed) -> Expr {
    sha256(concat(vec![lit(format!("{}:", seed.0)), col("session_id")]))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use chrono::{DateTime, TimeDelta, Utc};
    use domain::SessionId;
    use geo_types::LineString;
    use medallion::{GeographyRow, Row, write_geography_rows};

    use super::*;
    use domain::places::DRESDEN_HBF;

    fn started(day: i64) -> DateTime<Utc> {
        DateTime::from_timestamp_millis(1_785_098_609_000).expect("an instant")
            + TimeDelta::days(day)
    }

    fn session(n: usize, realtime: f64, day: i64) -> TrainSessionRowV4 {
        TrainSessionRowV4 {
            session_id: SessionId::new(format!("session-{n:05}")).expect("a session id"),
            source_method: CaptureMethod::Polled,
            started_at: started(day),
            ended_at: started(day),
            realtime_percentage: Percentage::new(realtime).expect("a percentage"),
            ..TrainSessionRowV4::example()
        }
    }

    fn predicted(n: usize) -> TrainSessionRowV4 {
        TrainSessionRowV4 {
            source_method: CaptureMethod::Predicted,
            ..session(n, 0.0, 0)
        }
    }

    fn sessions(count: usize) -> Vec<TrainSessionRowV4> {
        Vec::from_fn(count, |n| session(n, 100.0, 0))
    }

    async fn stored(dir: &Path, sessions: Vec<TrainSessionRowV4>) -> Root {
        let root = Root::new(dir);
        let rows: Vec<GeographyRow<TrainSessionRowV4, LineString<f64>>> = sessions
            .into_iter()
            .map(|row| GeographyRow {
                row,
                geography: LineString::from(vec![
                    DRESDEN_HBF.x_y(),
                    (DRESDEN_HBF.x() + 0.01, DRESDEN_HBF.y() + 0.01),
                ]),
                country: Country::Germany,
            })
            .collect();
        write_geography_rows(&root, &rows)
            .await
            .expect("write the sessions");
        root
    }

    fn pick_of(sessions: usize, seed: u64) -> Pick {
        Pick {
            country: Country::Germany,
            realtime_at_least: Percentage::new(90.0).expect("a percentage"),
            source_method: CaptureMethod::Polled,
            sessions: NonZeroUsize::new(sessions).expect("not zero"),
            seed: Seed(seed),
        }
    }

    fn ids(sessions: &[TrainSessionRowV4]) -> Vec<String> {
        sessions
            .iter()
            .map(|session| String::from(session.session_id.clone()))
            .collect()
    }

    #[tokio::test]
    async fn it_picks_as_many_distinct_sessions_as_asked_in_order_of_id() {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let root = stored(tmp.path(), sessions(100)).await;

        let picked = pick(&root, &pick_of(10, 1)).await.expect("enough sessions");

        assert_eq!(picked.len(), 10);
        assert!(
            ids(&picked).is_sorted_by(|one, next| one < next),
            "{:?}",
            ids(&picked)
        );
    }

    #[tokio::test]
    async fn it_picks_only_sessions_at_or_above_the_realtime_percentage() {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let candidates = Vec::from_fn(100, |n| session(n, if n % 2 == 0 { 90.0 } else { 89.9 }, 0));
        let root = stored(tmp.path(), candidates).await;

        let picked = pick(&root, &pick_of(50, 1)).await.expect("enough sessions");

        assert_eq!(picked.len(), 50);
        assert!(
            picked
                .iter()
                .all(|session| f64::from(session.realtime_percentage) >= 90.0)
        );
    }

    #[tokio::test]
    async fn a_pick_of_predicted_sessions_leaves_the_polled_out() {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let candidates = (0..20)
            .map(|n| {
                if n % 2 == 0 {
                    predicted(n)
                } else {
                    session(n, 0.0, 0)
                }
            })
            .collect();
        let root = stored(tmp.path(), candidates).await;
        let asked = Pick {
            realtime_at_least: Percentage::new(0.0).expect("a percentage"),
            source_method: CaptureMethod::Predicted,
            ..pick_of(10, 1)
        };

        let picked = pick(&root, &asked).await.expect("enough sessions");

        assert_eq!(
            ids(&picked),
            [
                "session-00000",
                "session-00002",
                "session-00004",
                "session-00006",
                "session-00008",
                "session-00010",
                "session-00012",
                "session-00014",
                "session-00016",
                "session-00018",
            ]
        );
    }

    #[tokio::test]
    async fn all_resolves_to_every_session_of_the_source_method() {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let candidates = (0..10)
            .map(|n| {
                if n < 3 {
                    predicted(n)
                } else {
                    session(n, 0.0, 0)
                }
            })
            .collect();
        let root = stored(tmp.path(), candidates).await;

        let resolved = resolve(
            &root,
            Country::Germany,
            Percentage::new(0.0).expect("a percentage"),
            CaptureMethod::Predicted,
            Sessions::All,
        )
        .await
        .expect("eligible sessions");

        assert_eq!(resolved.get(), 3);
    }

    #[tokio::test]
    async fn it_refuses_a_pick_larger_than_the_sessions_that_pass_the_filter() {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let candidates = Vec::from_fn(10, |n| session(n, if n < 3 { 100.0 } else { 0.0 }, 0));
        let root = stored(tmp.path(), candidates).await;

        let refused = pick(&root, &pick_of(4, 1)).await;

        assert!(
            matches!(
                refused,
                Err(PickError::TooFew { wanted, eligible: 3 }) if wanted.get() == 4
            ),
            "{refused:?}"
        );
    }

    #[test]
    fn sessions_read_as_all_or_as_a_count() {
        assert_eq!(Sessions::new("all"), Ok(Sessions::All));
        assert_eq!(
            Sessions::new("25"),
            Ok(Sessions::Count(NonZeroUsize::new(25).expect("not zero")))
        );
    }

    #[test]
    fn sessions_that_are_neither_all_nor_a_count_above_zero_are_refused() {
        for text in ["0", "-3", "some", "ALL", ""] {
            assert!(Sessions::new(text).is_err(), "{text}");
        }
    }

    #[tokio::test]
    async fn all_resolves_to_every_session_the_filter_keeps() {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let candidates = (0..10)
            .map(|n| session(n, if n < 3 { 100.0 } else { 0.0 }, 0))
            .collect();
        let root = stored(tmp.path(), candidates).await;

        let resolved = resolve(
            &root,
            Country::Germany,
            Percentage::new(90.0).expect("a percentage"),
            CaptureMethod::Polled,
            Sessions::All,
        )
        .await
        .expect("eligible sessions");

        assert_eq!(resolved.get(), 3);
    }

    #[tokio::test]
    async fn all_is_refused_when_no_session_passes_the_filter() {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let root = stored(tmp.path(), vec![session(0, 0.0, 0)]).await;

        let refused = resolve(
            &root,
            Country::Germany,
            Percentage::new(90.0).expect("a percentage"),
            CaptureMethod::Polled,
            Sessions::All,
        )
        .await;

        assert!(
            matches!(refused, Err(PickError::NoneEligible)),
            "{refused:?}"
        );
    }

    #[tokio::test]
    async fn a_count_resolves_to_itself() {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let root = stored(tmp.path(), sessions(10)).await;
        let count = NonZeroUsize::new(4).expect("not zero");

        let resolved = resolve(
            &root,
            Country::Germany,
            Percentage::new(90.0).expect("a percentage"),
            CaptureMethod::Polled,
            Sessions::Count(count),
        )
        .await
        .expect("a count");

        assert_eq!(resolved, count);
    }

    #[tokio::test]
    async fn another_seed_picks_other_sessions() {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let root = stored(tmp.path(), sessions(1_000)).await;

        let one = pick(&root, &pick_of(10, 1)).await.expect("enough sessions");
        let other = pick(&root, &pick_of(10, 2)).await.expect("enough sessions");

        assert_ne!(ids(&one), ids(&other));
    }

    #[tokio::test]
    async fn a_seed_picks_the_same_sessions_on_every_platform_and_every_run() {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let root = stored(tmp.path(), sessions(1_000)).await;

        let picked = pick(&root, &pick_of(3, 42)).await.expect("enough sessions");

        assert_eq!(
            ids(&picked),
            ["session-00326", "session-00706", "session-00784"]
        );
    }

    #[tokio::test]
    async fn the_days_the_sessions_started_on_leave_the_draw_unchanged() {
        let on_one_day = tempfile::tempdir().expect("a temporary directory");
        let over_a_week = tempfile::tempdir().expect("a temporary directory");
        let one_day = stored(on_one_day.path(), sessions(200)).await;
        let week = stored(
            over_a_week.path(),
            Vec::from_fn(200, |n| session(n, 100.0, (n % 7) as i64)),
        )
        .await;

        let from_one_day = pick(&one_day, &pick_of(20, 7))
            .await
            .expect("enough sessions");
        let from_a_week = pick(&week, &pick_of(20, 7)).await.expect("enough sessions");

        assert_eq!(ids(&from_one_day), ids(&from_a_week));
    }

    #[tokio::test]
    async fn a_country_holding_no_train_sessions_is_refused() {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let root = stored(tmp.path(), sessions(10)).await;

        let refused = pick(
            &root,
            &Pick {
                country: Country::UnitedKingdom,
                ..pick_of(1, 1)
            },
        )
        .await;

        assert!(
            matches!(
                refused,
                Err(PickError::Query(QueryError::NoSuchDataset { .. }))
            ),
            "{refused:?}"
        );
    }
}
