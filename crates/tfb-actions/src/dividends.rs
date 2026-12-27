use crate::{Result, date, instant, require, text};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tfb_types::{finite, positive};
/// Withholding convention.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReturnVariant {
    /// Before withholding.
    Gross,
    /// After withholding.
    Net,
}

/// Handling of special distributions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpecialPolicy {
    /// include as cash.
    IncludeAsCash,
    /// exclude.
    Exclude,
}

/// Revision state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DividendStatus {
    /// confirmed.
    Confirmed,
    /// cancelled.
    Cancelled,
}

/// Distribution type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Classification {
    /// ordinary.
    Ordinary,
    /// special.
    Special,
}

/// Basis for the last price.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnchorBasis {
    /// latest raw close.
    LatestRawClose,
}

/// Raw closing price with a knowledge time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Observation {
    /// Calendar date.
    pub date: String,
    /// Unadjusted close.
    pub close: f64,
    /// When this price became available.
    pub available_at: String,
}

/// A dated cash distribution or revision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DividendRevision {
    /// Stable distribution ID.
    pub event_id: String,
    /// Positive version.
    pub revision: u64,
    /// Event status.
    pub status: DividendStatus,
    /// Distribution type.
    pub classification: Classification,
    /// First date without the entitlement.
    pub ex_date: String,
    /// Positive distribution before tax.
    pub gross_dividend: f64,
    /// Uppercase three-letter currency code.
    pub dividend_currency: String,
    /// Fraction in [0, 1).
    pub withholding_rate: f64,
    /// Price currency per dividend currency.
    pub fx_rate_to_price_currency: f64,
    /// FX timestamp or None for same currency.
    pub fx_observed_at: Option<String>,
    /// Time this revision became known.
    pub available_at: String,
    /// Evidence source.
    pub source_id: String,
}

/// Raw prices and dividend revisions at a knowledge cutoff.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DividendInput {
    /// Inclusive knowledge cutoff.
    pub as_of: String,
    /// Withholding convention.
    pub return_variant: ReturnVariant,
    /// Currency of raw closes.
    pub price_currency: String,
    /// Adjustment basis.
    pub anchor_basis: AnchorBasis,
    /// Handling of special payments.
    pub special_distribution_policy: SpecialPolicy,
    /// Strictly chronological raw prices.
    pub observations: Vec<Observation>,
    /// Nonempty distribution history.
    pub event_revisions: Vec<DividendRevision>,
}

/// Last raw quote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DividendAnchor {
    /// Anchoring method.
    pub basis: AnchorBasis,
    /// Last date.
    pub date: String,
    /// Last price.
    pub raw_close: f64,
}

/// Skipped event and reason.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DividendExclusion {
    /// Event ID.
    pub event_id: String,
    /// Known revision, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_revision: Option<u64>,
    /// Exclusion code.
    pub reason: String,
}

/// Combined cash distributions on one ex-date.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventAdjustment {
    /// Ex-date.
    pub ex_date: String,
    /// First unaffected price.
    pub ex_index: usize,
    /// Included distributions.
    pub event_ids: Vec<String>,
    /// Their selected versions.
    pub selected_revisions: Vec<u64>,
    /// Their provider IDs.
    pub source_ids: Vec<String>,
    /// Prior unadjusted close.
    pub prior_close: f64,
    /// Unadjusted close on ex-date.
    pub ex_date_close: f64,
    /// Converted amount before withholding.
    pub gross_dividend_price_currency: f64,
    /// Converted and policy-adjusted amount.
    pub effective_dividend: f64,
    /// Multiplier on earlier prices.
    pub backward_factor: f64,
    /// Exclusive upper bound.
    pub factor_applies_to: String,
}

/// Returns for one pair of adjacent raw closes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnLink {
    /// Ending date.
    pub date: String,
    /// Price-only return.
    pub price_return: f64,
    /// Cash-inclusive return.
    pub total_return: f64,
    /// Cash on the ending date.
    pub effective_dividend: f64,
}

/// Numeric convention for the output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rounding {
    /// Calculation format.
    pub internal: String,
    /// Number of decimal places.
    pub serialized_decimal_places: u8,
    /// Compounding rule.
    pub factor_compounding: String,
}

/// Adjusted history and evidence for each return.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DividendResult {
    /// Adjustment method.
    pub methodology: String,
    /// Withholding convention.
    pub return_variant: ReturnVariant,
    /// Comparison currency.
    pub price_currency: String,
    /// Query time.
    pub as_of: String,
    /// Last raw close.
    pub anchor: DividendAnchor,
    /// Cash-adjusted closes.
    pub adjusted_prices: Vec<f64>,
    /// Cumulative multiplier per row.
    pub cumulative_factors: Vec<f64>,
    /// Applied distribution groups.
    pub event_adjustments: Vec<EventAdjustment>,
    /// Price-only and cash-inclusive returns.
    pub return_links: Vec<ReturnLink>,
    /// Events that were not applied.
    pub excluded_events: Vec<DividendExclusion>,
    /// Serialization policy.
    pub rounding: Rounding,
}

fn currency(x: &str) -> Result<()> {
    require(
        x.len() == 3 && x.bytes().all(|v| v.is_ascii_uppercase()),
        "currency",
        "expected three uppercase letters",
    )
}
// At 12 places a binary half-step is an odd multiple of 1/8192.
fn round(x: f64) -> f64 {
    if x.abs() >= 1e5 {
        return x;
    }
    if (x.abs() * 4096.).fract() == 0.5 {
        let q = ((x.abs() * 8192.) as u128 * 244140625).div_ceil(2);
        return format!("{}.{:012}", q / 1000000000000, q % 1000000000000)
            .parse::<f64>()
            .expect("decimal")
            .copysign(x);
    }
    format!("{x:.12}").parse().expect("decimal")
}
/// Apply the latest visible revision of each dividend once. Price and cash
/// returns are reported separately. Group simultaneous payments before compounding.
pub fn cash_dividend_adjustment(x: &DividendInput) -> Result<DividendResult> {
    let cutoff = instant(&x.as_of)?;
    currency(&x.price_currency)?;
    let obs = &x.observations;
    let n = obs.len();
    require(
        n >= 2 && !x.event_revisions.is_empty(),
        "history",
        "need two prices and a revision",
    )?;
    let mut dates = BTreeMap::new();
    for (i, o) in obs.iter().enumerate() {
        date(&o.date)?;
        positive("close", o.close)?;
        require(
            i == 0 || o.date > obs[i - 1].date,
            "observations",
            "non-increasing dates",
        )?;
        require(
            instant(&o.available_at)? <= cutoff,
            "observations",
            "future close",
        )?;
        dates.insert(&o.date, i);
    }
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for e in &x.event_revisions {
        text(&e.event_id)?;
        text(&e.source_id)?;
        date(&e.ex_date)?;
        currency(&e.dividend_currency)?;
        require(
            e.revision > 0 && (0.0..1.0).contains(&e.withholding_rate),
            "revision",
            "invalid version or withholding rate",
        )?;
        positive("gross_dividend", e.gross_dividend)?;
        positive("fx_rate", e.fx_rate_to_price_currency)?;
        let fx = e.fx_observed_at.as_deref().map(instant).transpose()?;
        require(
            if e.dividend_currency == x.price_currency {
                e.fx_rate_to_price_currency == 1. && fx.is_none()
            } else {
                fx.is_some()
            },
            "fx",
            "inconsistent currency metadata",
        )?;
        groups
            .entry(&e.event_id)
            .or_default()
            .push((e, instant(&e.available_at)?, fx));
    }
    let mut excluded_events = vec![];
    let mut by_day = BTreeMap::<usize, Vec<_>>::new();
    for (id, mut revisions) in groups {
        revisions.sort_by_key(|(e, _, _)| e.revision);
        require(
            revisions
                .windows(2)
                .all(|w| w[0].0.revision < w[1].0.revision && w[0].1 <= w[1].1),
            "revision",
            "duplicate or regressing availability",
        )?;
        let selected = revisions.into_iter().rev().find(|v| v.1 <= cutoff);
        let reason = match selected {
            None => "unavailable_as_of",
            Some((e, _, _)) if e.status == DividendStatus::Cancelled => "cancelled",
            Some((e, _, _))
                if e.classification == Classification::Special
                    && x.special_distribution_policy == SpecialPolicy::Exclude =>
            {
                "special_excluded_by_policy"
            }
            Some((e, _, fx)) => {
                require(fx.is_none_or(|t| t <= cutoff), "fx", "unavailable rate")?;
                let index = *dates
                    .get(&e.ex_date)
                    .ok_or(crate::Error::new("ex_date", "absent ex-date"))?;
                require(index > 0, "ex_date", "no prior close")?;
                by_day.entry(index).or_default().push(e);
                continue;
            }
        };
        excluded_events.push(DividendExclusion {
            event_id: id.clone(),
            selected_revision: selected.map(|v| v.0.revision),
            reason: reason.into(),
        });
    }
    let mut event_adjustments = vec![];
    let mut factors = vec![1.; n];
    let mut dividends = vec![0.; n];
    for (i, events) in by_day {
        let (mut gross, mut cash) = (0., 0.);
        for e in &events {
            let raw = e.gross_dividend * e.fx_rate_to_price_currency;
            gross += raw;
            cash += if x.return_variant == ReturnVariant::Net {
                raw * (1. - e.withholding_rate)
            } else {
                raw
            };
        }
        let prior = obs[i - 1].close;
        let close = obs[i].close;
        require(
            gross < prior,
            "gross_dividend",
            "gross payments must be below prior close",
        )?;
        let factor = positive("factor", close / (close + cash))?;
        factors[i] = factor;
        dividends[i] = cash;
        event_adjustments.push(EventAdjustment {
            ex_date: obs[i].date.clone(),
            ex_index: i,
            event_ids: events.iter().map(|e| e.event_id.clone()).collect(),
            selected_revisions: events.iter().map(|e| e.revision).collect(),
            source_ids: events.iter().map(|e| e.source_id.clone()).collect(),
            prior_close: round(prior),
            ex_date_close: round(close),
            gross_dividend_price_currency: round(gross),
            effective_dividend: round(cash),
            backward_factor: round(factor),
            factor_applies_to: format!("indices < {i}"),
        });
    }
    let mut running = 1.;
    let mut adjusted_prices = vec![0.; n];
    let mut cumulative_factors = vec![1.; n];
    for i in (0..n).rev() {
        adjusted_prices[i] = round(obs[i].close * running);
        cumulative_factors[i] = round(running);
        running *= factors[i];
    }
    let mut return_links = vec![];
    for i in 1..n {
        let prior = obs[i - 1].close;
        let price = obs[i].close;
        return_links.push(ReturnLink {
            date: obs[i].date.clone(),
            price_return: round(finite("price_return", price / prior - 1.)?),
            total_return: round(finite("total_return", (price + dividends[i]) / prior - 1.)?),
            effective_dividend: round(dividends[i]),
        });
    }
    Ok(DividendResult {
        methodology: "backward_adjusted_ex_date_close_total_return".into(),
        return_variant: x.return_variant,
        price_currency: x.price_currency.clone(),
        as_of: x.as_of.clone(),
        anchor: DividendAnchor {
            basis: x.anchor_basis,
            date: obs[n - 1].date.clone(),
            raw_close: round(obs[n - 1].close),
        },
        adjusted_prices,
        cumulative_factors,
        event_adjustments,
        return_links,
        excluded_events,
        rounding: Rounding {
            internal: "unrounded IEEE-754 binary64".into(),
            serialized_decimal_places: 12,
            factor_compounding: "multiply unrounded factors, round only serialized output".into(),
        },
    })
}
