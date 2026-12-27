use crate::LIMIT;
use num_bigint::BigUint;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use tfb_types::{Error, Result};

/// Parameters of the long-or-flat walk-forward experiment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct WalkInput {
    /// Positive opens in chronological order, in cents.
    pub opens_cents: Vec<u32>,
    /// Distinct moving average lengths.
    pub windows: Vec<usize>,
    /// Number of open-to-open training intervals.
    pub train: usize,
    /// Number of intervals between refits.
    pub block: usize,
    /// Fee per position change, in basis points.
    pub fee_bps: u32,
}

/// Training performance of a candidate, starting in cash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    /// Lookback length.
    pub window: usize,
    /// Net growth factor.
    pub wealth: f64,
    /// Count of changes during training.
    pub switches: usize,
}

/// Window selection before one out-of-sample block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fit {
    /// Last open available at selection time.
    pub decision: usize,
    /// First training interval.
    pub train_start: usize,
    /// Final mark used to score training.
    pub train_mark: usize,
    /// First deployment interval.
    pub start: usize,
    /// Exclusive deployment end.
    pub end: usize,
    /// Training results in ascending window order.
    pub scores: Vec<Score>,
    /// Exactly tied best windows.
    pub winners: Vec<usize>,
    /// Smallest best window.
    pub window: usize,
    /// Prior live position, zero or one.
    pub carried: u8,
}

/// One live interval, valued from open to following open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// Entry index.
    pub open: usize,
    /// Valuation index.
    pub mark: usize,
    /// Active lookback.
    pub window: usize,
    /// Position before trading.
    pub previous: u8,
    /// Position held for this interval.
    pub position: u8,
    /// Fee in initial capital units.
    pub fee: f64,
    /// Trailing open average before trading.
    pub average_cents: f64,
    /// Gross interval growth factor.
    pub factor: f64,
    /// Cumulative net growth.
    pub wealth: f64,
    /// Cumulative gross growth.
    pub gross: f64,
}

/// Live path and model selection trace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WalkReport {
    /// First deployed interval.
    pub first: usize,
    /// One record per refit.
    pub fits: Vec<Fit>,
    /// One record per deployed interval.
    pub steps: Vec<Step>,
    /// Number of position changes.
    pub turnover: usize,
    /// Final net growth.
    pub wealth: f64,
    /// Final gross growth.
    pub gross: f64,
    /// Last position without forced liquidation.
    pub final_position: u8,
}

fn safe(wealth: f64) -> Result<f64> {
    if !(1e-100..=1e100).contains(&wealth) {
        return Err(Error::new("wealth", "RANGE"));
    }
    Ok(wealth)
}
struct Market<'a> {
    p: &'a [u32],
    prefix: Vec<u64>,
    net: u32,
}
impl Market<'_> {
    fn sum(&self, t: usize, w: usize) -> u64 {
        self.prefix[t] - self.prefix[t - w]
    }
    fn signal(&self, t: usize, w: usize) -> u8 {
        u8::from(u64::from(self.p[t - 1]) * w as u64 > self.sum(t, w))
    }
    fn ratio(&self, t: usize) -> f64 {
        f64::from(self.p[t + 1]) / f64::from(self.p[t])
    }
    fn select(
        &self,
        start: usize,
        mark: usize,
        windows: &[usize],
    ) -> Result<(Vec<Score>, Vec<usize>)> {
        let mut scores = Vec::with_capacity(windows.len());
        let mut winners = Vec::new();
        let (mut best_num, mut best_den) = (BigUint::from(0u32), BigUint::from(1u32));
        for &window in windows {
            let (mut held, mut wealth, mut switches) = (0, 1., 0);
            let (mut num, mut den) = (BigUint::from(1u32), BigUint::from(1u32));
            // Keep the floating trace for reporting, and compare unreduced fractions exactly.
            for t in start..mark {
                let pos = self.signal(t, window);
                if held != pos {
                    switches += 1;
                    wealth *= f64::from(self.net) / 10000.;
                    num *= self.net;
                    den *= 10000u32;
                }
                if pos != 0 {
                    num *= self.p[t + 1];
                    den *= self.p[t];
                    wealth *= self.ratio(t);
                }
                held = pos;
                safe(wealth)?;
            }
            scores.push(Score {
                window,
                wealth,
                switches,
            });
            match (&num * &best_den).cmp(&(&best_num * &den)) {
                Ordering::Greater => {
                    winners.clear();
                    winners.push(window);
                    best_num = num;
                    best_den = den;
                }
                Ordering::Equal => winners.push(window),
                Ordering::Less => {}
            }
        }
        Ok((scores, winners))
    }
}
/// D40-F01-A03. Refit on trailing intervals, wait one open, and carry positions across blocks.
pub fn walk_forward(x: &WalkInput) -> Result<WalkReport> {
    let p = &x.opens_cents;
    if !(2..=5000).contains(&p.len()) || p.iter().any(|v| !(1..=LIMIT).contains(v)) {
        return Err(Error::new("opensCents", "PRICES"));
    }
    if !(1..=24).contains(&x.windows.len()) || x.windows.iter().any(|w| !(2..=500).contains(w)) {
        return Err(Error::new("windows", "WINDOWS"));
    }
    let mut ws = x.windows.clone();
    ws.sort_unstable();
    ws.dedup();
    if ws.len() != x.windows.len() {
        return Err(Error::new("windows", "WINDOWS"));
    }
    if !(1..=252).contains(&x.train) || !(1..=5000).contains(&x.block) {
        return Err(Error::new("train", "SCHEDULE"));
    }
    if x.fee_bps > 1000 {
        return Err(Error::new("feeBps", "FEE"));
    }
    let first = ws[ws.len() - 1] + x.train + 1;
    if first >= p.len() - 1 {
        return Err(Error::new("opensCents", "HISTORY"));
    }
    let mut prefix = vec![0u64];
    for &value in p {
        prefix.push(prefix[prefix.len() - 1] + u64::from(value));
    }
    let net = 10000 - x.fee_bps;
    let market = Market { p, prefix, net };
    let (mut held, mut turnover, mut wealth, mut gross) = (0, 0, 1., 1.);
    let mut fits = vec![];
    let mut steps = vec![];
    for start in (first..p.len() - 1).step_by(x.block) {
        let end = (start + x.block).min(p.len() - 1);
        let train_start = start - x.train - 1;
        let (scores, winners) = market.select(train_start, start - 1, &ws)?;
        let window = winners[0];
        fits.push(Fit {
            decision: start - 1,
            train_start,
            train_mark: start - 1,
            start,
            end,
            scores,
            winners,
            window,
            carried: held,
        });
        for t in start..end {
            let position = market.signal(t, window);
            let change = held != position;
            turnover += usize::from(change);
            let fee = if change {
                wealth * (f64::from(x.fee_bps) / 10000.)
            } else {
                0.
            };
            let factor = if position != 0 { market.ratio(t) } else { 1. };
            let cost = if change { f64::from(net) / 10000. } else { 1. };
            wealth = safe(wealth * cost * factor)?;
            gross = safe(gross * factor)?;
            steps.push(Step {
                open: t,
                mark: t + 1,
                window,
                previous: held,
                position,
                fee,
                average_cents: market.sum(t, window) as f64 / window as f64,
                factor,
                wealth,
                gross,
            });
            held = position;
        }
    }
    Ok(WalkReport {
        first,
        fits,
        steps,
        turnover,
        wealth,
        gross,
        final_position: held,
    })
}
