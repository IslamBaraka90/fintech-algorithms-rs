use crate::{Error, Result, nonnegative, time};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use tfb_types::{finite, positive};
/// Two price bases for the same observation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceRow {
    /// Trading date in YYYY-MM-DD.
    pub date: String,
    /// Positive unadjusted price.
    pub raw_price: f64,
    /// Positive adjusted price.
    pub adjusted_price: f64,
}

/// One dated corporate action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdjustmentAction {
    /// Unique action ID.
    pub event_id: String,
    /// First date outside the adjustment.
    pub effective_date: String,
    /// Time the action became known.
    pub available_at: String,
    /// Only confirmed, completed or corrected actions can apply.
    pub status: String,
    /// Positive factor applied to earlier observations.
    pub adjustment_multiplier: f64,
}

/// Identity, clocks and tolerance shared by both snapshots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriftContext {
    /// Vendor identifier.
    pub provider: String,
    /// Dataset identifier.
    pub dataset: String,
    /// Instrument identifier.
    pub instrument_id: String,
    /// Compared price field.
    pub price_field: String,
    /// Adjustment convention.
    pub basis_id: String,
    /// Time the original snapshot was observed.
    pub baseline_observed_at: String,
    /// Time the later snapshot was observed.
    pub candidate_observed_at: String,
    /// Maximum absolute log residual in basis points.
    pub tolerance_bps: f64,
}

/// Two snapshots of the same instrument and adjustment basis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdjustmentDriftInput {
    /// Shared identity and comparison settings.
    #[serde(flatten)]
    pub context: DriftContext,
    /// Original history.
    pub baseline_rows: Vec<PriceRow>,
    /// Later history.
    pub candidate_rows: Vec<PriceRow>,
    /// Potential explanations in provider order.
    pub actions: Vec<AdjustmentAction>,
}

/// Outcome after accounting for applicable actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DriftState {
    /// stable.
    Stable,
    /// expected restatement.
    ExpectedRestatement,
    /// basis drift.
    BasisDrift,
}

/// Adjustment comparison for a shared date.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriftRow {
    /// Observation date.
    pub date: String,
    /// Original adjusted divided by raw price.
    pub old_factor: f64,
    /// Later adjusted divided by raw price.
    pub new_factor: f64,
    /// New factor divided by old.
    pub observed_multiplier: f64,
    /// Product of relevant action multipliers.
    pub expected_multiplier: f64,
    /// Absolute natural log residual in basis points.
    pub residual_bps: f64,
    /// Classification before rounding.
    pub state: DriftState,
    /// Applicable events in input order.
    pub action_ids: Vec<String>,
}

/// Summary and diagnostics ordered by trading date.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdjustmentDriftOutput {
    /// Comparison settings.
    #[serde(flatten)]
    pub context: DriftContext,
    /// Most severe result.
    pub state: DriftState,
    /// Number of dates in both inputs.
    pub overlap_count: usize,
    /// Unchanged dates within tolerance.
    pub stable_count: usize,
    /// Changes explained by corporate actions.
    pub expected_restatement_count: usize,
    /// Dates with unexplained differences.
    pub drift_count: usize,
    /// Largest absolute residual in basis points.
    pub max_residual_bps: f64,
    /// Dates found only in the baseline.
    pub unmatched_baseline_dates: Vec<String>,
    /// Dates found only in the candidate.
    pub unmatched_candidate_dates: Vec<String>,
    /// All overlapping dates.
    pub rows: Vec<DriftRow>,
}

fn day(x: &str) -> Result<()> {
    if x.len() != 10
        || !x.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
        || chrono::NaiveDate::parse_from_str(x, "%Y-%m-%d").is_err()
    {
        return Err(Error::new("date", "expected a valid YYYY-MM-DD"));
    }
    Ok(())
}
fn factors(rows: &[PriceRow]) -> Result<BTreeMap<&str, f64>> {
    if rows.is_empty() {
        return Err(Error::new("prices", "empty snapshot"));
    }
    let mut index = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        day(&r.date).map_err(|e| e.at(i))?;
        let factor =
            positive("adjusted_price", r.adjusted_price)? / positive("raw_price", r.raw_price)?;
        if index
            .insert(r.date.as_str(), positive("factor", factor)?)
            .is_some()
        {
            return Err(Error::new("date", "duplicate price row").at(i));
        }
    }
    Ok(index)
}
fn round(x: f64, scale: f64) -> f64 {
    if x > f64::MAX / scale {
        return x;
    }
    ((x + f64::EPSILON) * scale).round() / scale
}
/// Detect unexplained adjustment changes. Only actions learned strictly after
/// the baseline and by the candidate snapshot can explain a restatement.
pub fn detect_adjustment_basis_drift(
    input: &AdjustmentDriftInput,
) -> Result<AdjustmentDriftOutput> {
    use DriftState::*;
    let c = &input.context;
    if [
        &c.provider,
        &c.dataset,
        &c.instrument_id,
        &c.price_field,
        &c.basis_id,
    ]
    .iter()
    .any(|v| v.is_empty())
    {
        return Err(Error::new("identity", "empty comparison identifier"));
    }
    let start = time(&c.baseline_observed_at, "baseline_observed_at")?;
    let end = time(&c.candidate_observed_at, "candidate_observed_at")?;
    if end <= start {
        return Err(Error::new("candidate_observed_at", "must follow baseline"));
    }
    nonnegative("tolerance_bps", c.tolerance_bps)?;
    let old = factors(&input.baseline_rows)?;
    let new = factors(&input.candidate_rows)?;
    let mut ids = HashSet::new();
    let mut actions = Vec::new();
    for (i, a) in input.actions.iter().enumerate() {
        if a.event_id.is_empty() || !ids.insert(&a.event_id) {
            return Err(Error::new("event_id", "empty or duplicate").at(i));
        }
        let available = time(&a.available_at, "available_at")?;
        day(&a.effective_date)?;
        positive("adjustment_multiplier", a.adjustment_multiplier)?;
        if matches!(a.status.as_str(), "confirmed" | "completed" | "corrected")
            && start < available
            && available <= end
        {
            actions.push(a)
        }
    }
    let mut rows = Vec::new();
    let (mut drift_count, mut stable_count, mut expected_restatement_count) = (0, 0, 0);
    let mut max_residual = 0_f64;
    for (&date, &a) in &old {
        let Some(&b) = new.get(date) else { continue };
        let observed = positive("observed_multiplier", b / a)?;
        let mut action_ids = Vec::new();
        let mut expected = 1.;
        for action in &actions {
            if date < action.effective_date.as_str() {
                expected = positive(
                    "expected_multiplier",
                    expected * action.adjustment_multiplier,
                )?;
                action_ids.push(action.event_id.clone());
            }
        }
        let residual = finite("residual_bps", (observed / expected).ln().abs() * 10_000.)?;
        max_residual = max_residual.max(residual);
        let state = if residual > c.tolerance_bps {
            drift_count += 1;
            BasisDrift
        } else if expected.ln().abs() <= 1e-15 {
            stable_count += 1;
            Stable
        } else {
            expected_restatement_count += 1;
            ExpectedRestatement
        };
        rows.push(DriftRow {
            date: date.into(),
            old_factor: round(a, 1e10),
            new_factor: round(b, 1e10),
            observed_multiplier: round(observed, 1e10),
            expected_multiplier: round(expected, 1e10),
            residual_bps: round(residual, 1e6),
            state,
            action_ids,
        });
    }
    if rows.is_empty() {
        return Err(Error::new("dates", "no overlap"));
    }
    let state = if drift_count > 0 {
        BasisDrift
    } else if expected_restatement_count > 0 {
        ExpectedRestatement
    } else {
        Stable
    };
    Ok(AdjustmentDriftOutput {
        context: c.clone(),
        state,
        overlap_count: rows.len(),
        stable_count,
        expected_restatement_count,
        drift_count,
        max_residual_bps: round(max_residual, 1e6),
        unmatched_baseline_dates: old
            .keys()
            .copied()
            .filter(|d| !new.contains_key(d))
            .map(String::from)
            .collect(),
        unmatched_candidate_dates: new
            .keys()
            .copied()
            .filter(|d| !old.contains_key(d))
            .map(String::from)
            .collect(),
        rows,
    })
}
