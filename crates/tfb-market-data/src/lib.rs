#![doc = include_str!("../README.md")]

mod bars;
mod drift;
mod gap;
mod point_in_time;
mod quotes;
mod trades;
mod validation;

pub use bars::*;
pub use drift::*;
pub use gap::*;
pub use point_in_time::*;
pub use quotes::*;
pub use tfb_types::{Bar, CloseReason, Error, Ohlc, Result, Trade};
pub use trades::*;
pub use validation::*;

/// Untrusted fields retained for raw validation and lifecycle diagnostics.
pub type Fields = serde_json::Map<String, serde_json::Value>;

fn time(x: &str, field: &'static str) -> Result<i64> {
    let dt = chrono::DateTime::parse_from_rfc3339(x)
        .map_err(|_| Error::new(field, "requires an ISO timestamp with UTC offset"))?;
    if dt.timestamp_subsec_nanos() >= 1_000_000_000 {
        return Err(Error::new(field, "leap seconds are unsupported"));
    }
    Ok(dt.timestamp_millis())
}
fn nonnegative(field: &'static str, x: f64) -> Result<f64> {
    if tfb_types::finite(field, x)? < 0. {
        return Err(Error::new(field, "must be nonnegative"));
    }
    Ok(x)
}
fn yes() -> bool {
    true
}
