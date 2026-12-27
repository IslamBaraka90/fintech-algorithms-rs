#![doc = include_str!("../README.md")]

use serde::{Deserialize, Serialize};
use std::{error, fmt};

/// An input or arithmetic failure. Row positions are zero based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// Field or operation that failed.
    pub field: &'static str,
    /// Explanation of the violated constraint.
    pub message: &'static str,
    /// Optional position in the input tape.
    pub index: Option<usize>,
}
impl Error {
    /// Describe a configuration or scalar error.
    pub const fn new(field: &'static str, message: &'static str) -> Self {
        Self {
            field,
            message,
            index: None,
        }
    }
    /// Associate the error with an input row.
    pub fn at(mut self, index: usize) -> Self {
        self.index = Some(index);
        self
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(i) = self.index {
            write!(f, "row {i}, ")?;
        }
        write!(f, "{}: {}", self.field, self.message)
    }
}
impl error::Error for Error {}
/// Result returned by fallible algorithms.
pub type Result<T> = std::result::Result<T, Error>;

/// Accept a finite scalar, including zero and negative values.
pub fn finite(field: &'static str, x: f64) -> Result<f64> {
    x.is_finite()
        .then_some(x)
        .ok_or(Error::new(field, "must be finite"))
}
/// Accept a strictly positive, finite scalar.
pub fn positive(field: &'static str, x: f64) -> Result<f64> {
    if finite(field, x)? <= 0. {
        return Err(Error::new(field, "must be positive"));
    }
    Ok(x)
}
/// Prices in one common unit. Use the market-data validator for raw input.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ohlc {
    /// First traded price.
    pub open: f64,
    /// Highest price.
    pub high: f64,
    /// Lowest price.
    pub low: f64,
    /// Final traded price.
    pub close: f64,
}

/// High, low and close input for range indicators.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hlc {
    /// Highest price.
    pub high: f64,
    /// Lowest price.
    pub low: f64,
    /// Closing price.
    pub close: f64,
}

impl Hlc {
    /// Construct a finite observation with `low <= close <= high`.
    pub fn new(high: f64, low: f64, close: f64) -> Result<Self> {
        let row = Self { high, low, close };
        row.validate()?;
        Ok(row)
    }
    /// Check a deserialized or directly constructed observation.
    pub fn validate(&self) -> Result<()> {
        finite("high", self.high)?;
        finite("low", self.low)?;
        finite("close", self.close)?;
        if self.high < self.close || self.low > self.close {
            return Err(Error::new("hlc", "requires low <= close <= high"));
        }
        Ok(())
    }
}
impl From<Ohlc> for Hlc {
    fn from(p: Ohlc) -> Self {
        Self {
            high: p.high,
            low: p.low,
            close: p.close,
        }
    }
}
/// One trade after corrections and cancellations, with the original timestamp.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trade {
    /// Unique identifier within the tape.
    pub trade_id: String,
    /// Execution time in UTC.
    pub timestamp: String,
    /// Contiguous trading session identifier.
    pub session: String,
    /// Instrument identifier.
    pub symbol: String,
    /// Positive trade price.
    pub price: f64,
    /// Positive quantity in native units.
    pub volume: f64,
    /// Price currency.
    pub currency: String,
    /// Tie breaker for simultaneous executions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sequence: Option<i64>,
}

impl Trade {
    /// Check identifiers, price and size. Bar constructors also validate time and tape order.
    pub fn validate(&self) -> Result<()> {
        for (field, id) in [
            ("tradeId", &self.trade_id),
            ("session", &self.session),
            ("symbol", &self.symbol),
            ("currency", &self.currency),
        ] {
            if id.is_empty() {
                return Err(Error::new(field, "must be nonempty"));
            }
        }
        positive("price", self.price)?;
        positive("volume", self.volume)?;
        Ok(())
    }
}
/// Event causing an aggregate to close.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloseReason {
    /// A trade arrived in a later time bucket.
    Interval,
    /// The complete last trade met or exceeded the volume target.
    Threshold,
    /// A new session began.
    SessionEnd,
    /// Input ended with an open bar.
    StreamEnd,
}
/// Shared fields of an emitted time or volume bar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bar {
    /// Zero-based position among emitted bars.
    pub bar_index: usize,
    /// Input trading session.
    pub session: String,
    /// Interval start or first execution.
    pub start_time: String,
    /// Exclusive interval end or last execution.
    pub end_time: String,
    /// Last execution in the bar.
    pub last_trade_time: String,
    /// Prices rounded to eight decimal places.
    #[serde(flatten)]
    pub prices: Ohlc,
    /// Sum of executed quantities.
    pub volume: f64,
    /// Sum of price times quantity in the input currency.
    pub dollar_value: f64,
    /// Number of executions.
    pub tick_count: usize,
    /// First included execution.
    pub first_trade_id: String,
    /// Last included execution.
    pub last_trade_id: String,
    /// Event that finalized the bar.
    pub close_reason: CloseReason,
}

/// A two-sided quote. Price positivity is independent of crossed-market policy.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "[f64; 2]", into = "[f64; 2]")]
pub struct Quote {
    bid: f64,
    ask: f64,
}
impl Quote {
    /// Check each side independently. Crossed quotes remain observable.
    pub fn new(bid: f64, ask: f64) -> Result<Self> {
        Ok(Self {
            bid: positive("bid", bid)?,
            ask: positive("ask", ask)?,
        })
    }
    /// Bid price in the series unit.
    pub fn bid(self) -> f64 {
        self.bid
    }
    /// Ask price in the series unit.
    pub fn ask(self) -> f64 {
        self.ask
    }
}
impl TryFrom<[f64; 2]> for Quote {
    type Error = Error;
    fn try_from([bid, ask]: [f64; 2]) -> Result<Self> {
        Self::new(bid, ask)
    }
}
impl From<Quote> for [f64; 2] {
    fn from(q: Quote) -> Self {
        [q.bid, q.ask]
    }
}
/// Stable, opaque provider or internal identifier. Symbols can change independently.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct InstrumentId(String);
impl InstrumentId {
    /// Preserve case and spelling, rejecting empty and blank identifiers.
    pub fn new(id: impl Into<String>) -> Result<Self> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(Error::new("instrument_id", "must be nonempty"));
        }
        Ok(Self(id))
    }
    /// Borrow the identifier without normalizing it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl TryFrom<String> for InstrumentId {
    type Error = Error;
    fn try_from(id: String) -> Result<Self> {
        Self::new(id)
    }
}
/// Identity required to join price observations without silently mixing bases.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SeriesKey {
    /// Stable ID independent of the current display symbol.
    pub instrument_id: InstrumentId,
    /// Currency code such as USD.
    pub currency: String,
    /// Quotation unit such as dollars per share.
    pub unit: String,
    /// Adjustment convention and version such as split-adjusted-v1.
    pub basis_id: String,
}

impl SeriesKey {
    /// Refuse blank metadata and changes of instrument, currency, unit or adjustment basis.
    pub fn check_compatible(&self, other: &Self) -> Result<()> {
        if self.instrument_id != other.instrument_id {
            return Err(Error::new("instrument_id", "different instruments"));
        }
        for (name, left, right) in [
            ("currency", &self.currency, &other.currency),
            ("unit", &self.unit, &other.unit),
            ("basis_id", &self.basis_id, &other.basis_id),
        ] {
            if left.trim().is_empty() || left != right {
                return Err(Error::new(name, "blank or incompatible series metadata"));
            }
        }
        Ok(())
    }
}
/// Two UTC instants expressed in Unix milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservationTimes {
    /// Valid time represented by the measurement.
    pub observation_ms: i64,
    /// First time this version could have been known.
    pub available_ms: i64,
}

impl ObservationTimes {
    /// Both inclusive cutoffs must pass for a revision to be visible.
    pub fn visible_at(self, knowledge_ms: i64, valid_ms: i64) -> bool {
        self.observation_ms <= valid_ms && self.available_ms <= knowledge_ms
    }
}
