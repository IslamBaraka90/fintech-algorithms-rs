use crate::{Fields, Ohlc, Result, nonnegative, time};
use serde::{Deserialize, Serialize};
use tfb_types::{finite, positive};
/// Unit conversion and absolute price tolerance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ValidationConfig {
    /// One tick in scaled price units.
    pub tick_size: f64,
    /// Number of ticks to permit.
    pub tolerance_ticks: f64,
    /// Multiply all prices by this factor.
    pub price_scale: f64,
}

impl Default for ValidationConfig {
    fn default() -> Self {
        Self {
            tick_size: 0.01,
            tolerance_ticks: 0.,
            price_scale: 1.,
        }
    }
}
/// Diagnostic row. No source price is modified.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationResult {
    /// Row in the original feed.
    pub index: usize,
    /// Trimmed timestamp or empty string.
    pub timestamp: String,
    /// True when there are no issues.
    pub valid: bool,
    /// Time, price, consistency and volume issues in reference order.
    pub issues: Vec<String>,
    /// Configured tolerance after unit conversion.
    pub tolerance_price_units: f64,
    /// Scaled prices when all four fields are finite.
    pub normalized_prices: Option<Ohlc>,
    /// Available source, symbol and bar_id.
    pub provenance: Fields,
    /// Entire input row.
    pub raw_bar: Fields,
}

/// Diagnose raw bars, preserving missing and mistyped fields in the result.
/// Configuration errors fail the call. A malformed bar produces a diagnostic.
pub fn validate_bars(bars: &[Fields], config: &ValidationConfig) -> Result<Vec<ValidationResult>> {
    let scale = positive("priceScale", config.price_scale)?;
    let tolerance_price_units = finite(
        "tolerance",
        positive("tickSize", config.tick_size)?
            * nonnegative("toleranceTicks", config.tolerance_ticks)?,
    )?;
    Ok(bars
        .iter()
        .enumerate()
        .map(|(index, bar)| {
            let timestamp = bar
                .get("timestamp")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .trim()
                .to_owned();
            let mut issues = Vec::new();
            if timestamp.is_empty() {
                issues.push("MISSING_TIMESTAMP".into())
            } else if time(&timestamp, "timestamp").is_err() {
                issues.push("INVALID_TIMESTAMP".into())
            }
            let mut values = [0.; 4];
            let mut complete = true;
            for (i, key) in ["open", "high", "low", "close"].iter().enumerate() {
                match bar
                    .get(*key)
                    .and_then(|v| v.as_f64())
                    .map(|x| x * scale)
                    .filter(|x| x.is_finite())
                {
                    Some(x) => values[i] = x,
                    None => {
                        issues.push(format!("INVALID_{}", key.to_uppercase()));
                        complete = false;
                    }
                }
            }
            let normalized_prices = complete.then(|| {
                let [open, high, low, close] = values;
                let magnitude = values.iter().fold(1_f64, |a, b| a.max(b.abs()));
                let limit = tolerance_price_units + 8. * f64::EPSILON * magnitude;
                if low - high > limit {
                    issues.push("HIGH_BELOW_LOW".into())
                }
                if open.max(close) - high > limit {
                    issues.push("HIGH_BELOW_BODY".into())
                }
                if low - open.min(close) > limit {
                    issues.push("LOW_ABOVE_BODY".into())
                }
                Ohlc {
                    open,
                    high,
                    low,
                    close,
                }
            });
            if let Some(v) = bar.get("volume").filter(|v| !v.is_null()) {
                match v.as_f64() {
                    None => issues.push("INVALID_VOLUME".into()),
                    Some(x) if x < 0. => issues.push("NEGATIVE_VOLUME".into()),
                    _ => {}
                }
            }
            let provenance = ["source", "symbol", "bar_id"]
                .iter()
                .filter_map(|k| bar.get(*k).map(|v| ((*k).to_owned(), v.clone())))
                .collect();
            ValidationResult {
                index,
                timestamp,
                valid: issues.is_empty(),
                issues,
                tolerance_price_units,
                normalized_prices,
                provenance,
                raw_bar: bar.clone(),
            }
        })
        .collect())
}
