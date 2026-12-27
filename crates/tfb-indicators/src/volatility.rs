use crate::{Error, Hlc, Result, averages::AtrSeed, nonempty, period, series};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use tfb_types::{finite, positive};

/// Winning component of true range. Ties favor the earlier variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Driver {
    /// High minus low.
    HighLow,
    /// Absolute gap from previous close to high.
    HighGap,
    /// Absolute gap from previous close to low.
    LowGap,
}
/// True range and the three candidates used to calculate it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RangePoint {
    /// Largest available distance.
    pub true_range: f64,
    /// Intrabar range.
    pub high_low: f64,
    /// Absolute high gap after the first bar.
    pub high_gap: Option<f64>,
    /// Absolute low gap after the first bar.
    pub low_gap: Option<f64>,
    /// Component selected by the tie rule.
    pub driver: Driver,
}

/// True range stream. The first bar uses only its high and low.
#[derive(Clone, Copy, Default, Debug)]
pub struct TrueRange {
    previous: Option<f64>,
}
impl TrueRange {
    /// Validate an observation and remember its close for the next gap.
    pub fn update(&mut self, row: Hlc) -> Result<RangePoint> {
        row.validate()?;
        let high_low = row.high - row.low;
        let high_gap = self.previous.map(|c| (row.high - c).abs());
        let low_gap = self.previous.map(|c| (row.low - c).abs());
        let (mut true_range, mut driver) = (high_low, Driver::HighLow);
        for (v, d) in [(high_gap, Driver::HighGap), (low_gap, Driver::LowGap)] {
            if let Some(v) = v {
                if v > true_range {
                    true_range = v;
                    driver = d;
                }
            }
        }
        finite("true_range", true_range)?;
        self.previous = Some(row.close);
        Ok(RangePoint {
            true_range,
            high_low,
            high_gap,
            low_gap,
            driver,
        })
    }
    /// Forget the last close.
    pub fn reset(&mut self) {
        self.previous = None;
    }
}
fn rows<T>(
    high: &[f64],
    low: &[f64],
    close: &[f64],
    mut update: impl FnMut(Hlc) -> Result<T>,
) -> Result<Vec<T>> {
    nonempty(close)?;
    if high.len() != close.len() || low.len() != close.len() {
        return Err(Error::new("hlc", "column lengths must match"));
    }
    (0..close.len())
        .map(|i| {
            update(Hlc {
                high: high[i],
                low: low[i],
                close: close[i],
            })
            .map_err(|e| e.at(i))
        })
        .collect()
}
/// True range over three nonempty, equal-length price columns.
pub fn true_range(high: &[f64], low: &[f64], close: &[f64]) -> Result<Vec<RangePoint>> {
    let mut state = TrueRange::default();
    rows(high, low, close, |x| state.update(x))
}
/// True range and Wilder average true range.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AtrPoint {
    /// Unsmoothed range.
    pub true_range: f64,
    /// Smoothed value, available after a full seed window.
    pub atr: Option<f64>,
}

/// Average true range with an arithmetic seed and Wilder recurrence.
#[derive(Debug, Clone, Copy)]
pub struct Atr {
    range: TrueRange,
    n: usize,
    average: AtrSeed,
}
impl Atr {
    /// Set the smoothing period, commonly 14.
    pub fn new(n: usize) -> Result<Self> {
        Ok(Self {
            range: TrueRange::default(),
            n: period(n)?,
            average: AtrSeed::default(),
        })
    }
    /// Advance the range and average atomically.
    pub fn update(&mut self, row: Hlc) -> Result<AtrPoint> {
        let mut next = *self;
        let true_range = next.range.update(row)?.true_range;
        let atr = next.average.update(true_range, self.n)?;
        *self = next;
        Ok(AtrPoint { true_range, atr })
    }
    /// Forget both the prior close and average.
    pub fn reset(&mut self) {
        self.range.reset();
        self.average = AtrSeed::default();
    }
}
/// Aligned ATR observations over three price columns.
pub fn atr(high: &[f64], low: &[f64], close: &[f64], n: usize) -> Result<Vec<AtrPoint>> {
    let mut state = Atr::new(n)?;
    rows(high, low, close, |x| state.update(x))
}
/// An aligned band observation. All components are absent during warm-up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BandPoint {
    /// Window mean.
    pub middle: Option<f64>,
    /// Population standard deviation.
    pub stddev: Option<f64>,
    /// Mean plus the scaled deviation.
    pub upper: Option<f64>,
    /// Mean minus the scaled deviation.
    pub lower: Option<f64>,
    /// Fractional location, undefined for zero width.
    pub percent_b: Option<f64>,
}

/// Two-pass population dispersion using the reference summation order.
#[derive(Clone, Debug)]
pub struct BollingerBands {
    n: usize,
    multiplier: f64,
    values: VecDeque<f64>,
}
impl BollingerBands {
    /// Set a positive window and multiplier, often 20 and 2.
    pub fn new(n: usize, multiplier: f64) -> Result<Self> {
        Ok(Self {
            n: period(n)?,
            multiplier: positive("multiplier", multiplier)?,
            values: VecDeque::new(),
        })
    }
    /// Consume a close. A complete window takes O(period) work and storage.
    pub fn update(&mut self, x: f64) -> Result<BandPoint> {
        finite("close", x)?;
        if self.values.len() < self.n - 1 {
            self.values.push_back(x);
            return Ok(BandPoint::default());
        }
        let skip = usize::from(self.values.len() == self.n);
        let window = self
            .values
            .iter()
            .skip(skip)
            .copied()
            .chain(std::iter::once(x));
        let m = finite("mean", window.clone().sum::<f64>() / self.n as f64)?;
        let sd = finite(
            "stddev",
            (window.map(|v| (v - m).powi(2)).sum::<f64>() / self.n as f64).sqrt(),
        )?;
        let upper = finite("upper", m + self.multiplier * sd)?;
        let lower = finite("lower", m - self.multiplier * sd)?;
        let width = finite("width", upper - lower)?;
        let percent_b = if width == 0. {
            None
        } else {
            Some(finite("percent_b", (x - lower) / width)?)
        };
        if skip == 1 {
            self.values.pop_front();
        }
        self.values.push_back(x);
        Ok(BandPoint {
            middle: Some(m),
            stddev: Some(sd),
            upper: Some(upper),
            lower: Some(lower),
            percent_b,
        })
    }
    /// Clear the rolling window.
    pub fn reset(&mut self) {
        self.values.clear();
    }
}
/// Bollinger Bands with population variance and an unclipped fractional %B.
pub fn bollinger_bands(close: &[f64], n: usize, multiplier: f64) -> Result<Vec<BandPoint>> {
    nonempty(close)?;
    let mut state = BollingerBands::new(n, multiplier)?;
    series(close, |x| state.update(x))
}
