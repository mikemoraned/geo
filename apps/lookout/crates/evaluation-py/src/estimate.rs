use chrono::{DateTime, Utc};
use domain::{Radius, Sample};
use medallion_model::TrainSessionSamplePositionV3;
use predictor::LastMove;
use py_common::{rows_of, value_error};
use pyo3::prelude::*;
use pyo3_arrow::PyTable;
use serde::Serialize;

use crate::cone::{sessions_of, table_from};

#[derive(Serialize)]
struct EstimateRow {
    session_id: String,
    #[serde(with = "chrono::serde::ts_milliseconds")]
    t: DateTime<Utc>,
    lon: Option<f64>,
    lat: Option<f64>,
    speed_mps: Option<f64>,
    heading_degrees: Option<f64>,
}

/// The estimate LightCone makes at each sample, as an Arrow table.
///
/// `samples` is a table of `session_id`, `t`, `seq`, `lon`, and `lat`, as silver
/// `train_session_sample_v3` holds them. Each row is one sample's `session_id` and `t`, with the
/// `lon`, `lat`, `speed_mps`, and `heading_degrees` estimated once that sample is observed, from
/// its session's samples so far. A sample within `still_within_metres` of the last one that moved
/// does not move the train. `speed_mps` and `heading_degrees` are null until the train has moved.
#[pyfunction]
#[pyo3(signature = (*, samples, still_within_metres))]
pub fn estimates(samples: PyTable, still_within_metres: f64) -> PyResult<PyTable> {
    let samples = rows_of::<TrainSessionSamplePositionV3>(samples)?;
    let still_within = Radius::new(still_within_metres).map_err(value_error)?;
    let rows = sessions_of(samples)
        .into_iter()
        .map(|(session_id, samples)| {
            let samples = samples
                .iter()
                .map(|sample| Sample::<f64>::at(sample.t, sample.lat, sample.lon))
                .collect::<Result<Vec<_>, _>>()
                .map_err(value_error)?;
            Ok(evaluation::estimates(samples, LastMove::new(still_within))
                .into_iter()
                .map(|at| {
                    let velocity = at.estimate.and_then(|estimate| estimate.velocity);
                    EstimateRow {
                        session_id: session_id.clone(),
                        t: at.t,
                        lon: at.estimate.map(|estimate| estimate.position.x()),
                        lat: at.estimate.map(|estimate| estimate.position.y()),
                        speed_mps: velocity.map(|velocity| velocity.speed_mps),
                        heading_degrees: velocity.map(|velocity| velocity.heading_degrees),
                    }
                })
                .collect::<Vec<_>>())
        })
        .collect::<PyResult<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    table_from(&rows, &estimate_example(), &["t"])
}

fn estimate_example() -> EstimateRow {
    EstimateRow {
        session_id: String::new(),
        t: DateTime::UNIX_EPOCH,
        lon: Some(0.0),
        lat: Some(0.0),
        speed_mps: Some(0.0),
        heading_degrees: Some(0.0),
    }
}
