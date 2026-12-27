#![doc = include_str!("../README.md")]
mod candles;
mod levels;
mod pivots;
pub use candles::*;
pub use levels::*;
pub use pivots::*;
pub use tfb_types::{Error, Hlc, Ohlc, Result};

fn check_time(previous: Option<&str>, current: &str) -> Result<()> {
    if current.is_empty() || previous.is_some_and(|s| s >= current) {
        return Err(Error::new(
            "timestamp",
            "expected strictly increasing nonempty labels",
        ));
    }
    Ok(())
}
fn validate_bar(bar: Ohlc) -> Result<()> {
    Hlc::from(bar).validate()?;
    tfb_types::finite("open", bar.open)?;
    if bar.open < bar.low || bar.open > bar.high {
        return Err(Error::new("open", "must be inside low and high"));
    }
    Ok(())
}
