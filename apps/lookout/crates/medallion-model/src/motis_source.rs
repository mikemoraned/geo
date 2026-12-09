use std::fmt::{self, Display};
use std::str::FromStr;

use chrono::{DateTime, Utc};
use hashfn::hashfn;
use medallion::{Country, DatasetSpec, Row, layers};
use nutype::nutype;
use semver::Version;
use serde::{Deserialize, Serialize, Serializer};
use strum::{AsRefStr, EnumIter, EnumString, IntoEnumIterator};
use url::Url;
use uuid::Uuid;

use crate::gers::GersId;
use crate::overture::OvertureRegion;
use crate::overture_release::OvertureRelease;

fn motis_source_namespace() -> Uuid {
    Uuid::new_v5(&Uuid::nil(), b"MOTIS_SOURCE_NAMESPACE")
}

fn motis_source_v2_namespace() -> Uuid {
    Uuid::new_v5(&Uuid::nil(), b"MOTIS_SOURCE_V2_NAMESPACE")
}

pub const MOTIS_SOURCE_V4: DatasetSpec<layers::Bronze> =
    DatasetSpec::unpartitioned("motis_source_v4");

pub const MOTIS_SOURCE_V5: DatasetSpec<layers::Bronze> =
    DatasetSpec::unpartitioned("motis_source_v5");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "String")]
pub enum MotisSourceId {
    V1(Uuid),
    V2(Uuid),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{id}` is not a Motis source id: {source}")]
pub struct NotAMotisSourceId {
    id: String,
    #[source]
    source: uuid::Error,
}

impl MotisSourceId {
    #[hashfn]
    pub fn new(id: impl Into<String>) -> Result<Self, NotAMotisSourceId> {
        let id = id.into();
        let parsed = match id.strip_prefix("v2:") {
            Some(uuid) => Uuid::parse_str(uuid).map(Self::V2),
            None => Uuid::parse_str(&id).map(Self::V1),
        };
        parsed.map_err(|source| NotAMotisSourceId { id, source })
    }
}

impl TryFrom<String> for MotisSourceId {
    type Error = NotAMotisSourceId;

    fn try_from(id: String) -> Result<Self, Self::Error> {
        Self::new(id)
    }
}

impl Serialize for MotisSourceId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_newtype_struct("MotisSourceId", &self.to_string())
    }
}

impl Display for MotisSourceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::V1(uuid) => uuid.fmt(f),
            Self::V2(uuid) => write!(f, "v2:{uuid}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct MotisVersion(Version);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{text}` is not a Motis version, such as v2.11.3")]
pub struct NotAMotisVersion {
    text: String,
}

impl MotisVersion {
    #[hashfn]
    pub fn new(text: impl Into<String>) -> Result<Self, NotAMotisVersion> {
        let text = text.into();
        text.strip_prefix('v')
            .and_then(|number| Version::parse(number).ok())
            .map(Self)
            .ok_or(NotAMotisVersion { text })
    }
}

impl FromStr for MotisVersion {
    type Err = NotAMotisVersion;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

impl TryFrom<String> for MotisVersion {
    type Error = NotAMotisVersion;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

impl From<MotisVersion> for String {
    fn from(version: MotisVersion) -> Self {
        version.to_string()
    }
}

impl Serialize for MotisVersion {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_newtype_struct("MotisVersion", &self.to_string())
    }
}

impl Display for MotisVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "v{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct MotisBaseUrl(Url);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{text}` is not a URL: {source}")]
pub struct NotAMotisBaseUrl {
    text: String,
    #[source]
    source: url::ParseError,
}

impl MotisBaseUrl {
    #[hashfn]
    pub fn new(text: impl Into<String>) -> Result<Self, NotAMotisBaseUrl> {
        let text = text.into();
        Url::parse(&text)
            .map(Self)
            .map_err(|source| NotAMotisBaseUrl { text, source })
    }
}

impl FromStr for MotisBaseUrl {
    type Err = NotAMotisBaseUrl;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

impl TryFrom<String> for MotisBaseUrl {
    type Error = NotAMotisBaseUrl;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

impl From<Url> for MotisBaseUrl {
    fn from(url: Url) -> Self {
        Self(url)
    }
}

impl Serialize for MotisBaseUrl {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_newtype_struct("MotisBaseUrl", self.0.as_str())
    }
}

impl Display for MotisBaseUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[nutype(
    validate(with = label_is_well_formed, error = NotALabel),
    derive(
        Debug, Clone, PartialEq, Eq, Hash, Display, FromStr, TryFrom, Into, AsRef, Serialize,
        Deserialize
    )
)]
pub struct Label(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "`{text}` is not a label: use lowercase letters and digits, with a single `-` or `.` between \
    words, such as delfi-2026-10-12 or gtfs.de"
)]
pub struct NotALabel {
    text: String,
}

#[hashfn]
pub fn label_is_well_formed(text: &str) -> Result<(), NotALabel> {
    let words_ok = text.split(['-', '.']).all(|word| {
        !word.is_empty()
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    });
    if words_ok {
        Ok(())
    } else {
        Err(NotALabel {
            text: text.to_string(),
        })
    }
}

impl Label {
    pub fn new(text: impl Into<String>) -> Result<Self, NotALabel> {
        Self::try_new(text)
    }

    pub fn as_str(&self) -> &str {
        self.as_ref()
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, EnumIter, EnumString, AsRefStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(
    serialize_all = "snake_case",
    parse_err_ty = UnknownFeed,
    parse_err_fn = UnknownFeed::new
)]
pub enum Feed {
    Transitous,
    Local,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown feed `{text}`; known: {known}", known = UnknownFeed::known())]
pub struct UnknownFeed {
    text: String,
}

impl UnknownFeed {
    fn new(text: &str) -> Self {
        UnknownFeed {
            text: text.to_string(),
        }
    }

    fn known() -> String {
        Feed::iter()
            .map(|feed| feed.as_ref().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, AsRefStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum CaptureMethod {
    Polled,
    Predicted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a {} source has no V1 id, since a V1 id names a polled source alone", .method.as_ref())]
pub struct NotAV1Source {
    method: CaptureMethod,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Area {
    pub country: Country,
    pub overture_region: Option<OvertureRegion>,
    pub overture_release: OvertureRelease,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotisSource {
    pub base_url: Url,
    pub motis_version: MotisVersion,
    pub feed: Feed,
    pub area: Option<Area>,
    pub label: Option<Label>,
    pub method: CaptureMethod,
}

#[derive(Serialize)]
struct V2Fields<'a> {
    base_url: &'a str,
    motis_version: String,
    feed: &'a str,
    area: Option<V2Area>,
    label: Option<&'a str>,
    method: &'a str,
}

#[derive(Serialize)]
struct V2Area {
    country: &'static str,
    overture_region_id: Option<String>,
    overture_release: String,
}

impl MotisSource {
    pub fn v2_id(&self) -> MotisSourceId {
        let fields = V2Fields {
            base_url: self.base_url.as_str(),
            motis_version: self.motis_version.to_string(),
            feed: self.feed.as_ref(),
            area: self.area.as_ref().map(|area| V2Area {
                country: area.country.code(),
                overture_region_id: area
                    .overture_region
                    .as_ref()
                    .map(|region| region.id.to_string()),
                overture_release: area.overture_release.to_string(),
            }),
            label: self.label.as_ref().map(Label::as_str),
            method: self.method.as_ref(),
        };
        #[expect(
            clippy::unwrap_used,
            reason = "serde_json fails only on a map whose keys are not text, and the fields hold no map"
        )]
        let named = serde_json::to_vec(&fields).unwrap();
        MotisSourceId::V2(Uuid::new_v5(&motis_source_v2_namespace(), &named))
    }

    pub fn v1_id(&self) -> Result<MotisSourceId, NotAV1Source> {
        match self.method {
            CaptureMethod::Polled => Ok(self.v1_hash()),
            method @ CaptureMethod::Predicted => Err(NotAV1Source { method }),
        }
    }

    fn v1_hash(&self) -> MotisSourceId {
        let country = self.area.as_ref().map_or("", |area| area.country.code());
        let region = self
            .area
            .as_ref()
            .and_then(|area| area.overture_region.as_ref())
            .map(|region| region.id.to_string())
            .unwrap_or_default();
        let version = self.motis_version.to_string();
        let release = self
            .area
            .as_ref()
            .map(|area| area.overture_release.to_string());
        let name = [
            self.base_url.as_str(),
            version.as_str(),
            self.feed.as_ref(),
            country,
            region.as_str(),
        ]
        .into_iter()
        .chain(release.as_deref())
        .chain(self.label.as_ref().map(Label::as_str))
        .collect::<Vec<_>>()
        .join("\n");
        MotisSourceId::V1(Uuid::new_v5(&motis_source_namespace(), name.as_bytes()))
    }

    pub fn row(&self, source_id: MotisSourceId, registered_at: DateTime<Utc>) -> MotisSourceRowV5 {
        let region = self
            .area
            .as_ref()
            .and_then(|area| area.overture_region.as_ref());
        MotisSourceRowV5 {
            source_id,
            base_url: MotisBaseUrl::from(self.base_url.clone()),
            motis_version: self.motis_version.clone(),
            feed: self.feed,
            country: self
                .area
                .as_ref()
                .map(|area| area.country.code().to_string()),
            overture_region_id: region.map(|region| region.id),
            overture_region_name: region.map(|region| region.name.clone()),
            overture_release: self.area.as_ref().map(|area| area.overture_release),
            label: self.label.clone(),
            method: self.method,
            registered_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotisSourceRowV5 {
    pub source_id: MotisSourceId,
    pub base_url: MotisBaseUrl,
    pub motis_version: MotisVersion,
    pub feed: Feed,
    /// The ISO 3166-1 alpha-2 code of the area's country, as text rather than a [`Country`].
    ///
    /// A source naming a country the store has no zone for still reads. See
    /// [docs/motis.md](../../../docs/motis.md#a-capture-names-the-server-that-answered-it).
    pub country: Option<String>,
    pub overture_region_id: Option<GersId>,
    pub overture_region_name: Option<String>,
    pub overture_release: Option<OvertureRelease>,
    pub label: Option<Label>,
    pub method: CaptureMethod,
    #[serde(with = "chrono::serde::ts_milliseconds")]
    pub registered_at: DateTime<Utc>,
}

impl Row for MotisSourceRowV5 {
    type Layer = layers::Bronze;
    const DATASET: DatasetSpec<Self::Layer> = MOTIS_SOURCE_V5;
    const INSTANTS: &'static [&'static str] = &["registered_at"];

    #[expect(
        clippy::unwrap_used,
        reason = "each value here is a constant that its type accepts"
    )]
    fn example() -> Self {
        Self {
            source_id: MotisSourceId::V1(Uuid::nil()),
            base_url: MotisBaseUrl::new("https://api.transitous.org/").unwrap(),
            motis_version: MotisVersion(Version::new(2, 11, 3)),
            feed: Feed::Transitous,
            country: Some("DE".to_string()),
            overture_region_id: Some(GersId::from(Uuid::nil())),
            overture_region_name: Some("Thüringen".to_string()),
            overture_release: Some(OvertureRelease::new("2026-09-23.1").unwrap()),
            label: Some(Label::new("example").unwrap()),
            method: CaptureMethod::Polled,
            registered_at: DateTime::UNIX_EPOCH,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotisSourceRowV4 {
    pub source_id: MotisSourceId,
    pub base_url: MotisBaseUrl,
    pub motis_version: MotisVersion,
    pub feed: Feed,
    /// The ISO 3166-1 alpha-2 code of the area's country, as text rather than a [`Country`].
    ///
    /// A source naming a country the store has no zone for still reads. See
    /// [docs/motis.md](../../../docs/motis.md#a-capture-names-the-server-that-answered-it).
    pub country: Option<String>,
    pub overture_region_id: Option<GersId>,
    pub overture_region_name: Option<String>,
    pub overture_release: Option<OvertureRelease>,
    pub label: Option<Label>,
    #[serde(with = "chrono::serde::ts_milliseconds")]
    pub registered_at: DateTime<Utc>,
}

impl Row for MotisSourceRowV4 {
    type Layer = layers::Bronze;
    const DATASET: DatasetSpec<Self::Layer> = MOTIS_SOURCE_V4;
    const INSTANTS: &'static [&'static str] = &["registered_at"];

    #[expect(
        clippy::unwrap_used,
        reason = "each value here is a constant that its type accepts"
    )]
    fn example() -> Self {
        Self {
            source_id: MotisSourceId::V1(Uuid::nil()),
            base_url: MotisBaseUrl::new("https://api.transitous.org/").unwrap(),
            motis_version: MotisVersion(Version::new(2, 11, 3)),
            feed: Feed::Transitous,
            country: Some("DE".to_string()),
            overture_region_id: Some(GersId::from(Uuid::nil())),
            overture_region_name: Some("Thüringen".to_string()),
            overture_release: Some(OvertureRelease::new("2026-09-23.1").unwrap()),
            label: Some(Label::new("example").unwrap()),
            registered_at: DateTime::UNIX_EPOCH,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow::datatypes::{DataType, Field, TimeUnit};

    use super::*;
    use crate::gers::GersId;
    use crate::testing::column;

    const REGION_ID: &str = "0fbd2c80-46c8-4e2b-9ab6-36d2a5c4b0a1";

    fn version(text: &str) -> MotisVersion {
        text.parse().expect("a Motis version")
    }

    fn transitous() -> MotisSource {
        MotisSource {
            base_url: Url::parse("https://api.transitous.org").expect("a URL"),
            motis_version: version("v2.11.3"),
            feed: Feed::Transitous,
            area: Some(Area {
                country: Country::Germany,
                overture_region: Some(OvertureRegion {
                    id: GersId::new(REGION_ID).expect("a GERS id"),
                    name: "Thüringen".to_string(),
                }),
                overture_release: release("2026-09-23.1"),
            }),
            label: None,
            method: CaptureMethod::Polled,
        }
    }

    fn v1(source: &MotisSource) -> MotisSourceId {
        source.v1_id().expect("a polled source has a v1 id")
    }

    fn label(text: &str) -> Label {
        text.parse().expect("a label")
    }

    fn release(text: &str) -> OvertureRelease {
        text.parse().expect("an Overture release")
    }

    fn instant() -> DateTime<Utc> {
        DateTime::from_timestamp_millis(1_791_270_000_000).expect("an instant")
    }

    #[test]
    fn a_version_is_written_back_as_motis_reports_it() {
        assert_eq!(version("v2.11.3").to_string(), "v2.11.3");
    }

    #[test]
    fn a_version_without_its_v_or_a_part_is_refused() {
        for text in ["2.11.3", "v2.11", "v", "", "vx.y.z", "release-2.11.3"] {
            assert!(MotisVersion::new(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_version_is_checked_when_it_is_read_back() {
        assert!(serde_json::from_str::<MotisVersion>(r#""v2.11.3""#).is_ok());
        assert!(serde_json::from_str::<MotisVersion>(r#""2.11.3""#).is_err());
    }

    #[test]
    fn what_is_refused_is_reported_with_the_text_offered() {
        let err = MotisVersion::new("2.11.3").expect_err("no Motis version");

        assert!(err.to_string().contains("2.11.3"), "{err}");
    }

    #[test]
    fn a_label_of_lowercase_words_and_digits_joined_by_single_dashes_is_accepted() {
        for text in [
            "delfi",
            "foo-blah-blah",
            "delfi-2026-10-12",
            "gtfs-de",
            "v2",
        ] {
            assert_eq!(Label::new(text).map(String::from), Ok(text.to_string()));
        }
    }

    #[test]
    fn a_label_with_capitals_spaces_or_stray_separators_is_refused() {
        for text in [
            "",
            "Foo-blah-blah",
            "foo-blah--blah",
            "Foo Blah Blah",
            "foo blah",
            "-foo",
            "foo-",
            "-",
            "foo_blah",
            "foo..blah",
            "foo.-blah",
            ".foo",
            "foo.",
            ".",
            "straße",
        ] {
            assert!(Label::new(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_label_is_checked_when_it_is_read_back() {
        assert!(serde_json::from_str::<Label>(r#""delfi-2026""#).is_ok());
        assert!(serde_json::from_str::<Label>(r#""Delfi 2026""#).is_err());
    }

    #[test]
    fn a_feed_parses_from_the_name_it_is_written_as() {
        for feed in Feed::iter() {
            assert_eq!(feed.as_ref().parse(), Ok(feed));
            assert_eq!(
                serde_json::to_string(&feed).expect("a feed serialises"),
                format!("\"{}\"", feed.as_ref())
            );
        }
    }

    #[test]
    fn an_unknown_feed_is_refused_with_the_known_ones() {
        let err = "delfi".parse::<Feed>().expect_err("no such feed");

        assert!(err.to_string().contains("delfi"), "{err}");
        for feed in Feed::iter() {
            assert!(err.to_string().contains(feed.as_ref()), "{err}");
        }
    }

    #[test]
    fn a_source_has_the_same_ids_however_often_it_is_named() {
        assert_eq!(v1(&transitous()), v1(&transitous()));
        assert_eq!(transitous().v2_id(), transitous().v2_id());
    }

    #[test]
    fn a_predicted_source_is_refused_a_v1_id() {
        let predicted = MotisSource {
            method: CaptureMethod::Predicted,
            ..transitous()
        };

        let refused = predicted
            .v1_id()
            .expect_err("a predicted source has no v1 id");

        assert_eq!(
            refused,
            NotAV1Source {
                method: CaptureMethod::Predicted
            }
        );
        assert_eq!(
            refused.to_string(),
            "a predicted source has no V1 id, since a V1 id names a polled source alone"
        );
    }

    #[test]
    fn a_v2_id_hashes_the_sources_fields_by_name() {
        assert_eq!(
            transitous().v2_id(),
            MotisSourceId::new("v2:9a022ea4-03bc-54c6-9290-2f3dde13ec0d").expect("a source id")
        );
    }

    #[test]
    fn each_field_of_a_source_changes_its_v2_id() {
        let source = transitous();
        let changed = [
            MotisSource {
                base_url: Url::parse("http://127.0.0.1:8080").expect("a URL"),
                ..source.clone()
            },
            MotisSource {
                motis_version: version("v2.12.0"),
                ..source.clone()
            },
            MotisSource {
                feed: Feed::Local,
                ..source.clone()
            },
            MotisSource {
                area: None,
                ..source.clone()
            },
            MotisSource {
                area: Some(Area {
                    overture_region: None,
                    ..source.area.clone().expect("an area")
                }),
                ..source.clone()
            },
            MotisSource {
                area: Some(Area {
                    overture_release: release("2026-07-22.0"),
                    ..source.area.clone().expect("an area")
                }),
                ..source.clone()
            },
            MotisSource {
                label: Some(label("delfi")),
                ..source.clone()
            },
            MotisSource {
                method: CaptureMethod::Predicted,
                ..source.clone()
            },
        ];

        for other in changed {
            assert_ne!(other.v2_id(), source.v2_id(), "{other:?}");
        }
    }

    #[test]
    fn a_v2_id_tells_a_label_apart_from_the_method_it_spells() {
        let labelled = MotisSource {
            label: Some(label("predicted")),
            ..transitous()
        };
        let predicted = MotisSource {
            method: CaptureMethod::Predicted,
            ..transitous()
        };

        assert_ne!(labelled.v2_id(), predicted.v2_id());
    }

    #[test]
    fn each_field_of_a_polled_source_changes_its_v1_id() {
        let source = transitous();
        let changed = [
            MotisSource {
                base_url: Url::parse("http://127.0.0.1:8080").expect("a URL"),
                ..source.clone()
            },
            MotisSource {
                motis_version: version("v2.12.0"),
                ..source.clone()
            },
            MotisSource {
                feed: Feed::Local,
                ..source.clone()
            },
            MotisSource {
                area: None,
                ..source.clone()
            },
            MotisSource {
                area: Some(Area {
                    country: Country::Germany,
                    overture_region: None,
                    overture_release: release("2026-09-23.1"),
                }),
                ..source.clone()
            },
            MotisSource {
                area: Some(Area {
                    overture_release: release("2026-07-22.0"),
                    ..source.area.clone().expect("an area")
                }),
                ..source.clone()
            },
            MotisSource {
                label: Some(label("delfi")),
                ..source.clone()
            },
        ];

        for other in changed {
            assert_ne!(v1(&other), v1(&source), "{other:?}");
        }
    }

    #[test]
    fn a_source_without_a_label_keeps_the_id_recorded_before_labels() {
        let thuringia = MotisSource {
            area: Some(Area {
                country: Country::Germany,
                overture_region: Some(OvertureRegion {
                    id: GersId::new("e0ff5492-5758-4335-aabd-af1747925cd1").expect("a GERS id"),
                    name: "Thüringen".to_string(),
                }),
                overture_release: release("2026-09-23.1"),
            }),
            ..transitous()
        };

        assert_eq!(
            v1(&thuringia).to_string(),
            "70045828-c168-5bb0-ba31-0a273498bf80"
        );
    }

    #[test]
    fn a_label_tells_apart_sources_with_and_without_an_area() {
        let local = MotisSource {
            area: None,
            label: Some(label("de")),
            ..transitous()
        };
        let area_only = MotisSource {
            area: Some(Area {
                country: Country::Germany,
                overture_region: None,
                overture_release: release("2026-09-23.1"),
            }),
            ..transitous()
        };

        assert_ne!(v1(&local), v1(&area_only));
    }

    #[test]
    fn a_bare_uuid_reads_as_a_v1_source_id() {
        assert_eq!(
            MotisSourceId::new("6bed8698-5699-5c5e-935e-a44ac9e8987d").expect("a source id"),
            MotisSourceId::V1(uuid::uuid!("6bed8698-5699-5c5e-935e-a44ac9e8987d"))
        );
    }

    #[test]
    fn a_uuid_after_v2_reads_as_a_v2_source_id() {
        assert_eq!(
            MotisSourceId::new("v2:6bed8698-5699-5c5e-935e-a44ac9e8987d").expect("a source id"),
            MotisSourceId::V2(uuid::uuid!("6bed8698-5699-5c5e-935e-a44ac9e8987d"))
        );
    }

    #[test]
    fn a_source_id_is_written_back_as_it_was_read() {
        for text in [
            "6bed8698-5699-5c5e-935e-a44ac9e8987d",
            "v2:6bed8698-5699-5c5e-935e-a44ac9e8987d",
        ] {
            let id = MotisSourceId::new(text).expect("a source id");

            assert_eq!(id.to_string(), text);
            assert_eq!(
                serde_json::to_value(id).expect("a source id as JSON"),
                serde_json::json!(text)
            );
            assert_eq!(
                serde_json::from_value::<MotisSourceId>(serde_json::json!(text))
                    .expect("a source id from JSON"),
                id
            );
        }
    }

    #[test]
    fn a_source_id_of_another_version_or_without_a_uuid_is_refused() {
        for text in [
            "v3:6bed8698-5699-5c5e-935e-a44ac9e8987d",
            "V2:6bed8698-5699-5c5e-935e-a44ac9e8987d",
            "v2:",
            "v2:not-a-uuid",
            "v2:v2:6bed8698-5699-5c5e-935e-a44ac9e8987d",
            "",
        ] {
            assert!(MotisSourceId::new(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_v1_source_id_is_a_uuid() {
        let id = v1(&transitous()).to_string();

        assert!(Uuid::parse_str(&id).is_ok(), "{id}");
    }

    #[test]
    fn a_source_row_records_its_area_as_columns() {
        let row = transitous().row(v1(&transitous()), instant());

        assert_eq!(row.source_id, v1(&transitous()));
        assert_eq!(row.country.as_deref(), Some("DE"));
        assert_eq!(
            row.overture_region_id,
            Some(GersId::new(REGION_ID).expect("a GERS id"))
        );
        assert_eq!(row.overture_region_name.as_deref(), Some("Thüringen"));
        assert_eq!(row.overture_release, Some(release("2026-09-23.1")));
        assert_eq!(row.label, None);
        assert_eq!(row.registered_at, instant());
    }

    #[test]
    fn a_source_with_no_area_keeps_the_id_it_had_before_areas_carried_a_release() {
        let local = MotisSource {
            base_url: Url::parse("http://127.0.0.1:8080").expect("a URL"),
            motis_version: version("v2.11.3"),
            feed: Feed::Local,
            area: None,
            label: None,
            method: CaptureMethod::Polled,
        };

        assert_eq!(
            v1(&local).to_string(),
            Uuid::new_v5(
                &motis_source_namespace(),
                "http://127.0.0.1:8080/\nv2.11.3\nlocal\n\n".as_bytes()
            )
            .to_string()
        );
    }

    #[test]
    fn a_source_row_is_checked_when_it_is_read_back() {
        let row =
            serde_json::to_value(transitous().row(v1(&transitous()), instant())).expect("a row");

        for (column, refused) in [
            ("base_url", "not a url"),
            ("motis_version", "2.11.3"),
            ("overture_region_id", "no-such-region"),
            ("overture_release", "2026-09-23"),
            ("label", "Delfi 2026"),
            ("method", "swept"),
        ] {
            let mut read = row.clone();
            read[column] = serde_json::json!(refused);
            assert!(
                serde_json::from_value::<MotisSourceRowV5>(read).is_err(),
                "{column}"
            );
        }
    }

    #[test]
    fn a_source_row_keeps_the_columns_it_is_stored_with() {
        let text = |name, nullable| Field::new(name, DataType::LargeUtf8, nullable);

        assert_eq!(
            medallion::fields::<MotisSourceRowV5>().expect("describe the rows"),
            [
                text("source_id", false),
                text("base_url", false),
                text("motis_version", false),
                text("feed", false),
                text("country", true),
                text("overture_region_id", true),
                text("overture_region_name", true),
                text("overture_release", true),
                text("label", true),
                text("method", false),
                Field::new(
                    "registered_at",
                    DataType::Timestamp(TimeUnit::Millisecond, Some("UTC".into())),
                    true
                ),
            ]
            .map(Arc::new)
        );
    }

    #[test]
    fn the_feed_and_the_method_are_string_columns() {
        for name in ["feed", "method"] {
            let column = column::<MotisSourceRowV5>(name);

            assert!(
                matches!(column.data_type(), DataType::Utf8 | DataType::LargeUtf8),
                "{column:?}"
            );
        }
    }

    #[test]
    fn a_source_row_records_its_method() {
        let predicted = MotisSource {
            method: CaptureMethod::Predicted,
            ..transitous()
        };

        let row = predicted.row(predicted.v2_id(), instant());

        assert_eq!(row.method, CaptureMethod::Predicted);
        assert_eq!(
            serde_json::to_value(&row).expect("a row")["method"],
            serde_json::json!("predicted")
        );
    }
}
