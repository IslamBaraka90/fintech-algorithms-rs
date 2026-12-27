use crate::{Error, Result, period, series};
use std::collections::VecDeque;
use tfb_types::{finite, positive};

/// Rolling simple average. Stores at most one window.
#[derive(Clone, Debug)]
pub struct Sma {
    window: usize,
    values: VecDeque<f64>,
    sum: f64,
}
impl Sma {
    /// Start with an empty positive-length window.
    pub fn new(window: usize) -> Result<Self> {
        Ok(Self {
            window: period(window)?,
            values: VecDeque::new(),
            sum: 0.,
        })
    }
    /// Consume one finite observation, returning `None` before the first complete window.
    pub fn update(&mut self, x: f64) -> Result<Option<f64>> {
        let mut next = finite("sum", self.sum + finite("value", x)?)?;
        if self.values.len() == self.window {
            next = finite("sum", next - self.values[0])?;
            self.values.pop_front();
        }
        self.values.push_back(x);
        self.sum = next;
        if self.values.len() < self.window {
            return Ok(None);
        }
        Ok(Some(self.sum / self.window as f64))
    }
    /// Drop history while preserving the window length.
    pub fn reset(&mut self) {
        self.values.clear();
        self.sum = 0.;
    }
}
/// Trailing simple moving average, aligned with the input.
pub fn sma(values: &[f64], window: usize) -> Result<Vec<Option<f64>>> {
    let mut state = Sma::new(window)?;
    series(values, |v| state.update(v))
}

#[derive(Clone, Copy, Debug, Default)]
struct Seed {
    sum: f64,
    count: usize,
    last: Option<f64>,
}
impl Seed {
    fn step(&mut self, x: f64, n: usize, alpha: Option<f64>) -> Result<Option<f64>> {
        finite("value", x)?;
        if let Some(old) = self.last {
            let delta = x - old;
            let correction = match alpha {
                Some(k) => delta * k,
                None => delta / n as f64,
            };
            self.last = Some(finite("average", old + correction)?);
        } else {
            self.sum = finite("seed", self.sum + x)?;
            self.count += 1;
            if self.count == n {
                self.last = Some(self.sum / n as f64);
            }
        }
        Ok(self.last)
    }
}

/// EMA weight `2 / (span + 1)`.
pub fn alpha_from_span(span: usize) -> Result<f64> {
    Ok(2. / (period(span)? as f64 + 1.))
}

/// Exponential moving average with weight 2 / (span + 1).
#[derive(Debug, Clone, Copy)]
pub struct Ema {
    n: usize,
    alpha: f64,
    state: Seed,
}
impl Ema {
    /// Create an unseeded average with a positive period.
    pub fn new(n: usize) -> Result<Self> {
        Ok(Self {
            n: period(n)?,
            alpha: alpha_from_span(n)?,
            state: Seed::default(),
        })
    }
    /// Seed with a simple average, then apply the recursive update.
    pub fn update(&mut self, x: f64) -> Result<Option<f64>> {
        self.state.step(x, self.n, Some(self.alpha))
    }
    /// Clear the seed and prior value.
    pub fn reset(&mut self) {
        self.state = Seed::default();
    }
}
/// Exponential moving average with a simple-average seed.
pub fn ema(values: &[f64], n: usize) -> Result<Vec<Option<f64>>> {
    let mut state = Ema::new(n)?;
    series(values, |x| state.update(x))
}

/// Wilder smoothed moving average with weight 1 / period.
#[derive(Debug, Clone, Copy)]
pub struct Rma {
    n: usize,
    alpha: f64,
    state: Seed,
}
impl Rma {
    /// Create an unseeded average with a positive period.
    pub fn new(n: usize) -> Result<Self> {
        Ok(Self {
            n: period(n)?,
            alpha: 1. / n as f64,
            state: Seed::default(),
        })
    }
    /// Seed with a simple average, then apply the recursive update.
    pub fn update(&mut self, x: f64) -> Result<Option<f64>> {
        self.state.step(x, self.n, Some(self.alpha))
    }
    /// Clear the seed and prior value.
    pub fn reset(&mut self) {
        self.state = Seed::default();
    }
}
/// Wilder moving average with a simple-average seed.
pub fn rma(values: &[f64], n: usize) -> Result<Vec<Option<f64>>> {
    let mut state = Rma::new(n)?;
    series(values, |x| state.update(x))
}

/// Normalized exponential weights from the first observation, without a warm-up.
pub fn adjusted_ema(values: &[f64], span: usize) -> Result<Vec<f64>> {
    let decay = 1. - alpha_from_span(span)?;
    let (mut sum, mut weight) = (0., 0.);
    series(values, |x| {
        sum = finite("weighted_sum", finite("value", x)? + decay * sum)?;
        weight = 1. + decay * weight;
        Ok(sum / weight)
    })
}
/// EMA for irregular observations. The initial elapsed interval is zero.
/// Each later interval and the half-life must be positive and share the same unit.
pub fn time_aware_ema(values: &[f64], elapsed: &[f64], half_life: f64) -> Result<Vec<f64>> {
    positive("half_life", half_life)?;
    if elapsed.len() != values.len() {
        return Err(Error::new("elapsed", "length must match values"));
    }
    if elapsed.first().is_some_and(|x| *x != 0.) {
        return Err(Error::new("elapsed", "must start at zero"));
    }
    let mut last = 0.;
    values
        .iter()
        .zip(elapsed)
        .enumerate()
        .map(|(i, (&x, &dt))| {
            finite("value", x).map_err(|e| e.at(i))?;
            if i == 0 {
                last = x;
            } else {
                positive("elapsed", dt).map_err(|e| e.at(i))?;
                let alpha = 1. - (-std::f64::consts::LN_2 * dt / half_life).exp();
                last = finite("ema", last + alpha * (x - last)).map_err(|e| e.at(i))?;
            }
            Ok(last)
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AtrSeed(Seed);
impl AtrSeed {
    pub(crate) fn update(&mut self, x: f64, n: usize) -> Result<Option<f64>> {
        self.0.step(x, n, None)
    }
}
