use crate::{Error, Ohlc, Result, validate_bar};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use tfb_types::{finite, positive};
/// Context supplied by the caller, measured before the candidate pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trend {
    /// uptrend.
    Uptrend,
    /// downtrend.
    Downtrend,
    /// sideways.
    Sideways,
}

/// Close relative to open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Close above open.
    Bullish,
    /// Close below open.
    Bearish,
    /// Equal open and close.
    Neutral,
}

/// Why a candle pattern did or did not qualify.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PatternState {
    /// Fewer than five prior bars.
    Warmup,
    /// Shape and context agree.
    Matched,
    /// Geometry failed.
    NotMatched,
    /// Shape passed but trend did not.
    WrongContext,
}

/// Historical observations strictly before the pattern begins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Context {
    /// Absolute body widths in time order.
    pub prior_bodies: Vec<f64>,
    /// High minus low for the same candles.
    pub prior_ranges: Vec<f64>,
    /// Prior direction.
    pub trend_context: Trend,
    /// Strictly positive price increment.
    pub tick_size: f64,
}

/// Request for doji or hammer classification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SingleCandle {
    /// Candidate candle.
    pub current: Ohlc,
    /// History excluding this candle.
    #[serde(flatten)]
    pub context: Context,
}

/// Request for a two-candle pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandlePair {
    /// Earlier candle.
    pub first: Ohlc,
    /// Later candle.
    pub second: Ohlc,
    /// History excluding both candles.
    #[serde(flatten)]
    pub context: Context,
    /// Reported tolerance. Engulfing uses exact body bounds.
    pub price_tolerance_ticks: f64,
}

/// Pattern outcome and per-rule diagnostics. Scores are geometric ratios, not probabilities.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    /// Stable catalog identifier.
    pub topic_id: String,
    /// Human-readable name.
    pub pattern: String,
    /// Both geometry and required context passed.
    pub matched: bool,
    /// Classification or warm-up.
    pub state: PatternState,
    /// Direction of the last candle.
    pub direction: Direction,
    /// Supplied prior trend.
    pub trend_context: Trend,
    /// Required trend when applicable after warm-up.
    pub required_context: Option<Trend>,
    /// Absolute final body.
    pub body: f64,
    /// Distance above the final body.
    pub upper_shadow: f64,
    /// Distance below the final body.
    pub lower_shadow: f64,
    /// Final high minus low.
    pub range: f64,
    /// Median prior body size.
    pub body_scale: Option<f64>,
    /// Median prior range.
    pub range_scale: Option<f64>,
    /// Number used, capped at ten.
    pub history_count: usize,
    /// Raw pattern-specific ratio.
    pub geometry_score: f64,
    /// Named geometric checks.
    pub checks: BTreeMap<String, bool>,
    /// Failed rules in evaluation order.
    pub failed_checks: Vec<String>,
}

/// Additional prices once the historical scales are ready.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairBounds {
    /// Lower edge of the first body.
    pub first_body_low: f64,
    /// Upper edge of the first body.
    pub first_body_high: f64,
    /// Lower edge of the second body.
    pub second_body_low: f64,
    /// Upper edge of the second body.
    pub second_body_high: f64,
    /// Earlier high.
    pub first_high: f64,
    /// Later high.
    pub second_high: f64,
    /// Earlier low.
    pub first_low: f64,
    /// Later low.
    pub second_low: f64,
    /// Midpoint of the first body.
    pub midpoint: f64,
}

/// An engulfing result retains both bodies and the final candle diagnostics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Engulfing {
    /// Shared classification.
    #[serde(flatten)]
    pub pattern: Pattern,
    /// Direction of the first candle.
    pub first_direction: Direction,
    /// Direction of the second candle.
    pub second_direction: Direction,
    /// First body width.
    pub first_body: f64,
    /// Second body width.
    pub second_body: f64,
    /// Price units corresponding to the input tolerance.
    pub price_tolerance: f64,
    /// Edges and midpoint when ready.
    #[serde(flatten)]
    pub bounds: Option<PairBounds>,
}

struct Anatomy {
    lo: f64,
    hi: f64,
    body: f64,
    upper: f64,
    lower: f64,
    range: f64,
    direction: Direction,
}
impl Anatomy {
    fn new(c: Ohlc) -> Result<Self> {
        validate_bar(c)?;
        let lo = c.open.min(c.close);
        let hi = c.open.max(c.close);
        let direction = if c.close > c.open {
            Direction::Bullish
        } else if c.close < c.open {
            Direction::Bearish
        } else {
            Direction::Neutral
        };
        Ok(Self {
            lo,
            hi,
            body: hi - lo,
            upper: c.high - hi,
            lower: lo - c.low,
            range: finite("range", c.high - c.low)?,
            direction,
        })
    }
}
fn median(v: &[f64]) -> Result<f64> {
    let mut ordered = v[v.len().saturating_sub(10)..].to_vec();
    ordered.sort_by(f64::total_cmp);
    let mid = ordered.len() / 2;
    if ordered.len() % 2 == 1 {
        Ok(ordered[mid])
    } else {
        finite("median", (ordered[mid - 1] + ordered[mid]) / 2.)
    }
}
impl Context {
    /// Derive both scales from an ordered slice of prior OHLC observations.
    pub fn from_bars(bars: &[Ohlc], trend_context: Trend, tick_size: f64) -> Result<Self> {
        positive("tick_size", tick_size)?;
        let mut ctx = Self {
            prior_bodies: vec![],
            prior_ranges: vec![],
            trend_context,
            tick_size,
        };
        for (i, &c) in bars.iter().enumerate() {
            let a = Anatomy::new(c).map_err(|e| e.at(i))?;
            if i >= bars.len().saturating_sub(10) {
                ctx.prior_bodies.push(a.body);
                ctx.prior_ranges.push(a.range);
            }
        }
        Ok(ctx)
    }
    fn start(&self, id: &str, title: &str, a: &Anatomy) -> Result<Pattern> {
        positive("tick_size", self.tick_size)?;
        if self.prior_bodies.len() != self.prior_ranges.len() {
            return Err(Error::new("history", "body and range counts must match"));
        }
        for (i, (&body, &range)) in self.prior_bodies.iter().zip(&self.prior_ranges).enumerate() {
            if !body.is_finite() || !range.is_finite() || body < 0. || range < body {
                return Err(Error::new("history", "expected finite 0 <= body <= range").at(i));
            }
        }
        let n = self.prior_bodies.len().min(10);
        let mut result = Pattern {
            topic_id: id.into(),
            pattern: title.into(),
            matched: false,
            state: PatternState::Warmup,
            direction: a.direction,
            trend_context: self.trend_context,
            required_context: None,
            body: a.body,
            upper_shadow: a.upper,
            lower_shadow: a.lower,
            range: a.range,
            body_scale: None,
            range_scale: None,
            history_count: n,
            geometry_score: 0.,
            checks: BTreeMap::new(),
            failed_checks: vec![],
        };
        if n < 5 {
            result.checks.insert("minimum_history".into(), false);
            result.failed_checks.push("minimum_history".into());
        } else {
            result.body_scale = Some(median(&self.prior_bodies)?);
            result.range_scale = Some(median(&self.prior_ranges)?);
        }
        Ok(result)
    }
}
impl Pattern {
    fn decide(&mut self, trend: Option<Trend>, score: f64, checks: &[(&str, bool)]) -> Result<()> {
        self.required_context = trend;
        self.geometry_score = finite("geometry_score", score)?;
        for &(name, pass) in checks {
            self.checks.insert(name.into(), pass);
            if !pass {
                self.failed_checks.push(name.into());
            }
        }
        self.state = if !self.failed_checks.is_empty() {
            PatternState::NotMatched
        } else if trend.is_some_and(|v| v != self.trend_context) {
            PatternState::WrongContext
        } else {
            PatternState::Matched
        };
        self.matched = self.state == PatternState::Matched;
        Ok(())
    }
}
/// Classify a body no wider than 10% of the median historical range.
pub fn doji(input: &SingleCandle) -> Result<Pattern> {
    let a = Anatomy::new(input.current)?;
    let mut out = input.context.start("D06-F02-A01", "Doji", &a)?;
    if let Some(range) = out.range_scale {
        let limit = 0.1 * range;
        out.decide(
            None,
            1. - a.body / limit.max(input.context.tick_size),
            &[("near_zero_body", a.body <= limit)],
        )?;
    }
    Ok(out)
}
/// Check a compact body, long lower shadow and short upper shadow after a downtrend.
pub fn hammer(input: &SingleCandle) -> Result<Pattern> {
    let a = Anatomy::new(input.current)?;
    let mut out = input.context.start("D06-F02-A06", "Hammer", &a)?;
    if let Some(scale) = out.body_scale {
        let effective = a.body.max(input.context.tick_size);
        out.decide(
            Some(Trend::Downtrend),
            a.lower / effective,
            &[
                ("compact_body", a.body <= 0.75 * scale),
                ("long_lower_shadow", a.lower >= 2. * effective),
                ("short_upper_shadow", a.upper <= 0.25 * effective),
                (
                    "body_near_high",
                    a.upper <= 0.25 * a.range.max(input.context.tick_size),
                ),
            ],
        )?;
    }
    Ok(out)
}
/// Detect a bullish body engulfing a bearish body in a downtrend.
pub fn bullish_engulfing(input: &CandlePair) -> Result<Engulfing> {
    engulf(input, true)
}
/// Detect a bearish body engulfing a bullish body in an uptrend.
pub fn bearish_engulfing(input: &CandlePair) -> Result<Engulfing> {
    engulf(input, false)
}
fn engulf(x: &CandlePair, bull: bool) -> Result<Engulfing> {
    use Direction::*;
    let a = Anatomy::new(x.first)?;
    let b = Anatomy::new(x.second)?;
    let (id, title, trend, checks) = if bull {
        (
            "D06-F03-A01",
            "Bullish Engulfing",
            Trend::Downtrend,
            [
                ("first_bearish", a.direction == Bearish),
                ("second_bullish", b.direction == Bullish),
            ],
        )
    } else {
        (
            "D06-F03-A02",
            "Bearish Engulfing",
            Trend::Uptrend,
            [
                ("first_bullish", a.direction == Bullish),
                ("second_bearish", b.direction == Bearish),
            ],
        )
    };
    let mut pattern = x.context.start(id, title, &b)?;
    if finite("price_tolerance_ticks", x.price_tolerance_ticks)? < 0. {
        return Err(Error::new("price_tolerance_ticks", "must be nonnegative"));
    }
    let price_tolerance = finite(
        "price_tolerance",
        x.context.tick_size * x.price_tolerance_ticks,
    )?;
    let bounds = if pattern.body_scale.is_some() {
        pattern.decide(
            Some(trend),
            b.body / a.body.max(x.context.tick_size),
            &[
                checks[0],
                checks[1],
                ("lower_end_engulfed", b.lo <= a.lo),
                ("upper_end_engulfed", b.hi >= a.hi),
                ("strictly_larger_body", b.body > a.body),
            ],
        )?;
        Some(PairBounds {
            first_body_low: a.lo,
            first_body_high: a.hi,
            second_body_low: b.lo,
            second_body_high: b.hi,
            first_high: x.first.high,
            second_high: x.second.high,
            first_low: x.first.low,
            second_low: x.second.low,
            midpoint: finite("midpoint", (x.first.open + x.first.close) / 2.)?,
        })
    } else {
        None
    };
    Ok(Engulfing {
        pattern,
        first_direction: a.direction,
        second_direction: b.direction,
        first_body: a.body,
        second_body: b.body,
        price_tolerance,
        bounds,
    })
}
/// All four checks as of the final candle.
#[derive(Debug, Clone, PartialEq)]
pub struct CandleScan {
    /// Single candle doji.
    pub doji: Pattern,
    /// Single candle hammer.
    pub hammer: Pattern,
    /// Bullish pair after two observations.
    pub bullish: Option<Engulfing>,
    /// Bearish pair after two observations.
    pub bearish: Option<Engulfing>,
}

/// Incremental detector with bounded history. Supply the trend immediately before each bar.
/// Pair checks use the trend supplied before the first member of the pair.
#[derive(Debug, Clone)]
pub struct CandleScanner {
    tick: f64,
    bars: VecDeque<(Ohlc, Trend)>,
}
impl CandleScanner {
    /// Configure the tick size used by all pattern calculations.
    pub fn new(tick: f64) -> Result<Self> {
        Ok(Self {
            tick: positive("tick_size", tick)?,
            bars: VecDeque::new(),
        })
    }
    /// Evaluate one closed candle before retaining it. No state change on error.
    pub fn update(&mut self, current: Ohlc, trend: Trend) -> Result<CandleScan> {
        let history: Vec<_> = self.bars.iter().map(|v| v.0).collect();
        let input = SingleCandle {
            current,
            context: Context::from_bars(&history, trend, self.tick)?,
        };
        let mut result = CandleScan {
            doji: doji(&input)?,
            hammer: hammer(&input)?,
            bullish: None,
            bearish: None,
        };
        if let Some(&(first, previous)) = self.bars.back() {
            let pair = CandlePair {
                first,
                second: current,
                context: Context::from_bars(&history[..history.len() - 1], previous, self.tick)?,
                price_tolerance_ticks: 0.,
            };
            result.bullish = Some(bullish_engulfing(&pair)?);
            result.bearish = Some(bearish_engulfing(&pair)?);
        }
        if self.bars.len() == 11 {
            self.bars.pop_front();
        }
        self.bars.push_back((current, trend));
        Ok(result)
    }
    /// Clear all historical inputs.
    pub fn reset(&mut self) {
        self.bars.clear()
    }
}
/// Evaluate the four candle patterns over a time-ordered series with prior trends.
pub fn scan_candles(rows: &[(Ohlc, Trend)], tick: f64) -> Result<Vec<CandleScan>> {
    let mut state = CandleScanner::new(tick)?;
    rows.iter()
        .enumerate()
        .map(|(i, &(bar, trend))| state.update(bar, trend).map_err(|e| e.at(i)))
        .collect()
}
