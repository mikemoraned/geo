use chrono::{DateTime, Utc};
use medallion::{Query, Root};
use medallion_model::{MOTIS_SOURCE_V5, MotisSource, MotisSourceId, MotisSourceRowV5};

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
    let stored = recorded(root)
        .await?
        .into_iter()
        .find(|row| source.row(row.source_id, row.registered_at) == *row);
    if let Some(row) = stored {
        return Ok(Registered {
            id: row.source_id,
            registration: Registration::AlreadyRecorded,
        });
    }
    let id = source.v2_id();
    root.rows_of::<MotisSourceRowV5>()
        .append_rows(at, &[source.row(id, at)])
        .await?;
    Ok(Registered {
        id,
        registration: Registration::Written,
    })
}

pub async fn recorded(root: &Root) -> Result<Vec<MotisSourceRowV5>, SourceError> {
    let query = Query::new(root.clone());
    if !query
        .register_if_present(MOTIS_SOURCE_V5, MOTIS_SOURCE_V5.name)
        .await?
    {
        return Ok(Vec::new());
    }
    Ok(query
        .rows(&format!("SELECT * FROM {}", MOTIS_SOURCE_V5.name))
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

    fn predicted() -> MotisSource {
        MotisSource {
            method: CaptureMethod::Predicted,
            ..source(Feed::Local)
        }
    }

    #[tokio::test]
    async fn a_new_source_is_written_under_its_v2_id() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = Root::new(tmp.path());

        let registered = register(&root, &source(Feed::Local), at(0))
            .await
            .expect("register");

        assert_eq!(registered.registration, Registration::Written);
        assert_eq!(registered.id, source(Feed::Local).v2_id());
        let recorded = recorded(&root).await.expect("read back");
        assert_eq!(
            recorded,
            vec![source(Feed::Local).row(source(Feed::Local).v2_id(), at(0))]
        );
    }

    #[tokio::test]
    async fn a_source_stored_under_a_v1_id_keeps_it() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = Root::new(tmp.path());
        root.rows_of::<MotisSourceRowV5>()
            .append_rows(
                at(0),
                &[source(Feed::Local).row(source_id(Feed::Local), at(0))],
            )
            .await
            .expect("store a source under its v1 id");

        let registered = register(&root, &source(Feed::Local), at(1))
            .await
            .expect("register");

        assert_eq!(registered.registration, Registration::AlreadyRecorded);
        assert_eq!(registered.id, source_id(Feed::Local));
        assert_eq!(recorded(&root).await.expect("read back").len(), 1);
    }

    #[tokio::test]
    async fn a_source_already_recorded_is_not_written_again() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = Root::new(tmp.path());
        let first = register(&root, &source(Feed::Local), at(0))
            .await
            .expect("first");

        let second = register(&root, &source(Feed::Local), at(1))
            .await
            .expect("second");

        assert_eq!(second.registration, Registration::AlreadyRecorded);
        assert_eq!(second.id, first.id);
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

    #[tokio::test]
    async fn a_predicted_source_is_written_beside_the_polled_one_it_otherwise_matches() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = Root::new(tmp.path());
        let polled = register(&root, &source(Feed::Local), at(0))
            .await
            .expect("polled");

        let registered = register(&root, &predicted(), at(1))
            .await
            .expect("predicted");

        assert_eq!(registered.registration, Registration::Written);
        assert_eq!(registered.id, predicted().v2_id());
        assert_ne!(registered.id, polled.id);
        assert_eq!(recorded(&root).await.expect("read back").len(), 2);
    }
}
