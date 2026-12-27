use crate::LIMIT;
use serde::{Deserialize, Serialize};
use tfb_types::{Error, Result};
/// Release schedule and targets on a common integer clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ExpandingInput {
    /// Observations in event order. Missing values require missing releases.
    pub levels: Vec<Option<i32>>,
    /// First release clock of each observation, no earlier than its index.
    pub releases: Vec<Option<u32>>,
    /// Minimum count of available observations.
    pub min_train: usize,
    /// Number of ticks from origin to target.
    pub horizon: usize,
    /// Additional ticks until a release becomes usable.
    pub delay: u32,
}

/// Forecasts made at a single origin and the later outcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Forecast {
    /// Decision index.
    pub origin: usize,
    /// Outcome index.
    pub target: usize,
    /// Observation indices becoming usable at the origin.
    pub arrivals: Vec<usize>,
    /// Number of available observations.
    pub count: usize,
    /// Sum of available observations.
    pub total: i64,
    /// Latest available event index, irrespective of arrival order.
    pub last_index: Option<usize>,
    /// Available mean, once trained.
    pub mean: Option<f64>,
    /// Latest available observation, once trained.
    pub naive: Option<i32>,
    /// Eventual target, used only for evaluation.
    pub actual: Option<i32>,
    /// Actual minus mean forecast.
    pub mean_error: Option<f64>,
    /// Actual minus latest observation.
    pub naive_error: Option<i32>,
}

/// Summary over scored rows only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Loss {
    /// Mean absolute error.
    pub mae: f64,
    /// Root mean squared error.
    pub rmse: f64,
    /// Mean signed error.
    pub bias: f64,
}

/// Expanding-window forecasts and evaluation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpandingReport {
    /// One row per origin with an in-range target.
    pub rows: Vec<Forecast>,
    /// Origins with insufficient training data.
    pub waiting: usize,
    /// Ready forecasts without an outcome.
    pub missing_targets: usize,
    /// Excluded origins at the end.
    pub tail: usize,
    /// Forecasts with observed outcomes.
    pub scored: usize,
    /// Losses of the expanding mean.
    pub mean: Option<Loss>,
    /// Losses of the latest observation.
    pub naive: Option<Loss>,
}

fn loss(errors: impl Iterator<Item = f64>) -> Option<Loss> {
    let (mut a, mut b, mut s, mut n) = (0., 0., 0., 0.);
    for x in errors {
        a += x.abs();
        b += x * x;
        s += x;
        n += 1.;
    }
    (n > 0.).then(|| Loss {
        mae: a / n,
        rmse: (b / n).sqrt(),
        bias: s / n,
    })
}
/// D40-F01-A01. Add observations only when release plus delay reaches the forecast origin.
pub fn expanding_backtest(input: &ExpandingInput) -> Result<ExpandingReport> {
    let n = input.levels.len();
    if !(2..=50000).contains(&n) || input.releases.len() != n {
        return Err(Error::new("levels", "SIZE"));
    }
    if !(1..=n).contains(&input.min_train)
        || !(1..n).contains(&input.horizon)
        || input.delay > LIMIT
    {
        return Err(Error::new("horizon", "CLOCK"));
    }
    let mut schedule = vec![Vec::new(); n - input.horizon];
    for (i, (&v, &r)) in input.levels.iter().zip(&input.releases).enumerate() {
        match (v, r) {
            (None, None) => {}
            (Some(x), Some(time))
                if (-1000000..=1000000).contains(&x) && (i as u32..=LIMIT).contains(&time) =>
            {
                if let Some(arrivals) = schedule.get_mut((time + input.delay) as usize) {
                    arrivals.push(i);
                }
            }
            _ => return Err(Error::new("releases", "RELEASE").at(i)),
        }
    }
    let (mut total, mut count, mut last_index, mut waiting, mut missing_targets) =
        (0i64, 0usize, None, 0, 0);
    let mut rows = Vec::with_capacity(schedule.len());
    for (origin, arrivals) in schedule.into_iter().enumerate() {
        for &i in &arrivals {
            total += i64::from(input.levels[i].expect("scheduled observations are present"));
            count += 1;
            last_index = last_index.max(Some(i));
        }
        let target = origin + input.horizon;
        let actual = input.levels[target];
        let ready = count >= input.min_train;
        if !ready {
            waiting += 1;
        } else if actual.is_none() {
            missing_targets += 1;
        }
        let mean = if ready {
            Some(total as f64 / count as f64)
        } else {
            None
        };
        let naive = last_index.filter(|_| ready).and_then(|i| input.levels[i]);
        let mean_error = actual
            .filter(|_| ready)
            .map(|a| (i64::from(a) * count as i64 - total) as f64 / count as f64);
        let naive_error = actual.zip(naive).map(|(a, b)| a - b);
        rows.push(Forecast {
            origin,
            target,
            arrivals,
            count,
            total,
            last_index,
            mean,
            naive,
            actual,
            mean_error,
            naive_error,
        });
    }
    let scored = rows.len() - waiting - missing_targets;
    let mean = loss(rows.iter().filter_map(|x| x.mean_error));
    let naive = loss(rows.iter().filter_map(|x| x.naive_error.map(f64::from)));
    Ok(ExpandingReport {
        rows,
        waiting,
        missing_targets,
        tail: input.horizon,
        scored,
        mean,
        naive,
    })
}
/// Compare two trailing mean-square forecasts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RollingInput {
    /// Signed integer basis points.
    pub returns_bps: Vec<i32>,
    /// Short lookback in observations.
    pub short: usize,
    /// Long lookback, at least as large as short.
    pub long: usize,
}

/// One variance prediction and its realized proxy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RollingRow {
    /// Index scored.
    pub target: usize,
    /// Last observation in the forecast.
    pub incoming: usize,
    /// Observation just dropped from the short window.
    pub short_exit: Option<usize>,
    /// Observation just dropped from the long window.
    pub long_exit: Option<usize>,
    /// Short mean squared return.
    pub short_variance: f64,
    /// Long mean squared return.
    pub long_variance: f64,
    /// Realized squared return.
    pub proxy: f64,
    /// Squared short forecast error.
    pub short_loss: f64,
    /// Squared long forecast error.
    pub long_loss: f64,
    /// Short minus long QLIKE where both predictions are positive.
    pub qlike_delta: Option<f64>,
}

/// Trailing variance comparison.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RollingReport {
    /// One forecast per eligible target.
    pub rows: Vec<RollingRow>,
    /// Count of forecasts.
    pub scored: usize,
    /// Rows with an undefined QLIKE comparison.
    pub zero_pairs: usize,
    /// Short-window mean squared error.
    pub short_mse: f64,
    /// Long-window mean squared error.
    pub long_mse: f64,
    /// Mean gap only when all rows are comparable.
    pub qlike_delta: Option<f64>,
}

/// D40-F01-A02. Compare trailing mean squares before incorporating each target.
pub fn rolling_backtest(x: &RollingInput) -> Result<RollingReport> {
    let r = &x.returns_bps;
    if !(2..=50000).contains(&r.len()) {
        return Err(Error::new("returnsBps", "SIZE"));
    }
    if x.short == 0 || x.long < x.short || x.long >= r.len() {
        return Err(Error::new("short", "WINDOW"));
    }
    if let Some(i) = r.iter().position(|a| !(-100000..=100000).contains(a)) {
        return Err(Error::new("returnsBps", "RETURN").at(i));
    }
    let sq = |v: i32| f64::from(v).powi(2);
    let mut a = r[x.long - x.short..x.long]
        .iter()
        .copied()
        .map(sq)
        .sum::<f64>();
    let mut b = r[..x.long].iter().copied().map(sq).sum::<f64>();
    let (mut sa, mut sb, mut diff, mut zero_pairs) = (0., 0., 0., 0);
    let mut rows = Vec::with_capacity(r.len() - x.long);
    for t in x.long..r.len() {
        let short_variance = a / x.short as f64;
        let long_variance = b / x.long as f64;
        let proxy = sq(r[t]);
        let short_loss = (short_variance - proxy).powi(2);
        let long_loss = (long_variance - proxy).powi(2);
        sa += short_loss;
        sb += long_loss;
        let qlike_delta = if short_variance > 0. && long_variance > 0. {
            let d = short_variance - long_variance;
            let log = if d.abs() < long_variance / 2. {
                (d / long_variance).ln_1p()
            } else {
                (short_variance / long_variance).ln()
            };
            let q = log + proxy * (-d / short_variance / long_variance);
            diff += q;
            Some(q)
        } else {
            zero_pairs += 1;
            None
        };
        rows.push(RollingRow {
            target: t,
            incoming: t - 1,
            short_exit: t.checked_sub(x.short + 1),
            long_exit: t.checked_sub(x.long + 1),
            short_variance,
            long_variance,
            proxy,
            short_loss,
            long_loss,
            qlike_delta,
        });
        a += proxy - sq(r[t - x.short]);
        b += proxy - sq(r[t - x.long]);
    }
    let scored = rows.len();
    Ok(RollingReport {
        rows,
        scored,
        zero_pairs,
        short_mse: sa / scored as f64,
        long_mse: sb / scored as f64,
        qlike_delta: (zero_pairs == 0).then_some(diff / scored as f64),
    })
}
