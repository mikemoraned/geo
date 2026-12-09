use chrono::{DateTime, Utc};
use medallion::{Query, Root};
use medallion_model::{MOTIS_SOURCE_V4, MotisSource, MotisSourceId, MotisSourceRowV4};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Registration {
    Written,
    AlreadyRecorded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Registered {
    pub id: MotisSourceId,
    pub registration: Registration,
}

#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    #[error("reading the recorded sources: {0}")]
    Query(#[from] medallion::QueryError),
    #[error("recording the source: {0}")]
    Write(#[from] medallion::AppendError),
}

pub async fn register(
    root: &Root,
    source: &MotisSource,
    at: DateTime<Utc>,
) -> Result<Registered, SourceError> {
    let id = source.v1_id().unwrap_or_else(|_| source.v2_id());
    let registration = if recorded(root).await?.iter().any(|row| row.source_id == id) {
        Registration::AlreadyRecorded
    } else {
        root.rows_of::<MotisSourceRowV4>()
            .append_rows(at, &[source.row(id, at)])
            .await?;
        Registration::Written
    };
    Ok(Registered { id, registration })
}

pub async fn recorded(root: &Root) -> Result<Vec<MotisSourceRowV4>, SourceError> {
    let query = Query::new(root.clone());
    if !query
        .register_if_present(MOTIS_SOURCE_V4, MOTIS_SOURCE_V4.name)
        .await?
    {
        return Ok(Vec::new());
    }
    Ok(query
        .rows(&format!("SELECT * FROM {}", MOTIS_SOURCE_V4.name))
        .await?)
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use medallion_model::{CaptureMethod, Feed};

    use super::*;
    use crate::testing::{source, source_id};

    fn at(minute: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 10, 7, 9, minute, 0).unwrap()
    }

    #[tokio::test]
    async fn a_new_source_is_written() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = Root::new(tmp.path());

        let registered = register(&root, &source(Feed::Local), at(0))
            .await
            .expect("register");

        assert_eq!(registered.registration, Registration::Written);
        let recorded = recorded(&root).await.expect("read back");
        assert_eq!(
            recorded,
            vec![source(Feed::Local).row(source_id(Feed::Local), at(0))]
        );
    }

    #[tokio::test]
    async fn a_polled_source_registers_under_its_v1_id() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = Root::new(tmp.path());

        let registered = register(&root, &source(Feed::Local), at(0))
            .await
            .expect("register");

        assert_eq!(registered.id, source_id(Feed::Local));
    }

    #[tokio::test]
    async fn a_predicted_source_registers_under_its_v2_id() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = Root::new(tmp.path());
        let predicted = MotisSource {
            method: CaptureMethod::Predicted,
            ..source(Feed::Local)
        };

        let registered = register(&root, &predicted, at(0)).await.expect("register");

        assert_eq!(registered.id, predicted.v2_id());
        assert_eq!(
            recorded(&root).await.expect("read back")[0].source_id,
            predicted.v2_id()
        );
    }

    #[tokio::test]
    async fn a_source_already_recorded_is_not_written_again() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = Root::new(tmp.path());
        register(&root, &source(Feed::Local), at(0))
            .await
            .expect("first");

        let registered = register(&root, &source(Feed::Local), at(1))
            .await
            .expect("second");

        assert_eq!(registered.registration, Registration::AlreadyRecorded);
        assert_eq!(recorded(&root).await.expect("read back").len(), 1);
    }

    #[tokio::test]
    async fn a_different_source_is_written_beside_the_first() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = Root::new(tmp.path());
        register(&root, &source(Feed::Local), at(0))
            .await
            .expect("first");

        let registered = register(&root, &source(Feed::Transitous), at(1))
            .await
            .expect("second");

        assert_eq!(registered.registration, Registration::Written);
        assert_eq!(recorded(&root).await.expect("read back").len(), 2);
    }
}
