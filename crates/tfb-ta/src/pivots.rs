use crate::{Error, Hlc, Result, check_time};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use tfb_types::finite;
/// OHLC extrema and close for an ordered time label.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PivotBar {
    /// Nonempty timestamp in sortable format.
    pub timestamp: String,
    /// High, low and close.
    #[serde(flatten)]
    pub prices: Hlc,
}

/// Type of local extreme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PivotKind {
    /// high.
    High,
    /// low.
    Low,
}

/// An extreme that becomes known only after its right span.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pivot {
    /// High or low.
    pub kind: PivotKind,
    /// Index of the extreme.
    pub event_index: usize,
    /// First index at which it can be confirmed.
    pub confirmation_index: usize,
    /// Extreme price.
    pub price: f64,
    /// Gap to the closest competing extreme.
    pub separation: f64,
    /// Number of subsequent bars required.
    pub latency: usize,
}

impl Pivot {
    /// Resolve the event and confirmation timestamps from the original input.
    pub fn times<'a>(&self, bars: &'a [PivotBar]) -> Option<(&'a str, &'a str)> {
        Some((
            &bars.get(self.event_index)?.timestamp,
            &bars.get(self.confirmation_index)?.timestamp,
        ))
    }
}
/// Causal pivot stream. Equal adjacent highs or lows favor the first occurrence.
#[derive(Debug, Clone)]
pub struct PivotDetector {
    left: usize,
    right: usize,
    width: usize,
    min: f64,
    count: usize,
    window: VecDeque<PivotBar>,
}
impl PivotDetector {
    /// Spans must be positive. Separation is an absolute, nonnegative price distance.
    pub fn new(left: usize, right: usize, min: f64) -> Result<Self> {
        if left == 0 || right == 0 || finite("min_separation", min)? < 0. {
            return Err(Error::new("pivot", "invalid spans or separation"));
        }
        let width = left
            .checked_add(right)
            .and_then(|n| n.checked_add(1))
            .ok_or(Error::new("span", "window length overflow"))?;
        Ok(Self {
            left,
            right,
            width,
            min,
            count: 0,
            window: VecDeque::new(),
        })
    }
    /// Emit only newly confirmed events. A wide outside bar can produce two, high first.
    pub fn update(&mut self, bar: &PivotBar) -> Result<Vec<Pivot>> {
        bar.prices.validate()?;
        check_time(
            self.window.back().map(|b| b.timestamp.as_str()),
            &bar.timestamp,
        )?;
        let mut events = vec![];
        if self.window.len() == self.width - 1 {
            let candidate = self.window[self.left].prices;
            let extremes = |pair: (f64, f64), b: &PivotBar| {
                (pair.0.max(b.prices.high), pair.1.min(b.prices.low))
            };
            let init = (f64::NEG_INFINITY, f64::INFINITY);
            let (lh, ll) = self.window.iter().take(self.left).fold(init, extremes);
            let (rh, rl) = self
                .window
                .iter()
                .skip(self.left + 1)
                .chain(std::iter::once(bar))
                .fold(init, extremes);
            for (kind, price, qualifies, margin) in [
                (
                    PivotKind::High,
                    candidate.high,
                    candidate.high > lh && candidate.high >= rh,
                    candidate.high - lh.max(rh),
                ),
                (
                    PivotKind::Low,
                    candidate.low,
                    candidate.low < ll && candidate.low <= rl,
                    ll.min(rl) - candidate.low,
                ),
            ] {
                if qualifies && margin + 1e-12 >= self.min {
                    events.push(Pivot {
                        kind,
                        event_index: self.count - self.right,
                        confirmation_index: self.count,
                        price,
                        separation: finite("separation", margin)?,
                        latency: self.right,
                    });
                }
            }
            self.window.pop_front();
        }
        self.window.push_back(bar.clone());
        self.count += 1;
        Ok(events)
    }
    /// Clear the price window and restart indices at zero.
    pub fn reset(&mut self) {
        self.window.clear();
        self.count = 0
    }
}
/// Detect confirmed pivots using strict comparisons on the left and inclusive comparisons on the right.
/// The unfinished right edge emits no provisional events. Reference defaults are 3, 3 and 0.
pub fn detect_causal_pivots(
    bars: &[PivotBar],
    left: usize,
    right: usize,
    min_separation: f64,
) -> Result<Vec<Pivot>> {
    if bars.is_empty() {
        return Err(Error::new("bars", "empty input"));
    }
    let mut detector = PivotDetector::new(left, right, min_separation)?;
    let mut output = vec![];
    for (i, bar) in bars.iter().enumerate() {
        output.extend(detector.update(bar).map_err(|e| e.at(i))?)
    }
    Ok(output)
}
