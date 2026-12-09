#![cfg(test)]

use std::collections::BTreeMap;

use arrow::datatypes::{Field, SchemaRef};
use domain::{CrossingCompactId, DeviceType, StartedBy, StateKind, TrainNumber};
use medallion::{Country, DatasetInfo, Row, file_schema};
use serde::{Deserialize, Serialize};
use serde_reflection::{ContainerFormat, Format, Registry, Samples, Tracer, TracerConfig};

use crate::{
    ALL, AccelReadingRowV2, CaptureMethod, DeviceSessionRowV2, EvaluationEpisodeRowV1,
    EvaluationOutcomeRowV2, EvaluationOutcomeRowV3, EvaluationRunRowV6, EvaluationSessionRowV3,
    EvaluationSkewRowV2, EvaluationSplitRowV1, EvaluationSummaryRowV3, EvaluationTransitionRowV1,
    ExtractManifestRowV3, Feed, FloatType, GeometrySource, GersId, GpsReadingRowV2, MotisBaseUrl,
    MotisPollRowV3, MotisPolylineRowV2, MotisSegmentRowV3, MotisSegmentRowV4, MotisSourceId,
    MotisSourceRowV4, MotisSourceRowV5, MotisVersion, NotificationClass, OVERTURE_EXTRACT,
    OutcomeKind, OverlapKind, OvertureRelease, PredictorName, RailMode, RawSampleRow,
    SessionCrossingRowV3, SessionRowV3, SessionSampleRowV3, TrainSegmentRowV4,
    TrainSessionCrossingRowV1, TrainSessionRowV3, TrainSessionRowV4, TrainSessionSampleRowV3,
    WaterCrossingRowV2,
};

const EXTENSION_NAME: &str = "ARROW:extension:name";
const EXTENSION_METADATA: &str = "ARROW:extension:metadata";

type Checks = BTreeMap<&'static str, &'static str>;

#[derive(Serialize)]
struct Declaration {
    layer: &'static str,
    partition_key: Option<&'static str>,
    unique: &'static [&'static str],
    columns: Vec<Column>,
}

#[derive(Serialize)]
struct Column {
    name: String,
    data_type: String,
    nullable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    extension: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    crs: BTreeMap<&'static str, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    metadata: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    variants: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    checks: Checks,
}

struct Known {
    enums: BTreeMap<String, Vec<String>>,
    newtypes: BTreeMap<&'static str, Checks>,
}

enum Named {
    Enum(String),
    Newtype(String),
}

fn declaration<T: Row>(known: &Known) -> (&'static str, Declaration) {
    let info = T::DATASET.info();
    let schemas: Vec<(Country, SchemaRef)> = Country::ALL
        .into_iter()
        .map(|country| {
            let schema = file_schema::<T>(country).expect("lay out a file of the rows");
            (country, schema)
        })
        .collect();
    let named = named_columns::<T>();
    let columns = schemas[0]
        .1
        .fields()
        .iter()
        .map(|field| {
            let (variants, checks) = match named.get(field.name()) {
                Some(Named::Enum(name)) => {
                    let variants = known.enums.get(name).unwrap_or_else(|| {
                        panic!(
                            "{}: `{}` holds the enum {name}, which `enums` does not list",
                            info.name,
                            field.name()
                        )
                    });
                    (variants.clone(), Checks::new())
                }
                Some(Named::Newtype(name)) => {
                    let checks = known.newtypes.get(name.as_str()).unwrap_or_else(|| {
                        panic!(
                            "{}: `{}` holds {name}, which `newtypes` does not list",
                            info.name,
                            field.name()
                        )
                    });
                    (Vec::new(), checks.clone())
                }
                None => (Vec::new(), Checks::new()),
            };
            Column {
                name: field.name().clone(),
                data_type: field.data_type().to_string(),
                nullable: field.is_nullable(),
                extension: field.metadata().get(EXTENSION_NAME).cloned(),
                crs: schemas
                    .iter()
                    .filter_map(|(country, schema)| {
                        let field = schema.field_with_name(field.name()).ok()?;
                        Some((country.code(), crs_of(field)?))
                    })
                    .collect(),
                metadata: field
                    .metadata()
                    .iter()
                    .filter(|(key, _)| {
                        ![EXTENSION_NAME, EXTENSION_METADATA].contains(&key.as_str())
                    })
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
                variants,
                checks,
            }
        })
        .collect();
    (
        info.name,
        Declaration {
            layer: info.layer.as_str(),
            partition_key: info.partition_key,
            unique: T::UNIQUE,
            columns,
        },
    )
}

fn rowless(info: DatasetInfo) -> (&'static str, Declaration) {
    (
        info.name,
        Declaration {
            layer: info.layer.as_str(),
            partition_key: info.partition_key,
            unique: &[],
            columns: Vec::new(),
        },
    )
}

fn crs_of(field: &Field) -> Option<String> {
    let metadata: serde_json::Value =
        serde_json::from_str(field.metadata().get(EXTENSION_METADATA)?).ok()?;
    let id = &metadata["crs"]["id"];
    let code = match &id["code"] {
        serde_json::Value::String(code) => code.clone(),
        code => code.to_string(),
    };
    Some(format!("{}:{code}", id["authority"].as_str()?))
}

fn named_columns<T: Row>() -> BTreeMap<String, Named> {
    let mut tracer = Tracer::new(TracerConfig::default());
    let (row, _) = tracer
        .trace_value(&mut Samples::new(), &T::example())
        .expect("trace the example");
    let registry = tracer
        .registry()
        .expect("a registry of the example's formats");
    let Format::TypeName(row) = row else {
        panic!("{}: the example is not a named struct", T::DATASET.name);
    };
    let Some(ContainerFormat::Struct(fields)) = registry.get(&row) else {
        panic!("{}: `{row}` is not a struct", T::DATASET.name);
    };
    fields
        .iter()
        .filter_map(|field| Some((field.name.clone(), named(&field.value, &registry)?)))
        .collect()
}

fn named(format: &Format, registry: &Registry) -> Option<Named> {
    match format {
        Format::Option(inner) => named(inner, registry),
        Format::TypeName(name) => match registry.get(name)? {
            ContainerFormat::Enum(_) => Some(Named::Enum(name.clone())),
            ContainerFormat::NewTypeStruct(_) => Some(Named::Newtype(name.clone())),
            _ => None,
        },
        _ => None,
    }
}

fn variants<E: for<'de> Deserialize<'de>>() -> (String, Vec<String>) {
    let mut tracer = Tracer::new(TracerConfig::default());
    let (format, _) = tracer.trace_simple_type::<E>().expect("trace the enum");
    let Format::TypeName(name) = format else {
        panic!("the enum has no name to trace it by");
    };
    let registry = tracer.registry().expect("a registry of the enum's formats");
    let Some(ContainerFormat::Enum(variants)) = registry.get(&name) else {
        panic!("`{name}` is not an enum");
    };
    let variants = variants
        .values()
        .map(|variant| variant.name.clone())
        .collect();
    (name, variants)
}

fn enums() -> BTreeMap<String, Vec<String>> {
    BTreeMap::from([
        variants::<CaptureMethod>(),
        variants::<DeviceType>(),
        variants::<Feed>(),
        variants::<FloatType>(),
        variants::<GeometrySource>(),
        variants::<NotificationClass>(),
        variants::<OutcomeKind>(),
        variants::<OverlapKind>(),
        variants::<PredictorName>(),
        variants::<RailMode>(),
        variants::<StartedBy>(),
        variants::<StateKind>(),
    ])
}

fn newtypes() -> BTreeMap<&'static str, Checks> {
    let name = ("domain::name::checked", domain::name::CHECKED_HASH);
    BTreeMap::from([
        (
            "AgencyId",
            Checks::from([("agency_id_present", crate::motis::AGENCY_ID_PRESENT_HASH)]),
        ),
        (
            "CrossingCompactId",
            Checks::from([("CrossingCompactId::new", CrossingCompactId::NEW_HASH)]),
        ),
        ("CrossingId", Checks::from([name])),
        (
            "DeviceId",
            Checks::from([("DeviceId::new", domain::DeviceId::NEW_HASH)]),
        ),
        (
            "EpisodePath",
            Checks::from([("path_is_legal", crate::episode::PATH_IS_LEGAL_HASH)]),
        ),
        ("GersId", Checks::from([("GersId::new", GersId::NEW_HASH)])),
        (
            "Label",
            Checks::from([(
                "label_is_well_formed",
                crate::motis_source::LABEL_IS_WELL_FORMED_HASH,
            )]),
        ),
        (
            "MotisBaseUrl",
            Checks::from([("MotisBaseUrl::new", MotisBaseUrl::NEW_HASH)]),
        ),
        (
            "MotisSourceId",
            Checks::from([("MotisSourceId::new", MotisSourceId::NEW_HASH)]),
        ),
        (
            "MotisVersion",
            Checks::from([("MotisVersion::new", MotisVersion::NEW_HASH)]),
        ),
        (
            "OvertureRelease",
            Checks::from([("OvertureRelease::new", OvertureRelease::NEW_HASH)]),
        ),
        (
            "Percentage",
            Checks::from([(
                "percentage_in_range",
                domain::percentage::PERCENTAGE_IN_RANGE_HASH,
            )]),
        ),
        (
            "Polyline",
            Checks::from([("polyline_is_valid", crate::motis::POLYLINE_IS_VALID_HASH)]),
        ),
        (
            "PolylineId",
            Checks::from([("PolylineId::new", crate::motis::PolylineId::NEW_HASH)]),
        ),
        ("SessionId", Checks::from([name])),
        (
            "StopId",
            Checks::from([("stop_id_present", crate::motis::STOP_ID_PRESENT_HASH)]),
        ),
        (
            "TrainNumber",
            Checks::from([("TrainNumber::new", TrainNumber::NEW_HASH)]),
        ),
        (
            "TripId",
            Checks::from([("trip_id_present", crate::motis::TRIP_ID_PRESENT_HASH)]),
        ),
    ])
}

#[test]
fn every_dataset_keeps_its_recorded_declaration() {
    let known = Known {
        enums: enums(),
        newtypes: newtypes(),
    };
    let declarations = [
        declaration::<RawSampleRow>(&known),
        declaration::<GpsReadingRowV2>(&known),
        declaration::<AccelReadingRowV2>(&known),
        declaration::<DeviceSessionRowV2>(&known),
        declaration::<MotisSegmentRowV3>(&known),
        declaration::<MotisSegmentRowV4>(&known),
        declaration::<MotisPollRowV3>(&known),
        declaration::<MotisPolylineRowV2>(&known),
        declaration::<MotisSourceRowV4>(&known),
        declaration::<MotisSourceRowV5>(&known),
        declaration::<TrainSegmentRowV4>(&known),
        declaration::<SessionRowV3>(&known),
        declaration::<SessionSampleRowV3>(&known),
        declaration::<TrainSessionRowV3>(&known),
        declaration::<TrainSessionRowV4>(&known),
        declaration::<TrainSessionSampleRowV3>(&known),
        declaration::<WaterCrossingRowV2>(&known),
        declaration::<SessionCrossingRowV3>(&known),
        declaration::<TrainSessionCrossingRowV1>(&known),
        declaration::<ExtractManifestRowV3>(&known),
        declaration::<EvaluationTransitionRowV1>(&known),
        declaration::<EvaluationRunRowV6>(&known),
        declaration::<EvaluationSessionRowV3>(&known),
        declaration::<EvaluationEpisodeRowV1>(&known),
        declaration::<EvaluationOutcomeRowV2>(&known),
        declaration::<EvaluationOutcomeRowV3>(&known),
        declaration::<EvaluationSummaryRowV3>(&known),
        declaration::<EvaluationSkewRowV2>(&known),
        declaration::<EvaluationSplitRowV1>(&known),
        rowless(OVERTURE_EXTRACT.info()),
    ];

    let mut declared: Vec<&str> = declarations.iter().map(|(name, _)| *name).collect();
    let mut defined: Vec<&str> = ALL.iter().map(|dataset| dataset.name).collect();
    declared.sort_unstable();
    defined.sort_unstable();
    assert_eq!(
        declared, defined,
        "a dataset defined here has no declaration to snapshot"
    );

    for (name, declaration) in declarations {
        insta::assert_yaml_snapshot!(name, declaration);
    }
}
