use crate::{Error, Ohlc, Result, check_time, validate_bar};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use tfb_types::{finite, positive};
fn basis() -> String {
    "synthetic-unadjusted".into()
}
/// A price bar on a consistent adjustment basis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LevelBar {
    /// Sortable time label.
    pub timestamp: String,
    /// Open, high, low and close.
    #[serde(flatten)]
    pub prices: Ohlc,
    /// Nonnegative quantity.
    pub volume: f64,
    /// One series-wide price convention.
    #[serde(default = "basis")]
    pub basis: String,
    /// Optional positive comparison value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub benchmark: Option<f64>,
}

/// Rolling window settings, preserving additional reference metadata.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct LevelParameters {
    /// At least two previous observations. Omission selects 20.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period: Option<usize>,
    /// Other parameters passed through unchanged.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Input for the complete rolling levels report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LevelInput {
    /// Chronological observations.
    pub bars: Vec<LevelBar>,
    /// Window length and metadata.
    #[serde(default)]
    pub parameters: LevelParameters,
}

/// Levels known immediately before the current bar.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Levels {
    /// Minimum prior low.
    pub support: Option<f64>,
    /// Maximum prior high.
    pub resistance: Option<f64>,
}

/// Output columns aligned with the input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LevelSeries {
    /// Minimum prior lows.
    pub support: Vec<Option<f64>>,
    /// Maximum prior highs.
    pub resistance: Vec<Option<f64>>,
}

/// Observation count and time convention.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LevelDiagnostics {
    /// Always true for this calculation.
    pub causal: bool,
    /// Number of supplied bars.
    pub input_count: usize,
}

/// Whether the last observation has sufficient history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Readiness {
    /// waiting.
    Waiting,
    /// calculated.
    Calculated,
}

/// Rolling levels and reference metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LevelReport {
    /// Catalog ID.
    pub topic_id: String,
    /// Catalog title.
    pub title: String,
    /// Latest observation status.
    pub state: Readiness,
    /// Whether the window is complete.
    pub ready: bool,
    /// First ready position.
    pub ready_at: Option<usize>,
    /// Both aligned columns.
    pub series: LevelSeries,
    /// Last pair.
    pub latest: Levels,
    /// Supplied configuration.
    pub parameters: LevelParameters,
    /// Causal interpretation.
    pub diagnostics: LevelDiagnostics,
}

/// Rolling minima and maxima using monotonic queues. O(period) space and amortized O(1) work.
#[derive(Clone, Debug)]
pub struct RollingLevels {
    period: usize,
    count: usize,
    last: Option<(String, String)>,
    lows: VecDeque<(usize, f64)>,
    highs: VecDeque<(usize, f64)>,
}
impl RollingLevels {
    /// Require a window of at least two bars.
    pub fn new(period: usize) -> Result<Self> {
        if period < 2 {
            return Err(Error::new("period", "must be at least two"));
        }
        Ok(Self {
            period,
            count: 0,
            last: None,
            lows: VecDeque::new(),
            highs: VecDeque::new(),
        })
    }
    /// Read prior levels before inserting the current extremes. Invalid bars leave state unchanged.
    pub fn update(&mut self, bar: &LevelBar) -> Result<Levels> {
        check_time(self.last.as_ref().map(|v| v.0.as_str()), &bar.timestamp)?;
        if self.last.as_ref().is_some_and(|v| v.1 != bar.basis) {
            return Err(Error::new("basis", "mixed price bases"));
        }
        validate_bar(bar.prices)?;
        if finite("volume", bar.volume)? < 0. {
            return Err(Error::new("volume", "must be nonnegative"));
        }
        if let Some(x) = bar.benchmark {
            positive("benchmark", x)?;
        }
        let mut levels = Levels::default();
        if self.count >= self.period {
            levels.support = self.lows.front().map(|v| v.1);
            levels.resistance = self.highs.front().map(|v| v.1);
            for q in [&mut self.lows, &mut self.highs] {
                if q.front().is_some_and(|v| v.0 <= self.count - self.period) {
                    q.pop_front();
                }
            }
        }
        while self.lows.back().is_some_and(|v| v.1 >= bar.prices.low) {
            self.lows.pop_back();
        }
        while self.highs.back().is_some_and(|v| v.1 <= bar.prices.high) {
            self.highs.pop_back();
        }
        self.lows.push_back((self.count, bar.prices.low));
        self.highs.push_back((self.count, bar.prices.high));
        self.last = Some((bar.timestamp.clone(), bar.basis.clone()));
        self.count += 1;
        Ok(levels)
    }
    /// Forget timestamps, price basis and queues.
    pub fn reset(&mut self) {
        self.last = None;
        self.lows.clear();
        self.highs.clear();
        self.count = 0;
    }
}
/// Compute support and resistance over the preceding period, excluding the current bar.
pub fn rolling_support_and_resistance(input: &LevelInput) -> Result<LevelReport> {
    let n = input.bars.len();
    if n == 0 {
        return Err(Error::new("bars", "empty input"));
    }
    let period = input.parameters.period.unwrap_or(20);
    let mut state = RollingLevels::new(period)?;
    let mut series = LevelSeries {
        support: Vec::with_capacity(n),
        resistance: Vec::with_capacity(n),
    };
    let mut latest = Levels::default();
    for (i, b) in input.bars.iter().enumerate() {
        latest = state.update(b).map_err(|e| e.at(i))?;
        series.support.push(latest.support);
        series.resistance.push(latest.resistance);
    }
    let ready = n > period;
    Ok(LevelReport {
        topic_id: "D08-F01-A10".into(),
        title: "Rolling Support and Resistance".into(),
        state: if ready {
            Readiness::Calculated
        } else {
            Readiness::Waiting
        },
        ready,
        ready_at: ready.then_some(period),
        series,
        latest,
        parameters: input.parameters.clone(),
        diagnostics: LevelDiagnostics {
            causal: true,
            input_count: n,
        },
    })
}
