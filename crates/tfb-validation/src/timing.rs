use crate::LIMIT;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashSet;
use tfb_types::{Error, Result};

fn required_time<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<u32>, D::Error> {
    Option::deserialize(d)
}
/// One item used in a decision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Fact {
    /// Identifier unique within facts.
    pub id: String,
    /// Underlying event time.
    pub observed: u32,
    /// First publication time.
    pub public_at: u32,
    /// Receipt time or explicit null for unverified receipt.
    #[serde(deserialize_with = "required_time")]
    pub received: Option<u32>,
}

/// An entry with a strict submission cutoff.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Entry {
    /// Identifier unique within entries.
    pub id: String,
    /// Orders must arrive strictly before this tick.
    pub cutoff: u32,
    /// Fill time.
    pub at: u32,
    /// Positive fill price in common units.
    pub price: u32,
}

/// Common exit used for both return calculations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Exit {
    /// Exit tick after every candidate entry.
    pub at: u32,
    /// Positive price in common units.
    pub price: u32,
}

/// Claimed decision and the opportunities for replay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LookAheadInput {
    /// Claimed decision tick.
    pub decision: u32,
    /// Additional delay between readiness and arrival.
    pub delay: u32,
    /// Dependencies of the claimed decision.
    pub facts: Vec<Fact>,
    /// Candidates in strictly increasing cutoff and fill order.
    pub entries: Vec<Entry>,
    /// Shared exit observation.
    pub exit: Exit,
}

/// Reason the first entry is allowed or questioned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Verdict {
    /// At least one publication or receipt is late.
    LateInput,
    /// A receipt time is unknown.
    Unverified,
    /// Decision plus delay missed the first cutoff.
    MissedCutoff,
    /// The decision is eligible for the first entry.
    Eligible,
}

/// Availability verdict and replay comparison.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LookAheadReport {
    /// Highest priority finding.
    pub verdict: Verdict,
    /// Inputs unavailable at the planned decision.
    pub late: Vec<String>,
    /// Inputs without verified receipt.
    pub unknown: Vec<String>,
    /// Whether the original submission time already missed the first cutoff.
    pub missed_cutoff: bool,
    /// Extra time required for known inputs.
    pub wait: Option<u32>,
    /// Earliest verified arrival including delay.
    pub arrival: Option<u32>,
    /// First entry identifier.
    pub claimed_entry: String,
    /// First opportunity strictly after verified arrival.
    pub replay_entry: Option<String>,
    /// Gross return at the claimed entry, in basis points.
    pub claimed_bps: f64,
    /// Gross return at the replayed entry.
    pub replay_bps: Option<f64>,
    /// Claimed return minus replay return.
    pub difference_bps: Option<f64>,
}

fn key(s: &str) -> bool {
    (1..=60).contains(&s.len())
        && s.bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || b"._-".contains(&ch))
}
/// D40-F02-A01. Rebuild the earliest executable entry given publication, receipt and delay.
pub fn audit_look_ahead(x: &LookAheadInput) -> Result<LookAheadReport> {
    if x.decision > LIMIT || x.delay > LIMIT {
        return Err(Error::new("decision", "CLOCK"));
    }
    if !(1..=LIMIT).contains(&x.exit.price) || x.exit.at <= x.decision || x.exit.at > LIMIT {
        return Err(Error::new("exit", "EXIT"));
    }
    if !(1..=4096).contains(&x.facts.len()) {
        return Err(Error::new("facts", "FACTS"));
    }
    if !(1..=4096).contains(&x.entries.len()) {
        return Err(Error::new("entries", "ENTRIES"));
    }
    let mut seen = HashSet::new();
    let mut late = vec![];
    let mut unknown = vec![];
    let mut ready = x.decision;
    for (i, f) in x.facts.iter().enumerate() {
        if !key(&f.id) {
            return Err(Error::new("facts", "FACT").at(i));
        }
        if !seen.insert(&f.id) {
            return Err(Error::new("facts", "DUPLICATE_FACT").at(i));
        }
        if f.public_at < f.observed
            || f.public_at > LIMIT
            || f.received.is_some_and(|v| v < f.public_at || v > LIMIT)
        {
            return Err(Error::new("facts", "FACT_CLOCK").at(i));
        }
        if let Some(time) = f.received {
            ready = ready.max(time);
        } else {
            unknown.push(f.id.clone());
        }
        if f.public_at > x.decision || f.received.is_some_and(|v| v > x.decision) {
            late.push(f.id.clone());
        }
    }
    seen.clear();
    for (i, e) in x.entries.iter().enumerate() {
        if !key(&e.id) || !(1..=LIMIT).contains(&e.price) {
            return Err(Error::new("entries", "ENTRY").at(i));
        }
        if !seen.insert(&e.id) {
            return Err(Error::new("entries", "DUPLICATE_ENTRY").at(i));
        }
        if e.at < e.cutoff
            || e.at >= x.exit.at
            || (i > 0 && (e.cutoff <= x.entries[i - 1].cutoff || e.at <= x.entries[i - 1].at))
        {
            return Err(Error::new("entries", "ENTRY_CLOCK").at(i));
        }
    }
    let arrival = unknown.is_empty().then_some(ready + x.delay);
    let chosen = arrival.and_then(|a| x.entries.iter().find(|e| a < e.cutoff));
    let first = &x.entries[0];
    let missed_cutoff = x.decision + x.delay >= first.cutoff;
    let verdict = if !late.is_empty() {
        Verdict::LateInput
    } else if !unknown.is_empty() {
        Verdict::Unverified
    } else if missed_cutoff {
        Verdict::MissedCutoff
    } else {
        Verdict::Eligible
    };
    let gross =
        |e: &Entry| 10000. * (f64::from(x.exit.price) - f64::from(e.price)) / f64::from(e.price);
    let difference_bps = chosen.map(|e| {
        let a = f64::from(first.price);
        let b = f64::from(e.price);
        10000. * f64::from(x.exit.price) * (b - a) / (b * a)
    });
    Ok(LookAheadReport {
        verdict,
        late,
        wait: unknown.is_empty().then_some(ready - x.decision),
        unknown,
        missed_cutoff,
        arrival,
        claimed_entry: first.id.clone(),
        replay_entry: chosen.map(|e| e.id.clone()),
        claimed_bps: gross(first),
        replay_bps: chosen.map(gross),
        difference_bps,
    })
}
