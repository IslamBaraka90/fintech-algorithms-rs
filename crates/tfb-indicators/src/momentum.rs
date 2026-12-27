use crate::{Ema, Error, Result, nonempty, period, series};
use serde::{Deserialize, Serialize};
use tfb_types::finite;

/// Which parts of the MACD calculation have finished warming up.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MacdStatus {
    /// At least one price average is missing.
    WarmingPriceEmas,
    /// MACD exists and its signal average is still seeding.
    WarmingSignal,
    /// All components are available.
    Ready,
}
/// One moving average convergence divergence observation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacdPoint {
    /// Zero-based input index.
    pub index: usize,
    /// Original observation.
    pub value: f64,
    /// Short exponential average.
    pub fast_ema: Option<f64>,
    /// Long exponential average.
    pub slow_ema: Option<f64>,
    /// Fast minus slow.
    pub macd: Option<f64>,
    /// EMA of available spreads.
    pub signal: Option<f64>,
    /// Spread minus signal.
    pub histogram: Option<f64>,
    /// Readiness of this observation.
    pub status: MacdStatus,
}

/// Streaming MACD. Defaults to 12, 26 and 9 observations.
#[derive(Debug, Clone, Copy)]
pub struct Macd {
    fast: Ema,
    slow: Ema,
    signal: Ema,
    index: usize,
}
impl Default for Macd {
    fn default() -> Self {
        Self::new(12, 26, 9).expect("valid default spans")
    }
}
impl Macd {
    /// Require positive spans with `fast < slow`.
    pub fn new(fast: usize, slow: usize, signal: usize) -> Result<Self> {
        if fast >= slow {
            return Err(Error::new("fast", "must be smaller than slow"));
        }
        Ok(Self {
            fast: Ema::new(fast)?,
            slow: Ema::new(slow)?,
            signal: Ema::new(signal)?,
            index: 0,
        })
    }
    /// Advance price averages and feed only available spreads to the signal.
    pub fn update(&mut self, value: f64) -> Result<MacdPoint> {
        let mut next = *self;
        let fast_ema = next.fast.update(value)?;
        let slow_ema = next.slow.update(value)?;
        let macd = fast_ema.zip(slow_ema).map(|(f, s)| f - s);
        let signal = match macd {
            Some(v) => next.signal.update(v)?,
            None => None,
        };
        let histogram = macd
            .zip(signal)
            .map(|(m, s)| finite("histogram", m - s))
            .transpose()?;
        let status = if macd.is_none() {
            MacdStatus::WarmingPriceEmas
        } else if signal.is_none() {
            MacdStatus::WarmingSignal
        } else {
            MacdStatus::Ready
        };
        let index = self.index;
        next.index += 1;
        *self = next;
        Ok(MacdPoint {
            index,
            value,
            fast_ema,
            slow_ema,
            macd,
            signal,
            histogram,
            status,
        })
    }
    /// Start the three averages and input index over.
    pub fn reset(&mut self) {
        self.fast.reset();
        self.slow.reset();
        self.signal.reset();
        self.index = 0;
    }
}
/// MACD for explicit fast, slow and signal spans.
pub fn macd(values: &[f64], fast: usize, slow: usize, signal: usize) -> Result<Vec<MacdPoint>> {
    let mut state = Macd::new(fast, slow, signal)?;
    series(values, |x| state.update(x))
}

/// Relative Strength Index with Wilder-smoothed gains and losses.
#[derive(Debug, Clone, Copy)]
pub struct Rsi {
    n: usize,
    previous: Option<f64>,
    count: usize,
    gain: f64,
    loss: f64,
}
impl Rsi {
    /// Count changes, so the first output needs `period + 1` prices.
    pub fn new(n: usize) -> Result<Self> {
        Ok(Self {
            n: period(n)?,
            previous: None,
            count: 0,
            gain: 0.,
            loss: 0.,
        })
    }
    /// Consume a close. A fully flat seed produces 50.
    pub fn update(&mut self, x: f64) -> Result<Option<f64>> {
        finite("close", x)?;
        let Some(prev) = self.previous else {
            self.previous = Some(x);
            return Ok(None);
        };
        let d = finite("change", x - prev)?;
        let n = self.n as f64;
        let smooth = |old: f64, change: f64| -> Result<f64> {
            let add = change.max(0.);
            let total = if self.count < self.n {
                old + add
            } else {
                old * (n - 1.) + add
            };
            let total = finite("average", total)?;
            Ok(if self.count < self.n - 1 {
                total
            } else {
                total / n
            })
        };
        let gain = smooth(self.gain, d)?;
        let loss = smooth(self.loss, -d)?;
        self.gain = gain;
        self.loss = loss;
        self.previous = Some(x);
        if self.count < self.n {
            self.count += 1;
        }
        if self.count < self.n {
            return Ok(None);
        }
        Ok(Some(if loss == 0. {
            if gain == 0. { 50. } else { 100. }
        } else if gain == 0. {
            0.
        } else {
            100. - 100. / (1. + gain / loss)
        }))
    }
    /// Forget the previous close and both smoothed averages.
    pub fn reset(&mut self) {
        self.previous = None;
        self.count = 0;
        self.gain = 0.;
        self.loss = 0.;
    }
}
/// Aligned RSI values for a nonempty sequence of closes. A common period is 14.
pub fn rsi(close: &[f64], n: usize) -> Result<Vec<Option<f64>>> {
    nonempty(close)?;
    let mut state = Rsi::new(n)?;
    series(close, |x| state.update(x))
}
