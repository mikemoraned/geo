#[allow(
    clippy::allow_attributes,
    clippy::allow_attributes_without_reason,
    clippy::doc_lazy_continuation,
    clippy::unwrap_used,
    reason = "progenitor generates this module"
)]
pub mod api {
    include!(concat!(env!("OUT_DIR"), "/api.rs"));
}
pub mod area;
pub mod capture;
pub mod client;
pub mod details;
pub mod ingest;
pub mod landing;
pub mod landing_to_bronze_promotion;
pub mod near_gps;
pub mod polling;
pub mod prediction;
pub mod realtime;
pub mod sample;
pub mod sampling;
pub mod segment;
pub mod source;
pub mod tally;
mod testing;
pub mod train_sessions;
pub mod window;
pub mod zoom;
