use crate::{Bar, CloseReason, Error, Ohlc, Result, Trade, time, yes};
use chrono::{DateTime, SecondsFormat};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use tfb_types::{finite, positive};

/// How to handle time buckets with no executions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmptyBarPolicy {
    /// Report gaps on the next populated bar.
    #[default]
    Omit,
}
/// UTC buckets aligned to an explicit start for each session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeBarConfig {
    /// Positive width in seconds.
    pub interval_seconds: f64,
    /// Map of session ID to UTC anchor with milliseconds.
    pub session_starts: BTreeMap<String, String>,
    /// Flush on session change and end of input. Defaults to true in JSON.
    #[serde(default = "yes")]
    pub close_partial: bool,
    /// Only omission is supported.
    #[serde(default)]
    pub empty_bar_policy: EmptyBarPolicy,
}

impl TimeBarConfig {
    /// Omit empty intervals and retain the final partial bar in each session.
    pub fn new(interval_seconds: f64, session_starts: BTreeMap<String, String>) -> Self {
        Self {
            interval_seconds,
            session_starts,
            close_partial: true,
            empty_bar_policy: EmptyBarPolicy::Omit,
        }
    }
}
/// Threshold for complete-trade volume bars.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeBarConfig {
    /// Minimum quantity that triggers a close.
    pub target_volume: f64,
    /// Keep underfilled bars at session and stream end.
    #[serde(default = "yes")]
    pub close_partial: bool,
}

impl VolumeBarConfig {
    /// Use a target quantity and retain final partial bars.
    pub fn new(target_volume: f64) -> Self {
        Self {
            target_volume,
            close_partial: true,
        }
    }
}
/// Aggregate and its position within a session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeBar {
    /// Trade aggregate with exclusive end time.
    #[serde(flatten)]
    pub bar: Bar,
    /// Zero-based interval from the session anchor.
    pub interval_index: u64,
    /// First execution timestamp in the interval.
    pub first_trade_time: String,
    /// Omitted intervals since the last emission or anchor.
    pub empty_intervals_before: u64,
}

fn millis(x: &str) -> Result<i64> {
    let t = time(x, "timestamp")?;
    if x.len() != 24 || x.as_bytes()[10] != b'T' || x.as_bytes()[19] != b'.' || !x.ends_with('Z') {
        return Err(Error::new("timestamp", "expected YYYY-MM-DDTHH:mm:ss.sssZ"));
    }
    Ok(t)
}
fn iso(ms: f64) -> Result<String> {
    DateTime::from_timestamp_millis(ms as i64)
        .map(|d| d.to_rfc3339_opts(SecondsFormat::Millis, true))
        .ok_or(Error::new("timestamp", "interval outside supported dates"))
}
fn validate(trades: &[Trade], strict: bool) -> Result<Vec<i64>> {
    let mut ids = HashSet::new();
    let mut sessions = HashSet::new();
    let mut times = Vec::with_capacity(trades.len());
    for (i, t) in trades.iter().enumerate() {
        t.validate().map_err(|e| e.at(i))?;
        let now = if strict {
            millis(&t.timestamp)
        } else if t.timestamp.ends_with('Z') {
            time(&t.timestamp, "timestamp")
        } else {
            Err(Error::new("timestamp", "requires UTC ending in Z"))
        }
        .map_err(|e| e.at(i))?;
        if !ids.insert(&t.trade_id) {
            return Err(Error::new("tradeId", "duplicate execution").at(i));
        }
        if t.symbol != trades[0].symbol || t.currency != trades[0].currency {
            return Err(Error::new("tape", "mixed symbol or currency").at(i));
        }
        if (i == 0 || trades[i - 1].session != t.session) && !sessions.insert(&t.session) {
            return Err(Error::new("session", "must be contiguous").at(i));
        }
        if i > 0 {
            if now < times[i - 1] {
                return Err(Error::new("timestamp", "out of order").at(i));
            }
            if strict
                && now == times[i - 1]
                && !t
                    .sequence
                    .zip(trades[i - 1].sequence)
                    .is_some_and(|(a, b)| a > b)
            {
                return Err(Error::new(
                    "sequence",
                    "equal timestamps need increasing integer sequences",
                )
                .at(i));
            }
        }
        times.push(now);
    }
    Ok(times)
}

// Match positive Number(toFixed(8)) ties. At a decimal half step a binary
// float is an odd multiple of 1/512, where Rust formatting can round to even.
fn round8(x: f64) -> f64 {
    if x >= 1e9 {
        return x;
    }
    if (x * 256.).fract() == 0.5 {
        let scaled = ((x * 512.) as u128 * 390625).div_ceil(2);
        return format!("{}.{:08}", scaled / 100000000, scaled % 100000000)
            .parse()
            .expect("finite numeric digits");
    }
    format!("{x:.8}").parse().expect("finite numeric digits")
}
fn aggregate(chunk: &[Trade], bar_index: usize, close_reason: CloseReason) -> Result<Bar> {
    let a = &chunk[0];
    let b = &chunk[chunk.len() - 1];
    let (mut high, mut low, mut volume, mut value) = (a.price, a.price, 0., 0.);
    for t in chunk {
        high = high.max(t.price);
        low = low.min(t.price);
        volume += t.volume;
        value += t.price * t.volume;
    }
    Ok(Bar {
        bar_index,
        session: a.session.clone(),
        start_time: a.timestamp.clone(),
        end_time: b.timestamp.clone(),
        last_trade_time: b.timestamp.clone(),
        prices: Ohlc {
            open: round8(a.price),
            high: round8(high),
            low: round8(low),
            close: round8(b.price),
        },
        volume: round8(finite("volume", volume)?),
        dollar_value: round8(finite("dollarValue", value)?),
        tick_count: chunk.len(),
        first_trade_id: a.trade_id.clone(),
        last_trade_id: b.trade_id.clone(),
        close_reason,
    })
}

/// Build half-open time bars from a chronological, single-instrument tape.
/// Simultaneous trades require strictly increasing sequence numbers.
pub fn time_bars(trades: &[Trade], config: &TimeBarConfig) -> Result<Vec<TimeBar>> {
    let width = positive("intervalSeconds", config.interval_seconds * 1000.)?;
    if config.session_starts.is_empty() {
        return Err(Error::new("sessionStarts", "missing anchors"));
    }
    let mut anchors = BTreeMap::new();
    for (id, start) in &config.session_starts {
        if id.is_empty() {
            return Err(Error::new("sessionStarts", "empty identifier"));
        }
        anchors.insert(id, millis(start)?);
    }
    let times = validate(trades, true)?;
    let mut buckets = Vec::with_capacity(trades.len());
    for (i, t) in trades.iter().enumerate() {
        let anchor = *anchors
            .get(&t.session)
            .ok_or(Error::new("sessionStarts", "missing session").at(i))?;
        if times[i] < anchor {
            return Err(Error::new("timestamp", "precedes session anchor").at(i));
        }
        let bucket = ((times[i] - anchor) as f64 / width).floor();
        if bucket > 9_007_199_254_740_991. {
            return Err(Error::new("intervalIndex", "outside exact integer range").at(i));
        }
        buckets.push(bucket as u64);
    }
    let mut bars = Vec::new();
    let mut start = 0;
    while start < trades.len() {
        let first = &trades[start];
        let bucket = buckets[start];
        let mut end = start + 1;
        while end < trades.len() && trades[end].session == first.session && buckets[end] == bucket {
            end += 1
        }
        let reason = if end == trades.len() {
            CloseReason::StreamEnd
        } else if trades[end].session != first.session {
            CloseReason::SessionEnd
        } else {
            CloseReason::Interval
        };
        if config.close_partial || reason == CloseReason::Interval {
            let mut bar = aggregate(&trades[start..end], bars.len(), reason)?;
            let t = anchors[&first.session] as f64 + bucket as f64 * width;
            bar.start_time = iso(t)?;
            bar.end_time = iso(t + width)?;
            let empty_intervals_before = if start == 0 || trades[start - 1].session != first.session
            {
                bucket
            } else {
                bucket - buckets[start - 1] - 1
            };
            bars.push(TimeBar {
                bar,
                interval_index: bucket,
                first_trade_time: first.timestamp.clone(),
                empty_intervals_before,
            });
        }
        start = end;
    }
    Ok(bars)
}

/// Accumulate whole trades through the first threshold crossing. Excess volume
/// belongs to the current bar. A new session starts with zero volume.
pub fn volume_bars(trades: &[Trade], config: &VolumeBarConfig) -> Result<Vec<Bar>> {
    positive("targetVolume", config.target_volume)?;
    validate(trades, false)?;
    let (mut bars, mut start, mut volume) = (Vec::new(), 0, 0.);
    for (i, t) in trades.iter().enumerate() {
        volume += t.volume;
        let reason = if volume >= config.target_volume {
            CloseReason::Threshold
        } else if i + 1 == trades.len() {
            CloseReason::StreamEnd
        } else if trades[i + 1].session != t.session {
            CloseReason::SessionEnd
        } else {
            continue;
        };
        if reason == CloseReason::Threshold || config.close_partial {
            bars.push(aggregate(&trades[start..=i], bars.len(), reason)?);
        }
        start = i + 1;
        volume = 0.;
    }
    Ok(bars)
}
