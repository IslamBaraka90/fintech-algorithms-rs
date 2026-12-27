#![doc = include_str!("../README.md")]
mod dividends;
mod membership;
mod reconciliation;
pub use dividends::*;
pub use membership::*;
pub use reconciliation::*;
use serde::{Deserialize, Serialize};
pub use tfb_types::{Error, Result};
use tfb_types::{finite, positive};

fn require(ok: bool, field: &'static str, reason: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::new(field, reason))
    }
}
fn text(value: &str) -> Result<()> {
    require(!value.trim().is_empty(), "text", "blank identifier")
}
fn instant(value: &str) -> Result<i64> {
    let dt = chrono::DateTime::parse_from_rfc3339(value)
        .map_err(|_| Error::new("timestamp", "expected RFC 3339 with offset"))?;
    require(
        dt.timestamp_subsec_nanos() < 1_000_000_000,
        "timestamp",
        "leap seconds are unsupported",
    )?;
    Ok(dt.timestamp_millis())
}
fn date(value: &str) -> Result<()> {
    require(
        value.len() == 10
            && chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
                .is_ok_and(|d| d.to_string() == value),
        "date",
        "expected YYYY-MM-DD",
    )
}
/// Raw series with the first post-split observation marked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitInput {
    /// Positive prices.
    pub prices: Vec<f64>,
    /// Nonnegative executed quantities.
    pub volumes: Vec<f64>,
    /// First post-split index with history on both sides.
    pub event_index: usize,
    /// New shares per old share, including reverse splits.
    pub post_split_shares_per_pre_split_share: f64,
}

/// History on the post-split basis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitResult {
    /// Prior prices divided by the ratio.
    pub adjusted_prices: Vec<f64>,
    /// Prior volumes multiplied by the ratio.
    pub adjusted_volumes: Vec<f64>,
    /// First unchanged observation.
    pub event_index: usize,
    /// Explicit ratio direction.
    pub ratio_convention: String,
}

/// Apply a single backward split. Output is rounded to six decimal places.
/// Use raw input once per event. This method leaves the original tape untouched.
pub fn backward_split_adjustment(x: &SplitInput) -> Result<SplitResult> {
    let n = x.prices.len();
    let at = x.event_index;
    require(
        n == x.volumes.len() && at > 0 && at < n,
        "eventIndex",
        "expected aligned history before and after the event",
    )?;
    let ratio = positive("ratio", x.post_split_shares_per_pre_split_share)?;
    require(ratio != 1., "ratio", "expected a non-unit split")?;
    let round = |x: f64| -> Result<f64> { Ok((finite("scaled", x * 1e6)? + 0.5).floor() / 1e6) };
    let mut prices = Vec::with_capacity(n);
    let mut volumes = Vec::with_capacity(n);
    for (i, (&p, &v)) in x.prices.iter().zip(&x.volumes).enumerate() {
        positive("price", p).map_err(|e| e.at(i))?;
        require(
            v.is_finite() && v >= 0.,
            "volume",
            "expected finite nonnegative volume",
        )
        .map_err(|e| e.at(i))?;
        let scale = if i < at { ratio } else { 1. };
        prices.push(round(p / scale)?);
        volumes.push(round(v * scale)?);
    }
    Ok(SplitResult {
        adjusted_prices: prices,
        adjusted_volumes: volumes,
        event_index: at,
        ratio_convention: "post_split_shares_per_pre_split_share".into(),
    })
}
