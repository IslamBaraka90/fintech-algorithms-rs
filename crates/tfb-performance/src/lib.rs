#![doc = include_str!("../README.md")]
use serde::{Deserialize, Serialize};
use tfb_types::{Error, Result, finite, positive};

/// Inputs shared by the D00-F02 lessons. Use [ReturnInput::new] or [ReturnInput::holding].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnInput {
    /// Positive starting value.
    pub start_value: f64,
    /// Positive end value. The holding-period calculation uses the return path instead.
    #[serde(default = "one")]
    pub end_value: f64,
    /// Decimal changes for the holding period.
    #[serde(default)]
    pub returns: Vec<f64>,
    /// Nonnegative lesson parameter, checked for compatibility.
    #[serde(default)]
    pub principal: f64,
    /// Lesson rate, strictly greater than -1.
    #[serde(default)]
    pub rate: f64,
    /// Nonnegative lesson period count.
    #[serde(default)]
    pub periods: f64,
}

fn one() -> f64 {
    1.0
}
impl ReturnInput {
    /// Construct an endpoint comparison.
    pub fn new(start_value: f64, end_value: f64) -> Self {
        Self {
            start_value,
            end_value,
            returns: vec![],
            principal: 0.,
            rate: 0.,
            periods: 0.,
        }
    }
    /// Construct a compounding problem without requiring a precomputed ending value.
    pub fn holding(start_value: f64, returns: Vec<f64>) -> Self {
        Self {
            returns,
            ..Self::new(start_value, start_value)
        }
    }
    fn check(&self) -> Result<()> {
        positive("startValue", self.start_value)?;
        positive("endValue", self.end_value)?;
        for (key, x) in [("principal", self.principal), ("periods", self.periods)] {
            if finite(key, x)? < 0. {
                return Err(Error::new(key, "must be nonnegative"));
            }
        }
        if finite("rate", self.rate)? <= -1. {
            return Err(Error::new("rate", "must exceed -1"));
        }
        Ok(())
    }
}
/// Two representations of the same change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimpleReturn {
    /// Fractional change.
    pub simple_return: f64,
    /// Percentage points, e.g. 12.5 for a 12.5% gain.
    pub percentage_return: f64,
}

/// D00-F02-A06. Divide the ending value by the starting value and subtract one.
pub fn simple_return(input: &ReturnInput) -> Result<SimpleReturn> {
    input.check()?;
    let r = finite("simpleReturn", input.end_value / input.start_value - 1.)?;
    Ok(SimpleReturn {
        simple_return: r,
        percentage_return: finite("percentageReturn", 100. * r)?,
    })
}
/// Result of compounding a sequence of decimal returns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HoldingPeriod {
    /// Product of one plus each return.
    pub growth_factor: f64,
    /// Growth factor minus one.
    pub cumulative_return: f64,
    /// Starting value multiplied by the growth factor.
    pub ending_value: f64,
}

/// D00-F02-A08. Require at least one observation. Reject returns at or below -100%.
pub fn holding_period_return(input: &ReturnInput) -> Result<HoldingPeriod> {
    input.check()?;
    if input.returns.is_empty() {
        return Err(Error::new("returns", "expected a nonempty slice"));
    }
    let mut g = 1.;
    for (i, &r) in input.returns.iter().enumerate() {
        if !r.is_finite() || r <= -1. {
            return Err(Error::new("returns", "must be finite and exceed -1").at(i));
        }
        g = positive("growthFactor", g * (1. + r)).map_err(|e| e.at(i))?;
    }
    Ok(HoldingPeriod {
        growth_factor: g,
        cumulative_return: g - 1.,
        ending_value: positive("endingValue", input.start_value * g)?,
    })
}

/// Aligned D00-F11 inputs. Use [sample_volatility] or [drawdown_path] for an unpaired return series.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RiskInput {
    /// Periodic simple returns as fractions.
    pub returns: Vec<f64>,
    /// Finite parallel observations, checked only for compatibility.
    pub benchmark: Vec<f64>,
    /// Number of periods per year, strictly positive.
    pub frequency: f64,
}

impl RiskInput {
    fn check(&self) -> Result<()> {
        if self.returns.len() < 2 || self.returns.len() != self.benchmark.len() {
            return Err(Error::new(
                "benchmark",
                "expected at least two aligned returns",
            ));
        }
        positive("frequency", self.frequency)?;
        for (i, &x) in self.benchmark.iter().enumerate() {
            finite("benchmark", x).map_err(|e| e.at(i))?;
        }
        Ok(())
    }
}
/// Sample standard deviations in decimal units.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Volatility {
    /// Sample standard deviation of the periodic returns.
    pub periodic_volatility: f64,
    /// Periodic deviation scaled by the square root of frequency.
    pub annualized_volatility: f64,
}

/// D00-F11-A01. Check lesson alignment and calculate sample volatility.
pub fn volatility(input: &RiskInput) -> Result<Volatility> {
    input.check()?;
    sample_volatility(&input.returns, input.frequency)
}
/// Two passes over at least two returns. Uses the sample divisor `n - 1`.
pub fn sample_volatility(returns: &[f64], frequency: f64) -> Result<Volatility> {
    positive("frequency", frequency)?;
    if returns.len() < 2 {
        return Err(Error::new(
            "returns",
            "sample volatility requires at least two periods",
        ));
    }
    let mut total = 0.;
    for (i, &x) in returns.iter().enumerate() {
        total += finite("returns", x).map_err(|e| e.at(i))?;
    }
    let mean = total / returns.len() as f64;
    let squares = returns.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>();
    let v = finite(
        "periodicVolatility",
        (squares / (returns.len() - 1) as f64).sqrt(),
    )?;
    Ok(Volatility {
        periodic_volatility: v,
        annualized_volatility: finite("annualizedVolatility", v * frequency.sqrt())?,
    })
}
/// Underwater path from a starting wealth of one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Drawdown {
    /// One relative decline per observation, zero at a high.
    pub drawdowns: Vec<f64>,
    /// Most negative observation, or zero.
    pub maximum_drawdown: f64,
    /// Product of all growth factors.
    pub ending_wealth: f64,
}

/// D00-F11-A03. Keep the initial capital in the high-water mark.
pub fn drawdown(input: &RiskInput) -> Result<Drawdown> {
    input.check()?;
    drawdown_path(&input.returns)
}
/// Calculate one or more periodic drawdowns. As in D00-F11-A03 a total loss leaves wealth at zero.
pub fn drawdown_path(returns: &[f64]) -> Result<Drawdown> {
    if returns.is_empty() {
        return Err(Error::new("returns", "expected a nonempty slice"));
    }
    let mut stream = DrawdownStream::default();
    let drawdowns = returns
        .iter()
        .enumerate()
        .map(|(i, &x)| stream.update(x).map_err(|e| e.at(i)))
        .collect::<Result<_>>()?;
    Ok(Drawdown {
        drawdowns,
        maximum_drawdown: stream.worst,
        ending_wealth: stream.wealth,
    })
}
/// Constant-space incremental return path. Rejected observations do not advance it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawdownStream {
    wealth: f64,
    peak: f64,
    worst: f64,
}
impl Default for DrawdownStream {
    fn default() -> Self {
        Self {
            wealth: 1.,
            peak: 1.,
            worst: 0.,
        }
    }
}
impl DrawdownStream {
    /// Compound a periodic return and report the current signed decline.
    pub fn update(&mut self, r: f64) -> Result<f64> {
        let wealth = finite("wealth", self.wealth * (1. + finite("returns", r)?))?;
        let peak = self.peak.max(wealth);
        let d = wealth / peak - 1.;
        self.wealth = wealth;
        self.peak = peak;
        self.worst = self.worst.min(d);
        Ok(d)
    }
    /// Largest decline since the last reset.
    pub fn maximum_drawdown(&self) -> f64 {
        self.worst
    }
    /// Current value of one initial unit.
    pub fn wealth(&self) -> f64 {
        self.wealth
    }
    /// Start over at unit wealth.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
/// Worst episode in a series of observed equity values, using zero-based indices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Decline {
    /// Signed decline or zero.
    pub depth: f64,
    /// First observation of the associated peak.
    pub peak: usize,
    /// First observation of the deepest decline.
    pub trough: usize,
    /// First subsequent return to that peak, or the initial index for a flat or rising path.
    pub recovery: Option<usize>,
}

fn equity_check(equity: &[f64]) -> Result<()> {
    if equity.is_empty() {
        return Err(Error::new("equity", "include the starting value"));
    }
    positive("equity", equity[0]).map_err(|e| e.at(0))?;
    for (i, &value) in equity.iter().enumerate().skip(1) {
        if finite("equity", value).map_err(|e| e.at(i))? < 0. {
            return Err(Error::new("equity", "expected nonnegative balances").at(i));
        }
    }
    Ok(())
}
/// Change from the first equity observation to the last, assuming no external flows.
pub fn cumulative_return(equity: &[f64]) -> Result<f64> {
    equity_check(equity)?;
    finite("return", equity[equity.len() - 1] / equity[0] - 1.)
}
/// Locate the first deepest decline and first recovery in a nonnegative equity curve.
pub fn worst_decline(equity: &[f64]) -> Result<Decline> {
    equity_check(equity)?;
    let mut d = Decline {
        depth: 0.,
        peak: 0,
        trough: 0,
        recovery: Some(0),
    };
    let mut peak = 0;
    for (i, &value) in equity.iter().enumerate().skip(1) {
        if value > equity[peak] {
            peak = i;
        }
        let depth = value / equity[peak] - 1.;
        if depth < d.depth {
            d = Decline {
                depth,
                peak,
                trough: i,
                recovery: None,
            };
        } else if d.recovery.is_none() && value >= equity[d.peak] {
            d.recovery = Some(i);
        }
    }
    Ok(d)
}
/// Signed maximum drawdown of an equity curve including its initial value.
pub fn maximum_drawdown(equity: &[f64]) -> Result<f64> {
    Ok(worst_decline(equity)?.depth)
}
