use geo::Haversine;
use geo::line_measures::{Densifiable, Densify};

const MAX_SEGMENT_METRES: f64 = 200.0;

pub(crate) fn densified<G: Densifiable<f64, Output = G>>(geometry: G) -> G {
    Haversine.densify(&geometry, MAX_SEGMENT_METRES)
}
